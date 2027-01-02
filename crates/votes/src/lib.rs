//! Журнал голосов валидатора и правило подписи: docs/adr/0002-bft-votes.md, docs/d2/format-votes.md#fold.
//!
//! Подпись выходит отсюда только после границы журнала. Ошибка [`Error::Disk`] закрывает журнал и отнимает
//! у ключа его номер: процесс завершают, а ключ больше не голосует. Номер не отнимают в двух
//! случаях: [`VoteLog::create`] вернул ошибку, и ключ бросают, или при запуске не вышло зафиксировать
//! каталог ключа, а журнал ещё цел.

mod state;

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../format/src/json.rs"]
mod json;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../store/src/model.rs"]
mod model;
#[cfg(test)]
mod tests;

pub use state::State;
pub use store::{Disk, Error};

use format::node::Frame;
use format::record::{Hash, Signature};
use format::votes::{
    AlienMessage, Exit, Message, Point, Ready, ReadyMessage, Signed, Stop, Summary, VoteData,
};
use format::{Num, Valid, write};
use std::io;
use std::mem;
use store::{Journal, Place};

/// Эти имена ждут общие модули тестов.
#[cfg(test)]
use format::hash;
#[cfg(test)]
const BLOCK: usize = 4_096;

/// Номер журнала в каталоге ключа. Без него ключ не голосует.
const NUMBER: &str = "vote-journal";
/// Сюда переименовывают номер, когда журналу больше нельзя верить. Новый журнал такому ключу не создают.
const LOST: &str = "vote-journal-lost";
/// Отложенные записи проходят границу не позже этого размера. Группа, повторы и шесть остановок меньше части.
const GROUP: usize = 4_194_304;

/// Журнал голосов одной пары «комитет и ключ». `J` — каталог журнала, `K` — каталог рядом с ключом.
pub struct VoteLog<J, K> {
    /// После ошибки журнала нет: писать и подписывать нечем.
    journal: Option<Journal<VoteData, J>>,
    keys: K,
    state: State,
    /// Записи, которые ещё не прошли границу.
    pending: Vec<VoteData>,
    pending_size: usize,
}

/// Длина записи в журнале.
fn size(data: &VoteData) -> Result<usize, Error> {
    let frame = Frame {
        number: Num::new(1)?,
        data: data.clone(),
        hash: [0; 32],
    };
    Ok(write(&frame).len())
}

/// Подписанные байты.
fn signed_bytes(message: &Message) -> Vec<u8> {
    match message {
        Message::Proposal(message) => write(message),
        Message::Vote(message) => write(message),
    }
}

/// Отнять номер у ключа. Если не вышло, ошибка говорит и об этом: остаётся завершить процесс.
fn forget(keys: &mut impl Disk, error: io::Error) -> Error {
    let result = keys.list().and_then(|names| {
        if names.iter().any(|name| name == NUMBER) {
            keys.rename(NUMBER, LOST)?;
        }
        keys.sync_dir()
    });
    match result {
        Ok(()) => Error::Disk(error),
        Err(second) => Error::Disk(io::Error::other(format!(
            "{error}; номер журнала остался у ключа: {second}"
        ))),
    }
}

impl<J: Disk, K: Disk> VoteLog<J, K> {
    /// Создать журнал для нового ключа. Вызывают один раз, при выпуске ключа. `number` — 32 случайных байта.
    ///
    /// Если вызов не вернул журнал, ключ ещё не голосовал. Каталог бросают, а если номер у ключа уже лежит, то и ключ.
    pub fn create(disk: J, keys: K, number: Hash, summary: Summary) -> Result<Self, Error> {
        Self::begin(keys, number, summary, || Journal::create(disk, number))
    }

    /// Другая длина части нужна только тестам и опытам: новая часть должна наступать быстро.
    #[doc(hidden)]
    pub fn create_sized(
        disk: J,
        keys: K,
        number: Hash,
        summary: Summary,
        size: usize,
    ) -> Result<Self, Error> {
        Self::begin(keys, number, summary, || {
            Journal::create_sized(disk, number, size)
        })
    }

    fn begin(
        mut keys: K,
        number: Hash,
        summary: Summary,
        create: impl FnOnce() -> Result<Journal<VoteData, J>, Error>,
    ) -> Result<Self, Error> {
        let names = keys.list().map_err(Error::Unread)?;
        if names.iter().any(|name| name == NUMBER || name == LOST) {
            return Err(Error::Refused("у ключа уже был журнал"));
        }
        let first = VoteData::Summary(Box::new(summary.clone()));
        let journal = create()?.commit(vec![first], Vec::new)?;
        keys.create(NUMBER, &number)?;
        keys.sync_dir()?;
        Ok(Self {
            state: State::new(journal.part(), summary),
            journal: Some(journal),
            keys,
            pending: Vec::new(),
            pending_size: 0,
        })
    }

    /// Открыть журнал после любой остановки.
    pub fn open(disk: J, keys: K) -> Result<Self, Error> {
        Self::resume(keys, |number, each| Journal::open(disk, Some(number), each))
    }

