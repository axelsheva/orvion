//! Операция и узел в памяти: 11 правил ADR 0005, #checks. Любое правило можно отключить.
use crate::tree::{LOCAL, Tree};
use fips205::slh_dsa_shake_128f as slh;
use fips205::traits::{SerDes, Verifier};
use krypton_crypto::field::{Digest, Felt, MODULUS, digest_from_uniform, digest_to_bytes};
use krypton_crypto::hash::tagged_parts;
use krypton_zk::layout::MAX_VALUE;
use krypton_zk::{AssetStatement, SpendPublic, verify};
use std::collections::{BTreeMap, VecDeque};
use winter_utils::{ByteReader, Deserializable, DeserializationError, SliceReader};

/// Байты с провода. Число поля в них может быть не меньше модуля.
pub type Raw = [u8; 32];

pub const MAX_PROOF: usize = 153_600;
pub const CIPHERTEXT: usize = 1_784;
/// Число опыта вместо таблицы цен.
pub const MIN_FEE: u64 = 2;
/// Число опыта: ступень корня и число хранимых выберет orvion-6yc.51.
pub const ROOTS: usize = 3;
const PLACES: u64 = 1 << LOCAL;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Transfer,
    /// Подпись SLH-DSA стоит вместо подписи P1: пакет уже есть в составе K3.
    Deposit {
        source: Raw,
        signature: Vec<u8>,
    },
    Withdraw {
        to: Raw,
    },
    /// Тело — непрозрачные байты: функцию здесь не проверяют.
    Call {
        body: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub kind: Kind,
    pub version: u8,
    pub tree: u8,
    pub root: Raw,
    pub height: u64,
    pub nullifiers: [Raw; 2],
    pub commitments: [Raw; 2],
    pub ciphertexts: [Vec<u8>; 2],
    pub commission: u64,
    pub deposit: u64,
    pub withdrawal: u64,
    pub deadline: u64,
    /// Замок и монета Genoryn. В форматах Orvion этих полей нет, они нужны случаям строки 7.
    pub lock_owner: Option<Raw>,
    pub asset: Option<AssetStatement>,
    pub proof: Vec<u8>,
}

/// Без проверки: число не меньше модуля молча приводится. От этого защищает строка 3.
fn reduce(raw: &Raw) -> Digest {
    digest_from_uniform(raw)
}

fn canonical(raw: &Raw) -> bool {
    raw.chunks(8)
        .all(|c| u64::from_le_bytes(c.try_into().unwrap()) < MODULUS)
}

impl Op {
    /// `связь`: хеш genesis ID и всех полей, кроме доказательства и подписи (#binding).
    pub fn link(&self, genesis: &Raw) -> Raw {
        let (kind, detail): (&[u8], &[u8]) = match &self.kind {
            Kind::Transfer => (b"transfer", b""),
            Kind::Deposit { source, .. } => (b"deposit", source),
            Kind::Withdraw { to } => (b"withdraw", to),
            Kind::Call { body } => (b"call", body),
        };
        let foreign = format!("{:?}{:?}", self.lock_owner, self.asset);
        let numbers = [
            self.height,
            self.commission,
            self.deposit,
            self.withdrawal,
            self.deadline,
        ];
        let numbers: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let ([n0, n1], [c0, c1]) = (&self.nullifiers, &self.commitments);
        tagged_parts(
            "orvion-6yc.2/link",
            &[
                genesis,
                kind,
                detail,
                &[self.version, self.tree],
                &self.root,
                n0,
                n1,
                c0,
                c1,
                &self.ciphertexts[0],
                &self.ciphertexts[1],
                &numbers,
                foreign.as_bytes(),
            ],
        )
    }

    /// `fee` доказательства: комиссия и вывод. Комиссию ввода платит открытое право.
    /// Переполнение здесь возможно: от него защищает строка 6.
    pub fn fee(&self) -> u64 {
        match self.kind {
            Kind::Deposit { .. } => self.withdrawal,
            _ => self.commission.wrapping_add(self.withdrawal),
        }
    }

