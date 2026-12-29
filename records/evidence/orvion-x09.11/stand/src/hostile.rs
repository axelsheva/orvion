//! Таблица «отказ × роль»: враждебный пир на `rustls` против стенда. Ожидания записаны до первого прогона.

use crate::*;
use rustls::SignatureAlgorithm;
use rustls::client::{ResolvesClientCert, TicketRequest};
use rustls::crypto::SupportedKxGroup;
use rustls::sign::Signer;
use std::cell::Cell;
use std::io::{Read, Write};

thread_local!(static QUIET: Cell<bool> = const { Cell::new(false) });

pub fn quiet<T>(work: impl FnOnce() -> T) -> T {
    QUIET.set(true);
    let result = work();
    QUIET.set(false);
    result
}

/// Ключ, который называет не свой открытый ключ или не свою схему.
#[derive(Debug)]
struct Liar {
    real: Arc<dyn SigningKey>,
    claimed: Key,
    scheme: Option<SignatureScheme>,
}

#[derive(Debug)]
struct LyingSigner(Box<dyn Signer>, Option<SignatureScheme>);

impl SigningKey for Liar {
    fn choose_scheme(&self, _: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        use SignatureScheme::{ML_DSA_44, ML_DSA_65, ML_DSA_87};
        let signer = self
            .real
            .choose_scheme(&[ML_DSA_44, ML_DSA_65, ML_DSA_87])?;
        Some(Box::new(LyingSigner(signer, self.scheme)))
    }

    fn public_key(&self) -> Option<SubjectPublicKeyInfoDer<'_>> {
        Some(SubjectPublicKeyInfoDer::from(&self.claimed[..]))
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        self.real.algorithm()
    }
}

impl Signer for LyingSigner {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.sign(message)
    }

    fn scheme(&self) -> SignatureScheme {
        self.1.unwrap_or(self.0.scheme())
    }
}

/// Пир принимает любой ключ и любую схему.
#[derive(Debug)]
struct Anyone {
    is_raw: bool,
}

const SCHEMES: [SignatureScheme; 3] = [
    SignatureScheme::ML_DSA_44,
    SignatureScheme::ML_DSA_65,
    SignatureScheme::ML_DSA_87,
];

impl ServerCertVerifier for Anyone {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        SCHEMES.to_vec()
    }
    fn requires_raw_public_keys(&self) -> bool {
        self.is_raw
    }
}

impl ClientCertVerifier for Anyone {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        SCHEMES.to_vec()
    }
    fn requires_raw_public_keys(&self) -> bool {
        self.is_raw
    }
}

/// Клиент без ключа.
#[derive(Debug)]
struct Nobody;

impl ResolvesClientCert for Nobody {
    fn resolve(&self, _: &[&[u8]], _: &[SignatureScheme]) -> Option<Arc<CertifiedKey>> {
        None
    }
    fn only_raw_public_keys(&self) -> bool {
        true
    }
    fn has_certs(&self) -> bool {
        false
    }
}

/// Враждебный пир. Возобновление и 0-RTT у него включены всегда.
struct Peer {
    key: Arc<CertifiedKey>,
    groups: Vec<&'static dyn SupportedKxGroup>,
    suite: rustls::SupportedCipherSuite,
    is_raw: bool,
    has_key: bool,
}

impl Peer {
    fn new(key: Arc<CertifiedKey>) -> Self {
        Self {
            key,
            groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
            suite: aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384,
            is_raw: true,
            has_key: true,
        }
    }

    fn honest(number: u8) -> Self {
        let signer = signer(pkcs8(number));
        Self::new(raw(public(&signer), signer))
    }

    fn liar(claimed: Key, real: Arc<dyn SigningKey>, scheme: Option<SignatureScheme>) -> Self {
        let liar = Liar {
            real,
            claimed: claimed.clone(),
            scheme,
        };
        Self::new(raw(claimed, Arc::new(liar)))
    }

    fn provider(&self) -> Arc<CryptoProvider> {
        Arc::new(CryptoProvider {
            cipher_suites: vec![self.suite],
            kx_groups: self.groups.clone(),
            ..aws_lc_rs::default_provider()
        })
    }

