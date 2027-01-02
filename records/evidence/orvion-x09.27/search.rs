//! Независимый эталон A07 (#states, #poll, #fetch, #caught-up, #start) и перебор цепочек. Написал проверяющий, не автор узла.
//! Запуск — search.py рядом. CHAINS, LEN, SEED — случайные цепочки; DEPTH, DIRECT — полный перебор.
use crate::{Action, Committee, Event, HeadReply, Node, Order, PartReply, State};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::Duration;
use time::Reading;
use types::Label;

const S1: Duration = Duration::from_secs(1);
const REPLY: Duration = Duration::from_secs(30);
const PERIOD: Duration = Duration::from_secs(10);
const STALL: Duration = Duration::from_secs(60);
const G: [u8; 32] = [7; 32];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pf {
    Head,
    Start,
}
#[derive(Clone, Debug)]
struct MPart {
    peer: u64,
    id: u64,
    from: u64,
    until: Duration,
}
#[derive(Clone, Debug)]
struct MHead {
    own: u64,
    named: bool,
    best: Option<u64>,
    last: Option<Pf>,
    caught: bool,
    grown: Duration,
    part: Option<MPart>,
    tried: BTreeSet<u64>,
    /// Миг нового круга, следующая пауза, пир с непринятой верной частью.
    wait: Option<Duration>,
    pause: Duration,
    unsure: Option<u64>,
}
#[derive(Clone, Debug)]
struct MPoll {
    common: bool,
    about: BTreeSet<Committee>,
    pending: BTreeSet<(u64, Committee)>,
    proofs: BTreeMap<Committee, Pf>,
}
#[derive(Clone, Debug)]
struct Q {
    id: u64,
    until: Duration,
    waits: bool,
}

#[derive(Clone)]
struct Model {
    st: State,
    peers: BTreeSet<u64>,
    heads: BTreeMap<Committee, MHead>,
    qs: BTreeMap<(u64, Committee), Q>,
    miss: BTreeMap<(u64, Committee), u8>,
    polls: Vec<MPoll>,
    next_poll: Option<Duration>,
    slept: Duration,
    ids: BTreeSet<u64>,
    old_h: Vec<(u64, u64)>,
    old_p: Vec<(u64, u64)>,
    genesis: bool,
    /// О каких комитетах пиры показали подтверждение: помнят до перезапуска.
    shown: BTreeSet<Committee>,
}
/// Сбор действий одного вызова.
struct Acts {
    left: Vec<Action>,
    want: Vec<Action>,
    seek: usize,
    seek_opt: bool,
    age: bool,
}
type R<T = ()> = Result<T, String>;

fn sorted(v: &[Action]) -> Vec<String> {
    let mut v: Vec<_> = v.iter().map(|a| format!("{a:?}")).collect();
    v.sort();
    v
}

impl Model {
    fn new(genesis: bool, stopped: bool, own: u64, now: Duration) -> Self {
        let st = if stopped {
            State::Stopped
        } else if genesis {
            State::Seeking
        } else {
            State::Unset
        };
        let mut m = Model {
            st,
            peers: BTreeSet::new(),
            heads: BTreeMap::new(),
            qs: BTreeMap::new(),
            miss: BTreeMap::new(),
            polls: vec![],
            next_poll: None,
            slept: Duration::ZERO,
            ids: BTreeSet::new(),
            old_h: vec![],
            old_p: vec![],
            genesis,
            shown: BTreeSet::new(),
        };
        m.heads
            .insert(Committee::Registry, MHead::new(own, false, now));
        m
    }
    fn active(&self) -> bool {
        matches!(self.st, State::CatchingUp | State::Ready)
    }
    fn start_ok(h: &MHead, shown: bool) -> bool {
        h.own == 0 && !h.named && !shown
    }

    fn forget(&mut self) {
        for h in self.heads.values_mut() {
            h.caught = false;
            h.best = None;
            h.last = None;
        }
        self.polls.clear();
        self.next_poll = None;
    }
    fn drop_all(&mut self, a: Option<&mut Acts>) {
        if let Some(a) = a {
            for p in &self.peers {
                a.want.push(Action::Close { peer: *p });
            }
        }
        self.peers.clear();
        for ((p, _), q) in std::mem::take(&mut self.qs) {
            self.old_h.push((p, q.id));
        }
        self.miss.clear();
        for h in self.heads.values_mut() {
            if let Some(p) = h.part.take() {
                self.old_p.push((p.peer, p.id));
            }
            h.tried.clear();
        }
    }
    fn to_seeking(&mut self) {
        self.st = State::Seeking;
        self.forget();
        self.drop_all(None);
    }
    fn to_stopped(&mut self, a: &mut Acts) {
        self.st = State::Stopped;
        self.forget();
        self.drop_all(Some(a));
    }