    pub fn statement(&self, genesis: &Raw) -> SpendPublic {
        SpendPublic {
            root: reduce(&self.root),
            nullifiers: self.nullifiers.each_ref().map(reduce),
            output_cms: self.commitments.each_ref().map(reduce),
            fee: self.fee(),
            mint: self.deposit,
            sighash: digest_from_uniform(&self.link(genesis)),
            lock_owner: self.lock_owner.as_ref().map(reduce),
            asset: self.asset.clone(),
        }
    }
}

/// Читает длину набора, но память берёт по мере чтения: длину задаёт отправитель.
struct Bounded<'a>(SliceReader<'a>);

impl ByteReader for Bounded<'_> {
    fn read_u8(&mut self) -> Result<u8, DeserializationError> {
        self.0.read_u8()
    }
    fn peek_u8(&self) -> Result<u8, DeserializationError> {
        self.0.peek_u8()
    }
    fn read_slice(&mut self, n: usize) -> Result<&[u8], DeserializationError> {
        self.0.read_slice(n)
    }
    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DeserializationError> {
        self.0.read_array()
    }
    fn check_eor(&self, n: usize) -> Result<(), DeserializationError> {
        self.0.check_eor(n)
    }
    fn has_more_bytes(&self) -> bool {
        self.0.has_more_bytes()
    }
    fn read_many<D: Deserializable>(&mut self, n: usize) -> Result<Vec<D>, DeserializationError> {
        (0..n).map(|_| D::read_from(self)).collect()
    }
}

/// Доказательство записано единственным способом: ни лишних байт, ни другой записи длин.
fn exact(proof: &[u8]) -> bool {
    std::panic::catch_unwind(|| {
        winterfell::Proof::read_from(&mut Bounded(SliceReader::new(proof)))
            .is_ok_and(|p| p.to_bytes() == proof)
    })
    .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Accepted,
    Held,
    Aborted,
    /// Номер первой нарушенной строки.
    Refused(u8),
    /// «Не знаю»: проверка недоступна или ответ потерян.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subtree {
    pub version: u8,
    pub tree: Tree,
    pub roots: VecDeque<(u64, Raw)>,
    /// Приватный остаток. Знак нужен опытам с отключённым правилом.
    pub balance: i128,
    pub held: i128,
    pub held_places: u64,
    /// Счётчик мест, заданный опытом: заполнить миллиард мест нельзя.
    pub given_places: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub subtrees: BTreeMap<u8, Subtree>,
    pub accounts: BTreeMap<Raw, i128>,
    pub collected: i128,
    /// Метка → занята (false) или израсходована (true).
    pub used: BTreeMap<Raw, bool>,
    pub held: BTreeMap<Raw, Op>,
    pub done: BTreeMap<Raw, Answer>,
    pub transitions: u64,
}

impl State {
    pub fn open(&mut self, t: u8, version: u8) {
        let tree = Tree::new(t);
        let roots = [(0, digest_to_bytes(&tree.root()))].into();
        self.subtrees.insert(
            t,
            Subtree {
                version,
                tree,
                roots,
                balance: 0,
                held: 0,
                held_places: 0,
                given_places: 0,
            },
        );
    }

    /// Открытые и приватные остатки, взятая комиссия и занятое у открытых прав.
    pub fn total(&self) -> i128 {
        let held = self
            .held
            .values()
            .filter(|op| matches!(op.kind, Kind::Deposit { .. }));
        self.accounts.values().sum::<i128>()
            + self.collected
            + self.subtrees.values().map(|s| s.balance).sum::<i128>()
            + held
                .map(|op| i128::from(op.deposit) + i128::from(op.commission))
                .sum::<i128>()
    }
}