    fn client_config(&self) -> Arc<ClientConfig> {
        let resolver: Arc<dyn ResolvesClientCert> = if !self.has_key {
            Arc::new(Nobody)
        } else if self.is_raw {
            Arc::new(AlwaysResolvesClientRawPublicKeys::new(self.key.clone()))
        } else {
            Arc::new(rustls::sign::SingleCertAndKey::from(self.key.clone()))
        };
        let mut config = ClientConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("пир")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Anyone {
                is_raw: self.is_raw,
            }))
            .with_client_cert_resolver(resolver);
        config.enable_early_data = true;
        config.send_ticket_request = Some(TicketRequest {
            new_session_count: 2,
            resumption_count: 2,
        });
        Arc::new(config)
    }

    fn client(&self) -> Connection {
        ClientConnection::new(self.client_config(), name())
            .expect("пир")
            .into()
    }

    fn server_config(&self) -> Arc<ServerConfig> {
        let builder = ServerConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("пир")
            .with_client_cert_verifier(Arc::new(Anyone {
                is_raw: self.is_raw,
            }));
        let mut config = if self.is_raw {
            builder.with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(
                self.key.clone(),
            )))
        } else {
            builder.with_cert_resolver(Arc::new(rustls::sign::SingleCertAndKey::from(
                self.key.clone(),
            )))
        };
        config.max_early_data_size = 16_384;
        Arc::new(config)
    }

    fn server(&self) -> Connection {
        ServerConnection::new(self.server_config())
            .expect("пир")
            .into()
    }
}

/// Чем кончилось рукопожатие для стенда. Строка — причина отказа или «открыт».
fn outcome(node: &Node, is_client: bool, expected: Option<Key>, peer: Connection) -> String {
    let mut peer = peer;
    let mut own: Connection = if is_client {
        node.client(expected.clone()).into()
    } else {
        node.server().into()
    };
    let result = if is_client {
        pump(&mut own, &mut peer)
    } else {
        pump(&mut peer, &mut own)
    };
    match result {
        Err((at_client, error)) if at_client == is_client => format!("отказ: {error:?}"),
        Err((_, error)) => format!("отказ у пира: {error:?}"),
        Ok(()) if own.is_handshaking() => "не окончено".into(),
        Ok(()) => match node.accept(&own, expected.as_ref()) {
            Ok(_) => "открыт".into(),
            Err(why) => format!("отказ: {why}"),
        },
    }
}

/// Чем узел остался после отказа: что помнит и откроет ли верный сеанс с пиром `next`.
pub fn aftermath(node: &Node, is_client: bool, next: u8) -> String {
    let memory = node.traces();
    let peer = Peer::honest(next);
    let key = Some(peer.key.cert[0].as_ref().to_vec());
    let end = if is_client {
        peer.server()
    } else {
        peer.client()
    };
    format!("{memory}, дальше {}", outcome(node, is_client, key, end))
}

/// Как обязан остаться узел, который до отказа помнил `before`.
pub fn unharmed(before: &str) -> String {
    format!("{before}, дальше открыт")
}

/// Отдать все байты одному концу.
fn feed(to: &mut Connection, mut bytes: &[u8]) -> Result<(), Error> {
    while !bytes.is_empty() {
        to.read_tls(&mut bytes).expect("буфер");
        to.process_new_packets()?;
    }
    Ok(())
}

const OWN_NUMBER: u8 = 1;
const FRIEND: u8 = 2;
const STRANGER: u8 = 3;
/// Верный пир, которого нет в комитете.
const HONEST: u8 = 5;

fn node(bug: Bug) -> Node {
    let mut node = Node::new(OWN_NUMBER);
    node.members.insert(public(&signer(pkcs8(FRIEND))));
    node.bug = bug;
    node
}

struct Table {
    bug: Bug,
    wrong: usize,
}

impl Table {
    fn check(&mut self, title: &str, got: String, want: &str) {
        let is_right = if want == "открыт" {
            got == want
        } else {
            got.contains(want)
        };
        self.wrong += usize::from(!is_right);
        if !QUIET.get() {
            let mark = if is_right {
                "совпало"
            } else {
                "РАСХОЖДЕНИЕ"
            };
            println!("{mark}: {title}: {got}");
        }
    }

    /// После отказа память узла прежняя, и тот же узел открывает верный сеанс.
    fn after(&mut self, title: &str, node: &Node, is_client: bool, before: &str, next: u8) {
        let got = aftermath(node, is_client, next);
        self.check(&format!("{title}, память"), got, &unharmed(before));
    }

