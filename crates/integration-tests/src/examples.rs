//! Эталоны A10 в коде. Входы и ответы — docs/d3/a10-examples.md, таблицы читают прямо оттуда:
//! своей копии ответов нет. Шаг называют словами документа, поэтому незнакомая строка роняет тест.

use std::ops::ControlFlow;

use ledger::message::ToDecider;
use ledger::record::{Balances, Basis, Content, Record, Verdict as Answer};
use ledger::state::{Ledger, Role as State};
use simulator::event::{Event, Message, Step};
use simulator::fates::Mode;
use simulator::input::Input;
use simulator::leader::{Journals, Leader};
use simulator::medium::Journal;
use simulator::model::{Party, Role};
use types::{Code, Label, OpId, Outcome};

use crate::observer::{Observer, Slice};
use crate::verdict::{Failure, Run, Verdict, conduct};

const DOC: &str = include_str!("../../../docs/d3/a10-examples.md");

/// X документа.
const X: &str = "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
/// S спрашивают до итога, S2 — после обоих применений.
const S: &str = "request tick=5 method=STATUS key=S X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
const S2: &str = "request tick=20 method=STATUS key=S2 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
/// Второе свидетельство приходит после ответа на S.
const B_AFTER_S: &str = "decision key=PREPARED:B:D:X1:1 lost=0 delay=6 copy=-\n";
const B_LOST: &str = "decision key=PREPARED:B:D:X1:1 lost=1 delay=1 copy=-\n";
/// K статуса сам не спрашивает.
const SILENT: &str = "control silent=K\n";
const S_PENDING: &str = "expect request=1 reply=PENDING\n";

/// Законченный шаг и журналы после него.
struct Turn {
    step: Step,
    journals: [Journal; 3],
}

struct Played {
    input: Input,
    run: Run,
    turns: Vec<Turn>,
}

/// Прогон с вердиктом и тот же прогон по шагам. `height` и `no_credit` — поля входа.
fn play(name: &str, height: &str, no_credit: &str, body: &[&str]) -> Played {
    let text = format!(
        "trace_v=1 scenario={name} profile=M1 queue=Y1 seed=-\n\
         start A=100 B=7 h=40 nocredit={no_credit}\nheight {height}\n{}limit steps=5000 ticks=5000\n",
        body.concat()
    );
    let input = Input::read(&text).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    let run = conduct(&input, Mode::Replay);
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
    assert_eq!(run.steps, turns.len() as u64);
    Played { input, run, turns }
}

/// То же, и прогон пройден: все строки `expect` и все проверки верны.
fn passed(name: &str, height: &str, no_credit: &str, body: &[&str]) -> Played {
    let played = play(name, height, no_credit, body);
    let last = played.run.trace.as_ref().unwrap().lines().last();
    assert_eq!(played.run.verdict, Verdict::Passed, "{last:?}");
    played
}

impl Turn {
    /// Запись этого шага.
    fn record(&self) -> Option<&Record> {
        self.step.record?;
        let journal = match self.step.event.target() {
            Party::A => &self.journals[0],
            Party::B => &self.journals[1],
            Party::D | Party::K => &self.journals[2],
        };
        journal.accepted().unwrap().last()
    }

    /// Событие с новой записью словами документа. X не называют: в этих эталонах она одна.
    fn event(&self) -> Option<String> {
        let record = self.record()?;
        let who = record.owner.as_str();
        Some(match &record.content {
            Content::Bind { .. } => format!("{who} привязал X"),
            Content::Read { key, .. } => {
                format!("{who} записал ответ на {}", key.request_id.as_str())
            }
            Content::Evidence {
                participant,
                verdict,
                ..
            } => match verdict {
                Answer::Prepared => format!("{who} учёл PREPARED от {}", participant.as_str()),
                Answer::Refused(_) => format!("{who} учёл отказ {}", participant.as_str()),
            },
            Content::Height { new, .. } => format!("{who} записал высоту {}", new.0.get()),
            Content::Result { basis, .. } => format!("{who} записал {}", outcome(basis)),
            Content::Prepare { .. } => format!("{who} записал подготовку"),
            Content::Refuse { .. } => format!("{who} записал отказ"),
            Content::Apply { posting, .. } => {
                format!("{who} применил {}", posting.outcome().code())
            }
            Content::Link { .. } | Content::Deny { .. } => panic!("этой записи в эталонах нет"),
        })
    }
}