    #[doc(hidden)]
    pub fn open_sized(disk: J, keys: K, size: usize) -> Result<Self, Error> {
        Self::resume(keys, |number, each| {
            Journal::open_sized(disk, Some(number), size, each)
        })
    }

    fn resume(
        mut keys: K,
        open: impl FnOnce(Hash, &mut dyn FnMut(Place, VoteData)) -> Result<Journal<VoteData, J>, Error>,
    ) -> Result<Self, Error> {
        let names = keys.list().map_err(Error::Unread)?;
        if !names.iter().any(|name| name == NUMBER) {
            return Err(Error::Lost("нет номера журнала у ключа"));
        }
        let number = keys.read(NUMBER).map_err(Error::Unread)?;
        let number = (number.try_into()).map_err(|_| Error::Lost("номер журнала испорчен"))?;
        // Выпуск ключа мог оборваться до этой фиксации. Без неё номер пропал бы уже после подписи.
        // Ошибка каталога ключа номер не отнимает: журнал цел, подписи ещё не было.
        keys.sync_dir()?;
        let mut state: Result<Option<State>, &'static str> = Ok(None);
        let journal = open(number, &mut |Place { part, .. }, data| {
            state = match (mem::replace(&mut state, Ok(None)), data) {
                (Ok(None), VoteData::Summary(summary)) => Ok(Some(State::new(part, *summary))),
                (Ok(None), _) => Err("первая запись — не сводка"),
                (Ok(Some(mut state)), data) => state.apply(part, data).map(|()| Some(state)),
                (lost, _) => lost,
            };
        });
        let journal = match journal {
            Err(Error::Disk(error)) => return Err(forget(&mut keys, error)),
            other => other?,
        };
        let state = state.map_err(Error::Lost)?;
        Ok(Self {
            journal: Some(journal),
            keys,
            state: state.ok_or(Error::Lost("в журнале нет записей"))?,
            pending: Vec::new(),
            pending_size: 0,
        })
    }

    /// Состояние после последней границы. Отложенных записей в нём ещё нет.
    pub fn state(&self) -> &State {
        &self.state
    }

    fn check_open(&self) -> Result<(), Error> {
        let open = self.journal.is_some();
        open.then_some(())
            .ok_or(Error::Refused("журнал закрыт после ошибки"))
    }

    /// Добавить данные высоты или вход ядра. Границу они пройдут не позже следующей подписи.
    pub fn add(&mut self, data: VoteData) -> Result<(), Error> {
        self.check_open()?;
        match &data {
            VoteData::Signed(_)
            | VoteData::Ready(_)
            | VoteData::Stop(_)
            | VoteData::Exit(_)
            | VoteData::Summary(_) => return Err(Error::Refused("у этой записи свой вызов")),
            _ if !self.state.is_ours(&data) => {
                return Err(Error::Refused("запись другой сети или комитета"));
            }
            _ => {}
        }
        self.pending_size += size(&data)?;
        self.pending.push(data);
        if self.pending_size >= GROUP {
            self.commit()?;
        }
        Ok(())
    }

    /// Провести отложенные записи через границу.
    pub fn commit(&mut self) -> Result<(), Error> {
        self.check_open()?;
        if self.pending.is_empty() {
            return Ok(());
        }
        let group = mem::take(&mut self.pending);
        self.pending_size = 0;
        let opening = self.state.opening();
        let mut before = 0;
        self.change(|journal| {
            before = journal.part();
            journal.commit(group.clone(), || opening.clone())
        })?;
        let part = self.journal.as_ref().map_or(0, Journal::part);
        let opening = if part == before { Vec::new() } else { opening };
        for data in opening.into_iter().chain(group) {
            if let Err(why) = self.state.apply(part, data) {
                self.journal = None;
                return Err(Error::Lost(why));
            }
        }
        Ok(())
    }

    /// Действие с журналом. После ошибки журнала больше нет, а после [`Error::Disk`] — и номера у ключа.
    fn change(
        &mut self,
        action: impl FnOnce(Journal<VoteData, J>) -> Result<Journal<VoteData, J>, Error>,
    ) -> Result<(), Error> {
        let journal = self.journal.take();
        let journal = journal.ok_or(Error::Refused("журнал закрыт после ошибки"))?;
        match action(journal) {
            Ok(journal) => self.journal = Some(journal),
            Err(Error::Disk(error)) => return Err(forget(&mut self.keys, error)),
            Err(other) => return Err(other),
        }
        Ok(())
    }