    /// Прогнать пира в обеих ролях стенда, клиентом — с ожидаемым ключом и без него. Первое соединение без него —
    /// единственный путь, где клиент запоминает ключ. После отказа память пуста, а тот же узел открывает верный сеанс.
    fn both(&mut self, title: &str, peer: &Peer, wants: [&str; 2], change: fn(&mut Node)) {
        // Клиент ждёт ключ, который пир назвал: отказ обязан прийти от самого случая.
        let named = Some(peer.key.cert[0].as_ref().to_vec());
        for (is_client, expected, role, want) in [
            (true, named, "клиент", wants[0]),
            (true, None, "клиент без ожидаемого ключа", wants[0]),
            (false, None, "сервер", wants[1]),
        ] {
            let mut node = node(self.bug);
            change(&mut node);
            let end = |peer: &Peer| {
                if is_client {
                    peer.server()
                } else {
                    peer.client()
                }
            };
            let title = format!("{title}, стенд — {role}");
            let got = outcome(&node, is_client, expected, end(peer));
            self.check(&title, got, want);
            self.after(&title, &node, is_client, NOTHING, HONEST);
        }
    }

    /// Верный сеанс: ключ запомнен или место дано, а данные идут в обе стороны.
    fn valid(&mut self, when: &str) {
        let friend = Peer::honest(FRIEND);
        let key = friend.key.cert[0].as_ref().to_vec();
        let node_a = node(self.bug);
        let got = outcome(&node_a, true, None, friend.server());
        self.check(
            &format!("верный сеанс {when}, стенд — клиент"),
            got,
            "открыт",
        );
        let node_b = node(self.bug);
        let got = outcome(&node_b, false, None, friend.client());
        self.check(
            &format!("верный сеанс {when}, стенд — сервер"),
            got,
            "открыт",
        );
        let known = node_a.memory.lock().expect("память").known.contains(&key);
        let place = node_b.memory.lock().expect("память").places.contains(&key);
        let got = format!("ключ запомнен {known}, место дано {place}");
        self.check(
            &format!("верный сеанс {when}, память"),
            got,
            "запомнен true, место дано true",
        );
    }

    fn keys(&mut self) {
        // Чужой ключ: клиент ждёт друга, отвечает посторонний. Сервер постороннего пускает, но места не даёт.
        let stranger = Peer::honest(STRANGER);
        let friend = public(&signer(pkcs8(FRIEND)));
        let own = node(self.bug);
        let got = outcome(&own, true, Some(friend.clone()), stranger.server());
        self.check("2. чужой ключ, стенд — клиент", got, OTHER);
        // Дальше приходит тот, кого ждали: отказ не портит его ключ.
        self.after("2. чужой ключ, стенд — клиент", &own, true, NOTHING, FRIEND);
        let own = node(self.bug);
        let got = outcome(&own, false, None, stranger.client());
        self.check("2. чужой ключ, стенд — сервер", got, "открыт");
        self.after(
            "2. чужой ключ, стенд — сервер",
            &own,
            false,
            NOTHING,
            HONEST,
        );

        // Знакомый ключ подпись не заменяет: открытый ключ члена комитета знают все.
        let liar = Peer::liar(friend.clone(), signer(pkcs8(STRANGER)), None);
        let honest = Peer::honest(FRIEND);
        let expected = Some(friend.clone());
        for (is_client, role, expected) in [
            (true, "клиент", None),
            (true, "клиент с ожидаемым ключом", expected),
            (false, "сервер", None),
        ] {
            let own = node(self.bug);
            let end = |peer: &Peer| {
                if is_client {
                    peer.server()
                } else {
                    peer.client()
                }
            };
            let title = format!("1. неверная подпись знакомого ключа, стенд — {role}");
            let got = outcome(&own, is_client, None, end(&honest));
            self.check(&format!("{title}, знакомство"), got, "открыт");
            let before = own.traces();
            let got = outcome(&own, is_client, expected, end(&liar));
            self.check(&title, got, "BadSignature");
            self.after(&title, &own, is_client, &before, HONEST);
        }

        // Смена ключа на ходу: старый работал и выдал билеты, потом реестр назвал новый, а старый отозвал.
        // Клиент старый ключ не ждёт, а запоминает: отзыв обязан действовать и на знакомый ключ.
        let new = Peer::honest(4);
        let new_key = new.key.cert[0].as_ref().to_vec();
        let old = Peer::honest(FRIEND);
        for (is_client, role) in [(true, "клиент"), (false, "сервер")] {
            let mut own = node(self.bug);
            let (old_client, old_server) = (old.client_config(), old.server_config());
            let old_end = || -> Connection {
                if is_client {
                    let server = ServerConnection::new(old_server.clone());
                    server.expect("пир").into()
                } else {
                    let client = ClientConnection::new(old_client.clone(), name());
                    client.expect("пир").into()
                }
            };
            let new_end = if is_client {
                new.server()
            } else {
                new.client()
            };
            let got = outcome(&own, is_client, None, old_end());
            self.check(
                &format!("смена ключа, старый до отзыва, стенд — {role}"),
                got,
                "открыт",
            );
            own.revoked.lock().expect("отзыв").insert(friend.clone());
            own.members = [new_key.clone()].into();
            let before = own.traces();
            let got = outcome(&own, is_client, None, old_end());
            let title = format!("смена ключа, старый после отзыва, стенд — {role}");
            self.check(&title, got, REVOKED);
            self.after(&title, &own, is_client, &before, HONEST);
            let got = outcome(&own, is_client, Some(new_key.clone()), new_end);
            self.check(
                &format!("смена ключа, новый, стенд — {role}"),
                got,
                "открыт",
            );
            if !is_client {
                // Старое место дали до отзыва. Реестр и конец старых сеансов — код узла, не стенда.
                let places = &own.memory.lock().expect("память").places;
                let has_place = *places == [friend.clone(), new_key.clone()].into();
                self.check(
                    "смена ключа, новое место только новому",
                    has_place.to_string(),
                    "true",
                );
            }
        }
    }

