//! Границы правил после спора, которых нет в примерах A07: что теряют, что помнят и чего не принимают.

use super::sources::{enough, judge, knows};
use super::story::{SPOT, branch, down, entered, meet, nothing, resumed, split, with_own};
use super::*;
use crate::{Accepted, Admission, Conflict, Error, Kept, Lack, Linked, NotAccepted};
use format::trust::{Cause, Newer, OfHeight, OfPoint, Pair, PairPlace, State, Target, TrustData};
use store::Journal;

fn of_height(committee: &str, height: u64) -> PairPlace {
    PairPlace::Height(OfHeight {
        committee: label(committee),
        height: n(height),
    })
}

fn of_point(number: u64) -> PairPlace {
    PairPlace::Point(OfPoint { number: n(number) })
}

fn pair(place: PairPlace, first: Hash, second: Hash, truth: Option<Hash>) -> Valid<Pair> {
    Valid::new(Pair {
        place,
        first,
        second,
        truth,
    })
    .unwrap()
}

/// Узел от genesis, в журнале которого уже лежат споры.
fn recorded(folder: &Folder, open: Vec<Valid<Pair>>, closed: Vec<Valid<Pair>>) -> Trust<Dir> {
    written(folder, blank(open, closed))
}

fn blank(open: Vec<Valid<Pair>>, closed: Vec<Valid<Pair>>) -> State {
    State {
        version: Version,
        genesis_id: id(),
        point: None,
        since: n(START),
        link: List::new(vec![]).unwrap(),
        halt: None,
        open: List::new(open).unwrap(),
        closed: List::new(closed).unwrap(),
    }
}

fn written(folder: &Folder, state: State) -> Trust<Dir> {
    let journal = Journal::create(Dir::create(&folder.0).unwrap(), [7; 32]).unwrap();
    let data = vec![TrustData::State(Box::new(state))];
    drop(journal.commit(data, Vec::new).unwrap());
    folder.open()
}

fn refused<T>(result: Result<T, Error>) -> &'static str {
    match result {
        Err(Error::Refused(why)) => why,
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("принято"),
    }
}

/// Блок комитета KA эпохи 0.
fn of_ka(height: u64, parent: Hash, salt: u8) -> Draft {
    Draft {
        committee: "KA",
        epoch: 0,
        height,
        time: at(100),
        parent,
        records: vec![mark(1, [0; 32], 30)],
        salt,
    }
}

fn external(line: &Line, number: u64) -> crate::External {
    let said = [knows("А", line, number), knows("Б", line, number)];
    enough(judge(&said, &[(line, number)], at(number + 1)))
}

/// После остановки своя история выше общей точки проиграла: внешнюю точку берут вместо неё.
#[test]
fn the_lost_own_point_gives_way_to_the_external_one() {
    let line = Line::new(105, 999, 0);
    let other = Line::new(105, 101, 1);
    let folder = Folder::new();
    let saved = |number| Some(line.id(number));
    // Спор о точке 103, своя точка — 105.
    let trust = with_own(&folder, &line, 105);
    let (trust, accepted) = trust
        .accept(external(&other, 103), &saved, NO_CLOSING)
        .unwrap();
    assert_eq!(accepted, Accepted::Stopped);
    let trust = folder.restart(trust.resume().unwrap());
    let (trust, accepted) = trust
        .accept(external(&other, 103), &saved, NO_CLOSING)
        .unwrap();
    assert_eq!(accepted, Accepted::Checked);
    let trust = folder.restart(trust);
    assert_eq!((trust.own().id, trust.wanted()), (other.id(103), None));

    // Спор о высоте 1005, своя точка — 101 на высоте 1011.
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 101);
    let [ours, theirs] = split();
    let (trust, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);
    let (trust, accepted) = entered(trust.resume().unwrap(), &other, 101);
    assert_eq!(accepted, Accepted::Checked);
    assert_eq!(trust.own().id, other.id(101));
}

/// Своя точка ниже спора не проиграла: с ней сверяют внешнюю.
#[test]
fn an_own_point_below_the_dispute_is_still_compared() {
    let line = Line::new(103, 999, 0);
    let folder = Folder::new();
    let (trust, accepted) = entered(resumed(&folder, &line), &line, 103);
    assert_eq!(accepted, Accepted::Unchecked);
    assert_eq!(trust.wanted(), Some(102));

    // Спор другого комитета о своей точке реестра не говорит ничего, хоть его высота и ниже.
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let [ours, theirs] = [1, 2].map(|salt| of_ka(480, [3; 32], salt).source(30, &QUORUM));
    let (trust, conflict) = trust
        .conflict(&committee(30), &ours, &theirs, &[], &nothing, at(101))
        .unwrap();
    assert_eq!(conflict, Conflict::Stopped);
    let closing = Closing {
        recorded: &|_, _| Some(480),
        choices: &[],
    };
    let trust = trust.resume().unwrap();
    let (trust, accepted) = trust
        .accept(external(&line, 103), &|_| None, closing)
        .unwrap();
    assert_eq!(accepted, Accepted::Unchecked);
    assert_eq!(trust.wanted(), Some(102));
}

#[test]
fn a_stopped_node_accepts_and_compares_nothing() {
    let line = Line::new(103, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100).stop_version(None).unwrap();
    let why = refused(trust.accept(external(&line, 103), &|_| None, NO_CLOSING));
    assert_eq!(why, "узел остановлен");
    // Остановка посреди сверки.
    let (trust, accepted) = entered(folder.open().resume().unwrap(), &line, 103);
    assert_eq!(accepted, Accepted::Unchecked);
    let trust = trust.stop_version(None).unwrap();
    assert_eq!(
        refused(trust.link(&line.bytes(102, &[]))),
        "узел остановлен"
    );
}

/// Старая внешняя точка подтверждает свою историю, но отсчёт назад не двигает.
#[test]
fn an_older_external_point_does_not_change_the_age() {
    let line = Line::new(105, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 105);
    let saved = |number| Some(line.id(number));
    let (trust, _) = trust
        .accept(external(&line, 103), &saved, NO_CLOSING)
        .unwrap();
    assert_eq!(trust.basis(Some(at(106))), Basis::Enough { age: HOUR });
}

