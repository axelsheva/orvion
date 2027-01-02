//! Случайная история трёх комитетов денег и реестра из одного файла опыта. Ключи, веса и суммы TEST.
//!
//! С переменной ORVION_CHAIN_OUT история ложится в эту папку: её сверяет records/evidence/orvion-x09.26/.

use chain::{
    Answer, Built, Caller, Candidate, Checked, Fault, Lack, Node, State, Wrong, read_genesis,
    starts,
};
use format::block::{
    Block, Confirmation, Entry, Header, Place, Quorum, RecordPath, Signed, Source, Status, Submit,
    VoteKind,
};
use format::proof::{self, Purpose};
use format::record::{
    Algorithm, Basis, Binding, Content, Funds, Hash, Intent, Kind, Method, Mode, OpId, Outcome,
    Position, Prepare, Priority, Record, RequestId, RequestKey, Side, Version,
};
use format::registry::genesis_id;
use format::root::{BalanceKey, BalanceName, Key, SpentKey};
use format::{List, Num, Valid, write};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use store::{Dir, Disk};
use types::Label;

const MONEY: [&str; 3] = ["KA", "KB", "KC"];
const SENDERS: u8 = 12;
/// Этих прав в genesis нет: их создаёт первое зачисление.
const NEW: u8 = 4;
const START: u64 = 1_800_000_000_000;

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn n<const W: usize, const L: u64, const H: u64>(value: u64) -> Num<W, L, H> {
    Num::new(value).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").unwrap();
        out
    })
}

/// SplitMix64: история одна и та же в каждом прогоне.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }

    fn bytes(&mut self) -> [u8; 16] {
        (u128::from(self.next()) << 64 | u128::from(self.next())).to_be_bytes()
    }
}

fn seed(client: u8) -> [u8; 32] {
    [client; 32]
}

fn right_of(client: u8) -> Hash {
    proof::right(
        &proof::permit(Purpose::Action, &seed(client), b"")
            .unwrap()
            .key,
    )
}

/// Файл опыта: четыре комитета по четыре валидатора, карта из трёх строк, остатки.
fn experiment() -> String {
    let key = |name: String| hex(&format::hash(0, name.as_bytes())).repeat(61);
    let mut out = format!("# опыт chain\n[genesis]\nсеть TESTNET\nвремя {START}\nреестр REG\n");
    for committee in ["KA", "KB", "KC", "REG"] {
        writeln!(out, "\nкомитет {committee}").unwrap();
        for place in 0..4 {
            let (vote, node) = (
                format!("{committee} v{place}"),
                format!("{committee} n{place}"),
            );
            let (vote, node) = (key(vote), key(node));
            writeln!(out, "валидатор TEST {} OP{place} {vote} {node}", place + 1).unwrap();
        }
    }
    let (low, high) = ("00".repeat(33), "ff".repeat(33));
    writeln!(out, "\nкарта {low} {} KA", edge(0x55)).unwrap();
    writeln!(out, "карта {} {} KB", edge(0x55), edge(0xaa)).unwrap();
    writeln!(out, "карта {} {high} KC\n", edge(0xaa)).unwrap();
    let mut rights: Vec<_> = (NEW..SENDERS).map(right_of).collect();
    rights.sort();
    for right in rights {
        writeln!(out, "остаток TEST {} 1000", hex(&right)).unwrap();
    }
    out
}

/// Соседи на пути от корня записей к записи `at`.
fn siblings(leaves: &[Hash], at: usize) -> Vec<Hash> {
    if leaves.len() < 2 {
        return Vec::new();
    }
    let half = leaves.len().next_power_of_two() / 2;
    let (left, right) = leaves.split_at(half);
    let (near, far, at) = if at < half {
        (left, right, at)
    } else {
        (right, left, at - half)
    };
    let mut way = vec![proof::record_root(far)];
    way.extend(siblings(near, at));
    way
}

/// Сертификат с чужими подписями: настоящие проверяет orvion-x09.30.
fn certificate(block: &Block) -> Quorum {
    signed(&block.header)
}

fn signed(header: &Header) -> Quorum {
    let signed = |index| Signed {
        index: n(index),
        signature: Box::new([index as u8; 3_309]),
    };
    Quorum {
        version: Version,
        kind: VoteKind::Precommit,
        algorithm: Algorithm,
        place: header.place.clone(),
        round: n(0),
        block: proof::block_id(header),
        signatures: Valid::new(List::new((0..3).map(signed).collect()).unwrap()).unwrap(),
    }
}

