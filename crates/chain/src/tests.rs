//! Ответы записаны до первого прогона. Ключи и суммы TEST.

use super::*;
use crate::json::Json;
use format::Num;
use format::registry::MapRow;
use std::sync::LazyLock;

fn samples() -> &'static Json {
    static FILE: LazyLock<Json> =
        LazyLock::new(|| Json::read(include_str!("../../../docs/d2/format-samples.json")));
    &FILE
}

fn sample<T: format::Kind>(name: &str) -> T {
    format::read(&samples().at("образцы").at(name).at("hex").hex()).unwrap()
}

fn common(name: &str) -> Hash {
    samples().at("общее").at(name).hex().try_into().unwrap()
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn n<const W: usize, const L: u64, const H: u64>(value: u64) -> Num<W, L, H> {
    Num::new(value).unwrap()
}

/// Карта из двух строк: KA до `middle`, KB дальше.
fn halves(middle: [u8; 33]) -> MapRows {
    let row = |start, end, committee: &str| {
        Valid::new(MapRow {
            start,
            end,
            committee: label(committee),
        })
        .unwrap()
    };
    let rows = vec![row([0; 33], middle, "KA"), row(middle, [0xff; 33], "KB")];
    Valid::new(List::new(rows).unwrap()).unwrap()
}

fn block(committee: &str, height: u64) -> Valid<Block> {
    Valid::new(Block {
        header: sample(&format!("заголовок {committee} {height}")),
        body: sample(&format!("тело {committee} {height}")),
    })
    .unwrap()
}

/// Состояние образцов перед первым из двух блоков комитета.
fn before(committee: &str, height: u64, position: u64, right: &str, free: u64) -> State {
    let header = block(committee, height).header.clone();
    let mut middle = [0; 33];
    middle[..2].copy_from_slice(&[1, 0x50]);
    // SHA-256 от «TEST ORVION KA journal 39» и «TEST ORVION KB journal 6».
    let journal = match committee {
        "KA" => "3514f8f31ee55d7063b00c752c652b8b371d0cc19ded9bbe909c3a23ceb1dc61",
        _ => "d02e1046e529e9bb5fed435423074e55c14a3678b89b4337d9bbacd5e1db5ab0",
    };
    State::new(Origin {
        genesis_id: common("genesis ID"),
        chain_id: header.place.chain_id.clone(),
        committee: label(committee),
        epoch: n(2),
        map: n(5),
        rows: halves(middle),
        height: n(height - 1),
        parent: header.parent,
        time: n(header.time.get() - 1),
        journal: Json::Text(journal.into()).hex().try_into().unwrap(),
        position: n(position),
        grants: vec![(common(right), free)],
        registry: Vec::new(),
    })
    .unwrap()
}

fn free() -> impl FnMut() -> Result<(), Lack> {
    || Ok(())
}

/// Проверить блок, которому верны все сертификаты.
fn checked(state: &State, bytes: &[u8]) -> Answer {
    state.check(
        bytes,
        &mut Caller {
            certified: Some(&|_| true),
            proceed: &mut free(),
        },
    )
}

fn valid(answer: Answer) -> Checked {
    match answer {
        Answer::Valid(checked) => *checked,
        other => panic!("{other:?}"),
    }
}

/// KA 40–41 и KB 7–8: те же записи, корень и ID, что дала программа orvion-x09.5.
#[test]
fn the_samples_execute() {
    for (committee, height, position, right, free) in
        [("KA", 40, 100, "право A", 100), ("KB", 7, 20, "право B", 7)]
    {
        let mut state = before(committee, height, position, right, free);
        for height in [height, height + 1] {
            let block = block(committee, height);
            let done = valid(checked(&state, &write(&block)));
            assert_eq!(*done.block(), block, "{committee} {height}");
            assert_eq!(done.id(), proof::block_id(&block.header));
            state = done.next;
        }
        if committee == "KA" {
            assert_eq!(state.root(), common("корень KA 41"));
            assert_eq!(*state.parent(), common("ID блока KA 41"));
        }
    }
}
