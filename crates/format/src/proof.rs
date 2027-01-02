//! Хеши, подписанные байты и проверки, которым хватает самих записей.
//! Назначения: docs/d2/format.md#purposes, проверки: docs/d2/format.md#proofs.

use crate::block::{
    Body, Header, Quorum, RecordPath, RoundCertificate, RoundVote, Source, VoteKind, VoteMessage,
};
use crate::hash;
use crate::moves::SnapshotHead;
use crate::net::{CheckpointProof, Class};
use crate::record::{
    Algorithm, Content, Funds, Hash, Intent, OpId, Permit, Position, Positive, PublicKey, Record,
    RequestKey, Right, Signature, Version,
};
use crate::registry::Committee;
use crate::root::{Key, KeyProof, OtherLeaf, ProofHead, Roots, Row, Tail, Value};
use crate::votes::Stop;
use crate::wire::{List, Refusal, Valid, Wire, read_foreign, write};
use aws_lc_rs::digest::{Context, SHA256};
use aws_lc_rs::error::Unspecified;
use aws_lc_rs::signature::{
    KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, ParsedPublicKey, PqdsaKeyPair, PqdsaVerifier,
};
use types::Label;

const EMPTY: Hash = [0; 32];

/// Назначение подписи — первый байт подписанных байтов и седьмой байт `ctx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Proposal = 0x80,
    Prevote = 0x81,
    Precommit = 0x82,
    Ready = 0x83,
    /// Действие клиента.
    Action = 0x84,
    /// Обращение клиента.
    Appeal = 0x85,
    Address = 0x86,
    /// Ответ источника точки.
    Source = 0x87,
    /// Чтение среза.
    Slice = 0x88,
    /// Снимок сверен.
    Checked = 0x89,
    /// Готовность к переносу.
    Moving = 0x8a,
    /// Копия проверена.
    Copy = 0x8b,
}

/// Поле `ctx` подписи ML-DSA.
pub fn context(purpose: Purpose) -> [u8; 8] {
    let mut out = *b"ORVION\0\x01";
    out[6] = purpose as u8;
    out
}

/// Верна ли подпись ML-DSA-65 под `message`. Чьё это право, говорит [`right`].
pub fn signed(purpose: Purpose, key: &PublicKey, message: &[u8], signature: &Signature) -> bool {
    let check = || {
        let key = ParsedPublicKey::new(&ML_DSA_65, &key[..]).ok()?;
        let verifier = PqdsaVerifier::new(&key).ok()?;
        let context = context(purpose);
        verifier
            .verify_with_context(message, &context, &signature[..])
            .ok()
    };
    check().is_some()
}

/// Подпись клиента ключом из затравки. Кто хранит затравку, решает вызывающий.
pub fn permit(purpose: Purpose, seed: &[u8; 32], message: &[u8]) -> Result<Permit, Unspecified> {
    let pair = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, seed).map_err(|_| Unspecified)?;
    let mut signature = Box::new([0; 3_309]);
    pair.sign_with_context(message, &context(purpose), &mut signature[..])?;
    let key = pair.public_key().as_ref().try_into();
    Ok(Permit {
        algorithm: Algorithm,
        key: Box::new(key.map_err(|_| Unspecified)?),
        signature,
    })
}

pub fn right(key: &PublicKey) -> Right {
    let mut bytes = write(&Algorithm);
    key.put(&mut bytes);
    hash(0x02, &bytes)
}

pub fn op_id(genesis_id: &Hash, intent: &Intent) -> OpId {
    let mut bytes = genesis_id.to_vec();
    intent.put(&mut bytes);
    OpId {
        position: Position {
            code: Funds,
            right: intent.source,
        },
        link: hash(0x03, &bytes),
    }
}

/// Подписанные байты действия.
pub fn action(genesis_id: &Hash, intent: &Intent) -> Vec<u8> {
    let mut bytes = vec![Purpose::Action as u8];
    Algorithm.put(&mut bytes);
    genesis_id.put(&mut bytes);
    intent.put(&mut bytes);
    bytes
}

/// Подписанные байты обращения.
pub fn appeal(genesis_id: &Hash, request: &RequestKey, op_id: &OpId, expiry: Positive) -> Vec<u8> {
    let mut bytes = vec![Purpose::Appeal as u8];
    Algorithm.put(&mut bytes);
    genesis_id.put(&mut bytes);
    request.put(&mut bytes);
    op_id.put(&mut bytes);
    expiry.put(&mut bytes);
    bytes
}

