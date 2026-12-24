//! ДП-07: две программы дают одни и те же поля или отказ на каждую пару.

use crate::pairs::PAIRS;
use crate::second_reader::{self, Context, Kind};
use types::{
    Certificate, Code, Decision, Evidence, FormError, Intent, JournalLine, Label, Profile,
};

type Fields = Vec<(&'static str, String)>;

/// Поля берут из типов, а не из `to_line()`: та равна входу, и сравнение было бы пустым.
fn first(kind: &str, line: &str) -> Result<Fields, FormError> {
    let chain = Label::new("N")?;
    match kind {
        "K1" => Intent::read(line, &chain, Profile::M1).map(|i| intent(&i)),
        "K3" => JournalLine::read(line).map(|j| journal(&j)),
        "K4" => Evidence::read(line, &chain).map(|c| certificate(&c)),
        "K5" => Decision::read(line, &chain).map(|c| certificate(&c)),
        _ => panic!("вид {kind}"),
    }
}

fn intent(i: &Intent) -> Fields {
    let f = i.fields();
    vec![
        ("chain_id", f.chain_id.as_str().into()),
        ("intent_v", f.intent_v.get().to_string()),
        ("kind", f.kind.code().into()),
        ("source", f.source.as_str().into()),
        ("recipient", f.recipient.as_str().into()),
        ("amount", f.amount.units().to_string()),
        ("expiry", f.expiry.height().0.get().to_string()),
        ("replay_key", f.replay_key.as_str().into()),
        ("fee_limit", f.fee_limit.units().to_string()),
        ("priority", f.priority.code().into()),
        ("mode", f.mode.code().into()),
        ("protection_v", f.protection_v.get().to_string()),
    ]
}

fn journal(j: &JournalLine) -> Fields {
    vec![
        ("store_v", j.store_v.get().to_string()),
        ("owner", j.owner.as_str().into()),
        ("seq", j.seq.number().get().to_string()),
        ("prev", j.seq.prev().get().to_string()),
        ("record_kind", j.record_kind.code().into()),
        ("payload_ref", j.payload_ref.as_str().into()),
        ("integrity_ref", j.integrity_ref.as_str().into()),
    ]
}

fn certificate<V: Code>(c: &Certificate<V>) -> Fields {
    let members: Vec<_> = c.members.as_slice().iter().map(Label::as_str).collect();
    vec![
        ("cert_v", c.cert_v.get().to_string()),
        ("chain_id", c.chain_id.as_str().into()),
        ("op_id", c.op_id.0.as_str().into()),
        ("epoch", c.epoch.get().to_string()),
        ("bound_map", c.bound_map.get().to_string()),
        ("members", members.join(",")),
        ("decider", c.decider.as_str().into()),
        ("issuer", c.issuer.as_str().into()),
        ("verdict", c.verdict.code().into()),
        ("expiry", c.expiry.height().0.get().to_string()),
        ("height", c.height.0.get().to_string()),
        ("basis_ref", c.basis_ref.as_str().into()),
        ("evidence_class", c.evidence_class.code().into()),
        ("proof_ref", c.proof_ref.as_str().into()),
    ]
}

fn second(kind: &str, line: &str) -> Result<Fields, second_reader::Refusal> {
    let kind = match kind {
        "K1" => Kind::K1,
        "K3" => Kind::K3,
        "K4" => Kind::K4,
        "K5" => Kind::K5,
        _ => panic!("вид {kind}"),
    };
    let context = Context {
        chain_id: "N",
        profile: "M1",
    };
    second_reader::read(kind, context, line)
}

/// Ответ в записи набора: поля через `|` или `None` при отказе.
fn text<E>(answer: Result<Fields, E>) -> Option<String> {
    let fields = answer.ok()?;
    let parts: Vec<_> = fields.iter().map(|(n, v)| format!("{n}={v}")).collect();
    Some(parts.join("|"))
}

#[test]
fn two_readers_agree() {
    let (mut accepted, mut errors) = (0, Vec::new());
    for (kind, line, want, what) in PAIRS {
        let (a, b) = (text(first(kind, line)), text(second(kind, line)));
        accepted += usize::from(want.is_some());
        if a.as_deref() != want || b.as_deref() != want {
            errors.push(format!(
                "{what}\n  строка   {line:?}\n  документ {want:?}\n  types    {a:?}\n  второй   {b:?}"
            ));
        }
    }
    println!(
        "ДП-07: пар {}, принять {accepted}, отказать {}, расхождений {}",
        PAIRS.len(),
        PAIRS.len() - accepted,
        errors.len()
    );
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Для каждого элемента строки есть отказ, где против образца изменён только он.
#[test]
fn every_element_has_a_refused_pair() {
    let mut elements = 0;
    for sample in ["K1", "K3", "K4", "K5"].map(|k| PAIRS.iter().find(|p| p.0 == k).unwrap()) {
        let good: Vec<_> = sample.1.split('/').collect();
        assert!(sample.2.is_some());
        for i in 0..good.len() {
            elements += 1;
            let only_this = |line: &str| {
                let bad: Vec<_> = line.split('/').collect();
                bad.len() == good.len() && (0..good.len()).all(|j| (bad[j] != good[j]) == (i == j))
            };
            let found = PAIRS
                .iter()
                .any(|p| p.0 == sample.0 && p.2.is_none() && only_this(p.1));
            assert!(
                found,
                "{}: нет пары с ошибкой только в элементе {i}",
                sample.0
            );
        }
    }
    println!("ДП-07: элементов с испорченной парой {elements}");
}