    fn resolve(&mut self, p: u64, c: &Committee) {
        if let Some(q) = self.qs.remove(&(p, c.clone())) {
            self.old_h.push((p, q.id));
        }
        for poll in &mut self.polls {
            poll.pending.remove(&(p, c.clone()));
        }
    }
    fn lose(&mut self, p: u64) {
        if !self.peers.remove(&p) {
            return;
        }
        let cs: Vec<_> = self.heads.keys().cloned().collect();
        for c in &cs {
            self.resolve(p, c);
            self.miss.remove(&(p, c.clone()));
        }
        for h in self.heads.values_mut() {
            if h.part.as_ref().is_some_and(|x| x.peer == p) {
                let x = h.part.take().unwrap();
                self.old_p.push((x.peer, x.id));
            }
            h.tried.remove(&p);
        }
    }
    fn close(&mut self, p: u64, a: &mut Acts) {
        a.want.push(Action::Close { peer: p });
        self.lose(p);
    }
    fn missed(&mut self, p: u64, c: &Committee, a: &mut Acts) {
        self.resolve(p, c);
        let n = self.miss.entry((p, c.clone())).or_default();
        *n += 1;
        if *n >= 3 {
            self.close(p, a);
        }
    }
    fn check_lost(&mut self, a: &mut Acts) {
        if self.peers.is_empty()
            && matches!(self.st, State::Checking | State::CatchingUp | State::Ready)
        {
            a.seek_opt = true;
            self.to_seeking();
        }
    }
    fn ask(&mut self, p: u64, c: &Committee, now: Duration, a: &mut Acts) -> R {
        if self.qs.contains_key(&(p, c.clone())) {
            return Ok(());
        }
        let i = a.left.iter().position(|x| matches!(x, Action::AskHead { peer, committee, .. } if *peer == p && committee == c))
            .ok_or_else(|| format!("нет вопроса о голове {c:?} пиру {p}"))?;
        let Action::AskHead { question, .. } = a.left.remove(i) else {
            unreachable!()
        };
        if !self.ids.insert(question) {
            return Err("номер вопроса повторён".into());
        }
        self.qs.insert(
            (p, c.clone()),
            Q {
                id: question,
                until: now + REPLY,
                waits: false,
            },
        );
        Ok(())
    }
    fn start(
        &mut self,
        common: bool,
        about: BTreeSet<Committee>,
        now: Duration,
        a: &mut Acts,
    ) -> R {
        let mut pending = BTreeSet::new();
        for p in self.peers.clone() {
            for c in &about {
                self.ask(p, c, now, a)?;
                pending.insert((p, c.clone()));
            }
        }
        self.polls.push(MPoll {
            common,
            about,
            pending,
            proofs: BTreeMap::new(),
        });
        if common {
            self.next_poll = None;
        }
        Ok(())
    }
    fn start_common(&mut self, now: Duration, a: &mut Acts) -> R {
        self.start(true, self.heads.keys().cloned().collect(), now, a)
    }
    fn check(&mut self, c: &Committee) {
        if !self.active() {
            return;
        }
        let shown = self.shown.contains(c);
        let Some(h) = self.heads.get_mut(c) else {
            return;
        };
        let ok = match h.last {
            None => false,
            Some(Pf::Head) => true,
            Some(Pf::Start) => Self::start_ok(h, shown),
        };
        if ok && h.best.unwrap_or(0) <= h.own + 5 {
            h.caught = true;
        }
        if h.caught && *c == Committee::Registry {
            self.st = State::Ready;
        }
    }
    fn finish(&mut self, now: Duration, a: &mut Acts) {
        let (done, run): (Vec<_>, Vec<_>) = std::mem::take(&mut self.polls)
            .into_iter()
            .partition(|p| p.pending.is_empty());
        self.polls = run;
        for p in done {
            if p.common {
                self.next_poll = Some(now + PERIOD);
            }
            let mut bad = false;
            for c in &p.about {
                let Some(h) = self.heads.get_mut(c) else {
                    continue;
                };
                h.last = p
                    .proofs
                    .get(c)
                    .copied()
                    .filter(|x| *x == Pf::Head || Self::start_ok(h, self.shown.contains(c)));
                bad |= h.last.is_none();
                self.check(c);
            }
            if bad {
                a.seek += 1;
            }
        }
    }
    fn grow(&mut self, c: &Committee, height: u64, now: Duration, part: bool) {
        let Some(h) = self.heads.get_mut(c) else {
            return;
        };
        if height <= h.own {
            return;
        }
        h.own = height;
        h.grown = now;
        h.tried.clear();
        h.wait = None;
        h.unsure = None;
        if part {
            h.pause = S1;
        }
        self.check(c);
    }
    /// Запрос частей в конце вызова.
    fn settle(&mut self, now: Duration, a: &mut Acts) -> R {
        let active = self.active();
        for (c, h) in &mut self.heads {
            let need = active && h.part.is_none() && h.best.is_some_and(|b| b > h.own);
            let at = a
                .left
                .iter()
                .position(|x| matches!(x, Action::AskPart { committee, .. } if committee == c));
            if !need {
                if at.is_some() {
                    return Err(format!("лишний запрос части {c:?}"));
                }
                continue;
            }
            if h.wait.is_some_and(|t| t <= now) {
                h.wait = None;
                h.tried.clear();
                h.unsure = None;
            }
            let free: BTreeSet<u64> = self.peers.difference(&h.tried).copied().collect();
            let mut may = free.clone();
            if let Some(p) = h.unsure {
                if self.peers.contains(&p) {
                    may.insert(p);
                }
            }
            if may.is_empty() {
                if at.is_some() {
                    return Err(format!("круг {c:?} начат раньше паузы"));
                }
                if h.wait.is_none() {
                    h.wait = Some(now + h.pause);
                    h.pause = (h.pause * 2).min(STALL);
                }
                continue;
            }
            h.wait = None;
            if at.is_none() {
                return Err(format!(
                    "часть {c:?} с {} не запрошена, не спрошены {free:?}",
                    h.own + 1
                ));
            }
            let Action::AskPart {
                peer,
                question,
                from,
                ..
            } = a.left.remove(at.unwrap())
            else {
                unreachable!()
            };
            if !may.contains(&peer) {
                return Err(format!(
                    "часть {c:?}: пир {peer} уже спрошен или чужой, можно {may:?}"
                ));
            }
            if from != h.own + 1 {
                return Err(format!("часть {c:?} с {from}, а голова {}", h.own));
            }
            if !self.ids.insert(question) {
                return Err("номер вопроса повторён".into());
            }
            h.tried.insert(peer);
            if h.unsure == Some(peer) {
                h.unsure = None;
            }
            h.part = Some(MPart {
                peer,
                id: question,
                from,
                until: now + REPLY,
            });
        }
        Ok(())
    }
    fn time(&mut self, r: Reading, a: &mut Acts) -> R {
        let now = r.count;
        if r.slept > self.slept + Duration::from_millis(10) {
            if matches!(self.st, State::Checking | State::CatchingUp | State::Ready) {
                self.st = State::Seeking;
                self.forget();
                self.drop_all(Some(a));
            }
        }
        self.slept = r.slept;
        let late: Vec<_> = self
            .qs
            .iter()
            .filter(|(_, q)| q.until <= now)
            .map(|(k, _)| k.clone())
            .collect();
        for (p, c) in late {
            if self.qs.contains_key(&(p, c.clone())) {
                self.missed(p, &c, a);
            }
        }
        for h in self.heads.values_mut() {
            if h.part.as_ref().is_some_and(|p| p.until <= now) {
                let p = h.part.take().unwrap();
                self.old_p.push((p.peer, p.id));
            }
        }
        self.check_lost(a);
        self.finish(now, a);
        if self.active() && self.next_poll.is_some_and(|t| t <= now) {
            self.start_common(now, a)?;
        }
        if self.active() {
            for h in self.heads.values_mut() {
                if now - h.grown > STALL {
                    h.grown = now;
                    a.seek += 1;
                    if self.st == State::Ready {
                        a.age = true;
                    }
                }
            }
        }
        Ok(())
    }
    /// None — «Невозможно».
    fn event(&mut self, now: Duration, e: &Event, a: &mut Acts) -> R<bool> {
        use State::*;
        let st = self.st;
        let no = |bad: &[State]| bad.contains(&st);
        macro_rules! want { ($($o:ident),*) => {{ $( a.want.push(Action::Do(Order::$o)); )* }} }
        match e {
            Event::Tick => {}
            Event::Network(g) => {
                if st == Unset {
                    self.st = Seeking;
                    self.genesis = true;
                    want!(SaveNetwork)
                } else if *g == G {
                    want!(AddAddresses)
                } else {
                    want!(RefuseNetwork)
                }
            }
            Event::Session { peer } => {
                if no(&[Unset, Stopped]) {
                    return Ok(false);
                }
                self.peers.insert(*peer);
                if st == Seeking {
                    self.st = Checking;
                }
                if self.active() {
                    for c in self.heads.keys().cloned().collect::<Vec<_>>() {
                        self.ask(*peer, &c, now, a)?;
                    }
                }
            }
            Event::Foreign { peer } | Event::NoVersion { peer } => {
                if no(&[Unset, Stopped]) {
                    return Ok(false);
                }
                self.close(*peer, a);
                if matches!(e, Event::Foreign { .. }) {
                    a.want.push(Action::Exclude { peer: *peer });
                }
            }
            Event::Gone { peer } => self.lose(*peer),
            Event::Address => {
                if !no(&[Unset, Stopped]) {
                    want!(PublishAddress)
                }
            }
            Event::Enough { height } => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                want!(SavePoint);
                let r = self.heads.get_mut(&Committee::Registry).unwrap();
                r.named |= *height > 0;
                self.grow(&Committee::Registry, *height, now, false);
                if st == Checking {
                    self.st = CatchingUp;
                    for h in self.heads.values_mut() {
                        h.last = None;
                        h.grown = now;
                    }
                    self.start_common(now, a)?;
                }
            }
            Event::Lacking => {
                if st != Checking {
                    return Ok(false);
                }
                want!(AskSources)
            }
            Event::SourcesDisagree => {
                if st != Checking {
                    return Ok(false);
                }
                want!(SavePoints);
                self.to_stopped(a)
            }
            Event::Diverged => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                want!(SaveBranches);
                self.to_stopped(a)
            }
            Event::Restored => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                if st != Checking {
                    want!(SaveBranches);
                    self.to_stopped(a)
                }
            }
            Event::Stale => {
                if st == Unset {
                    return Ok(false);
                }
                if self.active() {
                    self.st = Checking;
                    self.forget();
                }
            }
            Event::Needed {
                committee,
                own,
                named,
            } => {
                if st == Unset {
                    return Ok(false);
                }
                let c = Committee::Other(committee.clone());
                if let Some(h) = self.heads.get_mut(&c) {
                    h.named |= named;
                    self.grow(&c, *own, now, false);
                } else {
                    self.heads.insert(c.clone(), MHead::new(*own, *named, now));
                    if self.active() {
                        self.start(false, [c].into(), now, a)?;
                    }
                }
            }
            Event::Released(l) => {
                let c = Committee::Other(l.clone());
                self.shown.remove(&c);
                for p in self.peers.clone() {
                    self.resolve(p, &c);
                    self.miss.remove(&(p, c.clone()));
                }
                if let Some(MHead { part: Some(p), .. }) = self.heads.remove(&c) {
                    self.old_p.push((p.peer, p.id));
                }
                for p in &mut self.polls {
                    p.about.remove(&c);
                }
                self.polls.retain(|p| !p.about.is_empty());
            }
            Event::Named(l) => {
                if let Some(h) = self.heads.get_mut(&Committee::Other(l.clone())) {
                    h.named = true
                }
            }
            Event::Grown { committee, height } => self.grow(committee, *height, now, false),
            Event::Transition => {
                for q in self.qs.values_mut() {
                    if q.waits {
                        q.until = now + REPLY;
                    }
                }
            }
            Event::Head {
                peer,
                question,
                reply,
            } => {
                let Some(c) = self
                    .qs
                    .iter()
                    .find(|(k, q)| k.0 == *peer && q.id == *question)
                    .map(|(k, _)| k.1.clone())
                else {
                    return Ok(true);
                };
                match reply {
                    HeadReply::Waits => self.qs.get_mut(&(*peer, c)).unwrap().waits = true,
                    HeadReply::Overloaded | HeadReply::Unproven => self.missed(*peer, &c, a),
                    _ => {
                        self.miss.remove(&(*peer, c.clone()));
                        if matches!(reply, HeadReply::Proven(_)) {
                            self.shown.insert(c.clone());
                        }
                        let shown = self.shown.contains(&c);
                        let h = self.heads.get_mut(&c).unwrap();
                        let pf = match reply {
                            HeadReply::Proven(_) => Some(Pf::Head),
                            HeadReply::Start if Self::start_ok(h, shown) => Some(Pf::Start),
                            _ => None,
                        };
                        if let (true, Some(pf)) = (matches!(st, CatchingUp | Ready), pf) {
                            for p in &mut self.polls {
                                if p.about.contains(&c) {
                                    let x = p.proofs.entry(c.clone()).or_insert(pf);
                                    if pf == Pf::Head {
                                        *x = pf;
                                    }
                                }
                            }
                            if let HeadReply::Proven(n) = reply {
                                h.best = h.best.max(Some(*n));
                                if *n > h.own + 100 {
                                    h.caught = false;
                                    if c == Committee::Registry && st == Ready {
                                        self.st = CatchingUp;
                                        for h in self.heads.values_mut() {
                                            h.last = None;
                                        }
                                        if !self.polls.iter().any(|p| p.common) {
                                            self.resolve(*peer, &c);
                                            self.start_common(now, a)?;
                                            return Ok(true);
                                        }
                                    }
                                }
                            } else {
                                h.best = h.best.max(Some(0));
                            }
                        }
                        self.resolve(*peer, &c);
                    }
                }
            }
            Event::Part {
                peer,
                question,
                reply,
            } => {
                let Some(c) = self
                    .heads
                    .iter()
                    .find(|(_, h)| {
                        h.part
                            .as_ref()
                            .is_some_and(|p| p.peer == *peer && p.id == *question)
                    })
                    .map(|(c, _)| c.clone())
                else {
                    return Ok(true);
                };
                let p = self.heads.get_mut(&c).unwrap().part.take().unwrap();
                self.old_p.push((p.peer, p.id));
                match reply {
                    // Верная, но не принята: документ не говорит, спрошен ли пир об этой части и вернулась ли пауза.
                    PartReply::Valid(n) if st == Checking && *n > self.heads[&c].own => {
                        self.heads.get_mut(&c).unwrap().unsure = Some(*peer)
                    }
                    PartReply::Valid(n) => {
                        if st != Checking && *n > self.heads[&c].own {
                            want!(SavePart);
                            self.grow(&c, *n, now, true);
                        }
                    }
                    PartReply::Wrong => self.close(*peer, a),
                    _ => {}
                }
            }
            Event::Conflict => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                if st != Checking {
                    want!(SaveBoth);
                    self.to_stopped(a)
                }
            }
            Event::OldConflict { peer } => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                if st != Checking {
                    want!(SaveEvidence);
                    self.close(*peer, a)
                }
            }
            Event::UnknownVersion => {
                if no(&[Unset, Seeking, Stopped]) {
                    return Ok(false);
                }
                if st == Checking {
                    want!(SavePoint)
                }
                self.to_stopped(a)
            }
            Event::Resumed => {
                if st == Stopped {
                    want!(Archive);
                    self.st = Seeking
                }
            }
        }
        self.check_lost(a);
        self.finish(now, a);
        Ok(true)
    }
    fn handle(&mut self, r: Reading, e: &Event, all: Vec<Action>, refused: bool) -> R {
        let mut a = Acts {
            left: all.clone(),
            want: vec![],
            seek: 0,
            seek_opt: false,
            age: false,
        };
        self.time(r, &mut a)?;
        if self.event(r.count, e, &mut a)? == refused {
            return Err(format!("отказ: ждали {}, получили {refused}", !refused));
        }
        self.settle(r.count, &mut a)?;
        let seek = a
            .left
            .iter()
            .filter(|x| **x == Action::Do(Order::SeekPeers))
            .count();
        let age = a.left.iter().any(|x| *x == Action::Do(Order::ShowAge));
        a.left
            .retain(|x| !matches!(x, Action::Do(Order::SeekPeers | Order::ShowAge)));
        if !a.seek_opt && ((seek > 0) != (a.seek > 0) || seek > a.seek) {
            return Err(format!("искать пиров: ждали {}, получили {seek}", a.seek));
        }
        if age != a.age {
            return Err(format!(
                "показать давность: ждали {}, получили {age}",
                a.age
            ));
        }
        if sorted(&a.left) != sorted(&a.want) {
            return Err(format!(
                "действия: ждали {:?}, получили {:?}",
                a.want, a.left
            ));
        }
        // После закрытия сеанса пира не спрашивают.
        let mut shut = BTreeSet::new();
        for x in &all {
            match x {
                Action::Close { peer } => {
                    shut.insert(*peer);
                }
                Action::AskHead { peer, .. } | Action::AskPart { peer, .. }
                    if shut.contains(peer) =>
                {
                    return Err("вопрос закрытому пиру".into());
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl MHead {
    fn new(own: u64, named: bool, now: Duration) -> Self {
        MHead {
            own,
            named,
            best: None,
            last: None,
            caught: false,
            grown: now,
            part: None,
            tried: BTreeSet::new(),
            wait: None,
            pause: S1,
            unsure: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cmd {
    Adv(u64),
    Sleep,
    Session,
    Gone(u8),
    Foreign(u8),
    NoVersion(u8),
    OldConflict(u8),
    Enough(u64),
    Ev(u8),
    Needed(u8, u64, bool),
    Released(u8),
    Named(u8),
    Grown(u8, u64),
    Head(u8, u8, u64),
    Part(u8, u8, u64),
    LateHead(u8, u8),
    LatePart(u8, u8),
    Cross(u8),
    /// Часы идут или устройство спит, а узел узнаёт об этом только со следующим событием.
    Skip(u64),
    Doze,
}
fn com(i: u8) -> Committee {
    if i == 0 {
        Committee::Registry
    } else {
        Committee::Other(lab(i))
    }
}
fn lab(i: u8) -> Label {
    Label::new(["S", "M", "Z"][(i as usize - 1) % 3]).unwrap()
}

struct Run {
    node: Node,
    m: Model,
    r: Reading,
    peer: u64,
    log: Option<String>,
    events: u64,
    hit: [u64; 6],
    direct: bool,
    refused: u64,
    busy: u64,
}
impl Run {
    fn new(genesis: bool, stopped: bool, own: u64) -> Self {
        let r = Reading {
            count: Duration::from_secs(1000),
            slept: Duration::ZERO,
            system: Duration::ZERO,
        };
        Run {
            node: Node::new(r, genesis.then_some(G), stopped, own),
            m: Model::new(genesis, stopped, own, r.count),
            r,
            peer: 0,
            log: None,
            events: 0,
            hit: [0; 6],
            direct: false,
            refused: 0,
            busy: 0,
        }
    }
    fn live(&self, k: u8) -> Option<u64> {
        let n = self.m.peers.len();
        if n == 0 {
            None
        } else {
            self.m.peers.iter().nth(k as usize % n).copied()
        }
    }
    fn send(&mut self, e: Event) -> R {
        if !self.direct {
            self.single(Event::Tick)?;
        }
        self.single(e)
    }
    fn single(&mut self, e: Event) -> R {
        self.events += 1;
        let mut idle = self.node.clone();
        let (acts, got) = self.node.handle(self.r, e.clone());
        if let Some(l) = &mut self.log {
            let _ = writeln!(
                l,
                "  {:>8.1}с {e:?} -> {acts:?} {got:?}",
                self.r.count.as_secs_f64() - 1000.0
            );
        }
        if let Err(x) = &got {
            self.refused += 1;
            if !acts.is_empty() {
                self.busy += 1;
            }
            if idle.handle(self.r, Event::Tick) != (acts.clone(), Ok(()))
                || format!("{idle:?}") != format!("{:?}", self.node)
            {
                return Err("отказ — не то же, что ход времени".into());
            }
            if x.state != self.node.state() {
                return Err("отказ назвал другое состояние".into());
            }
        }
        self.m.handle(self.r, &e, acts, got.is_err())?;
        if self.node.state() != self.m.st {
            return Err(format!(
                "состояние: ждали {:?}, получили {:?}",
                self.m.st,
                self.node.state()
            ));
        }
        for i in 0..4 {
            let c = com(i);
            let h = self.m.heads.get(&c);
            if self.node.own(&c) != h.map(|h| h.own) {
                return Err(format!(
                    "голова {c:?}: ждали {:?}, получили {:?}",
                    h.map(|h| h.own),
                    self.node.own(&c)
                ));
            }
            let w = self.m.st == State::Ready && h.is_some_and(|h| h.caught);
            if self.node.may_work(&c) != w {
                return Err(format!(
                    "роль в {c:?}: ждали {w}, получили {}",
                    self.node.may_work(&c)
                ));
            }
        }
        if self.events % 8 == 1 {
            let d = format!("{:?}", self.node);
            let n = d.matches("caught_up: true").count();
            let want = self.m.heads.values().filter(|h| h.caught).count();
            if n != want {
                return Err(format!("догнано: ждали {want}, получили {n}"));
            }
            let cap = 1500
                + 700 * self.m.heads.len()
                + 300 * (1 + self.m.peers.len()) * (1 + self.m.heads.len()) * 2;
            if d.len() > cap {
                return Err(format!("память {} > {cap}", d.len()));
            }
        }
        self.hit[self.m.st as usize] += 1;
        Ok(())
    }
    /// Чужой или поздний ответ: то же, что ход времени.
    fn stray(&mut self, e: Event) -> R {
        let mut idle = self.node.clone();
        let want = idle.handle(self.r, Event::Tick);
        if self.node.clone().handle(self.r, e.clone()) != want {
            return Err("лишний ответ вызвал действия".into());
        }
        self.single(e)?;
        if format!("{idle:?}") != format!("{:?}", self.node) {
            return Err("лишний ответ изменил память".into());
        }
        Ok(())
    }
    fn head_reply(&self, c: &Committee, k: u8, d: u64) -> HeadReply {
        let own = self.m.heads.get(c).map_or(0, |h| h.own);
        match k % 7 {
            0 | 6 => HeadReply::Proven((own + d).max(1)),
            1 => HeadReply::Start,
            2 => HeadReply::NotFollowed,
            3 => HeadReply::Overloaded,
            4 => HeadReply::Unproven,
            _ => HeadReply::Waits,
        }
    }
    fn part_reply(own: u64, k: u8, d: u64) -> PartReply {
        match k % 5 {
            0 | 4 => PartReply::Valid(own + d.max(1)),
            1 => PartReply::Wrong,
            2 => PartReply::Missing,
            _ => PartReply::Overloaded,
        }
    }
    fn go(&mut self, c: Cmd) -> R {
        match c {
            Cmd::Adv(ms) => {
                self.r.count += Duration::from_millis(ms);
                self.single(Event::Tick)
            }
            Cmd::Skip(ms) => {
                self.r.count += Duration::from_millis(ms);
                Ok(())
            }
            Cmd::Doze => {
                self.r.count += S1;
                self.r.slept += S1;
                Ok(())
            }
            Cmd::Sleep => {
                self.r.count += S1;
                self.r.slept += S1;
                self.single(Event::Tick)
            }
            Cmd::Session => {
                if self.m.peers.len() >= 5 {
                    return Ok(());
                }
                self.peer += 1;
                self.send(Event::Session { peer: self.peer })
            }
            Cmd::Gone(k) => match self.live(k) {
                Some(peer) => self.send(Event::Gone { peer }),
                None => self.stray(Event::Gone { peer: 1_000_000 }),
            },
            Cmd::Foreign(k) | Cmd::NoVersion(k) => {
                let peer = if k < 8 { self.live(k) } else { None }.unwrap_or(900_000);
                self.send(if matches!(c, Cmd::Foreign(_)) {
                    Event::Foreign { peer }
                } else {
                    Event::NoVersion { peer }
                })
            }
            Cmd::OldConflict(k) => match if k < 8 { self.live(k) } else { Some(900_000) } {
                Some(peer) => self.send(Event::OldConflict { peer }),
                None => Ok(()),
            },
            Cmd::Enough(d) => {
                let own = self.m.heads[&Committee::Registry].own;
                self.send(Event::Enough {
                    height: if d == 999 {
                        own.saturating_sub(3)
                    } else {
                        own + d
                    },
                })
            }
            Cmd::Ev(k) => self.send(match k {
                0 => Event::Lacking,
                1 => Event::SourcesDisagree,
                2 => Event::Diverged,
                3 => Event::Restored,
                4 => Event::Stale,
                5 => Event::Conflict,
                6 => Event::UnknownVersion,
                7 => Event::Resumed,
                8 => Event::Network(G),
                9 => {
                    if self.m.genesis {
                        Event::Network([9; 32])
                    } else {
                        Event::Network(G)
                    }
                }
                10 => Event::Address,
                _ => Event::Transition,
            }),
            Cmd::Needed(i, own, named) => {
                if self.m.heads.contains_key(&com(i)) {
                    Ok(())
                } else {
                    self.send(Event::Needed {
                        committee: lab(i),
                        own,
                        named: named || own > 0,
                    })
                }
            }
            Cmd::Released(i) => self.send(Event::Released(lab(i))),
            Cmd::Named(i) => self.send(Event::Named(lab(i))),
            Cmd::Grown(i, d) => {
                let Some(h) = self.m.heads.get(&com(i)) else {
                    return Ok(());
                };
                let height = (h.own + d).saturating_sub(2);
                self.send(Event::Grown {
                    committee: com(i),
                    height,
                })
            }
            Cmd::Head(k, kind, d) => {
                let n = self.m.qs.len();
                if n == 0 {
                    return Ok(());
                }
                let ((peer, c), q) = self
                    .m
                    .qs
                    .iter()
                    .nth(k as usize % n)
                    .map(|(a, b)| (a.clone(), b.id))
                    .unwrap();
                let reply = self.head_reply(&c, kind, d);
                self.send(Event::Head {
                    peer,
                    question: q,
                    reply,
                })?;
                if reply != HeadReply::Waits {
                    self.stray(Event::Head {
                        peer,
                        question: q,
                        reply: HeadReply::Proven(1_000_000),
                    })?;
                }
                Ok(())
            }
            Cmd::Part(k, kind, d) => {
                let v: Vec<_> = self
                    .m
                    .heads
                    .values()
                    .filter_map(|h| h.part.as_ref().map(|p| (p.peer, p.id, p.from - 1)))
                    .collect();
                if v.is_empty() {
                    return Ok(());
                }
                let (peer, question, own) = v[k as usize % v.len()];
                self.send(Event::Part {
                    peer,
                    question,
                    reply: Self::part_reply(own, kind, d),
                })?;
                self.stray(Event::Part {
                    peer,
                    question,
                    reply: PartReply::Wrong,
                })
            }
            Cmd::LateHead(k, kind) => {
                let n = self.m.old_h.len();
                if n == 0 {
                    return Ok(());
                }
                let (peer, question) = self.m.old_h[n - 1 - k as usize % n];
                let reply = self.head_reply(&Committee::Registry, kind, 500);
                self.stray(Event::Head {
                    peer,
                    question,
                    reply,
                })
            }
            Cmd::LatePart(k, kind) => {
                let n = self.m.old_p.len();
                if n == 0 {
                    return Ok(());
                }
                let (peer, question) = self.m.old_p[n - 1 - k as usize % n];
                self.stray(Event::Part {
                    peer,
                    question,
                    reply: Self::part_reply(600, kind, 5),
                })
            }
            Cmd::Cross(k) => {
                let n = self.m.qs.len();
                if n == 0 {
                    return Ok(());
                }
                let ((peer, _), q) = self
                    .m
                    .qs
                    .iter()
                    .nth(k as usize % n)
                    .map(|(a, b)| (a.clone(), b.id))
                    .unwrap();
                self.stray(Event::Head {
                    peer: peer + 1,
                    question: q,
                    reply: HeadReply::Proven(1_000_000),
                })?;
                self.stray(Event::Part {
                    peer,
                    question: q,
                    reply: PartReply::Wrong,
                })
            }
        }
    }
}

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % m
    }
    fn of(&mut self, v: &[u64]) -> u64 {
        v[self.n(v.len() as u64) as usize]
    }
}
fn random(g: &mut Rng, calm: bool) -> Cmd {
    let k = g.n(8) as u8;
    let i = g.n(4) as u8;
    let up = [0, 1, 2, 4, 5, 6, 7, 50, 99, 100, 101, 102, 500];
    match g.n(if calm { 86 } else { 100 }) {
        0..=17 => {
            let ms = g.of(&[
                0, 1, 10, 500, 999, 1000, 1001, 2000, 4000, 5000, 9999, 10_000, 10_001, 20_000,
                29_999, 30_000, 30_001, 31_000, 60_000, 60_001, 120_000,
            ]);
            if g.n(2) == 0 {
                Cmd::Adv(ms)
            } else {
                Cmd::Skip(ms)
            }
        }
        18..=45 => Cmd::Head(
            k,
            if calm && g.n(3) > 0 { 0 } else { g.n(7) as u8 },
            g.of(&up),
        ),
        46..=63 => Cmd::Part(
            k,
            if calm && g.n(3) > 0 { 0 } else { g.n(5) as u8 },
            g.of(&[1, 1, 2, 5, 40, 95, 96, 100, 500]),
        ),
        64..=68 => Cmd::Session,
        69 => Cmd::Gone(k),
        70..=72 => Cmd::Needed(1 + i % 3, g.of(&[0, 0, 3, 500]), g.n(2) == 0),
        73 => Cmd::Released(1 + i % 3),
        74 => Cmd::Named(1 + i % 3),
        75..=77 => Cmd::Grown(i, g.of(&[0, 2, 3, 4, 8, 60])),
        78 => Cmd::LateHead(k, g.n(7) as u8),
        79 => Cmd::LatePart(k, g.n(5) as u8),
        80 => Cmd::Cross(k),
        81..=82 => Cmd::Ev(11),
        83..=85 => Cmd::Enough(g.of(&[0, 0, 1, 50, 999])),
        86 => {
            if g.n(3) == 0 {
                Cmd::Sleep
            } else {
                Cmd::Doze
            }
        }
        87 => Cmd::Foreign(g.n(16) as u8),
        88 => Cmd::NoVersion(g.n(16) as u8),
        89 => Cmd::OldConflict(g.n(16) as u8),
        90 => Cmd::Gone(k),
        91 => Cmd::Ev(4),
        92..=94 => Cmd::Ev(7),
        _ => Cmd::Ev(g.n(12) as u8),
    }
}
fn starts() -> Vec<(bool, bool, u64, Vec<Cmd>)> {
    let ready = |p: usize| {
        let mut v = vec![Cmd::Session; p];
        v.push(Cmd::Enough(0));
        v.extend(vec![Cmd::Head(0, 0, 0); p]);
        v
    };
    let mut two = vec![
        Cmd::Session,
        Cmd::Session,
        Cmd::Needed(1, 500, true),
        Cmd::Enough(0),
    ];
    two.extend([Cmd::Head(0, 0, 0); 4]);
    vec![
        (false, false, 0, vec![]),
        (true, true, 500, vec![]),
        (true, false, 0, vec![]),
        (true, false, 0, vec![Cmd::Session, Cmd::Enough(0)]),
        (true, false, 500, ready(1)),
        (true, false, 500, ready(3)),
        (true, false, 500, two),
    ]
}
fn play(s: &(bool, bool, u64, Vec<Cmd>), cmds: &[Cmd], log: bool, direct: bool) -> (R, Run) {
    let mut run = Run::new(s.0, s.1, s.2);
    run.direct = direct;
    if log {
        run.log = Some(String::new());
    }
    let out = s.3.iter().chain(cmds).try_for_each(|c| run.go(*c));
    (out, run)
}
fn report(s: &(bool, bool, u64, Vec<Cmd>), mut cmds: Vec<Cmd>, direct: bool) -> String {
    // Сжать цепочку, пока вид ошибки тот же.
    let kind = |r: &R| {
        r.as_ref()
            .err()
            .map(|e| e.chars().take(12).collect::<String>())
    };
    let want = kind(&play(s, &cmds, false, direct).0);
    loop {
        let n = cmds.len();
        for i in (0..cmds.len()).rev() {
            let mut v = cmds.clone();
            v.remove(i);
            if kind(&play(s, &v, false, direct).0) == want {
                cmds = v;
            }
        }
        if cmds.len() == n {
            break;
        }
    }
    let (e, run) = play(s, &cmds, true, direct);
    format!(
        "\n=== {}\nначало {:?}\n{cmds:?}\n{}",
        e.unwrap_err(),
        s,
        run.log.unwrap()
    )
}
fn env(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

#[test]
fn oracle_random() {
    let (chains, len, limit) = (
        env("CHAINS", 20_000),
        env("LEN", 60),
        env("SHOW", 6) as usize,
    );
    let threads = 4;
    let out: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                sc.spawn(move || {
                    let mut g = Rng(0x9E37_79B9_7F4A_7C15 ^ (env("SEED", 1) * 1000 + t + 1));
                    let (mut ev, mut hit, mut bad) = (0, [0u64; 8], BTreeMap::new());
                    let st = starts();
                    for _ in 0..chains / threads {
                        let s = &st[g.n(st.len() as u64) as usize];
                        let calm = g.n(3) > 0;
                        let direct = g.n(3) > 0;
                        let cmds: Vec<_> = (0..len).map(|_| random(&mut g, calm)).collect();
                        let (r, run) = play(s, &cmds, false, direct);
                        ev += run.events;
                        for i in 0..6 {
                            hit[i] += run.hit[i];
                        }
                        hit[6] += run.refused;
                        hit[7] += run.busy;
                        if let Err(e) = r {
                            let key: String =
                                e.chars().filter(|c| !c.is_ascii_digit()).take(14).collect();
                            if bad.len() < limit && !bad.contains_key(&key) {
                                bad.insert(key, (1, report(s, cmds, direct)));
                            } else if let Some(x) = bad.get_mut(&key) {
                                x.0 += 1;
                            }
                        }
                    }
                    (ev, hit, bad)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut all = BTreeMap::new();
    let (mut ev, mut hit) = (0, [0; 8]);
    for (e, h, b) in out {
        ev += e;
        for i in 0..8 {
            hit[i] += h[i];
        }
        for (k, v) in b {
            let x = all.entry(k).or_insert((0, v.1));
            x.0 += v.0;
        }
    }
    println!(
        "цепочек {chains}, событий {ev}, по состояниям {:?}, отказов {}, из них с действиями {}",
        &hit[..6],
        hit[6],
        hit[7]
    );
    for (k, (n, t)) in &all {
        println!("[{k}] × {n}{t}");
    }
    assert!(all.is_empty());
}

/// Полный перебор коротких цепочек из каждого начала.
#[test]
fn oracle_full() {
    let depth = env("DEPTH", 3) as usize;
    let direct = env("DIRECT", 1) == 1;
    let abc = [
        Cmd::Adv(1000),
        Cmd::Adv(10_000),
        Cmd::Adv(30_001),
        Cmd::Session,
        Cmd::Gone(0),
        Cmd::Enough(0),
        Cmd::Ev(4),
        Cmd::Needed(1, 0, false),
        Cmd::Grown(0, 3),
        Cmd::Head(0, 0, 0),
        Cmd::Head(0, 0, 7),
        Cmd::Head(0, 0, 101),
        Cmd::Head(1, 0, 101),
        Cmd::Head(0, 1, 0),
        Cmd::Head(0, 3, 0),
        Cmd::Head(0, 5, 0),
        Cmd::Ev(11),
        Cmd::Part(0, 0, 2),
        Cmd::Part(0, 0, 101),
        Cmd::Part(0, 1, 0),
        Cmd::Part(0, 2, 0),
        Cmd::Sleep,
        Cmd::Released(1),
        Cmd::Skip(30_001),
        Cmd::Skip(10_000),
        Cmd::Doze,
        Cmd::Ev(0),
    ];
    let st = starts();
    let n = abc.len().pow(depth as u32);
    let jobs: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..4usize)
            .map(|t| {
                let (st, abc) = (&st, &abc);
                sc.spawn(move || {
                    let (mut ev, mut ch, mut bad) = (0u64, 0u64, BTreeMap::new());
                    for s in &st[2..] {
                        for x in (t..n).step_by(4) {
                            let mut y = x;
                            let cmds: Vec<_> = (0..depth)
                                .map(|_| {
                                    let c = abc[y % abc.len()];
                                    y /= abc.len();
                                    c
                                })
                                .collect();
                            let (r, run) = play(s, &cmds, false, direct);
                            ev += run.events;
                            ch += 1;
                            if let Err(e) = r {
                                let key: String =
                                    e.chars().filter(|c| !c.is_ascii_digit()).take(14).collect();
                                bad.entry(key).or_insert_with(|| report(s, cmds, direct));
                            }
                        }
                    }
                    (ev, ch, bad)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (mut ev, mut ch, mut all) = (0, 0, BTreeMap::new());
    for (e, c, b) in jobs {
        ev += e;
        ch += c;
        all.extend(b);
    }
    println!("полный перебор: цепочек {ch}, событий {ev}");
    for t in all.values() {
        println!("{t}");
    }
    assert!(all.is_empty());
}
