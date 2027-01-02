//! Эталоны A10 в коде. Входы и ответы — docs/d3/a10-examples.md, таблицы читают прямо оттуда:
//! своей копии ответов нет. Шаг называют словами документа, поэтому незнакомая строка роняет тест.

use std::ops::ControlFlow;

use ledger::message::ToDecider;
use ledger::record::{Balances, Basis, Content, Posting, Record, Verdict as Answer};
use ledger::state::{Ledger, Role as State};
use simulator::event::{Event, Message, Source, Step};
use simulator::fates::Mode;
use simulator::inject::Spoil;
use simulator::input::{Input, Refusal};
use simulator::leader::{Journals, Leader};
use simulator::medium::{Journal, Point};
use simulator::model::{Party, Role};
use types::{Code, FormError, Intent, Label, OpId, Outcome, Profile, RecordKind};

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
    play_text(&trace(name, height, no_credit, body))
}

fn trace(name: &str, height: &str, no_credit: &str, body: &[&str]) -> String {
    format!(
        "trace_v=1 scenario={name} profile=M1 queue=Y1 seed=-\n\
         start A=100 B=7 h=40 nocredit={no_credit}\nheight {height}\n{}limit steps=5000 ticks=5000\n",
        body.concat()
    )
}

fn play_text(text: &str) -> Played {
    let input = Input::read(text).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    let run = conduct(&input, Mode::Replay);
    let turns = steps(&input);
    assert_eq!(run.steps, turns.len() as u64);
    Played { input, run, turns }
}

/// Все шаги входа до покоя или предела.
fn steps(input: &Input) -> Vec<Turn> {
    let mut turns = Vec::new();
    let mut leader = Leader::new(input, Mode::Replay).unwrap();
    leader
        .run(|step, now| {
            turns.push(Turn {
                step: step.clone(),
                journals: [now.a, now.b, now.d].map(Journal::clone),
            });
            ControlFlow::Continue(())
        })
        .unwrap();
    turns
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
            Content::Link { key, .. } => format!("{who} связал {}", key.request_id.as_str()),
            Content::Deny { .. } => format!("{who} записал отказ приёма"),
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
                State::Participant(side) => side.balances(now.owner()),
                State::Decider(_) | State::Committee(..) => unreachable!("журнал участника"),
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
            Slice::Full([a, b]) => format!("{} и {}", digits(a), digits(b)),
        };
        let accrued = a.accrued_fee.units();
        let mut row = vec![
            event,
            counts.map(|count| count.to_string()).join("/"),
            digits(free[0]),
            digits(a.reserved.units()),
            digits(free[1]),
        ];
        if self.input.profile == Profile::M3 {
            row.extend([digits(accrued), digits(a.burned.units())]);
        }
        // Остальное — в пути. Сожжённого в сверке уже нет.
        let way = sum - free[0] - free[1] - i128::from(accrued);
        row.extend([digits(way), digits(sum), slice]);
        row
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

    /// Принятые записи A, B и D в конце прогона.
    fn records(&self) -> [&[Record]; 3] {
        let last = &self.turns.last().unwrap().journals;
        last.each_ref().map(|journal| journal.accepted().unwrap())
    }

    /// Кто и почему отказал по X. Обе стороны ответили по одному разу.
    fn refusal(&self, x: &str) -> Option<(&'static str, &'static str)> {
        let [a, b, _] = self.records();
        let mut refused = [("A", a), ("B", b)]
            .into_iter()
            .filter_map(|(side, journal)| {
                let mut answers = journal.iter().filter_map(|record| match &record.content {
                    Content::Prepare { binding, .. } if binding.op_id.0.as_str() == x => Some(None),
                    Content::Refuse {
                        binding, reason, ..
                    } if binding.op_id.0.as_str() == x => Some(Some(reason.code())),
                    _ => None,
                });
                let answer = answers.next().expect("сторона ответила");
                assert!(answers.next().is_none(), "ответ один");
                answer.map(|reason| (side, reason))
            });
        let first = refused.next();
        assert!(refused.next().is_none(), "отказала одна сторона");
        first
    }

    /// Итог X словами документа.
    fn result(&self, x: &str) -> &'static str {
        let [_, _, d] = self.records();
        let mut results = d.iter().filter_map(|record| match &record.content {
            Content::Result { op_id, basis, .. } if op_id.0.as_str() == x => Some(outcome(basis)),
            _ => None,
        });
        let result = results.next().expect("итог есть");
        assert!(results.next().is_none(), "итог один");
        result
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
    let (section, _) = rest.split_once("\n#").unwrap_or((rest, ""));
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

/// Строка таблицы раздела с этим именем входа.
fn line(section: &str, head: &[&str], name: &str) -> Vec<String> {
    let mut rows = table(section, head).into_iter();
    rows.find(|row| row[0] == name)
        .expect("строка есть в документе")
}

