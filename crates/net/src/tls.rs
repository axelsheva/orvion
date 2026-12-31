//! Профиль TLS и проверяющий ключей: docs/adr/0004-crypto-session.md#profile, docs/adr/0004-crypto-session.md#verifier.

use crate::{Closed, KeyRefusal};
use aws_lc_rs::encoding::{AsDer, PublicKeyX509Der};
use aws_lc_rs::signature::{KeyPair, ML_DSA_65_SIGNING, PqdsaKeyPair};
use format::record::PublicKey;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{AlwaysResolvesClientRawPublicKeys, Resumption};
use rustls::crypto::{
    CryptoProvider, WebPkiSupportedAlgorithms, aws_lc_rs as library,
    verify_tls13_signature_with_raw_key,
};
use rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer,
    UnixTime,
};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::sign::CertifiedKey;
use rustls::{
    CipherSuite, ClientConfig, ClientConnection, Connection, DigitallySignedStruct,
    DistinguishedName, Error, NamedGroup, OtherError, PeerIncompatible, ProtocolVersion,
    ServerConfig, ServerConnection, SignatureScheme,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// Ключ в виде TLS, SubjectPublicKeyInfo: заголовок алгоритма и сам ключ.
type Spki = Vec<u8>;
type Revoked = Arc<RwLock<BTreeSet<Spki>>>;

/// Заголовок ключа ML-DSA-65: RFC 9881, id-ml-dsa-65.
const HEAD: [u8; 22] = [
    0x30, 0x82, 0x07, 0xb2, 0x30, 0x0b, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03,
    0x12, 0x03, 0x82, 0x07, 0xa1, 0x00,
];

fn spki(key: &PublicKey) -> Spki {
    [&HEAD[..], &key[..]].concat()
}

fn raw(spki: &[u8]) -> Option<PublicKey> {
    let key = spki.strip_prefix(&HEAD)?;
    key.to_vec().into_boxed_slice().try_into().ok()
}

/// Одна группа и один шифр.
fn provider() -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![library::cipher_suite::TLS13_AES_256_GCM_SHA384],
        kx_groups: vec![library::kx_group::X25519MLKEM768],
        ..library::default_provider()
    }
}

/// Какой `protection_v` на самом деле у сеанса после рукопожатия.
pub fn protection(tls: &Connection) -> Option<u16> {
    let version = tls.protocol_version();
    let suite = tls.negotiated_cipher_suite().map(|suite| suite.suite());
    let group = tls
        .negotiated_key_exchange_group()
        .map(|group| group.name());
    let is_first = version == Some(ProtocolVersion::TLSv1_3)
        && suite == Some(CipherSuite::TLS13_AES_256_GCM_SHA384)
        && group == Some(NamedGroup::X25519MLKEM768);
    is_first.then_some(1)
}

/// Ключ пира. До конца рукопожатия он не доказан, и спрашивать его нельзя.
pub fn peer(tls: &Connection) -> Result<PublicKey, Closed> {
    tls.peer_certificates()
        .and_then(|keys| raw(keys.first()?))
        .ok_or(Closed::Tls(Error::NoCertificatesPresented))
}

/// Свой ключ и настройки, которые живут дольше сеанса: одна у сервера, по одной у клиента на ожидаемый ключ.
pub struct Own {
    key: PublicKey,
    certified: Arc<CertifiedKey>,
    provider: Arc<CryptoProvider>,
    revoked: Revoked,
    server: Arc<ServerConfig>,
    clients: Mutex<BTreeMap<Option<Spki>, Arc<ClientConfig>>>,
}

