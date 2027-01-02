//! Ключ, корни комитета и доказательство ключа: docs/d2/format.md#root.

use crate::record::{Hash, Nothing, Number, OpId, Position, Version};
use crate::registry::{CommitteeValue, MapValue, OfCommittee, PlanValue, RegistryValue};
use crate::wire::{
    Input, List, Refusal, Rule, Valid, Wire, code, link, order, record, variant, write,
};

code! {
    BalanceName {
        1 Free "free",
        2 Reserved "reserved",
        3 OrderReserved "order_reserved",
        4 Pledged "pledged",
        5 AccruedFee "accrued_fee",
    }
}

record! {
    BalanceKey {
        "позиция" position: Position,
        "имя" name: BalanceName,
    }
    SpentKey {
        "позиция" position: Position,
        "replay_key" replay_key: [u8; 16],
    }
    /// Диапазон позиций: начало входит, конец не входит.
    Row {
        "начало" start: [u8; 33],
        "конец" end: [u8; 33],
        "корень" root: Hash,
    }
    Roots {
        "строки" rows: Valid<List<Valid<Row>, 0, 1_024>>,
        "служебное дерево" service: Hash,
    }
    OtherLeaf {
        "путь" path: Hash,
        "хеш значения" value: Hash,
    }
    /// Начало доказательства: от вида ключа зависит, как читать его конец.
    ProofHead {
        "версия" version: Version,
        "ключ" key: Key,
        "корни" roots: Roots,
        "соседи" siblings: List<Hash, 0, 256>,
    }
}

variant! {
    /// Ключ корня. Ключи реестра, 16–19: docs/d2/format-net.md#keys.
    Key {
        1 Balance(BalanceKey) "остаток",
        2 Burned(Nothing) "сжигание",
        3 Spent(SpentKey) "израсходован",
        16 Committee(OfCommittee) "комитет",
        17 Plan(OfCommittee) "план",
        18 Registry(Nothing) "реестр",
        19 Map(Nothing) "карта",
    }
}

impl Rule for Row {
    fn check(&self) -> Result<(), Refusal> {
        link(self.start < self.end)
    }
}

impl Rule for List<Valid<Row>, 0, 1_024> {
    fn check(&self) -> Result<(), Refusal> {
        order(self.as_slice().is_sorted_by(|a, b| a.end <= b.start))
    }
}

/// Конец доказательства: значение ключа, пусто или чужой лист.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tail<V> {
    Value(V),
    Empty,
    Other(OtherLeaf),
}

impl<V: Wire> Wire for Tail<V> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        match input.array()? {
            [1] => V::get(input).map(Self::Value),
            [2] => Ok(Self::Empty),
            [3] => Wire::get(input).map(Self::Other),
            _ => Err(Refusal::Code),
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Value(value) => {
                out.push(1);
                value.put(out);
            }
            Self::Empty => out.push(2),
            Self::Other(leaf) => {
                out.push(3);
                leaf.put(out);
            }
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        let (name, fields) = match self {
            Self::Value(value) => ("значение", value.show()),
            Self::Empty => ("пусто", Nothing {}.show()),
            Self::Other(leaf) => ("чужой лист", leaf.show()),
        };
        crate::json::Json::List(vec![crate::json::Json::Text(name.into()), fields])
    }
}

/// Вид ключа задаёт вид значения в конце доказательства.
macro_rules! ends {
    ($($end:ident($value:ty): $($key:ident)|+;)*) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum End {
            $($end(Tail<$value>),)*
        }

        impl End {
            fn fits(&self, key: &Key) -> bool {
                match self {
                    $(Self::$end(_) => matches!(key, $(Key::$key(_))|+),)*
                }
            }

            /// Конец доказательства ключа `key` из его значения.
            fn of(key: &Key, tail: Tail<Value>) -> Result<Self, Refusal> {
                match key {
                    $($(Key::$key(_))|+ => Ok(Self::$end(match tail {
                        Tail::Value(Value::$end(value)) => Tail::Value(value),
                        Tail::Value(_) => return Err(Refusal::Link),
                        Tail::Empty => Tail::Empty,
                        Tail::Other(leaf) => Tail::Other(leaf),
                    })),)*
                }
            }

            fn get(key: &Key, input: &mut Input<'_>) -> Result<Self, Refusal> {
                match key {
                    $($(Key::$key(_))|+ => Wire::get(input).map(Self::$end),)*
                }
            }

            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$end(tail) => tail.put(out),)*
                }
            }

            /// То же с байтами значения: их хеш стоит в листе дерева.
            pub(crate) fn bytes(&self) -> Tail<Vec<u8>> {
                match self {
                    $(Self::$end(Tail::Value(value)) => Tail::Value(write(value)),)*
                    $(Self::$end(Tail::Empty))|* => Tail::Empty,
                    $(Self::$end(Tail::Other(leaf)))|* => Tail::Other(leaf.clone()),
                }
            }

            #[cfg(test)]
            fn show(&self) -> crate::json::Json {
                match self {
                    $(Self::$end(tail) => tail.show(),)*
                }
            }
        }

        /// Значение ключа корня без кода: так оно лежит в снимке.
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Value {
            $($end($value),)*
        }

        impl Value {
            pub(crate) fn fits(&self, key: &Key) -> bool {
                match self {
                    $(Self::$end(_) => matches!(key, $(Key::$key(_))|+),)*
                }
            }

            pub(crate) fn get(key: &Key, input: &mut Input<'_>) -> Result<Self, Refusal> {
                match key {
                    $($(Key::$key(_))|+ => Wire::get(input).map(Self::$end),)*
                }
            }

            pub(crate) fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$end(value) => value.put(out),)*
                }
            }

            #[cfg(test)]
            pub(crate) fn show(&self) -> crate::json::Json {
                match self {
                    $(Self::$end(value) => value.show(),)*
                }
            }
        }
    };
}

ends! {
    Sum(Number): Balance | Burned;
    Spent(OpId): Spent;
    Committee(CommitteeValue): Committee;
    Plan(PlanValue): Plan;
    Registry(RegistryValue): Registry;
    Map(MapValue): Map;
}

/// Доказательство ключа. Сходится ли оно с корнем, чтение не проверяет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyProof {
    head: ProofHead,
    end: End,
}

impl KeyProof {
    pub fn new(head: ProofHead, end: End) -> Result<Self, Refusal> {
        link(end.fits(&head.key))?;
        Ok(Self { head, end })
    }

    pub(crate) fn of(head: ProofHead, tail: Tail<Value>) -> Result<Self, Refusal> {
        let end = End::of(&head.key, tail)?;
        Ok(Self { head, end })
    }

    pub fn head(&self) -> &ProofHead {
        &self.head
    }

    pub fn end(&self) -> &End {
        &self.end
    }
}

impl Wire for KeyProof {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let head = ProofHead::get(input)?;
        let end = End::get(&head.key, input)?;
        Ok(Self { head, end })
    }

    fn put(&self, out: &mut Vec<u8>) {
        self.head.put(out);
        self.end.put(out);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::record([("", self.head.show()), ("конец", self.end.show())])
    }
}
