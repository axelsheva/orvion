//! Опыт orvion-x09.82 с журналом узла на настоящем диске. Команды — в `main`.
//!
//! Программа пишет группы записей с номерами подряд. Строку «answer» она печатает только после `commit`
//! и ждёт в ответ строку: так тот, кто хранит ответы, подтверждает, что ответ у него записан.

mod block;
mod disk;

use disk::Faulty;
use format::node::{Boundary, NodeData, Snapshot};
use format::record::Version;
use format::{Num, hash, read};
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, fs, process};
use store::{Dir, Error, Journal};

const NUMBER: [u8; 32] = [7; 32];
const BLOCK: usize = 4_096;
/// Виды записей опыта.
const PLAIN: u8 = 1;
const OPENING: u8 = 2;
const SNAPSHOT: u8 = 3;
/// Записей в малой группе команды `node`: вместе около 36 КиБ.
const SMALL: u64 = 300;

type Res<T> = Result<T, Fail>;
type Node = Journal<NodeData, Faulty>;

/// Причина остановки словами. Ошибки `store` видны по имени: Lost, Disk или Refused.
struct Fail(String);

impl<E: Debug> From<E> for Fail {
    fn from(error: E) -> Self {
        Self(format!("{error:?}"))
    }
}

/// Запись с номером. В `root` стоят вид и номер запуска: он отличает новую запись от забытой с тем же номером.
fn record(kind: u8, id: u64, life: u64, digest: [u8; 32]) -> NodeData {
    let mut root = [kind; 32];
    root[1..9].copy_from_slice(&life.to_be_bytes());
    NodeData::Snapshot(Snapshot {
        version: Version,
        height: Num::new(id).expect("номер"),
        snapshot: digest,
        root,
    })
}

fn plain(id: u64, life: u64) -> NodeData {
    record(PLAIN, id, life, hash(0, &id.to_be_bytes()))
}

fn snapshot_bytes(id: u64) -> Vec<u8> {
    id.to_be_bytes().repeat(20_000)
}

/// Сколько записей в группе, которая начинается с номера `from`: от одного блока до мегабайта.
fn size(from: u64, life: u64) -> u64 {
    let digest = hash(1, &[from, life].map(u64::to_be_bytes).concat());
    [1, 40, 3, 2_000, 8_000][usize::from(digest[0]) % 5]
}

/// Что показал журнал.
#[derive(Default)]
struct Seen {
    /// Номер записи и запуск.
    ids: BTreeMap<u64, u64>,
    /// Первая запись каждой части.
    parts: BTreeMap<u64, u64>,
    snapshot: Option<u64>,
    wrong: Option<String>,
}

impl Seen {
    fn add(&mut self, part: u64, data: NodeData) {
        let NodeData::Snapshot(data) = data else {
            self.wrong = Some("чужая запись".into());
            return;
        };
        let (id, kind) = (data.height.get(), data.root[0]);
        let life = u64::from_be_bytes(data.root[1..9].try_into().expect("восемь байт"));
        self.parts.entry(part).or_insert(id);
        let digest = match kind {
            // Первая группа новой части носит номер следующей записи и в счёт не идёт.
            OPENING => return,
            SNAPSHOT => {
                self.snapshot = Some(id);
                hash(0x23, &snapshot_bytes(id))
            }
            _ => hash(0, &id.to_be_bytes()),
        };
        let next = self.ids.last_key_value().map_or(id, |(last, _)| last + 1);
        if id != next || digest != data.snapshot {
            self.wrong = Some(format!("после {} стоит {id}", next - 1));
        }
        self.ids.insert(id, life);
    }

    fn last(&self) -> u64 {
        self.ids.last_key_value().map_or(0, |(id, _)| *id)
    }

    fn first(&self) -> u64 {
        self.ids.first_key_value().map_or(1, |(id, _)| *id)
    }
}

