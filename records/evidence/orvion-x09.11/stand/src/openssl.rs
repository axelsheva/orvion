//! Рукопожатия с программой OpenSSL 3.5 по TCP этой машины: стенд по очереди клиент и сервер.

use crate::hostile::{aftermath, unharmed};
use crate::*;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const PROFILE: [&str; 9] = [
    "-tls1_3",
    "-groups",
    "X25519MLKEM768",
    "-sigalgs",
    "mldsa65",
    "-client_sigalgs",
    "mldsa65",
    "-ciphersuites",
    "TLS_AES_256_GCM_SHA384",
];
const OLD: [&str; 1] = ["-tls1_2"];
const OTHER_GROUP: [&str; 3] = ["-tls1_3", "-groups", "X25519"];
const LIMIT: Duration = Duration::from_secs(10);

struct Files {
    folder: std::path::PathBuf,
}

impl Files {
    /// Ключ и самоподписанный сертификат: без сертификата OpenSSL сырой ключ не отдаёт.
    fn new(openssl: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("session-stand-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("папка");
        let files = Self { folder };
        std::fs::write(files.path("key.der"), pkcs8(2)).expect("ключ");
        let run = |arguments: &[&str]| {
            let output = Command::new(openssl)
                .args(arguments)
                .output()
                .expect("OpenSSL");
            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            assert!(output.status.success(), "{text}");
        };
        let (der, pem, cert) = (
            files.path("key.der"),
            files.path("key.pem"),
            files.path("cert.pem"),
        );
        run(&["pkey", "-inform", "DER", "-in", &der, "-out", &pem]);
        run(&[
            "req", "-x509", "-key", &pem, "-subj", "/CN=TEST", "-days", "30", "-out", &cert,
        ]);
        files
    }

    fn path(&self, name: &str) -> String {
        self.folder.join(name).to_str().expect("путь").into()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Вести сеанс поверх TCP: рукопожатие, отправить `ping`, получить ответ.
fn talk(connection: &mut Connection, tcp: &mut TcpStream) -> Result<String, String> {
    tcp.set_read_timeout(Some(LIMIT)).expect("срок");
    tcp.set_write_timeout(Some(LIMIT)).expect("срок");
    while connection.is_handshaking() {
        connection.complete_io(tcp).map_err(|error| {
            let _ = connection.write_tls(tcp);
            format!("отказ: {error}")
        })?;
    }
    connection.writer().write_all(b"ping\n").expect("буфер");
    let mut got = Vec::new();
    while !got.ends_with(b"\n") {
        while connection.wants_write() {
            connection
                .write_tls(tcp)
                .map_err(|error| error.to_string())?;
        }
        if connection
            .read_tls(tcp)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Err("пир закрыл соединение".into());
        }
        connection
            .process_new_packets()
            .map_err(|error| format!("отказ: {error}"))?;
        let mut part = [0; 256];
        match connection.reader().read(&mut part) {
            Ok(count) => got.extend(&part[..count]),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(String::from_utf8_lossy(&got).trim().into())
}

/// Весь вывод программы. Конец ждут не дольше срока.
fn finish(mut child: Child) -> String {
    let (sender, receiver) = mpsc::channel();
    let mut out = child.stdout.take().expect("вывод");
    let mut errors = child.stderr.take().expect("ошибки");
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        let _ = errors.read_to_end(&mut text);
        let _ = sender.send(String::from_utf8_lossy(&text).into_owned());
    });
    let _ = child.kill();
    let _ = child.wait();
    receiver.recv_timeout(LIMIT).unwrap_or_default()
}

/// Стенд — клиент. `rev` отвечает строкой наоборот.
fn as_client(
    openssl: &str,
    files: &Files,
    node: &Node,
    options: &[&str],
    expected: Key,
) -> (String, String) {
    // Порт 0 OpenSSL понимает и называет выбранный в строке ACCEPT.
    let mut child = Command::new(openssl)
        .args([
            "s_server",
            "-accept",
            "127.0.0.1:0",
            "-rev",
            "-naccept",
            "1",
        ])
        .args([
            "-key",
            &files.path("key.pem"),
            "-cert",
            &files.path("cert.pem"),
        ])
        .args(["-enable_server_rpk", "-enable_client_rpk", "-Verify", "1"])
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("OpenSSL");
    let mut out = BufReader::new(child.stdout.take().expect("вывод"));
    let mut line = String::new();
    while !line.starts_with("ACCEPT") {
        line.clear();
        if out.read_line(&mut line).expect("вывод") == 0 {
            let _ = child.wait();
            return ("OpenSSL не начал слушать".into(), String::new());
        }
    }
    let address = line.trim().trim_start_matches("ACCEPT ").to_string();
    let mut tcp = TcpStream::connect(&address).expect("TCP");
    let mut connection: Connection = node.client(Some(expected.clone())).into();
    let mut result = talk(&mut connection, &mut tcp);
    if result.is_ok()
        && let Err(why) = node.accept(&connection, Some(&expected))
    {
        result = Err(why);
    }
    drop(tcp);
    let mut errors = child.stderr.take().expect("ошибки");
    let _ = child.kill();
    let _ = child.wait();
    let mut text = String::new();
    let _ = out.read_to_string(&mut text);
    let _ = errors.read_to_string(&mut text);
    (result.unwrap_or_else(|why| why), text)
}

/// Стенд — сервер. Возвращает ответ пира или отказ и вывод OpenSSL.
fn as_server(openssl: &str, files: &Files, node: &Node, options: &[&str]) -> (String, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("порт");
    let address = listener.local_addr().expect("адрес").to_string();
    let mut child = Command::new(openssl)
        .args(["s_client", "-connect", &address, "-ign_eof"])
        .args([
            "-key",
            &files.path("key.pem"),
            "-cert",
            &files.path("cert.pem"),
        ])
        .args(["-enable_server_rpk", "-enable_client_rpk"])
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("OpenSSL");
    child
        .stdin
        .as_mut()
        .expect("ввод")
        .write_all(b"pong\n")
        .expect("ввод");
    let (mut tcp, _) = listener.accept().expect("TCP");
    let mut connection: Connection = node.server().into();
    let mut result = talk(&mut connection, &mut tcp);
    if result.is_ok()
        && let Err(why) = node.accept(&connection, None)
    {
        result = Err(why);
    }
    // Дать OpenSSL дописать сводку о сеансе: он выходит сам, когда соединение закрыто.
    connection.send_close_notify();
    let _ = connection.write_tls(&mut tcp);
    let _ = tcp.shutdown(std::net::Shutdown::Write);
    let _ = tcp.read_to_end(&mut Vec::new());
    drop(tcp);
    (result.unwrap_or_else(|why| why), finish(child))
}

pub fn check(openssl: &str) -> usize {
    let output = Command::new(openssl)
        .arg("version")
        .output()
        .expect("OpenSSL");
    println!("{}", String::from_utf8_lossy(&output.stdout).trim());
    let files = Files::new(openssl);
    let mut node = Node::new(1);
    let friend = public(&signer(pkcs8(2)));
    node.members.insert(friend.clone());
    let mut wrong = 0;
    let mut say = |title: &str, got: &str, want: &str| {
        let holds = got.contains(want);
        wrong += usize::from(!holds);
        println!(
            "{}: {title}: {got}",
            if holds {
                "совпало"
            } else {
                "РАСХОЖДЕНИЕ"
            }
        );
    };
    for when in ["до отказа", "после отказа"] {
        let (got, text) = as_client(openssl, &files, &node, &PROFILE, friend.clone());
        say(&format!("OpenSSL — сервер, {when}, ответ"), &got, "gnip");
        for sign in [
            "Peer Temp Key: X25519MLKEM768",
            "Signature type: mldsa65",
            "Ciphersuite: TLS_AES_256_GCM_SHA384",
        ] {
            let line = text
                .lines()
                .find(|line| line.contains(sign))
                .unwrap_or("нет");
            say(
                &format!("OpenSSL — сервер, {when}, назвал"),
                line.trim(),
                sign,
            );
        }
        let (got, text) = as_server(openssl, &files, &node, &PROFILE);
        say(&format!("OpenSSL — клиент, {when}, ответ"), &got, "pong");
        for sign in [
            "Negotiated TLS1.3 group: X25519MLKEM768",
            "Peer signature type: mldsa65",
            "Cipher is TLS_AES_256_GCM_SHA384",
        ] {
            let line = text
                .lines()
                .find(|line| line.contains(sign))
                .unwrap_or("нет");
            say(
                &format!("OpenSSL — клиент, {when}, назвал"),
                line.trim(),
                sign,
            );
        }
        if when == "после отказа" {
            continue;
        }
        // Причина точная: другой отказ OpenSSL не должен сойти за отказ по версии.
        for (title, options, wants) in [
            (
                "6. TLS 1.2",
                &OLD[..],
                ["ProtocolVersion", "SupportedVersionsExtensionRequired"],
            ),
            (
                "4. другая группа X25519",
                &OTHER_GROUP[..],
                ["HandshakeFailure", "NoKxGroupsInCommon"],
            ),
        ] {
            for (is_client, want) in [(true, wants[0]), (false, wants[1])] {
                let own = Node::new(1);
                let (role, (got, _)) = if is_client {
                    let expected = friend.clone();
                    (
                        "клиент",
                        as_client(openssl, &files, &own, options, expected),
                    )
                } else {
                    ("сервер", as_server(openssl, &files, &own, options))
                };
                let title = format!("{title} от OpenSSL, стенд — {role}");
                say(&title, &got, want);
                let (got, want) = (aftermath(&own, is_client, 5), unharmed(NOTHING));
                say(&format!("{title}, память"), &got, &want);
            }
        }
    }
    let has_place = node.memory.lock().expect("память").places == [friend].into();
    say(
        "место после сеанса с OpenSSL",
        &has_place.to_string(),
        "true",
    );
    wrong
}
