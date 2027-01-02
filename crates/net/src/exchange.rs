//! Очереди классов и приём сообщения: docs/d3/a07-network.md#classes и docs/d3/a07-network.md#receive.
//! Здесь нет сокета, потоков и часов: куски и время даёт вызывающий.

use crate::Closed;
use format::net::{Class, Envelope, Joiner, Message, Method, Rejection, pieces};
use format::record::{Nothing, Positive};
use format::{Num, Refusal};
use std::collections::{BTreeMap, VecDeque};
use std::iter::once;
use std::time::{Duration, Instant};
use types::Label;

#[cfg(test)]
pub(crate) mod tests;

/// Пределы одной очереди: docs/d3/a07-network.md#n1.
pub(crate) const MESSAGES: usize = 64;
pub(crate) const BYTES: usize = 2 * 1024 * 1024;
/// Вопросов без ответа помнят не больше, старший забывают.
pub(crate) const QUESTIONS: usize = 64;
/// Третье неверное сообщение за этот срок закрывает сеанс.
const WRONG: usize = 3;
pub(crate) const WRONG_TERM: Duration = Duration::from_secs(600);

const CLASSES: [Class; 6] = [K1, K2, K3, K4, K5, K6];
/// Кому принадлежит кусок. У К2–К6 по одному месту из двадцати, это 5 %.
const TURNS: [Class; 20] = [
    K1, K1, K1, K2, K1, K1, K1, K3, K1, K1, K1, K4, K1, K1, K1, K5, K1, K1, K1, K6,
];

use Class::{
    Address as K6, Bulk as K5, Client as K3, Consensus as K1, History as K4, Settlement as K2,
};

/// Место очереди класса. Приветствие очереди не имеет.
fn place(class: Class) -> usize {
    class as usize - 1
}

#[derive(Default)]
pub(crate) struct Turn(usize);

impl Turn {
    /// Место пустого класса получает первый непустой.
    pub fn next(&mut self, is_ready: impl Fn(Class) -> bool) -> Option<Class> {
        let mut classes = once(TURNS[self.0]).chain(CLASSES);
        let class = classes.find(|class| is_ready(*class))?;
        self.0 = (self.0 + 1) % TURNS.len();
        Some(class)
    }
}

/// Очередь одного класса в одну сторону.
pub(crate) struct Line<T> {
    items: VecDeque<(T, usize)>,
    /// Байты очереди вместе с начатым сообщением.
    bytes: usize,
    /// Начатое сообщение: его куски уже уходят, но место оно держит до последнего.
    started: Option<usize>,
    /// Место «перегрузки», отдельно от очереди.
    notice: Option<T>,
}

impl<T> Default for Line<T> {
    fn default() -> Self {
        Self {
            items: VecDeque::new(),
            bytes: 0,
            started: None,
            notice: None,
        }
    }
}

impl<T> Line<T> {
    /// Поставить, если помещается. `rank` — кого можно вытеснить ради нового: меньшие раньше, равные по
    /// старшинству, `None` — нельзя. Если места не хватит и тогда, очередь не меняется.
    pub fn put(&mut self, item: T, size: usize, rank: impl Fn(&T) -> Option<u8>) -> bool {
        let mut count = self.items.len() + usize::from(self.started.is_some()) + 1;
        let mut bytes = self.bytes + size;
        let ranks = self.items.iter().enumerate();
        let mut spare: Vec<_> = ranks
            .filter_map(|(at, (item, size))| Some((rank(item)?, at, *size)))
            .collect();
        spare.sort_unstable();
        let mut spare = spare.into_iter();
        let mut gone = Vec::new();
        while count > MESSAGES || bytes > BYTES {
            let Some((_, at, size)) = spare.next() else {
                return false;
            };
            count -= 1;
            bytes -= size;
            gone.push(at);
        }
        gone.sort_unstable();
        for at in gone.into_iter().rev() {
            self.items.remove(at);
        }
        self.items.push_back((item, size));
        self.bytes = bytes;
        true
    }

    fn is_ready(&self) -> bool {
        self.notice.is_some() || !self.items.is_empty()
    }

    /// Взять следующее. «Перегрузка» идёт первой.
    fn take(&mut self) -> Option<(T, usize)> {
        if let Some(notice) = self.notice.take() {
            return Some((notice, 0));
        }
        let (item, size) = self.items.pop_front()?;
        self.bytes -= size;
        Some((item, size))
    }

