//! Состояние журнала голосов из его записей: docs/d2/format-votes.md#fold.

use format::Valid;
use format::block::{Place, Quorum, RoundCertificate, VoteKind};
use format::proof::{block_id, stop_id};
use format::record::{Hash, Positive, Signature};
use format::votes::{
    ExitGround, Message, Point, Ready, ReadyMessage, Signed, Stop, Summary, VoteData,
};
use std::collections::BTreeMap;

/// Часть журнала.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    /// Из сводки: первая высота, все записи которой есть в этой части и позже.
    first: Positive,
    /// Наибольшая высота её записей.
    highest: u64,
}

/// Состояние после последней принятой записи.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    summary: Summary,
    parts: BTreeMap<u64, Part>,
    /// Первая высота последней сводки: следующая не меньше.
    latest: Positive,
    /// Сохранённые подписи по порядку и часть, где каждая стоит последний раз.
    signed: Vec<(u64, Valid<Signed>)>,
    ready: Vec<(u64, Ready)>,
    stops: Vec<Stop>,
    height: u64,
    certificate: Option<Valid<RoundCertificate>>,
    polka: Option<Quorum>,
    blocks: Vec<Hash>,
    inputs: Vec<VoteData>,
}

/// Порядок `h`, `r`, вид.
fn order(message: &Message) -> (u64, u64, u8) {
    match message {
        Message::Proposal(m) => (m.place.height.get(), m.round.get(), 0),
        Message::Vote(m) => {
            let kind = if m.kind == VoteKind::Prevote { 1 } else { 2 };
            (m.place.height.get(), m.round.get(), kind)
        }
    }
}

pub(crate) fn place(message: &Message) -> &Place {
    match message {
        Message::Proposal(message) => &message.place,
        Message::Vote(message) => &message.place,
    }
}

/// Где искать сеть и комитет записи. Свидетельство остановки может говорить о другом комитете.
fn places(data: &VoteData) -> Vec<&Place> {
    match data {
        VoteData::Signed(signed) => vec![place(&signed.message)],
        VoteData::Ready(ready) => vec![&ready.message.place],
        VoteData::Block(block) => vec![&block.header.place],
        VoteData::Polka(polka) | VoteData::PolkaInput(polka) => vec![&polka.quorum.place],
        VoteData::RoundCertificate(certificate) => vec![&certificate.place],
        VoteData::Decided(decided) => {
            vec![&decided.block.header.place, &decided.certificate.place]
        }
        VoteData::VoteInput(vote) => vec![&vote.message.place],
        VoteData::ProposalInput(proposal) => vec![&proposal.message.place],
        VoteData::Stop(_)
        | VoteData::Exit(_)
        | VoteData::Summary(_)
        | VoteData::TimerInput(_)
        | VoteData::AbstainedInput(_)
        | VoteData::ValueInput(_) => vec![],
    }
}

/// Высота записи. У остановки, выхода, сводки и готовности её нет.
fn height(data: &VoteData) -> Option<u64> {
    match data {
        VoteData::TimerInput(timer) => Some(timer.height),
        VoteData::AbstainedInput(abstained) => Some(abstained.height),
        VoteData::ValueInput(value) => Some(value.height),
        VoteData::Ready(_) => None,
        other => places(other).first().map(|place| place.height),
    }
    .map(Positive::get)
}

impl State {
    pub(crate) fn new(part: u64, summary: Summary) -> Self {
        let first = summary.first;
        Self {
            summary,
            parts: BTreeMap::from([(part, Part { first, highest: 0 })]),
            latest: first,
            signed: Vec::new(),
            ready: Vec::new(),
            stops: Vec::new(),
            height: first.get(),
            certificate: None,
            polka: None,
            blocks: Vec::new(),
            inputs: Vec::new(),
        }
    }