/// Комитет с версией карты. Обе стороны операции живут в одном состоянии:
/// раздельные комитеты и ABORT на каждом шаге проверяет orvion-6yc.51.
#[derive(Clone)]
pub struct Committee {
    pub id: u32,
    pub map: u32,
    pub genesis: Raw,
    pub state: State,
    pub journal: Vec<String>,
    /// Отключённая строка таблицы.
    pub off: Option<u8>,
    /// Доступна ли проверка доказательства.
    pub up: bool,
}

impl Committee {
    /// Новая карта: другой комитет, состояние поддерева то же.
    pub fn next_map(&self) -> Self {
        Self {
            id: self.id + 1,
            map: self.map + 1,
            ..self.clone()
        }
    }

    fn holds(&self, line: u8, op: &Op) -> bool {
        let Some(s) = self.state.subtrees.get(&op.tree) else {
            return line == 1;
        };
        match line {
            1 => {
                op.proof.len() <= MAX_PROOF
                    && op.ciphertexts.iter().all(|c| c.len() == CIPHERTEXT)
                    && exact(&op.proof)
            }
            2 => op.version == s.version,
            3 => op
                .nullifiers
                .iter()
                .chain(&op.commitments)
                .chain([&op.root])
                .all(canonical),
            4 => op.nullifiers[0] != op.nullifiers[1] && op.commitments[0] != op.commitments[1],
            5 => match &op.kind {
                Kind::Deposit { source, signature } => {
                    let cost = i128::from(op.deposit) + i128::from(op.commission);
                    op.deposit > 0
                        && op.withdrawal == 0
                        && self.state.accounts.get(source).is_some_and(|b| *b >= cost)
                        && signed(source, &op.link(&self.genesis), signature)
                }
                Kind::Withdraw { .. } => op.deposit == 0 && op.withdrawal > 0,
                _ => op.deposit == 0 && op.withdrawal == 0,
            },
            6 => {
                op.commission >= MIN_FEE
                    && op.commission <= MAX_VALUE
                    && op.withdrawal <= MAX_VALUE
                    && op.commission + op.withdrawal <= MAX_VALUE
            }
            7 => op.lock_owner.is_none() && op.asset.is_none(),
            8 => s.roots.contains(&(op.height, op.root)),
            9 => op
                .nullifiers
                .iter()
                .all(|n| !self.state.used.contains_key(n)),
            10 => {
                let edge = match op.kind {
                    Kind::Deposit { .. } => PLACES / 4,
                    Kind::Transfer | Kind::Call { .. } => PLACES / 3,
                    Kind::Withdraw { .. } => PLACES,
                };
                i128::from(op.fee()) <= s.balance - s.held
                    && s.tree.len() + s.held_places + s.given_places + 2 <= edge
            }
            _ => verify(&op.statement(&self.genesis), &op.proof).is_ok(),
        }
    }

    fn check(&self, op: &Op) -> Result<(), Answer> {
        for line in (1..=11).filter(|l| self.off != Some(*l)) {
            if line == 11 && !self.up {
                return Err(Answer::Unknown);
            }
            if !self.holds(line, op) {
                return Err(Answer::Refused(line));
            }
        }
        Ok(())
    }

    fn say(&mut self, link: &Raw, answer: Answer) -> Answer {
        let link: String = link[..8].iter().map(|b| format!("{b:02x}")).collect();
        self.journal.push(format!(
            "карта {} комитет {} связь {link} ответ {answer:?}",
            self.map, self.id
        ));
        answer
    }

