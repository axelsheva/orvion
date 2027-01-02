//! Сеанс узлов: docs/d3/a07-network.md#session, docs/adr/0004-crypto-session.md#session.
//!
//! [`Node::connect`] и [`Node::accept`] проводят всё открытие: TLS, приветствие и подтверждение пары.
//! До его конца ключ и сообщения пира наружу не выходят.

mod exchange;
mod greeting;
mod link;
mod running;
mod tls;
mod unsent;

#[cfg(test)]
mod hostile;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../format/src/json.rs"]
mod json;
#[cfg(test)]
mod tests;

pub use exchange::{Exchange, Outgoing, Pause, Received, Verdict};
use format::Refusal;
#[cfg(test)]
use format::hash;
use format::net::{Class, Hello, Joiner, Pair};
use format::record::{Hash, PublicKey};
use greeting::{Greeting, Step};
use link::Link;
pub use running::Running;
use std::fmt;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use types::Label;

/// Срок всего открытия: docs/d3/a07-network.md#n1.
const OPENING: Duration = Duration::from_secs(10);
/// Незавершённых открытий сразу, входящих и исходящих вместе.
const OPENINGS: usize = 16;

/// Почему сеанс закрыт. Причину узел пишет у себя, пиру её не отправляют.
#[derive(Clone, Debug, PartialEq)]
pub enum Closed {
    /// Открытий уже [`OPENINGS`]. Рукопожатия не было.
    Busy,
    /// Срок открытия вышел.
    Late,
    Key(KeyRefusal),
    OtherNetwork,
    NoVersion,
    /// Защита, пара или списки у сторон разные.
    Mismatch,
    /// Сообщение раньше подтверждения пары.
    Early,
    Form(Refusal),
    /// Подтверждения или права в сообщениях неверны.
    Wrong,
    Tls(rustls::Error),
    /// Пир закрыл соединение или связь пропала.
    Cut,
    /// Закрыл вызывающий: остановка узла, отзыв ключа, срок.
    Here,
    Io(ErrorKind),
}

/// Почему ключ пира не подошёл.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRefusal {
    /// Пир назвал ключ этого узла. Копии это не доказывает: подпись ещё не проверена.
    Own,
    Revoked,
    /// По адресу ответил не тот ключ, которого ждали.
    Other,
}

impl fmt::Display for KeyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Own => "ключ своего узла",
            Self::Revoked => "ключ отозван",
            Self::Other => "ключ не ожидаемый",
        })
    }
}

impl fmt::Display for Closed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => f.write_str("слишком много открытий"),
            Self::Late => f.write_str("срок открытия вышел"),
            Self::Key(why) => why.fmt(f),
            Self::OtherNetwork => f.write_str("другая сеть"),
            Self::NoVersion => f.write_str("нет общей версии"),
            Self::Mismatch => f.write_str("расхождение версий"),
            Self::Early => f.write_str("сообщение до подтверждения пары"),
            Self::Form(why) => write!(f, "неверная форма: {why:?}"),
            Self::Wrong => f.write_str("неверные подтверждения"),
            Self::Tls(why) => write!(f, "TLS: {why}"),
            Self::Cut => f.write_str("обрыв"),
            Self::Here => f.write_str("закрыл этот узел"),
            Self::Io(kind) => write!(f, "сокет: {kind}"),
        }
    }
}

impl std::error::Error for KeyRefusal {}
impl std::error::Error for Closed {}

/// Узел одной сети. Один на все сеансы: в нём настройки TLS, отзыв и счёт открытий.
pub struct Node {
    tls: tls::Own,
    hello: Hello,
    openings: AtomicUsize,
}

/// Место среди незавершённых открытий.
struct Place<'a>(&'a AtomicUsize);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Node {
    /// `key` — закрытый ключ узла ML-DSA-65 в PKCS#8. `None` — ключ не читается.
    pub fn new(genesis_id: Hash, chain_id: Label, key: &[u8]) -> Option<Self> {
        Some(Self {
            tls: tls::Own::new(key)?,
            hello: greeting::hello(genesis_id, chain_id, &greeting::PAIRS),
            openings: AtomicUsize::new(0),
        })
    }

    pub fn key(&self) -> PublicKey {
        self.tls.key()
    }

