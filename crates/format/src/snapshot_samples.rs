//! Сверка проверки снимка с docs/d2/format-snapshot-refusals.json.
//! Ожидаемые ответы дала программа набора, records/evidence/orvion-x09.89/refusals.py, а не этот код.

use crate::json::Json;
use crate::move_samples::move_samples;
use crate::moves::{Element, PART, Range, SnapshotHead};
use crate::proof::{Trusted, committee_root, part_hash, snapshot_hash};
use crate::record::{Hash, Positive};
use crate::samples::answer;
use crate::snapshot::{Area, Check, Checked, Fault, Wanted};
use crate::wire::{Input, Wire};
use crate::{Valid, read, write};
use types::Label;

fn refusals() -> Json {
    Json::read(include_str!(
        "../../../docs/d2/format-snapshot-refusals.json"
    ))
}

fn hash_of(value: &Json) -> Hash {
    value.hex().try_into().unwrap()
}

fn head(bytes: &[u8]) -> Valid<SnapshotHead> {
    read(bytes).unwrap()
}

/// Основа случаев: голова, поток элементов и чего просят.
struct Base {
    head: Vec<u8>,
    stream: Vec<u8>,
    asked: Json,
}

fn saved_stream(file: &Json, name: &str) -> Vec<u8> {
    file.at("общее").at("снимки").at(name).at("части").hex()
}

fn saved_head(file: &Json, name: &str) -> Vec<u8> {
    file.at("образцы")
        .at(&format!("голова {name}"))
        .at("hex")
        .hex()
}

/// Байты каждого элемента потока.
fn elements(stream: &[u8]) -> Vec<Vec<u8>> {
    let mut input = Input::new(stream);
    let mut out = Vec::new();
    while !input.rest().is_empty() {
        let before = input.rest();
        Valid::<Element>::get(&mut input).unwrap();
        out.push(before[..before.len() - input.rest().len()].to_vec());
    }
    out
}

/// Снимок из трёх частей по рецепту набора. Ключи сами задают свой конец, поэтому порядок байтов элементов — порядок ключей.
fn three_parts(recipe: &Json, file: &Json) -> Vec<u8> {
    let mut all = elements(&saved_stream(file, recipe.at("из").text()));
    let (one, at) = (
        recipe.at("копируют").hex(),
        recipe.at("случайная часть с байта").number(),
    );
    for n in 0..recipe.at("копий").number() {
        let mut copy = one.clone();
        copy[at..at + 16].copy_from_slice(&(n as u128).to_be_bytes());
        all.push(copy);
    }
    all.push(recipe.at("добавить").hex());
    all.sort();
    all.concat()
}

fn bases(set: &Json) -> Vec<(String, Base)> {
    let file = move_samples();
    let base = |(name, row): &(String, Json)| {
        let (head, stream) = if name == "три части" {
            (row.at("голова").hex(), three_parts(row.at("рецепт"), &file))
        } else {
            (saved_head(&file, name), saved_stream(&file, name))
        };
        let asked = row.at("просят").clone();
        (
            name.clone(),
            Base {
                head,
                stream,
                asked,
            },
        )
    };
    set.at("основы").map().iter().map(base).collect()
}

fn field<'a>(row: &'a Json, name: &str) -> Option<&'a Json> {
    row.map().iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// Чего просят: поля основы, а поверх них поля случая. Другая область заменяет прежнюю.
fn asked(base: &Json, case: Option<&Json>) -> (Trusted, Wanted) {
    let changed = |name: &str| case.and_then(|row| field(row, name));
    let get = |name: &str| changed(name).unwrap_or_else(|| base.at(name));
    let area_of = |row: &Json| {
        let range = field(row, "диапазон").map(|r| {
            let [start, end] = r.list() else {
                panic!("два края")
            };
            let range = Range {
                start: start.hex().try_into().unwrap(),
                end: end.hex().try_into().unwrap(),
            };
            Area::Range(Valid::new(range).unwrap())
        });
        range.or_else(|| {
            field(row, "корень заголовка").map(|root| Area::Committee {
                root: hash_of(root),
            })
        })
    };
    let label = |name: &str| Label::new(get(name).text()).unwrap();
    (
        Trusted {
            genesis_id: hash_of(get("genesis_id")),
            chain_id: label("chain_id"),
            committee: label("комитет"),
        },
        Wanted {
            hash: hash_of(get("хеш")),
            height: Positive::new(get("h").number() as u64).unwrap(),
            area: case.and_then(area_of).or_else(|| area_of(base)).unwrap(),
        },
    )
}

/// Дать проверке части по порядку и назвать конец. Буфер не растёт дальше двух частей.
fn run(
    trusted: &Trusted,
    wanted: &Wanted,
    head: &[u8],
    parts: &[Vec<u8>],
) -> Result<Checked, Fault> {
    let mut check = Check::new(trusted, wanted, self::head(head))?;
    for part in parts {
        check.part(part)?;
        assert!(check.buffer_capacity() <= 2 * PART);
    }
    check.finish()
}

fn name_of(result: &Result<Checked, Fault>) -> String {
    match result {
        Ok(_) => "верно".into(),
        Err(Fault::Head) => "1".into(),
        Err(Fault::Part) => "2".into(),
        Err(Fault::Element(refusal)) => format!("3 {}", answer::<()>(&Err(*refusal))),
        Err(Fault::Link) => "4".into(),
        Err(Fault::Root) => "5".into(),
    }
}

/// Поток случая: куски потока основы и вставки.
fn stream_of(base: &[u8], case: &Json) -> Vec<u8> {
    let Some(pieces) = field(case, "поток") else {
        return base.to_vec();
    };
    let piece = |p: &Json| match p {
        Json::Text(_) => p.hex(),
        _ => base[p.list()[0].number()..p.list()[1].number()].to_vec(),
    };
    pieces.list().iter().flat_map(piece).collect()
}