/// Итог словами документа.
fn outcome(basis: &Basis) -> &'static str {
    match basis {
        Basis::Complete => "COMMIT",
        Basis::Refusal(_) => "ABORT по отказу",
        Basis::Deadline => "ABORT по сроку",
    }
}

impl Played {
    /// Остатки A и B из свёртки их журналов.
    fn balances(&self, journals: &[Journal; 3]) -> [Balances; 2] {
        let sides = [(Role::A, self.input.a), (Role::B, self.input.b)];
        let mut journals = journals.iter();
        sides.map(|(role, free)| {
            let accepts = !self.input.no_credit.contains(&role);
            let start = Ledger::participant(Label::new(role.code()).unwrap(), free, accepts);
            let records = journals.next().unwrap().accepted().unwrap();
            let now = start.unwrap().recover(records.iter().cloned()).unwrap();
            match now.role() {
                State::Participant(side) => side.balances,
                State::Decider(_) => unreachable!("журнал участника"),
            }
        })
    }

    /// Строка таблицы без номера шага.
    fn row(&self, event: String, journals: &[Journal; 3]) -> Vec<String> {
        let [a, b] = self.balances(journals);
        let counts = journals.each_ref().map(|j| j.accepted().unwrap().len());
        let [at_a, at_b, at_d] = journals;
        let now = Journals {
            a: at_a,
            b: at_b,
            d: at_d,
        };
        let observer = Observer::new(&self.input);
        let free = [a.free, b.free].map(|amount| i128::from(amount.units()));
        assert_eq!(observer.free(now).unwrap(), free, "{event}");
        let sum = observer.sum(now).unwrap();
        let slice = match observer.slice(now).unwrap() {
            Slice::Pending => "PENDING".to_owned(),
            Slice::Full([a, b]) => format!("{a} и {b}"),
        };
        vec![
            event,
            counts.map(|count| count.to_string()).join("/"),
            free[0].to_string(),
            a.reserved.units().to_string(),
            free[1].to_string(),
            // Комиссии в M1 нет, поэтому остальное — в пути.
            (sum - free[0] - free[1]).to_string(),
            sum.to_string(),
            slice,
        ]
    }

    /// Все события с записью по порядку.
    fn events(&self) -> Vec<String> {
        self.turns.iter().filter_map(Turn::event).collect()
    }

    /// Первый шаг, который подходит.
    fn first(&self, fits: impl Fn(&Turn) -> bool) -> usize {
        self.turns.iter().position(fits).expect("такой шаг есть")
    }

    /// Шаг, который дал это событие.
    fn at(&self, event: &str) -> usize {
        self.first(|turn| turn.event().as_deref() == Some(event))
    }

    /// Свободное и связанное у A и свободное у B после этого шага.
    fn money(&self, turn: usize) -> [u64; 3] {
        let [a, b] = self.balances(&self.turns[turn].journals);
        [a.free, a.reserved, b.free].map(|amount| amount.units())
    }

    /// Номер PREPARED, который учли в этом шаге, среди отправок этой стороны.
    fn counted(&self, event: &str) -> u64 {
        match &self.turns[self.at(event)].step.event {
            Event::Message(key, _) => key.number,
            other => panic!("{other:?}"),
        }
    }
}

/// Строки единственной таблицы раздела. Заголовок сверяют целиком.
fn table(section: &str, head: &[&str]) -> Vec<Vec<String>> {
    let start = format!("\n### {section}\n");
    let (_, rest) = DOC.split_once(&start).expect("раздел есть в документе");
    let (section, _) = rest.split_once("\n### ").unwrap_or((rest, ""));
    let mut rows = section
        .lines()
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            let cells = line.trim_matches('|').split('|');
            cells.map(|cell| cell.trim().to_owned()).collect::<Vec<_>>()
        });
    assert_eq!(rows.next().unwrap(), head);
    rows.skip(1).collect()
}

