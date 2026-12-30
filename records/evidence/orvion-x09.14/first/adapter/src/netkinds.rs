//! Виды и задания orvion-x09.14: сеть и реестр. Чтение даёт `crates/format`, здесь форма ответа и проверки подписей.

use crate::json::Json;
use crate::moves::PartAnswer;
use crate::net::{Class, Joiner, Message, Method};
use crate::proof::{self, Purpose};
use crate::record::{Algorithm, PublicKey, Signature};
use crate::registry::{self, Genesis};
use crate::wire::{self, Input, Refusal, Valid, Wire, write};
use crate::{Fail, field, number, same, take, unhex, verify};
use aws_lc_rs::digest::{SHA256, digest};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// «N байт, SHA-256 …» для байтов любой длины.
fn summary(bytes: &[u8]) -> Json {
    let sum = hex(digest(&SHA256, bytes).as_ref());
    Json::Text(format!("{} байт, SHA-256 {sum}", bytes.len()))
}

/// Значение поля `name` записи `object`.
fn at<'a>(object: &'a mut Json, name: &str) -> &'a mut Json {
    let Json::Map(fields) = object else {
        panic!("не запись")
    };
    &mut fields
        .iter_mut()
        .find(|(n, _)| n == name)
        .expect("нет поля")
        .1
}

fn record(name: &str, value: Json) -> Json {
    Json::Map(vec![(name.into(), value)])
}

/// Прочитать запись, у вида которой есть предел длины.
fn limited<T: Wire>(bytes: &[u8], max: usize) -> Result<T, Refusal> {
    if bytes.len() > max {
        return Err(Refusal::Limit);
    }
    wire::read(bytes)
}

fn genesis(bytes: &[u8]) -> Result<Valid<Genesis>, Refusal> {
    limited(bytes, registry::GENESIS_MAX)
}

pub fn genesis_fields(bytes: &[u8]) -> Result<(Json, Vec<u8>), Refusal> {
    genesis(bytes).map(|value| (value.show(), write(&value)))
}

pub fn hello(bytes: &[u8]) -> Result<(Json, Vec<u8>), Refusal> {
    let value: crate::net::Hello = limited(bytes, Class::Hello.limit())?;
    let mut fields = value.show();
    // В ответе пределы — список из шести чисел, а не запись.
    let limits = at(&mut fields, "пределы");
    *limits = Json::List(limits.map().iter().map(|(_, v)| v.clone()).collect());
    Ok((fields, write(&value)))
}

pub fn agree(bytes: &[u8]) -> Result<(Json, Vec<u8>), Refusal> {
    let value: crate::net::Agree = limited(bytes, Class::Hello.limit())?;
    Ok((value.show(), write(&value)))
}

pub fn envelope(task: &Json, bytes: &[u8]) -> Result<Json, Fail> {
    let class = u8::try_from(number(field(task, "class")?)?)
        .map_err(|_| Fail::Error("class: не байт".into()))?;
    let message = Message::read(wire::read::<Class>(&[class])?, bytes)?;
    same(&message.write(), bytes)?;
    let mut fields = message.show();
    let body = at(&mut fields, "тело");
    match message.method() {
        // Имя поля по protocol.md: пакет показывает само тело.
        Method::Block(_) => *body = record("блок", body.clone()),
        Method::Reject(_) | Method::RelayAnswer(_) => *body = record("код", body.clone()),
        Method::Relayed(relayed) => *at(body, "данные") = summary(relayed.data.as_slice()),
        Method::Part(PartAnswer::Part(part)) => {
            let Json::List(pair) = body else {
                panic!("не вариант")
            };
            *at(&mut pair[1], "данные") = summary(part.data.as_slice());
        }
        _ => {}
    }
    Ok(fields)
}

pub fn stream(bytes: &[u8]) -> Result<Json, Fail> {
    let (mut joiner, mut rest, mut out) = (Joiner::default(), bytes, Vec::new());
    while let Some((class, message)) = joiner.next(&mut rest)? {
        out.push(Json::Map(vec![
            ("класс".into(), Json::Number(class as u64)),
            ("сообщение".into(), summary(&message)),
        ]));
    }
    joiner.finish(rest)?;
    Ok(Json::List(out))
}

/// Подпись вида `of`: подписанные байты читают как этот вид, `ctx` — его назначение.
pub fn signed<T: Wire>(task: &Json, purpose: Purpose) -> Result<(Vec<u8>, Purpose, bool), Fail> {
    let bytes = unhex(field(task, "message")?)?;
    let message: T = wire::read(&bytes)?;
    let signed = write(&message);
    same(&signed, &bytes)?;
    let signature: Signature = take(task, "signature")?;
    let key: PublicKey = take(task, "key")?;
    let valid = verify(&key, &signed, purpose, &signature[..]);
    Ok((signed, purpose, valid))
}

pub fn genesis_id(task: &Json) -> Result<String, Fail> {
    let value = genesis(&unhex(field(task, "hex")?)?)?;
    Ok(format!(
        "\"value\":\"{}\"",
        hex(&registry::genesis_id(&value))
    ))
}

pub fn node_id(task: &Json) -> Result<String, Fail> {
    let bytes = unhex(field(task, "hex")?)?;
    let mut input = Input::new(&bytes);
    Algorithm::get(&mut input)?;
    let key = PublicKey::get(&mut input)?;
    if !input.rest().is_empty() {
        return Err(Refusal::Extra.into());
    }
    Ok(format!("\"value\":\"{}\"", hex(&registry::node_id(&key))))
}

/// Сначала сеть, затем подпись ключом из записи.
pub fn address_check(task: &Json) -> Result<&'static str, Fail> {
    let bytes = unhex(field(task, "hex")?)?;
    let address: crate::net::SignedAddress = wire::read(&bytes)?;
    same(&write(&address), &bytes)?;
    let network: [u8; 32] = take(task, "genesis_id")?;
    let message = &address.message;
    Ok(if message.genesis_id != network {
        "чужая сеть"
    } else if verify(
        &message.key,
        &write(message),
        Purpose::Address,
        &address.signature[..],
    ) {
        "принят"
    } else {
        "подпись неверна"
    })
}
