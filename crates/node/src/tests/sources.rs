//! Опрос источников, время и первый вход: N01·3, N02, N20.

use super::*;
use crate::{Clock, Doubt, External, Judgement, Lack, Poll, Source as Key, Unheard, fits};
use format::block::Time;
use format::net::{
    CheckpointNumber, Halted, LastCheckpoint, NamedCheckpoint, SignedAnswer, SourceAnswer,
    SourceKind, SourceMessage, SourceQuestion, TimeNow,
};
use format::record::Nothing;
use std::time::Duration;
use time::Reading;

/// Что знает источник.
#[derive(Clone)]
pub struct Said {
    pub operator: &'static str,
    /// Точки, которые он назовёт.
    pub points: BTreeMap<u64, Hash>,
    /// Когда его оператор заявил, что сеть стоит.
    pub stands: Option<u64>,
}

pub fn knows(operator: &'static str, line: &Line, last: u64) -> Said {
    Said {
        operator,
        points: (0..=last).map(|number| (number, line.id(number))).collect(),
        stands: None,
    }
}

fn named((number, block): (&u64, &Hash)) -> NamedCheckpoint {
    NamedCheckpoint {
        number: n(*number),
        block: *block,
    }
}

impl Said {
    pub fn stands(mut self, time: u64) -> Self {
        self.stands = Some(time);
        self
    }

    fn answer(&self, question: &SourceQuestion) -> SourceAnswer {
        let latest = self.points.last_key_value().unwrap();
        match question {
            SourceQuestion::Latest(_) => SourceAnswer::Checkpoint(named(latest)),
            SourceQuestion::Halted(_) => match self.stands {
                Some(time) => SourceAnswer::Halted(Halted {
                    number: n(*latest.0),
                    block: *latest.1,
                    time: n(time),
                }),
                None => SourceAnswer::Checkpoint(named(latest)),
            },
            SourceQuestion::Checkpoint(asked) => {
                let number = asked.number.get();
                match self.points.get(&number) {
                    Some(id) => SourceAnswer::Checkpoint(named((&number, id))),
                    None => SourceAnswer::Missing(LastCheckpoint { last: n(*latest.0) }),
                }
            }
            SourceQuestion::Time(_) => unreachable!(),
        }
    }
}

fn message(nonce: Hash, question: SourceQuestion, answer: SourceAnswer) -> SourceMessage {
    SourceMessage {
        kind: SourceKind::Source,
        algorithm: Algorithm,
        genesis_id: id(),
        nonce,
        question,
        answer,
    }
}

fn sign(seed: u8, message: SourceMessage) -> SignedAnswer {
    let permit = permit(Purpose::Source, &[seed; 32], &write(&message)).unwrap();
    SignedAnswer {
        message,
        signature: permit.signature,
    }
}

/// Ключ источника с номером `who` — из затравки 200 + who.
fn seed(who: usize) -> u8 {
    200 + who as u8
}

pub fn poll(said: &[Said]) -> Poll {
    let keys = said.iter().enumerate().map(|(who, one)| Key {
        operator: one.operator.into(),
        key: key(seed(who)),
    });
    let mut poll = Poll::new(keys.collect());
    let network = network();
    let mut nonce = 0;
    let mut hear = |poll: &mut Poll, who: usize, question: SourceQuestion| {
        nonce += 1;
        let asked = poll.ask(who, question.clone(), [nonce; 32], reading(0, 0));
        assert_eq!(asked.unwrap().question, question);
        let answer = said[who].answer(&question);
        let reply = sign(seed(who), message([nonce; 32], question, answer));
        assert_eq!(poll.hear(who, &reply, &network, reading(0, 0)), Ok(()));
    };
    for who in 0..said.len() {
        hear(&mut poll, who, SourceQuestion::Latest(Nothing {}));
        hear(&mut poll, who, SourceQuestion::Halted(Nothing {}));
    }
    for (who, number) in poll.missing() {
        let number = n(number);
        hear(
            &mut poll,
            who,
            SourceQuestion::Checkpoint(CheckpointNumber { number }),
        );
    }
    assert_eq!(poll.missing(), []);
    poll
}

/// Байты точек, которые отдали пиры.
pub fn bodies(points: &[(&Line, u64)]) -> BTreeMap<Hash, Answer> {
    let answers = points.iter().map(|(line, number)| {
        let bytes = line.bytes(*number, &QUORUM);
        (line.id(*number), check(&bytes, &network(), None, None))
    });
    answers.collect()
}