fn caller(act: impl FnOnce(&mut Caller<'_>) -> Answer) -> Answer {
    act(&mut Caller {
        certified: Some(&|_| true),
        proceed: &mut || Ok(()),
    })
}

fn caller_build(state: &State, time: u64) -> Result<Built, Answer> {
    let mut caller = Caller {
        certified: None,
        proceed: &mut || Ok(()),
    };
    state.build(n(time), &[], &mut caller)
}

fn build(state: &State, time: u64, candidates: &[Candidate]) -> Built {
    let mut caller = Caller {
        certified: Some(&|_| true),
        proceed: &mut || Ok::<_, Lack>(()),
    };
    state.build(n(time), candidates, &mut caller).unwrap()
}

struct Story {
    dice: Dice,
    genesis_id: Hash,
    states: BTreeMap<&'static str, State>,
    /// Подтверждения, которые комитет ещё не взял.
    waiting: BTreeMap<&'static str, Vec<Confirmation>>,
    /// Прежние подачи: их повторяют, о них спрашивают.
    sent: Vec<(u8, Intent, RequestKey)>,
    rights: Vec<Hash>,
    time: u64,
    /// Строки для программы сверки: комитет и байты блока.
    out: String,
    /// Сколько записей каждого вида дала история.
    kinds: BTreeMap<String, usize>,
    /// Почему входы не взяли.
    faults: BTreeMap<String, usize>,
}

impl Story {
    fn new(number: u64) -> Self {
        let genesis = read_genesis(&experiment()).unwrap();
        // Комитеты genesis стоят в порядке меток: KA, KB, KC, REG.
        let names = MONEY.into_iter().chain(["REG"]);
        let starts = starts(&genesis).into_iter();
        let states = names.zip(starts.map(|origin| State::new(origin).unwrap()));
        Self {
            dice: Dice(number),
            genesis_id: genesis_id(&genesis),
            states: states.collect(),
            waiting: BTreeMap::new(),
            sent: Vec::new(),
            rights: (0..SENDERS).map(right_of).collect(),
            time: START,
            out: String::new(),
            kinds: BTreeMap::new(),
            faults: BTreeMap::new(),
        }
    }

    fn home(&self, right: &Hash) -> &'static str {
        MONEY[match right[0] {
            0..0x55 => 0,
            0x55..0xaa => 1,
            _ => 2,
        }]
    }

    fn request(&mut self, client: u8, method: Method, source: Hash) -> RequestKey {
        RequestKey {
            chain_id: label("TESTNET"),
            authority: self.rights[usize::from(client)],
            method,
            request_id: RequestId {
                position: Position {
                    code: Funds,
                    right: source,
                },
                nonce: self.dice.bytes(),
            },
        }
    }

    fn submit(&self, client: u8, intent: &Intent, request: &RequestKey) -> Candidate {
        let (id, seed) = (&self.genesis_id, seed(client));
        let op_id = proof::op_id(id, intent);
        let appeal = proof::appeal(id, request, &op_id, intent.expiry);
        Candidate::Client(Entry::Submit(Box::new(Submit {
            request: request.clone(),
            intent: intent.clone(),
            permit: proof::permit(Purpose::Action, &seed, &proof::action(id, intent)).unwrap(),
            appeal: proof::permit(Purpose::Appeal, &seed, &appeal).unwrap(),
        })))
    }

    fn status(&mut self, client: u8, op_id: OpId) -> Candidate {
        let request = self.request(client, Method::Status, op_id.position.right);
        let expiry = n(1_000);
        let appeal = proof::appeal(&self.genesis_id, &request, &op_id, expiry);
        Candidate::Client(Entry::Status(Box::new(Status {
            appeal: proof::permit(Purpose::Appeal, &seed(client), &appeal).unwrap(),
            request,
            op_id,
            expiry,
        })))
    }

    /// Новый перевод клиента этого комитета праву другого.
    fn transfer(&mut self, committee: &str, height: u64) -> Candidate {
        let (own, others): (Vec<u8>, Vec<u8>) =
            (0..SENDERS).partition(|who| self.home(&self.rights[usize::from(*who)]) == committee);
        let client = own[self.dice.below(own.len() as u64) as usize];
        let source = self.rights[usize::from(client)];
        let recipient = others[self.dice.below(others.len() as u64) as usize];
        let recipient = self.rights[usize::from(recipient)];
        // Прежний `replay_key`: после COMMIT — отказ повтора, рядом с открытой X — конфликт.
        let old = self.sent.iter().rev().find(|(who, ..)| *who == client);
        let replay_key = match old {
            Some((_, intent, _)) if self.dice.below(6) == 0 => intent.replay_key,
            _ => self.dice.bytes(),
        };
        let amount = match self.dice.below(8) {
            0 => 5_000,
            _ => 1 + self.dice.below(300),
        };
        let intent = Intent {
            chain_id: label("TESTNET"),
            intent_v: Version,
            kind: Kind::Transfer,
            source,
            recipient,
            amount: n(amount),
            // Бывает уже прошедший срок.
            expiry: n((height + self.dice.below(12)).saturating_sub(2).max(1)),
            replay_key,
            fee_limit: n(0),
            priority: Priority::Standard,
            mode: Mode::Model,
            protection_v: Version,
        };
        let request = self.request(client, Method::Submit, source);
        self.sent.push((client, intent.clone(), request.clone()));
        self.submit(client, &intent, &request)
    }

    /// Вход клиента: новый перевод, повтор, вторая подача той же X или вопрос о статусе.
    fn ask(&mut self, committee: &str, height: u64) -> Candidate {
        let old = self
            .sent
            .iter()
            .filter(|(_, intent, _)| self.home(&intent.source) == committee);
        let old: Vec<_> = old.cloned().collect();
        let choice = self.dice.below(8);
        if old.is_empty() || choice < 5 {
            return self.transfer(committee, height);
        }
        let (client, intent, request) = old[self.dice.below(old.len() as u64) as usize].clone();
        match choice {
            5 => self.submit(client, &intent, &request),
            6 => {
                let request = self.request(client, Method::Submit, intent.source);
                self.submit(client, &intent, &request)
            }
            _ => self.status(client, proof::op_id(&self.genesis_id, &intent)),
        }
    }

    /// Один блок комитета. Повтор исполнения даёт тот же блок и состояние.
    fn turn(&mut self, committee: &'static str, clients: u64) {
        let height = self.states[committee].height() + 1;
        let (now, later) = self
            .waiting
            .remove(committee)
            .unwrap_or_default()
            .into_iter()
            .fold((Vec::new(), Vec::new()), |(mut now, mut later), one| {
                // Часть подтверждений опаздывает, пока клиенты ещё шлют.
                if clients == 0 || self.dice.below(3) > 0 {
                    now.push(one)
                } else {
                    later.push(one)
                }
                (now, later)
            });
        let mut candidates: Vec<_> = now
            .iter()
            .cloned()
            .map(Box::new)
            .map(Candidate::Confirm)
            .collect();
        for _ in 0..clients {
            candidates.push(self.ask(committee, height));
        }
        self.time += 1 + self.dice.below(3_000);
        let state = &self.states[committee];
        let built = build(state, self.time, &candidates);
        let (checked, left) = (built.checked, built.left);
        for fault in left.values() {
            *self.faults.entry(format!("{fault:?}")).or_default() += 1;
        }
        let bytes = write(checked.block());
        let Answer::Valid(again) = caller(|caller| state.check(&bytes, caller)) else {
            panic!("{committee} {height}: собранный блок неверен");
        };
        assert_eq!(again.block(), checked.block());
        assert_eq!(again.state().root(), checked.state().root());
        writeln!(self.out, "{committee} {}", hex(&bytes)).unwrap();
        // Итог раньше привязки ждёт её. Ответ после итога уже не нужен: записи он не даёт.
        let late = now.into_iter().enumerate().filter(|(at, one)| {
            let is_answer = matches!(
                one.path.record.content,
                Content::Prepare(_) | Content::Refuse(_)
            );
            left.contains_key(at) && !is_answer
        });
        self.waiting
            .insert(committee, late.map(|(_, one)| one).chain(later).collect());
        self.send(committee, &checked);
        self.states.insert(committee, checked.state().clone());
    }

    /// Разложить подтверждения по комитетам, которым они нужны.
    fn send(&mut self, committee: &'static str, checked: &Checked) {
        let block = checked.block();
        let before = *self.states[committee].journal();
        let source = Source {
            header: block.header.clone(),
            certificate: certificate(block),
        };
        let source = Valid::new(source).unwrap();
        let records = block.body.records.as_slice();
        let leaves: Vec<_> = records.iter().map(proof::record_leaf).collect();
        for (at, record) in records.iter().enumerate() {
            let (kind, right) = match &record.content {
                Content::Bind(bind) => ("BIND", Some(bind.binding.intent.recipient)),
                Content::Outcome(result) => {
                    let sent = self.sent.iter().map(|(_, intent, _)| intent);
                    let mut mine =
                        sent.filter(|i| proof::op_id(&self.genesis_id, i) == result.op_id);
                    {
                        let basis = match result.basis {
                            Basis::Complete => "RESULT, набор полон",
                            Basis::SenderRefused => "RESULT, отказ отправителя",
                            Basis::RecipientRefused => "RESULT, отказ получателя",
                            Basis::Expired => "RESULT, срок",
                        };
                        (basis, Some(mine.next().unwrap().recipient))
                    }
                }
                Content::Prepare(one) if *one.binding.decider.as_str() != *committee => {
                    ("PREPARE", Some(one.binding.intent.source))
                }
                Content::Refuse(one) if *one.binding.decider.as_str() != *committee => {
                    ("REFUSE", Some(one.binding.intent.source))
                }
                Content::Prepare(_) => ("PREPARE", None),
                Content::Refuse(_) => ("REFUSE", None),
                Content::Height(_) => ("HEIGHT", None),
                Content::Link(_) => ("LINK", None),
                Content::Deny(_) => ("DENY", None),
                Content::Read(_) => ("READ", None),
                Content::Evidence(_) => ("EVIDENCE", None),
                Content::Apply(_) => ("APPLY", None),
                other => panic!("{other:?}"),
            };
            *self.kinds.entry(kind.into()).or_default() += 1;
            let Some(right) = right else { continue };
            let to = self.home(&right);
            self.waiting.entry(to).or_default().push(Confirmation {
                version: Version,
                source: source.clone(),
                path: RecordPath {
                    before,
                    place: n(at as u64),
                    siblings: List::new(siblings(&leaves, at)).unwrap(),
                    record: record.clone(),
                },
            });
        }
    }

    /// Все комитеты ведут `rounds` высот, клиенты шлют в `clients` из них.
    fn run(&mut self, clients: u64, rounds: u64) {
        for round in 0..rounds {
            for committee in MONEY {
                let count = if round < clients {
                    self.dice.below(4)
                } else {
                    0
                };
                self.turn(committee, count);
            }
            self.turn("REG", 0);
        }
    }

    fn free(&self, right: &Hash) -> u64 {
        let state = &self.states[self.home(right)];
        let account = state.accounts().get(right);
        account.map_or(0, |account| account.balances.free.units())
    }
}

/// Сто с лишним блоков: сборка и проверка сходятся, деньги не пропадают, доказательства верны.
#[test]
fn a_random_story_keeps_the_money() {
    let mut story = Story::new(26);
    let text = experiment();
    let genesis = read_genesis(&text).unwrap();
    let mut roots = String::new();
    for (committee, state) in &story.states {
        writeln!(roots, "{committee} {}", hex(&state.root())).unwrap();
    }
    story.run(40, 60);
    println!("{:?}", story.kinds);
    println!("{:?}", story.faults);
    assert!(story.waiting.values().all(Vec::is_empty));
    let total: u64 = story.rights.iter().map(|right| story.free(right)).sum();
    assert_eq!(total, u64::from(SENDERS - NEW) * 1_000);
    if let Some(folder) = std::env::var_os("ORVION_CHAIN_OUT") {
        let folder = std::path::Path::new(&folder);
        std::fs::write(folder.join("experiment.txt"), &text).unwrap();
        std::fs::write(folder.join("genesis.hex"), hex(&write(&genesis))).unwrap();
        std::fs::write(folder.join("roots.txt"), roots).unwrap();
        std::fs::write(folder.join("blocks.txt"), &story.out).unwrap();
    }
    for (number, right) in story.rights.iter().enumerate() {
        let position = Position {
            code: Funds,
            right: *right,
        };
        let state = &story.states[story.home(right)];
        let mut keys = vec![Key::Balance(BalanceKey {
            position: position.clone(),
            name: BalanceName::Free,
        })];
        for (who, intent, _) in &story.sent {
            if usize::from(*who) == number {
                keys.push(Key::Spent(SpentKey {
                    position: position.clone(),
                    replay_key: intent.replay_key,
                }));
            }
        }
        for key in keys {
            let proof = state.prove(key.clone()).unwrap();
            assert_eq!(proof::check_key(&proof, &key, &state.root()), Ok(()));
        }
    }
}

