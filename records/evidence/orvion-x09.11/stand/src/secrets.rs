//! Секреты трафика: не повторяются между сеансами и меняются при смене ключей внутри сеанса.

use crate::*;
use ::aws_lc_rs::hmac;
use rustls::{ConnectionTrafficSecrets, KeyLog};
use std::io::{Read, Write};

/// Все секреты, которые выдало расписание ключей: метка и значение.
#[derive(Debug, Default)]
pub struct Log(pub Mutex<Vec<(String, Vec<u8>)>>);

impl KeyLog for Log {
    fn log(&self, label: &str, _: &[u8], secret: &[u8]) {
        let mut log = self.0.lock().expect("журнал секретов");
        log.push((label.into(), secret.to_vec()));
    }
}

/// HKDF-Expand-Label из RFC 9846 с пустым контекстом. Выход не длиннее одного блока SHA-384.
fn expand(secret: &[u8], label: &str, len: usize) -> Vec<u8> {
    let label = format!("tls13 {label}");
    let mut info = (len as u16).to_be_bytes().to_vec();
    info.push(label.len() as u8);
    info.extend(label.as_bytes());
    info.extend([0, 1]);
    let key = hmac::Key::new(hmac::HMAC_SHA384, secret);
    hmac::sign(&key, &info).as_ref()[..len].to_vec()
}

fn key_iv(secret: &[u8]) -> Vec<u8> {
    [expand(secret, "key", 32), expand(secret, "iv", 12)].concat()
}

fn bytes(secrets: &ConnectionTrafficSecrets) -> Vec<u8> {
    match secrets {
        ConnectionTrafficSecrets::Aes256Gcm { key, iv } => [key.as_ref(), iv.as_ref()].concat(),
        _ => panic!("другой шифр"),
    }
}

/// Сеанс двух узлов: `changes` раз сменить ключи. Пир меняет свой ключ вместе со следующим сообщением, поэтому
/// каждый обмен идёт в обе стороны. Возвращает последние ключи и векторы обоих направлений. `is_spoiled` портит байт
/// ключа второй стороны: сверка обязана это увидеть.
fn session(a: &Node, b: &Node, changes: usize, is_spoiled: bool) -> Result<[Vec<u8>; 2], String> {
    let mut client: Connection = a.client(Some(b.key())).into();
    let mut server: Connection = b.server().into();
    let run = |client: &mut Connection, server: &mut Connection| {
        pump(client, server).map_err(|error| format!("{error:?}"))
    };
    run(&mut client, &mut server)?;
    for number in 0..=changes {
        if number > 0 {
            client
                .refresh_traffic_keys()
                .map_err(|error| error.to_string())?;
        }
        for is_client in [true, false] {
            let from = if is_client { &mut client } else { &mut server };
            from.writer()
                .write_all(b"ping")
                .map_err(|error| error.to_string())?;
            run(&mut client, &mut server)?;
            let to = if is_client { &mut server } else { &mut client };
            let mut got = [0; 4];
            to.reader()
                .read_exact(&mut got)
                .map_err(|error| error.to_string())?;
            if &got != b"ping" {
                return Err("данные другие".into());
            }
        }
    }
    let client = client
        .dangerous_extract_secrets()
        .map_err(|error| error.to_string())?;
    let server = server
        .dangerous_extract_secrets()
        .map_err(|error| error.to_string())?;
    let (tx, rx) = (bytes(&client.tx.1), bytes(&client.rx.1));
    let ours = [tx, rx];
    let mut theirs = [bytes(&server.rx.1), bytes(&server.tx.1)];
    theirs[1][43] ^= u8::from(is_spoiled);
    if ours != theirs {
        return Err(DIFFERENT.into());
    }
    Ok(ours)
}

const DIFFERENT: &str = "у сторон разные ключи";

/// Ключи направления от первого секрета через `changes` смен.
fn chain(first: &[u8], changes: usize, label: &str) -> Vec<Vec<u8>> {
    let mut secret = first.to_vec();
    let mut keys = vec![key_iv(&secret)];
    for _ in 0..changes {
        secret = expand(&secret, label, 48);
        keys.push(key_iv(&secret));
    }
    keys
}

fn has_repeats<T: Ord + Clone>(values: &[T]) -> bool {
    values.iter().cloned().collect::<BTreeSet<T>>().len() != values.len()
}

pub fn check() -> usize {
    const SESSIONS: usize = 200;
    let (a, b) = (Node::new(1), Node::new(2));
    let mut wrong = 0;
    let mut say = |holds: bool, text: String| {
        wrong += usize::from(!holds);
        println!(
            "{}: {text}",
            if holds {
                "совпало"
            } else {
                "РАСХОЖДЕНИЕ"
            }
        );
    };
    let mut used = Vec::new();
    let (mut derived, mut changed, mut alien) = (0, 0, 0);
    for number in 0..SESSIONS {
        let changes = number % 3;
        let from = a.log.0.lock().expect("журнал").len();
        let pair = match session(&a, &b, changes, false) {
            Ok(pair) => pair,
            Err(why) => {
                say(false, format!("сеанс {number}: {why}"));
                continue;
            }
        };
        // Ключ каждого направления обязан быть ровно тем, что RFC 9846 выводит после `changes` смен.
        let log = a.log.0.lock().expect("журнал");
        for (label, last) in ["CLIENT_TRAFFIC_SECRET_0", "SERVER_TRAFFIC_SECRET_0"]
            .iter()
            .zip(pair)
        {
            let first = log[from..].iter().find(|(name, _)| name == label);
            let first = &first.expect("секрет трафика").1;
            // Один счётчик на верную и на чужую метку: сломанная сверка покажет себя в контроле.
            let fits = |label| usize::from(chain(first, changes, label).last() == Some(&last));
            derived += fits("traffic upd");
            if changes > 0 {
                changed += 1;
                alien += fits("traffic upx");
            }
            used.extend(chain(first, changes, "traffic upd"));
        }
    }
    say(
        derived == SESSIONS * 2,
        format!(
            "последний ключ сеанса равен выводу RFC 9846 своим кодом: {derived} из {}, после смен — {changed}",
            SESSIONS * 2
        ),
    );
    say(
        changed > 0 && alien == 0,
        format!("контроль: вывод с чужой меткой сошёлся {alien} раз из {changed}"),
    );
    let secrets: Vec<Vec<u8>> = a
        .log
        .0
        .lock()
        .expect("журнал")
        .iter()
        .map(|(_, secret)| secret.clone())
        .collect();
    say(
        !has_repeats(&secrets) && secrets.len() == SESSIONS * 5,
        format!("секретов {}, повторов нет", secrets.len()),
    );
    say(
        !has_repeats(&used) && used.len() > SESSIONS * 2,
        format!(
            "пар «ключ и вектор» {}, с учётом смен, повторов нет",
            used.len()
        ),
    );
    let spoiled = session(&Node::new(1), &b, 1, true);
    say(
        spoiled == Err(DIFFERENT.into()),
        "контроль: испорченный байт ключа замечен".into(),
    );
    // Контроль: один повтор обязан быть виден.
    used.push(used[0].clone());
    say(
        has_repeats(&used),
        "контроль: подложенный повтор замечен".into(),
    );
    wrong
}