fn open(path: &Path) -> Result<(Node, Seen), Error> {
    let mut seen = Seen::default();
    let dir = Faulty::new(Dir::open(path)?, path);
    let journal = Journal::open(dir, Some(NUMBER), |part, data| seen.add(part, data))?;
    if let Some(id) = seen.snapshot
        && journal.snapshot(id)? != snapshot_bytes(id)
    {
        seen.wrong = Some(format!("снимок {id} не тот"));
    }
    Ok((journal, seen))
}

/// Напечатать строку и дождаться подтверждения. Без проверяющего (QUIET=1) не ждать.
fn say(line: &str) -> Res<()> {
    println!("{line}");
    io::stdout().flush()?;
    if env::var_os("QUIET").is_none() && io::stdin().lock().read_line(&mut String::new())? == 0 {
        return Err("проверяющий ушёл".into());
    }
    Ok(())
}

/// Писать группы, пока их меньше `count`. Каталог создают, если его нет.
fn write(path: &Path, life: u64, count: u64) -> Res<()> {
    let (mut journal, mut seen) = if path.exists() {
        open(path)?
    } else {
        let dir = Faulty::new(Dir::create(path)?, path);
        (Journal::create(dir, NUMBER)?, Seen::default())
    };
    say(&format!("open {} {}", seen.first(), seen.last()))?;
    for _ in 0..count {
        let from = seen.last() + 1;
        let to = from + size(from, life) - 1;
        let before = journal.part();
        let group = (from..=to).map(|id| plain(id, life)).collect();
        journal = journal.commit(group, || vec![record(OPENING, from, life, [0; 32])])?;
        say(&format!("answer {from} {to} {life}"))?;
        seen.ids.extend((from..=to).map(|id| (id, life)));
        let part = journal.part();
        seen.parts.entry(part).or_insert(from);
        if part != before {
            println!("part {part}");
        }
        // Снимок и удаление: остаются две последние части.
        if part != before && part >= 3 {
            let id = to + 1;
            let bytes = snapshot_bytes(id);
            journal = journal.save_snapshot(id, &bytes)?;
            let mark = record(SNAPSHOT, id, life, hash(0x23, &bytes));
            journal = journal.commit(vec![mark], Vec::new)?;
            say(&format!("answer {id} {id} {life}"))?;
            seen.ids.insert(id, life);
            let keep = journal.part() - 1;
            say(&format!("drop {}", seen.parts[&keep]))?;
            journal = journal.drop_before(keep)?.keep_snapshot(id)?;
        }
    }
    println!("done {}", seen.last());
    Ok(())
}

/// Сверить журнал с ответами: строки «answer от до запуск» и «drop первая».
fn check(path: &Path, answers: &Path) -> Res<()> {
    let mut answered = BTreeMap::new();
    let mut kept = 1;
    for line in fs::read_to_string(answers)?.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        match words[..] {
            ["answer", from, to, life] => {
                let life: u64 = life.parse()?;
                answered.extend((from.parse::<u64>()?..=to.parse()?).map(|id| (id, life)));
            }
            ["drop", first] => kept = first.parse()?,
            _ => {}
        }
    }
    let (_, seen) = open(path)?;
    if let Some(wrong) = seen.wrong {
        return Err(wrong.into());
    }
    if seen.first() > kept {
        return Err(format!("нет начала: видно с {}, обещано с {kept}", seen.first()).into());
    }
    let last = answered.last_key_value().map_or(0, |(id, _)| *id);
    if seen.last() < last {
        return Err(format!("ОТВЕТ ПОТЕРЯН: видно до {}, обещано до {last}", seen.last()).into());
    }
    let mut extra = Vec::new();
    for (id, life) in &seen.ids {
        match answered.get(id) {
            Some(want) if want == life => {}
            Some(want) => return Err(format!("запись {id} из запуска {life}, не {want}").into()),
            None => extra.push(*life),
        }
    }
    // Сверх ответов бывает одна целая группа одного запуска. Группа снимка — одна запись.
    if let Some(life) = extra.first() {
        let count = extra.len() as u64;
        let whole = count == 1 || count == size(last + 1, *life);
        if !whole || extra.iter().any(|other| other != life) {
            return Err(format!("лишних записей {count}").into());
        }
        // Журнал их принял, значит на них ответят после запуска.
        println!("answer {} {} {life}", last + 1, seen.last());
    }
    println!(
        "ok first={} last={} extra={}",
        seen.first(),
        seen.last(),
        extra.len()
    );
    Ok(())
}

