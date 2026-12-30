//! Задания orvion-x09.17: перенос и снимок. Чтение и проверку даёт `crates/format`, здесь форма ответа.

use crate::block::{Entry, Header};
use crate::json::Json;
use crate::moves::{Range, SnapshotHead};
use crate::proof::{Trusted, committee_root};
use crate::record::Positive;
use crate::snapshot::{Area, Check, Fault, Wanted};
use crate::wire::{Refusal, Valid, Wire, write};
use crate::{Fail, field, get, label, lines, number, refusal_name, same, take, unhex};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Прочитать запись целиком и сравнить её с входом.
fn exact<T: Wire>(task: &Json, name: &str) -> Result<T, Fail> {
    let value: T = take(task, name)?;
    same(&write(&value), &unhex(field(task, name)?)?)?;
    Ok(value)
}

/// Что подписал каждый участник входа 17–19.
pub fn entry_signed(task: &Json) -> Result<String, Fail> {
    let header: Header = exact(task, "header")?;
    let signed: Vec<Vec<u8>> = match exact(task, "hex")? {
        Entry::Checked(entry) => {
            let message = write(&entry.message(&header));
            entry
                .signatures
                .as_slice()
                .iter()
                .map(|_| message.clone())
                .collect()
        }
        Entry::Moving(entry) => {
            let message = write(&entry.message(&header));
            entry
                .signatures
                .as_slice()
                .iter()
                .map(|_| message.clone())
                .collect()
        }
        Entry::Copies(entry) => {
            let signatures = entry.signatures.as_slice().iter();
            signatures
                .map(|one| write(&entry.message(&header, one)))
                .collect()
        }
        _ => return Err(Fail::Error("вход не 17–19".into())),
    };
    let list: Vec<_> = signed.iter().map(|b| format!("\"{}\"", hex(b))).collect();
    Ok(format!("\"signed\":[{}]", list.join(",")))
}

fn fault(fault: Fault) -> String {
    match fault {
        Fault::Head => "{\"step\":1}".into(),
        Fault::Part => "{\"step\":2}".into(),
        Fault::Element(refusal) => {
            format!("{{\"step\":3,\"refusal\":\"{}\"}}", refusal_name(refusal))
        }
        Fault::Link => "{\"step\":4}".into(),
        Fault::Root => "{\"step\":5}".into(),
    }
}

pub fn snapshot(task: &Json) -> Result<String, Fail> {
    let head: Valid<SnapshotHead> = exact(task, "head")?;
    let asked = field(task, "wanted")?;
    let trusted = Trusted {
        genesis_id: take(asked, "genesis_id")?,
        chain_id: label(asked, "chain_id")?,
        committee: label(asked, "committee")?,
    };
    let area = if get(asked, "committee_root").is_some() {
        Area::Committee {
            root: take(asked, "committee_root")?,
        }
    } else {
        Area::Range(Valid::new(Range {
            start: take(asked, "start")?,
            end: take(asked, "end")?,
        })?)
    };
    let wanted = Wanted {
        hash: take(asked, "hash")?,
        height: Positive::new(number(field(asked, "h")?)?)?,
        area,
    };
    let Ok(mut check) = Check::new(&trusted, &wanted, head) else {
        return Ok("\"step\":1".into());
    };
    let Json::List(parts) = field(task, "parts")? else {
        return Err(Fail::Error("parts: не список".into()));
    };
    let mut answers = Vec::new();
    let mut over = false;
    for part in parts {
        match check.part(&unhex(part)?) {
            Ok(()) => answers.push("0".to_owned()),
            Err(Fault::Part) => answers.push("2".to_owned()),
            Err(other) => {
                answers.push(fault(other));
                over = true;
                break;
            }
        }
    }
    let end = if over {
        "null".to_owned()
    } else {
        match check.finish() {
            Err(other) => fault(other),
            Ok(checked) => {
                let open = checked
                    .open
                    .iter()
                    .map(|x| format!("\"{}\"", hex(&write(x))));
                format!(
                    "{{\"step\":0,\"корни\":{},\"корень\":\"{}\",\"элементов\":{},\"открытые\":[{}]}}",
                    lines::show(&checked.roots.show()),
                    hex(&committee_root(&checked.roots)),
                    checked.elements,
                    open.collect::<Vec<_>>().join(",")
                )
            }
        }
    };
    Ok(format!("\"parts\":[{}],\"end\":{end}", answers.join(",")))
}