/// Сверяет прогон с таблицей E01–E06 или E17–E19. `named` — событие без записи, у которого есть своя строка.
fn compare(played: &Played, section: &str, name: &str, named: impl Fn(&Turn) -> Option<String>) {
    let mut head = vec!["Шаг", "Событие", "a/b/d"];
    head.extend(["A свободно", "A связано", "B свободно"]);
    if played.input.profile == Profile::M3 {
        head.extend(["Начислено", "Сожжено"]);
    }
    head.extend(["В пути", "Сверка", "Новый полный срез"]);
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

/// Доли под таблицей E17 и E18. Роль их не считает: они следуют из записей PREPARE и APPLY у A.
fn compare_shares(played: &Played) {
    let (_, rest) = DOC.split_once("\n### E17 и E18. Платный COMMIT\n").unwrap();
    let (section, _) = rest.split_once("\n### ").unwrap();
    let [a, _, _] = played.records();
    let [
        Content::Prepare { binding, .. },
        Content::Apply {
            posting: Posting::Debit {
                accrued, burned, ..
            },
            ..
        },
    ] = [&a[0].content, &a[1].content]
    else {
        panic!("{a:?}");
    };
    let [fee, base, accrued, burned] =
        [binding.fee, binding.fee_base, *accrued, *burned].map(|amount| amount.units());
    let [pool, validators] = [base - burned, fee - base];
    let said = format!(
        "\nНачислено {accrued}: {pool} на распределение и {validators} валидаторам. Списано {fee} "
    );
    assert!(section.contains(&said), "{said}");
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
    let [a, b, _] = journals.each_ref().map(|j| j.accepted().unwrap());

    let ids = ["X1", "X2"];
    let mut who = Vec::new();
    let answers = ids.map(|x| match played.refusal(x) {
        None => "PREPARED".to_owned(),
        Some((side, reason)) => {
            who.push((side, x));
            format!("Отказ {reason}")
        }
    });
    let outcomes = ids.map(|x| played.result(x).to_owned());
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

/// Ответ D словами документа.
fn reply(turn: &Turn) -> &'static str {
    let mut replies = turn.step.sent.iter().filter(|sent| sent.key.to == Party::K);
    let kind = replies.next().expect("D ответил").message.kind();
    assert!(replies.next().is_none(), "ответ один");
    match kind {
        "ACCEPTED" => "X принята",
        "FORM" => "Отказ формы у D",
        kind => kind,
    }
}

/// Повторный или другой запрос по X1.
fn ask(tick: u64, method: &str, key: &str, amount: &str, map: u64) -> String {
    let fee = if method == "STATUS" { "-" } else { "0" };
    format!(
        "request tick={tick} method={method} key={key} X=X1 m={amount} map={map} auth=1 fee={fee} fee_base={fee}\n"
    )
}

/// X документа с другой суммой и тактом подачи.
fn sum(amount: &str, tick: u64) -> String {
    X.replace("m=25", &format!("m={amount}"))
        .replace("tick=0", &format!("tick={tick}"))
}

#[test]
fn e09_every_request_gets_its_answer() {
    // Подачи идут по порядку документа. Номер 2 — сама операция.
    let rows = [
        ask(0, "REQUEST", "RX1", "25", 4),
        ask(4, "REQUEST", "RX1", "25", 5),
        ask(5, "STATUS", "S", "-", 5),
        ask(20, "STATUS", "S", "-", 5),
        ask(22, "STATUS", "S2", "-", 5),
        ask(24, "REQUEST", "RX1", "26", 5),
        ask(26, "REQUEST", "R2", "25", 5),
    ]
    .concat();
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/7\n";
    let body = [&sum("25", 2), &rows, B_AFTER_S, SILENT, result];
    let played = passed("E09", "none", "-", &body);
    let is_request =
        |turn: &&Turn| matches!(&turn.step.event, Event::Message(_, Message::Request { .. }));
    let requests: Vec<_> = played.turns.iter().filter(is_request).collect();
    assert_eq!(requests.len(), 8);
    for (number, turn) in (1..).zip(&requests) {
        let written = match turn.record().map(|record| &record.content) {
            None => "Нет",
            Some(Content::Bind { .. }) => "Да, привязка",
            Some(Content::Read { .. }) => "Да",
            Some(Content::Link { .. }) => "Да, связь запроса",
            other => panic!("{other:?}"),
        };
        let name = format!("E09 · {number}");
        let head = ["Вход", "Ответ", "Новая запись"];
        let expected = line("E07–E09. Остановки и запросы", &head, &name);
        assert_eq!([&name, reply(turn), written], expected[..]);
    }
    // S подают до итога, его повтор — после COMMIT у обеих сторон.
    let place = |n: usize| requests[n - 1].step.number as usize - 1;
    assert!(place(4) < played.at("D записал COMMIT"));
    assert!(played.at("B применил COMMIT") < place(5));
}

/// Строка E10 или E11: ответ на подготовку, итог и остатки.
fn bounds(name: &str) -> [String; 3] {
    let head = [
        "Вход",
        "Ответ на подготовку",
        "Итог",
        "A и B после применения",
    ];
    let row = line("E10 и E11. Границы суммы", &head, name);
    [row[1].clone(), row[2].clone(), row[3].clone()]
}

/// Число так, как его пишет документ: разряды через пробел.
fn digits(units: impl ToString) -> String {
    let text = units.to_string();
    let groups = text.as_bytes().rchunks(3).rev();
    let groups: Vec<_> = groups.map(|g| std::str::from_utf8(g).unwrap()).collect();
    groups.join(" ")
}

/// Два остатка словами документа.
fn pair(money: [u64; 3]) -> String {
    let [a, _, b] = money;
    format!("{} и {}", digits(a), digits(b))
}

/// Одна X на границе суммы.
fn bound(name: &str, start: &str, amount: &str) {
    let played = run(name, start, &sum(amount, 0));
    let answer = match played.refusal("X1") {
        None => "PREPARED".to_owned(),
        Some((side, reason)) => format!("{side}: отказ {reason}"),
    };
    let money = pair(played.money(played.turns.len() - 1));
    assert_eq!([answer, played.result("X1").into(), money], bounds(name));
}

/// Прогон до покоя с другим началом: `start` — остатки A и B.
fn run(name: &str, start: &str, ops: &str) -> Played {
    let label = name.split(' ').next().unwrap();
    let text = trace(label, "none", "-", &[ops, SILENT, "expect closed=ALL\n"]);
    let played = play_text(&text.replace("A=100 B=7", start));
    assert_eq!(played.run.verdict, Verdict::Passed);
    played
}

/// Сумма, которой у намерения не бывает: отказ формы даёт чтение K1, D запроса не получает.
fn unreadable(name: &str, amount: &str, error: FormError) {
    let chain = Label::new("N").unwrap();
    let read = |amount: &str| {
        let line = format!("N/1/TRANSFER/A/B/{amount}/50/K1/0/Standard/MODEL/1");
        Intent::read(&line, &chain, Profile::M1)
    };
    assert_eq!(read(amount), Err(error));
    for near in ["1", "999999999999"] {
        assert_eq!(
            read(near).unwrap().fields().amount.units().to_string(),
            near
        );
    }
    let text = trace(
        "E10",
        "none",
        "-",
        &[&sum(amount, 0), "expect closed=ALL\n"],
    );
    let refusal = Input::read(&text).unwrap_err().refusal;
    assert_eq!(refusal, Refusal::Value("m"));
    let [answer, result, money] = bounds(name);
    assert_eq!(answer, "Отказ формы у D");
    assert_eq!(result, "Нет, X не привязана");
    assert_eq!(money, pair([100, 0, 7]));
}

#[test]
fn e10_a_zero_is_not_an_amount() {
    unreadable("E10 · а", "0", FormError::Zero);
}

#[test]
fn e10_b_a_negative_number_is_not_an_amount() {
    unreadable("E10 · б", "-1", FormError::Number);
}

#[test]
fn e10_v_one_unit_is_paid() {
    bound("E10 · в", "A=100 B=7", "1");
}

#[test]
fn e10_g_the_whole_balance_is_paid() {
    bound("E10 · г", "A=100 B=7", "100");
}

#[test]
fn e10_d_one_unit_more_is_refused() {
    bound("E10 · д", "A=100 B=7", "101");
}

#[test]
fn e10_e_an_amount_above_the_limit_is_not_read() {
    unreadable("E10 · е", "1000000000000", FormError::Number);
}

#[test]
fn e10_zh_the_same_right_is_refused_and_the_key_stays_free() {
    let same = sum("25", 0).replace("to=B", "to=A");
    let next = sum("25", 10).replace("X=X1", "X=X2");
    let answer = "expect op=X1 reply=FORM\n";
    let result = "expect X=X2 result=COMMIT A=75 B=32 records=2/2/4\n";
    let body = [&same, &next, SILENT, answer, result];
    let played = passed("E10J", "none", "-", &body);
    let asked = played.first(|turn| turn.step.event.name() == "REQUEST");
    let turn = &played.turns[asked];
    let empty = |journal: &Journal| journal.accepted().unwrap().is_empty();
    assert!(turn.journals.iter().all(empty));
    let seen = [
        reply(turn).to_owned(),
        "Нет, X не привязана. `replay_key` свободен".into(),
        pair(played.money(asked)),
    ];
    assert_eq!(seen, bounds("E10 · ж"));
}

#[test]
fn e11_a_the_recipient_reaches_the_limit() {
    bound("E11 · а", "A=10 B=999999999994", "5");
}

#[test]
fn e11_b_the_recipient_refuses_above_the_limit() {
    bound("E11 · б", "A=10 B=999999999994", "6");
}

#[test]
fn e11_v_an_expected_credit_counts_in_the_limit() {
    let ops = both(3, 3).concat();
    let played = run("E11 · в", "A=10 B=999999999994", &ops);
    assert_eq!(played.refusal("X1"), None);
    let (side, reason) = played.refusal("X2").unwrap();
    let seen = [
        format!("X: PREPARED. Y: у {side} отказ {reason}"),
        format!("X: {}. Y: {}", played.result("X1"), played.result("X2")),
        pair(played.money(played.turns.len() - 1)),
    ];
    assert_eq!(seen, bounds("E11 · в"));
    // B ответил сначала по X, затем по Y, и оба раза до любого итога.
    let prepared = played.at("B записал подготовку");
    let refused = played.at("B записал отказ");
    let result = played.first(|turn| {
        matches!(
            turn.record().map(|r| &r.content),
            Some(Content::Result { .. })
        )
    });
    assert!(prepared < refused && refused < result);
}

/// Строка E12: свидетельство B и итог.
fn deadline(name: &str) -> [String; 2] {
    let head = ["Вход", "Свидетельство B", "Итог"];
    let row = line("E12 и E13. Срок", &head, name);
    [row[1].clone(), row[2].clone()]
}

/// Случай E12: на какой высоте учли A и B. `no_credit` — право, которое не принимает зачисления.
fn in_time(letter: &str, height: &str, no_credit: &str, body: &[&str], counted: [Option<u64>; 2]) {
    let end = [SILENT, "expect closed=ALL\n"];
    let played = passed("E12", height, no_credit, &[body, &end].concat());
    let [_, b, d] = played.records();
    let heights = ["A", "B"].map(|side| {
        d.iter().find_map(|record| match &record.content {
            Content::Evidence {
                participant,
                height,
                ..
            } if participant.as_str() == side => Some(height.0.get()),
            _ => None,
        })
    });
    assert_eq!(heights, counted);
    let evidence = if heights[1].is_some() {
        "Учтено"
    } else {
        "Не учтено"
    };
    let result = played.result("X1");
    assert_eq!([evidence, result], deadline(&format!("E12 · {letter}"))[..]);
    let refuses = matches!(b[0].content, Content::Refuse { .. });
    assert_eq!(refuses, no_credit == "B");
    let money = if result == "COMMIT" {
        [75, 0, 32]
    } else {
        [100, 0, 7]
    };
    assert_eq!(played.money(played.turns.len() - 1), money);
    let came = played.first(|turn| {
        let event = &turn.step.event;
        matches!(event, Event::Message(key, _) if (key.from, key.to) == (Party::B, Party::D))
    });
    if heights[1].is_none() {
        // Не потеряно, а пришло поздно: после записи высоты и до итога.
        assert!(played.at("D записал высоту 51") < came);
        assert!(came < played.at("D записал ABORT по сроку"));
        assert!(played.turns[came].record().is_none());
    }
    if letter == "г" {
        let events = played.events();
        let from = events.iter().position(|e| e == "D учёл PREPARED от B");
        let order = ["D записал высоту 51", "D записал COMMIT"];
        assert_eq!(events[from.unwrap() + 1..][..2], order);
    }
}

/// Свидетельство B доходит до D с этой задержкой, на такте 2 + `delay`.
fn from_b(kind: &str, delay: u64) -> String {
    format!("decision key={kind}:B:D:X1:1 lost=0 delay={delay} copy=-\n")
}

#[test]
fn e12_a_evidence_before_the_deadline_counts() {
    let late = from_b("PREPARED", 7);
    in_time("а", "4:49", "-", &[X, &late], [Some(40), Some(49)]);
}

#[test]
fn e12_b_evidence_at_the_deadline_counts() {
    let late = from_b("PREPARED", 7);
    in_time("б", "4:50", "-", &[X, &late], [Some(40), Some(50)]);
}

#[test]
fn e12_v_evidence_after_the_deadline_does_not_count() {
    // Высота и свидетельство на такте 4, проверка итога — после них.
    let late = from_b("PREPARED", 2);
    in_time("в", "4:51", "-", &[X, &late], [Some(40), None]);
}

#[test]
fn e12_g_counted_evidence_outlives_the_deadline() {
    // D стоит сразу после учёта. Высоту 51 подают снова, она раньше проверки итога.
    let late = from_b("PREPARED", 7);
    let stop = "fault stop=D record=4 point=4 for=2\n";
    in_time(
        "г",
        "4:50,10:51",
        "-",
        &[X, &late, stop],
        [Some(40), Some(50)],
    );
}

#[test]
fn e12_d_a_refusal_at_the_deadline_counts() {
    let late = from_b("REFUSED", 7);
    in_time("д", "4:50", "B", &[X, &late], [Some(40), Some(50)]);
}

#[test]
fn e12_e_a_refusal_after_the_deadline_does_not_count() {
    let late = from_b("REFUSED", 2);
    in_time("е", "4:51", "B", &[X, &late], [Some(40), None]);
}

#[test]
fn e12_zh_a_request_after_the_deadline_is_denied() {
    let answer = "expect op=X1 reply=EXPIRED\n";
    let played = passed("E12", "1:51", "-", &[&sum("25", 2), SILENT, answer]);
    assert_eq!(
        played.events(),
        ["D записал высоту 51", "D записал отказ приёма"]
    );
    let asked = &played.turns[played.at("D записал отказ приёма")];
    let seen = [
        format!("Нет. Ответ на R: {}", reply(asked)),
        "Нет, X не привязана".into(),
    ];
    assert_eq!(seen, deadline("E12 · ж"));
    assert_eq!(played.money(played.turns.len() - 1), [100, 0, 7]);
}

#[test]
fn e12_z_everything_at_the_deadline_is_in_time() {
    let x = sum("25", 2);
    in_time("з", "1:50", "-", &[&x], [Some(50), Some(50)]);
    let played = passed("E12", "1:50", "-", &[&x, SILENT, "expect closed=ALL\n"]);
    assert!(played.at("D записал высоту 50") < played.at("D привязал X"));
}

/// D останавливают в каждой из пяти точек на одной записи, затем тот же запрос подают снова.
/// `answers` — ответ на вторую строку, когда записи не было и когда она была.
fn five_points(
    name: &str,
    height: &str,
    body: [&str; 2],
    kind: RecordKind,
    stop: u64,
    answers: [&str; 2],
) {
    let [input, rows] = body;
    for point in 1..=5 {
        let written = point >= 4;
        let second = answers[usize::from(written)];
        let first = if point == 5 { second } else { "-" };
        let fault = format!("fault stop=D record={stop} point={point} for=3\n");
        let expect = format!("expect request=1 reply={first}\nexpect request=2 reply={second}\n");
        let played = passed("STOP", height, "-", &[input, rows, &fault, SILENT, &expect]);
        let trace = played.run.trace.as_ref().unwrap();
        let asked: Vec<_> = trace
            .lines()
            .filter(|l| l.starts_with("request "))
            .collect();
        let key = |line: &str| {
            line.split(' ')
                .find(|w| w.starts_with("key="))
                .map(str::to_owned)
        };
        assert_eq!(asked.len(), 2);
        assert!(key(asked[0]).is_some() && key(asked[0]) == key(asked[1]));

        let count = |turn: &Turn| {
            let d = turn.journals[2].accepted().unwrap();
            d.iter().filter(|r| r.content.kind() == kind).count()
        };
        let stopped = &played.turns[played.first(|turn| turn.step.stop.is_some())];
        let source = match &stopped.step.event {
            Event::Message(_, Message::Request { source, .. }) => source,
            other => panic!("{other:?}"),
        };
        assert_eq!(*source, Source::Row(1), "D стоит на первой строке");
        let points = [
            Point::Nothing,
            Point::TornBody,
            Point::WholeBody,
            Point::Committed,
            Point::Sent,
        ];
        assert_eq!(stopped.step.stop, Some(points[point - 1]));
        assert_eq!(
            count(stopped),
            usize::from(written),
            "{name}, точка {point}"
        );
        assert_eq!(
            count(played.turns.last().unwrap()),
            1,
            "{name}, точка {point}"
        );
        println!("остановка D: {name}, запись {}, точка {point}", kind.code());
    }
}

#[test]
fn e09_4_a_stop_on_a_read_keeps_one_answer() {
    let input = [X, "decision key=PREPARED:B:D:X1:1 lost=0 delay=12 copy=-\n"];
    // Второй раз S подают после COMMIT: новое чтение видит итог, повтор — прежний ответ.
    let rows = ask(5, "STATUS", "S", "-", 5) + &ask(40, "STATUS", "S", "-", 5);
    let answers = ["COMMIT", "PENDING"];
    let body = [input[0], &(rows + input[1])];
    five_points("E09 · 4", "none", body, RecordKind::Read, 3, answers);
}

#[test]
fn e09_8_a_stop_on_a_link_keeps_one_answer() {
    let rows = ask(20, "REQUEST", "R2", "25", 5) + &ask(40, "REQUEST", "R2", "25", 5);
    let answers = ["ACCEPTED"; 2];
    five_points("E09 · 8", "none", [X, &rows], RecordKind::Link, 5, answers);
}

#[test]
fn e12_zh_a_stop_on_a_denial_keeps_one_answer() {
    // Операцию подают после обеих строк: иначе отказ приёма мог бы записать запрос самой K.
    let rows = ask(2, "REQUEST", "RX1", "25", 5) + &ask(40, "REQUEST", "RX1", "25", 5);
    let answers = ["EXPIRED"; 2];
    five_points(
        "E12 · ж",
        "1:51",
        [&sum("25", 60), &rows],
        RecordKind::Deny,
        2,
        answers,
    );
}

/// Запись без остатков: что записано и по какой X.
fn brief(record: &Record) -> String {
    let x = |op_id: &OpId| op_id.0.as_str().to_owned();
    match &record.content {
        Content::Bind { binding, .. } => format!("BIND {}", x(&binding.op_id)),
        Content::Deny { op_id, .. } => format!("DENY {}", x(op_id)),
        Content::Prepare { binding, .. } => format!("PREPARE {}", x(&binding.op_id)),
        Content::Refuse { binding, .. } => format!("REFUSE {}", x(&binding.op_id)),
        Content::Apply { op_id, posting } => {
            format!("{} {}", posting.outcome().code(), x(op_id))
        }
        Content::Evidence {
            op_id,
            participant,
            verdict,
            ..
        } => {
            let said = match verdict {
                Answer::Prepared => "PREPARED",
                Answer::Refused(_) => "REFUSED",
            };
            format!("{} {said} {}", participant.as_str(), x(op_id))
        }
        Content::Height { new, .. } => format!("HEIGHT {}", new.0.get()),
        Content::Result { op_id, basis, .. } => format!("{}: {}", x(op_id), outcome(basis)),
        other => panic!("{other:?}"),
    }
}

/// Полный состав журналов A, B и D после шага.
fn set(turn: &Turn) -> [Vec<String>; 3] {
    let journals = turn.journals.each_ref();
    journals.map(|journal| journal.accepted().unwrap().iter().map(brief).collect())
}

const SETS: [&str; 5] = ["Вход", "Достижим", "В пути", "Сверка", "Новый полный срез"];

/// Достижимый набор E16: прогон проходит через него и кончается вердиктом «пройден».
fn reachable(letter: &str, height: &str, no_credit: &str, body: &[&str], wanted: [&[&str]; 3]) {
    let end = [SILENT, "expect closed=ALL\n"];
    let played = passed("E16", height, no_credit, &[body, &end].concat());
    let turn = &played.turns[played.first(|turn| set(turn) == wanted)];
    let row = played.row(String::new(), &turn.journals);
    let [_, _, _, reserved, _, way, sum, slice] = &row[..] else {
        panic!("{row:?}");
    };
    let way = if played.input.ops.len() == 2 {
        // Связано у A только по Y: её итога ещё нет.
        let [way, y] = [way, reserved].map(|text| text.parse::<u64>().unwrap());
        format!("{} по X и {y} по Y", way - y)
    } else {
        way.clone()
    };
    let name = format!("E16 · {letter}");
    let expected = line("E16. Наборы записей", &SETS, &name);
    assert_eq!([&name, "Да", &way, sum, slice], expected[..]);
}

#[test]
fn e16_a_only_the_binding() {
    reachable("а", "none", "-", &[X], [&[], &[], &["BIND X1"]]);
}

#[test]
fn e16_b_only_the_recipient_is_prepared() {
    let late = "decision key=PREPARE:D:A:X1:1 lost=0 delay=5 copy=-\n";
    let wanted: [&[&str]; 3] = [&[], &["PREPARE X1"], &["BIND X1"]];
    reachable("б", "none", "-", &[X, late], wanted);
}

#[test]
fn e16_v_the_refusal_is_not_counted_yet() {
    let late = from_b("REFUSED", 5);
    let d = ["BIND X1", "A PREPARED X1"];
    let wanted: [&[&str]; 3] = [&["PREPARE X1"], &["REFUSE X1"], &d];
    reachable("в", "none", "B", &[X, &late], wanted);
}

#[test]
fn e16_e_the_sender_has_its_money_back_first() {
    let later = "decision key=ABORT:D:B:X1:1 lost=0 delay=9 copy=-\n";
    let a = ["PREPARE X1", "ABORT X1"];
    let d = [
        "BIND X1",
        "A PREPARED X1",
        "HEIGHT 51",
        "X1: ABORT по сроку",
    ];
    let wanted: [&[&str]; 3] = [&a, &["PREPARE X1"], &d];
    reachable("е", "5:51", "-", &[X, B_LOST, later], wanted);
}

#[test]
fn e16_i_two_operations_are_on_the_way() {
    // По Y учтён только PREPARED от B, поэтому итога по ней нет.
    let later = "decision key=COMMIT:D:B:X1:1 lost=0 delay=9 copy=-\n";
    let slow = "decision key=PREPARED:A:D:X2:1 lost=0 delay=15 copy=-\n";
    let ops = both(25, 25).concat();
    let a = ["PREPARE X1", "PREPARE X2", "COMMIT X1"];
    let b = ["PREPARE X1", "PREPARE X2"];
    let d = [
        "BIND X1",
        "BIND X2",
        "A PREPARED X1",
        "B PREPARED X1",
        "B PREPARED X2",
        "X1: COMMIT",
    ];
    reachable("и", "none", "-", &[&ops, slow, later], [&a, &b, &d]);
}

/// Недостижимый набор E16: верный прогон и правка копии журнала на такте 8.
fn unreachable_set(letter: &str, height: &str, fates: &str, edit: &str, wanted: [&[&str]; 3]) {
    passed(
        "E16",
        height,
        "-",
        &[X, fates, SILENT, "expect closed=ALL\n"],
    );

    let inject = format!("inject tick=8 {edit}\n");
    let body = [X, fates, &inject, SILENT, "expect code=SET\n"];
    let input = Input::read(&trace("E16", height, "-", &body)).unwrap();
    let run = conduct(&input, Mode::Replay);
    assert_eq!(run.verdict, Verdict::Passed);
    // Прогон кончился на шаге правки: код назван там.
    let turns = steps(&input);
    let turn = &turns[run.steps as usize - 1];
    let Event::Spoil(role, spoil) = &turn.step.event else {
        panic!("{:?}", turn.step.event);
    };
    let mut copy = set(turn);
    let side = [Role::A, Role::B, Role::D].iter().position(|r| r == role);
    let journal = &mut copy[side.unwrap()];
    match spoil {
        Spoil::Drop(number) => drop(journal.remove(*number as usize - 1)),
        Spoil::Result(x, Outcome::Abort) => {
            journal.push(format!("{}: {}", x.0.as_str(), outcome(&Basis::Deadline)));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(copy, wanted);
    let name = format!("E16 · {letter}");
    let expected = line("E16. Наборы записей", &SETS, &name);
    assert_eq!([&name, "Нет. Остановка", "—", "—", "—"], expected[..]);
}

#[test]
fn e16_g_an_applied_commit_without_an_outcome() {
    let later = "decision key=COMMIT:D:B:X1:1 lost=0 delay=9 copy=-\n";
    let a = ["PREPARE X1", "COMMIT X1"];
    let d = ["BIND X1", "A PREPARED X1", "B PREPARED X1"];
    unreachable_set(
        "г",
        "none",
        later,
        "to=D body=DROP:4",
        [&a, &["PREPARE X1"], &d],
    );
}

#[test]
fn e16_d_a_commit_with_one_prepared() {
    let later = "decision key=COMMIT:D:A:X1:1 lost=0 delay=9 copy=-\n\
                 decision key=COMMIT:D:B:X1:1 lost=0 delay=9 copy=-\n";
    let d = ["BIND X1", "A PREPARED X1", "X1: COMMIT"];
    let wanted: [&[&str]; 3] = [&["PREPARE X1"], &["PREPARE X1"], &d];
    unreachable_set("д", "none", later, "to=D body=DROP:3", wanted);
}

#[test]
fn e16_zh_an_applied_commit_without_a_preparation() {
    let later = "decision key=COMMIT:D:A:X1:1 lost=0 delay=9 copy=-\n";
    let d = ["BIND X1", "A PREPARED X1", "B PREPARED X1", "X1: COMMIT"];
    let wanted: [&[&str]; 3] = [&["PREPARE X1"], &["COMMIT X1"], &d];
    unreachable_set("ж", "none", later, "to=B body=DROP:1", wanted);
}

#[test]
fn e16_z_an_abort_by_the_deadline_at_the_deadline() {
    let late = from_b("PREPARED", 20);
    let d = [
        "BIND X1",
        "A PREPARED X1",
        "HEIGHT 50",
        "X1: ABORT по сроку",
    ];
    let wanted: [&[&str]; 3] = [&["PREPARE X1"], &["PREPARE X1"], &d];
    unreachable_set("з", "4:50", &late, "to=D body=ADD:RESULT:X1:ABORT", wanted);
}

/// Операция M3: 2 500 от A к B, комиссия 14 с базой 11.
fn paid(x: &str, limit: u64, tick: u64) -> String {
    format!(
        "op X={x} from=A to=B m=2500 fee=14 fee_base=11 fee_limit={limit} T=50 replay_key=K1 tick={tick}\n"
    )
}

/// Прогон T02-FEE: своё имя в трассе и профиль M3.
fn t02_fee(name: &str, height: &str, body: &[&str]) -> Played {
    let label = format!("T02_FEE_{name}");
    let text = trace(&label, height, "-", body)
        .replace("profile=M1", "profile=M3")
        .replace("A=100 B=7", "A=10000 B=700");
    let played = play_text(&text);
    assert_eq!(played.run.verdict, Verdict::Passed);
    let trace = played.run.trace.as_ref().unwrap();
    assert!(trace.contains(&format!(" scenario={label} profile=M3 ")));
    played
}

const PAID: &str = "expect X=X1 result=COMMIT A=7486 B=3200 records=2/2/4\n";

#[test]
fn e17_a_paid_commit_is_applied_by_a_first() {
    // Каждой стороне итог приходит дважды.
    let twice = "decision key=COMMIT:D:A:X1:1 lost=0 delay=1 copy=4\n\
                 decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=5\n";
    let body = [&paid("X1", 14, 0), twice, SILENT, PAID];
    let played = t02_fee("E17", "none", &body);
    compare(&played, "E17 и E18. Платный COMMIT", "E17", |_| {
        None
    });
    compare_shares(&played);
    for side in [Party::A, Party::B] {
        let is_commit =
            |turn: &Turn| turn.step.event.name() == "COMMIT" && turn.step.event.target() == side;
        let commits: Vec<_> = (0..played.turns.len())
            .filter(|&place| is_commit(&played.turns[place]))
            .collect();
        let [first, second] = commits[..] else {
            panic!("{commits:?}");
        };
        assert!(played.turns[first].record().is_some());
        assert!(played.turns[second].record().is_none());
        let [before, after] =
            [second - 1, second].map(|place| played.balances(&played.turns[place].journals));
        assert_eq!(before, after);
    }
    let end = played.row(String::new(), &played.turns.last().unwrap().journals);
    assert_eq!(end[1..8], ["2/2/4", "7 486", "0", "3 200", "9", "5", "0"]);
}

#[test]
fn e18_a_paid_commit_is_applied_by_b_first() {
    let later = "decision key=COMMIT:D:A:X1:1 lost=0 delay=2 copy=-\n";
    let body = [&paid("X1", 14, 0), later, SILENT, PAID];
    let played = t02_fee("E18", "none", &body);
    compare(&played, "E17 и E18. Платный COMMIT", "E18", |_| {
        None
    });
    compare_shares(&played);
}

#[test]
fn e19_a_paid_abort_returns_everything() {
    let later = "decision key=ABORT:D:B:X1:1 lost=0 delay=2 copy=-\n";
    let result = "expect X=X1 result=ABORT A=10000 B=700 records=2/2/4\n";
    let body = [&paid("X1", 14, 0), B_LOST, later, SILENT, result];
    let played = t02_fee("E19", "10:51", &body);
    compare(&played, "E19. Платный ABORT", "E19", |_| None);
}

#[test]
fn e20_the_fee_limit_and_the_replacement() {
    // X — X1, Y — X2. A получает оба запроса подготовки на такте 14, Y раньше.
    let cheap = |tick: u64, key: &str| {
        format!(
            "request tick={tick} method=REQUEST key={key} X=X1 m=2500 map=5 auth=1 fee=13 fee_base=10\n"
        )
    };
    let ops = paid("X1", 13, 0) + &paid("X2", 14, 8);
    let rows = cheap(4, "RX1") + &cheap(12, "R3");
    let slow = "decision key=PREPARE:D:A:X2:1 lost=0 delay=5 copy=-\n";
    let body = [&ops, &rows, slow, SILENT, "expect closed=ALL\n"];
    let played = t02_fee("E20", "none", &body);

    let is_request =
        |turn: &&Turn| matches!(&turn.step.event, Event::Message(_, Message::Request { .. }));
    let requests: Vec<_> = played.turns.iter().filter(is_request).collect();
    assert_eq!(requests.len(), 4);
    let short = |x: &OpId| if x.0.as_str() == "X1" { "X" } else { "Y" };
    let records = |turn: &Turn| turn.journals[0].accepted().unwrap().len();
    let mut seen: Vec<[String; 2]> = Vec::new();
    for turn in &requests {
        assert_eq!(records(turn), 0, "у A резерва нет");
        let answered = short(turn.step.sent[0].message.x());
        let written = match turn.record().map(|record| &record.content) {
            Some(Content::Deny { .. }) => "Да, отказ приёма. Резерва нет".to_owned(),
            None => {
                assert_eq!(seen[0][0], reply(turn));
                "Нет. Повтор R возвращает прежний ответ".to_owned()
            }
            Some(Content::Bind { binding, .. }) => {
                let fees = [binding.fee, binding.fee_base].map(|fee| fee.units());
                assert_eq!(short(&binding.op_id), answered);
                if answered == "Y" {
                    assert_eq!(fees, [14, 11]);
                    format!("Да, привязка Y. Ответ относится к операции {answered}")
                } else {
                    let [fee, base] = fees;
                    format!("Да, привязка X: `fee` = {fee}, `fee_base` = {base}")
                }
            }
            other => panic!("{other:?}"),
        };
        seen.push([reply(turn).to_owned(), written]);
    }
    // Номер 5: обе записи A стоят после привязки X.
    let done = played.first(|turn| records(turn) == 2);
    assert_eq!(set(&played.turns[done])[0], ["PREPARE X2", "REFUSE X1"]);
    assert_eq!(played.refusal("X2"), None);
    let (side, reason) = played.refusal("X1").unwrap();
    assert_eq!(side, "A");
    seen.push([
        format!("Y: PREPARED. X: отказ {reason}"),
        "По одной записи у A".into(),
    ]);
    for (number, [answer, written]) in (1..).zip(seen) {
        let name = format!("E20 · {number}");
        let head = ["Вход", "Ответ", "Новая запись"];
        let expected = line("E20. Лимит комиссии и замена", &head, &name);
        assert_eq!([name, answer, written], expected[..]);
    }
    let results = ["X1", "X2"].map(|x| played.result(x));
    assert_eq!(results, ["ABORT по отказу", "COMMIT"]);
    assert_eq!(played.money(played.turns.len() - 1), [7486, 0, 3200]);
}
