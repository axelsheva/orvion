//! Адаптер первой стороны ДП-07: строка JSON с заданием — строка JSON с ответом.
//!
//! Чтение байтов — исходные модули `crates/format`, подключённые по пути. Их имена полей (`show`) есть
//! только под `cfg(test)`, поэтому answer.sh собирает этот бинарник с `--cfg test`.
#![allow(dead_code, unused_imports)]

#[path = "../../../../../../crates/format/src/block.rs"]
pub mod block;
#[path = "../../../../../../crates/format/src/json.rs"]
mod json;
#[path = "../../../../../../crates/format/src/moves.rs"]
pub mod moves;
#[path = "../../../../../../crates/format/src/net.rs"]
pub mod net;
#[path = "../../../../../../crates/format/src/node.rs"]
pub mod node;
#[path = "../../../../../../crates/format/src/proof.rs"]
pub mod proof;
#[path = "../../../../../../crates/format/src/record.rs"]
pub mod record;
#[path = "../../../../../../crates/format/src/registry.rs"]
pub mod registry;
#[path = "../../../../../../crates/format/src/root.rs"]
pub mod root;
#[path = "../../../../../../crates/format/src/snapshot.rs"]
pub mod snapshot;
#[path = "../../../../../../crates/format/src/votes.rs"]
pub mod votes;
#[path = "../../../../../../crates/format/src/wire.rs"]
mod wire;

mod journal;
mod lines;
mod movekinds;
mod netkinds;

use aws_lc_rs::digest::{Context, SHA256};
use aws_lc_rs::signature::{ML_DSA_65, ParsedPublicKey, PqdsaVerifier};
use block::{Confirmation, Proposal, Quorum, Vote, VoteKind};
use json::Json;
use proof::{Purpose, Trusted};
use record::{Content, OpId, Permit, Positive, PublicKey, RequestKey};
use types::Label;
use wire::{Refusal, Valid, Wire, write};

/// Копия `hash` из crates/format/src/lib.rs: модули берут её из корня.
pub fn hash(purpose: u8, data: &[u8]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    context.update(&[purpose]);
    context.update(data);
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

pub enum Fail {
    Refusal(Refusal),
    /// Задание не по договору.
    Error(String),
}

impl From<Refusal> for Fail {
    fn from(refusal: Refusal) -> Self {
        Self::Refusal(refusal)
    }
}

fn refusal_name(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Cut => "обрыв",
        Refusal::Extra => "лишнее",
        Refusal::Limit => "предел",
        Refusal::Code => "код",
        Refusal::Label => "метка",
        Refusal::Version => "версия",
        Refusal::Order => "порядок",
        Refusal::Link => "связь",
    }
}

pub fn get<'a>(object: &'a Json, name: &str) -> Option<&'a Json> {
    let Json::Map(fields) = object else {
        return None;
    };
    fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

pub fn field<'a>(object: &'a Json, name: &str) -> Result<&'a Json, Fail> {
    get(object, name).ok_or_else(|| Fail::Error(format!("нет поля {name}")))
}

fn text<'a>(object: &'a Json, name: &str) -> Result<&'a str, Fail> {
    match field(object, name)? {
        Json::Text(text) => Ok(text),
        _ => Err(Fail::Error(format!("{name}: не строка"))),
    }
}

pub fn number(value: &Json) -> Result<u64, Fail> {
    match value {
        Json::Number(number) => Ok(*number),
        _ => Err(Fail::Error("не число".into())),
    }
}

pub fn unhex(value: &Json) -> Result<Vec<u8>, Fail> {
    let bad = || Fail::Error("не hex".into());
    let Json::Text(text) = value else {
        return Err(bad());
    };
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8).ok_or_else(bad);
    if text.len() % 2 != 0 {
        return Err(bad());
    }
    text.as_bytes()
        .chunks(2)
        .map(|p| Ok(digit(p[0])? << 4 | digit(p[1])?))
        .collect()
}

/// Прочитать значение из поля задания.
pub fn take<T: Wire>(object: &Json, name: &str) -> Result<T, Fail> {
    Ok(wire::read(&unhex(field(object, name)?)?)?)
}

fn label(object: &Json, name: &str) -> Result<Label, Fail> {
    Label::new(text(object, name)?).map_err(|_| Fail::Refusal(Refusal::Label))
}

struct Validator {
    key: PublicKey,
    weight: u64,
}

fn validators(task: &Json) -> Result<Vec<Validator>, Fail> {
    let Json::List(items) = field(task, "validators")? else {
        return Err(Fail::Error("validators: не список".into()));
    };
    items
        .iter()
        .map(|item| {
            Ok(Validator {
                key: take(item, "key")?,
                weight: number(field(item, "weight")?)?,
            })
        })
        .collect()
}

