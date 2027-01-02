//! Исполнение одного блока: какие записи и в каком порядке он даёт. Порядок: docs/d3/a08-consensus.md#record-order.
//! Правила денег живут в `ledger`, здесь только порядок и ссылки между записями.

use crate::convert::{
    Around, Bytes, amount, binding_in, content_out, expiry, intent_in, number, op_in, out,
    position, reason_in, request_in, side,
};
use crate::{Caller, Fault, Lack, State};
use format::block::{Confirm, Entry, Source, Status, Submit};
use format::proof::{self, Purpose, Trusted};
use format::record::{
    Basis, Content, Foreign, Ground, Hash, Method, Own, Permit, Positive, Record, Version,
};
use format::{Num, write};
use ledger::intake::{self, Settings};
use ledger::local::Side;
use ledger::message::{FromDecider, ToDecider, ToParticipant};
use ledger::record::{self as rules, Binding, Verdict};
use ledger::state::{Ledger, Role, Stop};
use ledger::{decision, participant};
use std::collections::{BTreeMap, BTreeSet};
use types::{Label, Outcome, Request};

/// Столько итогов по сроку несёт один блок, остальные — следующий. Без предела X с одним сроком
/// сделали бы верный блок невозможным.
pub(crate) const EXPIRED: usize = 256;

/// Почему вход не исполнен.
pub(crate) enum Halt {
    /// Блок с ним неверен. До первой записи входа состояние прежнее.
    Fault(Fault),
    Lack(Lack),
}

impl From<Fault> for Halt {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}

impl From<Lack> for Halt {
    fn from(lack: Lack) -> Self {
        Self::Lack(lack)
    }
}

/// Остановка `ledger` значит, что такого блока быть не может.
impl From<Stop> for Halt {
    fn from(_: Stop) -> Self {
        wrong("остановка правил денег")
    }
}

fn wrong(why: &'static str) -> Halt {
    Halt::Fault(Fault::Rule(2, why))
}

fn need(holds: bool, why: &'static str) -> Result<(), Halt> {
    if holds { Ok(()) } else { Err(wrong(why)) }
}

/// X, которым блок несёт и привязку, и ABORT в любом порядке, а у участника до блока по ним ничего нет.
/// Привязка тогда записей не даёт: docs/d2/format.md#block.
pub(crate) type Aborted = BTreeMap<[u8; 65], Binding<Bytes>>;

pub(crate) struct Run<'a> {
    state: &'a State,
    /// Нет только после остановки внутри записи: дальше исполнять нечего.
    ledger: Option<Ledger<Bytes>>,
    pub records: Vec<Record>,
    /// Привязки рядом с ABORT, которые уже промолчали: у одной X такая одна.
    silent: BTreeSet<[u8; 65]>,
}

/// Запись чужого журнала, которую принёс вход 3.
struct Brought<'a> {
    owner: &'a Label,
    epoch: u64,
    content: &'a Content,
    ground: Ground,
}

impl<'a> Run<'a> {
    /// Запись высоты и итоги по сроку: они не зависят от входов.
    pub fn start(state: &'a State, height: Positive) -> Result<Self, Halt> {
        let mut run = Self {
            state,
            ledger: Some(state.ledger.clone()),
            records: Vec::new(),
            silent: BTreeSet::new(),
        };
        let height = crate::convert::height(height.get())?;
        let step = decision::step(
            run.ledger()?,
            &state.settings,
            decision::Event::Height(height),
        )?;
        run.write(step.record.ok_or(Stop::Contradiction)?, None, &[])?;
        // shortcut: перебор всех привязок. Заменить указателем по сроку, когда открытых X станут тысячи.
        let decider = run.decider()?;
        let late: Vec<_> = decider
            .bindings
            .iter()
            .filter(|(op_id, binding)| {
                binding.intent.fields().expiry.height() < height
                    && !decider.results.contains_key(*op_id)
            })
            .map(|(op_id, _)| *op_id)
            .take(EXPIRED)
            .collect();
        for op_id in late {
            run.settle(op_id)?;
        }
        Ok(run)
    }

