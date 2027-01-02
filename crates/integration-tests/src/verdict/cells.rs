//! Клетки «Остановка» таблиц docs/d3/a10-ledger.md и недостижимые наборы оттуда же, #impossible.
//! Правило подачи — docs/d4/a19-verification.md#cells. Здесь же список «клетка → вход».
//! Такты — из хода T02 с задержкой 1.

use ledger::decision;
use ledger::intake::Settings;
use ledger::message::{ToDecider, ToParticipant};
use ledger::record::Verdict as Said;
use ledger::state::Stop;
use simulator::event::Sent;
use simulator::model::Fate;
use types::{Height, Version};

use super::*;

/// Прогоны, в которые подают: имя, начало и решения.
const WORLDS: [(&str, &str, &str); 7] = [
    // 100/7 → 75/32. Записи D: BIND, два свидетельства, итог.
    ("COMMIT", "A=100 B=7 h=40 nocredit=-", ""),
    // Одно из свидетельств идёт девять тактов: до такта 11 учтено другое.
    ("ждёт A", "A=100 B=7 h=40 nocredit=-", "PREPARED:A:D"),
    ("ждёт B", "A=100 B=7 h=40 nocredit=-", "PREPARED:B:D"),
    // У A не хватает денег, B готова.
    ("отказ A", "A=10 B=7 h=40 nocredit=-", ""),
    // B не принимает зачисление, A готова.
    ("отказ B", "A=100 B=7 h=40 nocredit=B", ""),
    // Итог идёт к отказавшей девять тактов: до такта 12 она стоит с отказом.
    ("стоит A", "A=10 B=7 h=40 nocredit=-", "ABORT:D:A"),
    ("стоит B", "A=100 B=7 h=40 nocredit=B", "ABORT:D:B"),
];

