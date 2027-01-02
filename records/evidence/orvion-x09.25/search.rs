//! Перебор цепочек событий основания доверия. Написал проверяющий, ожидания — из A07, а не из кода.
//! Запуск: python3 search.py <пустая папка>. Секунды и затравка: FUZZ_SECONDS, BFS_SECONDS, FUZZ_SEED.
use super::*;
use crate::{Accepted, Admission, Conflict, External, Kept, Lack, Linked, NotAccepted, TOLERANCE};
use format::trust::{Pair, PairPlace};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::sync::{Arc, Mutex};
use store::Disk;

#[derive(Clone, Default)]
struct Mem(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);
impl Mem {
    fn copy(&self) -> Self { Self(Arc::new(Mutex::new(self.0.lock().unwrap().clone()))) }
}
fn none() -> io::Error { io::Error::from(io::ErrorKind::NotFound) }
impl Disk for Mem {
    fn list(&self) -> io::Result<Vec<String>> { Ok(self.0.lock().unwrap().keys().cloned().collect()) }
    fn read(&self, n: &str) -> io::Result<Vec<u8>> { self.0.lock().unwrap().get(n).cloned().ok_or_else(none) }
    fn create(&mut self, n: &str, b: &[u8]) -> io::Result<()> { self.0.lock().unwrap().insert(n.into(), b.to_vec()); Ok(()) }
    fn write(&mut self, n: &str, at: u64, b: &[u8]) -> io::Result<()> {
        let mut m = self.0.lock().unwrap();
        let f = m.get_mut(n).ok_or_else(none)?;
        let at = at as usize;
        if f.len() < at + b.len() { f.resize(at + b.len(), 0) }
        f[at..at + b.len()].copy_from_slice(b);
        Ok(())
    }
    fn sync(&mut self, _: &str) -> io::Result<()> { Ok(()) }
    fn sync_dir(&mut self) -> io::Result<()> { Ok(()) }
    fn rename(&mut self, a: &str, b: &str) -> io::Result<()> {
        let mut m = self.0.lock().unwrap();
        let f = m.remove(a).ok_or_else(none)?;
        m.insert(b.into(), f);
        Ok(())
    }
    fn remove(&mut self, n: &str) -> io::Result<()> { self.0.lock().unwrap().remove(n); Ok(()) }
}

const GAP: u64 = 3; // point k stands on height 3k
const LAST: u64 = 7;
const KA_TOP: u64 = 6;

struct Chain {
    ids: Vec<Hash>, // by height, 0 = genesis (registry) or zeros (KA)
    headers: Vec<Header>, // headers[h-1]
    sources: Vec<Valid<Source>>,
    points: Vec<Point>, // points[k-1]
    bytes: Vec<Vec<u8>>,
    fork: Valid<Source>, // placeholder fork block, see `forks`
    forks: Vec<Valid<Source>>, // another child of ids[h-1] at height h
}
struct World { lines: Vec<Chain>, ka: Vec<Chain>, net: Network }

/// `splits`: (first differing height, parent line)
fn chain(reg: bool, top: u64, base: Option<(&Vec<Draft>, u64)>, salt: u8) -> (Vec<Draft>, Chain) {
    let first = if reg { 1 } else { 30 };
    let mut drafts: Vec<Draft> = Vec::new();
    let mut before = id();
    let mut parent = if reg { id() } else { [0; 32] };
    let mut forks = Vec::new();
    for h in 1..=top {
        let point = reg && h % GAP == 0;
        let draft = match base {
            Some((b, s)) if h < s => b[h as usize - 1].clone(),
            _ => Draft {
                committee: if reg { "REG" } else { "KA" },
                epoch: if reg { h / GAP } else { 0 },
                height: h,
                time: START + h * 1000,
                parent,
                records: vec![if point { mark(h / GAP, before, 1) } else { mark(1, [0; 32], 1) }],
                salt,
            },
        };
        let mut f = draft.clone();
        f.parent = parent;
        f.salt = 200 + salt;
        forks.push(f.source(first, &QUORUM));
        parent = draft.id();
        if point { before = parent }
        drafts.push(draft);
    }
    let mut ids = vec![if reg { id() } else { [0; 32] }];
    ids.extend(drafts.iter().map(Draft::id));
    let (mut points, mut bytes) = (vec![], vec![]);
    if reg {
        for k in 1..=top / GAP {
            let b = write(&drafts[(k * GAP) as usize - 1].confirm(0, 1, &QUORUM));
            let Answer::Valid(p) = check(&b, &network(), None, None) else { panic!() };
            points.push(*p);
            bytes.push(b);
        }
    }
    let c = Chain {
        ids,
        headers: drafts.iter().map(|d| d.header().0).collect(),
        sources: drafts.iter().map(|d| d.source(first, &QUORUM)).collect(),
        points, bytes, fork: forks[0].clone(), forks,
    };
    (drafts, c)
}

fn world() -> World {
    let top = LAST * GAP + 2;
    let (da, a) = chain(true, top, None, 1);
    let (_, b) = chain(true, top, Some((&da, 8)), 2); // points 3.. differ
    let (_, c) = chain(true, top, Some((&da, 14)), 3); // points 5.. differ
    let (ka, k0) = chain(false, KA_TOP, None, 1);
    let (_, k1) = chain(false, KA_TOP, Some((&ka, 3)), 2);
    let _ = (&a.fork, TOLERANCE);
    World { lines: vec![a, b, c], ka: vec![k0, k1], net: network() }
}
/// Which KA branch the registry line records.
fn ka_of(line: usize) -> usize { usize::from(line == 1) }

