//! Приветствие и подтверждение пары, шаги 2–5: docs/d3/a07-network.md#session, docs/d2/format-net.md#hello.

use crate::Closed;
use format::net::{Agree, AgreeKind, Class, Hello, HelloKind, Joiner, Limits, Pair, Pairs};
use format::record::Hash;
use format::{List, Num, Valid};
use types::Label;

/// Все разрешённые пары, `wire_v` и `protection_v`. Меняет их только новая сборка, отозванной здесь нет.
pub const PAIRS: [(u16, u16); 1] = [(1, 1)];

/// Числа из постоянных этого файла и [`Class::limit`]: они внутри пределов формата.
fn number<const WIDTH: usize, const LOW: u64, const HIGH: u64>(
    value: usize,
) -> Num<WIDTH, LOW, HIGH> {
    Num::new(value as u64).expect("постоянная в пределах формата")
}

pub fn hello(genesis_id: Hash, chain_id: Label, pairs: &[(u16, u16)]) -> Hello {
    let pair = |&(wire_v, protection_v): &(u16, u16)| Pair {
        wire_v: number(wire_v.into()),
        protection_v: number(protection_v.into()),
    };
    let pairs = List::new(pairs.iter().map(pair).collect()).expect("от 1 до 64 пар");
    Hello {
        kind: HelloKind::Hello,
        genesis_id,
        chain_id,
        pairs: Valid::new(pairs).expect("пары по возрастанию"),
        limits: Limits {
            consensus: number(Class::Consensus.limit()),
            settlement: number(Class::Settlement.limit()),
            client: number(Class::Client.limit()),
            history: number(Class::History.limit()),
            bulk: number(Class::Bulk.limit()),
            address: number(Class::Address.limit()),
        },
    }
}

/// Шаг 4: старшая общая защита, для неё — старший общий обмен. Более слабую защиту не берут, даже если
/// для старшей общего обмена нет.
pub fn choose(ours: &[Pair], theirs: &[Pair], actual: u16) -> Result<Pair, Closed> {
    let protection = |pair: &Pair| pair.protection_v.get();
    let best = ours
        .iter()
        .map(protection)
        .filter(|&own| theirs.iter().any(|pair| protection(pair) == own))
        .max()
        .ok_or(Closed::NoVersion)?;
    if best != u64::from(actual) {
        return Err(Closed::Mismatch);
    }
    ours.iter()
        .filter(|pair| protection(pair) == best && theirs.contains(pair))
        .max_by_key(|pair| pair.wire_v.get())
        .cloned()
        .ok_or(Closed::NoVersion)
}

/// Шаги 3 и 4.
pub fn check(ours: &Hello, theirs: &Hello, actual: u16) -> Result<Pair, Closed> {
    if (&ours.genesis_id, &ours.chain_id) != (&theirs.genesis_id, &theirs.chain_id) {
        return Err(Closed::OtherNetwork);
    }
    let pair = choose(ours.pairs.as_slice(), theirs.pairs.as_slice(), actual)?;
    if ours.limits != theirs.limits {
        return Err(Closed::NoVersion);
    }
    Ok(pair)
}

pub enum Step {
    /// Нужны ещё байты.
    More,
    /// Отправить подтверждение.
    Say(Vec<u8>),
    Open(Pair),
}

/// Одна сторона открытия после TLS.
pub struct Greeting<'a> {
    ours: &'a Hello,
    actual: u16,
    pub joiner: Joiner,
    /// Выбранная пара и список пира.
    theirs: Option<(Pair, Pairs)>,
}

impl<'a> Greeting<'a> {
    pub fn new(ours: &'a Hello, actual: u16) -> Self {
        Self {
            ours,
            actual,
            joiner: Joiner::default(),
            theirs: None,
        }
    }

    /// Взять из `stream` следующее сообщение пира.
    pub fn next(&mut self, stream: &mut &[u8]) -> Result<Step, Closed> {
        let message = self.joiner.next(stream).map_err(Closed::Form)?;
        // И кусок другого класса рано: незаконченные сообщения копились бы до срока.
        if !self.joiner.is_only(Class::Hello) {
            return Err(Closed::Early);
        }
        let Some((class, bytes)) = message else {
            return Ok(Step::More);
        };
        if class != Class::Hello {
            return Err(Closed::Early);
        }
        if let Some((pair, pairs)) = &self.theirs {
            let agree: Agree = format::read(&bytes).map_err(Closed::Form)?;
            if (&agree.chosen, &agree.sent, &agree.received) != (pair, pairs, &self.ours.pairs) {
                return Err(Closed::Mismatch);
            }
            return Ok(Step::Open(pair.clone()));
        }
        let hello: Hello = format::read(&bytes).map_err(Closed::Form)?;
        let pair = check(self.ours, &hello, self.actual)?;
        let agree = Agree {
            kind: AgreeKind::Agree,
            chosen: pair.clone(),
            sent: self.ours.pairs.clone(),
            received: hello.pairs.clone(),
        };
        self.theirs = Some((pair, hello.pairs));
        Ok(Step::Say(format::write(&agree)))
    }
}