/// Застала ли остановка незаконченную запись. Файлы только читает.
fn peek(path: &Path) -> Res<()> {
    let copy = |name: &str| {
        let bytes = fs::read(path.join(name)).ok()?;
        let boundary: Boundary = read(&bytes).ok()?;
        (boundary.hash == boundary.expected_hash()).then_some(boundary)
    };
    let (a, b) = (copy("boundary-a"), copy("boundary-b"));
    let mut found = Vec::new();
    let mut spare = "?";
    if a != b {
        found.push("copies");
    }
    if let Some(boundary) = a.or(b) {
        let part = |number: u64| path.join(format!("part-{number:012}"));
        let bytes = fs::read(part(boundary.end_file.get()))?;
        let end = (boundary.end_place.get() as usize).next_multiple_of(BLOCK);
        if bytes[end..].iter().any(|byte| *byte != 0) {
            found.push("tail");
        }
        spare = match fs::metadata(path.join("part.tmp")) {
            Ok(file) if file.len() == bytes.len() as u64 => "whole",
            Ok(_) => "short",
            Err(_) => "none",
        };
        if part(boundary.end_file.get() + 1).exists() {
            found.push("part");
        }
        if boundary.first_file.get() > 1 && part(boundary.first_file.get() - 1).exists() {
            found.push("removal");
        }
    }
    if path.join("snapshot.tmp").exists() {
        found.push("snapshot");
    }
    println!(
        "unfinished={} spare={spare}",
        if found.is_empty() {
            "no".into()
        } else {
            found.join("+")
        }
    );
    Ok(())
}

/// Испортить по одному биту каждого байта принятых записей и обеих копий границы.
fn damage(path: &Path) -> Res<()> {
    let boundary: Boundary = read(&fs::read(path.join("boundary-a"))?).map_err(|_| "граница")?;
    let end = (boundary.end_place.get() as usize).next_multiple_of(BLOCK);
    let part = path.join(format!("part-{:012}", boundary.end_file.get()));
    let last = open(path)?.1.last();
    let flip = |file: &Path, at: usize| -> Res<()> {
        let mut bytes = fs::read(file)?;
        bytes[at] ^= 1 << (at % 8);
        fs::write(file, bytes)?;
        Ok(())
    };
    // Часть велика, поэтому в ней меняют один байт на месте.
    let flip_part = |at: usize| -> Res<()> {
        use std::os::unix::fs::FileExt;
        let file = fs::OpenOptions::new().read(true).write(true).open(&part)?;
        let mut byte = [0];
        file.read_exact_at(&mut byte, at as u64)?;
        file.write_all_at(&[byte[0] ^ (1 << (at % 8))], at as u64)?;
        Ok(())
    };
    for at in 0..end {
        flip_part(at)?;
        if !matches!(open(path), Err(Error::Lost(_))) {
            return Err(format!("порча байта {at} записей не замечена").into());
        }
        flip_part(at)?;
    }
    let copies = ["boundary-a", "boundary-b"].map(|name| path.join(name));
    let good = fs::read(&copies[0])?;
    for at in 0..good.len() {
        for file in &copies {
            flip(file, at)?;
            let seen = open(path)?.1;
            if seen.last() != last || fs::read(file)? != good {
                return Err(format!("копия не восстановлена, байт {at}").into());
            }
        }
        for file in &copies {
            flip(file, at)?;
        }
        if !matches!(open(path), Err(Error::Lost(_))) {
            return Err(format!("порча обеих копий не замечена, байт {at}").into());
        }
        for file in &copies {
            flip(file, at)?;
        }
    }
    let seen = open(path)?.1;
    if seen.last() != last || seen.wrong.is_some() {
        return Err("целая копия не открылась".into());
    }
    println!(
        "damage: байтов записей {end}, байтов границы {}, записей {last}",
        good.len()
    );
    Ok(())
}