/// Блоки, на которых проверяют нарушения: KA с подачей, KB с подтверждением и своей подачей.
/// Первый элемент — состояние до блока.
fn two_blocks() -> [(State, Block); 2] {
    let mut story = Story::new(1);
    let mut out = Vec::new();
    for committee in ["KA", "KB"] {
        let to = if committee == "KA" { "KB" } else { "KC" };
        let who =
            |home| (NEW..SENDERS).find(|who| story.home(&story.rights[usize::from(*who)]) == home);
        let (client, recipient) = (who(committee).unwrap(), who(to).unwrap());
        let source = story.rights[usize::from(client)];
        let intent = Intent {
            chain_id: label("TESTNET"),
            intent_v: Version,
            kind: Kind::Transfer,
            source,
            recipient: story.rights[usize::from(recipient)],
            amount: n(25),
            expiry: n(9),
            replay_key: [1; 16],
            fee_limit: n(0),
            priority: Priority::Standard,
            mode: Mode::Model,
            protection_v: Version,
        };
        let request = story.request(client, Method::Submit, source);
        let mut candidates: Vec<_> = story
            .waiting
            .remove(committee)
            .into_iter()
            .flatten()
            .collect();
        let mut candidates: Vec<_> = candidates
            .drain(..)
            .map(|one| Candidate::Confirm(Box::new(one)))
            .collect();
        candidates.push(story.submit(client, &intent, &request));
        story.sent.push((client, intent, request));
        let state = story.states[committee].clone();
        story.time += 1_000;
        let built = build(&state, story.time, &candidates);
        assert!(built.left.is_empty(), "{:?}", built.left);
        story.send(committee, &built.checked);
        out.push((state, Block::clone(built.checked.block())));
    }
    out.try_into().unwrap()
}

fn check(state: &State, bytes: &[u8]) -> Answer {
    caller(|caller| state.check(bytes, caller))
}

/// Блок с правкой, у которого хеш тела снова верен.
fn spoiled(block: &Block, spoil: impl FnOnce(&mut Block)) -> Vec<u8> {
    let mut block = block.clone();
    spoil(&mut block);
    block.header.body = proof::body_hash(&block.body);
    write(&Valid::new(block).unwrap())
}

fn rule(answer: Answer) -> (u8, &'static str) {
    match answer {
        Answer::Invalid(Fault::Rule(number, why)) => (number, why),
        other => panic!("{other:?}"),
    }
}

/// Поменять список на месте.
fn edit<T: Clone, const L: u32, const H: u32>(
    list: &mut List<T, L, H>,
    act: impl FnOnce(&mut Vec<T>),
) {
    let mut items = list.as_slice().to_vec();
    act(&mut items);
    *list = List::new(items).unwrap();
}

/// По одному нарушению на каждую часть условий 1–4: docs/d3/a08-consensus.md#block.
#[test]
fn every_broken_rule_is_named() {
    type Spoil = fn(&mut Block);
    let [(ka, one), (kb, two)] = two_blocks();
    let header: [(&str, u8, Spoil); 10] = [
        ("другой genesis", 1, |b| {
            b.header.place.genesis_id[0] ^= 1
        }),
        ("другая сеть", 1, |b| {
            b.header.place.chain_id = label("OTHER")
        }),
        ("другой комитет", 1, |b| {
            b.header.place.committee = label("KC")
        }),
        ("другая эпоха", 1, |b| {
            b.header.place.epoch = n(1)
        }),
        ("высота не следующая", 1, |b| {
            b.header.place.height = n(2)
        }),
        ("ссылка не на принятый блок", 1, |b| {
            b.header.parent[0] ^= 1
        }),
        ("время не больше прежнего", 3, |b| {
            b.header.time = n(START)
        }),
        ("другой корень", 2, |b| b.header.root[0] ^= 1),
        ("другой хеш журнала", 2, |b| {
            b.header.journal[0] ^= 1
        }),
        ("другое число записей", 2, |b| {
            b.header.records = n(b.header.records.get() + 1)
        }),
    ];
    let body: [(&str, Spoil); 12] = [
        ("метод не «подача»", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                submit.request.method = Method::Status;
            });
        }),
        (
            "ключ запроса не с позиции отправителя",
            |b| {
                edit(&mut b.body.entries, |all| {
                    let Some(Entry::Submit(submit)) = all.last_mut() else {
                        panic!()
                    };
                    submit.request.request_id.position.right[0] ^= 1;
                });
            },
        ),
        ("подал не отправитель", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                submit.appeal = proof::permit(Purpose::Appeal, &[99; 32], b"").unwrap();
                submit.request.authority = proof::right(&submit.appeal.key);
            });
        }),
        ("право другого комитета", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                // Такого права у KA и KB нет: его ведёт KC.
                submit.intent.source = [0xee; 32];
                submit.request.request_id.position.right = [0xee; 32];
            });
        }),
        ("другие записи", |b| {
            edit(&mut b.body.records, |all| all.swap(1, 2))
        }),
        ("другие записи", |b| {
            edit(&mut b.body.records, |all| drop(all.pop()))
        }),
        ("другие записи", |b| {
            edit(&mut b.body.entries, |all| drop(all.pop()))
        }),
        ("вход не дал записи", |b| {
            edit(&mut b.body.entries, |all| all.push(all[0].clone()))
        }),
        ("подпись клиента неверна", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                submit.permit.signature[9] ^= 1;
            });
        }),
        ("подпись клиента неверна", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                submit.appeal.signature[9] ^= 1;
            });
        }),
        ("разрешил не отправитель", |b| {
            edit(&mut b.body.entries, |all| {
                let Some(Entry::Submit(submit)) = all.last_mut() else {
                    panic!()
                };
                submit.permit = proof::permit(Purpose::Action, &[99; 32], b"").unwrap();
            });
        }),
        (
            "обратился не владелец ключа запроса",
            |b| {
                edit(&mut b.body.entries, |all| {
                    let Some(Entry::Submit(submit)) = all.last_mut() else {
                        panic!()
                    };
                    submit.appeal = proof::permit(Purpose::Appeal, &[99; 32], b"").unwrap();
                });
            },
        ),
    ];
    for (state, block) in [(&ka, &one), (&kb, &two)] {
        let good = write(&Valid::new(block.clone()).unwrap());
        assert!(matches!(check(state, &good), Answer::Valid(_)));
        for (why, number, spoil) in header {
            assert_eq!(rule(check(state, &spoiled(block, spoil))), (number, why));
        }
        for (why, spoil) in body {
            assert_eq!(rule(check(state, &spoiled(block, spoil))), (2, why));
        }
        let mut other = block.clone();
        other.header.body[0] ^= 1;
        let other = write(&Valid::new(other).unwrap());
        assert_eq!(rule(check(state, &other)), (2, "другой хеш тела"));

        // Байты: размер, версия правил, версия формата, хвост и обрыв.
        let large = vec![0; format::block::BLOCK_MAX + 1];
        assert_eq!(rule(check(state, &large)), (4, "блок больше предела"));
        let mut rules = good.clone();
        // Версия, genesis ID, метки TESTNET и KA или KB, эпоха, затем rules_v.
        let at = 2 + 32 + 8 + 3 + 8;
        rules[at + 1] = 2;
        assert_eq!(rule(check(state, &rules)), (4, "версия правил не активна"));
        let form = |bytes: &[u8]| match check(state, bytes) {
            Answer::Invalid(Fault::Form(refusal)) => refusal,
            other => panic!("{other:?}"),
        };
        let mut version = good.clone();
        version[1] = 2;
        assert_eq!(form(&version), format::Refusal::Version);
        assert_eq!(form(&good[..good.len() - 1]), format::Refusal::Cut);
        assert_eq!(form(&[&good[..], &[0]].concat()), format::Refusal::Extra);
    }
}

/// Запись чужого блока, в котором она одна. Хеши и путь верны, сертификату верит вызывающий.
fn brought(story: &Story, owner: &str, epoch: u64, content: Content) -> Confirmation {
    let (before, zero) = ([0; 32], [0; 32]);
    let record = Record {
        store_v: Version,
        owner: label(owner),
        seq: n(1),
        content,
    };
    let root = proof::record_root(&[proof::record_leaf(&record)]);
    let header = Header {
        version: Version,
        place: Place {
            genesis_id: story.genesis_id,
            chain_id: label("TESTNET"),
            committee: label(owner),
            epoch: n(epoch),
            rules_v: Version,
            height: n(1),
        },
        parent: zero,
        time: n(START),
        root: zero,
        journal: proof::journal_hash(&before, 1, &root),
        records: n(1),
        body: zero,
    };
    let certificate = signed(&header);
    Confirmation {
        version: Version,
        source: Valid::new(Source {
            header,
            certificate,
        })
        .unwrap(),
        path: RecordPath {
            before,
            place: n(0),
            siblings: List::new(Vec::new()).unwrap(),
            record,
        },
    }
}

