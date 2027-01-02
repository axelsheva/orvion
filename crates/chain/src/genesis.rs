//! Genesis из раздела `[genesis]` файла опыта и начала комитетов: docs/d2/format-net.md#genesis-text.

use crate::Origin;
use format::block::Time;
use format::record::{Algorithm, Hash, Nothing, Number, Positive, PublicKey, Version};
use format::registry::{
    Committee, CommitteeValue, Genesis, GenesisPlan, Grant, MapRow, MapValue, NamedCommittee,
    OfCommittee, PlanKind, RegistryValue, Validator, genesis_id,
};
use format::root::{Key, Value};
use format::{List, Num, Refusal, Valid};
use std::iter::{Enumerate, Peekable};
use std::str::Lines;
use types::Label;

/// Чем плох файл опыта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// Номер строки с единицы и что в ней не так. 0 — строки нет.
    Line(usize, &'static str),
    /// Строки прочитаны, но такой записи genesis не бывает.
    Genesis(Refusal),
}

impl From<Refusal> for Wrong {
    fn from(refusal: Refusal) -> Self {
        Self::Genesis(refusal)
    }
}

/// Оставшиеся поля строки.
struct Fields<'a> {
    line: usize,
    rest: std::str::Split<'a, char>,
}

impl<'a> Fields<'a> {
    fn wrong<T>(&self, why: &'static str) -> Result<T, Wrong> {
        Err(Wrong::Line(self.line, why))
    }

    fn word(&mut self) -> Result<&'a str, Wrong> {
        match self.rest.next() {
            Some(word) if !word.is_empty() => Ok(word),
            _ => self.wrong("не хватает поля или лишний пробел"),
        }
    }

    fn test(&mut self) -> Result<(), Wrong> {
        match self.word()? {
            "TEST" => Ok(()),
            _ => self.wrong("нет пометки TEST"),
        }
    }

    fn label(&mut self) -> Result<Label, Wrong> {
        let word = self.word()?;
        Label::new(word).or_else(|_| self.wrong("не метка"))
    }

    fn number<const WIDTH: usize, const LOW: u64, const HIGH: u64>(
        &mut self,
    ) -> Result<Num<WIDTH, LOW, HIGH>, Wrong> {
        let word = self.word()?;
        // Запись у числа одна: без знака и лишних нулей.
        let number = word.parse().ok().filter(|n: &u64| n.to_string() == word);
        match number.and_then(|number| Num::new(number).ok()) {
            Some(number) => Ok(number),
            None => self.wrong("не число или вне предела"),
        }
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], Wrong> {
        let word = self.word()?.as_bytes();
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        };
        let mut out = [0; N];
        let (pairs, odd) = word.as_chunks::<2>();
        let is_whole = odd.is_empty() && pairs.len() == N;
        for (out, pair) in out.iter_mut().zip(pairs) {
            let (Some(high), Some(low)) = (digit(pair[0]), digit(pair[1])) else {
                return self.wrong("не строчные шестнадцатеричные цифры");
            };
            *out = high << 4 | low;
        }
        if is_whole {
            Ok(out)
        } else {
            self.wrong("длина байтов не та")
        }
    }

    fn end(&mut self) -> Result<(), Wrong> {
        match self.rest.next() {
            None => Ok(()),
            Some(_) => self.wrong("лишнее поле"),
        }
    }
}

/// Строки раздела без пустых и без примечаний.
struct Section<'a>(Peekable<Enumerate<Lines<'a>>>);

impl<'a> Section<'a> {
    fn peek(&mut self) -> Option<&(usize, &'a str)> {
        while self
            .0
            .next_if(|(_, line)| line.is_empty() || line.starts_with('#'))
            .is_some()
        {}
        self.0.peek()
    }

    /// Следующая строка, если она начинается словом `name`.
    fn take(&mut self, name: &str) -> Option<Fields<'a>> {
        let (at, line) = *self.peek()?;
        let mut rest = line.split(' ');
        (rest.next() == Some(name)).then(|| {
            self.0.next();
            Fields { line: at + 1, rest }
        })
    }

    fn need(&mut self, name: &str, why: &'static str) -> Result<Fields<'a>, Wrong> {
        let line = self.peek().map_or(0, |(at, _)| at + 1);
        self.take(name).ok_or(Wrong::Line(line, why))
    }

    /// Строки `валидатор` под строкой комитета или плана.
    fn members(&mut self) -> Result<Committee, Wrong> {
        let mut members = Vec::new();
        while let Some(mut line) = self.take("валидатор") {
            line.test()?;
            let weight = line.number()?;
            let operator = line.label()?;
            let vote_key = Box::new(line.bytes()?);
            let mut node_keys: Vec<PublicKey> = vec![Box::new(line.bytes()?)];
            while line.rest.clone().next().is_some() {
                node_keys.push(Box::new(line.bytes()?));
            }
            members.push(Validator {
                operator,
                algorithm: Algorithm,
                vote_key,
                node_keys: List::new(node_keys)?,
                weight,
            });
        }
        Ok(Valid::new(List::new(members)?)?)
    }
}

