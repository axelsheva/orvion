//! Проверка точки: Q17, версии, переходы.

use super::*;
use crate::{Fault, NoNetwork, Transition};
use format::moves::PlanRecord;
use format::net::Class;
use format::proof::{PathFault, PointBytes, read_point};
use format::record::{Ground, Own};
use format::registry::{ChangeKind, Close, Handover, Plan};
use format::{Refusal, hash};

fn answer(bytes: &[u8]) -> Answer {
    check(bytes, &network(), None, None)
}

fn is_valid(answer: &Answer) -> bool {
    matches!(answer, Answer::Valid(_))
}

/// Составы эпох 5–8 начинаются с затравок 10, 14, 18, 22.
fn first(epoch: u64) -> u8 {
    (10 + 4 * (epoch - 5)) as u8
}

fn plan(epoch: u64, number: u64, members: u8) -> Content {
    Content::Plan(Box::new(PlanRecord::Change(Plan {
        kind: ChangeKind::Change,
        committee: label("REG"),
        epoch: n(epoch),
        number: n(number),
        members: committee(members),
    })))
}

fn own(seq: u64) -> Ground {
    Ground::Own(Own { seq: n(seq) })
}

fn draft(epoch: u64, height: u64, records: Vec<Content>) -> Draft {
    Draft {
        committee: "REG",
        epoch,
        height,
        time: at(epoch),
        parent: [0; 32],
        records,
        salt: 0,
    }
}

/// Переход `epoch` → `epoch + 1`: план на высоте 100·epoch + 50, передача на +60.
struct Step {
    plan: Content,
    handover: Content,
    signers: Vec<u8>,
    /// Затравка состава, который подписал оба блока, и эпоха в них.
    by: u8,
    place_epoch: u64,
    /// Высоты плана и передачи.
    heights: [u64; 2],
}

impl Step {
    fn new(epoch: u64) -> Self {
        let (low, high) = (100 * epoch + 50, 100 * epoch + 60);
        Self {
            plan: plan(epoch + 1, epoch + 1, first(epoch + 1)),
            handover: Content::Handover(Box::new(Handover {
                committee: label("REG"),
                plan: own(low * 10),
                closing: own(low * 10 + 1),
                ready: own(high * 10 - 1),
                height: n(high),
                snapshot: [0; 32],
            })),
            signers: QUORUM.to_vec(),
            by: first(epoch),
            place_epoch: epoch,
            heights: [low, high],
        }
    }

    fn build(&self) -> Transition {
        let confirm = |height, content: &Content| {
            let draft = draft(self.place_epoch, height, vec![content.clone()]);
            draft.confirm(0, self.by, &self.signers)
        };
        Transition {
            plan: confirm(self.heights[0], &self.plan),
            handover: confirm(self.heights[1], &self.handover),
        }
    }
}

fn point_of(epoch: u64) -> Vec<u8> {
    let draft = draft(
        epoch,
        100 * epoch + 1,
        vec![mark(epoch, [5; 32], first(epoch))],
    );
    write(&draft.confirm(0, first(epoch), &QUORUM))
}

fn with_chain(steps: &[Step]) -> Answer {
    let Answer::Valid(five) = answer(&point_of(5)) else {
        panic!("точка эпохи 5 неверна")
    };
    let chain: Vec<_> = steps.iter().map(Step::build).collect();
    let bytes = point_of(8);
    check(&bytes, &network(), Some(&five.known()), Some(&chain))
}