/// Чужая запись с верным путём и неверным смыслом. `None` — запись верна.
#[test]
fn a_foreign_record_must_fit() {
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 25, 9, 0);
    let request = story.request(client, Method::Submit, intent.source);
    let submit = story.submit(client, &intent, &request);
    let fresh = story.states["KB"].clone();
    let bound = build(&story.states["KA"], START + 1, &[submit]).checked;
    let records = bound.block().body.records.as_slice();
    let Content::Bind(bind) = &records[1].content else {
        panic!()
    };
    let bound = bound.state();
    let good = &**bind;
    let bind = |spoil: fn(&mut Binding)| {
        let mut bind = good.clone();
        spoil(&mut bind.binding);
        Content::Bind(Box::new(bind))
    };
    let result = || {
        Content::Outcome(Box::new(Outcome {
            op_id: good.binding.op_id.clone(),
            basis: Basis::Complete,
            height: n(1),
        }))
    };
    let prepare = |side, spoil: fn(&mut Binding)| {
        let mut binding = good.binding.clone();
        spoil(&mut binding);
        let amount = binding.intent.amount;
        Content::Prepare(Box::new(Prepare {
            side,
            binding,
            amount,
        }))
    };
    let other = bind(|_| ());
    let Content::Bind(mut other) = other else {
        panic!()
    };
    other.binding.intent.chain_id = label("OTHER");
    other.binding.op_id = proof::op_id(&story.genesis_id, &other.binding.intent);
    let first = [Candidate::Confirm(Box::new(brought(
        &story,
        "KA",
        0,
        bind(|_| ()),
    )))];
    let prepared = build(&fresh, START + 2, &first).checked;
    let prepared = prepared.state();
    let (kc, height) = (&story.states["KC"], records[0].content.clone());
    let (from, to) = (Side::Sender, Side::Recipient);
    for (state, owner, epoch, content, why) in [
        (&fresh, "KA", 0, bind(|_| ()), None),
        // Эпоху привязки сверяют с эпохой её блока, а не со своей.
        (&fresh, "KA", 1, bind(|b| b.epoch = n(1)), None),
        (&fresh, "KA", 1, bind(|_| ()), Some("привязка не по карте")),
        (
            &fresh,
            "KA",
            0,
            bind(|b| b.bound_map = n(7)),
            Some("привязка не по карте"),
        ),
        (
            &fresh,
            "KA",
            0,
            bind(|b| b.op_id.link[0] ^= 1),
            Some("X не от этого намерения"),
        ),
        (
            &fresh,
            "KC",
            0,
            bind(|_| ()),
            Some("привязал не комитет отправителя"),
        ),
        (
            &fresh,
            "KA",
            0,
            Content::Bind(other),
            Some("намерение другой сети"),
        ),
        (kc, "KA", 0, bind(|_| ()), Some("этот комитет не участник")),
        (
            &fresh,
            "KB",
            0,
            bind(|_| ()),
            Some("подтверждение своей записи"),
        ),
        (
            &fresh,
            "KA",
            0,
            height,
            Some("запись, которая сюда не ведёт"),
        ),
        (&fresh, "KA", 0, result(), Some("итог без привязки")),
        (prepared, "KC", 0, result(), Some("итог не от D")),
        (prepared, "KA", 0, result(), None),
        (prepared, "KA", 0, bind(|_| ()), Some("вход не дал записи")),
        (bound, "KB", 0, prepare(to, |_| ()), None),
        (bound, "KB", 0, prepare(from, |_| ()), Some("сторона не та")),
        (
            bound,
            "KC",
            0,
            prepare(to, |_| ()),
            Some("свидетель не участник"),
        ),
        (
            bound,
            "KB",
            0,
            prepare(to, |b| b.bound_map = n(7)),
            Some("свидетельство о другой X"),
        ),
        (
            &fresh,
            "KA",
            0,
            prepare(from, |_| ()),
            Some("свидетельство без привязки"),
        ),
    ] {
        let one = Candidate::Confirm(Box::new(brought(&story, owner, epoch, content)));
        let left = build(state, START + 9, &[one]).left;
        let found = left.get(&0).map(|fault| fault.unwrap());
        assert_eq!(found, why.map(|why| Fault::Rule(2, why)));
    }
}

/// Запрос статуса: чужой метод, чужая позиция и чужое право.
#[test]
fn a_wrong_status_is_named() {
    type Spoil = fn(&mut Status);
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 25, 9, 0);
    let op_id = proof::op_id(&story.genesis_id, &intent);
    let Candidate::Client(Entry::Status(good)) = story.status(client, op_id) else {
        panic!()
    };
    let cases: [(Option<&str>, Spoil); 4] = [
        (None, |_| ()),
        (Some("метод не «статус»"), |s| {
            s.request.method = Method::Submit
        }),
        (
            Some("ключ запроса не с позиции X"),
            |s| {
                s.op_id.position.right[0] ^= 1;
            },
        ),
        (Some("право другого комитета"), |s| {
            s.op_id.position.right = [0xee; 32];
            s.request.request_id.position.right = [0xee; 32];
        }),
    ];
    for (why, spoil) in cases {
        let mut status = good.clone();
        spoil(&mut status);
        let one = Candidate::Client(Entry::Status(status));
        let left = build(&story.states["KA"], START + 1, &[one]).left;
        let found = left.get(&0).map(|fault| fault.unwrap());
        assert_eq!(found, why.map(|why| Fault::Rule(2, why)));
    }
}

/// Полный блок: пара «привязка, ABORT» не рвётся так, чтобы блок стал неверным, а работа растёт с очередью
/// линейно. Сертификат каждого источника проверяют один раз.
#[test]
fn a_full_block_stays_valid() {
    let mut story = Story::new(1);
    let mut all = Vec::new();
    for replay in 0..60 {
        let (client, intent) = plain(&story, 1, if replay == 0 { 2 } else { 50 }, replay);
        let request = story.request(client, Method::Submit, intent.source);
        all.push(story.submit(client, &intent, &request));
        story.sent.push((client, intent, request));
    }
    for _ in 0..3 {
        story.time += 1;
        let built = build(&story.states["KA"], story.time, &all).checked;
        story.send("KA", &built);
        story.states.insert("KA", built.state().clone());
        all.clear();
    }
    // 60 привязок из блока 1 и итог по сроку из блока 3: у него свой источник.
    let confirms = story.waiting.remove("KB").unwrap();
    assert_eq!(confirms.len(), 61);
    let confirms = confirms.into_iter().map(Box::new).map(Candidate::Confirm);
    let confirms: Vec<_> = confirms.collect();
    let who = (NEW..SENDERS).find(|who| story.home(&story.rights[usize::from(*who)]) == "KB");
    let client = who.unwrap();
    let recipient = [0xee; 32];
    let fillers: Vec<_> = (0..90)
        .map(|replay| {
            let source = story.rights[usize::from(client)];
            let (_, intent) = plain(&story, 1, 50, replay);
            let intent = Intent {
                source,
                recipient,
                ..intent
            };
            let request = story.request(client, Method::Submit, source);
            story.submit(client, &intent, &request)
        })
        .collect();
    let state = &story.states["KB"];
    let mut waited = 0;
    for count in 75..=90 {
        let mut pair = fillers[..count].to_vec();
        pair.extend([confirms[0].clone(), confirms[60].clone()]);
        let mut queue = fillers[..count].to_vec();
        queue.extend(confirms.clone());
        for candidates in [pair, queue] {
            let (mut asked, certified) = (0, std::cell::Cell::new(0));
            let mut caller = Caller {
                certified: Some(&|_| {
                    certified.set(certified.get() + 1);
                    true
                }),
                proceed: &mut || {
                    asked += 1;
                    Ok(())
                },
            };
            let built = state.build(n(story.time), &candidates, &mut caller);
            let built = built.unwrap();
            assert!(asked <= 8 * candidates.len(), "{count}: {asked}");
            assert!(certified.get() <= 2, "{count}: {}", certified.get());
            assert!(built.left.values().all(Option::is_none), "{:?}", built.left);
            waited += built.left.len();
            let bytes = write(built.checked.block());
            assert_eq!(valid(check(state, &bytes)).block(), built.checked.block());
        }
    }
    assert!(waited > 0);
}