/// Точка 102 называет прежней точку с номером 99: номера в ряду обязаны идти подряд.
#[test]
fn a_link_with_a_skipped_number_is_refused() {
    let mut line = Line::new(102, 999, 0);
    let before = line.id(99);
    line.drafts.get_mut(&102).unwrap().records = vec![mark(102, before, 1)];
    let folder = Folder::new();
    let (trust, accepted) = entered(with_own(&folder, &line, 100), &line, 102);
    assert_eq!(accepted, Accepted::Unchecked);
    let (trust, linked) = trust.link(&line.bytes(99, &[])).unwrap();
    assert_eq!((linked, trust.wanted()), (Linked::Bad, Some(101)));
}

/// Верный номер, верная ссылка и большая высота нужны все сразу.
#[test]
fn the_next_own_point_needs_number_link_and_height() {
    let line = Line::new(96, 999, 0);
    for (number, height) in [(97, 961), (96, 951), (96, 950)] {
        let mut next = line.clone();
        let draft = next.drafts.get_mut(&96).unwrap();
        draft.records = vec![mark(number, line.id(95), 1)];
        draft.height = height;
        let folder = Folder::new();
        let trust = with_own(&folder, &line, 95);
        let why = refused(trust.advance(next.point(96)));
        assert_eq!(why, "точка не продолжает свою", "{number} {height}");
    }
}

#[test]
fn points_with_different_numbers_are_no_conflict() {
    let line = Line::new(101, 999, 0);
    let trust = Folder::new().create();
    let why = refused(trust.stop_sources(&line.point(100), &line.point(101)));
    assert_eq!(why, "у точек разные номера");
}

/// Место в сертификате другое, а ID блока и подписи верны.
#[test]
fn a_certificate_of_another_place_is_refused() {
    let line = Line::new(100, 999, 0);
    let [ours, theirs] = split();
    let good = ours.source(1, &QUORUM);
    let mut moved = Source::clone(&theirs.source(1, &QUORUM));
    moved.certificate.place.height = n(SPOT + 1);
    let message = write(&moved.certificate.message());
    let sign = |index: u8| Signed {
        index: n(u64::from(index)),
        signature: permit(Purpose::Precommit, &[1 + index; 32], &message)
            .unwrap()
            .signature,
    };
    moved.certificate.signatures = signatures(QUORUM.map(sign).to_vec());
    assert!(format::proof::quorum(&committee(1), &moved.certificate));
    let moved = Valid::new(moved).unwrap();
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let meet = |trust: Trust<Dir>, ours, theirs| {
        trust.conflict(&committee(1), ours, theirs, &[], &nothing, at(101))
    };
    let (trust, conflict) = meet(trust, &good, &moved).unwrap();
    assert_eq!(conflict, Conflict::Bad);
    // Своё слабое подтверждение — ошибка вызывающего, а не спор.
    let weak = ours.source(1, &[0, 1]);
    let why = refused(meet(trust, &weak, &theirs.source(1, &QUORUM)));
    assert_eq!(why, "своё подтверждение неверно");
}

/// Разобрана пара блоков, а не высота: третий блок — новое противоречие.
#[test]
fn a_third_block_of_a_settled_height_is_a_new_conflict() {
    let line = Line::new(101, 999, 0);
    let folder = Folder::new();
    let (trust, _) = entered(resumed(&folder, &line), &line, 101);
    let [ours, mut third] = split();
    third.salt = 3;
    let (_, conflict) = meet(trust, &ours, &third, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);

    // С точками то же.
    let folder = Folder::new();
    let closed = vec![pair(of_point(5), [1; 32], [2; 32], Some([1; 32]))];
    let trust = recorded(&folder, vec![], closed);
    assert!(trust.is_settled(5, &[2; 32], &[1; 32]));
    assert!(!trust.is_settled(5, &[1; 32], &[3; 32]));
    assert!(!trust.is_settled(5, &[3; 32], &[1; 32]));
}

/// Точка реестра не опора для ветки другого комитета, даже если высота и ссылка совпали.
#[test]
fn a_registry_point_does_not_root_another_committee() {
    let line = Line::new(100, 999, 0);
    let folder = Folder::new();
    let closed = vec![pair(of_height("KA", 480), [1; 32], [2; 32], Some([1; 32]))];
    let (trust, _) = entered(recorded(&folder, vec![], closed), &line, 100);
    let height = trust.own().height + 1;
    let ours = of_ka(height, [8; 32], 1).source(30, &QUORUM);
    let theirs = of_ka(height, trust.own().id, 2).source(30, &QUORUM);
    let (_, conflict) = trust
        .conflict(&committee(30), &ours, &theirs, &[], &nothing, at(101))
        .unwrap();
    assert_eq!(conflict, Conflict::Headers);
}

/// Помнят 256 последних споров: 257-й вытесняет самый старый.
#[test]
fn the_oldest_settled_pair_is_forgotten() {
    let line = Line::new(5, 9, 0);
    let folder = Folder::new();
    let closed = (1..=256).map(|number| pair(of_point(number), [1; 32], [2; 32], None));
    let open = vec![pair(of_point(3), [3; 32], [4; 32], None)];
    let trust = recorded(&folder, open, closed.collect());
    let (trust, accepted) = entered(trust, &line, 5);
    assert_eq!(accepted, Accepted::Checked);
    let trust = folder.restart(trust);
    let knows = |number, first| trust.is_settled(number, &[first; 32], &[first + 1; 32]);
    assert!(!knows(1, 1));
    assert!(knows(2, 1) && knows(256, 1));
    assert!(knows(3, 3));
}

