//! Проверка снимка комитета и снимка диапазона по пяти шагам: docs/d2/format-move.md#snapshot.
//!
//! Голову читает вызывающий, [`Check::new`] сверяет её с тем, что просили. Части приходят по порядку
//! в [`Check::part`], их конец называет [`Check::finish`]. Чужое состояние проверка не меняет.

use crate::moves::{Asked, Element, PART, Range, Scope, SnapshotHead};
use crate::proof::{Leaf, Trusted, committee_root, part_hash, snapshot_hash, state_root};
use crate::record::{Content, Funds, Hash, OpId, Position, Positive, Right, Side};
use crate::root::{Key, Roots, Row};
use crate::wire::{Input, List, Wire, write};
use crate::{Refusal, Valid};

/// Где проверяют корни.
#[derive(Clone, Debug)]
pub enum Area {
    /// Весь комитет. `root` — корень из заголовка блока той же высоты.
    Committee {
        root: Hash,
    },
    Range(Valid<Range>),
}

/// Что просили. Из головы этого не берут. Сеть и комитет — в [`Trusted`].
#[derive(Clone, Debug)]
pub struct Wanted {
    /// Хеш снимка из CLOSE, FREEZE или BORDER с сертификатом.
    pub hash: Hash,
    pub height: Positive,
    pub area: Area,
}

/// Первый неверный шаг.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Шаг 1: не та голова.
    Head,
    /// Шаг 2: не та часть, лишняя или не все части. Ту же часть берут заново.
    Part,
    /// Шаг 3: элементы.
    Element(Refusal),
    /// Шаг 4: поля элементов спорят друг с другом.
    Link,
    /// Шаг 5: корни другие.
    Root,
}

/// Ответ верного снимка.
#[derive(Clone, Debug)]
pub struct Checked {
    pub roots: Roots,
    pub elements: u64,
    /// Открытые X по возрастанию байтов.
    pub open: Vec<OpId>,
}

/// Проверка одного снимка.
pub struct Check {
    head: Valid<SnapshotHead>,
    area: Area,
    /// Принятые части.
    parts: usize,
    /// Принятые и ещё не прочитанные байты: с `start` и до конца.
    buffer: Vec<u8>,
    start: usize,
    /// Ключ прежнего элемента, в байтах.
    previous: Vec<u8>,
    seen: Seen,
    /// Отказ шагов 3–5 окончателен.
    fault: Option<Fault>,
}

impl Check {
    /// Шаг 1.
    pub fn new(
        trusted: &Trusted,
        wanted: &Wanted,
        head: Valid<SnapshotHead>,
    ) -> Result<Self, Fault> {
        let place = &head.place;
        let area = match (&wanted.area, &head.scope) {
            (Area::Committee { .. }, Scope::Committee(_)) => true,
            (Area::Range(wanted), Scope::Range(range)) => wanted == range,
            _ => false,
        };
        let holds = area
            && snapshot_hash(&head) == wanted.hash
            && place.genesis_id == trusted.genesis_id
            && place.chain_id == trusted.chain_id
            && place.committee == trusted.committee
            && place.height == wanted.height;
        if !holds {
            return Err(Fault::Head);
        }
        // Незаконченный элемент короче части, поэтому буфер не растёт.
        let room = head.bytes.get().min(2 * PART as u64) as usize;
        Ok(Self {
            head,
            area: wanted.area.clone(),
            parts: 0,
            buffer: Vec::with_capacity(room),
            start: 0,
            previous: Vec::new(),
            seen: Seen::default(),
            fault: None,
        })
    }