/// Сверяет прогон с таблицей E01–E06. `named` — событие без записи, у которого есть своя строка.
fn compare(played: &Played, section: &str, name: &str, named: impl Fn(&Turn) -> Option<String>) {
    let head = [
        "Шаг",
        "Событие",
        "a/b/d",
        "A свободно",
        "A связано",
        "B свободно",
        "В пути",
        "Сверка",
        "Новый полный срез",
    ];
    // В общей таблице строки другого эталона пропускают.
    let own = format!("{name} · ");
    let expected: Vec<_> = table(section, &head)
        .into_iter()
        .filter_map(|mut row| {
            let step = row[0].strip_prefix(&own).unwrap_or(&row[0]).to_owned();
            row[0] = step;
            (!row[0].starts_with('E')).then_some(row)
        })
        .collect();
    let start = played.row("Старт".into(), &Default::default());
    let steps = played.turns.iter().filter_map(|turn| {
        let event = turn.event().or_else(|| named(turn))?;
        Some(played.row(event, &turn.journals))
    });
    let seen: Vec<_> = std::iter::once(start)
        .chain(steps)
        .enumerate()
        .map(|(number, mut row)| {
            row.insert(0, number.to_string());
            row
        })
        .collect();
    assert_eq!(seen, expected);
}

#[test]
fn e01_commit_is_applied_by_a_first() {
    let later = "decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/6\n";
    let s2 = "expect request=2 reply=COMMIT\n";
    let body = [X, S, S2, B_AFTER_S, later, SILENT, result, S_PENDING, s2];
    let played = passed("E01", "none", "-", &body);
    compare(&played, "E01 и E02. COMMIT", "E01", |_| None);
}

#[test]
fn e02_commit_is_applied_by_b_first() {
    let later = "decision key=COMMIT:D:A:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/6\n";
    let s2 = "expect request=2 reply=COMMIT\n";
    let body = [X, S, S2, B_AFTER_S, later, SILENT, result, S_PENDING, s2];
    let played = passed("E02", "none", "-", &body);
    compare(&played, "E01 и E02. COMMIT", "E02", |_| None);
}

#[test]
fn e03_abort_by_the_deadline_is_applied_by_a_first() {
    let later = "decision key=ABORT:D:B:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=ABORT A=100 B=7 records=2/2/6\n";
    let s2 = "expect request=2 reply=ABORT\n";
    let body = [X, S, S2, B_LOST, later, SILENT, result, S_PENDING, s2];
    let played = passed("E03", "10:51", "-", &body);
    compare(&played, "E03 и E04. ABORT по сроку", "E03", |_| {
        None
    });
}

#[test]
fn e04_abort_by_the_deadline_is_applied_by_b_first() {
    let later = "decision key=ABORT:D:A:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=ABORT A=100 B=7 records=2/2/6\n";
    let s2 = "expect request=2 reply=ABORT\n";
    let body = [X, S, S2, B_LOST, later, SILENT, result, S_PENDING, s2];
    let played = passed("E04", "10:51", "-", &body);
    compare(&played, "E03 и E04. ABORT по сроку", "E04", |_| {
        None
    });
}

#[test]
fn e05_the_recipient_refuses() {
    // A отвечает раньше, чем B получит запрос.
    let asked = "decision key=PREPARE:D:B:X1:1 lost=0 delay=4 copy=-\n";
    let later = "decision key=ABORT:D:B:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=ABORT A=100 B=7 records=2/2/4\n";
    let played = passed("E05", "none", "B", &[X, later, asked, SILENT, result]);
    compare(&played, "E05. Отказ B", "E05", |_| None);
    let refused = &played.turns[played.at("B записал отказ")];
    let Content::Refuse { reason, .. } = &refused.record().unwrap().content else {
        panic!("отказ");
    };
    assert_eq!(reason.code(), "RECIPIENT");
}

#[test]
fn e06_a_late_request_after_abort_writes_nothing() {
    let late = "decision key=PREPARE:D:B:X1:1 lost=0 delay=12 copy=-\n";
    let later = "decision key=ABORT:D:A:X1:1 lost=0 delay=9 copy=-\n";
    let result = "expect X=X1 result=ABORT A=100 B=7 records=2/1/4\n";
    let played = passed("E06", "10:51", "-", &[X, later, late, SILENT, result]);
    let is_late = |turn: &Turn| {
        turn.step.event.name() == "PREPARE"
            && turn.step.event.target() == Party::B
            && turn.record().is_none()
    };
    compare(
        &played,
        "E06. ABORT стороне без подготовки",
        "E06",
        |turn| is_late(turn).then(|| "B получил поздний запрос подготовки".into()),
    );
    let answer = &played.turns[played.first(is_late)].step.sent;
    assert_eq!(kinds(answer), ["APPLIED"]);
    let Message::ToDecider(ToDecider::Applied { outcome, .. }) = &answer[0].message else {
        panic!("ответ о применении");
    };
    assert_eq!(*outcome, Outcome::Abort);
}