/// Подделки и повторы пар «привязка, ABORT» отсеивают до разбора пар: работа растёт линейно, сертификат
/// каждого набора байтов проверяют не чаще раза на подтверждение.
#[test]
fn forged_pairs_cost_one_pass() {
    let mut story = Story::new(1);
    let mut all = Vec::new();
    for replay in 0..20 {
        // Денег не хватает: за привязкой сразу идёт ABORT.
        let (client, intent) = plain(&story, 5_000, 50, replay);
        let request = story.request(client, Method::Submit, intent.source);
        all.push(story.submit(client, &intent, &request));
        story.sent.push((client, intent, request));
    }
    let built = build(&story.states["KA"], START + 1, &all).checked;
    story.send("KA", &built);
    let good = story.waiting.remove("KB").unwrap();
    assert_eq!(good.len(), 40);
    // Тот же блок с сертификатом другого раунда: этот сертификат вызывающий отвергнет.
    let forged = good.iter().cloned().map(|mut one| {
        let mut source = Source::clone(&one.source);
        source.certificate.round = n(1);
        one.source = Valid::new(source).unwrap();
        one
    });
    let forged: Vec<_> = forged.collect();
    let state = &story.states["KB"];
    let run = |list: Vec<&Confirmation>| {
        let (mut asked, certified) = (0, std::cell::Cell::new(0));
        let mut caller = Caller {
            certified: Some(&|source| {
                certified.set(certified.get() + 1);
                source.certificate.round == n(0)
            }),
            proceed: &mut || {
                asked += 1;
                Ok(())
            },
        };
        let list = list.into_iter().cloned().map(Box::new);
        let list: Vec<_> = list.map(Candidate::Confirm).collect();
        let built = state.build(n(START + 2), &list, &mut caller).unwrap();
        let sources = built.checked.block().body.sources.as_slice();
        assert!(sources.iter().all(|s| s.certificate.round == n(0)));
        let bytes = write(built.checked.block());
        assert_eq!(valid(check(state, &bytes)).block(), built.checked.block());
        (names(&built.checked), built.left, asked, certified.get())
    };
    let applied = [&["Height"][..], &["Apply"; 20]].concat();
    // Сначала подделки: ни одна не годится, и заново не начинают.
    let (found, left, asked, certified) = run(forged.iter().chain(&good).collect());
    assert_eq!(found, applied);
    assert!((0..40).all(|at| {
        left[&at] == Some(Fault::Rule(2, "сертификат источника не проверен"))
    }));
    assert_eq!((left.len(), asked, certified), (40, 41 + 40 + 1, 41));
    // Сертификат блока уже проверен: подделка рядом с ним лишь повторяет запись.
    let (found, left, asked, certified) = run(good.iter().chain(&forged).chain(&good).collect());
    assert_eq!(found, applied);
    assert!((40..120).all(|at| left[&at] == Some(Fault::Rule(2, "подтверждение повторено"))));
    assert_eq!((left.len(), asked, certified), (80, 1 + 40 + 1, 1));
}

/// Старые подтверждения с верными сертификатами записей не дают, и места у новых не отнимают.
#[test]
fn stale_confirmations_take_no_room() {
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 1, 9, 0);
    let request = story.request(client, Method::Submit, intent.source);
    let submit = story.submit(client, &intent, &request);
    let bound = build(&story.states["KA"], START + 1, &[submit]).checked;
    let bind = bound.block().body.records.as_slice()[1].content.clone();
    let result = Content::Outcome(Box::new(Outcome {
        op_id: proof::op_id(&story.genesis_id, &intent),
        basis: Basis::Expired,
        height: n(1),
    }));
    let one = |content| brought(&story, "KA", 0, content);
    let wrap = |one: Confirmation| Candidate::Confirm(Box::new(one));
    let all = [wrap(one(bind.clone())), wrap(one(result.clone()))];
    let ended = build(&story.states["KB"], START + 2, &all).checked;
    // Итоги той же X из 120 разных блоков: вместе они больше блока.
    let mut queue: Vec<_> = (0..120)
        .map(|number| {
            let mut stale = one(result.clone());
            let mut source = Source::clone(&stale.source);
            source.header.time = n(START + number);
            source.certificate = signed(&source.header);
            stale.source = Valid::new(source).unwrap();
            wrap(stale)
        })
        .collect();
    const { assert!(120 * 3 * 3_309 > format::block::BLOCK_MAX) };
    let Content::Bind(mut fresh) = bind else {
        panic!()
    };
    fresh.binding.intent.replay_key = [9; 16];
    fresh.binding.op_id = proof::op_id(&story.genesis_id, &fresh.binding.intent);
    queue.push(wrap(one(Content::Bind(fresh))));
    let built = build(ended.state(), START + 3, &queue);
    assert_eq!(names(&built.checked), ["Height", "Prepare"]);
    assert!(built.left.values().all(Option::is_some));
}

/// Неверная по смыслу половина пары уходит, и другую исполняют без неё.
#[test]
fn a_lone_half_is_executed_alone() {
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 1, 9, 0);
    let request = story.request(client, Method::Submit, intent.source);
    let submit = story.submit(client, &intent, &request);
    let bound = build(&story.states["KA"], START + 1, &[submit]).checked;
    let bind = bound.block().body.records.as_slice()[1].content.clone();
    let Content::Bind(one) = &bind else { panic!() };
    // ABORT от комитета, который эту X не решает.
    let abort = Content::Outcome(Box::new(Outcome {
        op_id: one.binding.op_id.clone(),
        basis: Basis::Expired,
        height: n(1),
    }));
    let pair = [
        brought(&story, "KA", 0, bind),
        brought(&story, "KC", 0, abort),
    ];
    for order in [[0, 1], [1, 0]] {
        let list = order.map(|at| Candidate::Confirm(Box::new(pair[at].clone())));
        let built = build(&story.states["KB"], START + 2, &list);
        assert_eq!(names(&built.checked), ["Height", "Prepare"]);
        assert_eq!(built.left.len(), 1);
        let bytes = write(built.checked.block());
        valid(check(&story.states["KB"], &bytes));
    }
    let mut broken = pair[0].clone();
    broken.path.before[0] ^= 1;
    let list = [Candidate::Confirm(Box::new(broken))];
    let left = build(&story.states["KB"], START + 2, &list).left;
    assert_eq!(left[&0], Some(Fault::Rule(2, "путь до записи не сходится")));
}

/// Отказ одного подтверждения не заставляет собирать блок заново, если он ни на что не влиял.
#[test]
fn stale_confirmations_cost_one_pass() {
    let mut story = Story::new(1);
    let mut blocks = Vec::new();
    for block in 0..2 {
        let mut all = Vec::new();
        for replay in 0..40 {
            let (client, intent) = plain(&story, 1, 50, 40 * block + replay);
            let request = story.request(client, Method::Submit, intent.source);
            all.push(story.submit(client, &intent, &request));
            story.sent.push((client, intent, request));
        }
        let built = build(&story.states["KA"], START + 1 + block, &all).checked;
        story.send("KA", &built);
        story.states.insert("KA", built.state().clone());
        let confirms = story.waiting.remove("KB").unwrap().into_iter();
        let confirms = confirms.map(Box::new).map(Candidate::Confirm);
        blocks.push(confirms.collect::<Vec<_>>());
    }
    let taken = build(&story.states["KB"], START + 2, &blocks[0]).checked;
    // Честные стоят первыми: каждое новое начало исполняло бы их опять.
    blocks.reverse();
    let mut asked = 0;
    let mut caller = Caller {
        certified: Some(&|_| true),
        proceed: &mut || {
            asked += 1;
            Ok(())
        },
    };
    let built = taken.state();
    let built = built.build(n(START + 3), &blocks.concat(), &mut caller);
    let left = built.unwrap().left;
    assert!(left.keys().copied().eq(40..80));
    // Два сертификата, 80 входов и корень.
    assert_eq!(asked, 2 + 80 + 1);
}

/// Права с одним ожидаемым зачислением в корне ещё нет.
#[test]
fn a_right_appears_with_its_money() {
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 1, 9, 0);
    // Этого права нет в genesis, его ведёт KB.
    let recipient = [0x60; 32];
    let intent = Intent {
        recipient,
        ..intent
    };
    let request = story.request(client, Method::Submit, intent.source);
    let mut next = vec![story.submit(client, &intent, &request)];
    story.sent.push((client, intent, request));
    let key = Key::Balance(BalanceKey {
        position: Position {
            code: Funds,
            right: recipient,
        },
        name: BalanceName::Free,
    });
    for (committee, is_there) in [("KA", false), ("KB", false), ("KA", false), ("KB", true)] {
        story.time += 1;
        let built = build(&story.states[committee], story.time, &next).checked;
        story.send(committee, &built);
        story.states.insert(committee, built.state().clone());
        let to = if committee == "KA" { "KB" } else { "KA" };
        let sent = story.waiting.remove(to).unwrap_or_default().into_iter();
        next = sent.map(Box::new).map(Candidate::Confirm).collect();
        let state = &story.states["KB"];
        let proof = state.prove(key.clone()).unwrap();
        assert_eq!(proof::check_key(&proof, &key, &state.root()), Ok(()));
        let found = format!("{:?}", proof.end()).contains("Value(");
        assert_eq!(found, is_there);
    }
}

