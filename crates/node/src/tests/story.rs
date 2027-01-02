//! Возврат, сверка, остановка и разбор: N04–N07 и правила после спора.

use super::sources::{Said, enough, judge, knows};
use super::*;
use crate::{Accepted, Admission, Conflict, Error, Judgement, Kept, Lack, Linked, NotAccepted};
use format::trust::{Cause, PairPlace, TrustData, TrustFrame};
use store::Journal;

/// Узел со своей точкой P@`number`.
pub fn with_own(folder: &Folder, line: &Line, number: u64) -> Trust<Dir> {
    let said = [knows("А", line, number), knows("Б", line, number)];
    let external = enough(judge(&said, &[(line, number)], at(number)));
    let (trust, accepted) = folder
        .create()
        .accept(external, &|_| None, NO_CLOSING)
        .unwrap();
    assert_eq!(accepted, Accepted::Checked);
    folder.restart(trust)
}

/// Два источника назвали P@`number`.
pub fn entered(trust: Trust<Dir>, line: &Line, number: u64) -> (Trust<Dir>, Accepted) {
    let said = [knows("А", line, number), knows("Б", line, number)];
    let external = enough(judge(&said, &[(line, number)], at(number + 1)));
    trust.accept(external, &|_| None, NO_CLOSING).unwrap()
}