    /// Два пира открыли сеанс вне профиля. Узел обязан увидеть это сам, после рукопожатия.
    fn profile(&mut self) {
        let group = Peer {
            groups: vec![aws_lc_rs::kx_group::X25519],
            ..Peer::honest(FRIEND)
        };
        let suite = Peer {
            suite: aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256,
            ..Peer::honest(FRIEND)
        };
        for (title, peer) in [("группа", group), ("шифр", suite)] {
            let (mut client, mut server) = (peer.client(), peer.server());
            pump(&mut client, &mut server).expect("пиры согласны");
            for (end, role) in [(&client, "клиент"), (&server, "сервер")] {
                let own = node(self.bug);
                let got = match own.accept(end, None) {
                    Ok(_) => "открыт".into(),
                    Err(why) => format!("отказ: {why}"),
                };
                let title = format!("сеанс вне профиля, {title}, стенд — {role}");
                self.check(&title, got, "не профиль");
                self.after(&title, &own, role == "клиент", NOTHING, HONEST);
            }
        }
    }

    /// Недопустимый повтор: те же байты второй раз в том же сеансе и в новом.
    fn replay(&mut self) {
        let friend = Peer::honest(FRIEND);
        let own = node(self.bug);
        let (mut client, mut server) = (friend.client(), Connection::from(own.server()));
        let mut sent = Vec::new();
        while client.is_handshaking() || server.is_handshaking() || client.wants_write() {
            let from = sent.len();
            client.write_tls(&mut sent).expect("буфер");
            feed(&mut server, &sent[from..]).expect("верный пир");
            let mut back = Vec::new();
            server.write_tls(&mut back).expect("буфер");
            feed(&mut client, &back).expect("верный узел");
        }
        client.writer().write_all(b"ping").expect("буфер");
        let mut record = Vec::new();
        client.write_tls(&mut record).expect("буфер");
        for (title, want) in [
            ("первая доставка", "Ok(())"),
            ("повтор", "Err(DecryptError)"),
        ] {
            let got = format!("{:?}", feed(&mut server, &record));
            self.check(&format!("запись сеанса, {title}"), got, want);
        }
        self.after("запись сеанса, повтор", &own, false, NOTHING, HONEST);
        let own = node(self.bug);
        let mut server = Connection::from(own.server());
        let got = format!("{:?}", feed(&mut server, &sent));
        let title = "повтор чужого рукопожатия, стенд — сервер";
        self.check(title, got, "Err(DecryptError)");
        self.after(title, &own, false, NOTHING, HONEST);
    }