fn verify(key: &PublicKey, message: &[u8], purpose: Purpose, signature: &[u8]) -> bool {
    ParsedPublicKey::new(&ML_DSA_65, &key[..])
        .ok()
        .and_then(|key| PqdsaVerifier::new(&key).ok())
        .is_some_and(|verifier| {
            verifier
                .verify_with_context(message, &proof::context(purpose), signature)
                .is_ok()
        })
}

fn purpose(kind: VoteKind) -> Purpose {
    match kind {
        VoteKind::Prevote => Purpose::Prevote,
        VoteKind::Precommit => Purpose::Precommit,
    }
}

/// Шаг 3 docs/d2/format.md#confirm: все подписи верны, номера есть в составе, вес больше двух третей.
fn quorum_holds(quorum: &Quorum, validators: &[Validator]) -> bool {
    let message = write(&quorum.message());
    let mut signed = 0u128;
    for one in quorum.signatures.as_slice() {
        let Some(validator) = validators.get(one.index.get() as usize) else {
            return false;
        };
        if !verify(
            &validator.key,
            &message,
            purpose(quorum.kind),
            &one.signature[..],
        ) {
            return false;
        }
        signed += u128::from(validator.weight);
    }
    let total: u128 = validators.iter().map(|v| u128::from(v.weight)).sum();
    signed * 3 > total * 2
}

fn attempt<T: Wire>(bytes: &[u8]) -> Result<(Json, Vec<u8>), Refusal> {
    wire::read::<T>(bytes).map(|value| (value.show(), write(&value)))
}

/// Та же таблица видов, что в crates/format/src/samples.rs.
fn read_kind(kind: &str, bytes: &[u8]) -> Result<Json, Fail> {
    let read = match kind {
        "намерение" => attempt::<record::Intent>,
        "op_id" => attempt::<record::OpId>,
        "request_id" => attempt::<record::RequestId>,
        "ключ запроса" => attempt::<record::RequestKey>,
        "привязка" => attempt::<record::Binding>,
        "разрешение" => attempt::<record::Permit>,
        "запись роли" => attempt::<record::Record>,
        "предложение" => attempt::<block::Proposal>,
        "голос" => attempt::<block::Vote>,
        "набор подписей" => attempt::<block::Quorum>,
        "сертификат раунда" => attempt::<wire::Valid<block::RoundCertificate>>,
        "заголовок блока" => attempt::<block::Header>,
        "тело блока" => attempt::<block::Body>,
        "подтверждение по X" => attempt::<block::Confirmation>,
        "ключ корня" => attempt::<root::Key>,
        "корни комитета" => attempt::<root::Roots>,
        "доказательство ключа" => attempt::<root::KeyProof>,
        "запись журнала узла" => attempt::<node::NodeFrame>,
        "граница" => attempt::<node::Boundary>,
        "запись журнала" => attempt::<votes::VoteFrame>,
        "состав" => attempt::<registry::Committee>,
        "байты готовности" => attempt::<votes::ReadyMessage>,
        "байты адреса" => attempt::<net::AddressMessage>,
        "байты источника" => attempt::<net::SourceMessage>,
        "байты чтения" => attempt::<net::SliceQuestion>,
        "вход" => attempt::<block::Entry>,
        "голова снимка" => attempt::<Valid<moves::SnapshotHead>>,
        "элемент снимка" => attempt::<Valid<moves::Element>>,
        "байты сверки" => attempt::<moves::CheckedMessage>,
        "байты переноса" => attempt::<moves::MovingMessage>,
        "байты копии" => attempt::<moves::CopyMessage>,
        "genesis" => netkinds::genesis_fields,
        "приветствие" => netkinds::hello,
        "подтверждение пары" => netkinds::agree,
        _ => return Err(Fail::Error(format!("неизвестный вид: {kind}"))),
    };
    let (fields, again) = read(bytes)?;
    same(&again, bytes)?;
    Ok(fields)
}

/// Вид записи и X те, о которых спрашивали. `None` — не сравнивать.
fn wanted(content: &Content, kind: Option<&str>, op_id: Option<&OpId>) -> bool {
    let shown = content.show();
    let [name, fields] = shown.list() else {
        return false;
    };
    let found =
        get(fields, "op_id").or_else(|| get(fields, "привязка").and_then(|b| get(b, "op_id")));
    kind.is_none_or(|kind| name.text() == kind) && op_id.is_none_or(|x| found == Some(&x.show()))
}

