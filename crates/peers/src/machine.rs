//! Сокеты, потоки и сроки вокруг [`Core`]. Цикл ведёт вызывающий: [`Machine::turn`].

use crate::answers::{Core, Done, Limit, Out};
use crate::{Error, files};
use chain::{State, starts};
use format::Valid;
use format::net::Class;
use format::record::{Hash, PublicKey};
use format::registry::Genesis;
use format::trust::Cause;
use net::{Closed, Outgoing, Pause, Received, Running};
use node::{Basis, Clock, Known, Network, Source, State as Phase};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::Builder;
use std::time::{Duration, Instant};
use types::Label;

#[cfg(test)]
mod tests;

/// Как часто узел узнаёт о времени. Обязан не реже раза в секунду.
const TICK: Duration = Duration::from_millis(100);
/// Сколько ждать, когда делать нечего.
// shortcut: сеансы опрашивают. Общий сигнал от `net` нужен, когда 100 пробуждений в секунду станут заметны.
const IDLE: Duration = Duration::from_millis(10);
/// Пауза после нарушения: docs/d3/a07-network.md#n1.
const PENALTY: Duration = Duration::from_secs(600);

/// Пределы N1. Незавершённых открытий `net` даёт 16: половину оставляют своим звонкам, иначе молчащие гости
/// отрезали бы узел от сети.
// shortcut: пределов на префикс, на ключ и места комитета нет, они в orvion-x09.24.
const OUTGOING: usize = 8;
/// Двое из исходящих — всегда пиры.
const SOURCES: usize = OUTGOING - 2;
const INCOMING: usize = 24;
const INCOMING_OPENINGS: usize = 8;

/// Что даёт оператор.
pub struct Config {
    pub genesis: Valid<Genesis>,
    /// Сеть, ID которой оператор сверил.
    pub network: Network,
    /// Комитет, за которым следят вместе с реестром.
    pub follow: Label,
    /// Закрытый ключ узла ML-DSA-65 в PKCS#8.
    pub key: Vec<u8>,
    pub listener: TcpListener,
    /// Кому звонить и чей ключ там ждать.
    pub peers: Vec<(SocketAddr, PublicKey)>,
    /// У кого спрашивать точку и время: docs/d3/a07-network.md#source-session. Пусто — ни у кого.
    pub sources: Vec<SourceAt>,
    /// Время, которое вызывающий уже подтвердил. Его узел перепроверяет у источников.
    pub clock: Clock,
    /// Каждый раз новые 32 случайных байта.
    pub random: Box<dyn FnMut() -> Hash>,
    pub limit: Limit,
}

/// Источник, которого ввёл оператор узла.
pub struct SourceAt {
    /// Имя оператора источника и ключ его ответов.
    pub source: Source,
    pub at: SocketAddr,
    /// Ключ сеанса.
    pub session: PublicKey,
}

enum Dial {
    Wait(Instant),
    /// Сеанс с этим номером открыт или его открывают.
    Busy(u64),
    Excluded,
}

struct Address {
    at: SocketAddr,
    key: PublicKey,
    dial: Dial,
    pause: Pause,
    /// Место источника в списке, у пира пусто.
    source: Option<usize>,
}

struct Link {
    key: PublicKey,
    running: Running,
}

enum Input {
    Opened(u64, Result<Link, Closed>),
    /// Итог проверки и ключ пира, который дал блок.
    Done(Box<Done>, Option<PublicKey>),
}

/// Узел в работе. Конец значения закрывает все сеансы.
pub struct Machine {
    core: Core,
    net: Arc<net::Node>,
    listener: TcpListener,
    addresses: Vec<Address>,
    links: BTreeMap<u64, Link>,
    /// Номера входящих сеансов, открытых и тех, которые открывают.
    incoming: BTreeSet<u64>,
    /// До какого времени не иметь дела с ключом нарушителя.
    banned: BTreeMap<PublicKey, Instant>,
    /// Номер последнего сеанса.
    number: u64,
    sender: Sender<Input>,
    inputs: Receiver<Input>,
    ticked: Option<Instant>,
    limit: Limit,
}

