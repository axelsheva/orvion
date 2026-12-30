//! Два комитета, журналы и наблюдатель: роли ADR 0005 #steps, автомат и сверка суммы A10.
//! Правила узла исполняет `node::Committee` прототипа orvion-6yc.2: своей копии проверок здесь нет.
use crate::node::{Answer, Committee, Kind, Op, Raw, State, Subtree};
use crate::tree::{LOCAL, Tree};
use krypton_crypto::field::{digest_from_bytes, digest_to_bytes};
use krypton_crypto::hash::tagged_parts;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Кандидаты R-5: ступень корня и срока в высотах, число хранимых корней.
pub const STEP: u64 = 10;
pub const ROOTS: usize = 6;
/// Окно цены A14: за него цена растёт не больше чем на восьмую часть.
pub const PRICE_WINDOW: u64 = 60;
const _: () = assert!(STEP * ROOTS as u64 <= PRICE_WINDOW);
/// Число опыта: база комиссии, остальное — надбавка. База остаётся взятой и при ABORT ввода.
pub const BASE: u64 = 8;

/// Поля #payer, которых нет в `Op` прототипа. В `связь` они входят вместе с genesis ID.
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    pub genesis: Raw,
    pub class: u8,
    pub limit: u64,
    pub authority: Raw,
}