/// Виды отправленных сообщений.
fn kinds(sent: &[simulator::event::Sent]) -> Vec<&'static str> {
    sent.iter().map(|sent| sent.message.kind()).collect()
}

#[test]
fn e07_a_the_recipient_repeats_prepared_after_a_stop() {
    // Запись принята, ответ не ушёл.
    let stop = "fault stop=B record=1 point=4 for=3\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n";
    let played = passed("E07A", "none", "-", &[X, stop, SILENT, result]);
    let stopped = &played.turns[played.at("B записал подготовку")].step;
    assert!(stopped.stop.is_some() && stopped.sent.is_empty());
    let restarted = played.first(|turn| turn.step.event.name() == "RESTART");
    let repeated = played.first(|turn| {
        turn.step.number > restarted as u64 + 1
            && turn.step.event.name() == "PREPARE"
            && turn.step.event.target() == Party::B
    });
    let answer = &played.turns[repeated];
    assert_eq!(kinds(&answer.step.sent), ["PREPARED"]);
    assert!(answer.record().is_none());
    assert_eq!(answer.journals[1].accepted().unwrap().len(), 1);
}

/// E07 · б и E08: одно списание, один итог.
fn is_paid_once(played: &Played) {
    let events = played.events();
    let count = |event: &str| events.iter().filter(|seen| *seen == event).count();
    for event in [
        "A записал подготовку",
        "A применил COMMIT",
        "D записал COMMIT",
    ] {
        assert_eq!(count(event), 1, "{event}");
    }
    assert_eq!(played.money(played.turns.len() - 1), [75, 0, 32]);
}

#[test]
fn e07_b_the_decider_stops_before_both_answers() {
    // Оба PREPARED в пути с такта 2 до такта 30. D стоит с такта 26 до такта 29.
    let slow_a = "decision key=PREPARED:A:D:X1:1 lost=0 delay=28 copy=-\n";
    let slow_b = "decision key=PREPARED:B:D:X1:1 lost=0 delay=28 copy=-\n";
    let stop = "fault stop=D event=2 point=1 for=3\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n";
    let body = [X, slow_a, slow_b, stop, SILENT, result];
    let played = passed("E07B", "none", "-", &body);
    let expected = [
        "D привязал X",
        "A записал подготовку",
        "B записал подготовку",
        "D учёл PREPARED от A",
        "D учёл PREPARED от B",
        "D записал COMMIT",
        "A применил COMMIT",
        "B применил COMMIT",
    ];
    assert_eq!(played.events(), expected);
    let restarted = played.first(|turn| turn.step.event.name() == "RESTART");
    let stopped = played.first(|turn| turn.step.stop.is_some());
    assert!(played.at("B записал подготовку") < stopped && stopped < restarted);
    assert!(restarted < played.at("D учёл PREPARED от A"));
    for side in ["A", "B"] {
        assert_eq!(played.counted(&format!("D учёл PREPARED от {side}")), 1);
    }
    assert_eq!(played.money(played.at("D записал COMMIT") - 1), [75, 25, 7]);
    is_paid_once(&played);
}

#[test]
fn e08_the_outcome_survives_the_deadline_and_a_stop() {
    // D стоит с такта 8 до такта 11: итог ушёл только A. B получит его на такте 12.
    let stop = "fault stop=D record=5 point=5 for=3\n";
    let control = "control silent=K point5=COMMIT:D:A:X1:1\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/6\n";
    let body = [X, S, B_AFTER_S, stop, control, result, S_PENDING];
    let played = passed("E08", "12:60", "-", &body);
    let expected = [
        "D привязал X",
        "A записал подготовку",
        "B записал подготовку",
        "D учёл PREPARED от A",
        "D записал ответ на S",
        "D учёл PREPARED от B",
        "D записал COMMIT",
        "A применил COMMIT",
        "D записал высоту 60",
        "B применил COMMIT",
    ];
    assert_eq!(played.events(), expected);
    let restarted = played.first(|turn| turn.step.event.name() == "RESTART");
    assert!(played.at("A применил COMMIT") < restarted);
    assert!(restarted < played.at("D записал высоту 60"));
    let stopped = &played.turns[played.at("D записал COMMIT")].step;
    assert!(stopped.stop.is_some());
    let sent = &stopped.sent[..];
    assert_eq!(kinds(sent), ["COMMIT"]);
    assert_eq!(sent[0].key.to, Party::A);
    is_paid_once(&played);
}