/// Источник и его сертификат: вход 3 берут только с функцией проверки и верным путём.
#[test]
fn a_foreign_record_needs_its_certificate() {
    type Spoil = fn(&mut Block);
    let [_, (state, block)] = two_blocks();
    let good = write(&Valid::new(block.clone()).unwrap());
    let with = |certified: Option<chain::Certified<'_>>| {
        let mut caller = Caller {
            certified,
            proceed: &mut || Ok(()),
        };
        rule(state.check(&good, &mut caller))
    };
    let refused = (2, "сертификат источника не проверен");
    assert_eq!(with(None), refused);
    assert_eq!(with(Some(&|_| false)), refused);
    let second = |b: &mut Block, spoil: fn(&mut Source)| {
        edit(&mut b.body.sources, |all| {
            let mut source = Source::clone(&all[0]);
            spoil(&mut source);
            all.push(Valid::new(source).unwrap());
        });
        edit(&mut b.body.entries, |all| {
            let Entry::Confirm(confirm) = all[0].clone() else {
                panic!()
            };
            let source = n(1);
            let confirm = format::block::Confirm { source, ..*confirm };
            all.insert(1, Entry::Confirm(Box::new(confirm)));
        });
    };
    let twice = spoiled(&block, |b| second(b, |_| ()));
    assert_eq!(rule(check(&state, &twice)), (2, "источник повторён"));
    // Тот же блок с сертификатом другого раунда — тоже повтор.
    let twice = spoiled(&block, |b| {
        second(b, |source| {
            source.certificate.round = n(1);
        });
    });
    assert_eq!(rule(check(&state, &twice)), (2, "источник повторён"));
    let swapped = spoiled(&block, |b| {
        second(b, |source| source.header.place.height = n(9));
        edit(&mut b.body.entries, |all| all.swap(0, 1));
    });
    assert_eq!(
        rule(check(&state, &swapped)),
        (2, "источники не по порядку")
    );
    let cases: [(&str, Spoil); 5] = [
        ("источник без входа", |b| {
            edit(&mut b.body.entries, |all| drop(all.remove(0)));
        }),
        ("нет такого источника", |b| {
            edit(&mut b.body.entries, |all| {
                let Entry::Confirm(confirm) = all[0].clone() else {
                    panic!()
                };
                all.push(Entry::Confirm(Box::new(format::block::Confirm {
                    source: n(1),
                    ..*confirm
                })));
            });
        }),
        ("путь до записи не сходится", |b| {
            edit(&mut b.body.entries, |all| {
                let Entry::Confirm(confirm) = &mut all[0] else {
                    panic!()
                };
                confirm.path.before[0] ^= 1;
            });
        }),
        ("путь до записи не сходится", |b| {
            edit(&mut b.body.sources, |all| {
                let mut source = Source::clone(&all[0]);
                source.certificate.block[0] ^= 1;
                all[0] = Valid::new(source).unwrap();
            });
        }),
        ("вход не дал записи", |b| {
            edit(&mut b.body.entries, |all| all.insert(1, all[0].clone()));
        }),
    ];
    for (why, spoil) in cases {
        assert_eq!(rule(check(&state, &spoiled(&block, spoil))), (2, why));
    }
}

/// Виды записей блока по порядку.
fn names(checked: &Checked) -> Vec<String> {
    let records = checked.block().body.records.as_slice().iter();
    let name = |content: String| content.split('(').next().unwrap().to_owned();
    records
        .map(|record| name(format!("{:?}", record.content)))
        .collect()
}

/// Перевод первого клиента KA клиенту KB.
fn plain(story: &Story, amount: u64, expiry: u64, replay: u64) -> (u8, Intent) {
    let who =
        |home| (NEW..SENDERS).find(|who| story.home(&story.rights[usize::from(*who)]) == home);
    let (client, recipient) = (who("KA").unwrap(), who("KB").unwrap());
    let mut replay_key = [0; 16];
    replay_key[8..].copy_from_slice(&replay.to_be_bytes());
    let intent = Intent {
        chain_id: label("TESTNET"),
        intent_v: Version,
        kind: Kind::Transfer,
        source: story.rights[usize::from(client)],
        recipient: story.rights[usize::from(recipient)],
        amount: n(amount),
        expiry: n(expiry),
        replay_key,
        fee_limit: n(0),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version,
    };
    (client, intent)
}

/// Порядок записей: высота, итоги по сроку по возрастанию X и не больше 256, затем входы.
/// Сборка и проверка идут одним кодом, поэтому ответ здесь записан отдельно.
#[test]
fn deadlines_come_before_entries() {
    const ALL: u64 = 257;
    let mut story = Story::new(1);
    let mut ask = |expiry, replay| {
        let (client, intent) = plain(&story, 1, expiry, replay);
        let request = story.request(client, Method::Submit, intent.source);
        let op_id = write(&proof::op_id(&story.genesis_id, &intent));
        (op_id, story.submit(client, &intent, &request))
    };
    let (mut ids, mut waiting): (Vec<_>, Vec<_>) = (0..ALL).map(|replay| ask(5, replay)).unzip();
    let (late, last) = (ask(20, ALL).1, ask(20, ALL + 1).1);
    ids.sort();
    let mut state = story.states["KA"].clone();
    let mut step = |candidates: &[Candidate]| {
        let built = build(&state, START + state.height() + 1, candidates);
        state = built.checked.state().clone();
        built
    };
    for _ in 1..=4 {
        let built = step(&waiting);
        assert!(built.left.values().all(Option::is_none));
        waiting = built.left.keys().map(|at| waiting[*at].clone()).collect();
    }
    assert!(waiting.is_empty());
    let entry = ["Bind", "Prepare", "Evidence"];
    // Срок 5: на высоте 5 он ещё не прошёл.
    let fifth = step(&[late]).checked;
    assert_eq!(names(&fifth), [&["Height"][..], &entry].concat());
    let sixth = step(&[last]).checked;
    let ended = ["Outcome", "Apply"].repeat(256);
    assert_eq!(names(&sixth), [&["Height"][..], &ended, &entry].concat());
    let seventh = step(&[]).checked;
    assert_eq!(names(&seventh), ["Height", "Outcome", "Apply"]);
    let records = [&sixth, &seventh].map(|one| one.block().body.records.as_slice().to_vec());
    let found: Vec<_> = records
        .concat()
        .iter()
        .filter_map(|record| match &record.content {
            Content::Outcome(result) => Some(write(&result.op_id)),
            _ => None,
        })
        .collect();
    assert_eq!(found, ids);
}

/// Привязка и ABORT одной X в одном блоке: записей у привязки нет, у итога одна, в любом порядке.
#[test]
fn a_binding_beside_its_abort_is_silent() {
    let mut story = Story::new(1);
    let (client, intent) = plain(&story, 5_000, 9, 0);
    let request = story.request(client, Method::Submit, intent.source);
    let submit = story.submit(client, &intent, &request);
    story.sent.push((client, intent, request));
    let built = build(&story.states["KA"], START + 1, &[submit]).checked;
    let all = ["Height", "Bind", "Refuse", "Evidence", "Outcome", "Apply"];
    assert_eq!(names(&built), all);
    story.send("KA", &built);
    let mut waiting = story.waiting.remove("KB").unwrap();
    assert_eq!(waiting.len(), 2);
    for _ in 0..2 {
        waiting.reverse();
        let both = waiting.iter().cloned().map(Box::new);
        let both: Vec<_> = both.map(Candidate::Confirm).collect();
        let built = build(&story.states["KB"], START + 2, &both);
        assert!(built.left.is_empty(), "{:?}", built.left);
        assert_eq!(names(&built.checked), ["Height", "Apply"]);
        // Вторая такая же привязка лишняя.
        let bytes = spoiled(built.checked.block(), |block| {
            edit(&mut block.body.entries, |all| {
                let at = all.iter().position(|entry| match entry {
                    Entry::Confirm(one) => matches!(one.path.record.content, Content::Bind(_)),
                    _ => false,
                });
                all.push(all[at.unwrap()].clone());
            });
        });
        let answer = rule(check(&story.states["KB"], &bytes));
        assert_eq!(answer, (2, "вход не дал записи"));
    }
}

/// Рядом с COMMIT привязка даёт подготовку: молчит она только рядом с ABORT.
#[test]
fn a_binding_beside_its_commit_speaks() {
    let mut story = Story::new(1);
    let fresh = story.states["KB"].clone();
    let (client, intent) = plain(&story, 1, 9, 0);
    let request = story.request(client, Method::Submit, intent.source);
    let mut candidates = vec![story.submit(client, &intent, &request)];
    story.sent.push((client, intent, request));
    let mut both = Vec::new();
    for committee in ["KA", "KB", "KA"] {
        story.time += 1;
        let built = build(&story.states[committee], story.time, &candidates).checked;
        story.send(committee, &built);
        story.states.insert(committee, built.state().clone());
        let to = if committee == "KA" { "KB" } else { "KA" };
        let sent = story.waiting.remove(to).unwrap().into_iter();
        candidates = sent.map(Box::new).map(Candidate::Confirm).collect();
        assert_eq!(candidates.len(), 1);
        if to == "KB" {
            both.append(&mut candidates.clone());
        }
    }
    let built = build(&fresh, story.time, &both);
    assert!(built.left.is_empty(), "{:?}", built.left);
    assert_eq!(names(&built.checked), ["Height", "Prepare", "Apply"]);
}

