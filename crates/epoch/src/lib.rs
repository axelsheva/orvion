//! Назначение составов комитетов на эпоху: docs/d3/a08-consensus.md#assignment. Проект P3, не допущен.
//!
//! Функция только считает: файлов, времени и сети не читает и ничего не пишет.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use format::registry::PlanKind;

/// Байт назначения билета: docs/d2/format.md#purposes.
const TICKET: u8 = 0x50;
/// Наибольшая сумма весов прошедших отсев: столько билетов хешируют.
const TICKETS: u128 = 1 << 20;

pub struct Input {
    /// Число эпохи.
    pub number: [u8; 32],
    pub epoch: u64,
    pub kind: PlanKind,
    /// Номер плана.
    pub plan: u64,
    pub rules: Rules,
    pub committees: Vec<Committee>,
    pub candidates: Vec<Candidate>,
}

/// Правила веса: всё приходит из входа.
pub struct Rules {
    /// Минимальных единиц в 1 ORV.
    pub unit: u64,
    /// Минимум залога, ORV.
    pub minimum: u64,
    /// Делитель веса, ORV.
    pub divisor: u64,
    pub variant: Variant,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Variant {
    /// Вариант 1: только залог.
    Stake,
    /// Вариант 2: залог с надбавкой h.
    History,
}

pub struct Committee {
    pub name: String,
    pub seats: u8,
}

pub struct Candidate {
    /// Один во всём входе; в P3 — право валидатора. Его байты входят в билеты.
    pub key: Vec<u8>,
    /// Ключи голоса и узла записаны.
    pub keys: bool,
    pub operator: Option<String>,
    /// Залог в минимальных единицах.
    pub stake: u64,
    /// Открыт запрос вывода.
    pub exit: bool,
    /// Нарушение доказано.
    pub violation: bool,
    pub availability: Availability,
    /// Надбавка h, в тысячных.
    pub bonus: u64,
    pub mode: Mode,
}

/// Готовое поле входа: функция доступность не измеряет.
#[derive(Clone, Copy, PartialEq)]
pub enum Availability {
    Yes,
    No,
    /// Пробная синхронизация пройдена.
    Synced,
}

#[derive(Clone)]
pub enum Mode {
    Auto,
    Preferred(String),
    Strict(String),
}

/// Причина отказа. Порядок вариантов — порядок причин: docs/d3/a08-consensus.md#refusal-order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    NoKeys,
    NoOperator,
    Stake,
    Exit,
    Violation,
    Availability,
    Waits,
    NoSeat,
    OperatorLimit,
}

/// Ошибка всего входа.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// Комитетов нет, имя повторено или мест не от 4 до 16.
    Committees,
    /// Ключ кандидата повторён.
    Key,
    /// h больше 100.
    Bonus,
    /// Ноль, минимум меньше делителя или переполнение в правилах веса.
    Rules,
    /// Сумма весов больше предела билетов.
    Weight,
}

#[derive(Debug, PartialEq)]
pub struct Answer {
    /// Всегда `false`: порог захвата (GATE-03) функция не проверяет.
    pub capture_checked: bool,
    pub outcome: Outcome,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    New {
        /// По порядку комитетов.
        committees: Vec<Members>,
        /// Все недопущенные, по байтам ключа.
        refused: Vec<(Vec<u8>, Refusal)>,
    },
    /// Прежний состав у всего плана.
    Previous { committee: String, cause: Cause },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cause {
    /// Меньше четырёх уже при первой расстановке.
    Shortage,
    OperatorLimit,
}

#[derive(Debug, PartialEq)]
pub struct Members {
    pub committee: String,
    /// Порядок очереди: место — номер валидатора в голосах.
    pub members: Vec<Member>,
}

#[derive(Debug, PartialEq)]
pub struct Member {
    pub key: Vec<u8>,
    pub operator: String,
    pub weight: u64,
}

/// Кандидат, прошедший отсев. Очередь сортируют по наименьшему хешу билета и по ключу.
struct Queued<'a> {
    ticket: [u8; 32],
    candidate: &'a Candidate,
    operator: &'a str,
    weight: u64,
}

