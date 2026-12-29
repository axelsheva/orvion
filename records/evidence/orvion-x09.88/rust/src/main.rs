//! Подпись голоса ML-DSA-65 через `aws-lc-rs`: ответы на строки сверки и замер времени.
//!
//! `vote-signature` читает задания из stdin, по строке, поля в hex через пробел (`-` — пусто):
//! `key ЗАТРАВКА`, `sign ЗАТРАВКА CTX СООБЩЕНИЕ`, `verify КЛЮЧ CTX СООБЩЕНИЕ ПОДПИСЬ`.
//! `vote-signature time ПОВТОРОВ` измеряет.

use aws_lc_rs::signature::{
    KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, ParsedPublicKey, PqdsaKeyPair, PqdsaVerifier,
};
use std::hint::black_box;
use std::io::{BufWriter, Write, stdin, stdout};
use std::time::{Duration, Instant};

/// `ctx` голоса: docs/d2/format.md, «ORVION», назначение `82`, алгоритм 1.
const VOTE: &[u8] = b"ORVION\x82\x01";
/// Длина подписанных байтов голоса с самыми длинными метками: format.md#votes.
const MESSAGE: usize = 1 + 1 + 32 + 33 + 33 + 8 + 2 + 8 + 4 + 33;

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" {
        return Vec::new();
    }
    assert!(hex.len().is_multiple_of(2), "нечётный hex");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn verify(key: &[u8], ctx: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let key = ParsedPublicKey::new(&ML_DSA_65, key);
    let verifier = key.ok().and_then(|key| PqdsaVerifier::new(&key).ok());
    verifier.is_some_and(|v| v.verify_with_context(message, ctx, signature).is_ok())
}

fn sign(key: &PqdsaKeyPair, ctx: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    let mut signature = vec![0; ML_DSA_65_SIGNING.signature_len()];
    let len = key.sign_with_context(message, ctx, &mut signature).ok()?;
    signature.truncate(len);
    Some(signature)
}

fn answer(line: &str) -> String {
    let words: Vec<&str> = line.split(' ').collect();
    let pair = |seed: &str| PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &bytes(seed));
    let refused = || "отказ".to_string();
    match words[..] {
        ["key", seed] => pair(seed).map_or_else(|_| refused(), |k| hex(k.public_key().as_ref())),
        ["sign", seed, ctx, message] => (pair(seed).ok())
            .and_then(|key| sign(&key, &bytes(ctx), &bytes(message)))
            .map_or_else(refused, |signature| hex(&signature)),
        ["verify", key, ctx, message, signature] => {
            let fields = [key, ctx, message, signature].map(bytes);
            if verify(&fields[0], &fields[1], &fields[2], &fields[3]) {
                "верно".to_string()
            } else {
                "неверно".to_string()
            }
        }
        _ => panic!("неизвестное задание"),
    }
}

struct Vote {
    signer: usize,
    message: Vec<u8>,
    signature: Vec<u8>,
}

/// Напечатать p50, p99 и максимум.
fn measure(name: &str, repeats: usize, mut work: impl FnMut(usize)) {
    let mut times: Vec<Duration> = (0..repeats)
        .map(|turn| {
            let start = Instant::now();
            work(turn);
            start.elapsed()
        })
        .collect();
    times.sort();
    let at = |share: usize| times[(repeats * share).div_ceil(100) - 1].as_secs_f64() * 1e3;
    println!(
        "{name} | {repeats} | {:.3} | {:.3} | {:.3}",
        at(50),
        at(99),
        at(100)
    );
}

fn time(repeats: usize) {
    let keys: Vec<PqdsaKeyPair> = (0..100u8)
        .map(|i| PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &[i; 32]).expect("ключ"))
        .collect();
    let verifiers: Vec<PqdsaVerifier> = (keys.iter())
        .map(|key| {
            let key = ParsedPublicKey::new(&ML_DSA_65, key.public_key().as_ref()).expect("ключ");
            PqdsaVerifier::new(&key).expect("ключ")
        })
        .collect();
    let message = |number: usize| {
        let mut message = vec![0x82; MESSAGE];
        message[..8].copy_from_slice(&(number as u64).to_le_bytes());
        message
    };
    let vote = |number: usize, signer: usize| {
        let message = message(number);
        let signature = sign(&keys[signer], VOTE, &message).expect("подпись");
        Vote {
            signer,
            message,
            signature,
        }
    };
    let check = |vote: &Vote| {
        let result = verifiers[vote.signer].verify_with_context(
            black_box(&vote.message),
            VOTE,
            black_box(&vote.signature),
        );
        assert!(result.is_ok(), "верная подпись отвергнута");
    };
    // Худший случай раунда: 16 подписавших, все подписи разные. Сертификат: у каждого места свой ключ.
    let round: Vec<Vote> = (0..512).map(|i| vote(i, i % 16)).collect();
    let certificate: Vec<Vote> = (0..100).map(|i| vote(1_000 + i, i)).collect();
    println!("Что | Повторов | p50, мс | p99, мс | максимум, мс");
    measure("подпись", repeats, |i| {
        black_box(sign(&keys[i % 16], VOTE, &message(10_000 + i)).expect("подпись"));
    });
    measure("проверка", repeats, |i| check(&round[i % 512]));
    measure(
        "проверка с разбором ключа",
        repeats,
        |i| {
            let vote = &round[i % 512];
            let key = keys[vote.signer].public_key().as_ref();
            assert!(verify(key, VOTE, &vote.message, &vote.signature));
        },
    );
    for size in [11, 16, 100] {
        let name = format!("сертификат, {size} подписей");
        measure(&name, repeats, |_| {
            certificate[..size].iter().for_each(check)
        });
    }
    measure("раунд, 512 проверок", repeats, |_| {
        round.iter().for_each(check)
    });
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [command, repeats] = &arguments[..]
        && command == "time"
    {
        return time(repeats.parse().expect("число повторов"));
    }
    let mut out = BufWriter::new(stdout().lock());
    for line in stdin().lines() {
        writeln!(out, "{}", answer(&line.expect("строка"))).expect("вывод");
    }
}