/// Части, которые придут: поток разрезан, названные части испорчены и идут в названном порядке.
fn parts_of(stream: &[u8], case: &Json) -> Vec<Vec<u8>> {
    let mut parts: Vec<Vec<u8>> = stream.chunks(PART).map(<[u8]>::to_vec).collect();
    for row in field(case, "портят").map_or(&[][..], Json::list) {
        let part = &mut parts[row.list()[0].number()];
        match row.list()[1].text() {
            "байт" => *part.last_mut().unwrap() ^= 1,
            "короче" => drop(part.pop()),
            "длиннее" => part.push(0),
            other => panic!("неизвестная порча: {other}"),
        }
    }
    match field(case, "шлют") {
        Some(order) => order
            .list()
            .iter()
            .map(|n| parts[n.number()].clone())
            .collect(),
        None => parts,
    }
}

#[test]
fn every_snapshot_case_gets_the_expected_answer() {
    let set = refusals();
    assert_eq!(set.at("редакция"), &Json::Number(1));
    let bases = bases(&set);
    let mut wrong = Vec::new();
    let mut open = [0, 0];
    for case in set.at("случаи").list() {
        let (name, on) = (case.at("имя").text(), case.at("снимок").text());
        let base = &bases.iter().find(|(n, _)| n == on).unwrap().1;
        let (trusted, wanted) = asked(&base.asked, field(case, "просят"));
        let bytes = field(case, "голова").map_or_else(|| base.head.clone(), Json::hex);
        let parts = parts_of(&stream_of(&base.stream, case), case);
        let result = run(&trusted, &wanted, &bytes, &parts);
        let got = name_of(&result);
        if got != case.at("ответ").text() {
            wrong.push(format!(
                "{name} ({on}): {got}, ждали {}",
                case.at("ответ").text()
            ));
        }
        if let Ok(checked) = result {
            let head = head(&bytes);
            assert_eq!(checked.roots, head.roots, "{name} ({on})");
            assert_eq!(checked.elements, head.elements.get(), "{name} ({on})");
            let got: Vec<_> = checked
                .open
                .iter()
                .map(|x| Json::bytes(&write(x)))
                .collect();
            assert_eq!(got, case.at("открытые").list(), "{name} ({on})");
            open[usize::from(!got.is_empty())] += 1;
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(set.at("случаи").list().len(), 102);
    // Есть снимки с открытыми X и без них.
    assert!(open[0] > 0 && open[1] > 0, "{open:?}");
}

/// AC-1: хеши сохранённых снимков и их частей, корень заголовка полных снимков.
#[test]
fn saved_snapshots_have_their_hashes_and_header_roots() {
    let (file, set) = (move_samples(), refusals());
    let snapshots = file.at("общее").at("снимки").map();
    assert_eq!(snapshots.len(), 7);
    for (name, snapshot) in snapshots {
        let stream = saved_stream(&file, name);
        let head = head(&saved_head(&file, name));
        assert_eq!(snapshot_hash(&head), hash_of(snapshot.at("хеш")), "{name}");
        let parts: Vec<_> = stream.chunks(PART).collect();
        assert_eq!(parts.len(), head.parts.as_slice().len(), "{name}");
        for (number, (part, saved)) in (0..).zip(parts.iter().zip(head.parts.as_slice())) {
            assert_eq!(&part_hash(number, part), saved, "{name}");
        }
    }
    let history = file.at("общее").at("ход");
    for (name, committee, height) in [("KA 13", "KA", 13), ("REG 315", "REG", 315)] {
        let block = history
            .at(committee)
            .list()
            .iter()
            .find(|b| field(b, "h").is_some_and(|h| h.number() == height))
            .unwrap();
        let head = head(&saved_head(&file, name));
        assert_eq!(
            committee_root(&head.roots),
            hash_of(block.at("корень")),
            "{name}"
        );
        // Набор просит именно этот корень.
        let asked = set
            .at("основы")
            .at(name)
            .at("просят")
            .at("корень заголовка");
        assert_eq!(asked, block.at("корень"), "{name}");
    }
}

/// Отказ части не окончателен, отказ элементов окончателен.
#[test]
fn only_a_part_can_be_offered_again() {
    let (file, set) = (move_samples(), refusals());
    let (trusted, wanted) = asked(set.at("основы").at("KA 4").at("просят"), None);
    let stream = saved_stream(&file, "KA 4");
    let start = || Check::new(&trusted, &wanted, head(&saved_head(&file, "KA 4"))).unwrap();

    let mut check = start();
    let mut bad = stream.clone();
    bad[0] ^= 1;
    assert_eq!(check.part(&bad), Err(Fault::Part));
    assert_eq!(check.part(&stream), Ok(()));
    assert_eq!(check.part(&stream), Err(Fault::Part));
    assert!(check.finish().is_ok());

    // Часть сходится с головой, а элементы в ней стоят не по порядку.
    let case = set
        .at("случаи")
        .list()
        .iter()
        .find(|c| c.at("имя").text() == "порядок ключей")
        .unwrap();
    let (trusted, wanted) = asked(
        set.at("основы").at("KA 4").at("просят"),
        field(case, "просят"),
    );
    let mut check = Check::new(&trusted, &wanted, head(&case.at("голова").hex())).unwrap();
    let swapped = stream_of(&stream, case);
    let fault = Fault::Element(crate::Refusal::Order);
    assert_eq!(check.part(&swapped), Err(fault));
    assert_eq!(check.part(&swapped), Err(fault));
    assert_eq!(check.finish().map(drop), Err(fault));
}
