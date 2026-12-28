//! Журнал голосов: docs/d2/format-votes.md. Состояние из записей и правило подписи — не здесь.

use crate::block::{
    Block, Index, Place, Proposal, ProposalMessage, Quorum, Round, RoundCertificate, Source, Vote,
    VoteKind, VoteMessage,
};
use crate::node::{Decided, Frame};
use crate::proof::block_id;
use crate::record::{Algorithm, Hash, Positive, PublicKey, Signature};
use crate::wire::{Input, Refusal, Rule, Valid, Wire, code, record, variant};
use types::Label;

code! {
    ReadyKind { 0x83 Ready "готовность", }
    /// Чего ядро решило не подписывать.
    MessageKind { 0x80 Proposal "предложение", 0x81 Prevote "предголос", 0x82 Precommit "голос", }
    ExitGround { 1 Recovered "восстановление подтверждено", 2 BlockValid "блок верен", }
    Timer { 1 Propose "предложение", 2 Prevote "предголоса", 3 Precommit "голоса", }
    Validity { 1 Valid "верен", 2 Invalid "неверен", }
}

record! {
    /// Подписанные байты готовности: docs/d2/format-net.md#k1.
    ReadyMessage {
        "вид" kind: ReadyKind,
        "алгоритм" algorithm: Algorithm,
        "" place: Place,
        "план" plan: Positive,
        "блок" block: Hash,
        "снимок" snapshot: Hash,
    }
    /// Блок и раунд, за который голосовали.
    Point {
        "r" round: Round,
        "блок" block: Hash,
    }
    Signed {
        "сообщение" message: Message,
        "подпись" signature: Signature,
        "блокировка" locked: Option<Point>,
        "возможное решение" candidate: Option<Point>,
    }
    Ready {
        "сообщение" message: ReadyMessage,
        "подпись" signature: Signature,
    }
    /// Два сертификата на одной высоте. Первым стоит источник с меньшим ID блока.
    History {
        "первый" first: Valid<Source>,
        "второй" second: Valid<Source>,
    }
    Replay {
        "h" height: Positive,
        "r" round: Round,
    }
    Exit {
        "остановка" stop: Hash,
        "основание" ground: ExitGround,
    }
    /// Первая запись каждой части журнала.
    Summary {
        "genesis_id" genesis_id: Hash,
        "chain_id" chain_id: Label,
        "комитет" committee: Label,
        "ключ" key: PublicKey,
        "первая" first: Positive,
    }
    /// Набор подписей, в котором только предголоса.
    Polka { "" quorum: Quorum, }
    TimeoutElapsed {
        "h" height: Positive,
        "r" round: Round,
        "таймер" timer: Timer,
    }
    Abstained {
        "h" height: Positive,
        "r" round: Round,
        "вид" kind: MessageKind,
    }
    ProposedValue {
        "h" height: Positive,
        "r" round: Round,
        "vr" valid_round: Option<Round>,
        "ведущий" proposer: Index,
        "блок" block: Hash,
        "ответ" validity: Validity,
    }
}

variant! {
    /// Чужое сообщение, подписанное нашим ключом.
    AlienMessage {
        1 Vote(Box<Vote>) "голос",
        2 Proposal(Box<Proposal>) "предложение",
        3 Ready(Box<Ready>) "готовность",
    }
    /// Причина остановки и её свидетельство.
    Stop {
        1 AlienSignature(AlienMessage) "чужая подпись нашим ключом",
        2 SplitHistory(Box<Valid<History>>) "противоречие истории",
        3 InvalidDecided(Box<Valid<Decided>>) "решён неверный блок",
        4 SecondMessage(Box<Message>) "просят вторую подпись",
        5 SecondReady(Box<ReadyMessage>) "просят вторую готовность",
        6 ReplayMismatch(Replay) "повтор не сошёлся",
    }
    VoteData {
        16 Signed(Box<Valid<Signed>>) "подпись",
        17 Ready(Box<Ready>) "готовность",
        18 Stop(Stop) "остановка",
        19 Exit(Exit) "выход",
        20 Summary(Box<Summary>) "сводка",
        21 Block(Box<Valid<Block>>) "тело блока",
        22 Polka(Box<Valid<Polka>>) "кворум предголосов",
        23 RoundCertificate(Box<Valid<RoundCertificate>>) "сертификат раунда",
        24 Decided(Box<Valid<Decided>>) "принятый блок",
        32 VoteInput(Box<Vote>) "вход «голос»",
        33 ProposalInput(Box<Proposal>) "вход «предложение»",
        34 PolkaInput(Box<Valid<Polka>>) "вход «кворум»",
        35 TimerInput(TimeoutElapsed) "вход «таймер»",
        36 AbstainedInput(Abstained) "вход «отказ»",
        37 ValueInput(ProposedValue) "вход «значение»",
    }
}

pub type VoteFrame = Frame<VoteData>;

/// Подписанные байты предложения, предголоса или голоса. Что именно, говорит их первый байт.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Proposal(ProposalMessage),
    Vote(VoteMessage),
}

impl Wire for Message {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        // Чужой код отвергнет само чтение голоса.
        if input.first() == Some(0x80) {
            Wire::get(input).map(Self::Proposal)
        } else {
            Wire::get(input).map(Self::Vote)
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Proposal(message) => message.put(out),
            Self::Vote(message) => message.put(out),
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        match self {
            Self::Proposal(message) => message.show(),
            Self::Vote(message) => message.show(),
        }
    }
}

fn link(holds: bool) -> Result<(), Refusal> {
    if holds { Ok(()) } else { Err(Refusal::Link) }
}

/// Голос за блок сам становится блокировкой. Раунд обоих полей не больше раунда сообщения.
impl Rule for Signed {
    fn check(&self) -> Result<(), Refusal> {
        let (round, voted) = match &self.message {
            Message::Proposal(message) => (message.round, None),
            Message::Vote(message) if message.kind == VoteKind::Prevote => (message.round, None),
            Message::Vote(message) => (message.round, message.target),
        };
        let own = voted.is_none_or(|block| self.locked == Some(Point { round, block }));
        let past = |point: &Option<Point>| point.as_ref().is_none_or(|point| point.round <= round);
        link(own && past(&self.locked) && past(&self.candidate))
    }
}

impl Rule for History {
    fn check(&self) -> Result<(), Refusal> {
        let (first, second) = (&self.first.header, &self.second.header);
        link(
            first.place.committee == second.place.committee
                && first.place.height == second.place.height
                && block_id(first) < block_id(second),
        )
    }
}

impl Rule for Polka {
    fn check(&self) -> Result<(), Refusal> {
        link(self.quorum.kind == VoteKind::Prevote)
    }
}