/// Ряд назад даёт верный блок только своей высоте своего комитета и только там, где его не знали.
#[test]
fn a_found_block_settles_only_its_own_height() {
    let low = of_ka(479, [3; 32], 1);
    let [ours, theirs] = [1, 2].map(|salt| of_ka(480, low.id(), salt));
    let named = of_ka(481, ours.id(), 1);
    let ids = (ours.id(), theirs.id());
    let closed = vec![
        pair(of_height("KA", 480), ids.0, ids.1, None),
        pair(of_height("KA", 470), [1; 32], [2; 32], None),
        pair(of_height("KB", 480), [1; 32], [2; 32], None),
        pair(of_height("KC", 480), [1; 32], [2; 32], Some([1; 32])),
    ];
    let ka = label("KA");
    let folder = Folder::new();
    let trust = recorded(&folder, vec![], closed);
    let headers = [&named, &ours, &low].map(|block| block.header().0);
    // Лишний заголовок ниже найденного, хоть он и верен.
    let (trust, is_found) = trust
        .settle(&ka, n(480), Some(named.id()), &headers)
        .unwrap();
    assert!(!is_found);
    // Ряд другого комитета.
    let (trust, is_found) = trust
        .settle(&label("KB"), n(480), Some(named.id()), &headers[..2])
        .unwrap();
    assert!(!is_found);
    // Опору реестра вызывающий не назначает.
    let registry = trust.settle(&label("REG"), n(480), Some(named.id()), &headers[..2]);
    assert_eq!(refused(registry), "опору реестра даёт своя точка");
    let (trust, is_found) = folder
        .open()
        .settle(&ka, n(480), Some(named.id()), &headers[..2])
        .unwrap();
    assert!(is_found);
    let trust = folder.restart(trust);
    assert_eq!(trust.admits(&ka, 480, &theirs.id()), Admission::No);
    assert_eq!(trust.admits(&ka, 470, &[1; 32]), Admission::Unknown);
    assert_eq!(
        trust.admits(&label("KB"), 480, &[1; 32]),
        Admission::Unknown
    );
    // Ряд от принятого блока сильнее прежнего выбора операторов.
    let of_kc = Draft {
        committee: "KC",
        ..of_ka(480, [3; 32], 7)
    };
    let (trust, is_found) = trust
        .settle(&label("KC"), n(480), Some(of_kc.id()), &[of_kc.header().0])
        .unwrap();
    assert!(is_found);
    assert_eq!(trust.admits(&label("KC"), 480, &[1; 32]), Admission::No);
    assert_eq!(trust.admits(&label("KC"), 480, &of_kc.id()), Admission::Yes);
}

/// Две разобранные высоты: ветку проверяют до нижней.
#[test]
fn a_branch_is_read_down_to_the_lowest_settled_height() {
    let line = Line::new(101, 999, 0);
    let lost = branch([6; 32], SPOT, SPOT + 9, 2);
    let low = lost[0].id();
    let folder = Folder::new();
    let closed = vec![
        pair(of_height("REG", SPOT), [1; 32], low, Some([1; 32])),
        pair(of_height("REG", SPOT + 4), [1; 32], [2; 32], Some([1; 32])),
    ];
    let state = State {
        point: Some(line.point(101).proof().clone()),
        since: n(at(101)),
        ..blank(vec![], closed)
    };
    let trust = written(&folder, state);
    let top = lost.last().unwrap();
    let ours = super::story::block(SPOT + 9, at(101), [8; 32], 1);
    let (trust, conflict) = meet(trust, &ours, top, &down(&lost)[..6], &nothing, at(102));
    assert_eq!(conflict, Conflict::Headers);
    let (_, conflict) = meet(trust, &ours, top, &down(&lost), &nothing, at(102));
    assert_eq!(conflict, Conflict::Old);
}

/// Разобранный спор точек закрывает и их блоки: ни повтор, ни ветка от отвергнутой точки узел не остановят.
#[test]
fn a_settled_point_is_rejected_also_as_a_block() {
    let line = Line::new(105, 999, 0);
    let other = Line::new(105, 101, 1);
    let folder = Folder::new();
    let saved = |number| Some(line.id(number));
    let trust = with_own(&folder, &line, 105);
    let enter = |trust: Trust<Dir>| {
        trust
            .accept(external(&other, 103), &saved, NO_CLOSING)
            .unwrap()
    };
    let (trust, _) = enter(trust);
    let (trust, accepted) = enter(trust.resume().unwrap());
    assert_eq!(accepted, Accepted::Checked);
    let reg = label("REG");
    let (good, bad) = (&other.drafts[&103], &line.drafts[&103]);
    assert_eq!(trust.admits(&reg, 1_031, &bad.id()), Admission::No);
    assert_eq!(trust.admits(&reg, 1_031, &good.id()), Admission::Yes);
    assert_eq!(trust.admits(&reg, 1_032, &[1; 32]), Admission::Yes);
    let (mut trust, conflict) = meet(trust, good, bad, &[], &nothing, at(106));
    assert_eq!(conflict, Conflict::Old);

    // Выше точки: от отвергнутой, от принятой и от неизвестного блока.
    let up = |height, parent, salt| Draft {
        epoch: 103,
        ..super::story::block(height, at(103), parent, salt)
    };
    let ours = up(1_033, [8; 32], 1);
    for (root, wanted) in [
        (bad.id(), Conflict::Old),
        (good.id(), Conflict::Stopped),
        ([9; 32], Conflict::Headers),
    ] {
        let low = up(1_032, root, 2);
        let top = up(1_033, low.id(), 2);
        let conflict;
        (trust, conflict) = meet(trust, &ours, &top, &[], &nothing, at(104));
        assert_eq!(conflict, Conflict::Headers);
        let folder = Folder::new();
        let closed = vec![pair(of_point(103), bad.id(), good.id(), Some(good.id()))];
        let (fresh, _) = entered(recorded(&folder, vec![], closed), &other, 103);
        let (_, conflict) = meet(fresh, &ours, &top, &[low.header().0], &nothing, at(104));
        assert_eq!(conflict, wanted);
    }
}

/// Верная точка ещё не известна: спорных не берут, пока ряд от своей точки не дойдёт до их номера.
#[test]
fn an_unknown_point_waits_for_the_links() {
    let line = Line::new(105, 999, 0);
    let (bad, third) = ([7; 32], [6; 32]);
    let good = line.id(102);
    let reg = label("REG");
    // Верной может быть и третья точка.
    for pairs in [[bad, good], [bad, third]] {
        let closed = vec![
            pair(of_point(102), pairs[0], pairs[1], None),
            pair(of_point(200), bad, third, None),
        ];
        let folder = Folder::new();
        let state = State {
            point: Some(line.point(105).proof().clone()),
            since: n(at(105)),
            ..blank(vec![], closed)
        };
        let trust = written(&folder, state);
        for id in pairs {
            assert_eq!(trust.admits(&reg, 1_021, &id), Admission::Unknown);
        }
        let ours = super::story::block(2_000, at(105), [8; 32], 1);
        let theirs = super::story::block(2_000, at(105), bad, 2);
        let (trust, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(106));
        assert_eq!(conflict, Conflict::OwnHistory);
        assert_eq!(trust.wanted(), Some(104));
        let (trust, _) = trust.link(&line.bytes(104, &[])).unwrap();
        assert_eq!(trust.wanted(), Some(103));
        // Точка 103 называет верную 102, дальше идти незачем: номер 200 выше своей точки.
        let (trust, linked) = trust.link(&line.bytes(103, &[])).unwrap();
        assert_eq!((linked, trust.wanted()), (Linked::Checked, None));
        assert_eq!(
            refused(trust.link(&line.bytes(102, &[]))),
            "сверка не начата"
        );
        let trust = folder.open();
        assert_eq!(trust.wanted(), None);
        assert_eq!(trust.admits(&reg, 1_021, &pairs[0]), Admission::No);
        let second = [Admission::No, Admission::Yes][usize::from(pairs[1] == good)];
        assert_eq!(trust.admits(&reg, 1_021, &pairs[1]), second);
    }
}