    pub fn finish(self) -> Result<(Ledger<Bytes>, Vec<Record>), Halt> {
        Ok((self.ledger.ok_or(Stop::Contradiction)?, self.records))
    }

    fn ledger(&self) -> Result<&Ledger<Bytes>, Stop> {
        self.ledger.as_ref().ok_or(Stop::Contradiction)
    }

    fn decider(&self) -> Result<&ledger::state::Decider<Bytes>, Stop> {
        match self.ledger()?.role() {
            Role::Committee(_, decider) => Ok(decider),
            _ => Err(Stop::Role),
        }
    }

    fn rights(&self) -> Result<&ledger::state::Participant<Bytes>, Stop> {
        match self.ledger()?.role() {
            Role::Committee(rights, _) => Ok(rights),
            _ => Err(Stop::Role),
        }
    }

    /// Принять запись. Ответ — её номер в журнале.
    fn write(
        &mut self,
        content: rules::Content<Bytes>,
        ground: Option<&Ground>,
        members: &[Label],
    ) -> Result<Ground, Stop> {
        self.write_side(content, ground, members, None)
    }

    fn write_side(
        &mut self,
        content: rules::Content<Bytes>,
        ground: Option<&Ground>,
        members: &[Label],
        side: Option<Side>,
    ) -> Result<Ground, Stop> {
        let ledger = self.ledger.take().ok_or(Stop::Contradiction)?;
        let around = Around {
            ground,
            members,
            side,
        };
        let bytes = content_out(ledger.owner(), &content, &around).ok_or(Stop::Contradiction)?;
        let record = ledger.propose(content)?;
        let seq = out(record.seq.number().get());
        self.records.push(Record {
            store_v: Version,
            owner: record.owner.clone(),
            seq,
            content: bytes,
        });
        self.ledger = Some(ledger.accept(record)?.0);
        Ok(Ground::Own(Own { seq }))
    }

    /// Проверка итога X. Свой комитет применяет итог сразу.
    fn settle(&mut self, op_id: [u8; 65]) -> Result<(), Stop> {
        let event = decision::Event::Check(op_id);
        let step = decision::step(self.ledger()?, &self.state.settings, event)?;
        let Some(content) = step.record else {
            return Ok(());
        };
        let binding = self.decider()?.bindings.get(&op_id);
        let members = binding.ok_or(Stop::Contradiction)?.members.clone();
        let ground = self.write(content, None, members.as_slice())?;
        self.deliver(step.send, &ground, members.as_slice())
    }

    /// Сообщения D своему комитету исполняют в том же блоке. Чужим их несёт подтверждение по X.
    fn deliver(
        &mut self,
        messages: Vec<FromDecider<Bytes>>,
        ground: &Ground,
        members: &[Label],
    ) -> Result<(), Stop> {
        for message in messages {
            if let FromDecider::Participant { to, message } = message
                && to == *self.ledger()?.owner()
            {
                self.act(message, ground, members)?;
            }
        }
        Ok(())
    }

    /// Переход участника. Если D — этот же комитет, свидетельство учитывают следом.
    fn act(
        &mut self,
        message: ToParticipant<Bytes>,
        ground: &Ground,
        members: &[Label],
    ) -> Result<(), Stop> {
        let step = participant::step(self.ledger()?, participant::Event::Message(message))?;
        let Some(content) = step.record else {
            return Ok(());
        };
        let own = self.write(content, Some(ground), members)?;
        for message in step.send {
            if let ToDecider::Evidence {
                op_id,
                participant,
                verdict,
            } = message
                && self.decider()?.bindings.contains_key(&op_id)
            {
                self.count(op_id, participant, verdict, &own)?;
            }
        }
        Ok(())
    }

    /// Учёт свидетельства и сразу проверка итога.
    fn count(
        &mut self,
        op_id: [u8; 65],
        participant: Label,
        verdict: Verdict,
        ground: &Ground,
    ) -> Result<(), Stop> {
        let event = decision::Event::Message(ToDecider::Evidence {
            op_id,
            participant,
            verdict,
        });
        let step = decision::step(self.ledger()?, &self.state.settings, event)?;
        let Some(content) = step.record else {
            return Ok(());
        };
        let binding = self.decider()?.bindings.get(&op_id);
        let members = binding.ok_or(Stop::Contradiction)?.members.clone();
        self.write(content, Some(ground), members.as_slice())?;
        self.settle(op_id)
    }

