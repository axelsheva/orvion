//! Вердикт прогона: docs/d4/a19-verification.md#run. Намеренная подача и клетки — раздел #cells.
//! Кто проводит прогон, отдаёт сюда каждый шаг и конец. Поэтому вердикт проверяют и на данных,
//! которых верный ведущий не даёт.

#[cfg(test)]
mod cells;
#[cfg(test)]
mod table;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::ops::ControlFlow;

use ledger::record::{Balances, Basis, Binding, Content, Record};
use ledger::state::{Ledger, Role as State};
use simulator::event::{self, Event, Halt, Message, Source, Step};
use simulator::fates::Mode;
use simulator::inject::Spoil;
use simulator::input::{Expect, ExtraRequest, Fault, Input, InputError, write_key};
use simulator::leader::{self, Broken, End, Journals, Leader};
use simulator::medium::{self, Journal, Point};
use simulator::model::{MessageKey, Party, Role};
use simulator::sender;
use simulator::trace::Trace;
use types::{Code, Label, Number, OpId, Outcome, RecordKind, Seq};

use crate::classes::Seen;
use crate::measure::journal_length;
use crate::observer::{Check, Given, Observer, Slice};

/// Чем кончился прогон.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Violation,
    Incomplete,
    Invalid(Reason),
}

impl Verdict {
    /// Код выхода.
    pub fn exit(&self) -> u8 {
        match self {
            Self::Passed => 0,
            Self::Violation => 1,
            Self::Incomplete => 2,
            Self::Invalid(_) => 3,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Violation => "violation",
            Self::Incomplete => "incomplete",
            Self::Invalid(_) => "invalid",
        }
    }
}

/// Почему прогону нельзя верить. В трассу причина не входит.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Вход не прочитан.
    Input(InputError),
    /// Вход отверг ведущий.
    Refused(leader::Refusal),
    /// Неизвестное имя в этом поле входа.
    Name(&'static str),
    /// `expect stop=` или `expect code=` стоит не одна.
    Expect,
    Leader(Broken),
    /// Журнал нельзя прочитать. Если шаг назвал ошибку носителя, здесь она.
    Journal(medium::Error),
    /// Первое решение входа, которое прогон не использовал.
    Decision(MessageKey),
    /// До этого шага прогон не дошёл, и процесс не остановился.
    Process(u64),
    /// Правки журнала из входа сделать нельзя.
    Spoil,
    /// Повтор дал другую трассу.
    Trace,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(InputError { line, refusal }) => {
                write!(f, "вход не прочитан, строка {line}: {refusal:?}")
            }
            Self::Refused(refusal) => write!(f, "вход отверг ведущий: {refusal:?}"),
            Self::Name(field) => write!(f, "неизвестное имя в {field}="),
            Self::Expect => write!(f, "expect stop= или code= стоит не одна"),
            Self::Leader(broken) => write!(f, "ошибка ведущего: {broken:?}"),
            Self::Journal(error) => write!(f, "ошибка журнала: {error:?}"),
            Self::Decision(key) => write!(f, "неиспользованное решение {}", write_key(key)),
            Self::Process(step) => write!(f, "прогон не дошёл до остановки процесса {step}"),
            Self::Spoil => write!(f, "неверная правка журнала"),
            Self::Trace => write!(f, "другая трасса"),
        }
    }
}

/// По чему узнают тот же сбой: docs/d4/a19-verification.md#shrink. Причины выше действуют раньше.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// На шаге назван код.
    Step {
        code: Check,
        role: Party,
        record: Option<RecordKind>,
        /// Клетка «Остановка»: событие и состояние.
        cell: Option<(&'static str, &'static str)>,
    },
    Limit,
    /// Ожидаемой остановки или кода не было.
    Absent,
    /// В покое осталась открытая X.
    Open,
    /// Первый ожидаемый факт, которого нет.
    Fact {
        /// Номер строки `request` здесь 0: при сокращении он меняется, и вместо него — `row`.
        expect: Expect,
        row: Option<ExtraRequest>,
        /// Что было вместо факта.
        instead: Option<String>,
    },
}