pub fn nothing_settled(_: u64, _: &Hash, _: &Hash) -> bool {
    false
}

pub fn judge(said: &[Said], points: &[(&Line, u64)], now: u64) -> Judgement {
    poll(said).judge(&bodies(points), &nothing_settled, &network(), Some(now))
}

pub fn enough(judgement: Judgement) -> External {
    match judgement {
        Judgement::Enough(external) => external,
        other => panic!("{other:?}"),
    }
}

fn number(external: &External) -> u64 {
    external
        .point
        .as_ref()
        .map_or(0, |point| point.known().number)
}

#[test]
fn n02_a_late_first_entry() {
    let line = Line::new(199, 999, 0);
    let other = Line::new(199, 199, 1);
    let now = at(200);
    let knows = |operator, last| knows(operator, &line, last);
    let lack = |said: &[Said], points: &[(&Line, u64)], now| match judge(said, points, now) {
        Judgement::Lack(lack) => lack,
        other => panic!("{other:?}"),
    };
    let p199 = [(&line, 199)];
    // а
    assert_eq!(lack(&[knows("А", 199)], &p199, now), Lack::FewSources);
    // б
    let two = [knows("А", 199), knows("Б", 199)];
    let external = enough(judge(&two, &p199, now));
    assert_eq!((number(&external), external.since), (199, at(199)));
    let folder = Folder::new();
    let mut trust = folder.create();
    assert_eq!(state(&trust, Some(now)), "Проверяет основание");
    let accepted;
    (trust, accepted) = trust.accept(external, &|_| None, NO_CLOSING).unwrap();
    assert_eq!(accepted, crate::Accepted::Checked);
    assert_eq!(state(&trust, Some(now)), "Догоняет");
    // в
    let three = [
        knows("А", 199),
        knows("Б", 199),
        super::sources::knows("В", &other, 199),
    ];
    let Judgement::Conflict(one, two_) = judge(&three, &[(&line, 199), (&other, 199)], now) else {
        panic!("противоречия нет")
    };
    let folder = Folder::new();
    let trust = folder.create().stop_sources(&one, &two_).unwrap();
    let trust = folder.restart(trust);
    assert_eq!(state(&trust, Some(now)), "Остановлен");
    let Basis::Stopped(format::trust::Cause::Points(points)) = trust.basis(None) else {
        panic!("причины нет")
    };
    let kept: Vec<_> = points
        .proofs
        .as_slice()
        .iter()
        .cloned()
        .map(Point::new)
        .collect();
    assert_eq!(
        [kept[0].known().id, kept[1].known().id],
        [one.known().id, two_.known().id]
    );
    // Третья точка без верных байтов противоречия не создаёт, но мешает.
    assert_eq!(lack(&three, &p199, now), Lack::Other { number: 199 });
    // г
    assert_eq!(
        lack(&[knows("А", 199), knows("А", 199)], &p199, now),
        Lack::FewSources
    );
    // д: пиры в опрос не входят, байты точки от них источника не заменяют.
    assert_eq!(lack(&[], &p199, now), Lack::FewSources);
    // е
    let behind = [knows("А", 199), knows("Б", 50)];
    assert_eq!(
        lack(&behind, &[(&line, 199), (&line, 50)], now),
        Lack::Stale
    );
    // з
    let near = [knows("А", 199), knows("Б", 198)];
    for points in [&[(&line, 199), (&line, 198)][..], &[(&line, 198)]] {
        let external = enough(judge(&near, points, now));
        assert_eq!((number(&external), external.since), (198, at(198)));
    }
    // и: блок без записи точки проверку не прошёл.
    let alien = [knows("А", 199), super::sources::knows("Б", &other, 199)];
    assert_eq!(lack(&alien, &p199, now), Lack::FewSources);
    // к: оператор исключил третий источник, остановка разобрана.
    let trust = trust.resume().unwrap();
    let trust = folder.restart(trust);
    assert_eq!(trust.basis(Some(now)), Basis::Lack(Lack::Dispute));
    let external = enough(judge(&two, &p199, now));
    let (trust, accepted) = trust.accept(external, &|_| None, NO_CLOSING).unwrap();
    assert_eq!(accepted, crate::Accepted::Checked);
    assert_eq!(state(&trust, Some(now)), "Догоняет");
    assert_eq!(trust.own().id, line.id(199));
    // Разобранная пара второй раз не останавливает.
    let settled = |number, one: &Hash, two: &Hash| trust.is_settled(number, one, two);
    let again = poll(&three).judge(
        &bodies(&[(&line, 199), (&other, 199)]),
        &settled,
        &network(),
        Some(now),
    );
    assert_eq!(again, Judgement::Lack(Lack::Other { number: 199 }));
    assert!(!trust.is_settled(198, &line.id(199), &other.id(199)));
}