#[test]
fn q17_every_row_has_one_answer() {
    let line = Line::new(3, 9, 0);
    // а
    assert!(is_valid(&answer(&line.bytes(3, &QUORUM))));
    // б: вес 2 из 3 равных. Четвёртый валидатор здесь лишний, поэтому весов три.
    let mut two_thirds = line.drafts[&3].clone();
    let Content::Checkpoint(point) = &mut two_thirds.records[0] else {
        unreachable!()
    };
    let mut members = point.members.as_slice().to_vec();
    members[0].weight = n(3);
    members[3].weight = n(4);
    point.members = Valid::new(List::new(members).unwrap()).unwrap();
    // Вес состава 9, подписали 3 + 1 + 1 = 5, затем 3 + 1 + 4 = 8, затем ровно 2/3: 1 + 1 + 4 = 6.
    let by = |signers: &[u8]| answer(&write(&two_thirds.confirm(0, 1, signers)));
    assert_eq!(by(&[1, 2, 3]), Answer::Invalid(Fault::Certificate));
    assert_eq!(by(&[0, 1, 2]), Answer::Invalid(Fault::Certificate));
    assert!(is_valid(&by(&[0, 1, 3])));
    // в
    assert_eq!(
        with_chain(&[Step::new(5), Step::new(7)]),
        Answer::Invalid(Fault::Transition(6))
    );
    // г: алгоритм 2 в составе, номер и ID прочитаны.
    let (bytes, _) = foreign(&line.bytes(3, &QUORUM), Spot::Algorithm);
    assert!(matches!(answer(&bytes), Answer::Newer { number: 3, .. }));
    // д
    assert!(is_valid(&with_chain(&[
        Step::new(5),
        Step::new(6),
        Step::new(7)
    ])));
    // и: третий блок эпохи без записи точки.
    let other = draft(
        3,
        33,
        vec![Content::Close(Box::new(Close {
            plan: own(1),
            number: n(1),
            snapshot: [0; 32],
        }))],
    );
    assert_eq!(
        answer(&write(&other.confirm(0, 1, &QUORUM))),
        Answer::Invalid(Fault::Form(Refusal::Link))
    );
}

#[test]
fn a_chain_is_read_only_from_an_earlier_epoch() {
    let Answer::Valid(eight) = answer(&point_of(8)) else {
        panic!("точка эпохи 8 неверна")
    };
    let known = eight.known();
    for own in [known, epoch(known, 9)] {
        let answer = check(&point_of(8), &network(), Some(&own), Some(&[]));
        assert!(is_valid(&answer));
    }
    let empty = check(&point_of(8), &network(), Some(&epoch(known, 7)), Some(&[]));
    assert_eq!(empty, Answer::Invalid(Fault::Transition(7)));
    let none = check(&point_of(8), &network(), Some(&epoch(known, 7)), None);
    assert!(is_valid(&none));
}

#[test]
fn a_wrong_transition_is_refused() {
    let broken = |change: &dyn Fn(&mut Step)| {
        let mut steps = [Step::new(5), Step::new(6), Step::new(7)];
        change(&mut steps[1]);
        with_chain(&steps)
    };
    fn handover(step: &mut Step) -> &mut Handover {
        match &mut step.handover {
            Content::Handover(handover) => handover,
            _ => unreachable!(),
        }
    }
    assert!(is_valid(&broken(&|_| {})));
    type Change = Box<dyn Fn(&mut Step)>;
    let changes: Vec<(&str, Change)> = vec![
        ("чужой план", Box::new(|s| handover(s).plan = own(1))),
        (
            "другой комитет",
            Box::new(|s| handover(s).committee = label("KA")),
        ),
        (
            "не высота передачи",
            Box::new(|s| handover(s).height = n(659)),
        ),
        ("не тот состав", Box::new(|s| s.by = first(5))),
        ("не та эпоха", Box::new(|s| s.place_epoch = 5)),
        ("ровно 2/3 и меньше", Box::new(|s| s.signers = vec![0, 1])),
        (
            "план другой эпохи",
            Box::new(|s| s.plan = plan(8, 7, first(7))),
        ),
        (
            "план раньше прежней передачи",
            Box::new(|s| s.heights = [550, 660]),
        ),
        (
            "передача раньше плана",
            Box::new(|s| {
                s.heights = [665, 660];
                handover(s).plan = own(6_650);
            }),
        ),
        (
            "план другого комитета",
            Box::new(|s| {
                let Content::Plan(plan) = &mut s.plan else {
                    unreachable!()
                };
                let PlanRecord::Change(plan) = plan.as_mut() else {
                    unreachable!()
                };
                plan.committee = label("KA");
            }),
        ),
        (
            "вместо плана передача",
            Box::new(|s| s.plan = s.handover.clone()),
        ),
        (
            "вместо передачи план",
            Box::new(|s| s.handover = s.plan.clone()),
        ),
    ];
    for (name, change) in &changes {
        assert_eq!(
            broken(change),
            Answer::Invalid(Fault::Transition(6)),
            "{name}"
        );
    }
    // Состав плана не тот, что в следующем переходе: не сойдётся уже там.
    assert_eq!(
        broken(&|s| s.plan = plan(7, 7, 60)),
        Answer::Invalid(Fault::Transition(7))
    );
    // Последний состав не равен составу точки.
    let mut steps = [Step::new(5), Step::new(6), Step::new(7)];
    steps[2].plan = plan(8, 8, 60);
    assert_eq!(with_chain(&steps), Answer::Invalid(Fault::Transition(8)));
    // Лишний переход.
    let steps = [5, 6, 7, 8].map(Step::new);
    assert_eq!(with_chain(&steps), Answer::Invalid(Fault::Transition(9)));
    // Состав уже тот, что в точке, а эпоха ещё нет.
    let mut steps = [Step::new(5), Step::new(6)];
    steps[1].plan = plan(7, 7, first(8));
    assert_eq!(with_chain(&steps), Answer::Invalid(Fault::Transition(7)));
}