    /// Исполнить вход. Вход без записи делает блок неверным: иначе ведущий набил бы блок повторами.
    pub fn entry(
        &mut self,
        entry: &Entry,
        source: Option<&Source>,
        aborted: &Aborted,
        caller: &mut Caller<'_>,
    ) -> Result<(), Halt> {
        let before = self.records.len();
        let may_be_silent = match (entry, source) {
            (Entry::Submit(submit), _) => self.submit(submit, caller).map(|()| false)?,
            (Entry::Status(status), _) => self.status(status, caller).map(|()| false)?,
            (Entry::Confirm(confirm), Some(source)) => self.confirm(confirm, source, aborted)?,
            _ => return Err(Fault::Later("вход, которого P1 не исполняет").into()),
        };
        need(
            may_be_silent || self.records.len() > before,
            "вход не дал записи",
        )
    }

    fn submit(&mut self, submit: &Submit, caller: &mut Caller<'_>) -> Result<(), Halt> {
        let (genesis_id, intent) = (&self.state.genesis_id, &submit.intent);
        let request = &submit.request;
        let op_id = proof::op_id(genesis_id, intent);
        need(request.method == Method::Submit, "метод не «подача»")?;
        need(
            request.request_id.position == position(intent.source),
            "ключ запроса не с позиции отправителя",
        )?;
        self.owns(&intent.source)?;
        need(
            proof::right(&submit.permit.key) == intent.source,
            "разрешил не отправитель",
        )?;
        need(request.authority == intent.source, "подал не отправитель")?;
        let action = proof::action(genesis_id, intent);
        check(Purpose::Action, &submit.permit, &action, caller)?;
        let appeal = proof::appeal(genesis_id, request, &op_id, intent.expiry);
        self.appeal(&submit.appeal, &request.authority, &appeal, caller)?;
        let request = Request::submit(
            request.chain_id.clone(),
            request.authority,
            request_in(&request.request_id),
            op_in(&op_id),
            intent_in(intent)?,
            Some(intent.source),
            self.state.settings.map,
        )
        .map_err(Stop::from)?;
        self.receive(&request)
    }

    fn status(&mut self, status: &Status, caller: &mut Caller<'_>) -> Result<(), Halt> {
        let request = &status.request;
        need(request.method == Method::Status, "метод не «статус»")?;
        need(
            request.request_id.position == status.op_id.position,
            "ключ запроса не с позиции X",
        )?;
        self.owns(&status.op_id.position.right)?;
        let appeal = proof::appeal(
            &self.state.genesis_id,
            request,
            &status.op_id,
            status.expiry,
        );
        self.appeal(&status.appeal, &request.authority, &appeal, caller)?;
        let request = Request::status(
            request.chain_id.clone(),
            request.authority,
            request_in(&request.request_id),
            op_in(&status.op_id),
            expiry(status.expiry)?,
            Some(request.authority),
            self.state.settings.map,
        );
        self.receive(&request)
    }

    /// Право ведёт этот комитет: он и решает X.
    fn owns(&self, right: &Hash) -> Result<(), Halt> {
        let home = <Bytes as types::Ids>::home(&self.state.settings.homes, right);
        need(home == *self.ledger()?.owner(), "право другого комитета")
    }

    fn appeal(
        &self,
        appeal: &Permit,
        authority: &Hash,
        message: &[u8],
        caller: &mut Caller<'_>,
    ) -> Result<(), Halt> {
        need(
            proof::right(&appeal.key) == *authority,
            "обратился не владелец ключа запроса",
        )?;
        check(Purpose::Appeal, appeal, message, caller)
    }

    fn receive(&mut self, request: &Request<Bytes>) -> Result<(), Halt> {
        let zero = amount(0)?;
        let step = intake::receive(self.ledger()?, &self.state.settings, request, zero, zero)?;
        let Some(content) = step.record else {
            return Ok(());
        };
        let members = match &content {
            rules::Content::Bind { binding, .. } => binding.members.as_slice().to_vec(),
            _ => Vec::new(),
        };
        let ground = self.write(content, None, &members)?;
        self.local()?;
        Ok(self.deliver(step.send, &ground, &members)?)
    }