/// Годится ли список источников. Длину ключа держит тип, других негодных ключей ML-DSA нет.
fn check_sources(sources: &[SourceAt]) -> Result<(), Error> {
    if sources.len() > SOURCES {
        return Err(Error::Setup("источников больше шести"));
    }
    // «А» и «А » сошли бы за двух операторов.
    let is_wrong = |name: &str| name.is_empty() || name.trim() != name;
    if sources.iter().any(|one| is_wrong(&one.source.operator)) {
        return Err(Error::Setup(
            "имя оператора источника пусто или с пробелом на краю",
        ));
    }
    let count = |key: fn(&SourceAt) -> &PublicKey| sources.iter().map(key).collect::<BTreeSet<_>>();
    if count(|one| &one.source.key).len() < sources.len()
        || count(|one| &one.session).len() < sources.len()
    {
        return Err(Error::Setup("ключ источника записан дважды"));
    }
    Ok(())
}

/// Закрыт ли сеанс за нарушение: строки 1–4 и 7 docs/d3/a07-network.md#receive.
fn is_violation(why: &Closed) -> bool {
    matches!(
        why,
        Closed::Form(_) | Closed::Wrong | Closed::Early | Closed::OtherNetwork
    )
}

impl Machine {
    /// Открыть каталог узла, а при первом запуске создать.
    pub fn open(folder: &Path, config: Config) -> Result<Self, Error> {
        let Config {
            genesis,
            network,
            follow,
            key,
            listener,
            peers,
            sources,
            clock,
            mut random,
            limit,
        } = config;
        check_sources(&sources)?;
        let trusted = network.trusted().clone();
        let net = net::Node::new(trusted.genesis_id, trusted.chain_id, &key)
            .ok_or(Error::Setup("ключ узла не читается"))?;
        if follow == trusted.committee {
            return Err(Error::Setup("за реестром следят и так"));
        }
        let mut wanted = Vec::new();
        for origin in starts(&genesis) {
            if [&follow, &trusted.committee].contains(&&origin.committee) {
                let state = State::new(origin);
                wanted.push(state.map_err(|_| Error::Setup("начало комитета не строится"))?);
            }
        }
        if wanted.len() != 2 {
            return Err(Error::Setup("такого комитета в genesis нет"));
        }
        listener.set_nonblocking(true)?;
        let files = files::open(folder, network, wanted, &mut random)?;
        let asked = sources.iter().map(|one| one.source.clone()).collect();
        let begun = time::machine::read();
        let core = Core::new(files, &genesis, follow, clock, begun, asked, random);
        let now = Instant::now();
        let address = |(at, key, source)| Address {
            at,
            key,
            dial: Dial::Wait(now),
            pause: Pause::default(),
            source,
        };
        let sources = sources.into_iter().enumerate();
        let sources = sources.map(|(who, one)| (one.at, one.session, Some(who)));
        let peers = peers.into_iter().map(|(at, key)| (at, key, None));
        let (sender, inputs) = channel();
        Ok(Self {
            core,
            net: Arc::new(net),
            listener,
            addresses: sources.chain(peers).map(address).collect(),
            links: BTreeMap::new(),
            incoming: BTreeSet::new(),
            banned: BTreeMap::new(),
            number: 0,
            sender,
            inputs,
            ticked: None,
            limit,
        })
    }

    pub fn phase(&self) -> Phase {
        self.core.phase()
    }

    /// Состояние комитета после последнего принятого блока.
    pub fn chain(&self, committee: &Label) -> Option<&State> {
        self.core.chain(committee)
    }