/// Место следующей точки спорное: её берут, только когда верной признана она сама.
#[test]
fn an_own_new_point_needs_an_undisputed_place() {
    let line = Line::new(97, 999, 0);
    let id = line.id(96);
    let cases = [
        (of_point(96), None, Admission::Unknown),
        (of_point(96), Some([7; 32]), Admission::No),
        (of_point(96), Some(id), Admission::Yes),
        (of_height("REG", 961), None, Admission::Unknown),
        (of_height("REG", 961), Some([7; 32]), Admission::No),
        (of_height("REG", 961), Some(id), Admission::Yes),
        (of_point(97), None, Admission::Yes),
        (of_height("KA", 961), None, Admission::Yes),
    ];
    for (place, truth, admission) in cases {
        let folder = Folder::new();
        let state = State {
            point: Some(line.point(95).proof().clone()),
            since: n(at(95)),
            ..blank(vec![], vec![pair(place, [7; 32], [6; 32], truth)])
        };
        let trust = written(&folder, state);
        assert_eq!(trust.admits_point(&line.point(96)), admission);
        match admission {
            Admission::Yes => assert_eq!(trust.advance(line.point(96)).unwrap().own().id, id),
            _ => assert!(refused(trust.advance(line.point(96))).starts_with("место точки")),
        }
    }
    // Два спора об одном номере: верная известна лишь для одного.
    let pairs = [Some(id), None].map(|truth| pair(of_point(96), [7; 32], id, truth));
    let state = State {
        point: Some(line.point(95).proof().clone()),
        since: n(at(95)),
        ..blank(vec![], pairs.to_vec())
    };
    let trust = written(&Folder::new(), state);
    assert_eq!(trust.admits_point(&line.point(96)), Admission::Unknown);
    // Спор об этом номере ещё открыт, а точка — третья.
    let state = State {
        point: Some(line.point(95).proof().clone()),
        since: n(at(95)),
        ..blank(vec![pair(of_point(96), [7; 32], [6; 32], None)], vec![])
    };
    let trust = written(&Folder::new(), state);
    assert_eq!(trust.admits_point(&line.point(96)), Admission::Unknown);
}

/// Операторы выбрали ветку, а принятая потом точка стоит на другой: верный блок дала она.
#[test]
fn an_accepted_point_replaces_the_choice() {
    let reg = label("REG");
    // Спор точек, своя точка — ещё genesis.
    let (line, other) = (Line::new(105, 999, 0), Line::new(105, 101, 1));
    let folder = Folder::new();
    let trust = folder
        .create()
        .stop_sources(&line.point(103), &other.point(103))
        .unwrap();
    let choices = [("А", line.id(103)), ("Б", line.id(103))];
    let chosen = Closing {
        recorded: &|_, _| None,
        choices: &choices,
    };
    let start = crate::External {
        point: None,
        since: at(105),
    };
    let (trust, _) = trust
        .resume()
        .unwrap()
        .accept(start, &|_| None, chosen)
        .unwrap();
    assert_eq!(trust.admits(&reg, 1_031, &line.id(103)), Admission::Yes);
    let (trust, accepted) = entered(trust, &other, 105);
    assert_eq!(accepted, Accepted::Checked);
    let mut trust = folder.restart(trust);
    while let Some(number) = trust.wanted() {
        trust = trust.link(&other.bytes(number, &[])).unwrap().0;
    }
    assert_eq!(trust.admits(&reg, 1_031, &other.id(103)), Admission::Yes);
    assert_eq!(trust.admits(&reg, 1_031, &line.id(103)), Admission::No);
    // Спор высоты между своей точкой 100 и принятой 101.
    let line = Line::new(101, 999, 0);
    let [one, two] = split();
    let choices = [("А", one.id()), ("Б", one.id())];
    let chosen = Closing {
        recorded: &|_, _| None,
        choices: &choices,
    };
    let folder = Folder::new();
    let (trust, _) = resumed(&folder, &line)
        .accept(external(&line, 100), &|_| None, chosen)
        .unwrap();
    assert_eq!(trust.admits(&reg, SPOT, &one.id()), Admission::Yes);
    let trust = folder.restart(entered(trust, &line, 101).0);
    assert_eq!(trust.admits(&reg, SPOT, &one.id()), Admission::Unknown);
    assert_eq!(trust.admits(&reg, SPOT, &two.id()), Admission::Unknown);
}

/// Принятая точка забывает выбор только там, куда дошла сама, и не трогает то, что ниже своей прежней.
#[test]
fn an_accepted_point_forgets_only_what_it_reached() {
    let line = Line::new(105, 999, 0);
    let truth = Some([7; 32]);
    let places = [
        (of_point(100), Admission::Yes),
        (of_point(101), Admission::Unknown),
        (of_point(102), Admission::Unknown),
        (of_point(103), Admission::Yes),
        (of_point(104), Admission::Yes),
        (of_height("REG", 1_001), Admission::Yes),
        (of_height("REG", 1_002), Admission::Unknown),
        (of_height("REG", 1_020), Admission::Unknown),
        (of_height("REG", 1_031), Admission::No),
        (of_height("REG", 1_032), Admission::Yes),
        (of_height("KA", 1_010), Admission::Yes),
        (of_height("KA", 1_031), Admission::Yes),
    ];
    for (place, admission) in places {
        let (committee, height) = match &place {
            PairPlace::Height(at) => (at.committee.clone(), at.height.get()),
            PairPlace::Point(_) => (label("REG"), 1),
        };
        let state = State {
            point: Some(line.point(100).proof().clone()),
            since: n(at(100)),
            ..blank(vec![], vec![pair(place.clone(), [7; 32], [6; 32], truth)])
        };
        let folder = Folder::new();
        let (trust, _) = entered(written(&folder, state), &line, 103);
        // Точка 103 и прежняя перед ней свои места называют сами.
        let found = match place {
            PairPlace::Point(at) if (102..=103).contains(&at.number.get()) => continue,
            _ => trust.admits(&committee, height, &[7; 32]),
        };
        assert_eq!(found, admission, "{place:?}");
    }
}