    /// Остальная цепочка местной X: docs/d3/a08-consensus.md#local. У остальных входов она пуста.
    fn local(&mut self) -> Result<(), Stop> {
        let mut outcome = None;
        while let Some((side, content)) = self.ledger()?.due().cloned() {
            let is_outcome = matches!(content, rules::Content::Result { .. });
            let own = self.write_side(content, outcome.as_ref(), &[], Some(side))?;
            if is_outcome {
                outcome = Some(own);
            }
        }
        Ok(())
    }

    /// `true` — вход верен и без записи.
    fn confirm(
        &mut self,
        confirm: &Confirm,
        source: &Source,
        aborted: &Aborted,
    ) -> Result<bool, Halt> {
        let header = &source.header;
        let brought = Brought {
            owner: &header.place.committee,
            epoch: header.place.epoch.get(),
            content: &confirm.path.record.content,
            ground: Ground::Foreign(Foreign {
                committee: header.place.committee.clone(),
                block: proof::block_id(header),
                place: confirm.path.place,
            }),
        };
        need(
            *brought.owner != *self.ledger()?.owner(),
            "подтверждение своей записи",
        )?;
        match brought.content {
            Content::Bind(bind) => {
                let binding = self.foreign_binding(&bind.binding, &brought)?;
                if aborted.contains_key(&binding.op_id) {
                    return Ok(self.silent.insert(binding.op_id));
                }
                let members = binding.members.clone();
                let message = ToParticipant::Prepare(Box::new(binding));
                self.act(message, &brought.ground, members.as_slice())?;
            }
            Content::Outcome(result) => {
                let op_id = op_in(&result.op_id);
                let binding = match self.rights()?.operations.get(&op_id) {
                    Some(operation) => operation.binding.as_ref(),
                    None => aborted.get(&op_id),
                }
                .ok_or_else(|| wrong("итог без привязки"))?;
                need(binding.decider == *brought.owner, "итог не от D")?;
                let members = binding.members.clone();
                let outcome = match result.basis {
                    Basis::Complete => Outcome::Commit,
                    Basis::SenderRefused | Basis::RecipientRefused | Basis::Expired => {
                        Outcome::Abort
                    }
                };
                let message = ToParticipant::Decision { op_id, outcome };
                self.act(message, &brought.ground, members.as_slice())?;
            }
            Content::Prepare(prepare) => {
                self.answered(&prepare.binding, prepare.side, Verdict::Prepared, &brought)?;
            }
            Content::Refuse(refuse) => {
                let verdict = reason_in(refuse.reason);
                self.answered(&refuse.binding, refuse.side, verdict, &brought)?;
            }
            _ => return Err(wrong("запись, которая сюда не ведёт")),
        }
        Ok(false)
    }

    /// Привязка чужого D такая, какую он обязан был записать по этой карте.
    fn foreign_binding(
        &self,
        binding: &format::record::Binding,
        brought: &Brought<'_>,
    ) -> Result<Binding<Bytes>, Halt> {
        let state = self.state;
        let op_id = proof::op_id(&state.genesis_id, &binding.intent);
        need(op_id == binding.op_id, "X не от этого намерения")?;
        let settings = Settings {
            epoch: number(brought.epoch)?,
            ..state.settings.clone()
        };
        let home = <Bytes as types::Ids>::home(&settings.homes, &binding.intent.source);
        need(home == *brought.owner, "привязал не комитет отправителя")?;
        let intent = intent_in(&binding.intent)?;
        need(
            intent.fields().chain_id == settings.chain_id,
            "намерение другой сети",
        )?;
        let zero = amount(0)?;
        let expected = intake::binding(&settings, home, op_in(&op_id), intent, zero, zero)
            .map_err(Stop::from)?;
        need(binding_in(binding)? == expected, "привязка не по карте")?;
        need(
            expected.members.as_slice().contains(self.ledger()?.owner()),
            "этот комитет не участник",
        )?;
        Ok(expected)
    }