/// Ложный большой номер одного источника общей точке не мешает, пока его байтов нет.
#[test]
fn one_false_number_does_not_block_the_common_point() {
    let line = Line::new(199, 999, 0);
    let mut liar = knows("В", &line, 199);
    liar.points.insert(900, [1; 32]);
    let said = [knows("А", &line, 199), knows("Б", &line, 198), liar.clone()];
    let external = enough(judge(&said, &[(&line, 199)], at(200)));
    assert_eq!(number(&external), 199);
    // Сеть стоит: большего номера не должен называть никто.
    let said = [
        knows("А", &line, 199).stands(at(300)),
        knows("Б", &line, 199).stands(at(300)),
        liar,
    ];
    assert_eq!(
        judge(&said, &[(&line, 199)], at(300)),
        Judgement::Lack(Lack::Stale)
    );
    // Двум названиям без верных байтов узел не верит.
    assert_eq!(
        judge(&said[..2], &[], at(300)),
        Judgement::Lack(Lack::NoBody { number: 199 })
    );
}

/// Точку из `bodies` берут, только когда сошлись и ID, и номер. Без времени её не хватает.
#[test]
fn a_body_counts_only_for_its_own_id_and_number() {
    let line = Line::new(3, 9, 0);
    let judge = |number: u64, id: Hash, now| {
        let said = ["А", "Б"].map(|operator| {
            let mut said = knows(operator, &line, 2);
            said.points.insert(number, id);
            said
        });
        let Answer::Valid(point) = check(&line.bytes(3, &QUORUM), &network(), None, None) else {
            panic!("точка 3 неверна")
        };
        let bodies = BTreeMap::from([(id, Answer::Valid(point))]);
        poll(&said).judge(&bodies, &nothing_settled, &network(), now)
    };
    let now = Some(at(4));
    assert_eq!(
        super::sources::number(&enough(judge(3, line.id(3), now))),
        3
    );
    let no_body = |number| Judgement::Lack(Lack::NoBody { number });
    assert_eq!(judge(3, [1; 32], now), no_body(3));
    assert_eq!(judge(7, line.id(3), now), no_body(7));
    assert_eq!(judge(3, line.id(3), None), Judgement::Lack(Lack::NoTime));
}

#[test]
fn n20_and_n01_3_the_launch_of_the_network() {
    let line = Line::new(0, 9, 0);
    let folder = Folder::new();
    let mut trust = folder.create();
    // N20 · 1, 2
    assert_eq!(
        trust.basis(Some(START - 6 * 60_000)),
        Basis::Lack(Lack::Ahead)
    );
    assert_eq!(trust.basis(Some(START)), Basis::Enough { age: 0 });
    // N01 · 3
    assert_eq!(trust.basis(Some(at(3))), Basis::Enough { age: 3 * HOUR });
    // N20 · 5
    trust = folder.restart(trust);
    assert_eq!(trust.basis(Some(at(11))), Basis::Lack(Lack::Stale));
    let said = |time| {
        [
            knows("А", &line, 0).stands(time),
            knows("Б", &line, 0).stands(time),
        ]
    };
    let fresh = [knows("А", &line, 0), knows("Б", &line, 0)];
    assert_eq!(judge(&fresh, &[], at(11)), Judgement::Lack(Lack::Stale));
    let external = enough(judge(&said(at(11)), &[], at(11)));
    let (trust, _) = trust.accept(external, &|_| None, NO_CLOSING).unwrap();
    let trust = folder.restart(trust);
    assert_eq!(trust.basis(Some(at(12))), Basis::Enough { age: HOUR });
}