/// Операторы исправили выбор, пока точка до спора не дошла. Исправляют сразу все споры этого места.
#[test]
fn operators_correct_their_choice() {
    let line = Line::new(103, 999, 0);
    let reg = label("REG");
    let [one, two] = split();
    let third = [5; 32];
    let chosen = |trust: Trust<Dir>, id: Hash| {
        let choices = [("А", id), ("Б", id)];
        let closing = Closing {
            recorded: &|_, _| None,
            choices: &choices,
        };
        let saved = |number| Some(line.id(number));
        trust
            .accept(external(&line, 100), &saved, closing)
            .unwrap()
            .0
    };
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(100).proof().clone()),
        since: n(at(100)),
        ..blank(
            vec![],
            vec![
                pair(of_height("REG", SPOT), one.id(), third, Some(one.id())),
                pair(of_height("REG", SPOT), one.id(), two.id(), Some(one.id())),
                pair(of_height("KA", SPOT), one.id(), third, Some(one.id())),
            ],
        )
    };
    let trust = folder.restart(chosen(written(&folder, state), two.id()));
    assert_eq!(trust.admits(&reg, SPOT, &two.id()), Admission::Yes);
    assert_eq!(trust.admits(&reg, SPOT, &one.id()), Admission::No);
    assert_eq!(trust.admits(&label("KA"), SPOT, &one.id()), Admission::Yes);
    // Своя точка уже выше спора: выбор ничего не меняет, хотя внешняя точка ниже.
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(103).proof().clone()),
        since: n(at(103)),
        ..blank(
            vec![],
            vec![pair(
                of_height("REG", SPOT),
                one.id(),
                two.id(),
                Some(one.id()),
            )],
        )
    };
    let trust = chosen(written(&folder, state), two.id());
    assert_eq!(trust.admits(&reg, SPOT, &one.id()), Admission::Yes);
    // Блок другого комитета реестр назвал между внешней точкой 100 и своей 103: выбор ничего не меняет.
    let ka = label("KA");
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(103).proof().clone()),
        since: n(at(103)),
        ..blank(
            vec![],
            vec![pair(
                of_height("KA", 480),
                one.id(),
                two.id(),
                Some(one.id()),
            )],
        )
    };
    let choices = [("А", two.id()), ("Б", two.id())];
    let closing = Closing {
        recorded: &|_, number| Some(if number < 103 { 470 } else { 481 }),
        choices: &choices,
    };
    let saved = |number| Some(line.id(number));
    let (trust, _) = written(&folder, state)
        .accept(external(&line, 100), &saved, closing)
        .unwrap();
    assert_eq!(trust.admits(&ka, 480, &one.id()), Admission::Yes);
    // То же, пока спор открыт: верный блок узнают от блока, который назвал реестр.
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(103).proof().clone()),
        since: n(at(103)),
        ..blank(
            vec![pair(of_height("KA", 480), one.id(), two.id(), None)],
            vec![],
        )
    };
    let (trust, accepted) = written(&folder, state)
        .accept(external(&line, 100), &saved, closing)
        .unwrap();
    assert_eq!(accepted, Accepted::Checked);
    assert_eq!(trust.admits(&ka, 480, &one.id()), Admission::Unknown);
    assert_eq!(trust.admits(&ka, 480, &two.id()), Admission::Unknown);
}

/// Непроверенную свою точку сменила внешняя: ряд сверяют с каждой прежней, а не только с самой старой.
#[test]
fn every_replaced_own_point_is_compared() {
    let line = Line::new(105, 999, 0);
    // Чья точка 102 и 103 стали своими без сверки с 99, чья потом принята 105, и на каком звене остановка.
    let cases = [(999, 999, None), (999, 103, Some(104)), (99, 99, Some(100))];
    for (middle, last, stop) in cases {
        let middle = Line::new(105, middle, 1);
        let other = Line::new(105, last, if last == 99 { 1 } else { 2 });
        let folder = Folder::new();
        let (trust, accepted) = entered(with_own(&folder, &line, 99), &middle, 102);
        assert_eq!(accepted, Accepted::Unchecked);
        let trust = trust.advance(middle.point(103)).unwrap();
        let (mut trust, accepted) = entered(trust, &other, 105);
        assert_eq!(accepted, Accepted::Unchecked);
        let mut passed = Vec::new();
        let mut linked = Linked::More;
        while linked == Linked::More {
            let number = trust.wanted().unwrap();
            (trust, linked) = trust.link(&other.bytes(number, &[])).unwrap();
            passed.push(number);
        }
        let seen = (linked, *passed.last().unwrap());
        match stop {
            Some(number) => assert_eq!(seen, (Linked::Stopped, number)),
            None => assert_eq!(seen, (Linked::Checked, 100)),
        }
        // Что уже сошлось, после перезапуска снова не сверяют. Остановка с остальными не спорит.
        let trust = folder.restart(trust);
        assert_eq!(trust.wanted().is_some(), stop == Some(104));
    }
}

/// Спор ниже прежней своей точки выигран: сверка с ней остаётся.
#[test]
fn a_won_dispute_keeps_the_comparison_above_it() {
    let line = Line::new(105, 999, 0);
    let fake = Line::new(105, 90, 1);
    let (trust, _) = entered(with_own(&Folder::new(), &line, 99), &line, 105);
    let trust = trust
        .stop_sources(&line.point(97), &fake.point(97))
        .unwrap();
    let (_, accepted) = entered(trust.resume().unwrap(), &line, 105);
    assert_eq!(accepted, Accepted::Unchecked);
}

/// Верную точку, которую назвало звено, помнят и после перезапуска, хотя ряд ещё не дошёл до конца.
#[test]
fn a_truth_from_the_links_is_kept() {
    let line = Line::new(105, 999, 0);
    let (reg, id) = (label("REG"), line.id(103));
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(105).proof().clone()),
        since: n(at(105)),
        link: List::new(vec![Target {
            number: n(95),
            height: n(951),
            block: line.id(95),
        }])
        .unwrap(),
        ..blank(vec![], vec![pair(of_point(103), id, [6; 32], None)])
    };
    let trust = written(&folder, state);
    let (trust, linked) = trust.link(&line.bytes(104, &[])).unwrap();
    assert_eq!(linked, Linked::More);
    let trust = folder.restart(trust);
    assert_eq!(trust.admits(&reg, 1_031, &id), Admission::Yes);
}

