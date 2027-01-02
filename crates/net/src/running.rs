//! Два потока открытого сеанса: docs/adr/0004-crypto-session.md#transport.
//!
//! Один читает сокет, другой пишет. TLS и очереди общие, под одной блокировкой. Сокет под ней не трогают.

use crate::link::{absorb, again, closed, pending, unset};
use crate::{Closed, Exchange, Outgoing, Received, Session, Verdict, unsent};
use format::Refusal;
use format::net::Joiner;
use format::record::Positive;
use rustls::Connection;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};
use types::Label;

#[cfg(test)]
mod tests;

/// Сколько читающий поток разбирает то, что пришло до обрыва.
const REST: Duration = Duration::from_secs(1);

struct State {
    tls: Connection,
    exchange: Exchange,
    /// Первая причина закрытия. Следующие её не меняют.
    closed: Option<Closed>,
}

struct Shared {
    socket: TcpStream,
    state: Mutex<State>,
    /// Пишущему потоку есть что отправить, или сеанс закрыт.
    to_send: Condvar,
    /// Вызывающему есть что взять, или сеанс закрыт.
    to_take: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("поток сеанса упал")
    }

    fn close(&self, why: Closed) {
        // Закрыть надо и тогда, когда другой поток упал.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.closed.get_or_insert(why);
        drop(state);
        // Ошибка значит, что соединения уже нет.
        let _ = self.socket.shutdown(Shutdown::Both);
        self.to_send.notify_all();
        self.to_take.notify_all();
    }
}

/// Открытый сеанс с очередями. Им пользуются из любых потоков. Конец значения закрывает сеанс.
pub struct Running {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Running {
    pub(crate) fn start(session: Session) -> Result<Self, Closed> {
        let Session { link, joiner, .. } = session;
        let (socket, tls, plain, is_ended) = link.into_parts();
        // Сроки открытия больше не действуют.
        socket.set_read_timeout(None).map_err(unset)?;
        socket.set_write_timeout(None).map_err(unset)?;
        let shared = Arc::new(Shared {
            socket,
            state: Mutex::new(State {
                tls,
                exchange: Exchange::new(session.chain_id),
                closed: None,
            }),
            to_send: Condvar::new(),
            to_take: Condvar::new(),
        });
        let mut running = Self {
            shared,
            threads: Vec::new(),
        };
        running.spawn("net-read", move |shared| {
            read(shared, plain, joiner, is_ended)
        })?;
        running.spawn("net-write", write)?;
        Ok(running)
    }

    fn spawn(
        &mut self,
        name: &str,
        run: impl FnOnce(&Shared) -> Result<(), Closed> + Send + 'static,
    ) -> Result<(), Closed> {
        let shared = self.shared.clone();
        let run = move || {
            if let Err(why) = run(&shared) {
                shared.close(why);
            }
        };
        let thread = Builder::new().name(name.into()).spawn(run);
        self.threads.push(thread.map_err(closed)?);
        Ok(())
    }

    /// Поставить сообщение в очередь. Места не ждут: `false` — не поставлено, места нет или сеанс закрыт.
    pub fn put(&self, outgoing: Outgoing) -> Result<bool, Refusal> {
        let mut state = self.shared.lock();
        if state.closed.is_some() {
            return Ok(false);
        }
        let is_put = state.exchange.put(outgoing)?;
        // И без места в очереди могла встать «перегрузка».
        self.shared.to_send.notify_one();
        Ok(is_put)
    }

    /// Следующее сообщение пира. Ждут не дольше `wait`, `None` — не дождались.
    ///
    /// После обрыва и прощания пира сначала отдают всё, что стоит в очереди. После любой другой причины
    /// закрытия очередь пропадает.
    pub fn receive(&self, wait: Duration) -> Result<Option<Received>, Closed> {
        // Без конца ждут, когда срок не помещается в часы.
        let end = Instant::now().checked_add(wait);
        let mut state = self.shared.lock();
        loop {
            if let Some(why) = &state.closed
                && *why != Closed::Cut
            {
                return Err(why.clone());
            }
            if let Some(received) = state.exchange.receive() {
                return Ok(Some(received));
            }
            if let Some(why) = &state.closed {
                return Err(why.clone());
            }
            let left = end.map_or(wait, |end| end.saturating_duration_since(Instant::now()));
            if left.is_zero() {
                return Ok(None);
            }
            let waited = self.shared.to_take.wait_timeout(state, left);
            state = waited.expect("поток сеанса упал").0;
        }
    }