impl Quorum {
    /// Что подписал каждый участник набора.
    pub fn message(&self) -> VoteMessage {
        VoteMessage {
            kind: self.kind,
            algorithm: self.algorithm,
            place: self.place.clone(),
            round: self.round,
            target: Some(self.block),
        }
    }
}

impl RoundCertificate {
    /// Что подписал участник `vote`.
    pub fn message(&self, vote: &RoundVote) -> VoteMessage {
        VoteMessage {
            kind: vote.kind,
            algorithm: self.algorithm,
            place: self.place.clone(),
            round: self.round,
            target: vote.target,
        }
    }
}

/// Шаг 3 проверки docs/d2/format.md#confirm: каждая подпись верна, вес подписавших больше 2/3 состава.
/// Тот ли это блок и тот ли состав, решает вызывающий.
pub fn quorum(members: &Committee, certificate: &Quorum) -> bool {
    let members = members.as_slice();
    let signatures = certificate.signatures.as_slice();
    let signers: Option<Vec<_>> = signatures
        .iter()
        .map(|signed| members.get(signed.index.get() as usize))
        .collect();
    let Some(signers) = signers else {
        return false;
    };
    let weight: u64 = signers.iter().map(|signer| signer.weight.get()).sum();
    let all: u64 = members.iter().map(|member| member.weight.get()).sum();
    let purpose = match certificate.kind {
        VoteKind::Prevote => Purpose::Prevote,
        VoteKind::Precommit => Purpose::Precommit,
    };
    let message = write(&certificate.message());
    weight * 3 > all * 2
        && signers.iter().zip(signatures).all(|(signer, signed_by)| {
            signed(purpose, &signer.vote_key, &message, &signed_by.signature)
        })
}

pub fn block_id(header: &Header) -> Hash {
    hash(0x30, &write(header))
}

pub fn body_hash(body: &Body) -> Hash {
    hash(0x31, &write(body))
}

pub fn stop_id(stop: &Stop) -> Hash {
    hash(0x42, &write(stop))
}

pub fn snapshot_hash(head: &Valid<SnapshotHead>) -> Hash {
    hash(0x23, &write(head))
}

/// Как [`hash`], но данные лежат в нескольких кусках: их не склеивают в новый буфер.
pub(crate) fn hash_of(purpose: u8, pieces: &[&[u8]]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    context.update(&[purpose]);
    for piece in pieces {
        context.update(piece);
    }
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

/// Хеш части снимка: номер с нуля и её байты.
pub fn part_hash(number: u32, data: &[u8]) -> Hash {
    hash_of(0x24, &[&number.to_be_bytes(), data])
}

pub fn committee_root(roots: &Roots) -> Hash {
    hash(0x14, &write(roots))
}

fn pair(purpose: u8, left: &Hash, right: &Hash) -> Hash {
    hash(purpose, &[*left, *right].concat())
}

pub fn record_leaf(record: &Record) -> Hash {
    hash(0x20, &write(record))
}

/// Сколько листов слева: наибольшая степень двойки меньше `count`. Листов не меньше двух.
fn left_leaves(count: usize) -> usize {
    count.next_power_of_two() / 2
}

/// Корень дерева записей по хешам листов.
pub fn record_root(leaves: &[Hash]) -> Hash {
    match leaves {
        [] => EMPTY,
        [leaf] => *leaf,
        _ => {
            let (left, right) = leaves.split_at(left_leaves(leaves.len()));
            pair(0x21, &record_root(left), &record_root(right))
        }
    }
}

pub fn journal_hash(before: &Hash, count: u32, record_root: &Hash) -> Hash {
    let mut bytes = before.to_vec();
    bytes.extend_from_slice(&count.to_be_bytes());
    bytes.extend_from_slice(record_root);
    hash(0x22, &bytes)
}

/// Корень дерева из `count` листов, если `leaf` стоит на месте `place`. Соседей обязано быть ровно столько, сколько нужно.
pub(crate) fn climb(leaf: Hash, place: usize, count: usize, siblings: &[Hash]) -> Option<Hash> {
    match siblings {
        [] => (count == 1).then_some(leaf),
        _ if count == 1 => None,
        [near, rest @ ..] => {
            let left = left_leaves(count);
            Some(if place < left {
                pair(0x21, &climb(leaf, place, left, rest)?, near)
            } else {
                pair(0x21, near, &climb(leaf, place - left, count - left, rest)?)
            })
        }
    }
}

/// Первый неверный шаг проверки: docs/d2/format.md#confirm. Шаг 3, подписи и вес, здесь не проверяют.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFault {
    /// Другая сеть.
    Network = 1,
    /// Сертификат другого блока или места.
    Certificate = 2,
    Place = 4,
    /// Соседей больше или меньше, чем нужно.
    Siblings = 5,
    Journal = 6,
    /// Запись другого комитета или не та, о которой спрашивали.
    Record = 7,
}

