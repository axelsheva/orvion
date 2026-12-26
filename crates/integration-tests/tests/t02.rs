//! T02 без комиссии, 14 именованных случаев: docs/d4/a19-verification.md#t02.
//! Случай целиком задаёт имя функции: ветвь, кто применяет первым и остановка D.

use std::ops::ControlFlow;

use integration_tests::observer::{Observer, Slice};
use integration_tests::verdict::{Verdict, conduct};
use ledger::record::{Balances, Basis, Content, Posting};
use ledger::state::{Ledger, Role as State};
use simulator::event::{Event, Step};
use simulator::fates::Mode;
use simulator::input::Input;
use simulator::leader::{Journals, Leader};
use simulator::medium::{Journal, Point};
use simulator::model::Party;
use types::{Code, Label, RecordKind};

const ANSWERS: &str = include_str!("../../../docs/d4/a19-verification-examples.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Branch {
    Commit,
    /// ABORT по сроку.
    Deadline,
    /// ABORT по отказу B.
    Refusal,
}

/// Обязательные остановки D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    O1,
    O2,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    branch: Branch,
    first: Party,
    second: Party,
    stop: Option<Stop>,
}

impl Case {
    fn named(name: &str) -> Self {
        let words: Vec<_> = name.split('_').collect();
        let ["t02", branch, first, "first", stop @ ..] = &words[..] else {
            panic!("имя случая: {name}");
        };
        let branch = match *branch {
            "commit" => Branch::Commit,
            "deadline" => Branch::Deadline,
            "refusal" => Branch::Refusal,
            other => panic!("ветвь {other}"),
        };
        let (first, second) = match *first {
            "a" => (Party::A, Party::B),
            "b" => (Party::B, Party::A),
            other => panic!("сторона {other}"),
        };
        let stop = match stop {
            [] => None,
            ["o1"] => Some(Stop::O1),
            ["o2"] => Some(Stop::O2),
            other => panic!("остановка {other:?}"),
        };
        Self {
            branch,
            first,
            second,
            stop,
        }
    }

    /// Вид сообщения с итогом.
    fn outcome(&self) -> &'static str {
        match self.branch {
            Branch::Commit => "COMMIT",
            Branch::Deadline | Branch::Refusal => "ABORT",
        }
    }

    /// Остатки A и B в конце.
    fn free(&self) -> [u64; 2] {
        match self.branch {
            Branch::Commit => [75, 32],
            Branch::Deadline | Branch::Refusal => [100, 7],
        }
    }

    fn input(&self, name: &str) -> String {
        let outcome = self.outcome();
        // Канал B → D закрыт, поэтому ответа B о применении нет, и D повторяет итог.
        let sends = match (self.branch, self.second, self.stop) {
            (Branch::Deadline, Party::B, Some(Stop::O2)) => 2,
            (Branch::Deadline, Party::B, _) => 3,
            _ => 1,
        };
        let second = self.second.code();
        let later: String = (1..=sends)
            .map(|n| format!("decision key={outcome}:D:{second}:X1:{n} lost=0 delay=2 copy=-\n"))
            .collect();
        let stop = match self.stop {
            None => "",
            Some(Stop::O1) => "fault stop=D record=2 point=1 for=3\n",
            Some(Stop::O2) => "fault stop=D record=4 point=5 for=3\n",
        };
        let sent = match self.stop {
            Some(Stop::O2) => format!(" point5={outcome}:D:{}:X1:1", self.first.code()),
            _ => String::new(),
        };
        let (no_credit, height, closed) = match self.branch {
            Branch::Commit => ("-", "none", ""),
            Branch::Deadline => ("-", "40:51", "fault channel=B:D from=0 to=60\n"),
            Branch::Refusal => ("B", "none", ""),
        };
        let [a, b] = self.free();
        format!(
            "trace_v=1 scenario={} profile=M1 queue=Y1 seed=-\n\
             start A=100 B=7 h=40 nocredit={no_credit}\n\
             height {height}\n\
             op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n\
             {later}{stop}{closed}control silent=K{sent}\n\
             expect X=X1 result={outcome} A={a} B={b} records=2/2/4\n\
             limit steps=5000 ticks=5000\n",
            name.to_uppercase()
        )
    }
}

/// Законченный шаг и журналы A, B и D после него.
struct Turn {
    step: Step,
    journals: [Journal; 3],
}