/// Предел работы на каждом месте, где его спрашивают: «не проверен», а не «неверен». Потом тот же блок верен.
#[test]
fn a_lack_is_not_a_fault() {
    for (state, block) in two_blocks() {
        let bytes = write(&Valid::new(block).unwrap());
        let root = state.root();
        let mut places = 0;
        loop {
            let (mut asked, lack) = (0, [Lack::Memory, Lack::Time, Lack::Image][places % 3]);
            let mut caller = Caller {
                certified: Some(&|_| true),
                proceed: &mut || {
                    asked += 1;
                    if asked > places { Err(lack) } else { Ok(()) }
                },
            };
            match state.check(&bytes, &mut caller) {
                Answer::Unchecked(found) => assert_eq!(found, lack),
                Answer::Valid(_) => break,
                other => panic!("{other:?}"),
            }
            places += 1;
        }
        let mut caller = Caller {
            certified: None,
            proceed: &mut || Err(Lack::Time),
        };
        let built = state.build(n(START + 9_000), &[], &mut caller);
        assert!(matches!(built, Err(Answer::Unchecked(Lack::Time))));
        // Вход, две подписи, корень. У KB ещё источник и подтверждение.
        assert!(places >= 4, "{places}");
        assert_eq!(state.root(), root);
    }
}

/// Диск в памяти. Вызов с номером `fails` отказывает, после остановки отказывают и все следующие.
#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Files>>);

#[derive(Default)]
struct Files {
    files: BTreeMap<String, Vec<u8>>,
    calls: usize,
    fails: Option<usize>,
    /// Отказавший вызов успел сделать своё.
    is_done: bool,
    is_stop: bool,
}

impl Memory {
    fn call<T>(
        &self,
        act: impl FnOnce(&mut BTreeMap<String, Vec<u8>>) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut all = self.0.lock().unwrap();
        all.calls += 1;
        let (calls, error) = (all.calls, io::Error::other("опыт"));
        match all.fails {
            Some(at) if calls > at && all.is_stop => Err(error),
            Some(at) if calls == at => {
                if all.is_done {
                    act(&mut all.files)?;
                }
                Err(error)
            }
            _ => act(&mut all.files),
        }
    }
}

fn lost() -> io::Error {
    io::ErrorKind::NotFound.into()
}

impl Disk for Memory {
    fn list(&self) -> io::Result<Vec<String>> {
        self.call(|files| Ok(files.keys().cloned().collect()))
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        self.call(|files| files.get(name).cloned().ok_or_else(lost))
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.call(|files| {
            files.insert(name.into(), bytes.into());
            Ok(())
        })
    }

    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        self.call(|files| {
            let file = files.get_mut(name).ok_or_else(lost)?;
            let at = at as usize;
            file.resize(file.len().max(at + bytes.len()), 0);
            file[at..at + bytes.len()].copy_from_slice(bytes);
            Ok(())
        })
    }

    fn sync(&mut self, _: &str) -> io::Result<()> {
        self.call(|_| Ok(()))
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.call(|_| Ok(()))
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.call(|files| {
            let file = files.remove(from).ok_or_else(lost)?;
            files.insert(to.into(), file);
            Ok(())
        })
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.call(|files| files.remove(name).map(drop).ok_or_else(lost))
    }
}

const JOURNAL: Hash = [7; 32];

fn valid(answer: Answer) -> Checked {
    match answer {
        Answer::Valid(checked) => *checked,
        other => panic!("{other:?}"),
    }
}

/// Остановка и ошибка у каждого вызова диска при принятии. После запуска всё прежнее или всё новое.
#[test]
fn a_block_is_accepted_whole_or_not_at_all() {
    let [(state, block), _] = two_blocks();
    let first = build(&state, START + 1, &[]).checked;
    let quorum = certificate(first.block());
    let second = {
        let bytes = write(&Valid::new(block).unwrap());
        let mut block: Valid<Block> = format::read(&bytes).unwrap();
        // Тот же вход, но вторым блоком.
        let entry = block.body.entries.as_slice()[0].clone();
        let built = build(first.state(), START + 2_000, &[Candidate::Client(entry)]);
        block = built.checked.block().clone();
        assert_eq!(block.header.place.height.get(), 2);
        built.checked
    };
    let states = [first.state().clone(), second.state().clone()];
    let mut seen = [0; 2];
    for is_stop in [false, true] {
        for is_done in [false, true] {
            for at in 1.. {
                let disk = Memory::default();
                let node = Node::create(disk.clone(), JOURNAL, state.clone()).unwrap();
                let node = node.accept(Checked::clone(&first), quorum.clone()).unwrap();
                {
                    let mut all = disk.0.lock().unwrap();
                    all.fails = Some(all.calls + at);
                    (all.is_done, all.is_stop) = (is_done, is_stop);
                }
                let done = node.accept(Checked::clone(&second), certificate(second.block()));
                let was_called = {
                    let mut all = disk.0.lock().unwrap();
                    all.calls >= all.fails.take().unwrap()
                };
                let is_accepted = done.is_ok();
                drop(done);
                let node = Node::open(disk, Some(JOURNAL), state.clone()).unwrap();
                let height = node.state().height() as usize;
                let expected = &states[height - 1];
                assert_eq!(node.state().root(), expected.root());
                assert_eq!(node.state().parent(), expected.parent());
                assert_eq!(node.state().journal(), expected.journal());
                assert!(!is_accepted || height == 2);
                seen[height - 1] += 1;
                if !was_called {
                    assert!(is_accepted && at > 2, "{at}");
                    break;
                }
            }
        }
    }
    assert!(seen[0] > 0 && seen[1] > 4, "{seen:?}");
}

/// Чужой сертификат и блок не к месту состояния не меняют.
#[test]
fn only_the_next_block_is_accepted() {
    let [(state, _), _] = two_blocks();
    let first = build(&state, START + 1, &[]).checked;
    let second = build(first.state(), START + 2, &[]).checked;
    let node = || Node::create(Memory::default(), JOURNAL, state.clone()).unwrap();
    let quorum = certificate(second.block());
    assert!(node().accept(*first.clone(), quorum.clone()).is_err());
    assert!(node().accept(*second, quorum).is_err());
    let mut place = certificate(first.block());
    place.place.height = n(2);
    assert!(node().accept(*first.clone(), place).is_err());
    // Журнал другого начала не открывают, а время не идёт назад.
    let disk = Memory::default();
    let node = Node::create(disk.clone(), JOURNAL, state.clone()).unwrap();
    let quorum = certificate(first.block());
    drop(node.accept(*first.clone(), quorum).unwrap());
    let other = Story::new(1).states.remove("KB").unwrap();
    assert!(Node::open(disk, Some(JOURNAL), other).is_err());
    let late = caller_build(first.state(), START + 1);
    assert_eq!(rule(late.unwrap_err()), (3, "время не больше прежнего"));
}

const FOLDER: &str = "ORVION_CHAIN_TEST_FOLDER";

/// Второй процесс: читает файл опыта и блоки, ведёт журналы на диске и печатает, что получил.
#[test]
fn chain_process() {
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else {
        return;
    };
    let text = std::fs::read_to_string(folder.join("../experiment.txt")).unwrap();
    let blocks = std::fs::read_to_string(folder.join("../blocks.txt")).unwrap();
    let genesis = read_genesis(&text).unwrap();
    let starts = || {
        starts(&genesis)
            .into_iter()
            .map(|origin| State::new(origin).unwrap())
    };
    let path = |state: &State| folder.join(state.committee().as_str());
    let mut nodes: BTreeMap<String, Node<Dir>> = starts()
        .map(|state| {
            let disk = Dir::create(&path(&state)).unwrap();
            let name = state.committee().as_str().to_owned();
            (name, Node::create(disk, JOURNAL, state).unwrap())
        })
        .collect();
    for (at, line) in blocks.lines().enumerate() {
        if at == blocks.lines().count() / 2 {
            // Перезапуск посреди опыта.
            nodes.clear();
            for state in starts() {
                let disk = Dir::open(&path(&state)).unwrap();
                let name = state.committee().as_str().to_owned();
                nodes.insert(name, Node::open(disk, Some(JOURNAL), state).unwrap());
            }
        }
        let (name, bytes) = line.split_once(' ').unwrap();
        let node = nodes.remove(name).unwrap();
        let checked = valid(check(node.state(), &unhex(bytes)));
        let quorum = certificate(checked.block());
        let node = node.accept(checked, quorum).unwrap();
        println!("итог {}", told(node.state()));
        nodes.insert(name.to_owned(), node);
    }
}

fn told(state: &State) -> String {
    format!(
        "{} {} {} {} {}",
        state.committee().as_str(),
        state.height(),
        hex(state.parent()),
        hex(&state.root()),
        hex(state.journal())
    )
}

fn unhex(text: &str) -> Vec<u8> {
    let digit = |at| u8::from_str_radix(&text[at..at + 2], 16).unwrap();
    (0..text.len()).step_by(2).map(digit).collect()
}