/// До потери кворума D записал высоту 50, а PREPARED от B ещё в пути.
const BEFORE_LOSS: [&str; 5] = [
    "D привязал X",
    "A записал подготовку",
    "B записал подготовку",
    "D учёл PREPARED от A",
    "D записал высоту 50",
];

/// Прогон E13: события с записью и сколько из них было до потери кворума и до возврата.
fn quorum(played: &Played) -> [usize; 2] {
    let events = |name: &str| {
        let place = played
            .turns
            .iter()
            .position(|t| t.step.event.name() == name);
        let turns = &played.turns[..place.unwrap_or(played.turns.len())];
        turns.iter().filter_map(Turn::event).count()
    };
    [events("QUORUM_DOWN"), events("QUORUM_UP")]
}

#[test]
fn e13_a_without_a_quorum_nothing_is_decided() {
    // Своих часов у модели нет: ждут до предела прогона.
    let slow = "decision key=PREPARED:B:D:X1:1 lost=0 delay=7 copy=-\n";
    let loss = "fault quorum=D from=5 to=6000\n";
    let body = [X, slow, loss, SILENT, "expect closed=ALL\n"];
    let played = play("E13A", "4:50", "-", &body);
    assert_eq!(played.run.verdict, Verdict::Incomplete);
    assert_eq!(played.run.failure, Some(Failure::Limit));
    assert_eq!(played.events(), BEFORE_LOSS);
    assert_eq!(quorum(&played), [5, 5]);
    // A до конца спрашивает об итоге и сама ничего не решает.
    let asks =
        |turn: &Turn| turn.step.event.target() == Party::A && kinds(&turn.step.sent) == ["QUERY"];
    let last = played.turns.iter().rposition(asks).unwrap();
    assert!(played.turns[last].step.tick.0.get() > 4900);
    assert_eq!(played.money(played.turns.len() - 1), [75, 25, 7]);
}

#[test]
fn e13_b_the_answer_is_counted_first_after_the_quorum_returns() {
    let slow = "decision key=PREPARED:B:D:X1:1 lost=0 delay=7 copy=-\n";
    let loss = "fault quorum=D from=5 to=8\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/5\n";
    let played = passed("E13B", "4:50", "-", &[X, slow, loss, SILENT, result]);
    let after = [
        "D учёл PREPARED от B",
        "D записал COMMIT",
        "A применил COMMIT",
        "B применил COMMIT",
    ];
    assert_eq!(played.events(), [&BEFORE_LOSS[..], &after].concat());
    assert_eq!(quorum(&played), [5, 5]);
    // То самое сообщение, которое было в пути, а не ответ на повтор.
    assert_eq!(played.counted("D учёл PREPARED от B"), 1);
}

#[test]
fn e13_v_the_height_is_written_first_after_the_quorum_returns() {
    let slow = "decision key=PREPARED:B:D:X1:1 lost=0 delay=10 copy=-\n";
    let loss = "fault quorum=D from=5 to=8\n";
    let result = "expect X=X1 result=ABORT A=100 B=7 records=2/2/5\n";
    let body = [X, slow, loss, SILENT, result];
    let played = passed("E13V", "4:50,9:51", "-", &body);
    let after = [
        "D записал высоту 51",
        "D записал ABORT по сроку",
        "A применил ABORT",
        "B применил ABORT",
    ];
    assert_eq!(played.events(), [&BEFORE_LOSS[..], &after].concat());
    assert_eq!(quorum(&played), [5, 5]);
}

/// Операция E14: X — первая, Y — вторая. Обе подают на такте 0.
fn pay(x: &str, from: &str, to: &str, amount: u64) -> String {
    let key = x.replace('X', "K");
    format!(
        "op X={x} from={from} to={to} m={amount} fee=0 fee_base=0 fee_limit=0 T=50 replay_key={key} tick=0\n"
    )
}

