//! Сверка с docs/d2/format-trust-samples.json: имена полей, правила записи, коды и цепочка хешей.
//! Длину, поля и байты каждого образца сверяет `samples`. Ожидаемые ответы дала программа автора описания.

use crate::json::Json;
use crate::net::CheckpointProof;
use crate::record::{Number, Positive};
use crate::samples::{named, sample as core_sample};
use crate::trust::*;
use crate::votes::VoteFrame;
use crate::wire::{self, Wire};
use crate::{List, Refusal, Valid, read, write};
use types::Label;

pub fn trust_samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-trust-samples.json"))
}

fn bytes_of(name: &str) -> Vec<u8> {
    trust_samples().at("образцы").at(name).at("hex").hex()
}

fn state(name: &str) -> State {
    let TrustData::State(state) = read::<TrustFrame>(&bytes_of(name)).unwrap().data;
    *state
}

fn heights() -> Heights {
    let Some(Cause::Heights(heights)) = state("остановка: блоки высоты").halt
    else {
        panic!("не блоки высоты")
    };
    (**heights).clone()
}

fn points() -> Points {
    let Some(Cause::Points(points)) = state("остановка: точки").halt else {
        panic!("не точки")
    };
    (**points).clone()
}

fn target() -> Target {
    Target {
        number: Number::new(1).unwrap(),
        height: Number::new(2).unwrap(),
        block: [4; 32],
    }
}

fn pair(first: u8, second: u8) -> Pair {
    Pair {
        place: PairPlace::Point(OfPoint {
            number: Number::new(1).unwrap(),
        }),
        first: [first; 32],
        second: [second; 32],
        truth: None,
    }
}

#[test]
fn every_field_has_the_name_of_the_description() {
    named!(heights(); ours "свой", theirs "чужой",);
    named!(points(); number "номер", ours "своя", theirs "чужая", proofs "свидетельства",);
    named!(Pair { truth: Some([3; 32]), ..pair(1, 2) };
        place "место", first "первый", second "второй", truth "верный",);
    named!(OfHeight { committee: Label::new("KA").unwrap(), height: Positive::new(7).unwrap() };
        committee "комитет", height "h",);
    named!(target(); number "номер", height "h", block "блок",);
    let disputes = |byte| vec![Valid::new(pair(byte, 9)).unwrap()];
    named!(State {
        link: List::new(vec![target()]).unwrap(),
        halt: Some(Cause::Version(Newer { point: None })),
        open: List::new(disputes(1)).unwrap(),
        closed: List::new(disputes(2)).unwrap(),
        ..state("основание: точка и сверка")
    }; version "версия", genesis_id "genesis_id", point "точка", since "отсчёт", link "сверка",
        halt "остановка", open "открытые", closed "разобранные",);
}

#[test]
fn a_broken_rule_is_refused() {
    let good = heights();
    let same = Heights {
        theirs: good.ours.clone(),
        ..good.clone()
    };
    assert_eq!(
        wire::read::<Valid<Heights>>(&wire::write(&same)),
        Err(Refusal::Link)
    );
    assert_eq!(Valid::new(same), Err(Refusal::Link));
    // Верный источник другой высоты: место не то.
    let other = crate::block::Source {
        header: core_sample("заголовок KA 41"),
        certificate: core_sample("сертификат высоты KA 41"),
    };
    let moved = Heights {
        theirs: Valid::new(other).unwrap(),
        ..good
    };
    assert_eq!(
        wire::read::<Valid<Heights>>(&wire::write(&moved)),
        Err(Refusal::Link)
    );

    let good = points();
    let same = Points {
        theirs: good.ours,
        ..good.clone()
    };
    assert_eq!(
        wire::read::<Valid<Points>>(&wire::write(&same)),
        Err(Refusal::Link)
    );
    let proofs = |count| vec![good.proofs.as_slice()[0].clone(); count];
    assert!(List::<Valid<CheckpointProof>, 1, 2>::new(proofs(1)).is_ok());
    for count in [0, 3] {
        let wrong = List::<Valid<CheckpointProof>, 1, 2>::new(proofs(count));
        assert_eq!(wrong, Err(Refusal::Limit), "{count}");
    }

    let same = pair(1, 1);
    assert_eq!(
        wire::read::<Valid<Pair>>(&wire::write(&same)),
        Err(Refusal::Link)
    );
    let pairs = |count| vec![Valid::new(pair(1, 2)).unwrap(); count];
    assert!(List::<Valid<Pair>, 0, 16>::new(pairs(16)).is_ok());
    assert_eq!(
        List::<Valid<Pair>, 0, 16>::new(pairs(17)),
        Err(Refusal::Limit)
    );
    assert!(List::<Target, 0, 16>::new(vec![target(); 16]).is_ok());
    assert_eq!(
        List::<Target, 0, 16>::new(vec![target(); 17]),
        Err(Refusal::Limit)
    );
    assert!(List::<Valid<Pair>, 0, 256>::new(pairs(256)).is_ok());
    assert_eq!(
        List::<Valid<Pair>, 0, 256>::new(pairs(257)),
        Err(Refusal::Limit)
    );
}

/// Версия состояния — первые два байта после кода. Длину байт чужой точки сверяют с остатком, ноль не длина.
#[test]
fn a_foreign_version_and_an_empty_point_are_refused() {
    let mut frame = bytes_of("основание: genesis");
    frame[14] = 2;
    assert_eq!(read::<TrustFrame>(&frame), Err(Refusal::Version));
    assert_eq!(wire::read::<Newer>(&[1, 0, 0, 0, 0]), Err(Refusal::Limit));
    assert_eq!(wire::read::<Newer>(&[1, 0, 0, 0, 2, 9]), Err(Refusal::Cut));
    assert!(wire::read::<Newer>(&[1, 0, 0, 0, 1, 9]).is_ok());
}

/// Журналы узла, голосов и основания чужих записей не читают.
#[test]
fn codes_of_other_formats_are_refused() {
    let mut frame = bytes_of("основание: genesis");
    assert_eq!(frame[12], 48);
    assert_eq!(read::<crate::node::NodeFrame>(&frame), Err(Refusal::Code));
    assert_eq!(read::<VoteFrame>(&frame), Err(Refusal::Code));
    for kind in (0..=255).filter(|kind| *kind != 48) {
        frame[12] = kind;
        assert_eq!(read::<TrustFrame>(&frame), Err(Refusal::Code), "{kind}");
    }
    for kind in (0..=255).filter(|kind| !matches!(kind, 1..=3)) {
        assert_eq!(wire::read::<Cause>(&[kind]), Err(Refusal::Code), "{kind}");
    }
    for kind in (0..=255).filter(|kind| !matches!(kind, 1..=2)) {
        assert_eq!(
            wire::read::<PairPlace>(&[kind]),
            Err(Refusal::Code),
            "{kind}"
        );
    }
}

/// Образцы автора — один журнал: каждая запись продолжает прежнюю.
#[test]
fn journal_hashes_match_the_samples() {
    let file = trust_samples();
    let mut before = file
        .at("общее")
        .at("номер журнала")
        .hex()
        .try_into()
        .unwrap();
    for (at, (name, _)) in file.at("образцы").map().iter().enumerate() {
        let frame: TrustFrame = read(&bytes_of(name)).unwrap();
        assert_eq!(frame.number.get(), at as u64 + 1, "{name}");
        assert_eq!(frame.expected_hash(&before), frame.hash, "{name}");
        assert_eq!(write(&frame), bytes_of(name), "{name}");
        before = frame.hash;
    }
}