    /// Шаги 2 и 3 для следующей части.
    pub fn part(&mut self, data: &[u8]) -> Result<(), Fault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        let expected = self
            .head
            .parts
            .as_slice()
            .get(self.parts)
            .ok_or(Fault::Part)?;
        // Частей столько, сколько задаёт «байт», поэтому остаток больше нуля.
        let left = self.head.bytes.get() - (self.parts * PART) as u64;
        // Номер части не больше 16 383 и помещается в u32.
        if data.len() as u64 != left.min(PART as u64)
            || part_hash(self.parts as u32, data) != *expected
        {
            return Err(Fault::Part);
        }
        self.buffer.drain(..self.start);
        self.start = 0;
        self.buffer.extend_from_slice(data);
        self.parts += 1;
        self.elements()
            .inspect_err(|&fault| self.fault = Some(fault))
    }

    /// Прочитать всё, что видно из принятых частей. Нехватка байтов — не отказ.
    fn elements(&mut self) -> Result<(), Fault> {
        // На пустом остатке разбор ключа тоже отвечает «обрыв».
        loop {
            let rest = &self.buffer[self.start..];
            let mut input = Input::new(rest);
            match Element::pass_key(&mut input) {
                Err(Refusal::Cut) => break,
                other => other.map_err(Fault::Element)?,
            }
            // Порядок сверяют сразу после ключа, до значения.
            let key = &rest[..rest.len() - input.rest().len()];
            if !self.previous.is_empty() && key <= &self.previous[..] {
                return Err(Fault::Element(Refusal::Order));
            }
            let mut input = Input::new(rest);
            let element = match Valid::<Element>::get(&mut input) {
                Err(Refusal::Cut) => break,
                other => other.map_err(Fault::Element)?,
            };
            self.previous.clear();
            self.previous.extend_from_slice(key);
            self.start += rest.len() - input.rest().len();
            self.seen.take(&element);
        }
        Ok(())
    }

    /// Конец частей: остаток шагов 2 и 3, затем шаги 4 и 5.
    pub fn finish(self) -> Result<Checked, Fault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        if self.parts < self.head.parts.as_slice().len() {
            return Err(Fault::Part);
        }
        if self.start < self.buffer.len() {
            return Err(Fault::Element(Refusal::Cut));
        }
        let elements = self.head.elements.get();
        if self.seen.count != elements {
            return Err(Fault::Element(Refusal::Link));
        }
        if !self.seen.linked(&self.area) {
            return Err(Fault::Link);
        }
        let Seen {
            spans,
            mut pairs,
            service,
            open,
            ..
        } = self.seen;
        // Негодный список виден без корней. Отказ называют до них: иначе пары пересекающихся
        // диапазонов хешируют по разу на каждый диапазон.
        rows(&spans, |_| Hash::default())?;
        pairs.sort_unstable_by_key(|pair| pair.0);
        let rows = rows(&spans, |span| {
            let from = pairs.partition_point(|pair| pair.0 < span.start);
            let to = pairs.partition_point(|pair| pair.0 < span.end);
            state_root(pairs[from..to].iter().map(|pair| pair.1).collect())
        })?;
        let roots = Roots {
            rows,
            service: state_root(service),
        };
        let header = match &self.area {
            Area::Committee { root } => committee_root(&roots) == *root,
            Area::Range(_) => true,
        };
        if roots != self.head.roots || !header {
            return Err(Fault::Root);
        }
        Ok(Checked {
            roots,
            elements,
            open,
        })
    }

    #[cfg(test)]
    pub(crate) fn buffer_capacity(&self) -> usize {
        self.buffer.capacity()
    }
}

/// Строки корней. Пересечение диапазонов и больше 1 024 строк список не принимает.
fn rows(
    spans: &[Span],
    root: impl Fn(&Span) -> Hash,
) -> Result<Valid<List<Valid<Row>, 0, 1_024>>, Fault> {
    let rows = spans.iter().map(|span| {
        Valid::new(Row {
            start: span.start,
            end: span.end,
            root: root(span),
        })
    });
    rows.collect::<Result<Vec<_>, _>>()
        .and_then(List::new)
        .and_then(Valid::new)
        .map_err(|_| Fault::Root)
}

/// Позиция в байтах.
type Edge = [u8; 33];

/// Диапазон из элемента 32.
struct Span {
    start: Edge,
    end: Edge,
    /// Самый дальний конец этого и прежних диапазонов: они могут пересекаться.
    reach: Edge,
}

/// Что проверка помнит из прочитанных элементов.
#[derive(Default)]
struct Seen {
    count: u64,
    /// По возрастанию начала: так стоят ключи.
    spans: Vec<Span>,
    /// Пары деревьев диапазонов и позиция каждой.
    pairs: Vec<(Edge, Leaf)>,
    service: Vec<Leaf>,
    open: Vec<OpId>,
    /// Одна из сверок шага 4 не сошлась.
    broken: bool,
    /// Есть «сжигание».
    burned: bool,
    /// Есть ключ 16–19 или «служебная»: в снимке диапазона им не место.
    foreign: bool,
}