/// Время `commit` группы из одного блока наибольшего размера. Печатает микросекунды и пометку новой части.
fn measure(path: &Path, count: usize) -> Res<()> {
    let data = block::decided();
    // OPENING=1 — новая часть начинается со своей первой группы.
    // PERIOD=300 — пауза между группами в миллисекундах, как у работающего узла. Без неё группы идут подряд.
    let pause = env::var("PERIOD").map_or(Ok(0), |text| text.parse())?;
    let pause = std::time::Duration::from_millis(pause);
    let opening = match env::var_os("OPENING") {
        Some(_) => vec![record(OPENING, 1, 1, [0; 32])],
        None => Vec::new(),
    };
    let mut journal: Node = Journal::create(Faulty::new(Dir::create(path)?, path), NUMBER)?;
    for _ in 0..count {
        let (group, before) = (vec![data.clone()], journal.part());
        let start = Instant::now();
        journal = journal.commit(group, || opening.clone())?;
        let time = start.elapsed().as_micros();
        println!(
            "{time} {}",
            if journal.part() == before {
                "group"
            } else {
                "part"
            }
        );
        std::thread::sleep(pause);
    }
    Ok(())
}

/// Журнал работающего узла, orvion-x09.18: высота каждую секунду от времени `start`, миллисекунды Unix.
/// Полный блок — в каждой `every`-й высоте, в остальных пустой. Журнал голосов пишет четыре группы:
/// с телом, две малые и ещё одну с телом. Журнал комитета — одну с телом, в конце высоты.
/// Печатает микросекунды, вид группы и миллисекунду от начала, когда группа принята.
fn node(path: &Path, votes: bool, heights: u64, every: u64, start: u64) -> Res<()> {
    let full = vec![block::decided()];
    // Свои сообщения, кворум и входы. У пустого блока тело такое же малое.
    let small: Vec<_> = (1..=SMALL).map(|id| plain(id, 1)).collect();
    let turns: &[(u64, bool)] = match votes {
        true => &[(0, true), (250, false), (500, false), (750, true)],
        false => &[(750, true)],
    };
    let mut journal: Node = Journal::create(Faulty::new(Dir::create(path)?, path), NUMBER)?;
    let start = std::time::UNIX_EPOCH + std::time::Duration::from_millis(start);
    let begun = Instant::now() + start.duration_since(std::time::SystemTime::now())?;
    for height in 0..heights {
        for &(at, body) in turns {
            let big = body && height % every == 0;
            let group = if big { full.clone() } else { small.clone() };
            let before = journal.part();
            let due = begun + std::time::Duration::from_millis(height * 1_000 + at);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let from = Instant::now();
            journal = journal.commit(group, Vec::new)?;
            let kind = match (journal.part() == before, big) {
                (false, _) => "part",
                (true, true) => "group",
                (true, false) => "small",
            };
            println!(
                "{} {kind} {}",
                from.elapsed().as_micros(),
                begun.elapsed().as_millis()
            );
        }
    }
    Ok(())
}

fn run() -> Res<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let path = PathBuf::from(words.get(1).copied().unwrap_or_default());
    match words[..] {
        ["write", _, life, count] => write(&path, life.parse()?, count.parse()?),
        ["check", _, answers] => check(&path, Path::new(answers)),
        ["peek", _] => peek(&path),
        ["damage", _] => damage(&path),
        ["measure", _, count] => measure(&path, count.parse()?),
        ["node", _, role @ ("votes" | "committee"), heights, every, start] => {
            node(&path, role == "votes", heights.parse()?, every.parse()?, start.parse()?)
        }
        _ => Err("write <каталог> <запуск> <групп> | check <каталог> <ответы> | peek <каталог> | damage <каталог> | measure <каталог> <групп> | node <каталог> votes|committee <высот> <полный блок раз в> <начало>".into()),
    }
}

fn main() {
    if let Err(Fail(error)) = run() {
        // Нехватку места store с orvion-x09.86 называет отдельно, а сверки стенда ждут прежнее имя.
        println!("error {}", error.replacen("Full(", "Disk(", 1));
        process::exit(1);
    }
}
