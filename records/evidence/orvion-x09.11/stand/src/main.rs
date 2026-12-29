//! Стенд orvion-x09.11: сеанс узлов по профилю ADR 0004 на `rustls`, враждебные пиры и OpenSSL.
//!
//! `session-stand` — всё в памяти. `session-stand ПУТЬ_К_OPENSSL` — ещё и рукопожатия с OpenSSL по TCP этой машины.

mod hostile;
mod openssl;
mod secrets;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{AlwaysResolvesClientRawPublicKeys, Resumption};
use rustls::crypto::{CryptoProvider, aws_lc_rs, verify_tls13_signature_with_raw_key};
use rustls::pki_types::UnixTime;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::sign::{CertifiedKey, SigningKey};
use rustls::{
    ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName,
};
use rustls::{Error, NamedGroup, ServerConfig, ServerConnection, SignatureScheme};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

/// Открытый ключ целиком: SubjectPublicKeyInfo.
pub type Key = Vec<u8>;

/// Намеренные ошибки узла.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bug {
    #[default]
    None,
    /// Подпись рукопожатия не проверяют.
    AnySignature,
    /// Ключ ни с чем не сверяют.
    AnyKey,
    /// Ключ запоминают и место дают до проверки подписи.
    EarlyMemory,
    /// Ключ запоминают при отказе «не ожидаемый».
    OtherMemory,
    /// Отказ «не ожидаемый» отзывает ключ, которого ждали.
    OtherPoisons,
    /// У ключа, который узел уже запомнил, отзыв не проверяют.
    KnownIsTrusted,
    /// У ключа, который узел уже запомнил, подпись не проверяют.
    KnownSkipsSignature,
    /// Клиент возобновляет сеансы и шлёт 0-RTT.
    ClientResumes,
    /// То же, но только с ожидаемым ключом.
    ExpectedResumes,
    /// Сервер выдаёт билеты и берёт 0-RTT.
    ServerResumes,
    /// Сервер берёт 0-RTT, но билетов не выдаёт.
    ServerEarlyData,
    /// Сервер выдаёт билеты пиру, который о них просит.
    ServerTicketsOnRequest,
    /// Профиль после рукопожатия не сверяют.
    AnyProfile,
    /// Клиент без ожидаемого ключа не проверяет ничего.
    FirstContact,
    /// Сервер запоминает ключ неизвестного пира.
    InboundMemory,
}

/// Что узел запомнил о пирах. Список комитета и отзыв — модель реестра.
#[derive(Default, Debug)]
pub struct Memory {
    pub known: BTreeSet<Key>,
    pub places: BTreeSet<Key>,
}

pub struct Node {
    pub signer: Arc<dyn SigningKey>,
    pub members: BTreeSet<Key>,
    /// Меняется на ходу: настройка узла живёт дольше сеанса.
    pub revoked: Arc<Mutex<BTreeSet<Key>>>,
    pub bug: Bug,
    pub memory: Arc<Mutex<Memory>>,
    pub log: Arc<secrets::Log>,
    /// Одна настройка на ожидаемый ключ, на все сеансы: иначе билету негде лежать и запрет не проверить.
    clients: Mutex<BTreeMap<Option<Key>, Arc<ClientConfig>>>,
    server: OnceLock<Arc<ServerConfig>>,
}

pub fn pkcs8(number: u8) -> Vec<u8> {
    use ::aws_lc_rs::signature::{ML_DSA_65_SIGNING, PqdsaKeyPair};
    let pair = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &[number; 32]).expect("затравка TEST");
    pair.to_pkcs8v1().expect("PKCS#8").as_ref().to_vec()
}

pub fn signer(pkcs8: Vec<u8>) -> Arc<dyn SigningKey> {
    let key = PrivatePkcs8KeyDer::from(pkcs8);
    aws_lc_rs::sign::any_supported_type(&key.into()).expect("ключ")
}