/// Высоты растут: своя точка, план, передача, точка.
#[test]
fn the_chain_stands_between_the_two_points() {
    let Answer::Valid(five) = answer(&point_of(5)) else {
        panic!("точка эпохи 5 неверна")
    };
    let chain = [5, 6, 7].map(|epoch| Step::new(epoch).build());
    let with = |own_height, point_height| {
        let own = Known {
            height: own_height,
            ..five.known()
        };
        let point = draft(8, point_height, vec![mark(8, [5; 32], first(8))]);
        let bytes = write(&point.confirm(0, first(8), &QUORUM));
        check(&bytes, &network(), Some(&own), Some(&chain))
    };
    assert!(is_valid(&with(549, 761)));
    assert_eq!(with(550, 761), Answer::Invalid(Fault::Transition(5)));
    assert_eq!(with(549, 760), Answer::Invalid(Fault::Transition(8)));
}

#[test]
fn the_record_place_network_and_first_point_are_checked() {
    let line = Line::new(3, 9, 0);
    let mut two = line.drafts[&3].clone();
    two.records.insert(0, two.records[0].clone());
    let by = |place| answer(&write(&two.confirm(place, 1, &QUORUM)));
    assert_eq!(by(0), Answer::Invalid(Fault::NotLast));
    assert!(is_valid(&by(1)));
    let mut first = line.drafts[&1].clone();
    first.records = vec![mark(1, [5; 32], 1)];
    let bytes = write(&first.confirm(0, 1, &QUORUM));
    assert_eq!(answer(&bytes), Answer::Invalid(Fault::First));
    let mut alien = line.drafts[&3].clone();
    alien.committee = "KA";
    let bytes = write(&alien.confirm(0, 1, &QUORUM));
    assert_eq!(
        answer(&bytes),
        Answer::Invalid(Fault::Path(PathFault::Record))
    );
    let genesis = genesis(START + 1);
    let other = Network::new(genesis_id(&genesis), &["А", "Б"], &genesis).unwrap();
    assert_eq!(
        check(&line.bytes(3, &QUORUM), &other, None, None),
        Answer::Invalid(Fault::Path(PathFault::Network))
    );
    // Подпись чужого назначения, повтор места и место вне состава.
    let mut source = Source::clone(&line.drafts[&3].source(1, &QUORUM));
    let members = committee(1);
    assert!(format::proof::quorum(&members, &source.certificate));
    source.certificate.kind = VoteKind::Prevote;
    assert!(!format::proof::quorum(&members, &source.certificate));
    source.certificate.kind = VoteKind::Precommit;
    let mut signed = source.certificate.signatures.as_slice().to_vec();
    signed[2].index = n(4);
    source.certificate.signatures = signatures(signed);
    assert!(!format::proof::quorum(&members, &source.certificate));
    // Лишняя подпись вне состава портит и достаточный вес.
    let mut source = Source::clone(&line.drafts[&3].source(1, &QUORUM));
    let mut signed = source.certificate.signatures.as_slice().to_vec();
    let mut extra = signed[0].clone();
    extra.index = n(4);
    signed.push(extra);
    source.certificate.signatures = signatures(signed);
    assert!(!format::proof::quorum(&members, &source.certificate));
}

