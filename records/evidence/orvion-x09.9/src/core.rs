//! Типы ядра Malachite и перевод между ними и записями Orvion.

use arc_malachitebft_core_consensus as bft;
use arc_malachitebft_core_types as ct;
use ct::{NilOrVal, Round, SignedMessage, VoteType};
use format::block::{
    Block, Body, Header, Place, Proposal, ProposalKind, ProposalMessage, Quorum, RoundCertificate,
    RoundKind, RoundVote, Signed, Vote, VoteKind, VoteMessage,
};
use format::proof::{block_id, body_hash};
use format::record::{Algorithm, Content, Hash, Height, PublicKey, Record, Signature, Version};
use format::votes::Validity as Answer;
use format::votes::{
    Abstained, MessageKind, Polka, ProposedValue, TimeoutElapsed, Timer, VoteData,
};
use format::{List, Num, Valid, write};
use std::fmt;
use types::Label;

pub const COUNT: u8 = 4;
/// Больше двух третей от четырёх.
pub const QUORUM: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct H(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Addr(pub u8);

/// Ядро видит только ID блока. Тела держит наш слой.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub Hash);

impl fmt::Display for H {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0[..4]
            .iter()
            .try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl ct::Height for H {
    const ZERO: Self = Self(0);
    const INITIAL: Self = Self(1);

    fn increment_by(&self, n: u64) -> Self {
        Self(self.0 + n)
    }

    fn decrement_by(&self, n: u64) -> Option<Self> {
        self.0.checked_sub(n).map(Self)
    }

    fn as_u64(&self) -> u64 {
        self.0
    }
}

impl ct::Address for Addr {}

impl ct::Value for Id {
    type Id = Self;

    fn id(&self) -> Self {
        *self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreVote {
    pub kind: VoteType,
    pub height: H,
    pub round: Round,
    pub value: NilOrVal<Id>,
    pub address: Addr,
}

impl ct::Vote<Ctx> for CoreVote {
    fn height(&self) -> H {
        self.height
    }

    fn round(&self) -> Round {
        self.round
    }

    fn value(&self) -> &NilOrVal<Id> {
        &self.value
    }

    fn take_value(self) -> NilOrVal<Id> {
        self.value
    }

    fn vote_type(&self) -> VoteType {
        self.kind
    }

    fn validator_address(&self) -> &Addr {
        &self.address
    }

    fn extension(&self) -> Option<&ct::SignedExtension<Ctx>> {
        None
    }

    fn take_extension(&mut self) -> Option<ct::SignedExtension<Ctx>> {
        None
    }

    fn extend(self, _: ct::SignedExtension<Ctx>) -> Self {
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreProposal {
    pub height: H,
    pub round: Round,
    pub value: Id,
    pub valid_round: Round,
    pub address: Addr,
}

impl ct::Proposal<Ctx> for CoreProposal {
    fn height(&self) -> H {
        self.height
    }

    fn round(&self) -> Round {
        self.round
    }

    fn value(&self) -> &Id {
        &self.value
    }

    fn take_value(self) -> Id {
        self.value
    }

    fn pol_round(&self) -> Round {
        self.valid_round
    }

    fn validator_address(&self) -> &Addr {
        &self.address
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member(Addr);

impl ct::Validator<Ctx> for Member {
    fn address(&self) -> &Addr {
        &self.0
    }

    fn public_key(&self) -> &Addr {
        &self.0
    }

    fn voting_power(&self) -> u64 {
        1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Members(Vec<Member>);

impl ct::ValidatorSet<Ctx> for Members {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn total_voting_power(&self) -> u64 {
        self.0.len() as u64
    }

    fn get_by_address(&self, address: &Addr) -> Option<&Member> {
        self.0.get(address.0 as usize)
    }

    fn get_by_index(&self, index: usize) -> Option<&Member> {
        self.0.get(index)
    }
}

pub fn members() -> Members {
    Members((0..COUNT).map(|i| Member(Addr(i))).collect())
}

/// Части предложения ядру не нужны: тела носит наш слой.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoPart;

impl ct::ProposalPart<Ctx> for NoPart {
    fn is_first(&self) -> bool {
        true
    }

    fn is_last(&self) -> bool {
        true
    }
}

/// Испытательная подпись: байты зависят от ключа и сообщения. Стойкости у неё нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestScheme;

impl ct::SigningScheme for TestScheme {
    type DecodingError = String;
    type Signature = Signature;
    type PublicKey = Addr;
    type PrivateKey = Addr;

    fn decode_signature(bytes: &[u8]) -> Result<Signature, String> {
        Box::<[u8]>::from(bytes)
            .try_into()
            .map_err(|_| "длина подписи".into())
    }

    fn encode_signature(signature: &Signature) -> Vec<u8> {
        signature.to_vec()
    }

    fn decode_public_key(bytes: &[u8]) -> Result<Addr, String> {
        bytes.first().map(|i| Addr(*i)).ok_or("пусто".into())
    }

    fn encode_public_key(key: &Addr) -> Vec<u8> {
        vec![key.0]
    }
}

pub fn sign(key: u8, bytes: &[u8]) -> Signature {
    let digest = format::hash(0xee, &[&[key], bytes].concat());
    let mut out = Box::new([0; 3309]);
    for (place, byte) in out.iter_mut().zip(digest.iter().cycle()) {
        *place = *byte;
    }
    out
}

/// Кто ведёт раунд.
pub fn leader(height: u64, round: u64) -> u8 {
    ((height + round) % u64::from(COUNT)) as u8
}

#[derive(Clone, Copy, Debug)]
pub struct Ctx;

impl ct::Context for Ctx {
    type Address = Addr;
    type Height = H;
    type ProposalPart = NoPart;
    type Proposal = CoreProposal;
    type Validator = Member;
    type ValidatorSet = Members;
    type Timeouts = ct::LinearTimeouts;
    type Value = Id;
    type Vote = CoreVote;
    type Extension = ();
    type SigningScheme = TestScheme;

    fn select_proposer<'a>(&self, set: &'a Members, height: H, round: Round) -> &'a Member {
        &set.0[leader(height.0, number(round)) as usize]
    }

    fn new_proposal(
        &self,
        height: H,
        round: Round,
        value: Id,
        vr: Round,
        by: Addr,
    ) -> CoreProposal {
        CoreProposal {
            height,
            round,
            value,
            valid_round: vr,
            address: by,
        }
    }

    fn new_prevote(&self, height: H, round: Round, value: NilOrVal<Id>, by: Addr) -> CoreVote {
        CoreVote {
            kind: VoteType::Prevote,
            height,
            round,
            value,
            address: by,
        }
    }

    fn new_precommit(&self, height: H, round: Round, value: NilOrVal<Id>, by: Addr) -> CoreVote {
        CoreVote {
            kind: VoteType::Precommit,
            ..self.new_prevote(height, round, value, by)
        }
    }
}

pub type Input = bft::Input<Ctx>;
pub type SignedVote = ct::SignedVote<Ctx>;
pub type SignedProposal = ct::SignedProposal<Ctx>;

/// Число, которое заведомо в пределах.
pub fn num<const W: usize, const L: u64, const M: u64>(value: u64) -> Num<W, L, M> {
    Num::new(value).expect("число вне предела")
}

pub fn number(round: Round) -> u64 {
    u64::from(round.as_u32().expect("раунд задан"))
}

fn round(value: u64) -> Round {
    Round::new(value as u32)
}

pub fn place(height: u64) -> Place {
    Place {
        genesis_id: [7; 32],
        chain_id: Label::new("TEST").expect("метка"),
        committee: Label::new("A").expect("метка"),
        epoch: num(0),
        rules_v: Version,
        height: num(height),
    }
}

pub fn public_key(me: u8) -> PublicKey {
    Box::new([me; 1952])
}

/// Блок высоты `height`. Время делает байты двух сборок разными.
pub fn block(height: u64, parent: Hash, time: u64) -> Valid<Block> {
    let record = Record {
        store_v: Version,
        owner: Label::new("A").expect("метка"),
        seq: num(height),
        content: Content::Height(Height {
            before: num(height - 1),
            after: num(height),
            epoch: num(0),
        }),
    };
    let body = Body {
        version: Version,
        sources: List::new(vec![]).expect("пусто"),
        entries: List::new(vec![]).expect("пусто"),
        records: List::new(vec![record]).expect("одна запись"),
    };
    let header = Header {
        version: Version,
        place: place(height),
        parent,
        time: num(time),
        root: [0; 32],
        journal: [0; 32],
        records: num(1),
        body: body_hash(&body),
    };
    Valid::new(Block { header, body }).expect("маленький блок")
}

pub fn id(block: &Block) -> Hash {
    block_id(&block.header)
}

/// Содержание блока верно: своё место, прежний блок и тело из заголовка.
pub fn is_right(block: &Block, height: u64, parent: &Hash) -> bool {
    block.header.place == place(height)
        && block.header.parent == *parent
        && block.header.body == body_hash(&block.body)
}

fn target(value: &NilOrVal<Id>) -> Option<Hash> {
    match value {
        NilOrVal::Nil => None,
        NilOrVal::Val(id) => Some(id.0),
    }
}

fn value(target: Option<Hash>) -> NilOrVal<Id> {
    target.map_or(NilOrVal::Nil, |hash| NilOrVal::Val(Id(hash)))
}

fn kind(kind: VoteType) -> VoteKind {
    match kind {
        VoteType::Prevote => VoteKind::Prevote,
        VoteType::Precommit => VoteKind::Precommit,
    }
}

fn core_kind(kind: VoteKind) -> VoteType {
    match kind {
        VoteKind::Prevote => VoteType::Prevote,
        VoteKind::Precommit => VoteType::Precommit,
    }
}

pub fn vote_message(vote: &CoreVote) -> VoteMessage {
    VoteMessage {
        kind: kind(vote.kind),
        algorithm: Algorithm,
        place: place(vote.height.0),
        round: num(number(vote.round)),
        target: target(&vote.value),
    }
}

pub fn proposal_message(proposal: &CoreProposal) -> ProposalMessage {
    ProposalMessage {
        kind: ProposalKind::Proposal,
        algorithm: Algorithm,
        place: place(proposal.height.0),
        round: num(number(proposal.round)),
        block: proposal.value.0,
        valid_round: proposal.valid_round.as_u32().map(|r| num(u64::from(r))),
    }
}

pub fn vote(signed: &SignedVote) -> Vote {
    Vote {
        message: vote_message(&signed.message),
        index: num(u64::from(signed.message.address.0)),
        signature: signed.signature.clone(),
    }
}

pub fn proposal(signed: &SignedProposal) -> Proposal {
    Proposal {
        message: proposal_message(&signed.message),
        index: num(u64::from(signed.message.address.0)),
        signature: signed.signature.clone(),
    }
}

pub fn core_vote(vote: &Vote) -> SignedVote {
    let message = CoreVote {
        kind: core_kind(vote.message.kind),
        height: H(vote.message.place.height.get()),
        round: round(vote.message.round.get()),
        value: value(vote.message.target),
        address: Addr(vote.index.get() as u8),
    };
    SignedMessage::new(message, vote.signature.clone())
}

pub fn core_proposal(proposal: &Proposal) -> SignedProposal {
    let message = &proposal.message;
    let core = CoreProposal {
        height: H(message.place.height.get()),
        round: round(message.round.get()),
        value: Id(message.block),
        valid_round: message.valid_round.map_or(Round::Nil, |r| round(r.get())),
        address: Addr(proposal.index.get() as u8),
    };
    SignedMessage::new(core, proposal.signature.clone())
}

/// Набор подписей под одним сообщением. Номера он ставит по порядку сам.
pub fn quorum(
    vote_kind: VoteKind,
    height: u64,
    round: u64,
    block: Hash,
    mut signatures: Vec<(u8, Signature)>,
) -> Quorum {
    signatures.sort();
    let signatures = (signatures.into_iter())
        .map(|(index, signature)| Signed {
            index: num(u64::from(index)),
            signature,
        })
        .collect();
    Quorum {
        version: Version,
        kind: vote_kind,
        algorithm: Algorithm,
        place: place(height),
        round: num(round),
        block,
        signatures: Valid::new(List::new(signatures).expect("есть подписи")).expect("по порядку"),
    }
}

pub fn quorum_votes(quorum: &Quorum) -> Vec<Vote> {
    let votes = quorum.signatures.as_slice().iter();
    votes
        .map(|signed| Vote {
            message: quorum.message(),
            index: signed.index,
            signature: signed.signature.clone(),
        })
        .collect()
}

pub fn certificate_votes(certificate: &RoundCertificate) -> Vec<Vote> {
    let votes = certificate.votes.as_slice().iter();
    votes
        .map(|vote| Vote {
            message: certificate.message(vote),
            index: vote.index,
            signature: vote.signature.clone(),
        })
        .collect()
}

pub fn polka_quorum(certificate: &ct::PolkaCertificate<Ctx>) -> Quorum {
    quorum(
        VoteKind::Prevote,
        certificate.height.0,
        number(certificate.round),
        certificate.value_id.0,
        (certificate.polka_signatures.iter())
            .map(|s| (s.address.0, s.signature.clone()))
            .collect(),
    )
}

pub fn core_polka(quorum: &Quorum) -> ct::PolkaCertificate<Ctx> {
    ct::PolkaCertificate::new(
        H(quorum.place.height.get()),
        round(quorum.round.get()),
        Id(quorum.block),
        quorum_votes(quorum).iter().map(core_vote).collect(),
    )
}

pub fn commit_quorum(certificate: &ct::CommitCertificate<Ctx>) -> Quorum {
    quorum(
        VoteKind::Precommit,
        certificate.height.0,
        number(certificate.round),
        certificate.value_id.0,
        (certificate.commit_signatures.iter())
            .map(|s| (s.address.0, s.signature.clone()))
            .collect(),
    )
}

pub fn core_commit(quorum: &Quorum) -> ct::ExtendedCommitCertificate<Ctx> {
    ct::ExtendedCommitCertificate::from_votes(
        H(quorum.place.height.get()),
        round(quorum.round.get()),
        Id(quorum.block),
        quorum_votes(quorum).iter().map(core_vote).collect(),
    )
}

/// Сертификат раунда. Два голоса одного валидатора в наш список не помещаются: берут голос вместо предголоса.
pub fn round_certificate(certificate: &ct::RoundCertificate<Ctx>) -> Valid<RoundCertificate> {
    let mut votes: Vec<RoundVote> = Vec::new();
    let mut signatures: Vec<_> = certificate.round_signatures.iter().collect();
    signatures.sort_by_key(|s| (s.address, s.vote_type == VoteType::Prevote));
    for signature in signatures {
        let index = num(u64::from(signature.address.0));
        if votes.last().is_none_or(|last| last.index != index) {
            votes.push(RoundVote {
                index,
                kind: kind(signature.vote_type),
                target: target(&signature.value_id),
                signature: signature.signature.clone(),
            });
        }
    }
    Valid::new(RoundCertificate {
        version: Version,
        kind: match certificate.cert_type {
            ct::RoundCertificateType::Skip => RoundKind::Skip,
            ct::RoundCertificateType::Precommit => RoundKind::Precommits,
        },
        algorithm: Algorithm,
        place: place(certificate.height.0),
        round: num(number(certificate.round)),
        votes: Valid::new(List::new(votes).expect("есть голоса")).expect("по порядку"),
    })
    .expect("вид голосов подходит")
}

pub fn core_round_certificate(certificate: &RoundCertificate) -> ct::RoundCertificate<Ctx> {
    let kind = match certificate.kind {
        RoundKind::Skip => ct::RoundCertificateType::Skip,
        RoundKind::Precommits => ct::RoundCertificateType::Precommit,
    };
    ct::RoundCertificate::new_from_votes(
        H(certificate.place.height.get()),
        round(certificate.round.get()),
        kind,
        certificate_votes(certificate)
            .iter()
            .map(core_vote)
            .collect(),
    )
}

/// Вход ядра в запись журнала. `None` — ядро такого не записывает.
pub fn to_record(height: u64, input: &Input) -> Option<VoteData> {
    Some(match input {
        Input::Vote(signed) => VoteData::VoteInput(Box::new(vote(signed))),
        Input::Proposal(signed) => VoteData::ProposalInput(Box::new(proposal(signed))),
        Input::PolkaCertificate(certificate) => {
            let quorum = polka_quorum(certificate);
            VoteData::PolkaInput(Box::new(Valid::new(Polka { quorum }).ok()?))
        }
        Input::TimeoutElapsed(timeout) => VoteData::TimerInput(TimeoutElapsed {
            height: num(height),
            round: num(number(timeout.round)),
            timer: match timeout.kind {
                ct::TimeoutKind::Propose => Timer::Propose,
                ct::TimeoutKind::Prevote => Timer::Prevote,
                ct::TimeoutKind::Precommit => Timer::Precommit,
                _ => return None,
            },
        }),
        Input::Abstained(kind, round) => VoteData::AbstainedInput(Abstained {
            height: num(height),
            round: num(number(*round)),
            kind: match kind {
                bft::RecordKind::Proposal => MessageKind::Proposal,
                bft::RecordKind::Prevote => MessageKind::Prevote,
                bft::RecordKind::Precommit => MessageKind::Precommit,
            },
        }),
        Input::ProposedValue(value, _) => VoteData::ValueInput(ProposedValue {
            height: num(value.height.0),
            round: num(number(value.round)),
            valid_round: value.valid_round.as_u32().map(|r| num(u64::from(r))),
            proposer: num(u64::from(value.proposer.0)),
            block: value.value.0,
            validity: match value.validity {
                ct::Validity::Valid => Answer::Valid,
                ct::Validity::Invalid => Answer::Invalid,
            },
        }),
        _ => return None,
    })
}

/// Запись журнала во вход ядра, как её повторяет движок Malachite: источник значения всегда «консенсус».
pub fn to_input(data: &VoteData) -> Option<Input> {
    Some(match data {
        VoteData::VoteInput(vote) => Input::Vote(core_vote(vote)),
        VoteData::ProposalInput(proposal) => Input::Proposal(core_proposal(proposal)),
        VoteData::PolkaInput(polka) => Input::PolkaCertificate(core_polka(&polka.quorum)),
        VoteData::TimerInput(elapsed) => {
            let round = round(elapsed.round.get());
            Input::TimeoutElapsed(match elapsed.timer {
                Timer::Propose => ct::Timeout::propose(round),
                Timer::Prevote => ct::Timeout::prevote(round),
                Timer::Precommit => ct::Timeout::precommit(round),
            })
        }
        VoteData::AbstainedInput(abstained) => Input::Abstained(
            match abstained.kind {
                MessageKind::Proposal => bft::RecordKind::Proposal,
                MessageKind::Prevote => bft::RecordKind::Prevote,
                MessageKind::Precommit => bft::RecordKind::Precommit,
            },
            round(abstained.round.get()),
        ),
        VoteData::ValueInput(value) => Input::ProposedValue(
            bft::ProposedValue {
                height: H(value.height.get()),
                round: round(value.round.get()),
                valid_round: value.valid_round.map_or(Round::Nil, |r| round(r.get())),
                proposer: Addr(value.proposer.get() as u8),
                value: Id(value.block),
                validity: match value.validity {
                    Answer::Valid => ct::Validity::Valid,
                    Answer::Invalid => ct::Validity::Invalid,
                },
            },
            ct::ValueOrigin::Consensus,
        ),
        _ => return None,
    })
}

pub fn is_signed_vote(vote: &Vote) -> bool {
    vote.index.get() < u64::from(COUNT)
        && vote.signature == sign(vote.index.get() as u8, &write(&vote.message))
}

pub fn is_signed_proposal(proposal: &Proposal) -> bool {
    proposal.index.get() < u64::from(COUNT)
        && proposal.signature == sign(proposal.index.get() as u8, &write(&proposal.message))
}