fn proof_path(task: &Json) -> Result<usize, Fail> {
    let confirmation: Confirmation = take(task, "hex")?;
    let trusted = Trusted {
        genesis_id: take(task, "genesis_id")?,
        chain_id: label(task, "chain_id")?,
        committee: label(task, "committee")?,
    };
    let op_id: Option<OpId> = match get(task, "op_id") {
        None | Some(Json::Null) => None,
        Some(_) => Some(take(task, "op_id")?),
    };
    let kind = match get(task, "record_kind") {
        None | Some(Json::Null) => None,
        Some(_) => Some(text(task, "record_kind")?),
    };
    // `null` — состава нет, шаг 3 не проверяют, как опубликованные проверки `путь`.
    let validators = match field(task, "validators")? {
        Json::Null => None,
        _ => Some(validators(task)?),
    };
    let step = proof::check_path(
        &confirmation.source,
        &confirmation.path,
        &trusted,
        |content| wanted(content, kind, op_id.as_ref()),
    )
    .map_or_else(|fault| fault as usize, |()| 0);
    // Шаги 1 и 2 раньше шага 3, шаги 4–7 позже.
    Ok(match step {
        1 | 2 => step,
        _ if validators.is_some_and(|v| !quorum_holds(&confirmation.source.certificate, &v)) => 3,
        _ => step,
    })
}

/// Запись прочитанного равна входу.
fn same(again: &[u8], bytes: &[u8]) -> Result<(), Fail> {
    if again == bytes {
        Ok(())
    } else {
        Err(Fail::Error("запись прочитанного не равна входу".into()))
    }
}

/// Подписанные байты, `ctx` и верна ли подпись.
fn signature(task: &Json) -> Result<String, Fail> {
    let (signed, purpose, valid) = match text(task, "of")? {
        "действие" => {
            let genesis: [u8; 32] = take(task, "genesis_id")?;
            let intent: record::Intent = take(task, "intent")?;
            let permit: Permit = take(task, "permission")?;
            let signed = proof::action(&genesis, &intent);
            let valid = proof::right(&permit.key) == intent.source
                && verify(&permit.key, &signed, Purpose::Action, &permit.signature[..]);
            (signed, Purpose::Action, valid)
        }
        "обращение" => {
            let genesis: [u8; 32] = take(task, "genesis_id")?;
            let request: RequestKey = take(task, "request_key")?;
            let op_id: OpId = take(task, "op_id")?;
            // Число, а 8 байт в hex тоже принимают: договор тип не называет.
            let expiry = match field(task, "expiry")? {
                Json::Text(_) => take(task, "expiry")?,
                value => Positive::new(number(value)?)?,
            };
            let permit: Permit = take(task, "permission")?;
            let signed = proof::appeal(&genesis, &request, &op_id, expiry);
            let valid = proof::right(&permit.key) == request.authority
                && verify(&permit.key, &signed, Purpose::Appeal, &permit.signature[..]);
            (signed, Purpose::Appeal, valid)
        }
        "голос" => {
            let bytes = unhex(field(task, "vote")?)?;
            let (signed, purpose, signature) = if bytes.first() == Some(&0x80) {
                let proposal: Proposal = wire::read(&bytes)?;
                (
                    write(&proposal.message),
                    Purpose::Proposal,
                    proposal.signature,
                )
            } else {
                let vote: Vote = wire::read(&bytes)?;
                (
                    write(&vote.message),
                    purpose(vote.message.kind),
                    vote.signature,
                )
            };
            let key: PublicKey = take(task, "key")?;
            let valid = verify(&key, &signed, purpose, &signature[..]);
            (signed, purpose, valid)
        }
        "готовность" => netkinds::signed::<votes::ReadyMessage>(task, Purpose::Ready)?,
        "адрес" => netkinds::signed::<net::AddressMessage>(task, Purpose::Address)?,
        "источник" => netkinds::signed::<net::SourceMessage>(task, Purpose::Source)?,
        "чтение" => netkinds::signed::<net::SliceQuestion>(task, Purpose::Slice)?,
        "снимок сверен" => netkinds::signed::<moves::CheckedMessage>(task, Purpose::Checked)?,
        "готовность к переносу" => {
            netkinds::signed::<moves::MovingMessage>(task, Purpose::Moving)?
        }
        "копия проверена" => netkinds::signed::<moves::CopyMessage>(task, Purpose::Copy)?,
        other => return Err(Fail::Error(format!("неизвестное of: {other}"))),
    };
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    Ok(format!(
        "\"signed\":\"{}\",\"ctx\":\"{}\",\"valid\":{valid}",
        hex(&signed),
        hex(&proof::context(purpose))
    ))
}