/// Отсчёт стоящей сети — второе по величине время: к нему так говорят двое.
#[test]
fn a_halted_network_counts_from_the_second_statement() {
    let line = Line::new(5, 9, 0);
    let stands = |operator, hours| knows(operator, &line, 5).stands(at(hours));
    let since = |said: &[Said]| match judge(said, &[(&line, 5)], at(60)) {
        Judgement::Enough(external) => Some(external.since),
        Judgement::Lack(Lack::Stale | Lack::FewSources) => None,
        other => panic!("{other:?}"),
    };
    assert_eq!(since(&[stands("А", 51), stands("Б", 59)]), Some(at(51)));
    let three = [stands("А", 51), stands("Б", 59), stands("В", 55)];
    assert_eq!(since(&three), Some(at(55)));
    assert_eq!(since(&[stands("А", 49), stands("Б", 59)]), None);
    assert_eq!(since(&[stands("А", 51), stands("А", 59)]), None);
    assert_eq!(since(&[stands("А", 59), knows("Б", &line, 5)]), None);
    // Третий заявил, что сеть стоит на блоке точки 5, но назвал номер 4.
    let mut liar = stands("В", 59);
    liar.points.remove(&5);
    liar.points.insert(4, line.id(5));
    let said = [stands("А", 59), knows("Б", &line, 5), liar];
    assert_eq!(since(&said), None);
    // Заявление из будущего не продлевает точку.
    let future = [stands("А", 62), stands("Б", 62)];
    assert_eq!(
        judge(&future, &[(&line, 5)], at(60)),
        Judgement::Lack(Lack::Ahead)
    );
}

/// Версию, которой узел не знает, останавливают только по слову двух операторов: N17 · е в части точки.
#[test]
fn a_newer_point_needs_two_operators() {
    let line = Line::new(3, 9, 0);
    let mut bytes = line.bytes(3, &QUORUM);
    bytes[3] = 2;
    let answer = check(&bytes, &network(), None, None);
    let Answer::Newer { number, id } = answer else {
        panic!("{answer:?}")
    };
    let said = |operator| {
        let mut said = knows(operator, &line, 2);
        said.points.insert(number, id);
        said
    };
    let mut bodies = bodies(&[(&line, 2)]);
    bodies.insert(id, answer);
    let judge =
        |said: &[Said]| poll(said).judge(&bodies, &nothing_settled, &network(), Some(at(3)));
    assert_eq!(
        judge(&[said("А"), said("Б")]),
        Judgement::Newer { number, id }
    );
    let one = enough(judge(&[said("А"), knows("Б", &line, 2)]));
    assert_eq!(super::sources::number(&one), 2);
    let folder = Folder::new();
    let trust = folder.create().stop_version(Some(&bytes)).unwrap();
    let trust = folder.restart(trust);
    assert_eq!(state(&trust, Some(at(3))), "Остановлен");
    let Basis::Stopped(format::trust::Cause::Version(kept)) = trust.basis(None) else {
        panic!("причины нет")
    };
    assert_eq!(kept.point.as_ref().unwrap().as_slice(), bytes);
    // После смены версии своя точка сохраняется.
    let trust = trust.resume().unwrap();
    assert_eq!(state(&trust, Some(at(3))), "Догоняет");
}

#[test]
fn only_the_asked_answer_counts() {
    let line = Line::new(3, 9, 0);
    let network = network();
    let latest = SourceQuestion::Latest(Nothing {});
    let point = |number: u64| SourceAnswer::Checkpoint(named((&number, &line.id(number))));
    let mut poll = Poll::new(
        ["А", "Б"]
            .iter()
            .enumerate()
            .map(|(who, operator)| Key {
                operator: (*operator).into(),
                key: key(seed(who)),
            })
            .collect(),
    );
    let sent = reading(5, 9);
    assert!(poll.ask(2, latest.clone(), [1; 32], sent).is_none());
    assert!(poll.ask(0, latest.clone(), [1; 32], sent).is_some());
    assert!(poll.ask(1, latest.clone(), [1; 32], sent).is_none());
    let good = message([1; 32], latest.clone(), point(3));
    let mut hear = |who, message: SourceMessage, by, now| {
        poll.hear(who, &sign(by, message), &network, reading(now, 9))
    };
    let old = message([2; 32], latest.clone(), point(3));
    assert_eq!(hear(0, old, seed(0), 5), Err(Unheard::Nonce));
    assert_eq!(hear(1, good.clone(), seed(1), 5), Err(Unheard::Nonce));
    assert_eq!(hear(0, good.clone(), seed(1), 5), Err(Unheard::Signature));
    let mut other = good.clone();
    other.genesis_id = [1; 32];
    assert_eq!(hear(0, other, seed(0), 5), Err(Unheard::Network));
    let asked = SourceQuestion::Checkpoint(CheckpointNumber { number: n(3) });
    let other = message([1; 32], asked, point(3));
    assert_eq!(hear(0, other, seed(0), 5), Err(Unheard::Question));
    let time = SourceAnswer::Time(TimeNow { time: n(1) });
    let other = message([1; 32], latest.clone(), time);
    assert_eq!(hear(0, other, seed(0), 5), Err(Unheard::Unfit));
    assert_eq!(hear(0, good.clone(), seed(0), 36), Err(Unheard::Late));
    // Устройство спало: счётчик мог стоять.
    let reply = sign(seed(0), good.clone());
    let slept = poll.hear(0, &reply, &network, reading(6, 10));
    assert_eq!(slept, Err(Unheard::Late));
    let mut hear = |who, message: SourceMessage, by, now| {
        poll.hear(who, &sign(by, message), &network, reading(now, 9))
    };
    assert_eq!(hear(0, good.clone(), seed(0), 35), Ok(()));
    assert_eq!(hear(0, good, seed(0), 35), Err(Unheard::Nonce));
}