    /// Ответ чужого участника на запрос подготовки.
    fn answered(
        &mut self,
        binding: &format::record::Binding,
        given: format::record::Side,
        verdict: Verdict,
        brought: &Brought<'_>,
    ) -> Result<(), Halt> {
        let op_id = op_in(&binding.op_id);
        let known = self.decider()?.bindings.get(&op_id);
        let known = known.ok_or_else(|| wrong("свидетельство без привязки"))?;
        need(binding_in(binding)? == *known, "свидетельство о другой X")?;
        let members = known.members.as_slice();
        need(members.contains(brought.owner), "свидетель не участник")?;
        need(side(members, brought.owner) == given, "сторона не та")?;
        Ok(self.count(op_id, brought.owner.clone(), verdict, &brought.ground)?)
    }

    /// Привязки, которым этот же набор входов несёт ABORT. Спрашивают до первого входа.
    pub fn aborted<'e>(
        &self,
        entries: impl Iterator<Item = (&'e Entry, Option<&'e Source>)> + Clone,
    ) -> Result<Aborted, Stop> {
        let known = &self.rights()?.operations;
        let me = self.ledger()?.owner();
        let brought = |(entry, source): (&'e Entry, Option<&'e Source>)| match (entry, source) {
            (Entry::Confirm(confirm), Some(source)) => {
                Some((&confirm.path.record.content, &source.header))
            }
            _ => None,
        };
        let ended: Vec<_> = entries
            .clone()
            .filter_map(brought)
            .filter_map(|(content, _)| match content {
                Content::Outcome(result) if result.basis != Basis::Complete => {
                    Some(op_in(&result.op_id))
                }
                _ => None,
            })
            .collect();
        Ok(entries
            .filter_map(brought)
            .filter_map(|(content, _)| match content {
                Content::Bind(bind) => binding_in(&bind.binding).ok(),
                _ => None,
            })
            // Чужая X сюда не годится ни с какой парой: сборку из-за неё не начинают заново.
            .filter(|binding| binding.members.as_slice().contains(me))
            .filter(|binding| ended.contains(&binding.op_id) && !known.contains_key(&binding.op_id))
            .map(|binding| (binding.op_id, binding))
            .collect())
    }
}

/// Ту же запись второй раз не берут.
pub(crate) fn once(is_first: bool) -> Result<(), Halt> {
    need(is_first, "подтверждение повторено")
}

/// Меняет ли этот вход ответ [`Run::aborted`].
pub(crate) fn is_paired(entry: &Entry, aborted: &Aborted) -> bool {
    let Entry::Confirm(confirm) = entry else {
        return false;
    };
    match &confirm.path.record.content {
        Content::Bind(bind) => aborted.contains_key(&op_in(&bind.binding.op_id)),
        Content::Outcome(result) => aborted.contains_key(&op_in(&result.op_id)),
        _ => false,
    }
}

/// Подпись клиента.
fn check(
    purpose: Purpose,
    permit: &Permit,
    message: &[u8],
    caller: &mut Caller<'_>,
) -> Result<(), Halt> {
    caller.proceed()?;
    need(
        proof::signed(purpose, &permit.key, message, &permit.signature),
        "подпись клиента неверна",
    )
}

/// Источник и путь до его записи. Ответ зависит только от байтов, состояние комитета не нужно.
pub(crate) fn proven(
    state: &State,
    source: &format::Valid<Source>,
    confirm: &Confirm,
) -> Result<(), Halt> {
    let trusted = Trusted {
        genesis_id: state.genesis_id,
        chain_id: state.settings.chain_id.clone(),
        committee: source.header.place.committee.clone(),
    };
    proof::check_path(source, &confirm.path, &trusted, |_| true)
        .map_err(|_| wrong("путь до записи не сходится"))
}

/// Сколько байт займут записи в теле.
pub(crate) fn size(records: &[Record]) -> usize {
    records.iter().map(|record| write(record).len()).sum()
}

/// Число записей или место: предел дал формат.
pub(crate) fn count<const LOW: u64, const HIGH: u64>(
    value: usize,
) -> Result<Num<4, LOW, HIGH>, Halt> {
    Num::new(value as u64).map_err(|_| wrong("записей больше предела"))
}