/// Нарушение: два разных верно подписанных сообщения одного валидатора для тех же h, r и вида.
fn two_votes(task: &Json) -> Result<bool, Fail> {
    let (a, b): (Vote, Vote) = (take(task, "hex_a")?, take(task, "hex_b")?);
    let validators = validators(task)?;
    let author = |vote: &Vote| {
        let key = &validators.get(vote.index.get() as usize)?.key;
        let message = write(&vote.message);
        verify(
            key,
            &message,
            purpose(vote.message.kind),
            &vote.signature[..],
        )
        .then_some(())
    };
    // docs/d2/format-net.md#k1: один вид, всё место с h, r и номер, а содержание разное.
    let slot = |vote: &Vote| {
        let m = &vote.message;
        (m.place.clone(), m.round, m.kind, vote.index)
    };
    Ok(author(&a).is_some()
        && author(&b).is_some()
        && slot(&a) == slot(&b)
        && a.message != b.message)
}

/// Ответ без «id»: поля объекта JSON.
fn answer(task: &Json) -> Result<String, Fail> {
    let step = |step: usize| format!("\"step\":{step}");
    let result = |result: &str| format!("\"result\":\"{result}\"");
    Ok(match text(task, "task")? {
        "read" => {
            let bytes = unhex(field(task, "hex")?)?;
            let fields = match text(task, "kind")? {
                "конверт" => netkinds::envelope(task, &bytes)?,
                "поток кусков" => netkinds::stream(&bytes)?,
                kind => read_kind(kind, &bytes)?,
            };
            format!("\"fields\":{}", lines::show(&fields))
        }
        "proof-path" => step(proof_path(task)?),
        "proof-key" => {
            let proof: root::KeyProof = take(task, "hex")?;
            let key: root::Key = take(task, "key")?;
            let committee: [u8; 32] = take(task, "committee_root")?;
            step(proof::check_key(&proof, &key, &committee).map_or_else(|f| f as usize, |()| 0))
        }
        "certificate" => {
            let quorum: Quorum = take(task, "hex")?;
            step(if quorum_holds(&quorum, &validators(task)?) {
                0
            } else {
                3
            })
        }
        "two-votes" => result(if two_votes(task)? {
            "нарушение"
        } else {
            "нет нарушения"
        }),
        "journal" => match journal::last(task)? {
            Some(last) => format!("\"result\":\"принят\",\"last\":{last}"),
            None => result("журнал утрачен"),
        },
        "signature" => signature(task)?,
        "genesis-id" => netkinds::genesis_id(task)?,
        "node-id" => netkinds::node_id(task)?,
        "entry-signed" => movekinds::entry_signed(task)?,
        "snapshot" => movekinds::snapshot(task)?,
        "address-check" => result(netkinds::address_check(task)?),
        other => return Err(Fail::Error(format!("неизвестное задание: {other}"))),
    })
}

fn line(input: &str) -> String {
    let Some(task) = lines::parse(input) else {
        return "{\"id\":null,\"error\":\"не JSON\"}".into();
    };
    let id = lines::show(get(&task, "id").unwrap_or(&Json::Null));
    let body = std::panic::catch_unwind(|| answer(&task))
        .unwrap_or_else(|_| Err(Fail::Error("сбой адаптера".into())));
    let body = match body {
        Ok(body) => body,
        Err(Fail::Refusal(refusal)) => format!("\"refusal\":\"{}\"", refusal_name(refusal)),
        Err(Fail::Error(why)) => format!("\"error\":{}", lines::show(&Json::Text(why))),
    };
    format!("{{\"id\":{id},{body}}}")
}

fn main() -> std::io::Result<()> {
    use std::io::{BufRead, Write};
    let args: Vec<_> = std::env::args().collect();
    let [_, input, output] = &args[..] else {
        return Err(std::io::Error::other("нужно: answer INPUT OUTPUT"));
    };
    let input = std::io::BufReader::new(std::fs::File::open(input)?);
    let mut output = std::io::BufWriter::new(std::fs::File::create(output)?);
    let mut errors = 0;
    for read in input.lines() {
        let read = read?;
        if read.trim().is_empty() {
            continue;
        }
        let out = line(&read);
        errors += usize::from(out.contains(",\"error\":"));
        writeln!(output, "{out}")?;
    }
    output.flush()?;
    if errors > 0 {
        eprintln!("строк не по договору: {errors}");
    }
    Ok(())
}