/// Открыт спор другого комитета: своя точка не растёт, и верный блок не ищут.
#[test]
fn an_open_dispute_stops_the_own_history() {
    let line = Line::new(101, 999, 0);
    let why = "спор открыт: основания нет";
    let open = || {
        let open = vec![pair(of_height("KA", 480), [1; 32], [2; 32], None)];
        recorded(&Folder::new(), open, vec![])
    };
    assert_eq!(refused(open().advance(line.point(101))), why);
    let settled = open().settle(&label("KA"), n(480), Some([1; 32]), &[]);
    assert_eq!(refused(settled), why);
}

/// Сверок бывает не больше 16: следующую точку не берут, и прежнее состояние цело.
#[test]
fn a_seventeenth_comparison_is_refused() {
    let line = Line::new(105, 999, 0);
    let targets = |count: u64| {
        let target = |number| Target {
            number: n(number),
            height: n(number * 10 + 1),
            block: line.id(number),
        };
        State {
            point: Some(line.point(103).proof().clone()),
            since: n(at(103)),
            link: List::new((1..=count).map(target).collect()).unwrap(),
            ..blank(vec![], vec![])
        }
    };
    let (_, accepted) = entered(written(&Folder::new(), targets(15)), &line, 105);
    assert_eq!(accepted, Accepted::Unchecked);
    let folder = Folder::new();
    let full = written(&folder, targets(16));
    let (full, accepted) = entered(full, &line, 105);
    assert_eq!(accepted, Accepted::Not(NotAccepted::TooMany));
    assert_eq!(full.own().number, 103);
    drop(full);
    assert_eq!(folder.open().own().number, 103);
}

/// Своя точка проиграла, а внешняя стоит на одной из прежних: сверять осталось только то, что ниже неё.
#[test]
fn a_matched_older_point_ends_the_comparisons_above_it() {
    let line = Line::new(105, 999, 0);
    let target = |number| Target {
        number: n(number),
        height: n(number * 10 + 1),
        block: line.id(number),
    };
    for (number, wanted) in [(99, Some(98)), (97, Some(96)), (95, None)] {
        let expected = match wanted {
            Some(_) => Accepted::Unchecked,
            None => Accepted::Checked,
        };
        let state = State {
            point: Some(line.point(103).proof().clone()),
            since: n(at(103)),
            link: List::new([95, 97, 99].map(target).to_vec()).unwrap(),
            ..blank(
                vec![pair(of_point(103), line.id(103), [6; 32], None)],
                vec![],
            )
        };
        let choices = [("А", [6; 32]), ("Б", [6; 32])];
        let closing = Closing {
            recorded: &|_, _| None,
            choices: &choices,
        };
        let saved = |number| Some(line.id(number));
        let folder = Folder::new();
        let (trust, accepted) = written(&folder, state)
            .accept(external(&line, number), &saved, closing)
            .unwrap();
        assert_eq!(accepted, expected);
        let trust = folder.restart(trust);
        assert_eq!((trust.own().number, trust.wanted()), (number, wanted));
    }
}

/// Оператор исправил прежнее решение: верной стала первая точка, и новый спор над ней заметен.
#[test]
fn the_last_decision_of_the_operator_wins() {
    let line = Line::new(105, 999, 0);
    let other = Line::new(105, 101, 1);
    let folder = Folder::new();
    let mut trust = with_own(&folder, &line, 103);
    for external_line in [&other, &line] {
        for wanted in [Accepted::Stopped, Accepted::Checked] {
            let accepted;
            (trust, accepted) = entered(trust, external_line, 103);
            assert_eq!(accepted, wanted);
            if wanted == Accepted::Stopped {
                trust = trust.resume().unwrap();
            }
        }
        trust = folder.restart(trust);
        assert_eq!(trust.own().id, external_line.id(103));
    }
    let reg = label("REG");
    let (good, bad) = (line.id(103), other.id(103));
    assert_eq!(trust.admits(&reg, 1_031, &good), Admission::Yes);
    assert_eq!(trust.admits(&reg, 1_031, &bad), Admission::No);
    let [ours, theirs] = [1, 2].map(|salt| super::story::block(1_032, at(103), good, salt));
    let (_, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(104));
    assert_eq!(conflict, Conflict::Stopped);
}

/// Закрывшая точка сама оказалась спорной: прежний спор остаётся открытым, и верный блок даёт следующая.
#[test]
fn a_disputed_point_closes_nothing() {
    let line = Line::new(103, 999, 0);
    let other = Line::new(103, 100, 1);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let (real, mut rival) = (&line.drafts[&101], line.drafts[&101].clone());
    rival.salt = 7;
    let (trust, conflict) = meet(trust, real, &rival, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);
    let (trust, accepted) = entered(trust.resume().unwrap(), &other, 101);
    assert_eq!(accepted, Accepted::Stopped);
    drop(trust.resume().unwrap());
    let reg = label("REG");
    let trust = folder.open();
    assert_eq!(trust.basis(Some(at(102))), Basis::Lack(Lack::Dispute));
    assert_eq!(trust.admits(&reg, 1_011, &real.id()), Admission::Unknown);
    let (trust, accepted) = entered(trust, &line, 101);
    assert_eq!(accepted, Accepted::Checked);
    drop(trust);
    let trust = folder.open();
    assert_eq!(trust.admits(&reg, 1_011, &real.id()), Admission::Yes);
    assert_eq!(trust.admits(&reg, 1_011, &rival.id()), Admission::No);
}

/// Расхождение нашёл ряд, когда спор уже закрыт: верный блок от проигравшей точки забыт.
#[test]
fn the_truth_of_a_lost_point_is_forgotten() {
    let line = Line::new(103, 999, 0);
    let other = Line::new(103, 100, 1);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let (real, mut rival) = (&line.drafts[&103], line.drafts[&103].clone());
    rival.salt = 7;
    let (trust, _) = meet(trust, real, &rival, &[], &nothing, at(104));
    let (trust, accepted) = entered(trust.resume().unwrap(), &other, 103);
    assert_eq!(accepted, Accepted::Unchecked);
    let reg = label("REG");
    assert_eq!(trust.admits(&reg, 1_031, &real.id()), Admission::No);
    let (trust, linked) = trust.link(&other.bytes(102, &[])).unwrap();
    assert_eq!(linked, Linked::More);
    let (trust, linked) = trust.link(&other.bytes(101, &[])).unwrap();
    assert_eq!(linked, Linked::Stopped);
    // Следующая точка ниже спорной высоты: её верный блок снова не известен.
    let (trust, accepted) = entered(trust.resume().unwrap(), &line, 102);
    assert_eq!(accepted, Accepted::Checked);
    let trust = folder.restart(trust);
    assert_eq!(trust.admits(&reg, 1_031, &real.id()), Admission::Unknown);
    assert_eq!(
        trust.admits(&reg, 1_001, &other.id(100)),
        Admission::Unknown
    );
    assert_eq!(trust.wanted(), Some(101));
}