    /// Билеты и 0-RTT: пир всё это умеет и предлагает.
    fn resumption(&mut self) {
        let peer = Peer::honest(FRIEND);
        let own = node(self.bug);
        let (client, server) = (own.client_config(None), own.server_config());
        let got = format!(
            "клиент: ранние данные {}, сервер: билетов {}, по просьбе {}, ранних данных {}",
            client.enable_early_data,
            server.send_tls13_tickets,
            server.max_tls13_tickets,
            server.max_early_data_size
        );
        self.check(
            "7, 8. настройка узла",
            got,
            "клиент: ранние данные false, сервер: билетов 0, по просьбе 0, ранних данных 0",
        );
        let config = peer.server_config();
        let named = Some(peer.key.cert[0].as_ref().to_vec());
        for (number, expected) in [(1, None), (2, None), (1, named.clone()), (2, named)] {
            let who = if expected.is_some() {
                ", ключ ждут"
            } else {
                ""
            };
            let mut client = own.client(expected);
            let is_offered = client.early_data().is_some();
            let mut client: Connection = client.into();
            let mut server: Connection = ServerConnection::new(config.clone()).expect("пир").into();
            let result = pump(&mut client, &mut server);
            let Connection::Client(inner) = &mut client else {
                unreachable!()
            };
            let got = format!(
                "{result:?}, {:?}, билетов {}, ранние данные {is_offered}",
                inner.handshake_kind(),
                inner.tls13_tickets_received(),
            );
            self.check(
                &format!("7, 8. сеанс {number} с сервером, который выдаёт билеты{who}"),
                got,
                "Ok(()), Some(Full), билетов 2, ранние данные false",
            );
        }

        // Клиент берёт билет у щедрого сервера и несёт его стенду. Контроль: щедрый сервер билет и данные принимает.
        // Последние две строки — новый клиент, он дважды приходит к стенду: билет стенда вернулся бы к нему.
        let (generous, own_only) = (peer.client_config(), peer.client_config());
        for (title, client_config, is_own, want) in [
            (
                "первый сеанс",
                &generous,
                false,
                "Some(Full), предложил false, получил \"\"",
            ),
            (
                "контроль",
                &generous,
                false,
                "Some(Resumed), предложил true, получил \"рано\"",
            ),
            (
                "стенд — сервер, чужой билет",
                &generous,
                true,
                "Some(Full), предложил true, получил \"\"",
            ),
            (
                "стенд — сервер, второй чужой билет",
                &generous,
                true,
                "Some(Full), предложил true, получил \"\"",
            ),
            (
                "стенд — сервер, пир пришёл впервые",
                &own_only,
                true,
                "Some(Full), предложил false, получил \"\"",
            ),
            (
                "стенд — сервер, пир пришёл снова",
                &own_only,
                true,
                "Some(Full), предложил false, получил \"\"",
            ),
        ] {
            let mut client = ClientConnection::new(client_config.clone(), name()).expect("пир");
            let is_offered = client.early_data().is_some();
            if let Some(mut early) = client.early_data() {
                early.write_all("рано".as_bytes()).expect("ранние данные");
            }
            let mut client: Connection = client.into();
            let mut server: Connection = if is_own {
                own.server().into()
            } else {
                ServerConnection::new(config.clone()).expect("пир").into()
            };
            let result = pump(&mut client, &mut server);
            let mut early = String::new();
            let kind = server.handshake_kind();
            if let Connection::Server(server) = &mut server {
                if let Some(mut data) = server.early_data() {
                    data.read_to_string(&mut early).expect("текст");
                }
                let mut rest = Vec::new();
                let _ = server.reader().read_to_end(&mut rest);
                early.push_str(&String::from_utf8_lossy(&rest));
            }
            let got = format!("{result:?}, {kind:?}, предложил {is_offered}, получил {early:?}");
            self.check(&format!("7, 8. билет и 0-RTT, {title}"), got, want);
            if is_own && let Connection::Client(client) = &client {
                let got = format!("билетов {}", client.tls13_tickets_received());
                self.check(&format!("7. стенд выдал, {title}"), got, "билетов 0");
            }
        }
    }

    /// Обрыв рукопожатия и брошенные сеансы: следа нет, каждый следующий сеанс полный. Билеты пир даёт и помнит.
    fn breaks(&mut self) {
        let friend = Peer::honest(FRIEND);
        for (is_client, role) in [(true, "клиент"), (false, "сервер")] {
            let own = node(self.bug);
            let (peer_client, peer_server) = (friend.client_config(), friend.server_config());
            let ends = || {
                if is_client {
                    let server = ServerConnection::new(peer_server.clone()).expect("пир");
                    (own.client(None), server)
                } else {
                    let client = ClientConnection::new(peer_client.clone(), name());
                    (client.expect("пир"), own.server())
                }
            };
            for number in 1..=3 {
                // Первое сообщение дошло, ответа никто не ждал. Третий сеанс — сразу после второго.
                if number < 3 {
                    let (mut client, mut server) = ends();
                    let mut bytes = Vec::new();
                    client.write_tls(&mut bytes).expect("буфер");
                    server.read_tls(&mut &bytes[..]).expect("буфер");
                    server.process_new_packets().expect("начало верное");
                    drop((client, server));
                }
                if number == 1 {
                    let title = format!("обрыв рукопожатия, стенд — {role}");
                    self.after(&title, &own, is_client, NOTHING, HONEST);
                }
                let (mut client, server) = ends();
                let is_offered = client.early_data().is_some();
                let (mut client, mut server) = (client.into(), server.into());
                let result = pump(&mut client, &mut server);
                let mine = if is_client { &client } else { &server };
                let got = format!(
                    "{result:?} {:?}, ранние данные {is_offered}",
                    mine.handshake_kind()
                );
                self.check(
                    &format!("после обрыва, сеанс {number}, стенд — {role}"),
                    got,
                    "Ok(()) Some(Full), ранние данные false",
                );
            }
        }
    }
}