    /// Учесть принятую запись части `part`. Отказ — строка «Нельзя»: журнал утрачен.
    pub(crate) fn apply(&mut self, part: u64, data: VoteData) -> Result<(), &'static str> {
        if !self.is_ours(&data) {
            return Err("запись другой сети или комитета");
        }
        if let VoteData::Summary(next) = data {
            return self.next_summary(part, &next);
        }
        let height = height(&data);
        let here = (self.parts.get_mut(&part)).ok_or("часть начинается не со сводки")?;
        here.highest = here.highest.max(height.unwrap_or(0));
        self.reach(height.unwrap_or(0));
        let current = height == Some(self.height);
        match data {
            VoteData::Signed(signed) => self.add_signed(part, *signed)?,
            VoteData::Ready(ready) => self.add_ready(part, *ready)?,
            VoteData::Stop(stop) => {
                if !self.stops.contains(&stop) {
                    self.stops.push(stop);
                }
            }
            VoteData::Exit(exit) => {
                let at = self.find_stop(&exit.stop, exit.ground)?;
                self.stops.remove(at);
            }
            VoteData::Decided(_) => {
                if current {
                    self.reach(self.height.saturating_add(1));
                }
            }
            _ if !current => {}
            VoteData::Block(block) => {
                let id = block_id(&block.header);
                if !self.blocks.contains(&id) {
                    self.blocks.push(id);
                }
            }
            VoteData::Polka(polka) => {
                let round = polka.quorum.round;
                if self.polka.as_ref().is_none_or(|kept| kept.round < round) {
                    self.polka = Some(polka.quorum.clone());
                }
            }
            VoteData::RoundCertificate(certificate) => self.certificate = Some(*certificate),
            input => self.inputs.push(input),
        }
        Ok(())
    }

    fn next_summary(&mut self, part: u64, next: &Summary) -> Result<(), &'static str> {
        let mine = &self.summary;
        if (&next.genesis_id, &next.chain_id, &next.committee, &next.key)
            != (&mine.genesis_id, &mine.chain_id, &mine.committee, &mine.key)
        {
            return Err("сводка другого журнала");
        }
        let first = next.first;
        if self.latest > first {
            return Err("первая высота уменьшилась");
        }
        self.latest = first;
        self.parts.entry(part).or_insert(Part { first, highest: 0 });
        Ok(())
    }

    fn add_signed(&mut self, part: u64, signed: Valid<Signed>) -> Result<(), &'static str> {
        if let Some((at, last)) = self.signed.last_mut() {
            if *last == signed {
                *at = part;
                return Ok(());
            }
            if order(&signed.message) <= order(&last.message) {
                return Err("подпись не позже последней");
            }
        }
        if self.is_stopped() {
            return Err("подпись после остановки");
        }
        self.signed.push((part, signed));
        Ok(())
    }

    fn add_ready(&mut self, part: u64, ready: Ready) -> Result<(), &'static str> {
        if let Some((at, last)) = self.ready.last_mut() {
            if *last == ready {
                *at = part;
                return Ok(());
            }
            if ready.message.plan <= last.message.plan {
                return Err("готовность не позже последней");
            }
        }
        if self.is_stopped() {
            return Err("готовность после остановки");
        }
        self.ready.push((part, ready));
        Ok(())
    }

    /// Место остановки, которую снимает выход.
    pub(crate) fn find_stop(&self, id: &Hash, ground: ExitGround) -> Result<usize, &'static str> {
        let at = (self.stops.iter())
            .position(|stop| stop_id(stop) == *id)
            .ok_or("выход из остановки, которой нет")?;
        if ground == ExitGround::BlockValid && !matches!(self.stops[at], Stop::InvalidDecided(_)) {
            return Err("основание не для этой остановки");
        }
        Ok(at)
    }

    /// Перейти к высоте, если она больше. Данные прежней больше не нужны.
    fn reach(&mut self, height: u64) {
        if height > self.height {
            self.height = height;
            self.certificate = None;
            self.polka = None;
            self.blocks.clear();
            self.inputs.clear();
        }
    }

    /// Первая группа новой части: сводка и повторы, docs/d2/format-votes.md#part.
    pub(crate) fn opening(&self) -> Vec<VoteData> {
        let highest = self.parts.values().map(|part| part.highest).max();
        // Высота, у которой запись уже есть, сохранена не вся.
        let first = Positive::new(highest.unwrap_or(0).saturating_add(1));
        let kept = self.parts.values().map(|part| part.first).max();
        let first = first.ok().max(kept).unwrap_or(self.summary.first);
        let summary = Summary {
            first,
            ..self.summary.clone()
        };
        let mut out = vec![VoteData::Summary(Box::new(summary))];
        out.extend(
            self.last()
                .map(|last| VoteData::Signed(Box::new(last.clone()))),
        );
        out.extend(
            self.ready()
                .map(|last| VoteData::Ready(Box::new(last.clone()))),
        );
        out.extend(self.stops.iter().cloned().map(VoteData::Stop));
        out
    }

    /// Первая часть, которую оставляет решённая высота.
    pub(crate) fn needed_part(&self, decided: u64) -> Option<u64> {
        let needed = self.parts.iter().find(|(_, part)| part.highest >= decided);
        needed
            .or(self.parts.last_key_value())
            .map(|(part, _)| *part)
    }

    pub(crate) fn is_first_part(&self, part: u64) -> bool {
        self.parts
            .first_key_value()
            .is_some_and(|(first, _)| *first == part)
    }

    /// Забыть части раньше `part`. Последние подпись и готовность повторены в каждой части.
    pub(crate) fn drop_before(&mut self, part: u64) {
        self.parts.retain(|number, _| *number >= part);
        self.signed.retain(|(at, _)| *at >= part);
        self.ready.retain(|(at, _)| *at >= part);
        if let Some(first) = self.parts.values().next().map(|part| part.first) {
            self.summary.first = first;
            self.reach(first.get());
        }
    }

    /// Сеть и комитет записи — как в сводке.
    pub(crate) fn is_ours(&self, data: &VoteData) -> bool {
        places(data)
            .into_iter()
            .all(|place| self.is_our_place(place))
    }

    pub(crate) fn is_our_place(&self, place: &Place) -> bool {
        let mine = &self.summary;
        (&place.genesis_id, &place.chain_id, &place.committee)
            == (&mine.genesis_id, &mine.chain_id, &mine.committee)
    }

    pub(crate) fn is_later(&self, message: &Message) -> bool {
        self.last()
            .is_none_or(|last| order(message) > order(&last.message))
    }

    pub(crate) fn is_later_ready(&self, message: &ReadyMessage) -> bool {
        self.ready()
            .is_none_or(|last| message.plan > last.message.plan)
    }

    /// Записанная подпись этих самых байтов.
    pub(crate) fn signature(&self, message: &Message) -> Option<&Signature> {
        (self.signed.iter())
            .find(|(_, signed)| signed.message == *message)
            .map(|(_, signed)| &signed.signature)
    }

    pub(crate) fn ready_signature(&self, message: &ReadyMessage) -> Option<&Signature> {
        (self.ready.iter())
            .find(|(_, ready)| ready.message == *message)
            .map(|(_, ready)| &ready.signature)
    }

    /// Все записи этой высоты сохранены.
    pub(crate) fn is_kept(&self, height: Positive) -> bool {
        height >= self.summary.first
    }

    /// Сеть, комитет, ключ и первая высота, все записи которой сохранены.
    pub fn summary(&self) -> &Summary {
        &self.summary
    }

    pub fn last(&self) -> Option<&Valid<Signed>> {
        self.signed.last().map(|(_, signed)| signed)
    }

    pub fn ready(&self) -> Option<&Ready> {
        self.ready.last().map(|(_, ready)| ready)
    }

    /// Неснятые остановки по порядку.
    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }

    pub fn is_stopped(&self) -> bool {
        !self.stops.is_empty()
    }

    /// Нижняя граница высоты: комитет мог уйти дальше без узла.
    pub fn height(&self) -> u64 {
        self.height
    }

    /// Последняя подпись, если она на текущей высоте.
    fn current(&self) -> Option<&Signed> {
        let last = self.last()?;
        (place(&last.message).height.get() == self.height).then_some(&**last)
    }

    /// Нижняя граница раунда. Таймер, который ведёт дальше, стоит во входах.
    pub fn round(&self) -> u64 {
        let signed = self.current().map(|signed| order(&signed.message).1);
        let certificate = self
            .certificate()
            .map(|certificate| certificate.round.get());
        signed.max(certificate).unwrap_or(0)
    }

    pub fn locked(&self) -> Option<&Point> {
        self.current()?.locked.as_ref()
    }

    pub fn candidate(&self) -> Option<&Point> {
        self.current()?.candidate.as_ref()
    }

    pub fn certificate(&self) -> Option<&Valid<RoundCertificate>> {
        self.certificate.as_ref()
    }

    /// Кворум предголосов с наибольшим раундом.
    pub fn polka(&self) -> Option<&Quorum> {
        self.polka.as_ref()
    }

    /// ID блоков, тела которых сохранены для этой высоты.
    pub fn blocks(&self) -> &[Hash] {
        &self.blocks
    }

    /// Входы ядра этой высоты по порядку.
    pub fn inputs(&self) -> &[VoteData] {
        &self.inputs
    }
}