/// Сверяет прогон со строкой таблицы E14. `refused` — кто и по какой X отказал.
fn compete(letter: &str, height: &str, ops: [String; 2], fates: &str, refused: &[(&str, &str)]) {
    let head = [
        "Вход",
        "Подготовка X",
        "Подготовка Y",
        "Итог X",
        "Итог Y",
        "A и B",
    ];
    let name = format!("E14 · {letter}");
    let rows = table("E14. Конкурирующие расходы", &head);
    let expected = rows.into_iter().find(|row| row[0] == name);
    let ops = ops.concat();
    let body = [&ops, fates, SILENT, "expect closed=ALL\n"];
    let played = passed("E14", height, "-", &body);
    let journals = &played.turns.last().unwrap().journals;
    let [a, b, d] = journals.each_ref().map(|j| j.accepted().unwrap());

    let ids = ["X1", "X2"].map(|x| OpId(Label::new(x).unwrap()));
    let mut who = Vec::new();
    let answers = ids.each_ref().map(|x| {
        let mut words = "PREPARED".to_owned();
        for (side, journal) in [("A", a), ("B", b)] {
            let mut answers = journal.iter().filter_map(|record| match &record.content {
                Content::Prepare { binding, .. } if binding.op_id == *x => Some(None),
                Content::Refuse {
                    binding, reason, ..
                } if binding.op_id == *x => Some(Some(reason.code())),
                _ => None,
            });
            let answer = answers.next().expect("сторона ответила");
            assert!(answers.next().is_none(), "ответ один");
            if let Some(reason) = answer {
                who.push((side, x.0.as_str()));
                words = format!("Отказ {reason}");
            }
        }
        words
    });
    let outcomes = ids.each_ref().map(|x| {
        let mut results = d.iter().filter_map(|record| match &record.content {
            Content::Result { op_id, basis, .. } if op_id == x => Some(outcome(basis)),
            _ => None,
        });
        let result = results.next().expect("итог есть");
        assert!(results.next().is_none(), "итог один");
        result.to_owned()
    });
    let [free_a, _, free_b] = played.money(played.turns.len() - 1);
    let mut seen = vec![name];
    seen.extend(answers);
    seen.extend(outcomes);
    seen.push(format!("{free_a} и {free_b}"));
    assert_eq!(Some(seen), expected);
    assert_eq!(who, refused);
    // Отказ — не первый ответ стороны: другую X она обработала раньше.
    for (side, x) in refused {
        let journal = if *side == "A" { a } else { b };
        let Content::Prepare { binding, .. } = &journal[0].content else {
            panic!("первый ответ — PREPARED");
        };
        assert_ne!(binding.op_id.0.as_str(), *x);
    }
}

/// Обе от A к B.
fn both(x: u64, y: u64) -> [String; 2] {
    [pay("X1", "A", "B", x), pay("X2", "A", "B", y)]
}

#[test]
fn e14_a_both_payments_fit() {
    compete("а", "none", both(25, 25), "", &[]);
}

#[test]
fn e14_b_the_first_payment_leaves_too_little() {
    compete("б", "none", both(80, 25), "", &[("A", "X2")]);
}

#[test]
fn e14_v_the_order_at_the_sender_decides() {
    // Запрос по X приходит к A после запроса по Y.
    let later = "decision key=PREPARE:D:A:X1:1 lost=0 delay=2 copy=-\n";
    compete("в", "none", both(80, 25), later, &[("A", "X1")]);
}

#[test]
fn e14_g_neither_payment_passes() {
    compete("г", "10:51", both(80, 25), B_LOST, &[("A", "X2")]);
}

#[test]
fn e14_d_payments_in_opposite_directions_fit() {
    let ops = [pay("X1", "A", "B", 25), pay("X2", "B", "A", 5)];
    compete("д", "none", ops, "", &[]);
}

#[test]
fn e14_e_money_on_the_way_cannot_be_spent() {
    // B отвечает по Y до применения X: зачисления ещё нет.
    let ops = [pay("X1", "A", "B", 25), pay("X2", "B", "A", 30)];
    compete("е", "none", ops, "", &[("B", "X2")]);
}