/// Поставленные по комитетам: номера в очереди. Рядом — непоставленные и их причина.
type Placed = (Vec<Vec<usize>>, Vec<(usize, Refusal)>);

pub fn assign(input: &Input) -> Result<Answer, Error> {
    let committees = committees(input)?;
    let (mut queue, mut refused) = queue(input)?;
    let mut short = None;
    let (seats, unplaced) = loop {
        let (seats, unplaced) = place(&committees, &queue);
        // Первую расстановку помнят: по ней называют причину прежнего состава.
        short.get_or_insert_with(|| seats.iter().map(|s| s.len() < 4).collect::<Vec<_>>());
        match seats.iter().find_map(|s| over(&queue, s)) {
            // Убранный в этот план не возвращается, расстановку делают заново.
            Some(at) => {
                let removed = queue.remove(at);
                refused.push((removed.candidate.key.clone(), Refusal::OperatorLimit));
            }
            None => break (seats, unplaced),
        }
    };
    let answer = |outcome| Answer {
        capture_checked: false,
        outcome,
    };
    if let Some(at) = seats.iter().position(|s| s.len() < 4) {
        let cause = match short {
            Some(short) if short[at] => Cause::Shortage,
            _ => Cause::OperatorLimit,
        };
        return Ok(answer(Outcome::Previous {
            committee: committees[at].name.clone(),
            cause,
        }));
    }
    refused.extend(
        unplaced
            .into_iter()
            .map(|(at, why)| (queue[at].candidate.key.clone(), why)),
    );
    // Ключи не повторяются, поэтому причина в порядок не вмешивается.
    refused.sort_by(|a, b| a.0.cmp(&b.0));
    let member = |&at: &usize| Member {
        key: queue[at].candidate.key.clone(),
        operator: queue[at].operator.into(),
        weight: queue[at].weight,
    };
    let committees = committees
        .iter()
        .zip(&seats)
        .map(|(committee, seats)| Members {
            committee: committee.name.clone(),
            members: seats.iter().map(member).collect(),
        })
        .collect();
    Ok(answer(Outcome::New {
        committees,
        refused,
    }))
}

/// Комитеты по порядку меток: сначала короткое имя, затем байты.
fn committees(input: &Input) -> Result<Vec<&Committee>, Error> {
    let mut sorted: Vec<_> = input.committees.iter().collect();
    sorted.sort_by_key(|c| (c.name.len(), &c.name));
    let repeated = sorted.windows(2).any(|pair| pair[0].name == pair[1].name);
    let seats = sorted.iter().any(|c| !(4..=16).contains(&c.seats));
    if sorted.is_empty() || repeated || seats {
        return Err(Error::Committees);
    }
    Ok(sorted)
}

type Queue<'a> = (Vec<Queued<'a>>, Vec<(Vec<u8>, Refusal)>);