    /// Взять следующее, но место держать до [`Line::finish`].
    fn start(&mut self) -> Option<T> {
        let (item, size) = self.take()?;
        self.bytes += size;
        // «Перегрузка» в пределы очереди не входит.
        self.started = (size > 0).then_some(size);
        Some(item)
    }

    fn finish(&mut self) {
        self.bytes -= self.started.take().unwrap_or(0);
    }
}

/// Сверка номеров: они растут в порядке начал, а готовы сообщения в другом порядке.
#[derive(Default)]
pub(crate) struct Numbers(Vec<(u64, u64)>);

impl Numbers {
    /// `order` — каким по счёту начато сообщение, `unfinished` — то же у незаконченных.
    pub fn check(&mut self, order: u64, number: u64, unfinished: &[u64]) -> Result<(), Refusal> {
        let at = self.0.partition_point(|known| known.0 < order);
        let is_above = at == 0 || self.0[at - 1].1 < number;
        let is_below = self.0.get(at).is_none_or(|known| number < known.1);
        if !(is_above && is_below) {
            return Err(Refusal::Order);
        }
        self.0.insert(at, (order, number));
        // Помнят последнее и соседей каждого незаконченного: остальные больше ни с кем не сравнят.
        let orders: Vec<u64> = self.0.iter().map(|known| known.0).collect();
        let is_open = |from: u64, to: u64| unfinished.iter().any(|open| from < *open && *open < to);
        let mut at = 0;
        self.0.retain(|(order, _)| {
            let before = if at == 0 { 0 } else { orders[at - 1] };
            let after = orders.get(at + 1);
            at += 1;
            after.is_none_or(|after| is_open(before, *order) || is_open(*order, *after))
        });
        Ok(())
    }
}

/// Сообщение, которое вызывающий просит отправить.
pub struct Outgoing {
    pub class: Class,
    pub method: Method,
    /// Номер вопроса пира.
    pub reply_to: Option<Positive>,
    /// Метка вызывающего. С ней вернётся ответ.
    pub mark: u64,
    /// Голос этого узла. Его не вытесняют: он есть в журнале.
    pub is_own_vote: bool,
}

/// Сообщение пира. Форма и сеть проверены, подписи и права — нет.
#[derive(Debug, PartialEq, Eq)]
pub struct Received {
    pub message: Message,
    /// Метка вопроса, на который это ответ.
    pub mark: Option<u64>,
}

/// Что вызывающий узнал о содержании: строки 6–8 приёма.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Good,
    /// Состав эпохи узлу неизвестен. Переходы эпох запрашивает вызывающий.
    UnknownEpoch,
    /// Подтверждение, подпись или право не прошли проверку.
    NotPermitted,
    /// Вложенное действие для другой сети.
    OtherNetwork,
}

/// Сообщение в очереди. Лежит байтами: разобранное занимает в памяти в несколько раз больше, и предел
/// в 2 МиБ о ней ничего бы не говорил.
struct Waiting {
    /// Не `Vec`: он держал бы ещё и запас ёмкости.
    bytes: Box<[u8]>,
    height: Option<(Label, Positive)>,
    mark: Option<u64>,
    is_own_vote: bool,
}

struct Question {
    number: Positive,
    mark: Option<u64>,
    answers: &'static [u8],
}

/// Обмен сообщениями в одном открытом сеансе.
pub struct Exchange {
    chain_id: Label,
    /// Последняя финализированная высота каждого комитета.
    finalized: BTreeMap<Label, Positive>,
    outgoing: [Line<Waiting>; 6],
    /// Куски начатых сообщений.
    sending: [VecDeque<Vec<u8>>; 6],
    /// Номер последнего начатого сообщения.
    sent: u64,
    questions: [VecDeque<Question>; 6],
    incoming: [Line<Waiting>; 6],
    numbers: Numbers,
    wrong: VecDeque<Instant>,
    send_turn: Turn,
    receive_turn: Turn,
}

/// Комитет и высота сообщения К1. У готовности и нарушения их нет: эти сообщения нужны и после своей высоты.
fn height(method: &Method) -> Option<(Label, Positive)> {
    let place = match method {
        Method::Proposal(body) => &body.proposal.message.place,
        Method::Vote(body) => &body.message.place,
        Method::Prevotes(body) => &body.quorum.place,
        Method::RoundCertificate(body) => &body.place,
        Method::Decision(body) => &body.quorum.place,
        Method::Block(body) => &body.header.place,
        Method::Request(body) => return Some((body.committee.clone(), body.height)),
        _ => return None,
    };
    Some((place.committee.clone(), place.height))
}