fn position(right: Right) -> Position {
    Position { code: Funds, right }
}

fn edge(position: &Position) -> Edge {
    let mut out = [0; 33];
    out.copy_from_slice(&write(position));
    out
}

impl Seen {
    fn take(&mut self, element: &Element) {
        self.count += 1;
        match element {
            Element::Root(key, value) => {
                let leaf = Leaf::new(key, value);
                match key {
                    Key::Balance(key) => self.pairs.push((edge(&key.position), leaf)),
                    Key::Spent(key) => self.pairs.push((edge(&key.position), leaf)),
                    Key::Burned(_) => {
                        self.burned = true;
                        self.service.push(leaf);
                    }
                    Key::Committee(_) | Key::Plan(_) | Key::Registry(_) | Key::Map(_) => {
                        self.foreign = true;
                        self.service.push(leaf);
                    }
                }
            }
            Element::Range(key, value) => {
                let reach = self
                    .spans
                    .last()
                    .map_or(value.end, |span| span.reach.max(value.end));
                self.spans.push(Span {
                    start: key.start,
                    end: value.end,
                    reach,
                });
            }
            Element::Operation(key, value) => {
                let x = &key.op_id;
                let (mut bound, mut decided, mut sent) = (false, false, false);
                let (mut prepared, mut received) = (false, false);
                for item in value.records.as_slice() {
                    let (op_id, recipient, side) = match &item.record.record.content {
                        Content::Bind(f) => {
                            bound = true;
                            let binding = &f.binding;
                            (&binding.op_id, Some(binding.intent.recipient), None)
                        }
                        Content::Prepare(f) => {
                            prepared |= f.side == Side::Recipient;
                            let binding = &f.binding;
                            (&binding.op_id, Some(binding.intent.recipient), Some(f.side))
                        }
                        Content::Refuse(f) => {
                            let binding = &f.binding;
                            (&binding.op_id, Some(binding.intent.recipient), Some(f.side))
                        }
                        Content::Evidence(f) => (&f.op_id, None, None),
                        Content::Outcome(f) => {
                            decided = true;
                            (&f.op_id, None, None)
                        }
                        Content::Apply(f) => {
                            sent |= f.side == Side::Sender;
                            received |= f.side == Side::Recipient;
                            (&f.op_id, None, Some(f.side))
                        }
                        _ => unreachable!("вид записи сверяет чтение"),
                    };
                    // Право получателя — у PREPARE, REFUSE и APPLY его стороны, у остальных позиция из X.
                    let at = if side == Some(Side::Recipient) {
                        position(value.recipient)
                    } else {
                        x.position.clone()
                    };
                    self.broken |= op_id != x
                        || recipient.is_some_and(|right| right != value.recipient)
                        || !self.holds(&edge(&at));
                }
                if bound && !(decided && sent) || prepared && !received {
                    self.open.push(x.clone());
                }
            }
            Element::Request(key, value) => {
                let request = &key.request;
                self.broken |= !self.holds(&edge(&request.request_id.position));
                if let Asked::Record(asked) = value {
                    let inner = match &asked.record.record.content {
                        Content::Link(f) => &f.request,
                        Content::Deny(f) => &f.request,
                        Content::Read(f) => &f.request,
                        _ => unreachable!("вид записи сверяет чтение"),
                    };
                    self.broken |= inner != request;
                }
            }
            Element::Service(key, value) => {
                self.foreign = true;
                self.broken |= value.record.record.seq != key.seq;
            }
        }
    }

    /// Позиция лежит в одном из диапазонов.
    fn holds(&self, at: &Edge) -> bool {
        let below = self.spans.partition_point(|span| span.start <= *at);
        self.spans[..below]
            .last()
            .is_some_and(|span| *at < span.reach)
    }

    /// Шаг 4 целиком. Диапазоны стоят после ключей 1–3, поэтому их позиции сверяют здесь.
    fn linked(&self, area: &Area) -> bool {
        let composed = match area {
            Area::Committee { .. } => true,
            Area::Range(range) => {
                let [only] = &self.spans[..] else {
                    return false;
                };
                only.start == range.start && only.end == range.end && self.burned && !self.foreign
            }
        };
        composed && !self.broken && self.pairs.iter().all(|pair| self.holds(&pair.0))
    }
}