pub fn public(signer: &Arc<dyn SigningKey>) -> Key {
    signer
        .public_key()
        .expect("открытый ключ")
        .as_ref()
        .to_vec()
}

pub fn raw(key: Key, signer: Arc<dyn SigningKey>) -> Arc<CertifiedKey> {
    Arc::new(CertifiedKey::new(vec![CertificateDer::from(key)], signer))
}

/// Профиль: одна группа, один шифр.
fn profile() -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384],
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..aws_lc_rs::default_provider()
    }
}

/// Проверяющий ключей ADR 0004. До конца рукопожатия он только отказывает.
#[derive(Debug)]
struct Checker {
    own: Key,
    revoked: Arc<Mutex<BTreeSet<Key>>>,
    /// Ключ, который ждут в исходящем сеансе.
    expected: Option<Key>,
    is_client: bool,
    bug: Bug,
    memory: Arc<Mutex<Memory>>,
}

pub const OWN: &str = "ключ своего узла";
pub const REVOKED: &str = "ключ отозван";
pub const OTHER: &str = "ключ не ожидаемый";
pub const SCHEME: &str = "схема подписи не из профиля";

impl Checker {
    fn is_known(&self, key: &[u8]) -> bool {
        let memory = self.memory.lock().expect("память");
        memory.known.contains(key) || memory.places.contains(key)
    }

    fn is_blind(&self) -> bool {
        self.bug == Bug::FirstContact && self.is_client && self.expected.is_none()
    }

    fn key(&self, key: &CertificateDer<'_>) -> Result<(), Error> {
        let key = key.as_ref();
        if self.is_blind() {
            return Ok(());
        }
        if self.bug == Bug::EarlyMemory {
            let mut memory = self.memory.lock().expect("память");
            memory.known.insert(key.to_vec());
            memory.places.insert(key.to_vec());
        }
        let refuse = |why: &str| Err(Error::General(why.into()));
        if self.bug == Bug::AnyKey {
            return Ok(());
        }
        if key == self.own {
            return refuse(OWN);
        }
        let is_trusted = self.bug == Bug::KnownIsTrusted && self.is_known(key);
        if !is_trusted && self.revoked.lock().expect("отзыв").contains(key) {
            return refuse(REVOKED);
        }
        if self
            .expected
            .as_ref()
            .is_some_and(|expected| expected != key)
        {
            if self.bug == Bug::OtherMemory {
                let mut memory = self.memory.lock().expect("память");
                memory.known.insert(key.to_vec());
            }
            if self.bug == Bug::OtherPoisons {
                let mut revoked = self.revoked.lock().expect("отзыв");
                revoked.extend(self.expected.clone());
            }
            return refuse(OTHER);
        }
        Ok(())
    }

    fn signature(
        &self,
        message: &[u8],
        key: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        let is_trusted = self.bug == Bug::KnownSkipsSignature && self.is_known(key.as_ref());
        if self.bug == Bug::AnySignature || self.is_blind() || is_trusted {
            return Ok(HandshakeSignatureValid::assertion());
        }
        if signature.scheme != SignatureScheme::ML_DSA_65 {
            return Err(Error::General(SCHEME.into()));
        }
        let algorithms = aws_lc_rs::default_provider().signature_verification_algorithms;
        let key = SubjectPublicKeyInfoDer::from(key.as_ref());
        verify_tls13_signature_with_raw_key(message, &key, signature, &algorithms)
    }
}

/// Так выглядит память узла без следов.
pub const NOTHING: &str = "ключи [], места []";

const NO_TLS12: &str = "TLS 1.2 запрещён";