impl Turn {
    fn now(&self) -> Journals<'_> {
        let [a, b, d] = &self.journals;
        Journals { a, b, d }
    }

    fn counts(&self) -> [usize; 3] {
        let count = |journal: &Journal| journal.accepted().unwrap().len();
        self.journals.each_ref().map(count)
    }

    /// Остатки A и B из свёртки их журналов.
    fn balances(&self, input: &Input) -> [Balances; 2] {
        let [a, b, _] = &self.journals;
        let sides = [("A", input.a, a), ("B", input.b, b)];
        sides.map(|(side, free, journal)| {
            let accepts = !input.no_credit.iter().any(|role| role.code() == side);
            let start = Ledger::participant(Label::new(side).unwrap(), free, accepts).unwrap();
            let records = journal.accepted().unwrap().iter().cloned();
            match start.recover(records).unwrap().role() {
                State::Participant(side) => side.balances,
                State::Decider(_) => unreachable!("журнал участника"),
            }
        })
    }

    /// Свободное и связанное у A, свободное у B.
    fn money(&self, input: &Input) -> [u64; 3] {
        let [a, b] = self.balances(input);
        [a.free, a.reserved, b.free].map(|amount| amount.units())
    }

    /// Проводки применения у A и у B.
    fn applied(&self) -> [Vec<Posting>; 2] {
        let [a, b, _] = &self.journals;
        [a, b].map(|journal| {
            let records = journal.accepted().unwrap().iter();
            let postings = records.filter_map(|record| match &record.content {
                Content::Apply { posting, .. } => Some(*posting),
                _ => None,
            });
            postings.collect()
        })
    }

    /// Итоги у D.
    fn results(&self) -> Vec<Basis> {
        let records = self.journals[2].accepted().unwrap().iter();
        let bases = records.filter_map(|record| match &record.content {
            Content::Result { basis, .. } => Some(basis.clone()),
            _ => None,
        });
        bases.collect()
    }

    /// Итог `kind` дошёл до этой стороны.
    fn brings(&self, kind: &str, side: Party) -> bool {
        self.step.event.name() == kind && self.step.event.target() == side
    }

    fn tick(&self) -> u64 {
        self.step.tick.0.get()
    }
}

struct Played {
    case: Case,
    input: Input,
    turns: Vec<Turn>,
}

