//! Сторона кошелька: ключи, выходы, шифртексты и настоящее доказательство. Все входы — от seed.
use crate::node::{Committee, Kind, Op, Raw};
use fips205::slh_dsa_shake_128f as slh;
use fips205::traits::{KeyGen, SerDes, Signer};
use krypton_crypto::field::{Digest, digest_from_bytes, digest_from_uniform, digest_to_bytes};
use krypton_crypto::rescue::{SpendKeys, lock_owner_of, note_commitment};
use krypton_crypto::{aead, hash, kem};
use krypton_zk::layout::DEPTH;
use krypton_zk::{InputWitness, OutputWitness, SpendWitness, ZkError, prove};
use rand_core::{CryptoRng, RngCore};
use std::rc::Rc;

/// Воспроизводимый поток байтов. Для настоящих ключей он не годится.
pub struct Rng(pub u64, pub u64);

impl RngCore for Rng {
    fn next_u32(&mut self) -> u32 {
        self.next_u64() as u32
    }
    fn next_u64(&mut self) -> u64 {
        u64::from_le_bytes(self.array())
    }
    fn fill_bytes(&mut self, out: &mut [u8]) {
        hash::shake(
            "orvion-6yc.2/seed",
            &[self.0.to_le_bytes(), self.1.to_le_bytes()].concat(),
            out,
        );
        self.1 += 1;
    }
    fn try_fill_bytes(&mut self, out: &mut [u8]) -> Result<(), rand_core::Error> {
        self.fill_bytes(out);
        Ok(())
    }
}
impl CryptoRng for Rng {}

impl Rng {
    pub fn array<const N: usize>(&mut self) -> [u8; N] {
        let mut b = [0; N];
        self.fill_bytes(&mut b);
        b
    }
    pub fn next(&mut self, below: usize) -> usize {
        (self.next_u64() % below as u64) as usize
    }
    pub fn digest(&mut self) -> Digest {
        digest_from_uniform(&self.array())
    }
}

pub struct Key {
    pub spend: SpendKeys,
    pub kem: kem::SecretKey,
}

impl Key {
    pub fn new(rng: &mut Rng) -> Rc<Self> {
        let sk = rng.digest();
        Self::with(sk, rng)
    }
    pub fn with(sk: Digest, rng: &mut Rng) -> Rc<Self> {
        Rc::new(Self {
            spend: SpendKeys::from_sk(sk),
            kem: kem::SecretKey::from_seed(&rng.array()),
        })
    }
    /// Получатель читает шифртекст и сверяет обязательство.
    pub fn read(self: &Rc<Self>, op: &Op, i: usize) -> Option<Note> {
        let (head, body) = op.ciphertexts[i].split_at(kem::CIPHERTEXT_LEN);
        let plain = aead::open(
            &*self.kem.decapsulate(head).ok()?,
            &[0; 24],
            &op.commitments[i],
            body,
        )
        .ok()?;
        let value = u64::from_le_bytes(plain[..8].try_into().unwrap());
        let note = Note {
            key: self.clone(),
            value,
            rcm: digest_from_bytes(plain[8..40].try_into().unwrap()).ok()?,
            lock: false,
        };
        (digest_to_bytes(&note.commitment()) == op.commitments[i]).then_some(note)
    }
}

#[derive(Clone)]
pub struct Note {
    pub key: Rc<Key>,
    pub value: u64,
    pub rcm: Digest,
    pub lock: bool,
}

impl Note {
    pub fn owner(&self) -> Digest {
        let k = &self.key.spend;
        if self.lock {
            lock_owner_of(&k.ak, &k.nk)
        } else {
            k.owner
        }
    }
    pub fn commitment(&self) -> Digest {
        note_commitment(&self.owner(), self.value, &self.rcm)
    }
}

/// Открытое право с подписью.
pub struct Right {
    pub public: Raw,
    secret: slh::PrivateKey,
}

impl Right {
    pub fn new(rng: &mut Rng) -> Self {
        let (public, secret) =
            slh::KG::keygen_with_seeds::<{ slh::N }>(&rng.array(), &rng.array(), &rng.array());
        Self {
            public: public.into_bytes(),
            secret,
        }
    }
    pub fn sign(&self, link: &Raw) -> Vec<u8> {
        self.secret.try_sign(link, b"", false).unwrap().to_vec()
    }
}

