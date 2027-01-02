//! Приём запросов и чтение статуса у D: docs/d3/a10-ledger.md#intake.
//! Переход только выбирает запись и сообщения: состояние меняет [`Ledger::accept`].

#[cfg(test)]
pub(crate) mod tests;

use types::{
    Action, Amount, Answer, FormError, Ids, Intent, Label, List, Marks, Number, Request, Version,
};

use crate::local::is_local;
use crate::message::{FromDecider, Step, ToParticipant};
use crate::record::{Binding, Content, Denial, Status};
use crate::state::{Decider, Ledger, Reply, Role, Stop};

/// Настройка D. За один переход не меняется.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings<I: Ids = Marks> {
    pub chain_id: Label,
    pub intent_v: Version,
    pub protection_v: Version,
    /// Номер действующей карты.
    pub map: Number,
    pub rules_v: Version,
    pub epoch: Number,
    /// Карта «право → комитет». У P0 она пустая: `()`.
    pub homes: I::Homes,
}

/// Ответ на запрос: первая сработавшая строка таблицы приёма, без строки 7 (окна в P0 нет).
/// `fee` и `fee_base` — комиссия на этот момент, статусу они не нужны.
pub fn receive<I: Ids>(
    ledger: &Ledger<I>,
    settings: &Settings<I>,
    request: &Request<I>,
    fee: Amount,
    fee_base: Amount,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    let decider = decider(ledger)?;
    let key = request.key();
    // Строка 1.
    if !well_formed(settings, request, fee) {
        return Ok(answer(Answer::FormRefusal));
    }
    // Строки 2 и 3.
    if let Some(saved) = decider.saved(key) {
        return Ok(if saved.action == *request.action() {
            silent(FromDecider::Reply(saved.reply))
        } else {
            answer(Answer::IdempotencyConflict)
        });
    }
    // Строка 4.
    if request.route_map() < settings.map {
        let map = settings.map;
        return Ok(silent(FromDecider::StaleMap { map }));
    }
    let key = key.clone();
    let op_id = request.op_id().clone();
    // У статуса строки 5 нет, поэтому строка 6 идёт у него сразу за строкой 4.
    let permitted = request.authorization().is_some();
    let intent = match request.action() {
        Action::Submit(intent) => intent,
        Action::Status { expiry, .. } => {
            if !permitted {
                return Ok(answer(Answer::AuthorizationRefusal));
            }
            let status = match decider.results.get(&op_id) {
                Some((basis, _)) => Status::Final(basis.outcome()),
                None if decider.bindings.contains_key(&op_id) => Status::Pending,
                None => Status::NotBound,
            };
            return Ok(write(Content::Read {
                key,
                op_id,
                expiry: *expiry,
                position: ledger.position(),
                height: decider.height,
                status,
            }));
        }
    };
    // Строка 5.
    if let Some(binding) = decider.bindings.get(&op_id) {
        if binding.intent != *intent {
            return Ok(answer(Answer::FormRefusal));
        }
        let intent = intent.clone();
        return Ok(write(Content::Link { key, op_id, intent }));
    }
    if !permitted {
        return Ok(answer(Answer::AuthorizationRefusal));
    }
    let fields = intent.fields();
    // Строки 8 и 9.
    let denial = if decider.height > fields.expiry.height() {
        Some(Denial::Expired)
    } else if fee.compare(fields.fee_limit)?.is_gt() {
        Some(Denial::FeeLimit)
    } else {
        None
    };
    if let Some(denial) = denial {
        return Ok(write(Content::Deny {
            key,
            op_id,
            intent: intent.clone(),
            height: decider.height,
            fee,
            denial,
        }));
    }
    // Строка 10.
    let decider = ledger.owner().clone();
    let binding = binding(settings, decider, op_id, intent.clone(), fee, fee_base)?;
    // Местную X дальше ведут записи `Ledger::due`, а не сообщения.
    let asked = if is_local(&binding) {
        &[]
    } else {
        binding.members.as_slice()
    };
    let send = asked
        .iter()
        .map(|to| FromDecider::Participant {
            to: to.clone(),
            message: ToParticipant::Prepare(Box::new(binding.clone())),
        })
        .collect();
    Ok(Step {
        record: Some(Content::Bind { key, binding }),
        send,
    })
}

/// Привязка X, которую записывает D с этой настройкой.
pub fn binding<I: Ids>(
    settings: &Settings<I>,
    decider: Label,
    op_id: I::Op,
    intent: Intent<I>,
    fee: Amount,
    fee_base: Amount,
) -> Result<Binding<I>, FormError> {
    let fields = intent.fields();
    let mut members = vec![
        I::home(&settings.homes, &fields.source),
        I::home(&settings.homes, &fields.recipient),
    ];
    // Оба права у одного комитета: участник один, docs/d3/a08-consensus.md#local.
    members.dedup();
    let members = List::new(members)?;
    Ok(Binding {
        op_id,
        intent,
        rules_v: settings.rules_v,
        epoch: settings.epoch,
        bound_map: settings.map,
        members,
        decider,
        fee,
        fee_base,
    })
}

/// Состояние D из его журнала.
pub(crate) fn decider<I: Ids>(ledger: &Ledger<I>) -> Result<&Decider<I>, Stop> {
    match ledger.role() {
        Role::Decider(decider) | Role::Committee(_, decider) => Ok(decider),
        Role::Participant(_) => Err(Stop::Role),
    }
}

/// Строка 1: сеть, а у подачи ещё версии, разные права и сумма.
/// Права обращения в модели нет: у запроса есть только разрешение на X.
fn well_formed<I: Ids>(settings: &Settings<I>, request: &Request<I>, fee: Amount) -> bool {
    let chain = request.key().chain_id == settings.chain_id;
    let Action::Submit(intent) = request.action() else {
        return chain;
    };
    let fields = intent.fields();
    chain
        && fields.intent_v == settings.intent_v
        && fields.protection_v == settings.protection_v
        && fields.source != fields.recipient
        // Комиссия задана в профиле прогона: другой профиль суммы — не его число.
        && fields.amount.profile() == fee.profile()
        && fields.amount.checked_add(fields.fee_limit).is_ok()
}

fn silent<I: Ids>(message: FromDecider<I>) -> Step<FromDecider<I>, I> {
    Step {
        record: None,
        send: vec![message],
    }
}

fn answer<I: Ids>(answer: Answer) -> Step<FromDecider<I>, I> {
    silent(FromDecider::Reply(Reply { answer, read: None }))
}

/// Ответ клиенту на записанное даёт `Ledger::accept`.
pub(crate) fn write<I: Ids>(content: Content<I>) -> Step<FromDecider<I>, I> {
    Step {
        record: Some(content),
        send: Vec::new(),
    }
}