fn case(name: &str) -> Played {
    let case = Case::named(name);
    let text = case.input(name);
    let input = Input::read(&text).unwrap();
    let run = conduct(&input, Mode::Replay);
    let trace = run.trace.unwrap();
    assert_eq!(run.verdict, Verdict::Passed, "{trace}");
    assert!(trace.contains(" facts=1/1\n"), "{trace}");

    let mut turns = Vec::new();
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    leader
        .run(|step, now| {
            turns.push(Turn {
                step: step.clone(),
                journals: [now.a, now.b, now.d].map(Journal::clone),
            });
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(turns.len() as u64, run.steps);
    let played = Played { case, input, turns };
    played.check_sends();
    played.check_stop();
    played.check_end();
    played
}

impl Played {
    /// Номер единственного шага, который подходит.
    fn only(&self, fits: impl Fn(&Turn) -> bool) -> usize {
        let mut turns = (0..self.turns.len()).filter(|&n| fits(&self.turns[n]));
        let turn = turns.next().expect("такой шаг есть");
        assert_eq!(turns.next(), None, "такой шаг один");
        turn
    }

    /// Номер шага, в котором сторона применила итог.
    fn applies(&self, side: Party) -> usize {
        self.only(|turn| {
            turn.step.record == Some(RecordKind::Apply) && turn.step.event.target() == side
        })
    }

    /// Сроки всех отправок. K после ответа «X принята» молчит.
    fn check_sends(&self) {
        let Case { branch, second, .. } = self.case;
        for turn in &self.turns {
            for sent in &turn.step.sent {
                let (from, to) = (sent.key.from, sent.key.to);
                let closed = branch == Branch::Deadline
                    && (from, to) == (Party::B, Party::D)
                    && turn.tick() < 60;
                let late = sent.message.kind() == self.case.outcome() && to == second;
                let arrives = (!closed).then(|| turn.tick() + if late { 2 } else { 1 });
                assert_eq!(sent.first.map(|tick| tick.0.get()), arrives, "{sent:?}");
                assert!(sent.second.is_none(), "{sent:?}");
                assert!(from != Party::K || sent.message.kind() == "REQUEST");
            }
        }
        assert!(self.applies(self.case.first) < self.applies(second));
    }

    /// Плановая остановка D: вердикт не замечает ту, что не сработала.
    fn check_stop(&self) {
        let is_stop = |turn: &Turn| turn.step.stop.is_some();
        let is_restart = |turn: &Turn| matches!(turn.step.event, Event::Restart(_));
        let Some(stop) = self.case.stop else {
            // Остановку из имени не потеряли.
            assert!(self.input.scenario.as_str().ends_with("_FIRST"));
            assert!(
                !self
                    .turns
                    .iter()
                    .any(|turn| is_stop(turn) || is_restart(turn))
            );
            return;
        };
        let (from, to) = (self.only(is_stop), self.only(is_restart));
        let (stopped, restart) = (&self.turns[from], &self.turns[to]);
        assert_eq!(stopped.step.event.target(), Party::D);
        assert_eq!(restart.step.event.target(), Party::D);
        assert_eq!(restart.tick(), stopped.tick() + 3);
        let while_down = &self.turns[from..to];
        match stop {
            Stop::O1 => {
                assert_eq!(stopped.step.stop, Some(Point::Nothing));
                assert_eq!(stopped.step.record, None);
                for turn in while_down {
                    assert_eq!(turn.counts(), [1, 1, 1]);
                    assert_eq!(turn.money(&self.input), [75, 25, 7]);
                    assert_eq!(turn.results(), []);
                }
            }
            Stop::O2 => {
                let Case { first, second, .. } = self.case;
                assert_eq!(stopped.step.stop, Some(Point::Sent));
                assert_eq!(stopped.step.record, Some(RecordKind::Result));
                let named = self.input.control.as_ref().unwrap().point5.as_ref();
                let sent: Vec<_> = stopped.step.sent.iter().map(|sent| &sent.key).collect();
                assert_eq!(sent, [named.unwrap()]);
                assert_eq!(sent[0].to, first);
                for turn in while_down {
                    assert_eq!(turn.results().len(), 1);
                }
                assert!(self.applies(first) < to && to < self.applies(second));
                // Ответ первой стороны приходит к стоящему D и пропадает, если канал открыт.
                let closed = self.case.branch == Branch::Deadline && first == Party::B;
                let lost = while_down
                    .iter()
                    .any(|turn| turn.brings("APPLIED", Party::D));
                assert_eq!(lost, !closed);
                // Первая сторона получает итог ещё раз и записи не даёт.
                let kind = self.case.outcome();
                let again = self.turns[to..]
                    .iter()
                    .find(|turn| turn.brings(kind, first));
                assert_eq!(again.expect("итог повторён").step.record, None);
            }
        }
    }

    /// Четыре строки проверки в конце случая.
    fn check_end(&self) {
        let end = self.turns.last().unwrap();
        let basis = match self.case.branch {
            Branch::Commit => Basis::Complete,
            Branch::Deadline => Basis::Deadline,
            Branch::Refusal => Basis::Refusal(Label::new("B").unwrap()),
        };
        assert_eq!(end.results(), std::slice::from_ref(&basis));
        let applied = end.applied();
        assert_eq!(applied.each_ref().map(Vec::len), [1, 1]);
        let mut postings = applied.iter().flatten();
        assert!(postings.clone().all(|p| p.outcome() == basis.outcome()));
        let debits = postings
            .by_ref()
            .filter(|p| matches!(p, Posting::Debit { .. }));
        assert_eq!(
            debits.count(),
            usize::from(self.case.branch == Branch::Commit)
        );
        let [a, b] = self.case.free();
        assert_eq!(end.money(&self.input), [a, 0, b]);
        assert_eq!(end.counts(), [2, 2, 4]);
    }

    /// Ответы Z03 · а и б: docs/d4/a19-verification-examples.md#answers.
    fn check_z03(&self) {
        let written = self.turns.iter().filter(|turn| turn.step.record.is_some());
        let written: Vec<_> = written
            .map(|turn| (turn.step.event.target(), turn.step.record.unwrap()))
            .collect();
        assert_eq!(
            written,
            [
                (Party::D, RecordKind::Bind),
                (Party::A, RecordKind::Prepare),
                (Party::B, RecordKind::Prepare),
                (Party::D, RecordKind::Evidence),
                (Party::D, RecordKind::Evidence),
                (Party::D, RecordKind::Result),
                (Party::A, RecordKind::Apply),
                (Party::B, RecordKind::Apply),
            ]
        );
        let ticks = self.turns.iter().filter(|turn| turn.step.record.is_some());
        let ticks: Vec<_> = ticks.map(|turn| turn.tick().to_string()).collect();
        answers("Z03 · а", &ticks.join(", "));

        let turn = &self.turns[self.applies(Party::A)];
        let observer = Observer::new(&self.input);
        let free: i128 = observer.free(turn.now()).unwrap().iter().sum();
        let way = observer.sum(turn.now()).unwrap() - free;
        let slice = match observer.slice(turn.now()).unwrap() {
            Slice::Pending => "PENDING".to_owned(),
            Slice::Full(sides) => format!("{sides:?}"),
        };
        let counts = turn.counts().map(|count| count.to_string()).join("/");
        answers("Z03 · б", &format!("{counts}. В пути {way}. {slice}"));
    }
}

/// Ответ документа на этот вопрос.
fn answers(question: &str, answer: &str) {
    let row = format!("\n| {question} | {answer} |\n");
    assert!(ANSWERS.contains(&row), "{row}");
}

/// Вход берут из самого имени: имя и случай не расходятся.
macro_rules! cases {
    ($($name:ident $(=> $check:ident)?)*) => {$(
        #[test]
        fn $name() {
            case(stringify!($name))$(.$check())?;
        }
    )*};
}

cases! {
    t02_commit_a_first => check_z03
    t02_commit_a_first_o1
    t02_commit_a_first_o2
    t02_commit_b_first
    t02_commit_b_first_o1
    t02_commit_b_first_o2
    t02_deadline_a_first
    t02_deadline_a_first_o1
    t02_deadline_a_first_o2
    t02_deadline_b_first
    t02_deadline_b_first_o1
    t02_deadline_b_first_o2
    t02_refusal_a_first
    t02_refusal_b_first
}