pub struct Plan<'a> {
    pub kind: Kind,
    /// Настоящие входы, остальные — пустые.
    pub inputs: Vec<&'a Note>,
    pub outputs: Vec<(&'a Rc<Key>, u64)>,
    pub commission: u64,
    pub deposit: u64,
    pub withdrawal: u64,
    pub signer: Option<&'a Right>,
    /// Правка закрытых значений до сборки операции.
    pub witness: &'a dyn Fn(&mut SpendWitness),
    /// Правка открытых полей до подсчёта `sighash`: доказательство остаётся верным для них.
    pub fields: &'a dyn Fn(&mut Op),
    pub genesis: Option<Raw>,
}

impl Default for Plan<'_> {
    fn default() -> Self {
        Self {
            kind: Kind::Transfer,
            inputs: vec![],
            outputs: vec![],
            commission: 10,
            deposit: 0,
            withdrawal: 0,
            signer: None,
            witness: &|_| (),
            fields: &|_| (),
            genesis: None,
        }
    }
}

/// Собирает операцию над поддеревом `t` и доказывает её. Возвращает и выходы.
pub fn build(rng: &mut Rng, c: &Committee, t: u8, plan: Plan) -> Result<(Op, Vec<Note>), ZkError> {
    let s = &c.state.subtrees[&t];
    let (height, root) = *s.roots.back().unwrap();
    let inputs = [0, 1].map(|i| match plan.inputs.get(i) {
        Some(n) => {
            let pos = s
                .tree
                .find(&n.commitment())
                .expect("вход лежит в этом поддереве");
            InputWitness {
                sk: n.key.spend.sk,
                value: n.value,
                rcm: n.rcm,
                pos,
                path: s.tree.path(pos),
                dummy: false,
                lock: n.lock,
            }
        }
        None => InputWitness {
            sk: rng.digest(),
            value: 0,
            rcm: rng.digest(),
            pos: rng.next_u64() >> (64 - DEPTH),
            path: (0..DEPTH).map(|_| rng.digest()).collect(),
            dummy: true,
            lock: false,
        },
    });
    let notes = [0, 1].map(|i| match plan.outputs.get(i) {
        Some((key, value)) => Note {
            key: Rc::clone(key),
            value: *value,
            rcm: rng.digest(),
            lock: false,
        },
        None => Note {
            key: Key::new(rng),
            value: 0,
            rcm: rng.digest(),
            lock: false,
        },
    });
    let outputs = notes.each_ref().map(|n| OutputWitness {
        owner: n.owner(),
        value: n.value,
        rcm: n.rcm,
    });
    let mut w = SpendWitness {
        inputs,
        outputs,
        root: digest_from_bytes(&root).unwrap(),
        fee: 0,
        mint: 0,
        sighash: [krypton_crypto::Felt::new(0); 4],
        asset: None,
    };
    (plan.witness)(&mut w);
    let public = w.public();
    let commitments = public.output_cms.each_ref().map(digest_to_bytes);
    let ciphertexts = [0, 1].map(|i| {
        let mut plain = [0; 8 + 32 + 128];
        plain[..8].copy_from_slice(&w.outputs[i].value.to_le_bytes());
        plain[8..40].copy_from_slice(&digest_to_bytes(&w.outputs[i].rcm));
        let (mut out, key) = kem::encapsulate_with_rng(notes[i].key.kem.public(), rng).unwrap();
        out.extend(aead::seal(&key, &[0; 24], &commitments[i], &plain));
        out
    });
    let mut op = Op {
        kind: plan.kind,
        version: s.version,
        tree: t,
        root,
        height,
        nullifiers: public.nullifiers.each_ref().map(digest_to_bytes),
        commitments,
        ciphertexts,
        commission: plan.commission,
        deposit: plan.deposit,
        withdrawal: plan.withdrawal,
        deadline: 1_000,
        lock_owner: public.lock_owner.as_ref().map(digest_to_bytes),
        asset: public.asset,
        proof: vec![],
    };
    (plan.fields)(&mut op);
    let link = op.link(&plan.genesis.unwrap_or(c.genesis));
    (w.fee, w.mint, w.sighash) = (op.fee(), op.deposit, digest_from_uniform(&link));
    op.proof = prove(&w)?.1;
    if let (Kind::Deposit { signature, .. }, Some(right)) = (&mut op.kind, plan.signer) {
        *signature = right.sign(&link);
    }
    Ok((op, notes.to_vec()))
}