/// 26 клеток, до которых доходит подача: роль, строка и столбец таблицы, прогон, подача, имя для `expect`.
/// Ещё две — [`without_evidence`].
pub(super) const CELLS: &str = "\
D | Другое свидетельство i | Ждёт | ждёт B | tick=5 to=D body=REFUSED:A:X1:LIMIT | REFUSED:WAIT
D | Другое свидетельство i | Ждёт | ждёт A | tick=5 to=D body=REFUSED:B:X1:LIMIT | REFUSED:WAIT
D | Другое свидетельство i | COMMIT | COMMIT | tick=5 to=D body=REFUSED:A:X1:LIMIT | REFUSED:COMMIT
D | Другое свидетельство i | COMMIT | COMMIT | tick=5 to=D body=REFUSED:B:X1:LIMIT | REFUSED:COMMIT
D | Другое свидетельство i | ABORT | отказ A | tick=5 to=D body=PREPARED:A:X1 | PREPARED:ABORT
D | Другое свидетельство i | ABORT | отказ B | tick=5 to=D body=PREPARED:B:X1 | PREPARED:ABORT
D | Другое свидетельство i | ABORT | отказ A | tick=5 to=D body=REFUSED:A:X1:LIMIT | REFUSED:ABORT
D | Ответ о применении от i | Ждёт | COMMIT | tick=2 to=D body=APPLIED:A:X1:COMMIT | APPLIED:WAIT
D | Ответ о применении от i | Ждёт | COMMIT | tick=2 to=D body=APPLIED:B:X1:ABORT | APPLIED:WAIT
D | Ответ о применении от i | COMMIT | COMMIT | tick=5 to=D body=APPLIED:A:X1:ABORT | APPLIED:COMMIT
D | Ответ о применении от i | COMMIT | COMMIT | tick=5 to=D body=APPLIED:B:X1:ABORT | APPLIED:COMMIT
D | Ответ о применении от i | ABORT | отказ A | tick=5 to=D body=APPLIED:A:X1:COMMIT | APPLIED:ABORT
D | Ответ о применении от i | ABORT | отказ A | tick=5 to=D body=APPLIED:B:X1:COMMIT | APPLIED:ABORT
A и B | Запрос подготовки той же X с другой привязкой | Готов | COMMIT | tick=3 to=A body=PREPARE:D:X1:26 | PREPARE:READY
A и B | Запрос подготовки той же X с другой привязкой | Готов | COMMIT | tick=3 to=B body=PREPARE:D:X1:26 | PREPARE:READY
A и B | Запрос подготовки той же X с другой привязкой | Отказал | стоит A | tick=5 to=A body=PREPARE:D:X1:26 | PREPARE:REFUSED
A и B | Запрос подготовки той же X с другой привязкой | Отказал | стоит B | tick=5 to=B body=PREPARE:D:X1:26 | PREPARE:REFUSED
A и B | Запрос подготовки той же X с другой привязкой | Применил COMMIT | COMMIT | tick=5 to=A body=PREPARE:D:X1:26 | PREPARE:COMMIT
A и B | Запрос подготовки той же X с другой привязкой | Применил COMMIT | COMMIT | tick=5 to=B body=PREPARE:D:X1:26 | PREPARE:COMMIT
A и B | Запрос подготовки той же X с другой привязкой | Применил ABORT | отказ A | tick=5 to=A body=PREPARE:D:X1:26 | PREPARE:ABORT
A и B | Запрос подготовки той же X с другой привязкой | Применил ABORT | отказ A | tick=5 to=B body=PREPARE:D:X1:26 | PREPARE:ABORT
A и B | COMMIT от D | Нет записей | COMMIT | tick=0 to=A body=COMMIT:D:X1 | COMMIT:NONE
A и B | COMMIT от D | Нет записей | COMMIT | tick=0 to=B body=COMMIT:D:X1 | COMMIT:NONE
A и B | COMMIT от D | Отказал | стоит A | tick=5 to=A body=COMMIT:D:X1 | COMMIT:REFUSED
A и B | COMMIT от D | Отказал | стоит B | tick=5 to=B body=COMMIT:D:X1 | COMMIT:REFUSED
A и B | COMMIT от D | Применил ABORT | отказ A | tick=5 to=A body=COMMIT:D:X1 | COMMIT:ABORT
A и B | COMMIT от D | Применил ABORT | отказ A | tick=5 to=B body=COMMIT:D:X1 | COMMIT:ABORT
A и B | ABORT от D | Применил COMMIT | COMMIT | tick=5 to=A body=ABORT:D:X1 | ABORT:COMMIT
A и B | ABORT от D | Применил COMMIT | COMMIT | tick=5 to=B body=ABORT:D:X1 | ABORT:COMMIT
K | IDEMPOTENCY_CONFLICT | X сохранена | COMMIT | tick=0 to=K body=IDEMPOTENCY_CONFLICT:D:X1 | IDEMPOTENCY_CONFLICT:SAVED
K | IDEMPOTENCY_CONFLICT | X принята | COMMIT | tick=3 to=K body=IDEMPOTENCY_CONFLICT:D:X1 | IDEMPOTENCY_CONFLICT:ACCEPTED
K | IDEMPOTENCY_CONFLICT | Итог известен | COMMIT | tick=28 to=K body=IDEMPOTENCY_CONFLICT:D:X1 | IDEMPOTENCY_CONFLICT:KNOWN
K | IDEMPOTENCY_CONFLICT | Завершено | COMMIT | tick=30 to=K body=IDEMPOTENCY_CONFLICT:D:X1 | IDEMPOTENCY_CONFLICT:DONE
K | «X не привязана», высота ответа больше T | X принята | COMMIT | tick=3 to=K body=UNBOUND:D:X1:51 | UNBOUND:ACCEPTED
K | «X не привязана», высота ответа больше T | Итог известен | COMMIT | tick=28 to=K body=UNBOUND:D:X1:51 | UNBOUND:KNOWN
K | «X не привязана», высота ответа больше T | Завершено | COMMIT | tick=30 to=K body=UNBOUND:D:X1:51 | UNBOUND:DONE
K | EXPIRED | X принята | COMMIT | tick=3 to=K body=EXPIRED:D:X1 | EXPIRED:ACCEPTED
K | EXPIRED | Итог известен | COMMIT | tick=28 to=K body=EXPIRED:D:X1 | EXPIRED:KNOWN
K | EXPIRED | Завершено | COMMIT | tick=30 to=K body=EXPIRED:D:X1 | EXPIRED:DONE
K | COMMIT или ABORT с доказательством | Итог известен | COMMIT | tick=28 to=K body=ABORT:D:X1 | ABORT:KNOWN
K | COMMIT или ABORT с доказательством | Завершено | COMMIT | tick=30 to=K body=ABORT:D:X1 | ABORT:DONE";