pub struct Run {
    pub verdict: Verdict,
    /// У «пройден» и «недействителен» сбоя нет.
    pub failure: Option<Failure>,
    /// Число шагов в трассе.
    pub steps: u64,
    /// Имена из [`crate::classes::CLASSES`].
    pub classes: BTreeSet<&'static str>,
    /// Нет, только если вход не прочитан.
    pub trace: Option<String>,
    pub load: Load,
}

/// Чего стоил прогон: docs/d4/a19-verification.md#measure. На вердикт и трассу не влияет.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Load {
    /// Такт последнего шага.
    pub ticks: u64,
    /// Наибольшая очередь.
    pub queue: u64,
    /// Длина записей всех ролей в учебном тексте.
    pub journal: u64,
}

impl Run {
    /// Сверка с повтором того же входа. Трасса остаётся от первого прогона.
    pub fn confirm(mut self, again: &Run) -> Run {
        if self.trace != again.trace {
            self.verdict = Verdict::Invalid(Reason::Trace);
            self.failure = None;
        }
        self
    }
}

/// Прогон по тексту входа.
pub fn run(text: &str, mode: Mode) -> Run {
    match Input::read(text) {
        Ok(input) => conduct(&input, mode),
        Err(error) => Run {
            verdict: Verdict::Invalid(Reason::Input(error)),
            failure: None,
            steps: 0,
            classes: BTreeSet::new(),
            trace: None,
            load: Load::default(),
        },
    }
}

pub fn conduct(input: &Input, mode: Mode) -> Run {
    let mut watch = Watch::new(input);
    let leader = names(input).and_then(|()| Leader::new(input, mode).map_err(Reason::Refused));
    let mut leader = match leader {
        Ok(leader) => leader,
        Err(reason) => return watch.close(Verdict::Invalid(reason), None, None, 0),
    };
    let end = leader.run(|step, journals| watch.step(step, journals));
    let end = end.and_then(|end| {
        Ok(Ended {
            end,
            open: leader.open()?.len(),
            unused: leader.unused()?,
        })
    });
    let load = Load {
        ticks: watch.ticks,
        queue: leader.longest_queue() as u64,
        journal: journal_length(leader.journals()),
    };
    Run {
        load,
        ..watch.finish(end, leader.journals())
    }
}

/// Конец прогона, у которого граница ведущего ясна.
struct Ended {
    end: End,
    /// Сколько пар «роль и X» открыто.
    open: usize,
    unused: Vec<MessageKey>,
}

/// Правки одного журнала. Места считают по настоящему журналу.
#[derive(Default)]
struct Edits {
    /// Места удалённых записей, от 0.
    dropped: BTreeSet<usize>,
    /// Запись и число настоящих записей перед ней.
    added: Vec<(usize, Record)>,
}

impl Edits {
    /// Испорченная копия. `None` — правок нет или настоящий журнал прочитать нельзя.
    fn apply(&self, real: &Journal) -> Option<Journal> {
        if self.dropped.is_empty() && self.added.is_empty() {
            return None;
        }
        let real = real.accepted().ok()?;
        let mut copy = Journal::default();
        for place in 0..=real.len() {
            let added = self.added.iter().filter(|(before, _)| *before == place);
            let kept = real.get(place).filter(|_| !self.dropped.contains(&place));
            for record in added.map(|(_, record)| record).chain(kept) {
                copy.write_until(record.clone(), Point::Committed)
                    .expect("граница копии известна");
            }
        }
        Some(copy)
    }
}

/// Что последний шаг сказал о прогоне.
#[derive(Default)]
struct Last {
    /// Неверная проверка. Остановка не в той клетке — STOP.
    code: Option<Check>,
    /// Роль остановилась. Без кода — там, где ждали.
    halted: bool,
    /// Сбой, если есть код.
    failure: Option<Failure>,
    invalid: Option<Reason>,
}

struct Watch<'a> {
    input: &'a Input,
    observer: Observer,
    trace: Trace,
    steps: u64,
    /// Такт последнего шага.
    ticks: u64,
    /// Правки журналов A, B и D.
    edits: [Edits; 3],
    /// Ответы D, которые дошли до K, по порядку. Намеренных здесь нет.
    replies: Vec<(Source, OpId, &'static str)>,
    seen: Seen,
    last: Last,
}