/// Прочитать раздел `[genesis]`. Порядок строк задан: второго файла с тем же genesis отличают только примечания.
pub fn read_genesis(text: &str) -> Result<Valid<Genesis>, Wrong> {
    let mut lines = text.lines().enumerate().peekable();
    while lines.next_if(|(_, line)| *line != "[genesis]").is_some() {}
    let mut section = Section(lines);
    section.need("[genesis]", "нет раздела [genesis]")?;
    let mut line = section.need("сеть", "ждали строку «сеть»")?;
    let chain_id = line.label()?;
    line.end()?;
    let mut line = section.need("время", "ждали строку «время»")?;
    let time: Time = line.number()?;
    line.end()?;
    let mut line = section.need("реестр", "ждали строку «реестр»")?;
    let registry = line.label()?;
    line.end()?;
    let mut committees = Vec::new();
    while let Some(mut line) = section.take("комитет") {
        let committee = line.label()?;
        line.end()?;
        let members = section.members()?;
        committees.push(NamedCommittee { committee, members });
    }
    let mut map = Vec::new();
    while let Some(mut line) = section.take("карта") {
        let (start, end, committee) = (line.bytes()?, line.bytes()?, line.label()?);
        line.end()?;
        map.push(Valid::new(MapRow {
            start,
            end,
            committee,
        })?);
    }
    let mut grants = Vec::new();
    while let Some(mut line) = section.take("остаток") {
        line.test()?;
        let (right, amount) = (line.bytes()?, line.number()?);
        line.end()?;
        grants.push(Grant { right, amount });
    }
    let mut plans = Vec::new();
    while let Some(mut line) = section.take("план") {
        let kind = match line.word()? {
            "состав" => PlanKind::Change,
            "перенос" => PlanKind::Move,
            _ => return line.wrong("не вид плана"),
        };
        let (committee, number) = (line.label()?, line.number()?);
        line.end()?;
        let members = section.members()?;
        plans.push(GenesisPlan {
            kind,
            committee,
            number,
            members,
        });
    }
    if let Some((at, line)) = section.peek()
        && !line.starts_with('[')
    {
        return Err(Wrong::Line(at + 1, "строка не на месте"));
    }
    if section.0.any(|(_, line)| line == "[genesis]") {
        return Err(Wrong::Line(0, "второй раздел [genesis]"));
    }
    Ok(Valid::new(Genesis {
        version: Version,
        chain_id,
        time,
        rules_v: Version,
        registry,
        committees: Valid::new(List::new(committees)?)?,
        map: Valid::new(List::new(map)?)?,
        grants: Valid::new(List::new(grants)?)?,
        plans: Valid::new(List::new(plans)?)?,
    })?)
}

/// Начала всех комитетов genesis в его порядке: docs/d3/a08-consensus.md#first-block.
pub fn starts(genesis: &Valid<Genesis>) -> Vec<Origin> {
    let id = genesis_id(genesis);
    let committees = genesis.committees.as_slice();
    let start = |named: &NamedCommittee| {
        let mine = |right: &Hash| {
            let at = crate::convert::position_bytes(right);
            let mut rows = genesis.map.as_slice().iter();
            rows.any(|row| row.committee == named.committee && row.start <= at && at < row.end)
        };
        let grants = genesis.grants.as_slice().iter();
        Origin {
            genesis_id: id,
            chain_id: genesis.chain_id.clone(),
            committee: named.committee.clone(),
            epoch: zero(),
            map: zero(),
            rows: genesis.map.clone(),
            height: zero(),
            parent: id,
            time: genesis.time,
            journal: [0; 32],
            position: zero(),
            grants: grants
                .filter(|grant| mine(&grant.right))
                .map(|grant| (grant.right, grant.amount.get()))
                .collect(),
            registry: if named.committee == genesis.registry {
                registry(genesis, id)
            } else {
                Vec::new()
            },
        }
    };
    committees.iter().map(start).collect()
}

fn zero() -> Number {
    Num::new(0).expect("ноль в пределе")
}

/// Ключи реестра до первого блока: docs/d2/format-net.md#keys.
fn registry(genesis: &Genesis, id: Hash) -> Vec<(Key, Value)> {
    let first: Positive = Num::new(1).expect("единица в пределе");
    let of = |named: &NamedCommittee| {
        let key = OfCommittee {
            committee: named.committee.clone(),
        };
        let value = CommitteeValue {
            epoch: zero(),
            members: named.members.clone(),
            start: id,
            time: genesis.time,
            first,
            snapshot: None,
        };
        (Key::Committee(key), Value::Committee(value))
    };
    let mut keys: Vec<_> = genesis.committees.as_slice().iter().map(of).collect();
    let head = RegistryValue {
        checkpoint: zero(),
        height: zero(),
        rules_v: Version,
        freeze: None,
    };
    let map = MapValue {
        number: zero(),
        rows: genesis.map.clone(),
    };
    keys.push((Key::Registry(Nothing {}), Value::Registry(head)));
    keys.push((Key::Map(Nothing {}), Value::Map(map)));
    keys
}