/// Четыре клетки, где остановка зависит от содержания: та же подача, только содержание верное.
const RIGHT: &str = "\
D | Ответ о применении от i | COMMIT | COMMIT | tick=5 to=D body=APPLIED:A:X1:COMMIT
D | Ответ о применении от i | COMMIT | COMMIT | tick=5 to=D body=APPLIED:B:X1:COMMIT
D | Ответ о применении от i | ABORT | отказ A | tick=5 to=D body=APPLIED:A:X1:ABORT
D | Ответ о применении от i | ABORT | отказ A | tick=5 to=D body=APPLIED:B:X1:ABORT
K | COMMIT или ABORT с доказательством | Итог известен | COMMIT | tick=28 to=K body=COMMIT:D:X1
K | COMMIT или ABORT с доказательством | Завершено | COMMIT | tick=30 to=K body=COMMIT:D:X1";

/// Недостижимый набор словами A10, прогон, правка и набор, который она нарушает заодно: отдельно его не подать.
pub(super) const SETS: &str = "\
Участник применил COMMIT или ABORT, а у D нет такого же итога | COMMIT | tick=10 to=D body=DROP:4 | -
У D два разных итога X | COMMIT | tick=10 to=D body=ADD:RESULT:X1:ABORT | ABORT по сроку при полном наборе
У участника есть запись по X, а у D нет привязки X | COMMIT | tick=3 to=D body=DROP:1 | -
У D есть COMMIT, но нет двух учтённых PREPARED с высотой не больше T | COMMIT | tick=4 to=D body=DROP:3 | -
У D есть ABORT по сроку, но набор PREPARED полон, учтён отказ или высота не больше T | COMMIT | tick=2 to=D body=ADD:RESULT:X1:ABORT | -
У D есть ABORT по отказу, но отказ не учтён | отказ A | tick=4 to=D body=DROP:2 | -
D учёл PREPARED или отказ участника, у которого нет соответствующей записи | COMMIT | tick=4 to=A body=DROP:1 | -
Участник применил COMMIT без своей подготовки | COMMIT | tick=10 to=A body=DROP:1 | свидетельство без записи участника
У одного участника есть и подготовка, и отказ по X | COMMIT | tick=3 to=A body=ADD:REFUSE:X1:INSUFFICIENT | -";

/// События строки таблицы A10 и состояние её столбца, как их называет `cell=`.
fn named(row: &str, column: &str) -> (&'static [&'static str], &'static str) {
    let events: &[_] = match row {
        "Другое свидетельство i" => &["PREPARED", "REFUSED"],
        "Ответ о применении от i" => &["APPLIED"],
        "Запрос подготовки той же X с другой привязкой" => {
            &["PREPARE"]
        }
        "COMMIT от D" => &["COMMIT"],
        "ABORT от D" => &["ABORT"],
        "IDEMPOTENCY_CONFLICT" => &["IDEMPOTENCY_CONFLICT"],
        "«X не привязана», высота ответа больше T" => &["UNBOUND"],
        "EXPIRED" => &["EXPIRED"],
        "COMMIT или ABORT с доказательством" => &["COMMIT", "ABORT"],
        _ => panic!("нет строки {row}"),
    };
    let state = match column {
        "Ждёт" => "WAIT",
        "COMMIT" | "Применил COMMIT" => "COMMIT",
        "ABORT" | "Применил ABORT" => "ABORT",
        "Нет записей" => "NONE",
        "Готов" => "READY",
        "Отказал" => "REFUSED",
        "X сохранена" => "SAVED",
        "X принята" => "ACCEPTED",
        "Итог известен" => "KNOWN",
        "Завершено" => "DONE",
        _ => panic!("нет столбца {column}"),
    };
    (events, state)
}