impl<'a> Watch<'a> {
    fn new(input: &'a Input) -> Self {
        Self {
            input,
            observer: Observer::new(input),
            trace: Trace::default(),
            steps: 0,
            ticks: 0,
            edits: Default::default(),
            replies: Vec::new(),
            seen: Seen::default(),
            last: Last::default(),
        }
    }

    /// Проверяет законченный шаг. «Стоп» — вердикт уже ясен.
    fn step(&mut self, step: &Step, journals: Journals<'_>) -> ControlFlow<()> {
        let found = self.look(step, journals);
        let code = match &found {
            Ok(code) => code.map_or("OK", Check::code),
            Err(_) => "-",
        };
        self.trace.step(step, journals, code);
        self.seen.step(&self.input.ops, step, journals);
        self.steps += 1;
        self.ticks = step.tick.0.get();
        if let Event::Message(key, Message::Reply { source, op_id, .. }) = &step.event
            && key.number != MessageKey::INJECTED
        {
            let name = step.event.name();
            self.replies.push((*source, op_id.clone(), name));
        }
        self.last.halted = step.halt.is_some();
        match found {
            Ok(code) => {
                self.last.code = code;
                self.last.failure = code.map(|code| Failure::Step {
                    code,
                    role: step.event.target(),
                    record: step.record,
                    cell: cell(step, journals),
                });
            }
            Err(reason) => self.last.invalid = Some(reason),
        }
        let Last {
            code,
            halted,
            invalid,
            ..
        } = &self.last;
        if code.is_some() || *halted || invalid.is_some() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn look(&mut self, step: &Step, journals: Journals<'_>) -> Result<Option<Check>, Reason> {
        // Причину называет шаг, наблюдатель знает только, что граница неизвестна.
        let unread = |error| match step.halt {
            Some(Halt::Medium(named)) => Reason::Journal(named),
            _ => Reason::Journal(error),
        };
        if let Event::Spoil(role, spoil) = &step.event {
            self.spoil(*role, spoil, journals)?;
        }
        let Journals { a, b, d } = journals;
        let [copy_a, copy_b, copy_d] =
            [(0, a), (1, b), (2, d)].map(|(place, real)| self.edits[place].apply(real));
        let seen = Journals {
            a: copy_a.as_ref().unwrap_or(a),
            b: copy_b.as_ref().unwrap_or(b),
            d: copy_d.as_ref().unwrap_or(d),
        };
        let cell = self.input.expects.iter().find_map(|expect| match expect {
            Expect::Stop { role, cell } => Some((*role, cell.as_str())),
            _ => None,
        });
        let given = Given {
            stop_expected: cell.is_some(),
            ..Given::default()
        };
        let code = self.observer.check(step, seen, given).map_err(unread)?;
        let elsewhere = step.halt.is_some() && cell.is_some_and(|cell| !hit(step, journals, cell));
        Ok(code.or(elsewhere.then_some(Check::Stop)))
    }

    /// Запоминает правку копии. Содержание записи берут из настоящих журналов.
    fn spoil(&mut self, role: Role, spoil: &Spoil, now: Journals<'_>) -> Result<(), Reason> {
        let (place, real) = match role {
            Role::A => (0, now.a),
            Role::B => (1, now.b),
            Role::D => (2, now.d),
        };
        let real = real.accepted().map_err(Reason::Journal)?;
        let d = now.d.accepted().map_err(Reason::Journal)?;
        let content = match spoil {
            Spoil::Drop(number) => {
                let dropped = &mut self.edits[place].dropped;
                let found = (0..real.len()).find(|n| *n as u64 + 1 == *number);
                return match found {
                    Some(n) if dropped.insert(n) => Ok(()),
                    _ => Err(Reason::Spoil),
                };
            }
            Spoil::Result(x, outcome) => {
                bound(d, x)?;
                let height = d.iter().rev().find_map(|record| match record.content {
                    Content::Height { new, .. } => Some(new),
                    _ => None,
                });
                Content::Result {
                    op_id: x.clone(),
                    basis: match outcome {
                        Outcome::Commit => Basis::Complete,
                        Outcome::Abort => Basis::Deadline,
                    },
                    height: height.unwrap_or(self.input.height),
                }
            }
            Spoil::Refuse(x, reason) => Content::Refuse {
                binding: bound(d, x)?.clone(),
                reason: *reason,
                balances: self.balances(role, real)?,
            },
        };
        let seq = Number::new(real.len() as u64 + 1).and_then(Seq::new);
        let seq = seq.expect("номер записи — номер");
        let record = Record {
            owner: label(role),
            seq,
            prev: seq.prev(),
            content,
        };
        self.edits[place].added.push((real.len(), record));
        Ok(())
    }

    /// Остатки стороны по её записям.
    fn balances(&self, role: Role, records: &[Record]) -> Result<Balances, Reason> {
        let free = if role == Role::A {
            self.input.a
        } else {
            self.input.b
        };
        let accepts = !self.input.no_credit.contains(&role);
        let ledger = Ledger::participant(label(role), free, accepts)
            .and_then(|ledger| ledger.recover(records.iter().cloned()))
            .map_err(|stop| Reason::Journal(medium::Error::Stop(stop)))?;
        match ledger.role() {
            State::Participant(side) => Ok(side.balances(ledger.owner())),
            State::Decider(_) | State::Committee(..) => {
                unreachable!("отказ добавляют только A и B")
            }
        }
    }

    /// Вердикт по концу прогона. `journals` — настоящие журналы после последнего шага.
    fn finish(self, end: Result<Ended, Broken>, journals: Journals<'_>) -> Run {
        let ended = match end {
            Ok(ended) => ended,
            Err(broken) => {
                return self.close(Verdict::Invalid(Reason::Leader(broken)), None, None, 0);
            }
        };
        // D закрывает X по словам сторон, поэтому сверяют и с журналами.
        let full = matches!(self.observer.slice(journals), Ok(Slice::Full(_)));
        let open = ended.open > 0 || !full;
        let facts = self.facts(open, journals).unwrap_or_default();
        let present = facts.iter().filter(|is| **is).count();
        let mut code = self.last.code;
        let expects = &self.input.expects;
        let (verdict, failure) = if let Some(reason) = &self.last.invalid {
            (Verdict::Invalid(reason.clone()), None)
        } else if self.last.halted || code.is_some() {
            // Единственный факт здесь — эта остановка или этот код.
            if awaits(expects) && present == 1 {
                (Verdict::Passed, None)
            } else {
                (Verdict::Violation, self.last.failure.clone())
            }
        } else if ended.end != End::Rest {
            (Verdict::Incomplete, Some(Failure::Limit))
        } else if let Some(reason) = self.untouched(&ended) {
            (Verdict::Invalid(reason), None)
        } else if awaits(expects) {
            if matches!(expects[0], Expect::Stop { .. }) {
                code = Some(Check::Stop);
            }
            (Verdict::Violation, Some(Failure::Absent))
        } else if open {
            (Verdict::Incomplete, Some(Failure::Open))
        } else if let Some(place) = facts.iter().position(|is| !is) {
            let failure = self.fact(&expects[place], journals);
            (Verdict::Incomplete, Some(failure))
        } else {
            (Verdict::Passed, None)
        };
        self.close(verdict, failure, code, present)
    }

    /// Часть входа, до которой прогон в покое не дошёл.
    fn untouched(&self, ended: &Ended) -> Option<Reason> {
        let decision = ended.unused.first().cloned().map(Reason::Decision);
        decision.or_else(|| {
            self.input.faults.iter().find_map(|fault| match *fault {
                Fault::Process(step) if step > self.steps => Some(Reason::Process(step)),
                _ => None,
            })
        })
    }

    /// Какие из ожидаемых фактов есть, по порядку строк.
    fn facts(&self, open: bool, journals: Journals<'_>) -> Result<Vec<bool>, medium::Error> {
        let free = self.observer.free(journals)?;
        let counts = counts(journals)?;
        let d = journals.d.accepted()?;
        let is_present = |expect: &Expect| match expect {
            Expect::Result {
                x,
                result,
                a,
                b,
                records,
            } => {
                outcome(d, x) == Some(*result)
                    && free == [a, b].map(|amount| amount.units().into())
                    && counts == *records
            }
            Expect::RequestReply { request, reply } => {
                let reply = reply.as_ref().map(Label::as_str);
                let mut got = self
                    .replies
                    .iter()
                    .filter(|(source, ..)| *source == Source::Row(*request))
                    .map(|(.., name)| *name)
                    .peekable();
                got.peek().is_some() == reply.is_some() && got.all(|name| Some(name) == reply)
            }
            Expect::OpReply { x, reply } => {
                let first = self
                    .replies
                    .iter()
                    .find(|(source, op_id, _)| *source == Source::Sender && op_id == x);
                first.map(|(.., name)| *name) == reply.as_ref().map(Label::as_str)
            }
            Expect::AllClosed => !open,
            Expect::Stop { .. } => self.last.halted && self.last.code.is_none(),
            Expect::Code(code) => self.last.code.is_some_and(|c| c.code() == code.as_str()),
        };
        Ok(self.input.expects.iter().map(is_present).collect())
    }

    /// Сбой «нет этого факта». Журналы здесь читаются: прогон дошёл до покоя.
    fn fact(&self, expect: &Expect, journals: Journals<'_>) -> Failure {
        let (mut expect, mut row) = (expect.clone(), None);
        let instead = match &mut expect {
            Expect::Result { x, result, .. } => {
                let got = outcome(journals.d.accepted().unwrap_or_default(), x);
                if got == Some(*result) {
                    let free = self.observer.free(journals);
                    Some(format!("{free:?} {:?}", counts(journals)))
                } else {
                    got.map(|outcome| outcome.code().to_owned())
                }
            }
            Expect::RequestReply { request, reply } => {
                let source = Source::Row(*request);
                row = Some(self.input.requests[*request - 1].clone());
                *request = 0;
                let reply = reply.as_ref().map(Label::as_str);
                let mut got = self.replies.iter().filter(|(from, ..)| *from == source);
                let other = got.find(|(.., name)| Some(*name) != reply);
                other.map(|(.., name)| (*name).to_owned())
            }
            Expect::OpReply { x, .. } => {
                let mut got = self.replies.iter();
                let first = got.find(|(from, op_id, _)| *from == Source::Sender && op_id == x);
                first.map(|(.., name)| (*name).to_owned())
            }
            // Их отсутствие в покое — другой сбой.
            Expect::AllClosed | Expect::Stop { .. } | Expect::Code(_) => None,
        };
        Failure::Fact {
            expect,
            row,
            instead,
        }
    }

    /// Последняя строка трассы: docs/d4/a19-verification.md#trace.
    fn close(
        self,
        verdict: Verdict,
        failure: Option<Failure>,
        code: Option<Check>,
        present: usize,
    ) -> Run {
        let last = format!(
            "verdict={} exit={} code={} steps={} facts={present}/{}",
            verdict.name(),
            verdict.exit(),
            code.map_or("-", Check::code),
            self.steps,
            self.input.expects.len(),
        );
        Run {
            verdict,
            failure,
            steps: self.steps,
            classes: self.seen.classes,
            trace: Some(self.trace.finish(self.input, &last)),
            load: Load::default(),
        }
    }
}

fn label(role: Role) -> Label {
    Label::new(role.code()).expect("код роли — метка")
}

/// Ждёт ли вход остановку или код. Такая строка `expect` одна.
fn awaits(expects: &[Expect]) -> bool {
    matches!(expects, [Expect::Stop { .. } | Expect::Code(_)])
}

/// Число записей A, B и D.
fn counts(journals: Journals<'_>) -> Result<[u64; 3], medium::Error> {
    let Journals { a, b, d } = journals;
    Ok([a.accepted()?, b.accepted()?, d.accepted()?].map(|journal| journal.len() as u64))
}

/// Итог X у D.
fn outcome(d: &[Record], x: &OpId) -> Option<Outcome> {
    d.iter().find_map(|record| match &record.content {
        Content::Result { op_id, basis, .. } if op_id == x => Some(basis.outcome()),
        _ => None,
    })
}

fn bound<'a>(d: &'a [Record], x: &OpId) -> Result<&'a Binding, Reason> {
    let found = d.iter().find_map(|record| match &record.content {
        Content::Bind { binding, .. } if binding.op_id == *x => Some(binding),
        _ => None,
    });
    found.ok_or(Reason::Spoil)
}