/// Сеть стоит, ветку выбрали операторы. Один источник назвал ложную точку: выбор от этого не пропал.
#[test]
fn a_won_dispute_forgets_nothing() {
    let line = Line::new(103, 999, 0);
    let fake = Line::new(100, 100, 1);
    let [ours, _] = split();
    let reg = label("REG");
    let stands = |operator| knows(operator, &line, 100).stands(at(120));
    let said = [stands("А"), stands("Б")];
    let same = || enough(judge(&said, &[(&line, 100)], at(120)));
    let choices = [("А", ours.id()), ("Б", ours.id())];
    let chosen = Closing {
        recorded: &|_, _| None,
        choices: &choices,
    };
    let folder = Folder::new();
    // Заодно не кончена сверка с точкой 95.
    let trust = with_own(&folder, &line, 95);
    let (trust, _) = entered(trust, &line, 100);
    let [one, two] = split();
    let (trust, conflict) = meet(trust, &one, &two, &[], &nothing, at(101));
    assert_eq!(conflict, Conflict::Stopped);
    let (trust, accepted) = trust
        .resume()
        .unwrap()
        .accept(same(), &|_| None, chosen)
        .unwrap();
    assert_eq!(accepted, Accepted::Unchecked);
    let trust = trust
        .stop_sources(&line.point(100), &fake.point(100))
        .unwrap();
    let (trust, accepted) = trust
        .resume()
        .unwrap()
        .accept(same(), &|_| None, NO_CLOSING)
        .unwrap();
    assert_eq!((accepted, trust.wanted()), (Accepted::Unchecked, Some(99)));
    let trust = folder.restart(trust);
    assert_eq!(trust.own().id, line.id(100));
    assert_eq!(trust.admits(&reg, SPOT, &ours.id()), Admission::Yes);
    // Ложная отвергнута, верная известна.
    assert_eq!(trust.admits(&reg, 1_001, &fake.id(100)), Admission::No);
    assert_eq!(trust.admits(&reg, 1_001, &line.id(100)), Admission::Yes);
}

/// Ряд нашёл расхождение, верна принятая ветка: верный блок, взятый от прежней своей ветки, забыт.
#[test]
fn a_found_split_forgets_the_truths_of_both_lines() {
    let line = Line::new(106, 999, 0);
    let other = Line::new(106, 99, 1);
    let reg = label("REG");
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 99)
        .stop_sources(&line.point(99), &other.point(99))
        .unwrap();
    let (trust, _) = entered(trust.resume().unwrap(), &line, 99);
    assert_eq!(trust.admits(&reg, 991, &line.id(99)), Admission::Yes);
    let (mut trust, accepted) = entered(trust.advance(line.point(100)).unwrap(), &other, 105);
    assert_eq!(accepted, Accepted::Unchecked);
    let mut last = Linked::More;
    while last == Linked::More {
        let number = trust.wanted().unwrap();
        (trust, last) = trust.link(&other.bytes(number, &[])).unwrap();
    }
    assert_eq!(last, Linked::Stopped);
    // Решили в пользу своей новой точки: верную точку 99 узнают заново от неё.
    let (trust, accepted) = entered(folder.restart(trust).resume().unwrap(), &other, 105);
    assert_eq!(accepted, Accepted::Checked);
    assert_eq!(trust.admits(&reg, 991, &line.id(99)), Admission::Unknown);
    let mut trust = folder.restart(trust);
    while let Some(number) = trust.wanted() {
        trust = trust.link(&other.bytes(number, &[])).unwrap().0;
    }
    assert_eq!(trust.admits(&reg, 991, &other.id(99)), Admission::Yes);
    assert_eq!(trust.admits(&reg, 991, &line.id(99)), Admission::No);
}

/// Спор ниже своей точки выигран: ряд ведут от своей точки до спорного номера, где бы он ни стоял раньше.
#[test]
fn a_won_dispute_starts_the_links_again() {
    let line = Line::new(105, 999, 0);
    let fake = Line::new(105, 100, 1);
    let reg = label("REG");
    let won = |trust: Trust<Dir>, own: u64| {
        let trust = trust
            .stop_sources(&line.point(102), &fake.point(102))
            .unwrap();
        let (trust, accepted) = entered(trust.resume().unwrap(), &line, own);
        assert_eq!(accepted, Accepted::Checked);
        assert_eq!(trust.wanted(), Some(own - 1));
        let (trust, _) = trust.link(&line.bytes(own - 1, &[])).unwrap();
        // Та же точка без спора начатый ряд не сбрасывает.
        let (mut trust, _) = entered(trust, &line, own);
        assert_eq!(trust.wanted(), (own > 104).then_some(own - 2));
        while let Some(number) = trust.wanted() {
            trust = trust.link(&line.bytes(number, &[])).unwrap().0;
        }
        assert_eq!(trust.admits(&reg, 1_021, &line.id(102)), Admission::Yes);
        assert_eq!(trust.admits(&reg, 1_021, &fake.id(102)), Admission::No);
    };
    // Своя точка росла сама, ряда ещё не было.
    let folder = Folder::new();
    let mut trust = with_own(&folder, &line, 99);
    for number in 100..=104 {
        trust = trust.advance(line.point(number)).unwrap();
    }
    won(trust, 104);
    // Ряд до прежней точки 95 уже пройден.
    let folder = Folder::new();
    let (mut trust, _) = entered(with_own(&folder, &line, 95), &line, 105);
    while let Some(number) = trust.wanted() {
        trust = trust.link(&line.bytes(number, &[])).unwrap().0;
    }
    won(trust, 105);
}

/// Верный блок стоящего комитета забыт вместе с проигравшей точкой: операторы выбирают снова.
#[test]
fn a_forgotten_choice_can_be_given_again() {
    let line = Line::new(103, 999, 0);
    let fake = Line::new(103, 100, 1);
    let ka = label("KA");
    let [ours, theirs] = [1, 2].map(|salt| of_ka(480, [3; 32], salt));
    let folder = Folder::new();
    let state = State {
        point: Some(line.point(100).proof().clone()),
        since: n(at(100)),
        ..blank(
            vec![pair(of_point(100), line.id(100), fake.id(100), None)],
            vec![pair(
                of_height("KA", 480),
                ours.id(),
                theirs.id(),
                Some(ours.id()),
            )],
        )
    };
    let (trust, accepted) = entered(written(&folder, state), &line, 103);
    assert_eq!(accepted, Accepted::Checked);
    assert_eq!(trust.admits(&ka, 480, &ours.id()), Admission::Unknown);
    let choices = [("А", ours.id()), ("Б", ours.id())];
    let closing = Closing {
        recorded: &|_, _| Some(470),
        choices: &choices,
    };
    let (trust, _) = trust
        .accept(external(&line, 103), &|_| None, closing)
        .unwrap();
    let trust = folder.restart(trust);
    assert_eq!(trust.admits(&ka, 480, &ours.id()), Admission::Yes);
    assert_eq!(trust.admits(&ka, 480, &theirs.id()), Admission::No);
}