    /// Новых сеансов с этим ключом не будет, и начатые открытия его не примут. Открытые сеансы закрывает
    /// вызывающий: сначала отзывает ключ, потом закрывает сеансы из своего списка. Новый сеанс он сначала
    /// вносит в список и только потом сверяет отзыв. Иначе ключ могли отозвать между этими шагами.
    pub fn revoke(&self, key: &PublicKey) {
        self.tls.revoke(key);
    }

    /// Исходящий сеанс. В пустой `known` верный сеанс запишет ключ пира, другого ключа потом не примут.
    pub fn connect(
        &self,
        address: SocketAddr,
        known: &mut Option<PublicKey>,
    ) -> Result<Session, Closed> {
        let end = Instant::now() + OPENING;
        let _place = self.place()?;
        let socket = TcpStream::connect_timeout(&address, OPENING).map_err(link::unconnected)?;
        let session = self.open(socket, self.tls.client(known.as_ref())?, end)?;
        known.get_or_insert_with(|| session.peer.clone());
        Ok(session)
    }

    /// Входящий сеанс. Лишнему открытию отказывают до рукопожатия.
    pub fn accept(&self, socket: TcpStream) -> Result<Session, Closed> {
        let end = Instant::now() + OPENING;
        let _place = self.place()?;
        self.open(socket, self.tls.server()?, end)
    }

    fn open(
        &self,
        socket: TcpStream,
        tls: rustls::Connection,
        end: Instant,
    ) -> Result<Session, Closed> {
        let session = open(socket, tls, &self.hello, end)?;
        // Ключ могли отозвать после рукопожатия, а сеанса у вызывающего ещё нет.
        if self.tls.is_revoked(&session.peer) {
            return Err(Closed::Key(KeyRefusal::Revoked));
        }
        Ok(session)
    }

    fn place(&self) -> Result<Place<'_>, Closed> {
        let next = |count| (count < OPENINGS).then_some(count + 1);
        self.openings
            .try_update(Ordering::Relaxed, Ordering::Relaxed, next)
            .map(|_| Place(&self.openings))
            .map_err(|_| Closed::Busy)
    }
}

/// Шаги 1–5 порядка сеанса, все до одного срока `end`.
fn open(
    socket: TcpStream,
    tls: rustls::Connection,
    hello: &Hello,
    end: Instant,
) -> Result<Session, Closed> {
    let end = Some(end);
    // На macOS принятый сокет наследует режим слушателя, а срок здесь ждут в самом вызове.
    socket.set_nonblocking(false).map_err(link::unset)?;
    // Голос не ждёт, пока ядро соберёт полный пакет.
    socket.set_nodelay(true).map_err(link::unset)?;
    unsent::limit(&socket).map_err(link::unset)?;
    let mut link = Link::new(socket, tls);
    link.handshake(end)?;
    let actual = tls::protection(&link.tls).ok_or(Closed::Mismatch)?;
    link.send(Class::Hello, &format::write(hello), end)?;
    let mut greeting = Greeting::new(hello, actual);
    let pair = loop {
        match link.read(|stream| greeting.next(stream))? {
            Step::More => link.fill(end)?,
            Step::Say(agree) => link.send(Class::Hello, &agree, end)?,
            Step::Open(pair) => break pair,
        }
    };
    Ok(Session {
        peer: tls::peer(&link.tls)?,
        pair,
        chain_id: hello.chain_id.clone(),
        joiner: greeting.joiner,
        link,
    })
}

/// Открытый сеанс. Сообщения идут после [`Session::start`].
pub struct Session {
    link: Link,
    joiner: Joiner,
    peer: PublicKey,
    pair: Pair,
    chain_id: Label,
}

impl Session {
    pub fn peer(&self) -> &PublicKey {
        &self.peer
    }

    pub fn pair(&self) -> &Pair {
        &self.pair
    }

    /// Запустить два потока и очереди классов.
    pub fn start(self) -> Result<Running, Closed> {
        Running::start(self)
    }

    /// Мимо очередей шлют только тесты.
    #[cfg(test)]
    fn send(&mut self, class: Class, message: &[u8]) -> Result<(), Closed> {
        self.link.send(class, message, None)
    }

    /// Следующее целое сообщение мимо очередей.
    #[cfg(test)]
    fn receive(&mut self) -> Result<(Class, Vec<u8>), Closed> {
        loop {
            let ready = self.link.read(|stream| self.joiner.next(stream));
            match ready.map_err(Closed::Form)? {
                Some(message) => return Ok(message),
                None => self.link.fill(None)?,
            }
        }
    }
}
