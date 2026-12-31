//! Враждебный пир на той же `rustls`: стенд records/evidence/orvion-x09.11 на коде узла. Ключи TEST.

use aws_lc_rs::encoding::{AsDer, PublicKeyX509Der};
use aws_lc_rs::signature::{
    KeyPair, ML_DSA_44_SIGNING, ML_DSA_65_SIGNING, PqdsaKeyPair, PqdsaSigningAlgorithm,
};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{AlwaysResolvesClientRawPublicKeys, ResolvesClientCert, TicketRequest};
use rustls::crypto::{CryptoProvider, SupportedKxGroup, aws_lc_rs as library};
use rustls::pki_types::{
    CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime,
};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::sign::{CertifiedKey, Signer, SigningKey, SingleCertAndKey};
use rustls::{
    ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName, Error,
    ServerConfig, ServerConnection, SignatureAlgorithm, SignatureScheme, SupportedCipherSuite,
};
use std::sync::Arc;

/// Ключ TEST из открытой затравки: PKCS#8 и открытый ключ в виде TLS.
fn test_key(algorithm: &'static PqdsaSigningAlgorithm, number: u8) -> (Vec<u8>, Vec<u8>) {
    let pair = PqdsaKeyPair::from_seed(algorithm, &[number; 32]).unwrap();
    let public: PublicKeyX509Der<'_> = pair.public_key().as_der().unwrap();
    let private = pair.to_pkcs8v1().unwrap().as_ref().to_vec();
    (private, public.as_ref().to_vec())
}

pub fn private(number: u8) -> Vec<u8> {
    test_key(&ML_DSA_65_SIGNING, number).0
}

pub fn weak(number: u8) -> Vec<u8> {
    test_key(&ML_DSA_44_SIGNING, number).0
}

/// Подписывает своим ключом, а называет `claimed` и схему `scheme`.
#[derive(Debug)]
struct Liar {
    real: Arc<dyn SigningKey>,
    claimed: Vec<u8>,
    scheme: SignatureScheme,
}

#[derive(Debug)]
struct LyingSigner(Box<dyn Signer>, SignatureScheme);

const SCHEMES: [SignatureScheme; 2] = [SignatureScheme::ML_DSA_44, SignatureScheme::ML_DSA_65];

impl SigningKey for Liar {
    fn choose_scheme(&self, _: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        let signer = self.real.choose_scheme(&SCHEMES)?;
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
        self.1
    }
}

/// Принимает любой ключ, любую подпись и обе схемы.
#[derive(Debug)]
struct Anyone {
    is_raw: bool,
}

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

/// Клиент, который ключа не называет.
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

/// Возобновление, билеты и 0-RTT пир предлагает всегда.
#[derive(Clone)]
pub struct Peer {
    key: Arc<CertifiedKey>,
    pub group: &'static dyn SupportedKxGroup,
    pub suite: SupportedCipherSuite,
    pub is_raw: bool,
    pub has_key: bool,
}

impl Peer {
    pub fn honest(number: u8) -> Self {
        let (private, public) = test_key(&ML_DSA_65_SIGNING, number);
        Self::new(public, signer(private))
    }

    /// Подписывает ML-DSA-44, даже если узел её не предлагал. `scheme` — под каким номером.
    pub fn weak(number: u8, scheme: SignatureScheme) -> Self {
        let (private, public) = test_key(&ML_DSA_44_SIGNING, number);
        Self::lying(public, private, scheme)
    }

    /// Называет ключ узла `claimed`, а подписывает другим ключом.
    pub fn liar(claimed: u8, private: Vec<u8>) -> Self {
        let claimed = test_key(&ML_DSA_65_SIGNING, claimed).1;
        Self::lying(claimed, private, SignatureScheme::ML_DSA_65)
    }

    fn lying(claimed: Vec<u8>, private: Vec<u8>, scheme: SignatureScheme) -> Self {
        let liar = Liar {
            real: signer(private),
            claimed: claimed.clone(),
            scheme,
        };
        Self::new(claimed, Arc::new(liar))
    }

    fn new(public: Vec<u8>, signer: Arc<dyn SigningKey>) -> Self {
        let certificate = CertificateDer::from(public);
        Self {
            key: Arc::new(CertifiedKey::new(vec![certificate], signer)),
            group: library::kx_group::X25519MLKEM768,
            suite: library::cipher_suite::TLS13_AES_256_GCM_SHA384,
            is_raw: true,
            has_key: true,
        }
    }

    fn provider(&self) -> Arc<CryptoProvider> {
        Arc::new(CryptoProvider {
            cipher_suites: vec![self.suite],
            kx_groups: vec![self.group],
            ..library::default_provider()
        })
    }

    pub fn client_config(&self) -> Arc<ClientConfig> {
        let resolver: Arc<dyn ResolvesClientCert> = if !self.has_key {
            Arc::new(Nobody)
        } else if self.is_raw {
            Arc::new(AlwaysResolvesClientRawPublicKeys::new(self.key.clone()))
        } else {
            Arc::new(SingleCertAndKey::from(self.key.clone()))
        };
        let anyone = Anyone {
            is_raw: self.is_raw,
        };
        let mut config = ClientConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(anyone))
            .with_client_cert_resolver(resolver);
        config.enable_early_data = true;
        config.send_ticket_request = Some(TicketRequest {
            new_session_count: 2,
            resumption_count: 2,
        });
        Arc::new(config)
    }

    pub fn server_config(&self) -> Arc<ServerConfig> {
        let anyone = Anyone {
            is_raw: self.is_raw,
        };
        let builder = ServerConfig::builder_with_provider(self.provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_client_cert_verifier(Arc::new(anyone));
        let key = self.key.clone();
        let mut config = if self.is_raw {
            builder.with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(key)))
        } else {
            builder.with_cert_resolver(Arc::new(SingleCertAndKey::from(key)))
        };
        config.max_early_data_size = 16_384;
        Arc::new(config)
    }

    /// Конец сеанса. Клиентом пир становится, когда узел — сервер.
    pub fn end(&self, is_client: bool) -> Connection {
        if is_client {
            client(self.client_config())
        } else {
            server(self.server_config())
        }
    }
}

fn signer(private: Vec<u8>) -> Arc<dyn SigningKey> {
    let key = PrivatePkcs8KeyDer::from(private);
    library::sign::any_supported_type(&key.into()).unwrap()
}

pub fn client(config: Arc<ClientConfig>) -> Connection {
    let name = ServerName::try_from("orvion.test").unwrap();
    ClientConnection::new(config, name).unwrap().into()
}

pub fn server(config: Arc<ServerConfig>) -> Connection {
    ServerConnection::new(config).unwrap().into()
}