    /// Своя точка или genesis.
    pub fn point(&self) -> Known<'_> {
        self.core.trust().own()
    }

    /// Почему узел остановлен.
    pub fn stopped(&self) -> Option<&Cause> {
        match self.core.trust().basis(None) {
            Basis::Stopped(cause) => Some(cause),
            _ => None,
        }
    }

    /// Команда оператора «продолжить». Разбирать спор узел ещё не умеет, поэтому она всегда отказывает.
    pub fn resume(&self) -> Result<(), &'static str> {
        Err(match self.stopped() {
            Some(_) => "узел остановлен противоречием, а разобрать его он ещё не умеет",
            None => "узел не остановлен",
        })
    }

    /// Один круг: время, новые сеансы, по сообщению от каждого пира, итоги проверок. Ждёт не дольше [`IDLE`].
    /// Возвращает строки для оператора.
    pub fn turn(&mut self) -> Result<Vec<String>, Error> {
        let now = Instant::now();
        if self.ticked.is_none_or(|before| now - before >= TICK) {
            self.ticked = Some(now);
            self.core.tick(time::machine::read())?;
            self.act();
        }
        self.greet()?;
        self.dial(now);
        let mut is_idle = true;
        for peer in self.links.keys().copied().collect::<Vec<_>>() {
            // Действие для прежнего пира могло закрыть этот сеанс.
            let Some(link) = self.links.get(&peer) else {
                continue;
            };
            // Запрет касается ключа, а сеансов у него бывает несколько.
            let received = if self.banned.contains_key(&link.key) {
                Err(Closed::Here)
            } else {
                link.running.receive(Duration::ZERO)
            };
            match received {
                Ok(None) => continue,
                Ok(Some(Received { message, mark })) => {
                    self.core
                        .received(peer, &message, mark, time::machine::read())?;
                }
                Err(why) => {
                    self.core.told.push(format!("пир {peer}: {why}"));
                    self.drop_link(peer, is_violation(&why));
                    self.core.gone(peer)?;
                }
            }
            is_idle = false;
            self.act();
        }
        let wait = if is_idle { IDLE } else { Duration::ZERO };
        if let Ok(input) = self.inputs.recv_timeout(wait) {
            match input {
                Input::Opened(peer, opened) => self.opened(peer, opened)?,
                Input::Done(done, key) => {
                    let peer = done.peer();
                    self.core.checked(*done)?;
                    // Пир мог уйти раньше, чем проверка доказала нарушение.
                    let is_it = |out: &Out| matches!(out, Out::Close { peer: own, is_violation: true } if *own == peer);
                    if let (true, Some(key)) = (self.core.out.iter().any(is_it), key) {
                        self.banned.insert(key, Instant::now() + PENALTY);
                    }
                }
            }
            self.act();
        }
        Ok(std::mem::take(&mut self.core.told))
    }

    /// Открыть сеанс в другом потоке: рукопожатие длится до срока открытия.
    fn start(
        &mut self,
        peer: u64,
        open: impl FnOnce(&net::Node) -> Result<net::Session, Closed> + Send + 'static,
    ) -> bool {
        let (net, sender) = (self.net.clone(), self.sender.clone());
        let run = move || {
            let opened = open(&net).and_then(|session| {
                let key = session.peer().clone();
                let running = session.start()?;
                Ok(Link { key, running })
            });
            // Цикл кончился — сеанс закроется здесь же.
            let _ = sender.send(Input::Opened(peer, opened));
        };
        let thread = Builder::new().name("peers-open".into()).spawn(run);
        thread.is_ok()
    }

    /// Принять ждущие соединения.
    fn greet(&mut self) -> Result<(), Error> {
        loop {
            let socket: TcpStream = match self.listener.accept() {
                Ok((socket, _)) => socket,
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(()),
                // Пир ушёл раньше, чем его приняли, или кончились описатели: слушать не перестают.
                Err(error) => {
                    self.core.told.push(format!("слушатель: {error}"));
                    return Ok(());
                }
            };
            let is_opening = |peer: &&u64| !self.links.contains_key(peer);
            let openings = self.incoming.iter().filter(is_opening).count();
            // Остановленному узлу сеансы не нужны. Лишнему отказывают до рукопожатия.
            if self.phase() == Phase::Stopped
                || self.incoming.len() >= INCOMING
                || openings >= INCOMING_OPENINGS
            {
                continue;
            }
            self.number += 1;
            self.incoming.insert(self.number);
            if !self.start(self.number, move |net| net.accept(socket)) {
                self.release(self.number);
            }
        }
    }

    /// Есть ли место исходящего. Места источников держат за ними, даже когда сеанса нет.
    fn has_place(&self, at: usize) -> bool {
        let is_taken =
            |address: &&Address| address.source.is_some() || matches!(address.dial, Dial::Busy(_));
        self.addresses[at].source.is_some()
            || self.addresses.iter().filter(is_taken).count() < OUTGOING
    }

    fn dial(&mut self, now: Instant) {
        if self.phase() == Phase::Stopped {
            return;
        }
        self.banned.retain(|_, until| *until > now);
        for at in 0..self.addresses.len() {
            if !self.has_place(at) {
                return;
            }
            let Address {
                at: to, key, dial, ..
            } = &self.addresses[at];
            if !matches!(dial, Dial::Wait(until) if *until <= now) || self.banned.contains_key(key)
            {
                continue;
            }
            let (to, mut known) = (*to, Some(key.clone()));
            self.number += 1;
            let peer = self.number;
            self.addresses[at].dial = Dial::Busy(peer);
            if !self.start(peer, move |net| net.connect(to, &mut known)) {
                self.release(peer);
            }
        }
    }

    /// Сеанса с этим номером больше нет: место свободно, а адресу позвонят после паузы.
    fn release(&mut self, peer: u64) {
        self.incoming.remove(&peer);
        let is_it = |address: &&mut Address| matches!(address.dial, Dial::Busy(own) if own == peer);
        if let Some(address) = self.addresses.iter_mut().find(is_it) {
            let [chance, ..] = (self.core.random)();
            let pause = address.pause.next(chance.into());
            address.dial = Dial::Wait(Instant::now() + pause);
        }
    }

    /// Какой источник на этом сеансе.
    fn source(&self, peer: u64) -> Option<usize> {
        let is_it = |address: &&Address| matches!(address.dial, Dial::Busy(own) if own == peer);
        self.addresses.iter().find(is_it)?.source
    }

    fn opened(&mut self, peer: u64, opened: Result<Link, Closed>) -> Result<(), Error> {
        let link = match opened {
            Ok(link) => link,
            Err(why) => {
                self.core
                    .told
                    .push(format!("пир {peer}: сеанс не открыт, {why}"));
                let source = self.source(peer);
                match why {
                    // Источник не пир: узел о нём не знает.
                    _ if source.is_some() => {}
                    Closed::OtherNetwork => self.core.refused(peer, true)?,
                    Closed::NoVersion => self.core.refused(peer, false)?,
                    _ => {}
                }
                // Ключ входящего пира здесь уже неизвестен, а свой звонок ждал именно этот ключ.
                if is_violation(&why) {
                    let is_it =
                        |address: &&Address| matches!(address.dial, Dial::Busy(own) if own == peer);
                    if let Some(address) = self.addresses.iter().find(is_it) {
                        self.banned
                            .insert(address.key.clone(), Instant::now() + PENALTY);
                    }
                }
                // Исключить адрес надо раньше, чем назначить ему новый звонок.
                self.act();
                self.release(peer);
                return Ok(());
            }
        };
        let is_wanted = !self.banned.contains_key(&link.key)
            && match self.source(peer) {
                Some(who) => self.core.source_opened(peer, who)?,
                None => self.core.opened(peer)?,
            };
        if !is_wanted {
            self.release(peer);
            return Ok(());
        }
        for address in &mut self.addresses {
            if matches!(address.dial, Dial::Busy(own) if own == peer) {
                address.pause = Pause::default();
            }
        }
        self.links.insert(peer, link);
        Ok(())
    }

    fn drop_link(&mut self, peer: u64, is_violation: bool) {
        let Some(link) = self.links.remove(&peer) else {
            return;
        };
        if is_violation {
            self.banned.insert(link.key, Instant::now() + PENALTY);
        }
        self.release(peer);
    }

    /// Исполнить то, что решил [`Core`].
    fn act(&mut self) {
        for out in std::mem::take(&mut self.core.out) {
            match out {
                Out::Send {
                    peer,
                    method,
                    reply_to,
                    mark,
                } => {
                    let outgoing = Outgoing {
                        class: Class::History,
                        method,
                        reply_to,
                        mark,
                        is_own_vote: false,
                    };
                    // Не поставленный вопрос узел сочтёт молчанием, а на чужой ответит «перегрузка».
                    let link = self.links.get(&peer);
                    if let Some(Err(why)) = link.map(|link| link.running.put(outgoing)) {
                        self.core
                            .told
                            .push(format!("пир {peer}: не отправить, {why:?}"));
                    }
                }
                Out::Check(job) => {
                    let (limit, sender) = (self.limit.clone(), self.sender.clone());
                    let key = self.links.get(&job.peer()).map(|link| link.key.clone());
                    let run = move || {
                        let _ = sender.send(Input::Done(Box::new(job.run(&limit)), key));
                    };
                    // Поток не начался — узел спросит часть снова после срока ответа.
                    if let Err(error) = Builder::new().name("peers-check".into()).spawn(run) {
                        self.core
                            .told
                            .push(format!("проверка не началась: {error}"));
                    }
                }
                Out::Close { peer, is_violation } => self.drop_link(peer, is_violation),
                Out::Exclude { peer } => {
                    for address in &mut self.addresses {
                        if matches!(address.dial, Dial::Busy(own) if own == peer) {
                            address.dial = Dial::Excluded;
                        }
                    }
                }
            }
        }
    }
}