/// Строки таблицы по частям.
pub(super) fn rows<const N: usize>(table: &str) -> impl Iterator<Item = [&str; N]> {
    let parts = |line| str::split(line, " | ").collect::<Vec<_>>().try_into();
    table.lines().map(move |line| parts(line).expect("столбцы"))
}

/// Вход: прогон по имени и строки между его решениями и пределом.
pub(super) fn text(world: &str, body: &[&str]) -> String {
    let (_, start, late) = WORLDS.iter().find(|(name, ..)| *name == world).unwrap();
    let late = match *late {
        "" => String::new(),
        late => format!("decision key={late}:X1:1 lost=0 delay=9 copy=-\n"),
    };
    format!(
        "trace_v=1 scenario=T profile=M1 queue=Y1 seed=-\nstart {start}\nheight none\n\
         op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n\
         {late}{}limit steps=5000 ticks=5000\n",
        body.concat()
    )
}

/// Записи A, B и D, свободные остатки и новый полный срез.
pub(super) type Books = ([Vec<Record>; 3], [i128; 2], Slice);

/// Ведущий без вердикта: каждый шаг, журналы до первого шага и после каждого. Прогон кончается покоем
/// или остановкой роли.
pub(super) fn walk(text: &str) -> (Vec<Step>, Vec<Books>) {
    let input = read(text);
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    let books = |now: Journals<'_>| {
        let records = [now.a, now.b, now.d].map(|journal| journal.accepted().unwrap().to_vec());
        let observer = Observer::new(&input);
        (
            records,
            observer.free(now).unwrap(),
            observer.slice(now).unwrap(),
        )
    };
    let (mut steps, mut all) = (Vec::new(), vec![books(leader.journals())]);
    leader
        .run(|step, now| {
            steps.push(step.clone());
            all.push(books(now));
            match step.halt {
                Some(_) => ControlFlow::Break(()),
                None => ControlFlow::Continue(()),
            }
        })
        .unwrap();
    (steps, all)
}

/// Роль подменена: на поданное сообщение она не остановилась. Её память и журнал прежние, поэтому
/// остальные шаги даёт прогон без подачи. `before` — сколько шагов прошло до поданного.
fn substituted(clean: &str, before: usize, fed: &Step) -> Run {
    let input = read(clean);
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    let mut watch = Watch::new(&input);
    let mut done = 0;
    let end = leader.run(|step, now| {
        let flow = watch.step(step, now);
        done += 1;
        if flow.is_continue() && done == before {
            return watch.step(fed, now);
        }
        flow
    });
    let ended = Ended {
        end: end.unwrap(),
        open: leader.open().unwrap().len(),
        unused: leader.unused().unwrap(),
    };
    let run = watch.finish(Ok(ended), leader.journals());
    assert!(run.trace.as_ref().unwrap().contains(" cause_ref=inject "));
    run
}

/// Ответ, который дала бы роль, если бы продолжила.
fn answer(party: Party) -> Sent {
    let label = |name| Label::new(name).unwrap();
    let x = OpId(label("X1"));
    let (op_id, outcome) = (x.clone(), Outcome::Commit);
    let (to, message) = match party {
        Party::D => {
            let message = ToParticipant::Decision { op_id, outcome };
            (Party::A, Message::ToParticipant(message))
        }
        Party::A | Party::B => {
            let participant = label(party.code());
            let message = ToDecider::Applied {
                op_id,
                participant,
                outcome,
            };
            (Party::D, Message::ToDecider(message))
        }
        Party::K => (Party::A, Message::Ask(op_id)),
    };
    Sent {
        key: MessageKey {
            kind: label(message.kind()),
            from: party,
            to,
            x,
            number: 9,
        },
        message,
        fate: Fate {
            lost: false,
            delay: 1,
            copy: None,
        },
        first: None,
        second: None,
    }
}