enum Spot {
    Algorithm,
}

/// Пересчитать хеш журнала после правки записи. В блоке одна запись.
fn seal(bytes: &mut [u8], record: usize, journal: usize) {
    let leaf = hash(0x20, &bytes[record..]);
    let sealed = journal_hash(&[9; 32], 1, &leaf);
    bytes[journal..journal + 32].copy_from_slice(&sealed);
}

/// Где начинаются запись и хеш журнала.
fn places(bytes: &[u8]) -> (usize, usize) {
    let Ok(PointBytes::Known(proof)) = read_point(bytes) else {
        panic!("точка не читается")
    };
    let record = bytes.len() - write(&proof.confirmation.path.record).len();
    let journal = proof.confirmation.source.header.journal;
    let at = bytes.windows(32).position(|part| part == journal).unwrap();
    (record, at)
}

fn foreign(good: &[u8], spot: Spot) -> (Vec<u8>, usize) {
    let (record, journal) = places(good);
    let Spot::Algorithm = spot;
    // Алгоритм стоит прямо перед ключом голоса.
    let key = key(1);
    let at = record
        + good[record..]
            .windows(1_952)
            .position(|part| part == &key[..])
            .unwrap()
        - 1;
    let mut bytes = good.to_vec();
    bytes[at] = 2;
    seal(&mut bytes, record, journal);
    (bytes, at)
}

/// Каждый байт точки по очереди равен 2. Чужая версия — ровно поля версии и алгоритма.
#[test]
fn only_version_and_algorithm_fields_give_an_unknown_version() {
    let line = Line::new(1, 9, 0);
    let good = line.bytes(1, &[0]);
    let (record, journal) = places(&good);
    let read = |at: usize, value: u8| {
        let mut bytes = good.clone();
        bytes[at] = value;
        if at >= record {
            seal(&mut bytes, record, journal);
        }
        read_point(&bytes)
    };
    let (mut newer, mut wrapper) = (Vec::new(), Vec::new());
    for at in (0..good.len()).filter(|at| good[*at] != 2) {
        match read(at, 2) {
            Ok(PointBytes::Newer(..)) => newer.push(at),
            Ok(PointBytes::Wrapper) => wrapper.push(at),
            _ => {}
        }
    }
    // Заголовок: версия и rules_v. Запись: store_v, rules_v, wire_v, protection_v — по два байта.
    // И четыре алгоритма состава.
    assert_eq!(newer.len(), 2 * (2 + 4) + 4, "{newer:?}");
    // Версия подтверждения, в сертификате версия и rules_v, его алгоритм.
    assert_eq!(wrapper.len(), 2 * 3 + 1, "{wrapper:?}");
    for at in newer.iter().chain(&wrapper) {
        if good[*at] == 1 {
            let refusal = read(*at, 0).unwrap_err();
            assert!([Refusal::Version, Refusal::Code].contains(&refusal));
        }
    }
    // Чужой сертификат — дело пира, ответ «неверно».
    let mut bytes = good.clone();
    bytes[wrapper[0]] = 2;
    assert_eq!(answer(&bytes), Answer::Invalid(Fault::Wrapper));
    // Настоящая новая версия стоит и в заголовке, и в сертификате.
    bytes[newer[0]] = 2;
    assert!(matches!(answer(&bytes), Answer::Newer { number: 1, .. }));
}