/// Имена, которые форма входа не проверяет: docs/d4/a19-verification.md#input-lines.
fn names(input: &Input) -> Result<(), Reason> {
    let point5 = input.control.iter().filter_map(|c| c.point5.as_ref());
    let decisions = input.decisions.iter().map(|(key, _)| ("decision", key));
    let mut keys = decisions.chain(point5.map(|key| ("point5", key)));
    if let Some((field, _)) = keys.find(|(_, key)| !event::MESSAGES.contains(&key.kind.as_str())) {
        return Err(Reason::Name(field));
    }
    for expect in &input.expects {
        let (field, known) = match expect {
            Expect::Code(code) => ("code", Check::from_code(code.as_str()).is_ok()),
            Expect::RequestReply { reply, .. } | Expect::OpReply { reply, .. } => {
                let known = |name: &Label| event::answer(name.as_str()).is_some();
                ("reply", reply.as_ref().is_none_or(known))
            }
            Expect::Stop { role, cell } => {
                let (event, state) = cell.split_once(':').expect("форму проверил вход");
                let known = event::MESSAGES.contains(&event) || event::INTERNAL.contains(&event);
                ("cell", known && states(*role).contains(&state))
            }
            Expect::Result { .. } | Expect::AllClosed => continue,
        };
        if !known {
            return Err(Reason::Name(field));
        }
    }
    let alone = |expect: &Expect| awaits(std::slice::from_ref(expect));
    if input.expects.len() > 1 && input.expects.iter().any(alone) {
        return Err(Reason::Expect);
    }
    Ok(())
}