/// Все случаи. Возвращает число расхождений.
pub fn table(bug: Bug) -> usize {
    let mut table = Table { bug, wrong: 0 };
    table.valid("до серии");

    let friend = public(&signer(pkcs8(FRIEND)));
    let thief = signer(pkcs8(STRANGER));
    let peer = Peer::liar(friend.clone(), thief, None);
    table.both(
        "1. неверная подпись при верном ключе",
        &peer,
        ["BadSignature"; 2],
        |_| (),
    );

    table.keys();

    let peer = Peer::honest(OWN_NUMBER);
    table.both("3. ключ своего узла", &peer, [OWN; 2], |_| ());

    let refused = "NoKxGroupsInCommon";
    for (title, group) in [
        ("X25519", aws_lc_rs::kx_group::X25519),
        ("ML-KEM-768", aws_lc_rs::kx_group::MLKEM768),
    ] {
        let peer = Peer {
            groups: vec![group],
            ..Peer::honest(FRIEND)
        };
        table.both(
            &format!("4. другая группа {title}"),
            &peer,
            [refused; 2],
            |_| (),
        );
    }

    let weak = signer(weak_pkcs8());
    let weak_key = public(&weak);
    let peer = Peer::liar(weak_key.clone(), weak.clone(), None);
    table.both("5. подпись ML-DSA-44", &peer, [SCHEME; 2], |_| ());
    let peer = Peer::liar(weak_key, weak.clone(), Some(SignatureScheme::ML_DSA_65));
    let refused = "UnsupportedSignatureAlgorithm";
    table.both(
        "5. ML-DSA-44 под номером ML-DSA-65",
        &peer,
        [refused; 2],
        |_| (),
    );
    let peer = Peer::liar(friend, weak, Some(SignatureScheme::ML_DSA_65));
    table.both(
        "5. подпись ML-DSA-44 при ключе ML-DSA-65",
        &peer,
        ["BadSignature"; 2],
        |_| (),
    );

    table.resumption();
    table.profile();
    table.replay();

    let peer = Peer::honest(FRIEND);
    table.both(
        "отозванный ключ",
        &peer,
        [REVOKED; 2],
        |node| {
            let friend = public(&signer(pkcs8(FRIEND)));
            node.revoked.lock().expect("отзыв").insert(friend);
        },
    );
    let peer = Peer {
        suite: aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256,
        ..Peer::honest(FRIEND)
    };
    table.both("другой шифр", &peer, ["NoCipherSuitesInCommon"; 2], |_| ());
    let peer = Peer {
        is_raw: false,
        ..Peer::honest(FRIEND)
    };
    let refused = "IncorrectCertificateTypeExtension";
    table.both(
        "сертификат вместо сырого ключа",
        &peer,
        [refused; 2],
        |_| (),
    );
    let own = node(bug);
    let peer = Peer {
        has_key: false,
        ..Peer::honest(FRIEND)
    };
    let got = outcome(&own, false, None, peer.client());
    table.check(
        "клиент без ключа, стенд — сервер",
        got,
        "NoCertificatesPresented",
    );
    let title = "клиент без ключа, стенд — сервер";
    table.after(title, &own, false, NOTHING, HONEST);

    table.breaks();
    table.valid("после серии");
    table.wrong
}

fn weak_pkcs8() -> Vec<u8> {
    use ::aws_lc_rs::signature::{ML_DSA_44_SIGNING, PqdsaKeyPair};
    let pair = PqdsaKeyPair::from_seed(&ML_DSA_44_SIGNING, &[9; 32]).expect("затравка TEST");
    pair.to_pkcs8v1().expect("PKCS#8").as_ref().to_vec()
}