    /// Что вызывающий узнал о содержании. Ошибка — сеанс закрыт, `false` — отказу К3 не хватило места.
    pub fn judge(&self, received: &Received, verdict: Verdict) -> Result<bool, Closed> {
        let judged = self
            .shared
            .lock()
            .exchange
            .judge(received, verdict, Instant::now());
        match &judged {
            Ok(_) => self.shared.to_send.notify_one(),
            Err(why) => self.shared.close(why.clone()),
        }
        judged
    }

    /// Высота комитета финализирована. Её сертификат ставят в очередь раньше: после этого вызова он сам
    /// считается решённым и нужного сообщения не вытеснит.
    pub fn finalize(&self, committee: Label, height: Positive) {
        self.shared.lock().exchange.finalize(committee, height);
    }

    /// Закрыть сеанс. Вызов не ждёт: оба потока проснутся и кончат сами. Что не ушло, пропадает.
    pub fn close(&self) {
        self.shared.close(Closed::Here);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.close();
        for thread in self.threads.drain(..) {
            // Упавший поток уже написал почему.
            let _ = thread.join();
        }
    }
}

fn read(
    shared: &Shared,
    mut plain: Vec<u8>,
    mut joiner: Joiner,
    mut is_ended: bool,
) -> Result<(), Closed> {
    let mut bytes = [0; 16_384];
    let mut count = 0;
    loop {
        let mut state = shared.lock();
        if state.closed.is_some() {
            return Ok(());
        }
        // Первый раз здесь разбирают то, что пришло вместе с концом открытия.
        match take(&mut state, &bytes[..count], &mut plain, &mut joiner) {
            Ok(is_goodbye) => is_ended |= is_goodbye,
            Err(why) => {
                // Под той же блокировкой: иначе пишущий поток назвал бы своей причиной следствие этой.
                state.closed = Some(why.clone());
                return Err(why);
            }
        }
        drop(state);
        // Очередь могла приготовить «перегрузку». Пишет в сокет другой поток.
        shared.to_send.notify_one();
        shared.to_take.notify_all();
        if is_ended {
            return Err(Closed::Cut);
        }
        count = loop {
            if let Some(count) = again((&shared.socket).read(&mut bytes))? {
                break count;
            }
        };
        is_ended = count == 0;
    }
}

/// Отдать TLS байты пира, целые сообщения поставить в очередь приёма. `true` — пир попрощался.
fn take(
    state: &mut State,
    bytes: &[u8],
    plain: &mut Vec<u8>,
    joiner: &mut Joiner,
) -> Result<bool, Closed> {
    let is_goodbye = absorb(&mut state.tls, bytes, plain)?;
    let mut stream = &plain[..];
    while let Some((class, message)) = joiner.next(&mut stream).map_err(Closed::Form)? {
        state.exchange.accept(joiner, class, &message)?;
    }
    let used = plain.len() - stream.len();
    plain.drain(..used);
    Ok(is_goodbye)
}

/// Обрыв пишущий поток видит раньше, чем читающий разобрал уже пришедшее: там бывают целые сообщения и
/// нарушение. Причину называет читающий, а если он не успел — обрыв.
fn write(shared: &Shared) -> Result<(), Closed> {
    let result = write_all(shared);
    if result == Err(Closed::Cut) {
        let state = shared.lock();
        let waited = shared
            .to_send
            .wait_timeout_while(state, REST, |state| state.closed.is_none());
        drop(waited.expect("поток сеанса упал"));
    }
    result
}

fn write_all(shared: &Shared) -> Result<(), Closed> {
    loop {
        // Класс выбирают, когда ядру есть куда писать: что уже у ядра, голос не обгонит.
        while again(unsent::wait(&shared.socket))?.is_none() {}
        let mut state = shared.lock();
        let bytes = loop {
            if state.closed.is_some() {
                return Ok(());
            }
            let State { tls, exchange, .. } = &mut *state;
            if !tls.wants_write()
                && let Some(piece) = exchange.next_piece().map_err(Closed::Form)?
            {
                tls.writer().write_all(&piece).map_err(closed)?;
            }
            let bytes = pending(tls)?;
            if !bytes.is_empty() {
                break bytes;
            }
            state = shared.to_send.wait(state).expect("поток сеанса упал");
        };
        drop(state);
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            match again((&shared.socket).write(rest))? {
                Some(0) => return Err(Closed::Cut),
                Some(count) => rest = &rest[count..],
                None => {}
            }
        }
    }
}