/// Источник ответил «нет такой точки»: второй раз о ней не спрашивают.
#[test]
fn an_absent_point_is_asked_once() {
    let keys = ["А", "Б"].iter().enumerate().map(|(who, operator)| Key {
        operator: (*operator).into(),
        key: key(seed(who)),
    });
    let mut poll = Poll::new(keys.collect());
    let hear = |poll: &mut Poll, who, nonce: u8, question: SourceQuestion, answer| {
        poll.ask(who, question.clone(), [nonce; 32], reading(0, 0))
            .unwrap();
        let reply = sign(seed(who), message([nonce; 32], question, answer));
        assert_eq!(poll.hear(who, &reply, &network(), reading(0, 0)), Ok(()));
    };
    let point = |number: u64| SourceAnswer::Checkpoint(named((&number, &[1; 32])));
    let latest = || SourceQuestion::Latest(Nothing {});
    hear(&mut poll, 0, 1, latest(), point(5));
    hear(&mut poll, 1, 2, latest(), point(3));
    assert_eq!(poll.missing(), [(0, 3)]);
    let asked = SourceQuestion::Checkpoint(CheckpointNumber { number: n(3) });
    let absent = SourceAnswer::Missing(LastCheckpoint { last: n(2) });
    hear(&mut poll, 0, 3, asked, absent);
    assert_eq!(poll.missing(), []);
}

/// Один оператор со своими выдуманными составами назвал две верные по себе точки с большим номером.
#[test]
fn one_operator_alone_makes_no_conflict() {
    let line = Line::new(105, 999, 0);
    let fake = |salt: u8| {
        let draft = Draft {
            committee: "REG",
            epoch: 900,
            height: 90_000,
            time: at(900),
            parent: [0; 32],
            records: vec![mark(900, [5; 32], 60)],
            salt,
        };
        (draft.id(), write(&draft.confirm(0, 60, &QUORUM)))
    };
    let fakes = [fake(1), fake(2)];
    let mut known = bodies(&[(&line, 105)]);
    for (id, bytes) in &fakes {
        let answer = check(bytes, &network(), None, None);
        assert!(matches!(answer, Answer::Valid(_)));
        known.insert(*id, answer);
    }
    let names = |operator, at: usize| {
        let mut said = knows(operator, &line, 105);
        said.points.insert(900, fakes[at].0);
        said
    };
    let with = |two: [Said; 2]| {
        let [one, other] = two;
        let said = [knows("А", &line, 105), knows("Б", &line, 105), one, other];
        poll(&said).judge(&known, &nothing_settled, &network(), Some(at(106)))
    };
    assert_eq!(number(&enough(with([names("В", 0), names("В", 1)]))), 105);
    assert!(matches!(
        with([names("В", 0), names("Г", 1)]),
        Judgement::Conflict(..)
    ));
}