/// Чему верит спрашивающий. Из самого подтверждения этого не берут.
#[derive(Clone, Debug)]
pub struct Trusted {
    pub genesis_id: Hash,
    pub chain_id: Label,
    pub committee: Label,
}

/// Проверить путь от заголовка до записи. `wanted` говорит, та ли это запись, о которой спрашивали.
/// Успех ничего не говорит о подписях сертификата.
pub fn check_path(
    source: &Valid<Source>,
    path: &RecordPath,
    trusted: &Trusted,
    wanted: impl FnOnce(&Content) -> bool,
) -> Result<(), PathFault> {
    let need = |holds: bool, fault| if holds { Ok(()) } else { Err(fault) };
    let (header, certificate) = (&source.header, &source.certificate);
    let place = &header.place;
    need(
        place.genesis_id == trusted.genesis_id && place.chain_id == trusted.chain_id,
        PathFault::Network,
    )?;
    need(
        certificate.block == block_id(header) && certificate.place == *place,
        PathFault::Certificate,
    )?;
    let count = header.records.get();
    need(path.place.get() < count, PathFault::Place)?;
    let root = climb(
        record_leaf(&path.record),
        path.place.get() as usize,
        count as usize,
        path.siblings.as_slice(),
    )
    .ok_or(PathFault::Siblings)?;
    need(
        journal_hash(&path.before, count as u32, &root) == header.journal,
        PathFault::Journal,
    )?;
    need(
        path.record.owner == place.committee
            && place.committee == trusted.committee
            && wanted(&path.record.content),
        PathFault::Record,
    )
}

/// Контрольная точка из байтов: docs/d3/a08-consensus.md#point-version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PointBytes {
    Known(Box<Valid<CheckpointProof>>),
    /// Чужая версия или алгоритм стоит в заголовке или в записи точки, и путь записи сошёлся с заголовком.
    /// Второе — ID блока по байтам как есть. Поля версии в первом уже не те, что в байтах.
    Newer(Box<Valid<CheckpointProof>>, Hash),
    /// Чужое значение только вокруг них: пир мог его подставить, ID точки его не закрывает.
    Wrapper,
}

pub fn read_point(bytes: &[u8]) -> Result<PointBytes, Refusal> {
    if bytes.len() > Class::History.limit() {
        return Err(Refusal::Limit);
    }
    let (proof, foreign) = read_foreign::<Valid<CheckpointProof>>(bytes)?;
    if foreign.is_empty() {
        return Ok(PointBytes::Known(Box::new(proof)));
    }
    let (source, path) = (&proof.confirmation.source, &proof.confirmation.path);
    // Версия подтверждения, заголовок, сертификат, путь. Запись стоит в пути последней.
    let start = write(&Version).len();
    let header = start..start + write(&source.header).len();
    let record = bytes.len() - write(&path.record).len()..bytes.len();
    if !foreign
        .iter()
        .any(|end| (header.start < *end && *end <= header.end) || record.start < *end)
    {
        return Ok(PointBytes::Wrapper);
    }
    let id = hash(0x30, &bytes[header]);
    let count = source.header.records.get();
    let root = (path.place.get() < count)
        .then(|| {
            climb(
                hash(0x20, &bytes[record]),
                path.place.get() as usize,
                count as usize,
                path.siblings.as_slice(),
            )
        })
        .flatten()
        .ok_or(Refusal::Link)?;
    if journal_hash(&path.before, count as u32, &root) != source.header.journal {
        return Err(Refusal::Link);
    }
    Ok(PointBytes::Newer(Box::new(proof), id))
}

/// Пара дерева состояния: путь ключа и хеш значения.
#[derive(Clone, Copy, Debug)]
pub struct Leaf {
    path: Hash,
    value: Hash,
}

impl Leaf {
    pub fn new(key: &Key, value: &Value) -> Self {
        let mut bytes = Vec::new();
        value.put(&mut bytes);
        Self {
            path: hash(0x10, &write(key)),
            value: hash(0x11, &bytes),
        }
    }
}

/// Корень дерева из набора пар: docs/adr/0003-node-journal-root.md#root. Ключи у пар разные, иначе это не набор.
pub fn state_root(mut leaves: Vec<Leaf>) -> Hash {
    leaves.sort_unstable_by_key(|leaf| leaf.path);
    assert!(
        leaves.windows(2).all(|two| two[0].path != two[1].path),
        "два значения одного ключа"
    );
    subtree(&leaves, 0)
}