/// Блоки ниже отвергнутого, но выше общего, знает только архив вызывающего.
#[test]
fn a_block_of_the_archive_does_not_stop_the_node() {
    let line = Line::new(101, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let [ours, theirs] = split();
    let archive = |_, id: &Hash| (*id == theirs.id()).then_some(Kept::Lost);
    let (trust, conflict) = meet(trust, &ours, &theirs, &[], &archive, at(101));
    assert_eq!(conflict, Conflict::Old);
    // Ветка от блока архива, разобранная высота ниже.
    let closed = vec![pair(of_height("REG", 900), [1; 32], [2; 32], Some([1; 32]))];
    drop(trust);
    let folder = Folder::new();
    let (trust, _) = entered(recorded(&folder, vec![], closed), &line, 100);
    let top = super::story::block(SPOT + 1, at(101), theirs.id(), 2);
    let ours = super::story::block(SPOT + 1, at(101), ours.id(), 1);
    let (_, conflict) = meet(trust, &ours, &top, &[], &archive, at(101));
    assert_eq!(conflict, Conflict::Old);
}

/// Спор отменяет сверку только с тем, что не ниже него.
#[test]
fn a_dispute_keeps_the_comparison_below_it() {
    let line = Line::new(105, 999, 0);
    let fake = Line::new(105, 100, 1);
    let other = Line::new(105, 90, 2);
    // Источники спорили о точке 100, своя — 95.
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 95)
        .stop_sources(&line.point(100), &fake.point(100))
        .unwrap();
    let (trust, accepted) = entered(trust.resume().unwrap(), &other, 101);
    assert_eq!((accepted, trust.wanted()), (Accepted::Unchecked, Some(100)));
    // Своя ровно с номером спора уже проиграла.
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100)
        .stop_sources(&line.point(100), &fake.point(100))
        .unwrap();
    let (_, accepted) = entered(trust.resume().unwrap(), &other, 101);
    assert_eq!(accepted, Accepted::Checked);

    // Сверка с 95 не закончена, своя точка 101 стоит на 1011, спор — на 1005.
    let folder = Folder::new();
    let (trust, _) = entered(with_own(&folder, &line, 95), &other, 101);
    let [ours, theirs] = split();
    let (trust, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);
    let (trust, accepted) = entered(trust.resume().unwrap(), &other, 102);
    assert_eq!((accepted, trust.wanted()), (Accepted::Unchecked, Some(101)));
    let trust = folder.restart(trust);
    assert_eq!((trust.own().number, trust.wanted()), (102, Some(101)));
}

/// Своя точка проиграла спор высоты, прежняя стоит ниже него. Внешняя — с номером не больше прежней.
#[test]
fn a_closing_point_below_the_old_target_is_compared_at_once() {
    let line = Line::new(101, 999, 0);
    let enter = |number, target: u64, saved: Option<Hash>| {
        let mut low = line.clone();
        low.drafts.get_mut(&number).unwrap().height = 1_006;
        let id = low.id(number);
        let folder = Folder::new();
        let state = State {
            point: Some(line.point(101).proof().clone()),
            since: n(at(101)),
            link: List::new(vec![Target {
                number: n(95),
                height: n(target),
                block: line.id(95),
            }])
            .unwrap(),
            ..blank(
                vec![pair(of_height("REG", SPOT), [1; 32], [2; 32], None)],
                vec![],
            )
        };
        let trust = written(&folder, state);
        let saved = |_| saved.map(|saved| if saved == [0; 32] { id } else { saved });
        let (trust, accepted) = trust
            .accept(external(&low, number), &saved, NO_CLOSING)
            .unwrap();
        let trust = folder.restart(trust);
        (accepted, trust.own().id == id, trust.wanted())
    };
    assert_eq!(enter(95, 951, None), (Accepted::Stopped, false, Some(100)));
    let no_own = Accepted::Not(NotAccepted::NoOwn { number: 94 });
    assert_eq!(enter(94, 951, None), (no_own, false, Some(100)));
    assert_eq!(
        enter(94, 951, Some([0; 32])),
        (Accepted::Checked, true, None)
    );
    // Прежняя точка не ниже спора проиграла вместе со своей.
    assert_eq!(enter(95, SPOT, None), (Accepted::Checked, true, None));
}

/// Разрешение оператора уже разбирает пару: тот же опрос второй раз не останавливает.
#[test]
fn an_open_pair_is_known_and_kept_once() {
    let line = Line::new(100, 999, 0);
    let fake = Line::new(100, 100, 1);
    let (one, two) = (line.point(100), fake.point(100));
    let folder = Folder::new();
    let mut trust = with_own(&folder, &line, 95);
    for _ in 0..17 {
        trust = trust.stop_sources(&one, &two).unwrap().resume().unwrap();
    }
    let trust = folder.restart(trust);
    assert!(trust.is_settled(100, &line.id(100), &fake.id(100)));
    assert_eq!(trust.basis(Some(at(96))), Basis::Lack(Lack::Dispute));

    // Семнадцатый разный спор не помещается, остановка остаётся.
    let folder = Folder::new();
    let open = (1..=16).map(|number| pair(of_point(number), [1; 32], [2; 32], None));
    let trust = recorded(&folder, open.collect(), vec![]);
    let trust = trust.stop_sources(&one, &two).unwrap();
    let why = refused(trust.resume());
    assert_eq!(why, "открытых споров слишком много: журнал начинают заново");
    assert_eq!(state(&folder.open(), Some(at(1))), "Остановлен");
    // Версию это не держит: спора она не добавляет.
    let folder = Folder::new();
    let open = (1..=16).map(|number| pair(of_point(number), [1; 32], [2; 32], None));
    let state = State {
        halt: Some(Cause::Version(Newer { point: None })),
        ..blank(open.collect(), vec![])
    };
    assert!(written(&folder, state).resume().is_ok());
}