impl Context {
    pub fn hash(&self) -> Raw {
        tagged_parts(
            "orvion-6yc.51/context",
            &[
                &self.genesis,
                &[self.class],
                &self.limit.to_le_bytes(),
                &self.authority,
            ],
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct X {
    pub op: Op,
    pub context: Context,
}

impl X {
    pub fn id(&self) -> Raw {
        self.op.link(&self.context.hash())
    }
    /// Байты открытых полей: ADR 0005 #operation. Доказательство отдельно.
    pub fn open_bytes(&self) -> usize {
        let detail = match &self.op.kind {
            Kind::Transfer => 0,
            Kind::Deposit { signature, .. } => 32 + signature.len(),
            Kind::Withdraw { .. } => 32,
            Kind::Call { body } => body.len(),
        };
        // genesis, вид, версия, поддерево, корень, высота, метки, обязательства
        let fixed = 32 + 3 + 32 + 8 + 64 + 64;
        // комиссия, ввод, вывод, срок, класс, лимит, ключ запроса
        let numbers = 4 * 8 + 1 + 8 + 32;
        fixed + numbers + detail + self.op.ciphertexts.iter().map(Vec::len).sum::<usize>()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    A,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rec {
    Bind,
    /// `false` — «готов» с причиной отказа программы и пустым набором записей (#payer, п. 3).
    Prepare(Role, bool),
    /// Номер строки #checks. 0 — причина вне этой таблицы.
    Refuse(Role, u8),
    Count(Role, bool),
    Result(bool),
    Apply(Role, bool),
    /// Перевод: проверка и запись в одном блоке.
    Local,
}

impl Rec {
    /// Байты записи вывода по docs/d2/format.md #record, оценка сверху: метки, ссылка и проводка наибольшие.
    /// `intent` — байты полей X. У вызова записи B другие: docs/d2/format-call.md #records.
    /// Доказательство и подпись обращения сюда не входят. Байты P1 закрепит orvion-6yc.18.
    pub fn bytes(self, intent: usize) -> usize {
        let head = 2 + 33 + 8 + 1;
        let op_id = 33 + 32;
        // op_id, намерение, rules_v, epoch, bound_map, два комитета, decider, fee, fee_base
        let binding = op_id + intent + 2 + 8 + 8 + (4 + 2 * 33) + 33 + 8 + 8;
        head + match self {
            // ключ запроса: сеть, право, метод, request_id
            Self::Bind | Self::Local => (33 + 32 + 1 + 49) + binding,
            // сторона, сумма
            Self::Prepare(..) => 1 + binding + 8,
            // сторона, причина, шесть остатков
            Self::Refuse(..) => 1 + binding + 1 + 48,
            // сторона, ответ, ссылка на чужую запись, высота
            Self::Count(..) => op_id + 1 + 1 + 70 + 8,
            // основание, высота
            Self::Result(_) => op_id + 1 + 8,
            // сторона, ссылка на запись, проводка
            Self::Apply(..) => op_id + 1 + 70 + 25,
        }
    }
}

/// Поддерево со всем, что переезжает вместе с ним.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub sub: Subtree,
    /// Метка → занята (false) или израсходована (true).
    pub used: BTreeMap<Raw, bool>,
    /// Выходы с шифртекстами по порядку мест.
    pub list: Vec<(Raw, Vec<u8>)>,
}

impl Branch {
    pub fn new(t: u8) -> Self {
        let mut s = State::default();
        s.open(t, 1);
        Self {
            sub: s.subtrees.remove(&t).unwrap(),
            used: BTreeMap::new(),
            list: vec![],
        }
    }
    /// Всё, кроме хранимых корней: их список меняет высота, а не операция.
    pub fn same(&self, other: &Self) -> bool {
        let roots = VecDeque::new;
        let bare = |b: &Self| Self {
            sub: Subtree {
                roots: roots(),
                ..b.sub.clone()
            },
            ..b.clone()
        };
        bare(self) == bare(other)
    }
    fn take(&mut self, op: &Op) {
        self.sub.held += i128::from(op.fee());
        self.sub.held_places += 2;
        self.used.extend(op.nullifiers.map(|n| (n, false)));
    }
    fn release(&mut self, op: &Op, fault: Fault) {
        if fault != Fault::KeepsHeld {
            self.sub.held -= i128::from(op.fee());
        }
        if fault != Fault::KeepsMarks {
            self.sub.held_places -= 2;
            op.nullifiers.iter().for_each(|n| {
                self.used.remove(n);
            });
        }
    }
    fn commit(&mut self, op: &Op) {
        self.sub.held -= i128::from(op.fee());
        self.sub.held_places -= 2;
        self.used.extend(op.nullifiers.map(|n| (n, true)));
        for (c, text) in op.commitments.iter().zip(&op.ciphertexts) {
            self.sub.tree.append(digest_from_bytes(c).unwrap());
            self.list.push((*c, text.clone()));
        }
        self.sub.balance += i128::from(op.deposit) - i128::from(op.fee());
    }
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub accounts: BTreeMap<Raw, i128>,
    /// Закрытые права: зачислить на них нельзя.
    pub closed: BTreeSet<Raw>,
    /// Сожжённое и начисленное вместе: деление A14 здесь не проверяют.
    pub taken: i128,
    /// Записи программ раздела.
    pub section: BTreeMap<Raw, Vec<u8>>,
    pub trees: BTreeMap<u8, Branch>,
    pub journal: Vec<(Raw, Rec)>,
}

/// Намеренные ошибки проверки.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    None,
    /// ABORT вывода не вернул занятое из остатка.
    KeepsHeld,
    /// ABORT ввода не вернул сумму.
    KeepsDeposit,
    /// B зачислил вывод дважды.
    CreditsTwice,
    /// ABORT оставил метки и места занятыми.
    KeepsMarks,
    /// Перевод не записал первую метку.
    LosesMark,
}

/// Ответ раздела на вызов. Программу опыт не исполняет, ответ — вход опыта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Program {
    Writes,
    /// Строки 4–7 A13.
    Fails,
    /// Строки 1–3 A13.
    Refuses,
}

/// Состояние поддерева, которое прежний комитет отдаёт новому.
pub struct Package {
    pub list: Vec<(Raw, Vec<u8>)>,
    pub root: Raw,
    /// Дерево здесь пустое: новый комитет строит его сам.
    pub sub: Subtree,
    pub used: BTreeMap<Raw, bool>,
    pub journal: Vec<(Raw, Rec)>,
}

impl Package {
    /// Хеш всей посылки. В сети его подписывает кворум прежнего комитета (A09), здесь подписи нет.
    fn hash(&self) -> Raw {
        let text = format!(
            "{:?}",
            (&self.list, &self.root, &self.sub, &self.used, &self.journal)
        );
        tagged_parts("orvion-6yc.51/package", &[text.as_bytes()])
    }
}

/// 0 — комитет открытых прав и раздела. Остальные ведут поддеревья.
#[derive(Clone)]
pub struct World {
    pub height: u64,
    pub groups: Vec<Group>,
    pub known: BTreeMap<Raw, X>,
    /// Что знает кошелёк: поддеревья на последней общей ступени.
    pub wallet: Committee,
    pub program: Program,
    pub fault: Fault,
    total: i128,
}

type Step<T> = Result<T, String>;

impl World {
    pub fn new(accounts: &[(Raw, i128)], trees: &[u8]) -> Self {
        let mut w = Self {
            height: 0,
            groups: vec![Group::default(); 3],
            known: BTreeMap::new(),
            wallet: committee(Raw::default(), State::default(), None),
            program: Program::Writes,
            fault: Fault::None,
            total: accounts.iter().map(|a| a.1).sum(),
        };
        w.groups[0].accounts = accounts.iter().copied().collect();
        w.groups[1].trees = trees.iter().map(|t| (*t, Branch::new(*t))).collect();
        w.look();
        w
    }

    fn look(&mut self) {
        let branches = self.groups.iter().flat_map(|g| &g.trees);
        self.wallet.state.subtrees = branches.map(|(t, b)| (*t, b.sub.clone())).collect();
    }

    /// Комитет, который ведёт поддерево.
    pub fn owner(&self, t: u8) -> usize {
        let has = |g: &Group| g.trees.contains_key(&t);
        self.groups.iter().position(has).expect("поддерево открыто")
    }

    pub fn branch(&mut self, t: u8) -> &mut Branch {
        let g = self.owner(t);
        self.groups[g].trees.get_mut(&t).unwrap()
    }

    fn place(&self, x: &X, role: Role) -> usize {
        match (&x.op.kind, role) {
            (Kind::Deposit { .. }, Role::A) => 0,
            (Kind::Deposit { .. }, Role::B) => self.owner(x.op.tree),
            (_, Role::A) => self.owner(x.op.tree),
            (_, Role::B) => 0,
        }
    }

    fn has(&self, group: usize, id: &Raw, rec: impl Fn(&Rec) -> bool) -> bool {
        self.groups[group]
            .journal
            .iter()
            .any(|(i, r)| i == id && rec(r))
    }

    fn push(&mut self, group: usize, id: Raw, rec: Rec) {
        self.groups[group].journal.push((id, rec));
    }

    pub fn tick(&mut self, to: u64) {
        while self.height < to {
            self.height += 1;
            if self.height.is_multiple_of(STEP) {
                for b in self.groups.iter_mut().flat_map(|g| g.trees.values_mut()) {
                    let root = digest_to_bytes(&b.sub.tree.root());
                    b.sub.roots.push_back((self.height, root));
                    while b.sub.roots.len() > ROOTS {
                        b.sub.roots.pop_front();
                    }
                }
                self.look();
            }
        }
    }

    /// Привязка у D. D и A — один комитет, поэтому подготовка A или его отказ — в том же блоке.
    pub fn bind(&mut self, x: &X) -> Step<Answer> {
        let (id, a) = (x.id(), self.place(x, Role::A));
        if self.has(a, &id, |_| true) {
            return Ok(self.status(x));
        }
        if !x.op.deadline.is_multiple_of(STEP) || x.op.deadline < self.height + STEP {
            return Ok(Answer::Refused(0));
        }
        if x.op.kind == Kind::Transfer {
            let b = &self.groups[a].trees[&x.op.tree];
            let answer = rules(x, b, None);
            if fits(answer) {
                self.known.insert(id, x.clone());
                let lost = self.fault == Fault::LosesMark;
                let b = self.branch(x.op.tree);
                b.take(&x.op);
                b.commit(&x.op);
                if lost {
                    b.used.remove(&x.op.nullifiers[0]);
                }
                self.groups[a].taken += i128::from(x.op.commission);
                self.push(a, id, Rec::Local);
            }
            return self.check().map(|()| answer);
        }
        // Доказательство проверяют до записи: иначе мусор оставлял бы в журнале отказы без платы.
        let form = form(x);
        if !fits(form) {
            return Ok(form);
        }
        self.known.insert(id, x.clone());
        self.push(a, id, Rec::Bind);
        let cost = i128::from(x.op.deposit) + i128::from(x.op.commission);
        let answer = match &x.op.kind {
            Kind::Deposit { source, .. } => {
                let free = self.groups[a].accounts.get_mut(source);
                match free.filter(|f| **f >= cost) {
                    Some(f) => {
                        *f -= cost;
                        Answer::Held
                    }
                    None => Answer::Refused(0),
                }
            }
            _ => {
                let answer = rules(x, &self.groups[a].trees[&x.op.tree], Some(11));
                if fits(answer) {
                    self.branch(x.op.tree).take(&x.op);
                }
                answer
            }
        };
        let ready = fits(answer);
        self.push(a, id, prepared(Role::A, answer, true));
        self.push(a, id, Rec::Count(Role::A, ready));
        self.check()?;
        Ok(answer)
    }

    /// Запрос подготовки у B.
    pub fn request(&mut self, x: &X) -> Step<()> {
        let (id, b) = (x.id(), self.place(x, Role::B));
        let seen = |r: &Rec| {
            matches!(
                r,
                Rec::Prepare(Role::B, _) | Rec::Refuse(Role::B, _) | Rec::Apply(Role::B, _)
            )
        };
        if self.has(b, &id, seen) {
            return Ok(());
        }
        let (answer, writes) = match &x.op.kind {
            Kind::Deposit { .. } => {
                let answer = rules(x, &self.groups[b].trees[&x.op.tree], None);
                if fits(answer) {
                    self.branch(x.op.tree).take(&x.op);
                }
                (answer, true)
            }
            Kind::Withdraw { to } if self.groups[b].closed.contains(to) => {
                (Answer::Refused(0), true)
            }
            Kind::Call { .. } if self.program == Program::Refuses => (Answer::Refused(0), true),
            _ => (Answer::Held, self.program != Program::Fails),
        };
        self.push(b, id, prepared(Role::B, answer, writes));
        self.check()
    }

    /// D учитывает ответ B, пока высота не больше срока.
    pub fn count(&mut self, x: &X) -> Step<()> {
        let id = x.id();
        let (a, b) = (self.place(x, Role::A), self.place(x, Role::B));
        let ready = self.has(b, &id, |r| matches!(r, Rec::Prepare(Role::B, _)));
        let refused = self.has(b, &id, |r| matches!(r, Rec::Refuse(Role::B, _)));
        let counted = self.has(a, &id, |r| matches!(r, Rec::Count(Role::B, _)));
        if (ready || refused) && !counted && self.height <= x.op.deadline {
            self.push(a, id, Rec::Count(Role::B, ready));
        }
        self.check()
    }

    /// Запись итога у D.
    pub fn decide(&mut self, x: &X) -> Step<Option<bool>> {
        let (id, a) = (x.id(), self.place(x, Role::A));
        for outcome in [true, false] {
            if self.has(a, &id, |r| *r == Rec::Result(outcome)) {
                return Ok(Some(outcome));
            }
        }
        let count = |role, ready| self.has(a, &id, |r| *r == Rec::Count(role, ready));
        let outcome = if count(Role::A, false) || count(Role::B, false) {
            Some(false)
        } else if count(Role::A, true) && count(Role::B, true) {
            Some(true)
        } else {
            (self.height > x.op.deadline).then_some(false)
        };
        if let Some(outcome) = outcome {
            self.push(a, id, Rec::Result(outcome));
        }
        self.check()?;
        Ok(outcome)
    }

    /// Применение итога D у одной стороны.
    pub fn apply(&mut self, x: &X, role: Role) -> Step<()> {
        let (id, op, at) = (x.id(), &x.op, self.place(x, role));
        let outcome = self.decide(x)?.ok_or("итога ещё нет")?;
        if self.has(at, &id, |r| matches!(r, Rec::Apply(who, _) if *who == role)) {
            return Ok(());
        }
        let ready = self.has(
            at,
            &id,
            |r| matches!(r, Rec::Prepare(who, _) if *who == role),
        );
        let writes = self.has(at, &id, |r| *r == Rec::Prepare(role, true));
        if outcome && !ready {
            return Err("COMMIT без своей подготовки".into());
        }
        let fault = self.fault;
        let [m, f, out] = [op.deposit, op.commission, op.withdrawal].map(i128::from);
        match (&op.kind, role, outcome) {
            _ if !ready => {}
            (Kind::Deposit { .. }, Role::A, true) => self.groups[at].taken += f,
            (Kind::Deposit { source, .. }, Role::A, false) => {
                let back = if fault == Fault::KeepsDeposit { 0 } else { m };
                let g = &mut self.groups[at];
                *g.accounts.get_mut(source).unwrap() += back + f - i128::from(BASE);
                g.taken += i128::from(BASE);
            }
            (Kind::Deposit { .. }, Role::B, true) => self.branch(op.tree).commit(op),
            (_, Role::A, true) => {
                self.branch(op.tree).commit(op);
                self.groups[at].taken += f;
            }
            (Kind::Deposit { .. }, Role::B, false) | (_, Role::A, false) => {
                self.branch(op.tree).release(op, fault)
            }
            (Kind::Withdraw { to }, Role::B, true) => {
                let times = 1 + i128::from(fault == Fault::CreditsTwice);
                *self.groups[at].accounts.entry(*to).or_default() += out * times;
            }
            (Kind::Call { body }, Role::B, true) if writes => {
                self.groups[at].section.insert(id, body.clone());
            }
            _ => {}
        }
        self.push(at, id, Rec::Apply(role, outcome));
        self.check()
    }

    pub fn status(&self, x: &X) -> Answer {
        let (id, a) = (x.id(), self.place(x, Role::A));
        let has = |rec| self.has(a, &id, |r| *r == rec);
        if has(Rec::Local) || has(Rec::Result(true)) {
            Answer::Accepted
        } else if has(Rec::Result(false)) {
            Answer::Aborted
        } else {
            Answer::Unknown
        }
    }

    /// Сверка A10 #check. Сумму в пути дают виды записей, а не поле занятого.
    pub fn check(&self) -> Step<()> {
        let mut sum = 0;
        for g in &self.groups {
            sum += g.accounts.values().sum::<i128>() + g.taken;
            let free = |b: &Branch| b.sub.balance - b.sub.held;
            sum += g.trees.values().map(free).sum::<i128>();
        }
        for (id, x) in &self.known {
            let has =
                |rec: &dyn Fn(&Rec) -> bool| (0..self.groups.len()).any(|g| self.has(g, id, rec));
            let is = |rec: Rec| has(&|r| *r == rec);
            let ready = |role| has(&|r| matches!(r, Rec::Prepare(who, _) if *who == role));
            // Часть недостижимых наборов A10 #impossible: высоту учёта журнал модели не хранит.
            let refused = |role| has(&|r| matches!(r, Rec::Refuse(who, _) if *who == role));
            let full = is(Rec::Count(Role::A, true)) && is(Rec::Count(Role::B, true));
            let applied =
                |outcome| is(Rec::Apply(Role::A, outcome)) || is(Rec::Apply(Role::B, outcome));
            let broken = (is(Rec::Result(true)) && is(Rec::Result(false)))
                || [true, false]
                    .iter()
                    .any(|o| applied(*o) && !is(Rec::Result(*o)))
                || (is(Rec::Result(true)) && !full)
                || (is(Rec::Result(false)) && full)
                || [Role::A, Role::B].iter().any(|r| {
                    (ready(*r) && refused(*r))
                        || (is(Rec::Count(*r, true)) && !ready(*r))
                        || (is(Rec::Count(*r, false)) && !refused(*r))
                        || (is(Rec::Apply(*r, true)) && !ready(*r))
                });
            if broken {
                return Err("недостижимый набор записей".into());
            }
            if !ready(Role::A) {
                continue;
            }
            let (m, f) = (
                i128::from(x.op.deposit) + i128::from(x.op.withdrawal),
                i128::from(x.op.commission),
            );
            let (at_a, at_b) = (is(Rec::Apply(Role::A, true)), is(Rec::Apply(Role::B, true)));
            sum += match (at_a, at_b) {
                _ if is(Rec::Apply(Role::A, false)) => 0,
                (false, false) => m + f,
                (false, true) => f,
                (true, false) => m,
                (true, true) => 0,
            };
        }
        if sum == self.total {
            Ok(())
        } else {
            Err(format!("сумма изменилась на {}", sum - self.total))
        }
    }

    /// Перенос поддерева целиком. `spoil` портит посылку в опыте.
    pub fn migrate(&mut self, t: u8, to: usize, spoil: impl Fn(&mut Package)) -> Step<()> {
        let from = self.owner(t);
        let b = &self.groups[from].trees[&t];
        let known = &self.known;
        let mut p = Package {
            list: b.list.clone(),
            root: digest_to_bytes(&b.sub.tree.root()),
            sub: Subtree {
                tree: Tree::new(t),
                ..b.sub.clone()
            },
            used: b.used.clone(),
            journal: self.groups[from]
                .journal
                .iter()
                .filter(|(id, _)| known[id].op.tree == t)
                .copied()
                .collect(),
        };
        let hash = p.hash();
        spoil(&mut p);
        let arrived = p.hash();
        // Новый комитет строит дерево из списка, затем сверяет корень и хеш всей посылки.
        for (c, _) in &p.list {
            p.sub
                .tree
                .append(digest_from_bytes(c).map_err(|e| e.to_string())?);
        }
        if digest_to_bytes(&p.sub.tree.root()) != p.root {
            return Err("корень списка не совпал".into());
        }
        if arrived != hash {
            return Err("хеш посылки не совпал".into());
        }
        // Только теперь прежний комитет удаляет поддерево.
        self.groups[from].trees.remove(&t);
        self.groups[to].journal.extend(p.journal);
        self.groups[to].trees.insert(
            t,
            Branch {
                sub: p.sub,
                used: p.used,
                list: p.list,
            },
        );
        self.check()
    }
}

fn prepared(role: Role, answer: Answer, writes: bool) -> Rec {
    match answer {
        Answer::Refused(line) => Rec::Refuse(role, line),
        _ => Rec::Prepare(role, writes),
    }
}

fn fits(answer: Answer) -> bool {
    matches!(answer, Answer::Held | Answer::Accepted)
}

fn committee(genesis: Raw, state: State, off: Option<u8>) -> Committee {
    Committee {
        id: 0,
        map: 0,
        genesis,
        state,
        journal: vec![],
        off,
        up: true,
    }
}

/// Форма и доказательство по одним полям X: состояние поддерева A ввода не знает (строки 1, 3–7, 11).
fn form(x: &X) -> Answer {
    let op = &x.op;
    let mut b = Branch::new(op.tree);
    b.sub.version = op.version;
    b.sub.roots = [(op.height, op.root)].into();
    b.sub.balance = i128::MAX / 4;
    rules(x, &b, None)
}

/// Строки #checks кодом прототипа на копии состояния. Остаток источника ввода проверяет только A.
fn rules(x: &X, b: &Branch, off: Option<u8>) -> Answer {
    let mut state = State {
        subtrees: [(x.op.tree, b.sub.clone())].into(),
        used: b.used.clone(),
        ..State::default()
    };
    if let Kind::Deposit { source, .. } = &x.op.kind {
        state.accounts.insert(*source, i128::MAX / 4);
    }
    committee(x.context.hash(), state, off).prepare(&x.op)
}

/// Предел мест ввода: #trees, правило 5.
pub const DEPOSIT_EDGE: u64 = (1 << LOCAL) / 4;