pub(super) fn read(text: &str) -> Input {
    Input::read(text).unwrap_or_else(|error| panic!("{error:?}\n{text}"))
}

pub(super) fn last(run: &Run) -> &str {
    run.trace.as_ref().unwrap().lines().last().unwrap()
}

/// Две клетки D: COMMIT записан, а свидетельства от i нет. Прогон такого не даёт, поэтому журнал D
/// собран здесь, а роль проверена одна. Отдаёт строки таблицы.
pub(super) fn without_evidence() -> [&'static str; 2] {
    let number = |n| Number::new(n).unwrap();
    let label = |name| Label::new(name).unwrap();
    let (_, books) = walk(&text("COMMIT", &["expect closed=ALL\n"]));
    let bound = books
        .iter()
        .find(|(records, ..)| records[2].len() == 1)
        .unwrap();
    let ledger = Ledger::decider(label("D"), Height(number(40))).unwrap();
    let ledger = ledger.recover(bound.0[2].clone()).unwrap();
    let commit = ledger.propose(Content::Result {
        op_id: OpId(label("X1")),
        basis: Basis::Complete,
        height: Height(number(40)),
    });
    let (ledger, _) = ledger.accept(commit.unwrap()).unwrap();
    let settings = Settings {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        protection_v: Version::new(1).unwrap(),
        map: number(5),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        homes: (),
    };
    let rows = [
        ("PREPARED от i, свидетельств i нет", Said::Prepared),
        (
            "Отказ i, свидетельств i нет",
            Said::Refused(types::Reason::Limit),
        ),
    ];
    for (row, verdict) in rows {
        for who in ["A", "B"] {
            let message = ToDecider::Evidence {
                op_id: OpId(label("X1")),
                participant: label(who),
                verdict,
            };
            let step = decision::step(&ledger, &settings, decision::Event::Message(message));
            assert_eq!(step, Err(Stop::Contradiction), "{row} {who}");
            println!("D · {row} · COMMIT: i = {who}, остановка, тест одной роли");
        }
    }
    rows.map(|(row, _)| row)
}

/// AC-1, AC-2, AC-4.
#[test]
fn every_stop_cell_stops_the_role() {
    let (mut cells, mut runs) = (BTreeSet::new(), 0);
    for [role, row, column, world, inject, cell] in rows(CELLS) {
        let shown = format!("{role} · {row} · {column}: {inject}");
        let (event, state) = cell.split_once(':').unwrap();
        let (events, column_state) = named(row, column);
        assert!(events.contains(&event), "{shown}: {cell}");
        assert_eq!(state, column_state, "{shown}: {cell}");
        let to = inject.split_once(" to=").unwrap().1.split_once(' ');
        let to = Party::from_code(to.unwrap().0).unwrap();
        let expect = format!("expect stop={} cell={cell}\n", to.code());
        let fed = text(world, &[&format!("inject {inject}\n"), &expect]);
        let passed = run(&fed, Mode::Replay);
        assert_eq!(
            passed.verdict,
            Verdict::Passed,
            "{shown}: {}",
            last(&passed)
        );

        // Остановка — на самом поданном сообщении, и она ничего не изменила.
        let (steps, books) = walk(&fed);
        let halt = steps.last().unwrap();
        assert!(halt.event.is_injected() && halt.halt.is_some(), "{shown}");
        assert_eq!((halt.record, halt.sent.len()), (None, 0), "{shown}");
        let before = steps.len() - 1;
        assert_eq!(books[before], books[before + 1], "{shown}");

        // Роль промолчала, затем ответила и продолжила.
        let clean = text(world, &[&expect]);
        let mut other = halt.clone();
        other.halt = None;
        let silent = substituted(&clean, before, &other);
        assert_eq!(silent.verdict.exit(), 1, "{shown}: {}", last(&silent));
        assert!(
            last(&silent).contains(" code=STOP "),
            "{shown}: {}",
            last(&silent)
        );
        other.sent = vec![answer(to)];
        let went_on = substituted(&clean, before, &other);
        assert_eq!(went_on.verdict.exit(), 1, "{shown}: {}", last(&went_on));

        println!("{shown}, остановка в {cell}");
        println!("  молчит: {}", last(&silent));
        println!("  продолжает: {}", last(&went_on));
        cells.insert((role, row, column));
        runs += 1;
    }
    for row in without_evidence() {
        cells.insert(("D", row, "COMMIT"));
    }
    println!("Клетки «Остановка»: {}", cells.len());
    assert_eq!((cells.len(), runs), (28, 41));
}