/// Отсев по причинам 1–6, веса и порядок очереди.
fn queue(input: &Input) -> Result<Queue<'_>, Error> {
    let mut keys = BTreeSet::new();
    if !input.candidates.iter().all(|c| keys.insert(&c.key)) {
        return Err(Error::Key);
    }
    if input.candidates.iter().any(|c| c.bonus > 100) {
        return Err(Error::Bonus);
    }
    let rules = &input.rules;
    if rules.unit == 0 || rules.minimum == 0 || rules.divisor == 0 || rules.minimum < rules.divisor
    {
        return Err(Error::Rules);
    }
    let minimum = rules.minimum.checked_mul(rules.unit).ok_or(Error::Rules)?;
    let divisor = rules.divisor.checked_mul(rules.unit).ok_or(Error::Rules)?;

    let mut admitted = Vec::new();
    let mut refused = Vec::new();
    let mut total = 0u128;
    for candidate in &input.candidates {
        let why = match &candidate.operator {
            _ if !candidate.keys => Refusal::NoKeys,
            None => Refusal::NoOperator,
            _ if candidate.stake < minimum => Refusal::Stake,
            _ if candidate.exit => Refusal::Exit,
            _ if candidate.violation => Refusal::Violation,
            _ if candidate.availability == Availability::No => Refusal::Availability,
            Some(operator) => {
                // Множители — u64 и не больше 1100: в u128 помещается всё.
                let (stake, divisor) = (u128::from(candidate.stake), u128::from(divisor));
                let weight = match rules.variant {
                    Variant::Stake => stake / divisor,
                    Variant::History => {
                        stake * (1000 + u128::from(candidate.bonus)) / (1000 * divisor)
                    }
                };
                total = total.saturating_add(weight);
                admitted.push((candidate, operator.as_str(), weight));
                continue;
            }
        };
        refused.push((candidate.key.clone(), why));
    }
    if total > TICKETS {
        return Err(Error::Weight);
    }
    let mut queue: Vec<_> = admitted
        .into_iter()
        .map(|(candidate, operator, weight)| {
            // Не больше `TICKETS`: это проверено суммой.
            let weight = weight as u64;
            Queued {
                ticket: smallest(input, &candidate.key, weight),
                candidate,
                operator,
                weight,
            }
        })
        .collect();
    queue.sort_by(|a, b| (a.ticket, &a.candidate.key).cmp(&(b.ticket, &b.candidate.key)));
    Ok((queue, refused))
}

/// Наименьший хеш билета. Билетов столько, сколько веса, а вес не меньше 1.
fn smallest(input: &Input, key: &[u8], weight: u64) -> [u8; 32] {
    let mut bytes = input.number.to_vec();
    bytes.extend(input.epoch.to_be_bytes());
    bytes.push(input.kind as u8);
    bytes.extend(input.plan.to_be_bytes());
    let head = bytes.len();
    let mut smallest = [u8::MAX; 32];
    for ticket in 0..weight {
        bytes.truncate(head);
        bytes.extend(ticket.to_be_bytes());
        bytes.extend(key);
        smallest = smallest.min(format::hash(TICKET, &bytes));
    }
    smallest
}

/// Одна очередь: режим не даёт права встать раньше.
fn place(committees: &[&Committee], queue: &[Queued]) -> Placed {
    let mut seats: Vec<Vec<usize>> = vec![Vec::new(); committees.len()];
    // Сумма весов поставленных по комитетам.
    let mut load = vec![0u64; committees.len()];
    let mut unplaced = Vec::new();
    for (at, queued) in queue.iter().enumerate() {
        let free = |c: usize, seats: &[Vec<usize>]| seats[c].len() < committees[c].seats.into();
        let chosen = |name: &String| {
            let found = committees.iter().position(|c| c.name == *name);
            found.filter(|&c| free(c, &seats))
        };
        // Из равных `min_by_key` берёт первый по порядку комитетов.
        let any = || {
            (0..committees.len())
                .filter(|&c| free(c, &seats))
                .min_by_key(|&c| (load[c], seats[c].len()))
        };
        let (seat, why) = match &queued.candidate.mode {
            Mode::Auto => (any(), Refusal::NoSeat),
            Mode::Preferred(name) => (chosen(name).or_else(any), Refusal::NoSeat),
            Mode::Strict(name) => (chosen(name), Refusal::Waits),
        };
        match seat {
            Some(c) => {
                seats[c].push(at);
                load[c] += queued.weight;
            }
            None => unplaced.push((at, why)),
        }
    }
    (seats, unplaced)
}

/// Кого убрать из комитета: последнего по очереди участника оператора с наибольшей суммой
/// весов, если она × 5 больше W. Ровно 1/5 проходит.
fn over(queue: &[Queued], seats: &[usize]) -> Option<usize> {
    let mut by = BTreeMap::new();
    for &at in seats {
        *by.entry(queue[at].operator).or_insert(0) += queue[at].weight;
    }
    let total: u64 = by.values().sum();
    let most = by.values().copied().max()?;
    if most * 5 <= total {
        return None;
    }
    seats
        .iter()
        .rfind(|&&at| by[queue[at].operator] == most)
        .copied()
}