/// Своя пустая папка теста. Её удаляет конец значения.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("orvion-chain-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Два процесса с разными каталогами и одним файлом опыта: ID, корни и хеши журнала каждой высоты равны.
#[test]
fn two_processes_agree() {
    let mut story = Story::new(3);
    story.run(6, 10);
    let folder = Folder::new();
    std::fs::write(folder.0.join("experiment.txt"), experiment()).unwrap();
    std::fs::write(folder.0.join("blocks.txt"), &story.out).unwrap();
    let start = |name: &str| {
        let own = folder.0.join(name);
        std::fs::create_dir(&own).unwrap();
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "chain_process", "--nocapture"])
            .env(FOLDER, own)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let both = ["один", "два"].map(start);
    let both = both.map(|child| {
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        let told = |line: &str| line.split_once("итог ").map(|(_, told)| told.to_owned());
        text.lines().filter_map(told).collect::<Vec<_>>()
    });
    assert_eq!(both[0].len(), 40);
    assert_eq!(both[0], both[1]);
    for state in story.states.values() {
        assert!(both[0].contains(&told(state)));
    }
}

/// Каждое поле файла меняет genesis ID, примечания и пустые строки — нет.
#[test]
fn every_field_of_the_file_changes_the_genesis() {
    let text = experiment() + &plans();
    let id = |text: &str| genesis_id(&read_genesis(text).unwrap());
    let first = id(&text);
    assert_eq!(
        id(&format!(
            "[узлы]\nчто угодно\n{text}\n\n# конец\n[потом]\nсеть X\n"
        )),
        first
    );
    let key = text
        .lines()
        .find(|line| line.starts_with("валидатор"))
        .unwrap();
    let fields: Vec<_> = key.split(' ').collect();
    // Замена первого вхождения: вес, оператор, ключ голоса, ключ узла, второй ключ узла.
    let other = "ab".repeat(1_952);
    let member = |place: usize, value: &str| {
        let mut fields = fields.clone();
        fields[place] = value;
        text.replacen(key, &fields.join(" "), 1)
    };
    let mut seen = vec![
        text.replacen("сеть TESTNET", "сеть OTHER", 1),
        text.replacen(&format!("время {START}"), "время 5", 1),
        text.replacen("REG", "REGISTRY", 2),
        member(2, "9"),
        member(3, "OTHER"),
        member(4, &other),
        member(5, &other),
        text.replacen(key, &format!("{key} {other}"), 1),
        // Граница строк карты, комитет строки, право и сумма, план: вид, комитет, номер, состав.
        text.replace(
            &format!("0155{}", "00".repeat(31)),
            &format!("0156{}", "00".repeat(31)),
        ),
        text.replacen(
            &format!("{} KA\n", edge(0x55)),
            &format!("{} KC\n", edge(0x55)),
            1,
        ),
        text.replacen(" 1000\n", " 1001\n", 1),
        text.replacen("план состав KA 1", "план состав KA 2", 1),
        text.replacen("план состав KA 1", "план состав KB 1", 1),
        text.replacen("план перенос KD 1", "план перенос KE 1", 1),
        experiment(),
    ];
    let right = text
        .lines()
        .find(|line| line.starts_with("остаток"))
        .unwrap();
    seen.push(text.replacen(right, &format!("остаток TEST {} 1000", "01".repeat(32)), 1));
    let mut ids: Vec<_> = seen.iter().map(|text| id(text)).chain([first]).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), seen.len() + 1);
}

fn edge(at: u8) -> String {
    format!("01{at:02x}{}", "00".repeat(31))
}

/// Смена состава KA и перенос в новый комитет KD.
fn plans() -> String {
    let members = |name: &str| {
        (0..4).fold(String::new(), |out, place| {
            let key = |kind: &str| {
                hex(&format::hash(0, format!("{name} {kind}{place}").as_bytes())).repeat(61)
            };
            out + &format!("валидатор TEST 1 NEW{place} {} {}\n", key("v"), key("n"))
        })
    };
    format!(
        "план состав KA 1\n{}план перенос KD 1\n{}",
        members("KA next"),
        members("KD")
    )
}

/// Неверный файл: номер строки и причина или вид отказа genesis.
#[test]
fn a_wrong_file_is_refused() {
    let text = experiment();
    let lines: Vec<_> = text.lines().collect();
    let at = |start: &str| {
        lines
            .iter()
            .position(|line| line.starts_with(start))
            .unwrap()
            + 1
    };
    let (member, row, grant) = (at("валидатор"), at("карта"), at("остаток"));
    let refused = |text: &str| read_genesis(text).unwrap_err();
    for (from, to, line, why) in [
        ("TEST 1 OP0", "1 OP0", member, "нет пометки TEST"),
        ("остаток TEST", "остаток", grant, "нет пометки TEST"),
        (
            "TEST 1 OP0",
            "TEST 01 OP0",
            member,
            "не число или вне предела",
        ),
        (
            "TEST 1 OP0",
            "TEST 0 OP0",
            member,
            "не число или вне предела",
        ),
        (
            "TEST 1 OP0",
            "TEST +1 OP0",
            member,
            "не число или вне предела",
        ),
        ("TEST 1 OP0", "TEST 1 op0", member, "не метка"),
        (
            "TEST 1 OP0",
            "TEST  1 OP0",
            member,
            "не хватает поля или лишний пробел",
        ),
        ("карта 00", "карта 0", row, "длина байтов не та"),
        (
            "карта 00",
            "карта 0G",
            row,
            "не строчные шестнадцатеричные цифры",
        ),
        (
            "карта 00",
            "карта 0A",
            row,
            "не строчные шестнадцатеричные цифры",
        ),
        ("карта 00", "карта 0000", row, "длина байтов не та"),
        (" KA\nкарта", " KA 1\nкарта", row, "лишнее поле"),
        ("реестр REG", "", at("реестр") + 2, "ждали строку «реестр»"),
        (
            "остаток",
            "комитет KZ\nостаток",
            grant,
            "строка не на месте",
        ),
        ("[genesis]", "[иначе]", 0, "нет раздела [genesis]"),
    ] {
        assert!(text.contains(from), "{from}");
        let found = refused(&text.replacen(from, to, 1));
        assert_eq!(found, Wrong::Line(line, why), "{from} → {to}");
    }
    assert_eq!(
        refused(&format!("{text}{text}")),
        Wrong::Line(0, "второй раздел [genesis]")
    );
    let plan = format!("{text}план другой KA 1\n");
    assert_eq!(refused(&plan), Wrong::Line(lines.len() + 1, "не вид плана"));
    // Порядок и связи проверяет формат.
    let swapped = text.replacen("комитет KA", "комитет KZ", 1);
    assert_eq!(refused(&swapped), Wrong::Genesis(format::Refusal::Order));
    let registry = text.replacen("реестр REG", "реестр NONE", 1);
    assert_eq!(refused(&registry), Wrong::Genesis(format::Refusal::Link));
    let few = text.replacen(lines[member - 1], "", 1);
    assert_eq!(refused(&few), Wrong::Genesis(format::Refusal::Limit));
}

/// Реестр начинает со своих ключей, у комитета денег их нет. Сжигание есть у каждого.
#[test]
fn the_registry_starts_with_its_keys() {
    let story = Story::new(1);
    let nothing = || format::record::Nothing {};
    let of = |name| format::registry::OfCommittee {
        committee: label(name),
    };
    for (name, state) in &story.states {
        let is_registry = *name == "REG";
        for (key, is_there) in [
            (Key::Committee(of("KA")), is_registry),
            (Key::Committee(of("REG")), is_registry),
            (Key::Registry(nothing()), is_registry),
            (Key::Map(nothing()), is_registry),
            (Key::Plan(of("KA")), false),
            (Key::Burned(nothing()), true),
        ] {
            let proof = state.prove(key.clone()).unwrap();
            assert_eq!(proof::check_key(&proof, &key, &state.root()), Ok(()));
            let found = matches!(proof.end(), end if format!("{end:?}").contains("Value("));
            assert_eq!(found, is_there, "{name} {key:?}");
        }
    }
    // Чужое право этот комитет не доказывает.
    let right = *story
        .rights
        .iter()
        .find(|right| story.home(right) == "KB")
        .unwrap();
    let position = Position { code: Funds, right };
    let key = Key::Balance(BalanceKey {
        position,
        name: BalanceName::Free,
    });
    assert!(story.states["KA"].prove(key.clone()).is_none());
    assert!(story.states["KB"].prove(key).is_some());
}

/// Время полного пересчёта корня. Замер: cargo test --release -p chain root_time -- --nocapture
#[test]
fn root_time() {
    let genesis = read_genesis(&experiment()).unwrap();
    for pairs in [10_000_u64, 100_000] {
        let mut origin = starts(&genesis).remove(0);
        // Пять остатков у права, сжигание отдельно. Права KA начинаются с байта меньше 55.
        origin.grants = (0..pairs / 5)
            .map(|number| {
                let mut right = format::hash(0, &number.to_be_bytes());
                right[0] %= 0x55;
                (right, 1)
            })
            .collect();
        let state = State::new(origin).unwrap();
        let mut times: Vec<_> = (0..11)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(state.root());
                start.elapsed()
            })
            .collect();
        times.sort();
        println!(
            "пар {pairs}: медиана {:?}, наибольшее {:?}",
            times[5], times[10]
        );
    }
}