/// AC-1: верное содержание в четырёх клетках.
#[test]
fn the_right_content_does_not_stop_the_role() {
    let (mut cells, mut runs) = (BTreeSet::new(), 0);
    for [role, row, column, world, inject] in rows(RIGHT) {
        let shown = format!("{role} · {row} · {column}: {inject}");
        // Другое содержание подают на том же такте того же прогона, значит состояние то же.
        let place = |inject: &str| inject.split_once(" body=").unwrap().0.to_owned();
        let same = |[r, w, c, other, feed, _]: [&str; 6]| {
            [r, w, c, other] == [role, row, column, world] && place(feed) == place(inject)
        };
        assert!(rows(CELLS).any(same), "{shown}");
        let fed = text(
            world,
            &[&format!("inject {inject}\n"), "expect closed=ALL\n"],
        );
        let run = run(&fed, Mode::Replay);
        assert_eq!(run.verdict, Verdict::Passed, "{shown}: {}", last(&run));
        let (steps, books) = walk(&fed);
        let at = steps
            .iter()
            .position(|step| step.event.is_injected())
            .unwrap();
        assert_eq!(
            (steps[at].record, steps[at].sent.len()),
            (None, 0),
            "{shown}"
        );
        assert_eq!(books[at], books[at + 1], "{shown}");
        println!("{shown}, остановки нет: {}", last(&run));
        cells.insert((role, row, column));
        runs += 1;
    }
    assert_eq!((cells.len(), runs), (4, 6));
}

/// Прогон с правкой журнала: наблюдатель назвал SET на ней самой.
pub(super) fn named_set(world: &str, inject: &str) -> Run {
    let parts = [&format!("inject {inject}\n"), "expect code=SET\n"];
    let named = run(&text(world, &parts), Mode::Replay);
    assert_eq!(named.verdict, Verdict::Passed, "{inject}: {}", last(&named));
    let mut trace = named.trace.as_ref().unwrap().lines();
    let step = trace.rfind(|line| line.starts_with("step=")).unwrap();
    assert!(
        step.contains(" event=SPOIL ") && step.ends_with(" code=SET"),
        "{inject}: {step}"
    );
    named
}

/// AC-3.
#[test]
fn every_impossible_set_is_named() {
    let mut sets = BTreeSet::new();
    for [set, world, inject, also] in rows(SETS) {
        let run = |parts: &[&str]| run(&text(world, parts), Mode::Replay);
        let named = named_set(world, inject);
        let clean = run(&["expect closed=ALL\n"]);
        assert_eq!(clean.verdict, Verdict::Passed, "{set}: {}", last(&clean));
        assert!(last(&clean).contains(" code=- "), "{set}: {}", last(&clean));
        // Наблюдатель ничего не назвал.
        let silent = run(&["expect code=SET\n"]);
        assert_eq!(silent.verdict.exit(), 1, "{set}: {}", last(&silent));
        println!("{set}: {inject}, заодно: {also}; {}", last(&named));
        sets.insert(set);
    }
    println!("Недостижимые наборы: {}", sets.len());
    assert_eq!(sets.len(), 9);
}