fn is_over(finalized: &BTreeMap<Label, Positive>, waiting: &Waiting) -> bool {
    waiting.height.as_ref().is_some_and(|(committee, height)| {
        finalized.get(committee).is_some_and(|last| height <= last)
    })
}

impl Exchange {
    pub fn new(chain_id: Label) -> Self {
        Self {
            chain_id,
            finalized: BTreeMap::new(),
            outgoing: Default::default(),
            sending: Default::default(),
            sent: 0,
            questions: Default::default(),
            incoming: Default::default(),
            numbers: Numbers::default(),
            wrong: VecDeque::new(),
            send_turn: Turn::default(),
            receive_turn: Turn::default(),
        }
    }

    /// Высота комитета финализирована: её сообщения К1 и сообщения прежних высот теперь можно вытеснить.
    pub fn finalize(&mut self, committee: Label, height: Positive) {
        let last = self.finalized.entry(committee).or_insert(height);
        *last = height.max(*last);
    }

    /// Поставить сообщение в очередь отправки. `false` — не поставлено: места нет.
    pub fn put(&mut self, outgoing: Outgoing) -> Result<bool, Refusal> {
        let Outgoing {
            class,
            method,
            reply_to,
            mark,
            is_own_vote,
        } = outgoing;
        // Настоящий номер сообщение получит, когда уйдёт его первый кусок.
        let envelope = Envelope {
            chain_id: self.chain_id.clone(),
            number: Num::new(1)?,
            reply_to,
        };
        let message = Message::new(class, envelope, method)?;
        let is_notice = matches!(message.method(), Method::Overload(_));
        let waiting = Waiting {
            bytes: message.write().into(),
            height: height(message.method()),
            mark: Some(mark),
            is_own_vote,
        };
        let line = &mut self.outgoing[place(class)];
        if is_notice {
            let is_free = line.notice.is_none();
            line.notice.get_or_insert(waiting);
            return Ok(is_free);
        }
        let finalized = &self.finalized;
        let size = waiting.bytes.len();
        let is_needed = !is_over(finalized, &waiting);
        let is_put = line.put(waiting, size, |old| {
            let is_old_needed = !is_over(finalized, old);
            // Сообщение решённой высоты нужного не вытесняет.
            let can_go = class == K1 && !old.is_own_vote && (is_needed || !is_old_needed);
            can_go.then_some(u8::from(is_old_needed))
        });
        if let (false, K4 | K5, Some(question)) = (is_put, class, reply_to) {
            self.overload(class, question)?;
        }
        Ok(is_put)
    }

    fn overload(&mut self, class: Class, question: Positive) -> Result<(), Refusal> {
        self.put(Outgoing {
            class,
            method: Method::Overload(Nothing {}),
            reply_to: Some(question),
            mark: 0,
            is_own_vote: false,
        })?;
        Ok(())
    }

    /// Следующий кусок для сокета. Класс выбирают перед каждым куском.
    pub fn next_piece(&mut self) -> Result<Option<Vec<u8>>, Refusal> {
        let class = self.send_turn.next(|class| {
            !self.sending[place(class)].is_empty() || self.outgoing[place(class)].is_ready()
        });
        let Some(class) = class else { return Ok(None) };
        let at = place(class);
        if self.sending[at].is_empty()
            && let Some(waiting) = self.outgoing[at].start()
        {
            self.sent += 1;
            let number = Num::new(self.sent)?;
            let message = Message::read(class, &waiting.bytes)?.numbered(number);
            let answers = message.method().answers();
            if !answers.is_empty() {
                let questions = &mut self.questions[at];
                if questions.len() == QUESTIONS {
                    questions.pop_front();
                }
                questions.push_back(Question {
                    number,
                    mark: waiting.mark,
                    answers,
                });
            }
            self.sending[at] = pieces(class, &message.write())?.collect();
        }
        let piece = self.sending[at].pop_front();
        if self.sending[at].is_empty() {
            self.outgoing[at].finish();
        }
        Ok(piece)
    }