/// Состояния роли в именах клеток: docs/d4/a19-verification.md#cells.
fn states(role: Party) -> &'static [&'static str] {
    match role {
        Party::A | Party::B => &["NONE", "READY", "REFUSED", "COMMIT", "ABORT"],
        Party::D => &["NONE", "WAIT", "COMMIT", "ABORT"],
        Party::K => &["SAVED", "ACCEPTED", "KNOWN", "DONE", "CLOSED"],
    }
}

/// Остановилась ли роль в этой клетке, ничего не записав и не отправив.
fn hit(step: &Step, journals: Journals<'_>, (role, expected): (Party, &str)) -> bool {
    step.event.target() == role
        && cell(step, journals) == expected.split_once(':')
        && step.record.is_none()
        && step.sent.is_empty()
}

/// Событие и состояние, в котором роль остановилась. У события без X состояние — «-».
fn cell(step: &Step, journals: Journals<'_>) -> Option<(&'static str, &'static str)> {
    let state = match (step.halt.as_ref()?, step.event.x()) {
        (Halt::Sender(state), _) => match state {
            sender::State::Saved => "SAVED",
            sender::State::Accepted => "ACCEPTED",
            sender::State::Known { .. } => "KNOWN",
            sender::State::Done(_) => "DONE",
            sender::State::Closed => "CLOSED",
        },
        (Halt::Ledger(_), Some(x)) => recorded(step.event.target(), x, journals),
        (Halt::Ledger(_), None) => "-",
        (Halt::Medium(_), _) => return None,
    };
    Some((step.event.name(), state))
}

/// Состояние X у роли по её принятым записям. Шаг с остановкой записи не даёт,
/// поэтому это и состояние до него.
fn recorded(role: Party, x: &OpId, journals: Journals<'_>) -> &'static str {
    let journal = match role {
        Party::A => journals.a,
        Party::B => journals.b,
        Party::D | Party::K => journals.d,
    };
    last_state(journal.accepted().unwrap_or_default(), x)
}

/// Состояние X после этих записей одной роли.
fn last_state(records: &[Record], x: &OpId) -> &'static str {
    let mut states = records.iter().filter_map(|record| match &record.content {
        Content::Bind { binding, .. } => Some((&binding.op_id, "WAIT")),
        Content::Result { op_id, basis, .. } => Some((op_id, basis.outcome().code())),
        Content::Prepare { binding, .. } => Some((&binding.op_id, "READY")),
        Content::Refuse { binding, .. } => Some((&binding.op_id, "REFUSED")),
        Content::Apply { op_id, posting } => Some((op_id, posting.outcome().code())),
        _ => None,
    });
    let last = states.rfind(|(op_id, _)| *op_id == x);
    last.map_or("NONE", |(_, state)| state)
}