/// Пары уже стоят по путям, поэтому пары с битом 0 идут раньше пар с битом 1.
fn subtree(leaves: &[Leaf], depth: usize) -> Hash {
    match leaves {
        [] => EMPTY,
        [leaf] => pair(0x12, &leaf.path, &leaf.value),
        _ => {
            let ones = leaves.partition_point(|leaf| !bit(&leaf.path, depth));
            let (left, right) = leaves.split_at(ones);
            pair(0x13, &subtree(left, depth + 1), &subtree(right, depth + 1))
        }
    }
}

/// Доказать ключ: есть он в дереве или его там нет. `leaves` — пары дерева, где ключу место, `value` — его
/// значение, `roots` — корни комитета. Верно ли доказательство, говорит [`check_key`].
pub fn prove(
    mut leaves: Vec<Leaf>,
    key: Key,
    value: Option<Value>,
    roots: Roots,
) -> Result<KeyProof, Refusal> {
    leaves.sort_unstable_by_key(|leaf| leaf.path);
    let way = hash(0x10, &write(&key));
    let (mut rest, mut siblings) = (&leaves[..], Vec::new());
    while rest.len() > 1 {
        let depth = siblings.len();
        let ones = rest.partition_point(|leaf| !bit(&leaf.path, depth));
        let (zero, one) = rest.split_at(ones);
        let (near, far) = if bit(&way, depth) {
            (one, zero)
        } else {
            (zero, one)
        };
        siblings.push(subtree(far, depth + 1));
        rest = near;
    }
    let tail = match rest.first() {
        None => Tail::Empty,
        Some(leaf) if leaf.path == way => Tail::Value(value.ok_or(Refusal::Link)?),
        Some(leaf) => Tail::Other(OtherLeaf {
            path: leaf.path,
            value: leaf.value,
        }),
    };
    let head = ProofHead {
        version: Version,
        key,
        roots,
        siblings: List::new(siblings)?,
    };
    KeyProof::of(head, tail)
}

/// Первый неверный шаг проверки доказательства: docs/adr/0003-node-journal-root.md#root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFault {
    /// Ключ не лежит ни в одном диапазоне.
    Range = 1,
    /// Доказан не тот ключ, о котором спрашивали. Или показан не чужой лист, или у него другое начало пути.
    Path = 2,
    /// Корень другой. Шаг 3 считает его, шаг 4 сравнивает.
    Root = 4,
}

fn bit(way: &Hash, depth: usize) -> bool {
    way[depth / 8] >> (7 - depth % 8) & 1 == 1
}

/// Проверить доказательство ключа `wanted` по корню комитета из проверенного блока.
/// Есть ли ключ и какое у него значение, говорит [`KeyProof::end`].
pub fn check_key(proof: &KeyProof, wanted: &Key, root: &Hash) -> Result<(), KeyFault> {
    let head = proof.head();
    let row = |position: &Position| {
        let at = write(position);
        let holds = |row: &&Valid<Row>| row.start[..] <= at[..] && at[..] < row.end[..];
        head.roots
            .rows
            .as_slice()
            .iter()
            .find(holds)
            .map(|row| row.root)
    };
    let tree = match wanted {
        // Ключи реестра лежат там же, где «сжигание».
        Key::Burned(_) | Key::Committee(_) | Key::Plan(_) | Key::Registry(_) | Key::Map(_) => {
            Some(head.roots.service)
        }
        Key::Balance(key) => row(&key.position),
        Key::Spent(key) => row(&key.position),
    }
    .ok_or(KeyFault::Range)?;

    if head.key != *wanted {
        return Err(KeyFault::Path);
    }
    let (way, siblings) = (hash(0x10, &write(wanted)), head.siblings.as_slice());
    let leaf = match proof.end().bytes() {
        Tail::Value(value) => pair(0x12, &way, &hash(0x11, &value)),
        Tail::Empty => EMPTY,
        Tail::Other(other) => {
            let near = (0..siblings.len()).all(|depth| bit(&other.path, depth) == bit(&way, depth));
            if other.path == way || !near {
                return Err(KeyFault::Path);
            }
            pair(0x12, &other.path, &other.value)
        }
    };
    // Сторону соседа задаёт путь искомого ключа, а не чужого листа.
    let climbed = siblings
        .iter()
        .enumerate()
        .rev()
        .fold(leaf, |node, (depth, near)| {
            if bit(&way, depth) {
                pair(0x13, near, &node)
            } else {
                pair(0x13, &node, near)
            }
        });
    if climbed == tree && committee_root(&head.roots) == *root {
        Ok(())
    } else {
        Err(KeyFault::Root)
    }
}