    /// Строки 3–5 приёма. `bytes` — то, что `joiner` только что отдал. Строки 1 и 2 уже прошли.
    pub fn accept(&mut self, joiner: &Joiner, class: Class, bytes: &[u8]) -> Result<(), Closed> {
        // Приветствие после открытия тоже даёт отказ здесь: ни один метод не стоит в его классе.
        let message = Message::read(class, bytes).map_err(Closed::Form)?;
        let envelope = message.envelope();
        let number = envelope.number;
        let unfinished: Vec<u64> = joiner.unfinished().collect();
        self.numbers
            .check(joiner.order(), number.get(), &unfinished)
            .map_err(Closed::Form)?;
        if envelope.chain_id != self.chain_id {
            return Err(Closed::OtherNetwork);
        }
        let method = message.method();
        let code = method.code();
        let is_notice = matches!(method, Method::Overload(_));
        let is_question = !method.answers().is_empty();
        let questions = &mut self.questions[place(class)];
        let question = match envelope.reply_to {
            None => None,
            Some(number) => {
                let found = questions.iter().position(|question| {
                    question.number == number && (is_notice || question.answers.contains(&code))
                });
                // Такого вопроса нет или ответ к нему не подходит.
                let Some(found) = found else { return Ok(()) };
                Some(found)
            }
        };
        let waiting = Waiting {
            bytes: bytes.into(),
            height: height(method),
            mark: question.and_then(|at| questions[at].mark),
            is_own_vote: false,
        };
        let line = &mut self.incoming[place(class)];
        let is_put = if is_notice {
            let is_free = line.notice.is_none();
            line.notice.get_or_insert(waiting);
            is_free
        } else {
            let finalized = &self.finalized;
            line.put(waiting, bytes.len(), |old| {
                is_over(finalized, old).then_some(0)
            })
        };
        if is_put {
            if let Some(at) = question {
                questions.remove(at);
            }
        } else if is_question && matches!(class, K2 | K3 | K4 | K5) {
            // Ответ «перегрузка» на другое сообщение пир отбросит, а единственное место оно займёт.
            self.overload(class, number).map_err(Closed::Form)?;
        }
        Ok(())
    }

    /// Следующее сообщение для вызывающего.
    pub fn receive(&mut self) -> Option<Received> {
        let incoming = &self.incoming;
        let class = self
            .receive_turn
            .next(|class| incoming[place(class)].is_ready())?;
        let (waiting, _) = self.incoming[place(class)].take()?;
        // Те же байты уже прочитал `accept`.
        let message = Message::read(class, &waiting.bytes).expect("сообщение уже прочитано");
        let mark = waiting.mark;
        Some(Received { message, mark })
    }

    /// Вызывающий проверил содержание. Ошибка — сеанс пора закрыть, `false` — отказу К3 не хватило места.
    /// `now` не убывает.
    pub fn judge(
        &mut self,
        received: &Received,
        verdict: Verdict,
        now: Instant,
    ) -> Result<bool, Closed> {
        let why = match verdict {
            Verdict::Good | Verdict::UnknownEpoch => return Ok(true),
            Verdict::NotPermitted => Rejection::Permission,
            Verdict::OtherNetwork => Rejection::Form,
        };
        let message = &received.message;
        match message.class() {
            K3 => {
                let method = Method::Reject(why);
                // На ответ отказом не отвечают.
                if !message.method().answers().contains(&method.code()) {
                    return Ok(true);
                }
                self.put(Outgoing {
                    class: K3,
                    method,
                    reply_to: Some(message.envelope().number),
                    mark: 0,
                    is_own_vote: false,
                })
                .map_err(Closed::Form)
            }
            K4 | K5 => Err(Closed::Wrong),
            _ => {
                self.wrong.push_back(now);
                while self
                    .wrong
                    .front()
                    .is_some_and(|first| now.duration_since(*first) >= WRONG_TERM)
                {
                    self.wrong.pop_front();
                }
                if self.wrong.len() < WRONG {
                    Ok(true)
                } else {
                    Err(Closed::Wrong)
                }
            }
        }
    }
}

/// Паузы между повторами одной отправки: 1, 2, 4, …, 60 с. Когда кончить, решает вызывающий.
#[derive(Default)]
pub struct Pause(u32);

impl Pause {
    /// `chance` — случайное число: оно меняет паузу не больше чем на 10 %.
    pub fn next(&mut self, chance: u64) -> Duration {
        let limit = 60_000;
        let base = limit.min(1_000 << self.0);
        self.0 = 6.min(self.0 + 1);
        Duration::from_millis(limit.min(base * (900 + chance % 201) / 1_000))
    }
}