impl Own {
    pub fn new(pkcs8: &[u8]) -> Option<Self> {
        let pair = PqdsaKeyPair::from_pkcs8(&ML_DSA_65_SIGNING, pkcs8).ok()?;
        let der: PublicKeyX509Der<'_> = pair.public_key().as_der().ok()?;
        let key = raw(der.as_ref())?;
        let private = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(pkcs8));
        let signer = library::sign::any_supported_type(&private).ok()?;
        let certificate = CertificateDer::from(spki(&key));
        let certified = Arc::new(CertifiedKey::new(vec![certificate], signer));
        let provider = Arc::new(provider());
        let revoked = Revoked::default();
        let checker = Checker {
            own: spki(&key),
            expected: None,
            revoked: revoked.clone(),
            algorithms: provider.signature_verification_algorithms,
        };
        let mut server = ServerConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .ok()?
            .with_client_cert_verifier(Arc::new(checker))
            .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(
                certified.clone(),
            )));
        // Ни билетов, ни 0-RTT: каждый сеанс — полное рукопожатие.
        server.send_tls13_tickets = 0;
        server.max_tls13_tickets = 0;
        server.max_early_data_size = 0;
        Some(Self {
            key,
            certified,
            provider,
            revoked,
            server: Arc::new(server),
            clients: Mutex::default(),
        })
    }

    pub fn key(&self) -> PublicKey {
        self.key.clone()
    }

    pub fn revoke(&self, key: &PublicKey) {
        let mut revoked = self.revoked.write().unwrap_or_else(PoisonError::into_inner);
        revoked.insert(spki(key));
    }

    pub fn is_revoked(&self, key: &PublicKey) -> bool {
        let revoked = self.revoked.read().unwrap_or_else(PoisonError::into_inner);
        revoked.contains(&spki(key))
    }

    #[cfg(test)]
    pub fn settings(&self) -> String {
        let clients = self.clients.lock().unwrap();
        format!(
            "клиентов {}, ранние данные {}, билетов {} и {}, ранних байтов {}",
            clients.len(),
            clients.values().filter(|c| c.enable_early_data).count(),
            self.server.send_tls13_tickets,
            self.server.max_tls13_tickets,
            self.server.max_early_data_size,
        )
    }

    pub fn server(&self) -> Result<Connection, Closed> {
        let server = ServerConnection::new(self.server.clone()).map_err(Closed::Tls)?;
        Ok(server.into())
    }

    pub fn client(&self, expected: Option<&PublicKey>) -> Result<Connection, Closed> {
        let expected = expected.map(spki);
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        let config = match clients.get(&expected) {
            Some(config) => config.clone(),
            None => {
                let config = Arc::new(self.client_config(expected.clone())?);
                clients.insert(expected, config.clone());
                config
            }
        };
        drop(clients);
        // Имя нужно только библиотеке: в сеть оно не идёт, узел проверяет ключ.
        let name = ServerName::try_from("orvion.invalid").expect("верное имя");
        let client = ClientConnection::new(config, name).map_err(Closed::Tls)?;
        Ok(client.into())
    }

    fn client_config(&self, expected: Option<Spki>) -> Result<ClientConfig, Closed> {
        let checker = Checker {
            own: spki(&self.key),
            expected,
            revoked: self.revoked.clone(),
            algorithms: self.provider.signature_verification_algorithms,
        };
        let mut config = ClientConfig::builder_with_provider(self.provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(Closed::Tls)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(checker))
            .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(
                self.certified.clone(),
            )));
        config.resumption = Resumption::disabled();
        config.enable_early_data = false;
        config.enable_sni = false;
        Ok(config)
    }
}

/// Только отказывает. Запомнить ключ здесь нельзя: подпись проверяют после него.
#[derive(Debug)]
struct Checker {
    own: Spki,
    /// Ключ, которого ждут в исходящем сеансе.
    expected: Option<Spki>,
    revoked: Revoked,
    algorithms: WebPkiSupportedAlgorithms,
}

impl Checker {
    fn key(&self, key: &[u8]) -> Result<(), Error> {
        let revoked = self.revoked.read().unwrap_or_else(PoisonError::into_inner);
        let why = if key == self.own {
            KeyRefusal::Own
        } else if revoked.contains(key) {
            KeyRefusal::Revoked
        } else if self.expected.as_ref().is_some_and(|own| own != key) {
            KeyRefusal::Other
        } else {
            return Ok(());
        };
        Err(Error::Other(OtherError(Arc::new(why))))
    }

    fn signature(
        &self,
        message: &[u8],
        key: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        if signature.scheme != SignatureScheme::ML_DSA_65 {
            return Err(PeerIncompatible::NoSignatureSchemesInCommon.into());
        }
        let key = SubjectPublicKeyInfoDer::from(key.as_ref());
        verify_tls13_signature_with_raw_key(message, &key, signature, &self.algorithms)
    }
}

fn no_tls12() -> Result<HandshakeSignatureValid, Error> {
    Err(PeerIncompatible::Tls12NotOffered.into())
}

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
        no_tls12()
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
        no_tls12()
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