#[test]
fn an_unknown_version_with_another_fault_is_invalid() {
    let good = Line::new(1, 9, 0).bytes(1, &QUORUM);
    let (record, journal) = places(&good);
    let (bytes, at) = foreign(&good, Spot::Algorithm);
    let Answer::Newer { id, .. } = answer(&bytes) else {
        panic!("версия известна")
    };
    // ID — от байтов как есть: заголовок стоит после версии подтверждения.
    let Ok(PointBytes::Newer(proof, _)) = read_point(&bytes) else {
        panic!("версия известна")
    };
    let header = write(&proof.confirmation.source.header).len();
    assert_eq!(id, hash(0x30, &bytes[2..2 + header]));
    // Запись не сошлась с заголовком.
    let mut unsealed = good.clone();
    unsealed[at] = 2;
    assert_eq!(
        answer(&unsealed),
        Answer::Invalid(Fault::Form(Refusal::Link))
    );
    // Порча формы другого поля: первый байт содержания записи — код вида.
    let mut broken = bytes.clone();
    broken.truncate(bytes.len() - 1);
    assert_eq!(answer(&broken), Answer::Invalid(Fault::Form(Refusal::Cut)));
    let mut zero = bytes.clone();
    let last = zero.len() - 1;
    zero[last] = 0;
    seal(&mut zero, record, journal);
    assert_eq!(
        answer(&zero),
        Answer::Invalid(Fault::Form(Refusal::Version))
    );
    // Чужая сеть.
    let genesis = genesis(START + 1);
    let other = Network::new(genesis_id(&genesis), &["А", "Б"], &genesis).unwrap();
    assert_eq!(
        check(&bytes, &other, None, None),
        Answer::Invalid(Fault::Path(PathFault::Network))
    );
    // Не последняя запись блока.
    let mut two = Line::new(1, 9, 0).drafts[&1].clone();
    two.records.push(two.records[0].clone());
    let mut bytes = write(&proof_of(&two));
    let version = 3;
    bytes[version] = 2;
    assert_eq!(answer(&bytes), Answer::Invalid(Fault::NotLast));
    // Места 2 в блоке из двух записей нет, хотя соседи сходятся и с ним.
    let mut outside = two.confirm(1, 1, &QUORUM);
    outside.path.place = n(2);
    let mut bytes = write(&outside);
    bytes[version] = 2;
    assert_eq!(read_point(&bytes), Err(Refusal::Link));
    // Точка другого комитета.
    let mut alien = Line::new(1, 9, 0).drafts[&1].clone();
    alien.committee = "KA";
    let mut bytes = write(&proof_of(&alien));
    bytes[version] = 2;
    assert_eq!(
        answer(&bytes),
        Answer::Invalid(Fault::Path(PathFault::Network))
    );
    // Предел длины назван раньше, чем прочитана версия.
    let long = vec![0; Class::History.limit() + 1];
    assert_eq!(answer(&long), Answer::Invalid(Fault::Form(Refusal::Limit)));
}

fn proof_of(draft: &Draft) -> Confirmation {
    draft.confirm(0, 1, &QUORUM)
}

/// N17 · ж и AC-3: genesis ID.
#[test]
fn a_genesis_id_needs_two_sources_and_its_own_file() {
    let genesis = genesis(START);
    let id = genesis_id(&genesis);
    let new = |id, sources: &[&str]| Network::new(id, sources, &genesis).err();
    assert_eq!(new(id, &["САЙТ"]), Some(NoNetwork::FewSources));
    assert_eq!(new(id, &["САЙТ", "САЙТ"]), Some(NoNetwork::FewSources));
    assert_eq!(new([1; 32], &["А", "Б"]), Some(NoNetwork::OtherGenesis));
    assert_eq!(new(id, &["А", "Б"]), None);
}