#[test]
fn n04_the_return() {
    let line = Line::new(299, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let minute = 60_000;
    // а, б
    assert_eq!(trust.basis(Some(at(109))), Basis::Enough { age: 9 * HOUR });
    assert_eq!(trust.basis(Some(at(111))), Basis::Lack(Lack::Stale));
    assert_eq!(trust.basis(Some(at(110))), Basis::Enough { age: 10 * HOUR });
    // г, д, е, ж
    assert_eq!(
        trust.basis(Some(at(100) - 10 * minute)),
        Basis::Lack(Lack::Ahead)
    );
    assert_eq!(
        trust.basis(Some(at(100) - minute / 2)),
        Basis::Enough { age: 0 }
    );
    assert_eq!(trust.basis(Some(at(200))), Basis::Lack(Lack::Stale));
    assert_eq!(trust.basis(None), Basis::Lack(Lack::NoTime));
    // в
    let (trust, _) = entered(trust, &line, 110);
    assert_eq!(state(&trust, Some(at(111))), "Догоняет");
    assert_eq!(trust.own().id, line.id(110));
}

/// Дать узлу ряд точек от `from` вниз. Сколько звеньев он взял и чем кончил.
fn walk(mut trust: Trust<Dir>, line: &Line) -> (Trust<Dir>, u64, Linked) {
    let mut taken = 0;
    loop {
        let number = trust.wanted().unwrap();
        let linked;
        (trust, linked) = trust.link(&line.bytes(number, &[])).unwrap();
        taken += 1;
        if linked != Linked::More {
            return (trust, taken, linked);
        }
    }
}

#[test]
fn n04_the_link_with_the_own_history() {
    let line = Line::new(299, 999, 0);
    let other = Line::new(299, 100, 1);
    let folder = Folder::new();
    // з
    let trust = with_own(&folder, &line, 100);
    let (trust, accepted) = entered(trust, &line, 299);
    assert_eq!(accepted, Accepted::Unchecked);
    assert_eq!(trust.own().height, 299 * LONG + 1);
    assert_eq!(state(&trust, Some(at(300))), "Догоняет");
    assert_eq!(trust.wanted(), Some(298));
    // Негодное звено: чужой блок, не тот номер, верный заголовок с чужой записью.
    let (trust, linked) = trust.link(&other.bytes(298, &QUORUM)).unwrap();
    assert_eq!(linked, Linked::Bad);
    let (trust, linked) = trust.link(&line.bytes(297, &QUORUM)).unwrap();
    assert_eq!(linked, Linked::Bad);
    let mut forged = line.drafts[&298].confirm(0, 1, &QUORUM);
    forged.path.record.content = mark(298, other.id(297), 1);
    let (trust, linked) = trust.link(&write(&forged)).unwrap();
    assert_eq!((linked, trust.wanted()), (Linked::Bad, Some(298)));
    // и: 298 … 101, точка 101 называет блок точки 100.
    let (trust, taken, linked) = walk(trust, &line);
    assert_eq!((taken, linked), (198, Linked::Checked));
    let trust = folder.restart(trust);
    assert_eq!(trust.wanted(), None);
    assert_eq!(state(&trust, Some(at(300))), "Догоняет");
}

#[test]
fn n04_another_history_stops_the_node_also_after_a_restart() {
    let line = Line::new(199, 999, 0);
    let other = Line::new(299, 100, 1);
    for is_restarted in [false, true] {
        let folder = Folder::new();
        let trust = with_own(&folder, &line, 100);
        let (mut trust, accepted) = entered(trust, &other, 299);
        assert_eq!(accepted, Accepted::Unchecked);
        if is_restarted {
            // л: ряд начинают заново, прежняя точка сохранена.
            (trust, _) = trust.link(&other.bytes(298, &[])).unwrap();
            trust = folder.restart(trust);
            assert_eq!(trust.wanted(), Some(298));
        }
        let (trust, _, linked) = walk(trust, &other);
        assert_eq!(linked, Linked::Stopped);
        let trust = folder.restart(trust);
        assert_eq!(state(&trust, Some(at(300))), "Остановлен");
        let Basis::Stopped(Cause::Points(points)) = trust.basis(None) else {
            panic!("причины нет")
        };
        let ids = [points.ours, points.theirs];
        assert_eq!(points.number.get(), 100);
        assert_eq!(ids, [line.id(100), other.id(100)]);
        // Чужую ветку доказывает точка 101: она называет блок точки 100.
        assert_eq!(
            Point::new(points.proofs.as_slice()[0].clone()).before(),
            ids[1]
        );
        assert!(matches!(
            trust.link(&other.bytes(99, &[])),
            Err(Error::Refused(_))
        ));
    }
}

#[test]
fn an_external_point_not_above_the_own_is_compared_at_once() {
    let line = Line::new(110, 999, 0);
    let other = Line::new(110, 100, 1);
    let enter = |line: &Line, number, saved: Option<Hash>| {
        let folder = Folder::new();
        let trust = with_own(&folder, &super::story::line(), 105);
        let said = [knows("А", line, number), knows("Б", line, number)];
        let external = enough(judge(&said, &[(line, number)], at(106)));
        let (trust, accepted) = trust.accept(external, &|_| saved, NO_CLOSING).unwrap();
        (trust.own().number, accepted)
    };
    assert_eq!(enter(&line, 105, None), (105, Accepted::Checked));
    assert_eq!(enter(&other, 105, None), (105, Accepted::Stopped));
    assert_eq!(
        enter(&line, 103, Some(line.id(103))),
        (105, Accepted::Checked)
    );
    assert_eq!(
        enter(&other, 103, Some(line.id(103))),
        (105, Accepted::Stopped)
    );
    let no_own = Accepted::Not(NotAccepted::NoOwn { number: 103 });
    assert_eq!(enter(&line, 103, None), (105, no_own));
    // Соседняя точка: сверка кончается сразу.
    assert_eq!(enter(&line, 106, None), (106, Accepted::Checked));
    assert_eq!(enter(&other, 106, None), (106, Accepted::Stopped));
}

fn line() -> Line {
    Line::new(110, 999, 0)
}

/// Новая внешняя точка незаконченную сверку не отменяет: ряд ведут до прежней своей точки.
#[test]
fn a_second_external_point_keeps_the_first_target() {
    let line = Line::new(140, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let (trust, _) = entered(trust, &line, 120);
    let (trust, _) = trust.link(&line.bytes(119, &[])).unwrap();
    // Своя история идёт дальше, начатый ряд цел.
    let trust = trust.advance(line.point(121)).unwrap();
    assert_eq!(trust.wanted(), Some(118));
    let (trust, accepted) = entered(trust, &line, 140);
    assert_eq!(
        (trust.wanted(), &accepted),
        (Some(139), &Accepted::Unchecked)
    );
    // Повтор той же точки пометку не снимает.
    let (trust, accepted) = entered(trust, &line, 140);
    assert_eq!(accepted, Accepted::Unchecked);
    let trust = folder.restart(trust);
    let (_, taken, linked) = walk(trust, &line);
    assert_eq!((taken, linked), (39, Linked::Checked));
}

#[test]
fn n05_a_slow_old_history() {
    let line = Line::new(96, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 95);
    let trust = folder.restart(trust.advance(line.point(96)).unwrap());
    // а
    let now = at(105) + HOUR / 2;
    assert_eq!(trust.basis(Some(now)), Basis::Enough { age: 19 * HOUR / 2 });
    // б
    assert_eq!(trust.basis(Some(now + HOUR)), Basis::Lack(Lack::Stale));
}

#[test]
fn the_own_point_grows_only_by_the_next_one() {
    let line = Line::new(98, 999, 0);
    let other = Line::new(98, 90, 1);
    for (number, line) in [(97, &line), (95, &line), (96, &other)] {
        let folder = Folder::new();
        let trust = with_own(&folder, &super::story::line(), 95);
        let refused = trust.advance(line.point(number)).err();
        assert!(matches!(refused, Some(Error::Refused(_))), "{number}");
    }
}

#[test]
fn n06_a_long_halt_of_the_network() {
    let line = Line::new(112, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    // а, б
    assert_eq!(trust.basis(Some(at(105))), Basis::Enough { age: 5 * HOUR });
    assert_eq!(trust.basis(Some(at(111))), Basis::Lack(Lack::Stale));
    // в
    let stands = |operator| knows(operator, &line, 100).stands(at(115));
    let said = [stands("А"), stands("Б")];
    let external = enough(judge(&said, &[(&line, 100)], at(115)));
    let (trust, accepted) = trust.accept(external, &|_| None, NO_CLOSING).unwrap();
    assert_eq!(accepted, Accepted::Checked);
    let trust = folder.restart(trust);
    assert_eq!(trust.basis(Some(at(115))), Basis::Enough { age: 0 });
    // г
    assert_eq!(trust.basis(Some(at(124))), Basis::Enough { age: 9 * HOUR });
    // Точки, выведенные из неё, наследуют отсчёт, пока их время его не обгонит.
    let trust = trust.advance(line.point(101)).unwrap();
    assert_eq!(trust.basis(Some(at(124))), Basis::Enough { age: 9 * HOUR });
    // д
    let said: [Said; 3] = [stands("А"), stands("Б"), knows("В", &line, 112)];
    let points = [(&line, 100), (&line, 112)];
    assert_eq!(judge(&said, &points, at(115)), Judgement::Lack(Lack::Stale));
}

/// Два блока одной высоты реестра в эпохе точки P@100 и ветки над ними.
pub fn block(height: u64, time: u64, parent: Hash, salt: u8) -> Draft {
    Draft {
        committee: "REG",
        epoch: 100,
        height,
        time,
        parent,
        records: vec![mark(1, [0; 32], 1)],
        salt,
    }
}

pub const SPOT: u64 = 1_005;

/// Своя ветка — соль 1, чужая — соль 2.
pub fn split() -> [Draft; 2] {
    [1, 2].map(|salt| block(SPOT, at(100) + HOUR / 2, [3; 32], salt))
}

pub fn meet(
    trust: Trust<Dir>,
    ours: &Draft,
    theirs: &Draft,
    headers: &[Header],
    kept: &dyn Fn(u64, &Hash) -> Option<Kept>,
    now: u64,
) -> (Trust<Dir>, Conflict) {
    let (ours, theirs) = (ours.source(1, &QUORUM), theirs.source(1, &QUORUM));
    trust
        .conflict(&committee(1), &ours, &theirs, headers, kept, now)
        .unwrap()
}

pub fn nothing(_: u64, _: &Hash) -> Option<Kept> {
    None
}

/// Узел остановлен на споре высоты и оператор разрешил продолжить.
pub fn resumed(folder: &Folder, line: &Line) -> Trust<Dir> {
    let [ours, theirs] = split();
    let trust = with_own(folder, line, 100);
    let (trust, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(101));
    assert_eq!(conflict, Conflict::Stopped);
    folder.restart(trust.resume().unwrap())
}

#[test]
fn n07_a_new_conflict_and_its_end() {
    let line = Line::new(101, 999, 0);
    let [ours, theirs] = split();
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    // 1, 2
    let (trust, conflict) = meet(trust, &ours, &theirs, &[], &nothing, at(101));
    assert_eq!(conflict, Conflict::Stopped);
    let trust = folder.restart(trust);
    assert_eq!(state(&trust, Some(at(101))), "Остановлен");
    let Basis::Stopped(Cause::Heights(pair)) = trust.basis(None) else {
        panic!("причины нет")
    };
    assert_eq!(pair.ours.header, ours.header().0);
    assert_eq!(pair.theirs.header, theirs.header().0);
    // 3, 4
    let trust = folder.restart(trust.resume().unwrap());
    assert_eq!(trust.basis(Some(at(101))), Basis::Lack(Lack::Dispute));
    // 5
    let (trust, accepted) = entered(trust, &line, 101);
    assert_eq!(accepted, Accepted::Checked);
    assert_eq!(state(&trust, Some(at(102))), "Догоняет");
    // 6
    let trust = folder.restart(trust);
    for (ours, theirs) in [(&ours, &theirs), (&theirs, &ours)] {
        let folder = Folder::new();
        let trust = resumed(&folder, &line);
        let (trust, _) = entered(trust, &line, 101);
        let (trust, conflict) = meet(trust, ours, theirs, &[], &nothing, at(102));
        assert_eq!(conflict, Conflict::Old);
        assert_eq!(state(&trust, Some(at(102))), "Догоняет");
    }
    drop(trust);
}

#[test]
fn n07_the_choice_of_a_branch() {
    let line = Line::new(100, 999, 0);
    let [ours, theirs] = split();
    let (one, two) = (ours.id(), theirs.id());
    let stands = |operator| knows(operator, &line, 100).stands(at(120));
    let said = [stands("А"), stands("Б")];
    let enter = |choices: &[(&str, Hash)]| {
        let folder = Folder::new();
        let trust = resumed(&folder, &line);
        let external = enough(judge(&said, &[(&line, 100)], at(120)));
        let recorded = |_: &Label, _| None;
        let closing = Closing {
            recorded: &recorded,
            choices,
        };
        let (trust, accepted) = trust.accept(external, &|_| None, closing).unwrap();
        let trust = folder.restart(trust);
        let reg = label("REG");
        let admits = [one, two].map(|id| trust.admits(&reg, SPOT, &id));
        (accepted, state(&trust, Some(at(120))), admits)
    };
    // 7. Отвергнутый блок пришёл первым и после перезапуска: в историю он не войдёт.
    let chosen = (
        Accepted::Checked,
        "Догоняет",
        [Admission::Yes, Admission::No],
    );
    assert_eq!(enter(&[("А", one), ("Б", one)]), chosen);
    // 8 и остальные несогласные выборы. Пока спор открыт, не берут ни один из двух.
    let wait = [Admission::Unknown; 2];
    let open = || {
        (
            Accepted::Not(NotAccepted::Open),
            "Проверяет основание",
            wait,
        )
    };
    assert_eq!(enter(&[("А", one), ("Б", two)]), open());
    assert_eq!(enter(&[("А", one), ("Б", one), ("В", two)]), open());
    assert_eq!(enter(&[("А", one)]), open());
    assert_eq!(enter(&[("А", one), ("А", one)]), open());
    assert_eq!(enter(&[("А", [1; 32]), ("Б", [1; 32])]), open());
    assert_eq!(enter(&[]), open());
}

#[test]
fn an_old_signature_does_not_stop_the_node() {
    let line = Line::new(101, 999, 0);
    let [ours, theirs] = split();
    let verdict = |ours: &Draft, theirs: &Draft, now| {
        let folder = Folder::new();
        let trust = with_own(&folder, &line, 100);
        let (trust, conflict) = meet(trust, ours, theirs, &[], &nothing, now);
        assert_eq!(
            state(&trust, Some(at(100))) == "Остановлен",
            conflict == Conflict::Stopped
        );
        conflict
    };
    assert_eq!(verdict(&ours, &ours, at(101)), Conflict::Same);
    let edge = at(110) + HOUR / 2;
    assert_eq!(verdict(&ours, &theirs, edge), Conflict::Stopped);
    assert_eq!(verdict(&ours, &theirs, edge + 1), Conflict::Old);
    // Время чужого блока подделано под свежее.
    let mut fresh = theirs.clone();
    fresh.time = at(300);
    assert_eq!(verdict(&ours, &fresh, at(300)), Conflict::Old);
    let mut epoch = theirs.clone();
    epoch.epoch = 99;
    assert_eq!(verdict(&ours, &epoch, at(101)), Conflict::Old);
    // Подписи не того состава и слабый сертификат.
    let folder = Folder::new();
    let mut trust = with_own(&folder, &line, 100);
    for (first, signers) in [(40, &QUORUM[..]), (1, &[0, 1])] {
        let theirs = theirs.source(first, signers);
        let ours = ours.source(1, &QUORUM);
        let conflict;
        (trust, conflict) = trust
            .conflict(&committee(1), &ours, &theirs, &[], &nothing, at(101))
            .unwrap();
        assert_eq!(conflict, Conflict::Bad);
    }
    // Сертификат другого блока.
    let mut theirs = Source::clone(&theirs.source(1, &QUORUM));
    theirs.certificate = ours.source(1, &QUORUM).certificate.clone();
    let theirs = Valid::new(theirs).unwrap();
    let ours = ours.source(1, &QUORUM);
    let (_, conflict) = trust
        .conflict(&committee(1), &ours, &theirs, &[], &nothing, at(101))
        .unwrap();
    assert_eq!(conflict, Conflict::Bad);
}

/// Ветка от `root` вверх: высоты `from`..=`to`.
pub fn branch(root: Hash, from: u64, to: u64, salt: u8) -> Vec<Draft> {
    let mut parent = root;
    let mut blocks = Vec::new();
    for height in from..=to {
        let block = block(height, at(101), parent, salt);
        parent = block.id();
        blocks.push(block);
    }
    blocks
}

/// Заголовки под последним блоком ветки, сверху вниз.
pub fn down(blocks: &[Draft]) -> Vec<Header> {
    let below = blocks.iter().rev().skip(1);
    below.map(|block| block.header().0).collect()
}

#[test]
fn a_block_above_a_settled_height_is_judged_by_its_headers() {
    let line = Line::new(101, 999, 0);
    let [ours, theirs] = split();
    let reg = label("REG");
    let folder = Folder::new();
    let trust = resumed(&folder, &line);
    // Точка 101 стоит на высоте 1011, спор — на 1005.
    let (trust, _) = entered(trust, &line, 101);
    // Верный блок не известен: ни спорная высота, ни выше.
    for height in [SPOT, SPOT + 1] {
        assert_eq!(trust.admits(&reg, height, &ours.id()), Admission::Unknown);
    }
    assert_eq!(trust.admits(&reg, SPOT - 1, &[1; 32]), Admission::Yes);
    assert_eq!(trust.admits(&label("KA"), SPOT, &[1; 32]), Admission::Yes);

    let mut lost = vec![theirs.clone()];
    lost.extend(branch(theirs.id(), SPOT + 1, SPOT + 9, 2));
    let mut kept = vec![ours.clone()];
    kept.extend(branch(ours.id(), SPOT + 1, SPOT + 9, 1));
    let top = kept.last().unwrap().clone();
    let rival = lost.last().unwrap().clone();
    let headers = down(&lost);
    let (trust, conflict) = meet(trust, &top, &rival, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Headers);
    let (trust, conflict) = meet(trust, &top, &rival, &headers[..5], &nothing, at(102));
    assert_eq!(conflict, Conflict::Headers);
    let (trust, conflict) = meet(trust, &top, &rival, &headers, &nothing, at(102));
    assert_eq!(conflict, Conflict::OwnHistory);
    // Ряд не той ветки — то же, что нет ряда.
    let (trust, conflict) = meet(trust, &top, &rival, &down(&kept), &nothing, at(102));
    assert_eq!(conflict, Conflict::Headers);

    // Верный блок находят от своей точки вниз. У точки прежний блок — нули, поэтому ряд берут свой.
    let (trust, is_found) = trust.settle(&reg, n(SPOT), None, &down(&kept)).unwrap();
    assert!(!is_found);
    drop(trust);
}

/// Точка 101 на своей ветке: её ряд ведёт до спорной высоты.
#[test]
fn the_true_block_comes_from_the_links_of_the_closing_point() {
    let mut line = Line::new(100, 999, 0);
    let [ours, theirs] = split();
    let reg = label("REG");
    let mut kept = vec![ours.clone()];
    kept.extend(branch(ours.id(), SPOT + 1, 1_010, 1));
    let point = Draft {
        committee: "REG",
        epoch: 101,
        height: 1_011,
        time: at(101),
        parent: kept.last().unwrap().id(),
        records: vec![mark(101, line.id(100), 1)],
        salt: 1,
    };
    line.drafts.insert(101, point.clone());
    kept.push(point.clone());
    let folder = Folder::new();
    let (trust, _) = entered(resumed(&folder, &line), &line, 101);
    let mut headers = vec![point.header().0];
    headers.extend(down(&kept));
    // Ряд с пропуском, короткий и слишком длинный.
    let mut gap = headers.clone();
    gap.remove(3);
    let mut long = headers.clone();
    long.push(block(SPOT - 1, at(100), [0; 32], 0).header().0);
    let mut trust = trust;
    for wrong in [&gap[..], &headers[..4], &long, &[]] {
        let is_found;
        (trust, is_found) = trust.settle(&reg, n(SPOT), None, wrong).unwrap();
        assert!(!is_found);
    }
    let (trust, is_found) = trust.settle(&reg, n(SPOT), None, &headers).unwrap();
    assert!(is_found);
    let mut trust = folder.restart(trust);
    assert_eq!(trust.admits(&reg, SPOT, &ours.id()), Admission::Yes);
    assert_eq!(trust.admits(&reg, SPOT, &theirs.id()), Admission::No);
    assert_eq!(trust.admits(&reg, SPOT + 1, &[1; 32]), Admission::Yes);

    // Отвергнутая ветка до сегодняшнего дня узел не останавливает.
    let mut lost = vec![theirs.clone()];
    lost.extend(branch(theirs.id(), SPOT + 1, SPOT + 9, 2));
    let top = block(SPOT + 9, at(101), [8; 32], 1);
    let rival = lost.last().unwrap().clone();
    let conflict;
    (trust, conflict) = meet(trust, &top, &rival, &down(&lost), &nothing, at(102));
    assert_eq!(conflict, Conflict::Old);
    // Ветка разошлась выше спора: принятая точка — свой блок.
    let fork = branch(point.id(), 1_012, 1_020, 2);
    let top = block(1_020, at(101), [8; 32], 1);
    let rival = fork.last().unwrap();
    let (trust, conflict) = meet(trust, &top, rival, &down(&fork), &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);
    drop(trust);
}

/// Спор на 1005, своя история выше него: чужой блок встретил свой проверенный.
#[test]
fn a_branch_from_an_own_block_is_a_new_conflict() {
    let line = Line::new(101, 999, 0);
    let folder = Folder::new();
    let (trust, _) = entered(resumed(&folder, &line), &line, 101);
    let fork = branch([6; 32], 1_050, 1_060, 2);
    let mine = |height, id: &Hash| ((height, *id) == (1_049, [6; 32])).then_some(Kept::Own);
    let top = block(1_060, at(101), [8; 32], 1);
    let rival = fork.last().unwrap();
    let (trust, conflict) = meet(trust, &top, rival, &[], &mine, at(102));
    assert_eq!(conflict, Conflict::Headers);
    let (_, conflict) = meet(trust, &top, rival, &down(&fork), &mine, at(102));
    assert_eq!(conflict, Conflict::Stopped);
}

/// Спор в другом комитете закрывает запись реестра о его высоте, а не высота точки: N21 · д.
#[test]
fn a_dispute_of_another_committee_needs_its_own_height() {
    let line = Line::new(101, 999, 0);
    let ka = label("KA");
    let of_ka = |height, parent, salt| Draft {
        committee: "KA",
        epoch: 0,
        height,
        time: at(100),
        parent,
        records: vec![mark(1, [0; 32], 30)],
        salt,
    };
    let [ours, theirs] = [1, 2].map(|salt| of_ka(480, [3; 32], salt));
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let (trust, conflict) = trust
        .conflict(
            &committee(30),
            &ours.source(30, &QUORUM),
            &theirs.source(30, &QUORUM),
            &[],
            &nothing,
            at(101),
        )
        .unwrap();
    assert_eq!(conflict, Conflict::Stopped);
    let mut trust = folder.restart(trust.resume().unwrap());
    let said = [knows("А", &line, 101), knows("Б", &line, 101)];
    for (height, wanted) in [
        (None, Accepted::Not(NotAccepted::Open)),
        (Some(470), Accepted::Not(NotAccepted::Open)),
        (Some(480), Accepted::Checked),
    ] {
        let external = enough(judge(&said, &[(&line, 101)], at(102)));
        let recorded = |committee: &Label, number| {
            assert_eq!(number, 101);
            height.filter(|_| *committee == ka)
        };
        let closing = Closing {
            recorded: &recorded,
            choices: &[],
        };
        let accepted;
        (trust, accepted) = trust.accept(external, &|_| None, closing).unwrap();
        assert_eq!(accepted, wanted);
    }
    // Сама высота 480 здесь не ответ: верный блок даёт ряд от блока, который назвал реестр.
    assert_eq!(trust.admits(&ka, 480, &ours.id()), Admission::Unknown);
    let named = of_ka(481, ours.id(), 1);
    let headers = [named.header().0, ours.header().0];
    assert!(matches!(
        Folder::new().create().settle(&ka, n(480), None, &headers),
        Err(Error::Refused(_))
    ));
    let (trust, is_found) = trust
        .settle(&ka, n(480), Some(named.id()), &headers)
        .unwrap();
    assert!(is_found);
    assert_eq!(trust.admits(&ka, 480, &theirs.id()), Admission::No);
}

/// Пока открыт спор, своей истории не продолжают, а вторая остановка первый спор не стирает.
#[test]
fn a_second_halt_keeps_the_first_dispute() {
    let line = Line::new(101, 999, 0);
    let other = Line::new(101, 101, 1);
    let folder = Folder::new();
    let trust = resumed(&folder, &line);
    let trust = trust
        .stop_sources(&line.point(101), &other.point(101))
        .unwrap();
    assert!(trust.stop_version(None).is_err());
    let trust = folder.open().resume().unwrap();
    assert_eq!(trust.basis(Some(at(101))), Basis::Lack(Lack::Dispute));
    assert!(trust.advance(line.point(101)).is_err());
    let (trust, accepted) = entered(folder.open(), &line, 101);
    assert_eq!(accepted, Accepted::Checked);
    assert!(trust.is_settled(101, &line.id(101), &other.id(101)));
    assert_eq!(
        trust.admits(&label("REG"), SPOT, &[1; 32]),
        Admission::Unknown
    );
}

/// Спор на месте самой закрывшей точки: верный блок известен сразу.
#[test]
fn a_point_on_the_disputed_height_is_the_true_block() {
    let line = Line::new(101, 999, 0);
    let folder = Folder::new();
    let trust = with_own(&folder, &line, 100);
    let mut theirs = line.drafts[&101].clone();
    theirs.salt = 2;
    let (trust, conflict) = meet(trust, &line.drafts[&101], &theirs, &[], &nothing, at(102));
    assert_eq!(conflict, Conflict::Stopped);
    let (trust, _) = entered(trust.resume().unwrap(), &line, 101);
    let reg = label("REG");
    assert_eq!(trust.admits(&reg, 1_011, &line.id(101)), Admission::Yes);
    assert_eq!(trust.admits(&reg, 1_011, &theirs.id()), Admission::No);
}

#[test]
fn a_journal_of_another_network_is_refused() {
    let folder = Folder::new();
    drop(folder.create());
    let genesis = genesis(START + 1);
    let other = Network::new(genesis_id(&genesis), &["А", "Б"], &genesis).unwrap();
    let opened = Trust::open(Dir::open(&folder.0).unwrap(), None, other);
    assert!(matches!(opened.err(), Some(Error::OtherNetwork)));
}

/// Самая большая запись: своя точка 16 валидаторов по пять ключей, все споры и остановка.
/// Остановка — две такие точки или байты точки неизвестной версии во всё сообщение К4.
#[test]
fn the_largest_record_fits_the_journal() {
    let big = |salt: u8| {
        let member = |seed: u8| {
            let mut keys: Vec<PublicKey> = Vec::new();
            for number in 0..5 {
                let mut key = Box::new([0; 1_952]);
                key[0] = seed;
                key[1] = number;
                keys.push(key);
            }
            Validator {
                operator: label(&"O".repeat(32)),
                algorithm: Algorithm,
                vote_key: keys.remove(0),
                node_keys: List::new(keys).unwrap(),
                weight: n(1),
            }
        };
        let mut point = Line::new(1, 9, 0).drafts[&1].clone();
        point.salt = salt;
        let Content::Checkpoint(content) = &mut point.records[0] else {
            unreachable!()
        };
        content.members = Valid::new(List::new((0..16).map(member).collect()).unwrap()).unwrap();
        let mut confirmation = point.confirm(0, 1, &[]);
        let mut source = Source::clone(&confirmation.source);
        let sign = |index| Signed {
            index: n(index),
            signature: Box::new([0; 3_309]),
        };
        source.certificate.signatures = signatures((0..16).map(sign).collect());
        confirmation.source = Valid::new(source).unwrap();
        confirmation.path.siblings = List::new(vec![[0; 32]; 16]).unwrap();
        proof(confirmation)
    };
    let pair = |place: PairPlace| {
        Valid::new(format::trust::Pair {
            place,
            first: [1; 32],
            second: [2; 32],
            truth: Some([1; 32]),
        })
        .unwrap()
    };
    let height = || {
        pair(PairPlace::Height(format::trust::OfHeight {
            committee: label(&"K".repeat(32)),
            height: n(1),
        }))
    };
    let points = format::trust::Points {
        number: n(1),
        ours: [1; 32],
        theirs: [2; 32],
        proofs: List::new(vec![big(1), big(2)]).unwrap(),
    };
    let newer = format::trust::Newer {
        point: Some(format::net::Data::new(vec![1; 1_048_576]).unwrap()),
    };
    let halts = [
        Cause::Points(Box::new(Valid::new(points).unwrap())),
        Cause::Version(newer),
    ];
    let target = format::trust::Target {
        number: n(1),
        height: n(1),
        block: [1; 32],
    };
    for halt in halts {
        let state = format::trust::State {
            version: Version,
            genesis_id: [1; 32],
            point: Some(big(0)),
            since: n(1),
            link: List::new(vec![target.clone(); 16]).unwrap(),
            halt: Some(halt),
            open: List::new(vec![height(); 16]).unwrap(),
            closed: List::new(vec![height(); 256]).unwrap(),
        };
        let data = TrustData::State(Box::new(state));
        let length = write(&TrustFrame {
            number: n(1),
            data: data.clone(),
            hash: [0; 32],
        })
        .len();
        println!("запись: {length}");
        assert!(length < format::node::DATA_MAX as usize);
        let folder = Folder::new();
        let journal = Journal::create(Dir::create(&folder.0).unwrap(), [7; 32]).unwrap();
        drop(journal.commit(vec![data.clone()], Vec::new).unwrap());
        let mut read = Vec::new();
        let each = |_, one: TrustData| read.push(one);
        Journal::open(Dir::open(&folder.0).unwrap(), None, each).unwrap();
        assert_eq!(read, [data]);
    }
}

/// Прежние части журнала не копятся.
#[test]
fn old_parts_of_the_journal_are_removed() {
    let folder = Folder::new();
    let mut trust = folder.create();
    let bytes = vec![1; 1_048_576];
    for _ in 0..17 {
        trust = trust.stop_version(Some(&bytes)).unwrap().resume().unwrap();
    }
    let trust = folder.restart(trust);
    assert_eq!(state(&trust, Some(at(1))), "Догоняет");
    let parts = std::fs::read_dir(&folder.0).unwrap();
    let names = parts.map(|part| part.unwrap().file_name().into_string().unwrap());
    let parts: Vec<_> = names.filter(|name| name.starts_with("part-")).collect();
    assert_eq!(parts, ["part-000000000002"]);
}