impl ServerCertVerifier for Checker {
    fn verify_server_cert(
        &self,
        key: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        self.key(key).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General(NO_TLS12.into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        key: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.signature(message, key, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ML_DSA_65]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

impl ClientCertVerifier for Checker {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        key: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        self.key(key).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General(NO_TLS12.into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        key: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.signature(message, key, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ML_DSA_65]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

impl Node {
    pub fn new(number: u8) -> Self {
        Self {
            signer: signer(pkcs8(number)),
            members: BTreeSet::new(),
            revoked: Arc::default(),
            bug: Bug::None,
            memory: Arc::default(),
            log: Arc::default(),
            clients: Mutex::default(),
            server: OnceLock::new(),
        }
    }

    pub fn key(&self) -> Key {
        public(&self.signer)
    }

    /// Что узел помнит о пирах.
    pub fn traces(&self) -> String {
        let memory = self.memory.lock().expect("память");
        // Ключ называют последними байтами: начало у всех одно, это заголовок.
        let ends = |keys: &BTreeSet<Key>| {
            let end = |key: &Key| {
                key[key.len() - 8..]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect()
            };
            keys.iter().map(end).collect::<Vec<String>>().join(" ")
        };
        format!(
            "ключи [{}], места [{}]",
            ends(&memory.known),
            ends(&memory.places)
        )
    }

    fn checker(&self, is_client: bool, expected: Option<Key>) -> Arc<Checker> {
        Arc::new(Checker {
            own: self.key(),
            revoked: self.revoked.clone(),
            expected,
            is_client,
            bug: self.bug,
            memory: self.memory.clone(),
        })
    }

    pub fn client(&self, expected: Option<Key>) -> ClientConnection {
        ClientConnection::new(self.client_config(expected), name()).expect("клиент")
    }

    pub fn server(&self) -> ServerConnection {
        ServerConnection::new(self.server_config()).expect("сервер")
    }

    pub fn client_config(&self, expected: Option<Key>) -> Arc<ClientConfig> {
        let mut clients = self.clients.lock().expect("настройки");
        let config = clients
            .entry(expected.clone())
            .or_insert_with(|| Arc::new(self.new_client_config(expected)));
        config.clone()
    }

    pub fn server_config(&self) -> Arc<ServerConfig> {
        let config = self
            .server
            .get_or_init(|| Arc::new(self.new_server_config()));
        config.clone()
    }

    fn new_client_config(&self, expected: Option<Key>) -> ClientConfig {
        let has_expected = expected.is_some();
        let own = raw(self.key(), self.signer.clone());
        let mut config = ClientConfig::builder_with_provider(Arc::new(profile()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("профиль")
            .dangerous()
            .with_custom_certificate_verifier(self.checker(true, expected))
            .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(own)));
        let resumes =
            self.bug == Bug::ClientResumes || self.bug == Bug::ExpectedResumes && has_expected;
        if !resumes {
            config.resumption = Resumption::disabled();
        }
        config.enable_early_data = resumes;
        config.enable_sni = false;
        config.key_log = self.log.clone();
        config.enable_secret_extraction = true;
        config
    }

    fn new_server_config(&self) -> ServerConfig {
        let own = raw(self.key(), self.signer.clone());
        let mut config = ServerConfig::builder_with_provider(Arc::new(profile()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("профиль")
            .with_client_cert_verifier(self.checker(false, None))
            .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(own)));
        if self.bug != Bug::ServerResumes {
            config.send_tls13_tickets = 0;
            config.max_tls13_tickets = 0;
        }
        if self.bug == Bug::ServerTicketsOnRequest {
            config.max_tls13_tickets = 4;
        }
        config.max_early_data_size = match self.bug {
            Bug::ServerResumes | Bug::ServerEarlyData => 16_384,
            _ => 0,
        };
        config.key_log = self.log.clone();
        config.enable_secret_extraction = true;
        config
    }

    /// После рукопожатия: сверить профиль и только теперь запомнить ключ или дать место.
    pub fn accept(&self, connection: &Connection, expected: Option<&Key>) -> Result<Key, String> {
        let version = connection.protocol_version();
        let suite = connection
            .negotiated_cipher_suite()
            .map(|suite| suite.suite());
        let group = connection
            .negotiated_key_exchange_group()
            .map(|group| group.name());
        let is_profile = version == Some(rustls::ProtocolVersion::TLSv1_3)
            && suite == Some(rustls::CipherSuite::TLS13_AES_256_GCM_SHA384)
            && group == Some(NamedGroup::X25519MLKEM768);
        if !is_profile && self.bug != Bug::AnyProfile {
            return Err(format!("не профиль: {version:?} {suite:?} {group:?}"));
        }
        let keys = connection.peer_certificates().ok_or("пир без ключа")?;
        let key = keys[0].as_ref().to_vec();
        let mut memory = self.memory.lock().expect("память");
        match connection {
            Connection::Client(_) if expected.is_none() => {
                memory.known.insert(key.clone());
            }
            Connection::Server(_) if self.members.contains(&key) => {
                memory.places.insert(key.clone());
            }
            Connection::Server(_) if self.bug == Bug::InboundMemory => {
                memory.known.insert(key.clone());
            }
            _ => {}
        }
        Ok(key)
    }
}

pub fn name() -> ServerName<'static> {
    ServerName::try_from("orvion.test").expect("имя")
}

/// Перенести байты между двумя концами, пока есть что нести. Ошибка — у того, кто её увидел первым.
pub fn pump(client: &mut Connection, server: &mut Connection) -> Result<(), (bool, Error)> {
    let mut failed = None;
    loop {
        let mut moved = false;
        for is_client in [true, false] {
            let (from, to) = if is_client {
                (&mut *client, &mut *server)
            } else {
                (&mut *server, &mut *client)
            };
            let mut bytes = Vec::new();
            while from.wants_write() {
                from.write_tls(&mut bytes).expect("буфер");
            }
            let mut rest = &bytes[..];
            while !rest.is_empty() {
                moved = true;
                to.read_tls(&mut rest).expect("буфер");
                if let Err(error) = to.process_new_packets() {
                    failed.get_or_insert((!is_client, error));
                    break;
                }
            }
        }
        if !moved {
            return failed.map_or(Ok(()), Err);
        }
    }
}

fn main() {
    let openssl = std::env::args().nth(1);
    let mut wrong = hostile::table(Bug::None);
    for bug in [
        Bug::AnySignature,
        Bug::AnyKey,
        Bug::EarlyMemory,
        Bug::OtherMemory,
        Bug::OtherPoisons,
        Bug::KnownIsTrusted,
        Bug::KnownSkipsSignature,
        Bug::ClientResumes,
        Bug::ExpectedResumes,
        Bug::ServerResumes,
        Bug::ServerEarlyData,
        Bug::ServerTicketsOnRequest,
        Bug::AnyProfile,
        Bug::FirstContact,
        Bug::InboundMemory,
    ] {
        let caught = hostile::quiet(|| hostile::table(bug));
        println!(
            "{}: намеренная ошибка {bug:?}, расхождений {caught}",
            if caught > 0 {
                "совпало"
            } else {
                "РАСХОЖДЕНИЕ"
            }
        );
        wrong += usize::from(caught == 0);
    }
    wrong += secrets::check();
    match &openssl {
        Some(path) => wrong += openssl::check(path),
        None => println!("НЕПОЛНАЯ ПРОВЕРКА: путь к OpenSSL не дали"),
    }
    println!(
        "{}",
        match (wrong, &openssl) {
            (0, Some(_)) => "ВСЁ СОВПАЛО",
            (0, None) => "ПРОВЕРЕНО НЕ ВСЁ: без OpenSSL",
            _ => "ЕСТЬ РАСХОЖДЕНИЯ",
        }
    );
    std::process::exit(match (wrong, &openssl) {
        (0, Some(_)) => 0,
        (0, None) => 2,
        _ => 1,
    });
}