#[test]
fn an_answer_fits_only_its_question() {
    let asked = |number| SourceQuestion::Checkpoint(CheckpointNumber { number: n(number) });
    let point = |number: u64| SourceAnswer::Checkpoint(named((&number, &[1; 32])));
    let missing = |last| SourceAnswer::Missing(LastCheckpoint { last: n(last) });
    let time = SourceAnswer::Time(TimeNow { time: n(1) });
    let halted = SourceAnswer::Halted(Halted {
        number: n(3),
        block: [1; 32],
        time: n(1),
    });
    let rows = [
        (
            SourceQuestion::Latest(Nothing {}),
            [true, true, false, false, false, false],
        ),
        (asked(3), [true, false, true, false, false, false]),
        (
            SourceQuestion::Time(Nothing {}),
            [false, false, false, false, true, false],
        ),
        (
            SourceQuestion::Halted(Nothing {}),
            [true, true, false, false, false, true],
        ),
    ];
    let answers = [point(3), point(2), missing(2), missing(3), time, halted];
    for (question, row) in rows {
        let got = answers.each_ref().map(|answer| fits(&question, answer));
        assert_eq!(got, row, "{question:?}");
    }
}

fn reading(count: u64, slept: u64) -> Reading {
    Reading {
        count: Duration::from_secs(count),
        slept: Duration::from_secs(slept),
        system: Duration::ZERO,
    }
}

/// Ответ «сейчас `time` секунд», вопрос задан при счётчике `count`.
fn now(time: u64, count: u64) -> time::Answer {
    time::Answer {
        zero: Duration::from_secs(time - count),
        error: Duration::ZERO,
    }
}

#[test]
fn confirmed_time_follows_the_rule_of_a07() {
    let mut clock = Clock::default();
    let begun = reading(10, 0);
    assert_eq!(clock.time(begun), None);
    assert!(clock.is_due(begun));
    let one = now(1_000, 10);
    assert_eq!(clock.check(begun, &[("А", one)]), Err(Doubt::FewSources));
    assert_eq!(
        clock.check(begun, &[("А", one), ("А", one)]),
        Err(Doubt::FewSources)
    );
    let far = now(1_061, 10);
    assert_eq!(
        clock.check(begun, &[("А", one), ("Б", far)]),
        Err(Doubt::Spread)
    );
    assert_eq!(clock.time(begun), None);
    // Расхождение ровно 60 с, берут самый поздний.
    let near = now(1_060, 10);
    assert_eq!(clock.check(begun, &[("А", one), ("Б", near)]), Ok(()));
    assert_eq!(clock.time(reading(15, 0)), Some(1_065_000));
    assert!(!clock.is_due(reading(3_609, 0)));
    assert!(clock.is_due(reading(3_610, 0)));
    // Источники пропали: счётчик идёт.
    assert_eq!(clock.check(reading(100, 0), &[]), Err(Doubt::FewSources));
    assert_eq!(clock.time(reading(100, 0)), Some(1_150_000));
    // Повторная проверка берёт большее.
    let less = now(1_140, 100);
    assert_eq!(
        clock.check(reading(100, 0), &[("А", less), ("Б", less)]),
        Ok(())
    );
    assert_eq!(clock.time(reading(100, 0)), Some(1_150_000));
    let more = now(5_000, 100);
    assert_eq!(
        clock.check(reading(100, 0), &[("А", more), ("Б", more)]),
        Ok(())
    );
    assert_eq!(clock.time(reading(100, 0)), Some(5_000_000));
    // Сон отменяет проверку, и прежнее время в новую не входит.
    assert_eq!(clock.time(reading(101, 1)), None);
    assert_eq!(
        clock.check(reading(101, 1), &[("А", one), ("Б", one)]),
        Ok(())
    );
    assert_eq!(clock.time(reading(101, 1)), Some(1_091_000));
}

/// Время источников точки относят к мигу вопроса.
#[test]
fn a_time_answer_belongs_to_the_moment_of_the_question() {
    let mut poll = Poll::new(vec![Key {
        operator: "А".into(),
        key: key(seed(0)),
    }]);
    let question = SourceQuestion::Time(Nothing {});
    let (sent, heard) = (reading(100, 0), reading(120, 0));
    poll.ask(0, question.clone(), [1; 32], sent).unwrap();
    let time: Time = n(START);
    let answer = SourceAnswer::Time(TimeNow { time });
    let reply = sign(seed(0), message([1; 32], question, answer));
    poll.hear(0, &reply, &network(), heard).unwrap();
    let zero = Duration::from_millis(START) - sent.count;
    let error = Duration::ZERO;
    assert_eq!(poll.times(), [("А", time::Answer { zero, error })]);
}