    /// Проверяет и занимает. Перевод сразу записывает: PREPARE у него нет. Повтор той же X даёт прежний ответ.
    pub fn prepare(&mut self, op: &Op) -> Answer {
        let link = op.link(&self.genesis);
        if self.state.held.contains_key(&link) {
            return self.say(&link, Answer::Held);
        }
        if let Some(answer) = self.state.done.get(&link).copied() {
            return self.say(&link, answer);
        }
        if let Err(answer) = self.check(op) {
            return self.say(&link, answer);
        }
        for n in op.nullifiers {
            self.state.used.insert(n, false);
        }
        let s = self.state.subtrees.get_mut(&op.tree).unwrap();
        s.held += i128::from(op.fee());
        s.held_places += 2;
        if let Kind::Deposit { source, .. } = &op.kind {
            *self.state.accounts.get_mut(source).unwrap() -=
                i128::from(op.deposit) + i128::from(op.commission);
        }
        self.state.held.insert(link, op.clone());
        if op.kind == Kind::Transfer {
            self.finish(&link, true)
        } else {
            self.say(&link, Answer::Held)
        }
    }

    /// COMMIT или ABORT занятой операции.
    // shortcut: ABORT ввода возвращает и комиссию, плату по A14 добавит orvion-6yc.51
    pub fn finish(&mut self, link: &Raw, commit: bool) -> Answer {
        let op = self.state.held.remove(link).expect("операция не занята");
        let state = &mut self.state;
        let s = state.subtrees.get_mut(&op.tree).unwrap();
        s.held -= i128::from(op.fee());
        s.held_places -= 2;
        let [deposit, commission, withdrawal] =
            [op.deposit, op.commission, op.withdrawal].map(i128::from);
        if commit {
            for (n, c) in op.nullifiers.iter().zip(&op.commitments) {
                state.used.insert(*n, true);
                s.tree.append(reduce(c));
            }
            s.roots.push_back((
                s.roots.back().unwrap().0 + 1,
                digest_to_bytes(&s.tree.root()),
            ));
            if s.roots.len() > ROOTS {
                s.roots.pop_front();
            }
            state.collected += commission;
            match op.kind {
                Kind::Deposit { .. } => s.balance += deposit,
                Kind::Withdraw { to } => {
                    s.balance -= commission + withdrawal;
                    *state.accounts.entry(to).or_default() += withdrawal;
                }
                _ => s.balance += deposit - commission,
            }
            state.transitions += 1;
        } else {
            for n in &op.nullifiers {
                state.used.remove(n);
            }
            if let Kind::Deposit { source, .. } = &op.kind {
                *state.accounts.get_mut(source).unwrap() += deposit + commission;
            }
        }
        let answer = if commit {
            Answer::Accepted
        } else {
            Answer::Aborted
        };
        self.state.done.insert(*link, answer);
        self.say(link, answer)
    }

    pub fn submit(&mut self, op: &Op) -> Answer {
        match self.prepare(op) {
            Answer::Held => self.finish(&op.link(&self.genesis), true),
            answer => answer,
        }
    }

    /// Открытый перевод той же суммы — для сравнения. Запись хранит получателя и сумму.
    pub fn open_transfer(&mut self, from: Raw, to: Raw, amount: u64, commission: u64) -> Vec<u8> {
        *self.state.accounts.get_mut(&from).unwrap() -= i128::from(amount) + i128::from(commission);
        *self.state.accounts.entry(to).or_default() += i128::from(amount);
        self.state.collected += i128::from(commission);
        [
            &from[..],
            &to,
            &amount.to_le_bytes(),
            &commission.to_le_bytes(),
        ]
        .concat()
    }
}

fn signed(source: &Raw, link: &Raw, signature: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (slh::PublicKey::try_from_bytes(source), signature.try_into())
    else {
        return false;
    };
    key.verify(link, &signature, b"")
}

/// Прибавляет модуль к части метки, если запись помещается в 64 бита.
pub fn alias(raw: &mut Raw) -> bool {
    raw.chunks_mut(8).any(|c| {
        let v = Felt::new(u64::from_le_bytes((&*c).try_into().unwrap()))
            .as_int()
            .checked_add(MODULUS);
        v.is_some_and(|v| {
            c.copy_from_slice(&v.to_le_bytes());
            true
        })
    })
}
