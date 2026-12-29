//! Ответы `aws-lc-rs` на задания сверки. По строке на задание, поля в hex через пробел, `-` — пусто.

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{PrivateKey, UnparsedPublicKey, X25519, agree};
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::kem::{DecapsulationKey, EncapsulationKey, ML_KEM_768};
use std::io::{BufWriter, Write, stdin, stdout};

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
    let text: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    if text.is_empty() { "-".into() } else { text }
}

fn aead(key: &[u8], iv: &[u8]) -> Option<(LessSafeKey, Nonce)> {
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).ok()?);
    Some((key, Nonce::try_assume_unique_for_key(iv).ok()?))
}

/// `None` — отказ.
fn answer(task: &str, f: &[Vec<u8>]) -> Option<String> {
    Some(match task {
        // Новый ключ ML-KEM-768: закрытый и открытый.
        "generate" => {
            let key = DecapsulationKey::generate(&ML_KEM_768).ok()?;
            let public = key.encapsulation_key().ok()?;
            let (private, public) = (key.key_bytes().ok()?, public.key_bytes().ok()?);
            format!("{} {}", hex(private.as_ref()), hex(public.as_ref()))
        }
        "encapsulate" => {
            let key = EncapsulationKey::new(&ML_KEM_768, &f[0]).ok()?;
            let (ciphertext, secret) = key.encapsulate().ok()?;
            format!("{} {}", hex(ciphertext.as_ref()), hex(secret.as_ref()))
        }
        "decapsulate" => {
            let key = DecapsulationKey::new(&ML_KEM_768, &f[0]).ok()?;
            hex(key.decapsulate(f[1][..].into()).ok()?.as_ref())
        }
        "x25519" => {
            let key = PrivateKey::from_private_key(&X25519, &f[0]).ok()?;
            let peer = UnparsedPublicKey::new(&X25519, &f[1]);
            agree(&key, peer, (), |secret| Ok(hex(secret))).ok()?
        }
        "seal" => {
            let (key, nonce) = aead(&f[0], &f[1])?;
            let mut data = f[3].clone();
            key.seal_in_place_append_tag(nonce, Aad::from(&f[2]), &mut data)
                .ok()?;
            hex(&data)
        }
        "open" => {
            let (key, nonce) = aead(&f[0], &f[1])?;
            let mut data = f[3].clone();
            hex(key.open_in_place(nonce, Aad::from(&f[2]), &mut data).ok()?)
        }
        "sha256" => hex(digest(&SHA256, &f[0]).as_ref()),
        _ => panic!("неизвестное задание"),
    })
}

fn main() {
    let mut out = BufWriter::new(stdout().lock());
    for line in stdin().lines() {
        let line = line.expect("строка");
        let mut words = line.split(' ');
        let task = words.next().expect("задание");
        let fields: Vec<Vec<u8>> = words.map(bytes).collect();
        let answer = answer(task, &fields).unwrap_or_else(|| "отказ".into());
        writeln!(out, "{answer}").expect("вывод");
    }
}