impl World {
    fn pid(&self, l: usize, n: u64) -> Hash { self.lines[l].ids[(n * GAP) as usize] }
    fn line_of(&self, id: &Hash) -> usize { self.lines.iter().position(|c| c.ids.contains(id)).unwrap() }
    fn recorded(&self, n: u64, stands: bool) -> u64 { if stands { n.min(2) } else { n.min(KA_TOP) } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ev {
    Advance(usize),
    Sources(u64, usize, usize),
    Height(u64, usize, usize, u8),
    Ka(u64, usize, u8),
    Resume,
    /// choice: 0 none, 1 of this line, 2 of the next line (a mistake)
    Accept { line: usize, n: u64, choice: u8, saved: bool },
    /// The walk is open: the own block is one of the old history, at or below the newest target.
    OldHeight(u64, usize),
    Link(bool),
    Settle(bool),
    SettleKa,
    Restart,
}

struct Sim<'a> {
    w: &'a World,
    disk: Mem,
    t: Option<Trust<Mem>>,
    target: Vec<(u64, Hash)>,
    archive: BTreeSet<Hash>,
    replaced: Vec<(u64, Hash)>,
    /// KA heights whose block the registry of this own line named.
    ka_settled: BTreeSet<u64>,
    top: u64,
    ka_stands: bool,
    bad: Vec<(&'static str, String)>,
    applied: u64,
    /// Truth may rest on a choice that a later choice or point contradicts.
    log: bool,
}

fn a_side(_: &Pair, _: &Hash) -> bool { true }
fn now() -> u64 { START + 60_000 }

impl<'a> Sim<'a> {
    fn new(w: &'a World, top: u64, ka_stands: bool) -> Self {
        let disk = Mem::default();
        let t = Trust::create(disk.clone(), [7; 32], w.net.clone()).unwrap();
        Self { w, disk, t: Some(t), target: vec![], archive: BTreeSet::new(), replaced: vec![], ka_settled: BTreeSet::new(), top, ka_stands, bad: vec![], applied: 0, log: false }
    }
    fn fork(&self) -> Self {
        let disk = self.disk.copy();
        let t = Trust::open(disk.clone(), Some([7; 32]), self.w.net.clone()).unwrap();
        Self { w: self.w, disk, t: Some(t), target: self.target.clone(), archive: self.archive.clone(), replaced: self.replaced.clone(), ka_settled: self.ka_settled.clone(), top: self.top, ka_stands: self.ka_stands, bad: vec![], applied: 0, log: self.log }
    }
    fn twin(&self) -> Self {
        let mut s = self.fork();
        let next = self.t().probe().1;
        s.t = s.t.take().map(|t| t.with_next(next));
        s
    }
    /// A07: may the next own point be taken? No is stronger than Unknown.
    fn doc_point(&self, l: usize, k: u64) -> Admission {
        let (id, h) = (self.w.pid(l, k), k * GAP);
        let mut out = Admission::Yes;
        for p in self.closed() {
            let (here, above) = match &p.place {
                PairPlace::Point(a) => (a.number.get() == k, a.number.get() == k),
                PairPlace::Height(a) if a.committee == label("REG") => (a.height.get() == h, a.height.get() <= h),
                _ => continue,
            };
            match p.truth { Some(x) if here && x != id => return Admission::No, None if above => out = Admission::Unknown, _ => {} }
        }
        out
    }
    /// The same question to the code, by the call that A07 and the docs of `admits` name.
    fn block(&self, l: usize, h: u64) -> Admission {
        if h % GAP == 0 && h / GAP <= LAST { self.t().admits_point(&self.w.lines[l].points[(h / GAP) as usize - 1]) } else { self.t().admits(&label("REG"), h, &self.w.lines[l].ids[h as usize]) }
    }
    fn t(&self) -> &Trust<Mem> { self.t.as_ref().unwrap() }
    fn reopen(&mut self) { self.t = None; self.t = Some(Trust::open(self.disk.clone(), Some([7; 32]), self.w.net.clone()).unwrap()); }
    fn halted(&self) -> bool { self.t().probe().0.halt.is_some() }
    fn open(&self) -> Vec<Pair> { self.t().probe().0.open.as_slice().iter().map(|p| Pair::clone(p)).collect() }
    fn closed(&self) -> Vec<Pair> { self.t().probe().0.closed.as_slice().iter().map(|p| Pair::clone(p)).collect() }
    fn own(&self) -> (u64, u64, Hash) { let k = self.t().own(); (k.number, k.height, k.id) }
    fn fail(&mut self, kind: &'static str, text: String) { self.bad.push((kind, text)) }

    /// Registry settled height pairs without a truth, or settled numbers without one.
    fn unknown_reg(&self) -> bool {
        self.closed().iter().any(|p| p.truth.is_none() && !matches!(&p.place, PairPlace::Height(a) if a.committee == label("KA")))
    }

    fn choices(&self, line: usize) -> Vec<(&'static str, Hash)> {
        let mut out = vec![];
        let all: Vec<Pair> = self.open().into_iter().chain(self.closed()).collect();
        for p in all {
            let b = match &p.place {
                PairPlace::Point(a) => self.w.pid(line, a.number.get()),
                PairPlace::Height(a) if a.committee == label("REG") => self.w.lines[line].ids[a.height.get() as usize],
                PairPlace::Height(a) => self.w.ka[ka_of(line)].ids[a.height.get() as usize],
            };
            let b = if a_side(&p, &b) { b } else { continue };
            if !out.contains(&("А", b)) { out.push(("А", b)); out.push(("Б", b)); }
        }
        out
    }

    fn apply(&mut self, e: Ev) {
        let w = self.w;
        let reg = label("REG");
        let open = self.open();
        let (num, height, own) = self.own();
        let before = self.t().probe().0.clone();
        let mut did = true;
        match e {
            Ev::Restart => self.reopen(),
            Ev::Resume => {
                if !self.halted() { return }
                match self.t.take().unwrap().resume() {
                    Ok(t) => self.t = Some(t),
                    Err(x) => { if open.len() < 16 { self.fail("resume", format!("{x:?}")) } self.reopen() }
                }
            }
            Ev::Advance(l) => {
                let c = &w.lines[l];
                if self.halted() || !open.is_empty() || num >= self.top || w.pid(l, num) != own { return }
                let doc = self.doc_point(l, num + 1);
                let point = c.points[num as usize].clone();
                let code = self.t().admits_point(&point);
                if doc != code { self.fail("admits-point", format!("{e:?}: want {doc:?}, got {code:?}")) }
                // A correct caller takes only admitted blocks.
                let ready = (height + 1..height + GAP).all(|h| self.block(l, h) == Admission::Yes);
                if !ready && doc == Admission::Yes { return }
                match self.t.take().unwrap().advance(point) {
                    Ok(t) => { self.t = Some(t); if doc != Admission::Yes { self.fail("advance-disputed", format!("{e:?}: {doc:?}")) } }
                    Err(x) => { if doc == Admission::Yes { self.fail("advance", format!("{x:?}")) } self.reopen(); if *self.t().probe().0 != before { self.fail("advance-changed", String::new()) } }
                }
            }
            Ev::Sources(n, a, b) => {
                let (x, y) = (w.pid(a, n), w.pid(b, n));
                if self.halted() || n > self.top || x == y || self.t().is_settled(n, &x, &y) { return }
                let t = self.t.take().unwrap();
                self.t = Some(t.stop_sources(&w.lines[a].points[n as usize - 1], &w.lines[b].points[n as usize - 1]).unwrap());
            }
            Ev::Height(h, a, b, mode) => {
                let (ours, theirs) = (&w.lines[a], &w.lines[b]);
                let walking = !self.target.is_empty() || self.t().wanted().is_some();
                if self.halted() || !open.is_empty() || w.pid(a, num) != own || (walking && h <= height) { return }
                if h > self.top * GAP + 2 || (height + 1..=h).any(|i| self.block(a, i) != Admission::Yes) { return }
                if h <= height && self.block(a, h) != Admission::Yes { return }
                // b == a means a fresh fork above the own block h - 1.
                let fresh = a == b;
                let src = if fresh { &ours.forks[h as usize - 1] } else { &theirs.sources[h as usize - 1] };
                let id = block_id(&src.header);
                if id == ours.ids[h as usize] { return }
                let down: Vec<Header> = (1..h).rev().map(|i| theirs.headers[i as usize - 1].clone()).collect();
                let wrong: Vec<Header> = (1..h).rev().map(|i| ours.headers[i as usize - 1].clone()).collect();
                let heads: &[Header] = match mode { 0 => &down, 1 => &[], 2 => &down[..down.len().min(2)], _ => &wrong };
                let sure = !self.unknown_reg() && self.t().wanted().is_none();
                let archive = self.archive.clone();
                // While the walk is open the caller has the old history up to the target and the new one from the own point.
                let old = self.target.last().map(|q| (q.0 * GAP, w.line_of(&q.1)));
                let low = if self.target.is_empty() { 0 } else { height };
                let mine = |i: u64, x: &Hash| (i >= low && i <= h && ours.ids[i as usize] == *x) || old.is_some_and(|(top, l)| i <= top && w.lines[l].ids[i as usize] == *x);
                let kept = |i: u64, x: &Hash| {
                    if mine(i, x) { Some(Kept::Own) }
                    else if sure && archive.contains(x) { Some(Kept::Lost) } else { None }
                };
                // Expected answer: read the branch down.
                let closed = self.closed();
                let mut want = "new";
                let mut path = vec![(h, id)];
                path.extend((0..h).rev().map(|i| (i, theirs.ids[i as usize])));
                let goes = |i: u64| closed.iter().any(|p| match &p.place { PairPlace::Height(a) => a.committee == reg && a.height.get() <= i, PairPlace::Point(_) => true });
                for (i, x) in &path {
                    if *i < h && !goes(*i + 1) { break }
                    let is_own = *i < h && mine(*i, x);
                    let pair = closed.iter().find(|p| !matches!(&p.place, PairPlace::Height(a) if a.committee != reg) && [p.first, p.second].contains(x));
                    if let Some(p) = pair { if p.truth.is_none() { want = if is_own { "wait" } else { "old" }; break } else if p.truth != Some(*x) { want = "old"; break } }
                    if sure && archive.contains(x) && !is_own { want = "old"; break }
                    if is_own { break }
                }
                let t = self.t.take().unwrap();
                let (t, got) = t.conflict(&committee(1), &ours.sources[h as usize - 1], src, heads, &kept, now()).unwrap();
                self.t = Some(t);
                let good = match (want, &got) {
                    ("new", Conflict::Stopped) => true,
                    ("old", Conflict::Old) => true,
                    ("old", Conflict::OwnHistory) => self.unknown_reg(),
                    ("wait", Conflict::OwnHistory) => true,
                    (_, Conflict::Headers) => mode != 0 && !fresh,
                    _ => false,
                };
                if !good { self.fail("conflict", format!("{e:?}: want {want}, got {got:?}")) }
            }
            Ev::OldHeight(h, b) => {
                let Some(q) = self.target.last().copied() else { return };
                let a = w.line_of(&q.1);
                let (ours, theirs) = (&w.lines[a], &w.lines[b]);
                if self.halted() || !open.is_empty() || h > q.0 * GAP || ours.ids[h as usize] == theirs.ids[h as usize] { return }
                if self.block(a, h) != Admission::Yes { return }
                let down: Vec<Header> = (1..h).rev().map(|i| theirs.headers[i as usize - 1].clone()).collect();
                let kept = |i: u64, x: &Hash| (i <= q.0 * GAP && ours.ids[i as usize] == *x).then_some(Kept::Own);
                let closed = self.closed();
                let hit = (1..=h).rev().map(|i| theirs.ids[i as usize]).find(|x| closed.iter().any(|p| [p.first, p.second].contains(x) && p.truth != Some(*x)));
                let (t, got) = self.t.take().unwrap().conflict(&committee(1), &ours.sources[h as usize - 1], &theirs.sources[h as usize - 1], &down, &kept, now()).unwrap();
                self.t = Some(t);
                let good = match &got { Conflict::Stopped => true, Conflict::Old | Conflict::OwnHistory => hit.is_some(), _ => false };
                if !good { self.fail("conflict-old", format!("{e:?}: {got:?}")) }
            }
            Ev::Ka(h, a, mode) => {
                let ka = label("KA");
                let (ours, theirs) = (&w.ka[a], &w.ka[1 - a]);
                if self.halted() || !open.is_empty() || h > KA_TOP || h < 3 { return }
                if (1..=h).any(|i| self.t().admits(&ka, i, &ours.ids[i as usize]) != Admission::Yes) { return }
                let down: Vec<Header> = (1..h).rev().map(|i| theirs.headers[i as usize - 1].clone()).collect();
                let heads: &[Header] = if mode == 0 { &down } else { &[] };
                let kept = |i: u64, x: &Hash| (i <= h && ours.ids[i as usize] == *x).then_some(Kept::Own);
                let old = self.closed().iter().any(|p| (1..=h).any(|i| [p.first, p.second].contains(&theirs.ids[i as usize]) && theirs.ids[i as usize] != ours.ids[i as usize]));
                let t = self.t.take().unwrap();
                let (t, got) = t.conflict(&committee(30), &ours.sources[h as usize - 1], &theirs.sources[h as usize - 1], heads, &kept, now()).unwrap();
                self.t = Some(t);
                let good = match &got { Conflict::Stopped => !old, Conflict::Old => old, Conflict::Headers => mode != 0, _ => false };
                if !good { self.fail("conflict-ka", format!("{e:?}: old {old}, got {got:?}")) }
            }
            Ev::Accept { line, n, choice, saved } => {
                if self.halted() || n > self.top { return }
                let c = &w.lines[line];
                let id = w.pid(line, n);
                let point = (n > 0).then(|| Box::new(c.points[n as usize - 1].clone()));
                let since = START + n * GAP * 1000;
                let choices = match choice { 0 => vec![], 1 => self.choices(line), _ => self.choices((line + 1) % 3) };
                let rec = w.recorded(n, self.ka_stands);
                // --- expected, by A07
                let has = |p: &Pair| choices.iter().any(|(_, x)| [p.first, p.second].contains(x));
                let closes = open.iter().all(|p| has(p) || match &p.place {
                    PairPlace::Point(a) => n >= a.number.get(),
                    PairPlace::Height(a) if a.committee == reg => n * GAP >= a.height.get(),
                    PairPlace::Height(a) => rec >= a.height.get(),
                });
                let won = id == own;
                let lost = |k: u64| !won && open.iter().any(|p| match &p.place {
                    PairPlace::Point(a) => k >= a.number.get(),
                    PairPlace::Height(a) => a.committee == reg && k * GAP >= a.height.get(),
                });
                let p = (num > 0 && !lost(num)).then_some((num, own));
                let q: Vec<_> = self.target.iter().copied().filter(|q| !lost(q.0)).collect();
                let (ol, tq) = (w.line_of(&own), self.target.clone());
                let history = |k: u64| match tq.iter().find(|q| k <= q.0) { Some(q) => w.pid(w.line_of(&q.1), k), _ => w.pid(ol, k) };
                let give = |k: u64| saved.then(|| history(k));
                let mut target = self.target.clone();
                let want = if !closes { Accepted::Not(NotAccepted::Open) } else {
                    let last = p.or(q.last().copied());
                    match last {
                        Some((k, _)) if n < k && !saved => Accepted::Not(NotAccepted::NoOwn { number: n }),
                        Some((k, x)) if n <= k => {
                            let mine = if n == k { x } else { history(n) };
                            if mine != id { target = q.clone(); Accepted::Stopped }
                            else if p.is_some() { target = q.clone(); if target.is_empty() { Accepted::Checked } else { Accepted::Unchecked } }
                            else { target = q.iter().copied().filter(|q| q.0 < n).collect();
                                // the lower of these is compared at once when it is the neighbour
                                match target.last().copied() {
                                    None => Accepted::Checked,
                                    Some((k, x)) if k + 1 == n => { target.pop(); if w.pid(line, k) != x { Accepted::Stopped } else if target.is_empty() { Accepted::Checked } else { Accepted::Unchecked } }
                                    Some(_) => Accepted::Unchecked,
                                } }
                        }
                        _ => {
                            target = q.iter().copied().chain(p).collect();
                            match target.last().copied() {
                                None => Accepted::Checked,
                                Some((k, x)) if k + 1 == n => { target.pop(); if w.pid(line, k) != x { Accepted::Stopped } else if target.is_empty() { Accepted::Checked } else { Accepted::Unchecked } }
                                Some(_) => Accepted::Unchecked,
                            }
                        }
                    }
                };
                // --- call
                let recorded = |_: &Label, number: u64| Some(w.recorded(number, self.ka_stands));
                let closing = Closing { recorded: &recorded, choices: &choices };
                let t = self.t.take().unwrap();
                match t.accept(External { point, since }, &give, closing) {
                    Ok((t, got)) => {
                        self.t = Some(t);
                        if got != want { self.fail("accept", format!("{e:?}: want {want:?}, got {got:?}")) }
                        if let Accepted::Not(_) = got {
                            if *self.t().probe().0 != before { self.fail("accept-not-changed", format!("{e:?}")) }
                        } else {
                            self.target = target;
                            if !matches!(got, Accepted::Stopped) {
                                // A07: the last choice holds for every dispute of a place that no point reached.
                                let (on, oh, _) = self.own();
                                let named: Vec<Pair> = open.iter().cloned().chain(before.closed.as_slice().iter().map(|p| Pair::clone(p))).collect();
                                for p in self.closed() {
                                    // An open KA dispute whose height the registry named up to the own point gets no truth from a choice.
                                    if let PairPlace::Height(a) = &p.place && a.committee != reg && w.recorded(on, self.ka_stands) >= a.height.get() && p.truth.is_some()
                                        && open.iter().any(|q| q.place == p.place && (q.first, q.second) == (p.first, p.second)) { self.fail("ka-choice-over-named", format!("{e:?}")) }
                                    let free = match &p.place { PairPlace::Point(a) => a.number.get() > on, PairPlace::Height(a) if a.committee == reg => a.height.get() > oh, PairPlace::Height(a) => w.recorded(on, self.ka_stands) < a.height.get() };
                                    let want = choices.iter().map(|c| c.1).find(|x| named.iter().any(|q| q.place == p.place && [q.first, q.second].contains(x)));
                                    if free && want.is_some() && p.truth != want { self.fail("choice-not-last", format!("{e:?}: {:?}", p.place)) }
                                }
                            }
                            let (nn, _, new) = self.own();
                            let _ = nn;
                            if matches!(got, Accepted::Stopped) { self.replaced.clear() } else {
                                self.replaced.retain(|x| !lost(x.0));
                                if p.is_none() && q.last().is_some_and(|q| n <= q.0) { self.replaced.retain(|x| x.0 < n) }
                                if let (Some(p), true) = (p, new != own) { self.replaced.push(p) }
                            }
                            // compared with the neighbour at once
                            if let Some(p) = p { if n == p.0 + 1 && !matches!(got, Accepted::Stopped) { self.replaced.retain(|x| *x != p) } }
                            if matches!(got, Accepted::Stopped) || (new != own && (p.is_none() || w.pid(line, num) != own)) { self.ka_settled.clear() }
                            if new != own && p.is_none() {
                                let keep = &c.ids;
                                for x in &w.lines[ol].ids[..=height as usize] { if !keep.contains(x) { self.archive.insert(*x); } }
                                self.archive.retain(|x| !c.ids[..=(n * GAP) as usize].contains(x));
                            }
                        }
                    }
                    Err(x) => { self.fail("accept-error", format!("{e:?}: {x:?}")); self.reopen() }
                }
            }
            Ev::Link(good) => {
                if self.halted() { return }
                let Some(k) = self.t().wanted() else { return };
                if k == 0 { self.fail("wanted-zero", "wanted point 0".into()); return }
                let l = w.line_of(&own);
                if !good {
                    let Some(o) = (0..3).find(|o| w.pid(*o, k) != w.pid(l, k)) else { return };
                    let (t, got) = self.t.take().unwrap().link(&w.lines[o].bytes[k as usize - 1]).unwrap();
                    self.t = Some(t);
                    if got != Linked::Bad || *self.t().probe().0 != before || self.t().wanted() != Some(k) { self.fail("bad-link", format!("{got:?}")) }
                } else {
                    let (t, got) = self.t.take().unwrap().link(&w.lines[l].bytes[k as usize - 1]).unwrap();
                    self.t = Some(t);
                    let want = match self.target.last().copied() {
                        Some((q, _)) if k > q + 1 => Linked::More,
                        Some((q, x)) if k == q + 1 => { self.target.pop(); self.replaced.retain(|r| *r != (q, x)); if w.pid(l, q) != x { Linked::Stopped } else if self.target.is_empty() { Linked::Checked } else { Linked::More } }
                        Some(_) => { self.fail("link-below-target", format!("{k}")); Linked::More }
                        None => Linked::Checked,
                    };
                    if want == Linked::Stopped { self.replaced.clear(); self.ka_settled.clear() }
                    if got != want { self.fail("link", format!("point {k}: want {want:?}, got {got:?}")) }
                }
            }
            Ev::Settle(good) => {
                if self.halted() || !open.is_empty() { return }
                let l = w.line_of(&own);
                let hs: Vec<u64> = self.closed().iter().filter_map(|p| match &p.place {
                    PairPlace::Height(a) if a.committee == reg && a.height.get() <= height && (p.truth.is_none() || !good) => Some(a.height.get()), _ => None }).collect();
                let Some(h) = hs.first().copied() else { return };
                let src = if good { l } else { match (0..3).find(|o| w.pid(*o, num) != own) { Some(o) => o, None => return } };
                let heads: Vec<Header> = (h..=height).rev().map(|i| w.lines[src].headers[i as usize - 1].clone()).collect();
                let (t, ok) = self.t.take().unwrap().settle(&reg, n(h), None, &heads).unwrap();
                self.t = Some(t);
                if ok != good { self.fail("settle", format!("height {h}, good {good}, got {ok}")) }
            }
            Ev::SettleKa => {
                if self.halted() || !open.is_empty() { return }
                let rec = w.recorded(num, self.ka_stands);
                let c = &w.ka[ka_of(w.line_of(&own))];
                let ka = label("KA");
                let hs: Vec<u64> = self.closed().iter().filter_map(|p| match &p.place { PairPlace::Height(a) if a.committee == ka && a.height.get() <= rec => Some(a.height.get()), _ => None }).collect();
                if hs.is_empty() { return }
                for h in hs {
                    let heads: Vec<Header> = (h..=rec).rev().map(|i| c.headers[i as usize - 1].clone()).collect();
                    let (t, ok) = self.t.take().unwrap().settle(&ka, n(h), Some(c.ids[rec as usize]), &heads).unwrap();
                    self.t = Some(t);
                    if ok { self.ka_settled.insert(h); } else { self.fail("settle-ka", format!("height {h}")) }
                }
            }
        }
        if *self.t().probe().0 == before && !matches!(e, Ev::Restart | Ev::Link(_) | Ev::Height(..) | Ev::Ka(..)) { did = false }
        self.applied += 1;
        let _ = did;
        self.check(&format!("{e:?}"));
    }

    fn answers(&self) -> Vec<Admission> {
        let (reg, ka) = (label("REG"), label("KA"));
        let t = self.t();
        let mut out = vec![];
        for c in &self.w.lines { for p in &c.points { out.push(t.admits_point(p)) } }
        for (name, chains) in [(&reg, &self.w.lines), (&ka, &self.w.ka)] {
            for c in chains { for (h, x) in c.ids.iter().enumerate().skip(1) { out.push(t.admits(name, h as u64, x)) } }
        }
        out
    }

    /// Truths that contradict the own chain, at or below the own point.
    fn false_truth(&self) -> Option<String> {
        let (num, height, own) = self.own();
        let c = &self.w.lines[self.w.line_of(&own)];
        self.closed().iter().find_map(|p| {
            let right = match &p.place {
                PairPlace::Point(a) if a.number.get() <= num => c.ids[(a.number.get() * GAP) as usize],
                PairPlace::Height(a) if a.committee == label("REG") && a.height.get() <= height => c.ids[a.height.get() as usize],
                _ => return None,
            };
            let below = match (&p.place, self.target.last()) { (PairPlace::Point(a), Some(q)) => a.number.get() <= q.0, (PairPlace::Height(a), Some(q)) => a.height.get() <= q.0 * GAP, _ => false };
            (!below && p.truth.is_some() && p.truth != Some(right)).then(|| match &p.place { PairPlace::Point(a) => format!("point {}", a.number.get()), PairPlace::Height(a) => format!("height {}", a.height.get()) })
        })
    }

    fn check(&mut self, e: &str) {
        let reg = label("REG");
        // R-10: a restart changes no answer.
        let other = self.fork();
        if other.answers() != self.answers() || other.own() != self.own() || *other.t().probe().0 != *self.t().probe().0 { self.fail("restart-answers", e.into()) }
        if !self.halted() && self.open().is_empty() && other.t().wanted().is_none() != self.t().wanted().is_none() { let t = format!("{e}: {:?} then {:?}", self.t().wanted(), other.t().wanted()); self.fail("restart-wanted", t) }
        if self.t().probe().0.link.as_slice().iter().map(|l| (l.number.get(), l.block)).collect::<Vec<_>>() != self.target { let t = e.to_string(); self.fail("target", t) }
        if self.halted() { return }
        let open = self.open();
        for p in &open {
            if let PairPlace::Height(a) = &p.place { for x in [p.first, p.second] { if self.t().admits(&a.committee, a.height.get(), &x) == Admission::Yes { self.fail("open-admitted", e.into()) } } }
            if let PairPlace::Point(a) = &p.place { for x in [p.first, p.second] { if self.t().admits(&reg, a.number.get() * GAP, &x) == Admission::Yes { self.fail("open-admitted", e.into()) } }
                for c in &self.w.lines { if self.t().admits_point(&c.points[a.number.get() as usize - 1]) == Admission::Yes { self.fail("open-point-admitted", e.into()) } } }
        }
        if !open.is_empty() { if matches!(self.t().basis(Some(now())), Basis::Lack(Lack::Dispute)) { return } self.fail("open-basis", e.into()); return }
        let own_ka = ka_of(self.w.line_of(&self.own().2));
        if let Some(h) = self.closed().iter().find_map(|p| match &p.place { PairPlace::Height(a) if a.committee != reg && self.ka_settled.contains(&a.height.get()) && p.truth.is_some_and(|x| x != self.w.ka[own_ka].ids[a.height.get() as usize]) => Some(a.height.get()), _ => None }) { self.fail("ka-truth-replaced", format!("{e}: KA height {h}")) }
        let (num, ..) = self.own();
        if self.closed().iter().any(|p| p.truth.is_none() && matches!(&p.place, PairPlace::Point(a) if a.number.get() <= num)) && self.t().wanted().is_none() { self.fail("walk-missing", e.into()) }
        if self.target.is_empty() {
            let (_, _, own) = self.own();
            let c = &self.w.lines[self.w.line_of(&own)];
            if let Some(x) = self.replaced.iter().find(|x| c.ids[(x.0 * GAP) as usize] != x.1) { let t = format!("{e}: own point {} was replaced by another line without a stop", x.0); self.fail("missed-split", t) }
            self.replaced.clear();
        }
        if let Some(text) = self.false_truth() {
            let kind = if !self.target.is_empty() { "false-truth-unchecked" } else if self.t().wanted().is_some() { "false-truth-walking" } else { "false-truth" };
            self.fail(kind, format!("{e}: {text}"));
        }
    }

    /// The operator decides that line `l` is right and does all that A07 asks.
    fn finish(&mut self, l: usize) {
        let w = self.w;
        let reg = label("REG");
        let top = self.top;
        let mut stops = 0;
        for round in 0.. {
            if round > 8 { self.fail("stuck", format!("line {l}: {stops} stops")); return }
            if self.halted() { let k = self.open().len(); self.apply(Ev::Resume); if self.halted() { if k < 16 { self.fail("stuck", "resume".into()) } return } }
            self.apply(Ev::Accept { line: l, n: top, choice: 1, saved: true });
            if self.halted() { stops += 1; continue }
            if !self.open().is_empty() {
                // Neither side of a height above the last point is on this line: A07 gives no way, by text.
                let third = self.open().iter().any(|p| matches!(&p.place, PairPlace::Height(a) if a.committee == reg && a.height.get() > top * GAP && ![p.first, p.second].contains(&w.lines[l].ids[a.height.get() as usize])));
                let third = third || self.open().iter().any(|p| matches!(&p.place, PairPlace::Height(a) if a.committee != reg && ![p.first, p.second].contains(&w.ka[ka_of(l)].ids[a.height.get() as usize])));
                if !third { self.fail("stuck", format!("line {l}: dispute stays open")) }
                return;
            }
            let mut steps = 0;
            while self.t().wanted().is_some() && !self.halted() {
                self.apply(Ev::Link(true));
                steps += 1;
                if steps > 20 { self.fail("stuck", format!("line {l}: the walk does not end")); return }
            }
            if self.halted() { stops += 1; continue }
            break;
        }
        if self.own().2 != w.pid(l, top) { self.fail("stuck", format!("line {l}: own point is another")); return }
        if stops > 3 { self.fail("many-stops", format!("line {l}: {stops}")) }
        // Before any settle no wrong block may be let in below the own point.
        for _ in 0..40 { let before = self.t().probe().0.clone(); self.apply(Ev::Settle(true)); if *self.t().probe().0 == before { break } }
        self.apply(Ev::SettleKa);
        // Choices again, for heights that no point reaches.
        self.apply(Ev::Accept { line: l, n: top, choice: 1, saved: true });
        if !matches!(self.t().basis(Some(now())), Basis::Enough { .. }) { self.fail("end-basis", format!("{:?}", self.t().basis(Some(now())))) }
        let closed = self.closed();
        for h in 1..=top * GAP + 2 {
            let got = self.block(l, h);
            let third = closed.iter().any(|p| matches!(&p.place, PairPlace::Height(a) if a.committee == reg && a.height.get() <= h && a.height.get() > top * GAP && !closed.iter().any(|q| q.place == p.place && [q.first, q.second].contains(&w.lines[l].ids[a.height.get() as usize]))));
            if got != Admission::Yes && !third {
                self.fail(if h <= top * GAP { "end-own-refused" } else { "end-own-refused-above" }, format!("line {l} height {h}: {got:?}"));
                break;
            }
        }
        for p in &closed {
            let (name, h, right) = match &p.place {
                PairPlace::Point(a) => (reg.clone(), a.number.get() * GAP, w.pid(l, a.number.get())),
                PairPlace::Height(a) if a.committee == reg => (reg.clone(), a.height.get(), w.lines[l].ids[a.height.get() as usize]),
                PairPlace::Height(a) => (a.committee.clone(), a.height.get(), w.ka[ka_of(l)].ids[a.height.get() as usize]),
            };
            let is_ka = name != reg;
            for x in [p.first, p.second] {
                let got = self.t().admits(&name, h, &x);
                let third = !is_ka && h > top * GAP && !closed.iter().any(|q| q.place == p.place && [q.first, q.second].contains(&right));
                if x != right && got == Admission::Yes && !third { self.fail(if is_ka { "end-wrong-admitted-ka" } else if h > top * GAP { "end-wrong-admitted-above" } else { "end-wrong-admitted" }, format!("line {l} height {h}")) }
                if is_ka && x == right && got != Admission::Yes { self.fail("end-own-refused-ka", format!("line {l} height {h}: {got:?}")) }
            }
        }
        // A fresh fork on the own top must stop, every lost line must not.
        let h = top * GAP + 1;
        if self.block(l, h) == Admission::Yes {
            for b in 0..3 { let mut s = self.twin(); s.apply(Ev::Height(h, l, b, 0)); self.applied += s.applied; self.bad.append(&mut s.bad) }
        }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ (z >> 31) }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
}
fn event(r: &mut Rng, top: u64) -> Ev {
    let l = |r: &mut Rng| r.below(3) as usize;
    match r.below(22) {
        20 => Ev::OldHeight(8 + r.below(top * GAP - 7), l(r)),
        21 => { let h = top * GAP + 1 + r.below(2); Ev::Height(h, l(r), l(r), 0) }
        0..=2 => Ev::Advance(l(r)),
        3..=4 => Ev::Sources(3 + r.below(top.max(3) - 2), l(r), l(r)),
        5..=6 => Ev::Height(8 + r.below(top * GAP + 2 - 7), l(r), l(r), r.below(4) as u8),
        7 => Ev::Ka(3 + r.below(4), r.below(2) as usize, r.below(2) as u8),
        8..=10 => Ev::Resume,
        11..=14 => Ev::Accept { line: l(r), n: r.below(top + 1), choice: r.below(3) as u8, saved: r.below(4) != 0 },
        15..=16 => Ev::Link(r.below(6) != 0),
        17 => Ev::Settle(r.below(4) != 0),
        18 => Ev::SettleKa,
        _ => Ev::Restart,
    }
}

#[derive(Clone, Debug)]
struct Case { top: u64, ka: bool, events: Vec<Ev>, end: usize }
fn run(w: &World, c: &Case) -> (Vec<(&'static str, String)>, u64) {
    let mut s = Sim::new(w, c.top, c.ka);
    for e in &c.events { s.apply(*e) }
    let mut f = s.fork();
    f.finish(c.end);
    s.bad.append(&mut f.bad);
    (s.bad, s.applied + f.applied)
}
fn shrink(w: &World, mut c: Case, kind: &str) -> Case {
    loop {
        let mut shorter = None;
        for i in 0..c.events.len() {
            let mut d = c.clone();
            d.events.remove(i);
            if run(w, &d).0.iter().any(|b| b.0 == kind) { shorter = Some(d); break }
        }
        match shorter { Some(d) => c = d, None => return c }
    }
}

#[test]
#[ignore]
fn fuzz_random() {
    let seconds: u64 = std::env::var("FUZZ_SECONDS").map_or(20, |s| s.parse().unwrap());
    let w = world();
    let found: Mutex<HashMap<&'static str, (u64, Case, String)>> = Mutex::default();
    let total = Mutex::new((0u64, 0u64));
    let start = std::time::Instant::now();
    std::thread::scope(|scope| {
        for thread in 0..2u64 {
            let (w, found, total) = (&w, &found, &total);
            scope.spawn(move || {
                let mut r = Rng(0x9_A07_0009 + thread * 9_000_011 + std::env::var("FUZZ_SEED").map_or(0, |s| s.parse::<u64>().unwrap()));
                let (mut runs, mut events) = (0u64, 0u64);
                while start.elapsed().as_secs() < seconds {
                    let top = [7, 5, 4][r.below(3) as usize];
                    let len = 3 + r.below(16);
                    let c = Case { top, ka: r.below(2) == 0, events: (0..len).map(|_| event(&mut r, top)).collect(), end: r.below(3) as usize };
                    let (bad, n) = run(w, &c);
                    runs += 1; events += n;
                    let mut seen = HashSet::new();
                    for (kind, _) in bad {
                        if !seen.insert(kind) { continue }
                        let known = { let mut f = found.lock().unwrap(); f.get_mut(kind).map(|k| { k.0 += 1; (k.0, k.1.events.len()) }) };
                        // Shrink the first few of each kind, keep the shortest.
                        if known.is_none_or(|k| k.0 < 6) && start.elapsed().as_secs() < seconds {
                            let s = shrink(w, c.clone(), kind);
                            let text = run(w, &s).0.into_iter().find(|b| b.0 == kind).unwrap().1;
                            let mut f = found.lock().unwrap();
                            let k = f.entry(kind).or_insert((1, s.clone(), text.clone()));
                            if s.events.len() < k.1.events.len() { k.1 = s; k.2 = text }
                        }
                    }
                }
                let mut t = total.lock().unwrap();
                t.0 += runs; t.1 += events;
            });
        }
    });
    let sum = *total.lock().unwrap();
    eprintln!("FUZZ sequences {} events {} seconds {}", sum.0, sum.1, start.elapsed().as_secs());
    for (kind, (count, c, text)) in found.lock().unwrap().iter() { eprintln!("FUZZ [{kind}] x{count} {c:?} => {text}") }
}

fn small_world() -> World {
    let top = LAST * GAP + 2;
    let (da, a) = chain(true, top, None, 1);
    let (_, b) = chain(true, top, Some((&da, 8)), 2); // points 3.. differ
    let (_, c) = chain(true, top, Some((&da, 11)), 3); // points 4.. differ
    let (ka, k0) = chain(false, KA_TOP, None, 1);
    let (_, k1) = chain(false, KA_TOP, Some((&ka, 3)), 2);
    World { lines: vec![a, b, c], ka: vec![k0, k1], net: network() }
}

fn alphabet() -> Vec<Ev> {
    let mut all = vec![Ev::Resume, Ev::Link(true), Ev::Settle(true), Ev::SettleKa, Ev::Restart, Ev::Ka(4, 0, 0), Ev::Ka(4, 1, 0)];
    for l in 0..3 { all.push(Ev::Advance(l)) }
    for (n, a, b) in [(3, 0, 1), (4, 0, 1), (4, 0, 2), (4, 1, 2)] { all.push(Ev::Sources(n, a, b)) }
    for (h, a, b) in [(10, 0, 1), (11, 2, 0), (13, 0, 1), (13, 1, 2), (13, 2, 0), (13, 0, 0), (13, 1, 1), (10, 1, 1)] { all.push(Ev::Height(h, a, b, 0)) }
    for (h, b) in [(8, 1), (9, 0), (11, 2), (12, 1)] { all.push(Ev::OldHeight(h, b)) }
    for choice in [0, 1, 2] {
        for (line, n) in [(0, 1), (0, 3), (1, 3), (0, 4), (1, 4), (2, 4)] { all.push(Ev::Accept { line, n, choice, saved: true }) }
    }
    all
}

/// Every sequence of the alphabet up to the depth that fits the time. Equal states are joined.
#[test]
#[ignore]
fn fuzz_exhaustive() {
    use std::hash::{DefaultHasher, Hash as _, Hasher};
    let seconds: u64 = std::env::var("BFS_SECONDS").map_or(20, |s| s.parse().unwrap());
    let w = small_world();
    let all = alphabet();
    let key = |s: &Sim<'_>| {
        let mut h = DefaultHasher::new();
        let (state, next) = s.t().probe();
        write(&format::trust::TrustFrame { number: n(1), data: format::trust::TrustData::State(Box::new(state.clone())), hash: [0; 32] }).hash(&mut h);
        (next, &s.target, &s.archive, &s.replaced, &s.ka_settled).hash(&mut h);
        h.finish()
    };
    let start = std::time::Instant::now();
    for stands in [false, true] {
        let seen: Mutex<HashSet<u64>> = Mutex::default();
        let found: Mutex<BTreeMap<&'static str, (u64, Vec<Ev>, String)>> = Mutex::default();
        let mut level: Vec<Vec<Ev>> = vec![vec![]];
        let (mut events, mut depth) = (0u64, 0);
        let limit = if stands { seconds } else { seconds / 2 };
        while !level.is_empty() {
            let at = std::sync::atomic::AtomicUsize::new(0);
            let (next_level, sum) = (Mutex::new(vec![]), Mutex::new(0u64));
            std::thread::scope(|scope| for _ in 0..2 { scope.spawn(|| {
                let (mut mine, mut count) = (vec![], 0);
                loop {
                    let i = at.fetch_add(1, Ordering::Relaxed);
                    if i >= level.len() || start.elapsed().as_secs() >= limit { break }
                    let mut base = Sim::new(&w, 4, stands);
                    for e in &level[i] { base.apply(*e) }
                    let note = |bad: Vec<(&'static str, String)>, path: &Vec<Ev>, end: &str| {
                        let mut once = HashSet::new();
                        for (kind, text) in bad { if once.insert(kind) { found.lock().unwrap().entry(kind).or_insert((0, path.clone(), format!("{end}{text}"))).0 += 1 } }
                    };
                    for l in 0..3 { let mut f = base.fork(); f.finish(l); count += f.applied; note(f.bad, &level[i], &format!("finish line {l}: ")) }
                    for e in &all {
                        // `next` lives in memory only: run the path again instead of a copy of the disk.
                        let mut s = base.twin();
                        let before = s.applied;
                        s.apply(*e);
                        if s.applied == before { continue }
                        count += 1;
                        let mut path = level[i].clone();
                        path.push(*e);
                        note(std::mem::take(&mut s.bad), &path, "");
                        if seen.lock().unwrap().insert(key(&s)) { mine.push(path) }
                    }
                }
                next_level.lock().unwrap().append(&mut mine);
                *sum.lock().unwrap() += count;
            }); });
            events += sum.into_inner().unwrap();
            let done = start.elapsed().as_secs() < limit;
            eprintln!("FUZZ bfs KA stands {stands}: depth {depth} {} states {}, events {events}", if done { "complete" } else { "PARTIAL" }, level.len());
            if !done { break }
            level = next_level.into_inner().unwrap();
            depth += 1;
        }
        for (kind, (count, path, text)) in found.lock().unwrap().iter() { eprintln!("FUZZ bfs [{kind}] x{count} {path:?} => {text}") }
    }
}