    /// Просьба подписать предложение, предголос или голос. `None` — отказ.
    ///
    /// `admitted` — у узла есть допуск. `signer` получает подписанные байты; библиотеку и ключ знает он.
    /// Блокировка и возможное решение — из состояния ядра.
    pub fn sign(
        &mut self,
        admitted: bool,
        message: Message,
        locked: Option<Point>,
        candidate: Option<Point>,
        signer: impl FnOnce(&[u8]) -> Option<Signature>,
    ) -> Result<Option<Signature>, Error> {
        self.check_open()?;
        if !admitted || self.state.is_stopped() || !self.state.is_our_place(state::place(&message))
        {
            return Ok(None);
        }
        if self.state.is_later(&message) {
            let Some(signature) = signer(&signed_bytes(&message)) else {
                return Ok(None);
            };
            let signed = Valid::new(Signed {
                message,
                signature: signature.clone(),
                locked,
                candidate,
            });
            let signed = signed.map_err(|_| Error::Refused("блокировка не подходит к голосу"))?;
            self.pending.push(VoteData::Signed(Box::new(signed)));
            self.commit()?;
            return Ok(Some(signature));
        }
        if let Some(signature) = self.state.signature(&message).cloned() {
            self.commit()?;
            return Ok(Some(signature));
        }
        self.stop(Stop::SecondMessage(Box::new(message)))?;
        Ok(None)
    }

    /// Просьба подписать готовность. На один номер плана — одна готовность.
    pub fn sign_ready(
        &mut self,
        admitted: bool,
        message: ReadyMessage,
        signer: impl FnOnce(&[u8]) -> Option<Signature>,
    ) -> Result<Option<Signature>, Error> {
        self.check_open()?;
        if !admitted || self.state.is_stopped() || !self.state.is_our_place(&message.place) {
            return Ok(None);
        }
        if self.state.is_later_ready(&message) {
            let Some(signature) = signer(&write(&message)) else {
                return Ok(None);
            };
            let ready = Ready {
                message,
                signature: signature.clone(),
            };
            self.pending.push(VoteData::Ready(Box::new(ready)));
            self.commit()?;
            return Ok(Some(signature));
        }
        if let Some(signature) = self.state.ready_signature(&message).cloned() {
            self.commit()?;
            return Ok(Some(signature));
        }
        self.stop(Stop::SecondReady(Box::new(message)))?;
        Ok(None)
    }

    /// Остановить узел. Причина переживёт перезапуск. Неснятая остановка той же причины уже есть — новой не пишут.
    pub fn stop(&mut self, stop: Stop) -> Result<(), Error> {
        self.check_open()?;
        let reason = mem::discriminant(&stop);
        let mut stops = self.state.stops().iter();
        if stops.any(|kept| mem::discriminant(kept) == reason) {
            return Ok(());
        }
        self.pending.push(VoteData::Stop(stop));
        match self.commit() {
            // Подпись при нехватке места не вышла, но об остановке узел без записи забудет.
            Err(Error::Full(error)) => Err(forget(&mut self.keys, error)),
            other => other,
        }
    }

    /// Снять одну остановку. Подтверждено ли основание, решает вызывающий.
    pub fn exit(&mut self, exit: Exit) -> Result<(), Error> {
        self.check_open()?;
        (self.state.find_stop(&exit.stop, exit.ground)).map_err(Error::Refused)?;
        self.pending.push(VoteData::Exit(exit));
        self.commit()
    }

    /// Сверить с журналом сообщение под своим ключом, которое пришло извне. Подпись проверил вызывающий.
    ///
    /// `false` — такого сообщения узел не подписывал: свидетельство записано, узел остановлен.
    pub fn check_own(&mut self, message: AlienMessage) -> Result<bool, Error> {
        self.check_open()?;
        let state = &self.state;
        let vote = match &message {
            AlienMessage::Vote(vote) => Message::Vote(vote.message.clone()),
            AlienMessage::Proposal(proposal) => Message::Proposal(proposal.message.clone()),
            AlienMessage::Ready(ready) => {
                let ready = &ready.message;
                if !state.is_our_place(&ready.place) {
                    return Err(Error::Refused("сообщение другой сети или комитета"));
                }
                // Готовности раньше последней могли уйти со старой частью.
                let past = state
                    .ready()
                    .is_some_and(|last| ready.plan < last.message.plan);
                if past || state.ready_signature(ready).is_some() {
                    return Ok(true);
                }
                self.stop(Stop::AlienSignature(message))?;
                return Ok(false);
            }
        };
        let place = state::place(&vote);
        if !state.is_our_place(place) {
            return Err(Error::Refused("сообщение другой сети или комитета"));
        }
        let checked = state.is_kept(place.height) || state.is_later(&vote);
        if !checked || state.signature(&vote).is_some() {
            return Ok(true);
        }
        self.stop(Stop::AlienSignature(message))?;
        Ok(false)
    }

    /// Удалить старые части. `decided` — последняя решённая высота: её записи и всё позже остаются.
    // shortcut: кворум раунда vr уходит со старой частью, а A08 хранит его 21 сутки. Отдельно его сохранит orvion-x09.29.
    pub fn compact(&mut self, decided: u64) -> Result<(), Error> {
        self.check_open()?;
        let Some(part) = self.state.needed_part(decided) else {
            return Ok(());
        };
        if self.state.is_first_part(part) {
            return Ok(());
        }
        self.change(|journal| journal.drop_before(part))?;
        self.state.drop_before(part);
        Ok(())
    }
}
