//! Таблицы состояний A07 и примеры N01–N10, N19–N21: ответы основания и проверки — готовый вход.

use crate::{
    Action, Change, Committee, Deed, Event, FAR, HeadReply, NEAR, Node, Order, PAUSE, PERIOD,
    PartReply, REPLY, STALL, State, Voter, step,
};
use std::collections::BTreeMap;
use std::time::Duration;
use time::Reading;
use types::Label;

const A07: &str = include_str!("../../../../docs/d3/a07-network.md");
const STATES: [(State, &str); 6] = [
    (State::Unset, "Не настроен"),
    (State::Seeking, "Ищет пиров"),
    (State::Checking, "Проверяет основание"),
    (State::CatchingUp, "Догоняет"),
    (State::Ready, "Готов"),
    (State::Stopped, "Остановлен"),
];

/// Строки таблицы после якоря, без шапки.
fn table(anchor: &str) -> Vec<Vec<String>> {
    let (_, rest) = A07.split_once(&format!("<a id=\"{anchor}\"></a>")).unwrap();
    let lines: Vec<&str> = rest
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .collect();
    let cells = |line: &&str| -> Vec<String> {
        let line = line.trim_matches('|');
        line.split('|').map(|cell| plain(cell.trim())).collect()
    };
    let head = cells(&lines[0]);
    let names: Vec<&str> = STATES.iter().map(|(_, name)| *name).collect();
    assert_eq!(head[1..], names);
    lines[2..].iter().map(cells).collect()
}

/// Текст без ссылок.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, link)) = rest.split_once('[') {
        let (name, tail) = link.split_once("](").unwrap();
        out.push_str(before);
        out.push_str(name);
        rest = tail.split_once(')').unwrap().1;
    }
    out + rest
}

/// Что делает узел по словам клетки. Незнакомые слова — отказ теста.
fn deeds(words: &str) -> &'static [Deed] {
    use Deed::{AskHeads, AskParts, Close, Exclude, StartPoll, Tell};
    match words {
        "Сохранить ID и адреса" => &[Tell(Order::SaveNetwork)],
        "Добавить адреса" => &[Tell(Order::AddAddresses)],
        "Отказ" => &[Tell(Order::RefuseNetwork)],
        "Добавить пира, спросить его головы" => &[AskHeads],
        "Закрыть сеанс, исключить адрес" => &[Close, Exclude],
        "Закрыть сеанс, адрес сохранить" | "Отбросить часть, закрыть сеанс" => {
            &[Close]
        }
        "Отбросить часть, закрыть сеанс, взять у другого пира" => {
            &[Close, AskParts]
        }
        "Новая запись адреса" => &[Tell(Order::PublishAddress)],
        "Сохранить точку, начать опрос" => {
            &[Tell(Order::SavePoint), StartPoll]
        }
        "Сохранить точку" | "Точку сохранить" => {
            &[Tell(Order::SavePoint)]
        }
        "Запросить другие источники" => &[Tell(Order::AskSources)],
        "Сохранить обе точки" => &[Tell(Order::SavePoints)],
        "Сохранить обе ветки" => &[Tell(Order::SaveBranches)],
        "Сохранить часть, обновить точку" => &[Tell(Order::SavePart)],
        "Начать опрос" | "Начать опрос о нём" | "Начать опрос, если общий не идёт" => {
            &[StartPoll]
        }
        "Искать пиров из другого списка" => &[Tell(Order::SeekPeers)],
        "Показать давность, искать пиров из другого списка" => {
            &[Tell(Order::ShowAge), Tell(Order::SeekPeers)]
        }
        "Спросить другого" | "Запросить части" => &[AskParts],
        "Сохранить оба" => &[Tell(Order::SaveBoth)],
        "Отбросить, сохранить как свидетельство, закрыть сеанс" => {
            &[Tell(Order::SaveEvidence), Close]
        }
        "После противоречия обе спорные ветки перевести в архив, пару отметить разобранной" => {
            &[Tell(Order::Archive)]
        }
        // Пояснения: нового действия в них нет.
        "Для другой сети нужны отдельные данные"
        | "Добавить пира"
        | "Проверенную историю сохранить"
        | "Запись не публиковать"
        | "Причина сохранена"
        | "Не принимать: основания ещё нет"
        | "При проверке нужна внешняя точка"
        | "Нужна внешняя точка"
        | "Запомнить"
        | "Роль в нём ждёт, остальные продолжаются"
        | "Не опрашивать: основания ещё нет"
        | "Частей не просить: основания ещё нет"
        | "Роль в нём ждёт «Готов»"
        | "Роль в нём больше не ждёт"
        | "Комитет не догнан"
        | "Комитет не догнан, роль в нём ждёт"
        | "Историю до границы сохранить"
        | "Годится только внешняя точка после разбора"
        | "После смены версии своя точка сохраняется" => &[],
        _ => panic!("незнакомые слова клетки: {words}"),
    }
}

/// Начало строки A07 и её событие. Первые восемь — первая таблица.
const ROWS: [(&str, Change); 30] = [
    ("Оператор подтвердил genesis ID", Change::SameNetwork),
    ("Оператор указал другой genesis ID", Change::OtherNetwork),
    ("Установлен сеанс", Change::Session),
    ("Пир назвал другой genesis ID", Change::Foreign),
    ("Нет общей версии", Change::NoVersion),
    ("Потерян последний пир", Change::LastPeerLost),
    ("Сменился собственный адрес", Change::Address),
    ("Перезапуск процесса", Change::Restarted),
    ("Точки достаточно", Change::Enough),
    ("Точки недостаточно", Change::Lacking),
    ("Источники назвали разные", Change::SourcesDisagree),
    ("Достаточная внешняя точка или", Change::Diverged),
    ("Верное восстановление реестра", Change::Restored),
    ("Своя точка стала старше", Change::Stale),
    ("Часть истории верна", Change::PartValid),
    ("Часть истории или снимка неверна", Change::PartWrong),
    ("Роли понадобился ещё один", Change::Needed),
    ("Прошёл период опроса", Change::PollDue),
    (
        "Конец опроса или принятая часть: реестр",
        Change::RegistryCaughtUp,
    ),
    (
        "Конец опроса или принятая часть: догнан другой",
        Change::OtherCaughtUp,
    ),
    ("Опрос завершён, голову", Change::Unproven),
    ("Пир не ответил за срок", Change::Silent),
    (
        "Пир доказал голову комитета, она выше головы узла в нём, но не больше",
        Change::HeadNear,
    ),
    ("Пир доказал голову реестра", Change::RegistryFar),
    ("Пир доказал голову другого комитета", Change::OtherFar),
    ("Голова хотя бы одного комитета не растёт", Change::Stalled),
    ("Новое противоречие", Change::Conflict),
    ("Другое подтверждение противоречит", Change::OldConflict),
    ("Проверенная история или точка двух", Change::UnknownVersion),
    ("Оператор устранил причину", Change::Resumed),
];

#[test]
fn every_cell_matches_a07() {
    let first = table("node-table-1");
    let second = table("node-table-2");
    assert_eq!((first.len(), second.len()), (8, 22));
    let mut count = 0;
    for (cells, (name, change)) in first.iter().chain(&second).zip(ROWS) {
        assert!(cells[0].starts_with(name), "{} — {name}", cells[0]);
        assert_eq!(cells.len(), 7, "{name}");
        for ((state, column), cell) in STATES.iter().zip(&cells[1..]) {
            count += 1;
            let mut words = cell.split(". ");
            let named = words.next().unwrap();
            let expected = if named.starts_with("Невозможно: ") {
                assert_eq!(words.next(), None, "{name}, {column}");
                None
            } else if named == "То же" {
                Some(*state)
            } else {
                let found = STATES.iter().find(|(_, other)| *other == named);
                Some(
                    found
                        .unwrap_or_else(|| panic!("{name}, {column}: {named}"))
                        .0,
                )
            };
            let expected = expected.map(|next| (next, words.flat_map(deeds).copied().collect()));
            let got = step(*state, change)
                .ok()
                .map(|(next, deeds)| (next, deeds.to_vec()));
            assert_eq!(got, expected, "{name}, {column}");
        }
    }
    assert_eq!(count, 30 * 6);
}

#[test]
fn numbers_match_n1() {
    let (_, rest) = A07.split_once("<a id=\"n1\"></a>").unwrap();
    let number = |name: &str| {
        let row = rest
            .lines()
            .find(|line| line.starts_with(&format!("| {name} |")))
            .unwrap();
        row.split('|').nth(2).unwrap().trim()
    };
    let seconds = |time: Duration| format!("{} с", time.as_secs());
    assert_eq!(number("Срок ответа"), seconds(REPLY));
    assert_eq!(number("Порог «голова не растёт»"), seconds(STALL));
    assert_eq!(
        number("Период опроса"),
        format!("{} после завершения прежнего", seconds(PERIOD))
    );
    let pause = format!("{}, удвоение до {}", seconds(PAUSE[0]), seconds(PAUSE[1]));
    assert_eq!(number("Пауза повтора"), pause);
    assert_eq!(
        number("Порог готовности"),
        format!("{NEAR} высот в каждом комитете")
    );
    assert_eq!(
        number("Порог отставания"),
        format!("{FAR} высот в любом комитете")
    );
}

const G: [u8; 32] = [7; 32];
const SECOND: Duration = Duration::from_secs(1);

/// Узел, его счётчик и вопросы, на которые ещё не ответили.
struct Life {
    node: Node,
    now: Reading,
    heads: BTreeMap<(u64, Committee), u64>,
    parts: BTreeMap<Committee, (u64, u64, u64)>,
}

fn reading(seconds: u64) -> Reading {
    Reading {
        count: Duration::from_secs(seconds),
        slept: Duration::ZERO,
        system: Duration::ZERO,
    }
}

fn other(name: &str) -> Committee {
    Committee::Other(Label::new(name).unwrap())
}

fn s() -> Committee {
    other("S")
}

use Committee::Registry;

impl Life {
    fn new() -> Self {
        Self {
            node: Node::new(reading(1_000), None, false, 0),
            now: reading(1_000),
            heads: BTreeMap::new(),
            parts: BTreeMap::new(),
        }
    }

    /// Узел «Догоняет» с пирами 1..=`peers`, своей головой реестра `own` и открытым опросом.
    fn catching_up(peers: u64, own: u64) -> Self {
        let mut life = Self::new();
        life.node = Node::new(life.now, Some(G), false, own);
        for peer in 1..=peers {
            life.send(Event::Session { peer });
        }
        life.send(Event::Enough { height: 0 });
        assert_eq!(life.state(), State::CatchingUp);
        life
    }

    /// Узел «Готов»: пиры доказали его собственную голову.
    fn ready(peers: u64, own: u64) -> Self {
        let mut life = Self::catching_up(peers, own);
        life.answer_all(&Registry, HeadReply::Proven(own));
        assert_eq!(life.state(), State::Ready);
        life
    }

    fn state(&self) -> State {
        self.node.state()
    }

    fn send(&mut self, event: Event) -> Vec<Action> {
        let (actions, result) = self.node.handle(self.now, event);
        result.unwrap();
        for action in &actions {
            match action.clone() {
                Action::AskHead {
                    peer,
                    question,
                    committee,
                } => {
                    self.heads.insert((peer, committee), question);
                }
                Action::AskPart {
                    peer,
                    question,
                    committee,
                    from,
                } => {
                    self.parts.insert(committee, (peer, question, from));
                }
                Action::Close { peer } => {
                    self.heads.retain(|(other, _), _| *other != peer);
                    self.parts.retain(|_, (other, ..)| *other != peer);
                }
                _ => {}
            }
        }
        actions
    }

    fn pass(&mut self, time: Duration) -> Vec<Action> {
        self.now.count += time;
        self.send(Event::Tick)
    }

    fn head(&mut self, peer: u64, committee: &Committee, reply: HeadReply) -> Vec<Action> {
        let question = self.heads.remove(&(peer, committee.clone())).unwrap();
        self.send(Event::Head {
            peer,
            question,
            reply,
        })
    }

    fn answer_all(&mut self, committee: &Committee, reply: HeadReply) -> Vec<Action> {
        let peers: Vec<u64> = self
            .heads
            .keys()
            .filter(|(_, other)| other == committee)
            .map(|(peer, _)| *peer)
            .collect();
        peers
            .into_iter()
            .flat_map(|peer| self.head(peer, committee, reply))
            .collect()
    }

    fn part(&mut self, committee: &Committee, reply: PartReply) -> Vec<Action> {
        let (peer, question, _) = self.parts.remove(committee).unwrap();
        self.send(Event::Part {
            peer,
            question,
            reply,
        })
    }

    /// Кого и с какой высоты просят часть.
    fn asked(&self, committee: &Committee) -> Option<(u64, u64)> {
        self.parts
            .get(committee)
            .map(|(peer, _, from)| (*peer, *from))
    }

    fn need(&mut self, name: &str, own: u64) -> Vec<Action> {
        self.send(Event::Needed {
            committee: Label::new(name).unwrap(),
            own,
            named: own > 0,
        })
    }
}

fn polls(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| matches!(action, Action::AskHead { .. }))
        .count()
}

const SEEK: Action = Action::Do(Order::SeekPeers);

#[test]
fn n01_first_entry() {
    let mut life = Life::new();
    assert_eq!(life.state(), State::Unset);
    assert_eq!(
        life.send(Event::Network(G)),
        [Action::Do(Order::SaveNetwork)]
    );
    assert_eq!(life.state(), State::Seeking);
    assert_eq!(life.send(Event::Session { peer: 1 }), []);
    assert_eq!(life.state(), State::Checking);
    let actions = life.send(Event::Enough { height: 0 });
    assert_eq!(actions[0], Action::Do(Order::SavePoint));
    assert_eq!((polls(&actions), life.state()), (1, State::CatchingUp));
    // Часть приходит в ответ на доказанную голову.
    life.head(1, &Registry, HeadReply::Proven(40));
    assert_eq!(life.asked(&Registry), Some((1, 1)));
    assert_eq!(
        life.part(&Registry, PartReply::Valid(10))[0],
        Action::Do(Order::SavePart)
    );
    assert_eq!(life.state(), State::CatchingUp);
    life.part(&Registry, PartReply::Valid(40));
    assert_eq!(
        (life.state(), life.node.own(&Registry)),
        (State::Ready, Some(40))
    );
}

#[test]
fn n02_n04_n06_basis_is_a_ready_answer() {
    let mut life = Life::new();
    life.send(Event::Network(G));
    life.send(Event::Session { peer: 1 });
    // N02 а, г–ж, и. N04 б, г, е, ж. N06 д. N20 · 1, 5.
    assert_eq!(life.send(Event::Lacking), [Action::Do(Order::AskSources)]);
    assert_eq!(life.state(), State::Checking);
    // N02 б, з, к. N04 а, в, д, з: голова — высота точки.
    let mut entered = Life {
        node: life.node.clone(),
        ..Life::new()
    };
    entered.send(Event::Enough { height: 1_990 });
    assert_eq!(entered.state(), State::CatchingUp);
    assert_eq!(entered.node.own(&Registry), Some(1_990));
    // N04 к, л.
    let actions = entered.send(Event::Diverged);
    assert_eq!(actions[0], Action::Close { peer: 1 });
    assert_eq!(actions[1..], [Action::Do(Order::SaveBranches)]);
    assert_eq!(entered.state(), State::Stopped);
    // N02 в.
    let actions = life.send(Event::SourcesDisagree);
    assert_eq!(actions[1..], [Action::Do(Order::SavePoints)]);
    assert_eq!(life.state(), State::Stopped);
    // N05 б, N06 б.
    let mut life = Life::ready(1, 500);
    assert_eq!(life.send(Event::Stale), []);
    assert_eq!(life.state(), State::Checking);
    assert!(!life.node.may_work(&Registry));
    // N06 в.
    life.send(Event::Enough { height: 500 });
    assert_eq!(life.state(), State::CatchingUp);
}

#[test]
fn n03_foreign_network() {
    let mut life = Life::new();
    life.send(Event::Network(G));
    let gone = [Action::Close { peer: 3 }, Action::Exclude { peer: 3 }];
    assert_eq!(life.send(Event::Foreign { peer: 3 }), gone);
    assert_eq!(life.state(), State::Seeking);

    let mut life = Life::ready(2, 500);
    assert_eq!(
        life.send(Event::Network([8; 32])),
        [Action::Do(Order::RefuseNetwork)]
    );
    assert_eq!(
        life.send(Event::Network(G)),
        [Action::Do(Order::AddAddresses)]
    );
    assert_eq!(life.send(Event::Foreign { peer: 3 }), gone);
    assert_eq!(
        life.send(Event::NoVersion { peer: 4 }),
        [Action::Close { peer: 4 }]
    );
    assert_eq!(life.state(), State::Ready);
    // Чужим оказался и последний свой пир.
    life.send(Event::Gone { peer: 1 });
    life.send(Event::Foreign { peer: 2 });
    assert_eq!(life.state(), State::Seeking);
}

#[test]
fn n07_conflict() {
    let mut life = Life::ready(2, 500);
    let closed = [Action::Close { peer: 1 }, Action::Close { peer: 2 }];
    let actions = life.send(Event::Conflict);
    assert_eq!(actions[..2], closed);
    assert_eq!(actions[2..], [Action::Do(Order::SaveBoth)]);
    assert_eq!(life.state(), State::Stopped);
    assert!(!life.node.may_work(&Registry));
    // Перезапуск.
    life.node = Node::new(life.now, Some(G), true, 500);
    assert_eq!(life.state(), State::Stopped);
    assert_eq!(life.send(Event::Resumed), [Action::Do(Order::Archive)]);
    assert_eq!(life.state(), State::Seeking);
    life.send(Event::Session { peer: 3 });
    life.send(Event::Lacking);
    assert_eq!(life.state(), State::Checking);
    life.send(Event::Enough { height: 510 });
    assert_eq!(life.state(), State::CatchingUp);
}

#[test]
fn n08_lag() {
    // а, б.
    let mut life = Life::ready(2, 500);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(560));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::Ready, Some((1, 501)))
    );
    // Общий опрос уже идёт: второй не начинают.
    assert_eq!(polls(&life.head(2, &Registry, HeadReply::Proven(650))), 0);
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::CatchingUp, Some((1, 501)))
    );
    // Ровно порог отставания — ещё «Готов».
    let mut life = Life::ready(1, 500);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(500 + FAR));
    assert_eq!(life.state(), State::Ready);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(501 + FAR));
    assert_eq!(life.state(), State::CatchingUp);
    // в: названная высота — пропуск.
    let mut life = Life::ready(1, 500);
    life.pass(PERIOD);
    assert_eq!(life.head(1, &Registry, HeadReply::Unproven), [SEEK]);
    assert_eq!((life.state(), life.asked(&Registry)), (State::Ready, None));
    // г.
    let mut life = Life::ready(2, 500);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(501));
    assert_eq!(
        life.part(&Registry, PartReply::Wrong)[0],
        Action::Close { peer: 1 }
    );
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::Ready, Some((2, 501)))
    );
    // д, и.
    let mut life = Life::ready(2, 500);
    let evidence = [Action::Do(Order::SaveEvidence), Action::Close { peer: 1 }];
    assert_eq!(life.send(Event::OldConflict { peer: 1 }), evidence);
    assert_eq!(life.state(), State::Ready);
    // е.
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(503));
    assert_eq!(life.state(), State::CatchingUp);
    life.pass(REPLY);
    assert_eq!(life.state(), State::Ready);
    // ж.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(10_500));
    life.part(&Registry, PartReply::Valid(504));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::CatchingUp, Some((1, 505)))
    );
    // з.
    let mut life = Life::catching_up(2, 500);
    assert_eq!(life.answer_all(&Registry, HeadReply::Overloaded), [SEEK]);
    assert_eq!(life.state(), State::CatchingUp);
    // н.
    let mut life = Life::ready(1, 500);
    life.send(Event::Restored);
    assert_eq!(life.state(), State::Stopped);
}

#[test]
fn n08_growing_network() {
    // к.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(550));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::CatchingUp, Some((1, 501)))
    );
    life.part(&Registry, PartReply::Valid(544));
    assert_eq!(life.state(), State::CatchingUp);
    life.part(&Registry, PartReply::Valid(550 - NEAR));
    assert_eq!(life.state(), State::Ready);
    life.part(&Registry, PartReply::Valid(550));
    assert_eq!(life.asked(&Registry), None);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(552));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::Ready, Some((1, 551)))
    );
    // л.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(510));
    assert_eq!(life.state(), State::CatchingUp);
    life.pass(SECOND);
    life.part(&Registry, PartReply::Valid(510));
    assert_eq!(life.state(), State::Ready);
}

#[test]
fn n08_silent_sessions_do_not_hold_the_poll() {
    let mut life = Life::catching_up(1, 500);
    life.send(Event::Session { peer: 2 });
    life.head(1, &Registry, HeadReply::Proven(503));
    // Второй пришёл после начала опроса, его не ждут.
    assert_eq!(life.state(), State::Ready);

    let mut life = Life::ready(1, 500);
    let (mut waited, mut stranger) = (Duration::ZERO, 2);
    for second in 0..600 {
        if second % 25 == 0 {
            life.send(Event::Session { peer: stranger });
            stranger += 1;
        }
        let actions = life.pass(SECOND);
        if life.heads.contains_key(&(1, Registry)) {
            life.head(1, &Registry, HeadReply::Proven(500));
            waited = Duration::ZERO;
        } else {
            waited += SECOND;
        }
        assert!(waited <= REPLY + PERIOD, "опрос держат {waited:?}");
        assert!(
            actions
                .iter()
                .all(|action| *action != Action::Close { peer: 1 })
        );
        assert_eq!(life.state(), State::Ready);
    }
}

#[test]
fn n09_lost_peer() {
    let mut life = Life::ready(3, 500);
    assert_eq!(life.send(Event::Gone { peer: 1 }), []);
    assert_eq!(life.state(), State::Ready);
    life.send(Event::Gone { peer: 2 });
    life.send(Event::Gone { peer: 3 });
    assert_eq!(
        (life.state(), life.node.own(&Registry)),
        (State::Seeking, Some(500))
    );
    // О закрытом сеансе сообщили ещё раз.
    assert_eq!(life.send(Event::Gone { peer: 3 }), []);
    // Перезапуск.
    assert_eq!(
        Node::new(life.now, Some(G), false, 500).state(),
        State::Seeking
    );
}

#[test]
fn n09_head_does_not_grow() {
    let mut life = Life::ready(1, 500);
    life.need("S", 20);
    let both = [Action::Do(Order::ShowAge), SEEK];
    let mut signals = Vec::new();
    for second in 1..=130 {
        let actions = life.pass(SECOND);
        for committee in [Registry, s()] {
            life.answer_all(
                &committee,
                HeadReply::Proven(if committee == s() { 20 } else { 500 }),
            );
        }
        if actions.iter().any(|action| both.contains(action)) {
            let orders: Vec<_> = actions
                .into_iter()
                .filter(|action| matches!(action, Action::Do(_)))
                .collect();
            assert_eq!(orders, both);
            signals.push(second);
        }
        assert_eq!(life.state(), State::Ready);
    }
    // Дольше порога, затем снова через такой же срок.
    assert_eq!(signals, [STALL.as_secs() + 1, 2 * (STALL.as_secs() + 1)]);
    // В «Догоняет» давность не показывают. Рост начинает срок заново.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(900));
    life.pass(STALL / 2 - SECOND);
    life.part(&Registry, PartReply::Valid(510));
    let mut signals = 0;
    for _ in 0..60 {
        let actions = life.pass(SECOND);
        life.answer_all(&Registry, HeadReply::Proven(900));
        assert!(!actions.contains(&both[0]));
        signals += actions.iter().filter(|action| **action == SEEK).count();
    }
    assert_eq!(signals, 0);
    assert!(life.pass(SECOND).contains(&SEEK));
}

#[test]
fn n10_unknown_version() {
    let mut life = Life::ready(1, 599);
    assert_eq!(
        life.send(Event::UnknownVersion),
        [Action::Close { peer: 1 }]
    );
    assert_eq!(life.state(), State::Stopped);
    life.node = Node::new(life.now, Some(G), true, 599);
    life.send(Event::Resumed);
    assert_eq!(
        (life.state(), life.node.own(&Registry)),
        (State::Seeking, Some(599))
    );
    life.send(Event::Session { peer: 1 });
    let actions = life.send(Event::UnknownVersion);
    assert_eq!(actions[1..], [Action::Do(Order::SavePoint)]);
    assert_eq!(life.state(), State::Stopped);
}

const VOTER: Voter = Voter {
    assigned: true,
    history: true,
    snapshot: true,
    admitted: true,
};

#[test]
fn n19_validator() {
    let life = Life::ready(1, 500);
    assert!(life.node.may_vote(&Registry, VOTER));
    for lacking in [
        Voter {
            assigned: false,
            ..VOTER
        },
        Voter {
            history: false,
            ..VOTER
        },
        Voter {
            snapshot: false,
            ..VOTER
        },
        Voter {
            admitted: false,
            ..VOTER
        },
    ] {
        assert!(!life.node.may_vote(&Registry, lacking), "{lacking:?}");
    }
    assert!(!life.node.may_vote(&s(), VOTER));
    assert!(!Life::catching_up(1, 500).node.may_vote(&Registry, VOTER));
}

#[test]
fn n20_launch() {
    let mut life = Life::catching_up(2, 0);
    life.head(1, &Registry, HeadReply::Start);
    assert_eq!(life.state(), State::CatchingUp);
    life.head(2, &Registry, HeadReply::Start);
    assert_eq!(
        (life.state(), life.node.own(&Registry)),
        (State::Ready, Some(0))
    );
    assert!(life.node.may_vote(&Registry, VOTER));
    // Высоту 1 состав решил сам: «начало» больше ничего не доказывает, но узел остаётся «Готов».
    life.send(Event::Grown {
        committee: Registry,
        height: 1,
    });
    life.pass(PERIOD);
    assert_eq!(life.answer_all(&Registry, HeadReply::Start), [SEEK]);
    assert_eq!(life.state(), State::Ready);
    // 4.
    let mut life = Life::catching_up(2, 1_990);
    assert_eq!(life.answer_all(&Registry, HeadReply::Start), [SEEK]);
    assert_eq!(life.state(), State::CatchingUp);
    // 6, в любом порядке.
    for replies in [
        [HeadReply::Start, HeadReply::Proven(9_000)],
        [HeadReply::Proven(9_000), HeadReply::Start],
    ] {
        let mut life = Life::catching_up(2, 0);
        life.head(1, &Registry, replies[0]);
        life.head(2, &Registry, replies[1]);
        assert_eq!(life.state(), State::CatchingUp);
        assert_eq!(life.asked(&Registry).map(|(_, from)| from), Some(1));
        // Подтверждение уже знают: «начало» в следующем опросе голову не доказывает.
        life.pass(PERIOD);
        assert!(life.answer_all(&Registry, HeadReply::Start).contains(&SEEK));
        assert_eq!(life.state(), State::CatchingUp);
    }
}

/// «Готов», реестр на 2 000, S догнан на 500.
fn two_committees(peers: u64) -> Life {
    let mut life = Life::ready(peers, 2_000);
    assert_eq!(polls(&life.need("S", 500)), usize::try_from(peers).unwrap());
    assert!(!life.node.may_work(&s()));
    life.answer_all(&s(), HeadReply::Proven(500));
    assert!(life.node.may_work(&s()));
    life
}

#[test]
fn n21_two_committees() {
    // а.
    let mut life = two_committees(1);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(2_001));
    life.head(1, &s(), HeadReply::Proven(650));
    assert_eq!(life.state(), State::Ready);
    assert!(life.node.may_work(&Registry) && !life.node.may_work(&s()));
    assert_eq!(life.asked(&Registry), Some((1, 2_001)));
    assert_eq!(life.asked(&s()), Some((1, 501)));
    // S догнали частями: роль больше не ждёт.
    life.part(&s(), PartReply::Valid(645));
    assert!(life.node.may_work(&s()));
    // б: о чужом комитете не спрашивали.
    let mut life = two_committees(1);
    let foreign = Event::Head {
        peer: 1,
        question: 99,
        reply: HeadReply::Proven(9_000),
    };
    assert_eq!(life.send(foreign), []);
    assert_eq!(
        (life.state(), life.node.own(&other("Z"))),
        (State::Ready, None)
    );
    // в.
    let mut life = Life::new();
    life.node = Node::new(life.now, Some(G), false, 2_000);
    life.need("S", 500);
    life.send(Event::Session { peer: 1 });
    life.send(Event::Enough { height: 0 });
    life.head(1, &Registry, HeadReply::Proven(2_000));
    assert_eq!(life.state(), State::CatchingUp);
    assert_eq!(life.head(1, &s(), HeadReply::NotFollowed), [SEEK]);
    assert_eq!(life.state(), State::Ready);
    assert!(!life.node.may_work(&s()));
    // г: начало нового комитета — голова 0. Реестр назвал высоту — уже не доказательство.
    for named in [false, true] {
        let mut life = Life::ready(1, 2_000);
        life.need("M", 0);
        if named {
            life.send(Event::Named(Label::new("M").unwrap()));
        }
        life.head(1, &other("M"), HeadReply::Start);
        assert_eq!(life.node.may_work(&other("M")), !named);
        assert_eq!(life.node.own(&other("M")), Some(0));
    }
    // е: M не доказан, остальным он не мешает.
    let mut life = two_committees(1);
    life.need("M", 0);
    life.pass(REPLY);
    assert_eq!(life.state(), State::Ready);
    assert!(life.node.may_vote(&Registry, VOTER) && life.node.may_vote(&s(), VOTER));
    assert!(!life.node.may_vote(&other("M"), VOTER));
    // ж.
    let mut life = Life::new();
    life.node = Node::new(life.now, Some(G), false, 2_000);
    life.need("S", 500);
    life.need("M", 0);
    life.send(Event::Session { peer: 1 });
    life.send(Event::Enough { height: 0 });
    life.head(1, &Registry, HeadReply::Proven(2_000));
    life.head(1, &s(), HeadReply::Proven(500));
    life.pass(REPLY);
    assert_eq!(life.state(), State::Ready);
    assert!(life.node.may_work(&s()) && !life.node.may_work(&other("M")));
}

#[test]
fn leaving_ready_stops_new_work_everywhere() {
    let mut life = two_committees(2);
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(3_000));
    assert_eq!(life.state(), State::CatchingUp);
    assert!(!life.node.may_work(&Registry) && !life.node.may_work(&s()));
    life.head(2, &Registry, HeadReply::Proven(3_000));
    life.answer_all(&s(), HeadReply::Proven(500));
    // S остался догнанным: ждали только реестр.
    life.part(&Registry, PartReply::Valid(3_000));
    assert!(life.node.may_work(&Registry) && life.node.may_work(&s()));
    // Потеря пиров снимает отметки со всех.
    for peer in [1, 2] {
        life.send(Event::Gone { peer });
    }
    life.send(Event::Session { peer: 3 });
    life.send(Event::Enough { height: 0 });
    life.head(3, &Registry, HeadReply::Proven(3_000));
    life.head(3, &s(), HeadReply::NotFollowed);
    assert!(life.node.may_work(&Registry) && !life.node.may_work(&s()));
}

#[test]
fn validator_grows_without_parts() {
    let mut life = Life::ready(1, 500);
    for height in 501..=1_000 {
        life.send(Event::Grown {
            committee: Registry,
            height,
        });
        if height % 10 == 0 {
            life.pass(PERIOD);
            life.answer_all(&Registry, HeadReply::Proven(height));
        }
        assert_eq!((life.state(), life.asked(&Registry)), (State::Ready, None));
    }
    // Своя голова доросла до доказанной и в «Догоняет».
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(510));
    life.send(Event::Grown {
        committee: Registry,
        height: 504,
    });
    assert_eq!(life.state(), State::CatchingUp);
    life.send(Event::Grown {
        committee: Registry,
        height: 505,
    });
    assert_eq!(life.state(), State::Ready);
    // Голова не уменьшается.
    life.send(Event::Grown {
        committee: Registry,
        height: 400,
    });
    assert_eq!(life.node.own(&Registry), Some(505));
}

#[test]
fn a_remembered_head_outlives_its_peer() {
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    life.send(Event::Gone { peer: 1 });
    life.head(2, &Registry, HeadReply::Proven(500));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::CatchingUp, Some((2, 501)))
    );
    // Потеряли всех — забыли.
    life.send(Event::Gone { peer: 2 });
    life.send(Event::Session { peer: 3 });
    life.send(Event::Enough { height: 0 });
    life.head(3, &Registry, HeadReply::Proven(500));
    assert_eq!(life.state(), State::Ready);
}

#[test]
fn ready_needs_a_new_poll_after_falling_behind() {
    let mut life = Life::ready(2, 500);
    life.send(Event::Session { peer: 3 });
    // Опроса нет, голову доказал новый пир: сразу начат новый опрос.
    let actions = life.head(3, &Registry, HeadReply::Proven(700));
    assert_eq!((polls(&actions), life.state()), (3, State::CatchingUp));
    life.part(&Registry, PartReply::Valid(700));
    assert_eq!(life.state(), State::CatchingUp);
    life.answer_all(&Registry, HeadReply::Proven(700));
    assert_eq!(life.state(), State::Ready);
}

#[test]
fn one_proof_is_enough_for_a_poll() {
    let proven = HeadReply::Proven(500);
    for (first, second) in [(proven, HeadReply::Start), (HeadReply::Start, proven)] {
        let mut life = Life::catching_up(2, 500);
        life.head(1, &Registry, first);
        life.head(2, &Registry, second);
        assert_eq!(life.state(), State::Ready);
    }
    // «Не слежу» не доказывает и начало.
    let mut life = Life::catching_up(1, 0);
    assert_eq!(life.head(1, &Registry, HeadReply::NotFollowed), [SEEK]);
    assert_eq!(life.state(), State::CatchingUp);
    // Ушедшего не ждут.
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, proven);
    life.send(Event::Gone { peer: 2 });
    assert_eq!(life.state(), State::Ready);
}

#[test]
fn polls_follow_the_period() {
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(500));
    assert_eq!(life.pass(REPLY - SECOND), []);
    assert_eq!(life.pass(SECOND), []);
    assert_eq!(life.state(), State::Ready);
    // Опрос кончился на 30-й секунде, следующий — через 10 с после.
    assert_eq!(life.pass(PERIOD - SECOND), []);
    assert_eq!(polls(&life.pass(SECOND)), 2);
    // Новый комитет спрошен сразу, в следующий раз — вместе с остальными.
    assert_eq!(polls(&life.need("S", 20)), 2);
    assert_eq!(life.need("S", 20), []);
    life.answer_all(&Registry, HeadReply::Proven(500));
    life.pass(PERIOD - SECOND);
    life.answer_all(&s(), HeadReply::Proven(20));
    assert_eq!(polls(&life.pass(SECOND)), 4);
    // Незаконченный вопрос второй раз не задают.
    life.answer_all(&Registry, HeadReply::Proven(500));
    life.answer_all(&s(), HeadReply::Proven(20));
    life.need("M", 0);
    assert_eq!(polls(&life.pass(PERIOD)), 4);
}

#[test]
fn three_misses_about_one_committee_close_the_session() {
    let closed = Action::Close { peer: 2 };
    let mut life = Life::ready(2, 500);
    life.need("S", 20);
    life.need("M", 20);
    for committee in [s(), other("M")] {
        life.head(1, &committee, HeadReply::Proven(20));
        life.head(2, &committee, HeadReply::Proven(20));
    }
    let mut round = |second: [Option<HeadReply>; 3]| {
        let mut actions = life.pass(PERIOD);
        for (committee, height, reply) in [
            (Registry, 500, second[0]),
            (s(), 20, second[1]),
            (other("M"), 20, second[2]),
        ] {
            actions.extend(life.head(1, &committee, HeadReply::Proven(height)));
            if let Some(reply) = reply
                && life.heads.contains_key(&(2, committee.clone()))
            {
                actions.extend(life.head(2, &committee, reply));
            }
        }
        actions.extend(life.pass(REPLY));
        actions.contains(&closed)
    };
    // Три комитета за один опрос — по одному пропуску.
    assert!(!round([None, None, None]));
    assert!(!round([
        None,
        Some(HeadReply::Overloaded),
        Some(HeadReply::Unproven)
    ]));
    // Ответ обнулил счёт. «Начало» и «не слежу» — тоже ответы.
    let proven = Some(HeadReply::Proven(500));
    assert!(!round([
        proven,
        Some(HeadReply::NotFollowed),
        Some(HeadReply::Start)
    ]));
    assert!(!round([proven, None, None]));
    assert!(!round([proven, Some(HeadReply::Overloaded), None]));
    assert!(round([proven, Some(HeadReply::Overloaded), proven]));
}

#[test]
fn the_last_silent_peer_is_lost() {
    let mut life = Life::catching_up(1, 500);
    life.pass(REPLY);
    life.pass(PERIOD);
    life.pass(REPLY);
    life.pass(PERIOD);
    assert_eq!(life.pass(REPLY), [Action::Close { peer: 1 }]);
    assert_eq!(life.state(), State::Seeking);
}

#[test]
fn transitions_extend_only_a_waiting_peer() {
    let mut life = Life::catching_up(2, 500);
    let question = life.heads[&(1, Registry)];
    life.send(Event::Head {
        peer: 1,
        question,
        reply: HeadReply::Waits,
    });
    life.pass(REPLY - SECOND);
    life.send(Event::Transition);
    // Второй промолчал, первый ещё в сроке.
    assert_eq!(life.pass(REPLY - SECOND), []);
    life.send(Event::Transition);
    life.pass(REPLY - SECOND);
    life.head(1, &Registry, HeadReply::Proven(500));
    assert_eq!(life.state(), State::Ready);
    // Переходы кончились — пропуск.
    let mut life = Life::catching_up(1, 500);
    let question = life.heads[&(1, Registry)];
    life.send(Event::Head {
        peer: 1,
        question,
        reply: HeadReply::Waits,
    });
    life.pass(SECOND);
    life.send(Event::Transition);
    assert_eq!(life.pass(REPLY - SECOND), []);
    assert_eq!(life.pass(SECOND), [SEEK]);
}

#[test]
fn parts_go_around_the_peers() {
    let mut life = Life::catching_up(3, 500);
    life.head(2, &Registry, HeadReply::Proven(600));
    // Просят у того, кто доказал.
    assert_eq!(life.asked(&Registry), Some((2, 501)));
    assert_eq!(life.part(&Registry, PartReply::Missing).len(), 1);
    assert_eq!(life.asked(&Registry), Some((1, 501)));
    life.part(&Registry, PartReply::Overloaded);
    assert_eq!(life.asked(&Registry), Some((3, 501)));
    // Круг кончился: паузы 1, 2, 4 … 60 с.
    assert_eq!(life.part(&Registry, PartReply::Missing), []);
    let mut pause = PAUSE[0];
    for _ in 0..8 {
        life.answer_all(&Registry, HeadReply::NotFollowed);
        let mut waited = Duration::ZERO;
        while life.asked(&Registry).is_none() {
            life.pass(SECOND);
            life.answer_all(&Registry, HeadReply::NotFollowed);
            waited += SECOND;
            assert!(waited <= PAUSE[1]);
        }
        assert_eq!(waited, pause);
        pause = (pause * 2).min(PAUSE[1]);
        for _ in 0..3 {
            life.part(&Registry, PartReply::Missing);
        }
    }
    // Нового пира о части ещё не спрашивали: паузы он не ждёт.
    life.send(Event::Session { peer: 4 });
    assert_eq!(life.asked(&Registry), Some((4, 501)));
    life.part(&Registry, PartReply::Valid(510));
    // Верная часть вернула паузу к началу, следующую дают там же.
    assert_eq!(life.asked(&Registry), Some((4, 511)));
    for _ in 0..4 {
        life.part(&Registry, PartReply::Missing);
    }
    assert_eq!(life.asked(&Registry), None);
    life.pass(PAUSE[0]);
    assert_eq!(life.asked(&Registry), Some((4, 511)));
}

#[test]
fn a_silent_part_goes_to_another_peer() {
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(501));
    // Выше на одну — уже просят.
    assert_eq!(life.asked(&Registry), Some((1, 501)));
    life.head(2, &Registry, HeadReply::Proven(501));
    life.pass(REPLY - SECOND);
    assert_eq!(life.asked(&Registry), Some((1, 501)));
    life.pass(SECOND);
    assert_eq!(life.asked(&Registry), Some((2, 501)));
    // «Верная» часть без новой высоты — тоже «нет»: иначе узел просил бы её без конца.
    let mut empty = Life {
        node: life.node.clone(),
        parts: life.parts.clone(),
        ..Life::new()
    };
    empty.now = life.now;
    assert_eq!(empty.part(&Registry, PartReply::Valid(500)), []);
    assert_eq!(empty.node.own(&Registry), Some(500));
    // Спрошенный ушёл — просят у оставшегося, когда кончится пауза.
    life.send(Event::Gone { peer: 2 });
    life.parts.clear();
    life.pass(PAUSE[0]);
    assert_eq!(life.asked(&Registry), Some((1, 501)));
}

#[test]
fn a_part_outside_the_basis_is_not_taken() {
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    let asked = life.parts[&Registry];
    life.send(Event::Stale);
    life.parts.insert(Registry, asked);
    let mut wrong = Life {
        node: life.node.clone(),
        parts: life.parts.clone(),
        ..Life::new()
    };
    assert_eq!(life.part(&Registry, PartReply::Valid(600)), []);
    assert_eq!(
        (life.state(), life.node.own(&Registry)),
        (State::Checking, Some(500))
    );
    assert_eq!(
        wrong.part(&Registry, PartReply::Wrong),
        [Action::Close { peer: 1 }]
    );
    assert_eq!(wrong.state(), State::Checking);
}

#[test]
fn sleep_and_restart_lead_to_seeking() {
    let sleep = |life: &mut Life| {
        life.now.count += SECOND;
        life.now.slept += SECOND;
        life.send(Event::Tick)
    };
    for mut life in [Life::ready(2, 500), Life::catching_up(2, 500)] {
        let closed = [Action::Close { peer: 1 }, Action::Close { peer: 2 }];
        assert_eq!(sleep(&mut life), closed);
        assert_eq!(
            (life.state(), life.node.own(&Registry)),
            (State::Seeking, Some(500))
        );
        assert_eq!(life.pass(STALL * 2), []);
        // Сон был один: новый сеанс живёт.
        life.send(Event::Session { peer: 3 });
        assert_eq!(life.pass(SECOND), []);
        assert_eq!(life.state(), State::Checking);
    }
    let mut life = Life::ready(1, 500);
    life.send(Event::Conflict);
    assert_eq!(sleep(&mut life), []);
    assert_eq!(life.state(), State::Stopped);
    // Часы узла ещё не настроены.
    let mut life = Life::new();
    assert_eq!(sleep(&mut life), []);
    assert_eq!(life.state(), State::Unset);
    // Сон виден и по другому событию: ответ уже чужой.
    let mut life = Life::ready(1, 500);
    life.pass(PERIOD);
    life.now.slept += SECOND;
    life.head(1, &Registry, HeadReply::Proven(900));
    assert_eq!(
        (life.state(), life.asked(&Registry)),
        (State::Seeking, None)
    );
}

#[test]
fn a_refusal_changes_nothing() {
    let refused = |life: &mut Life, event: Event| {
        life.pass(SECOND);
        let before = format!("{:?}", life.node);
        let (actions, result) = life.node.handle(life.now, event);
        assert_eq!(actions, []);
        assert_eq!(result.unwrap_err().state, life.state());
        assert_eq!(format!("{:?}", life.node), before);
    };
    let need = || Event::Needed {
        committee: Label::new("S").unwrap(),
        own: 1,
        named: true,
    };
    let mut life = Life::new();
    for event in [
        Event::Session { peer: 1 },
        Event::Foreign { peer: 1 },
        Event::NoVersion { peer: 1 },
        Event::Enough { height: 5 },
        Event::Stale,
        need(),
    ] {
        refused(&mut life, event);
    }
    let mut life = Life::ready(1, 500);
    refused(&mut life, Event::Lacking);
    refused(&mut life, Event::SourcesDisagree);
    life.send(Event::Conflict);
    for event in [
        Event::Session { peer: 1 },
        Event::Enough { height: 900 },
        Event::Conflict,
        Event::UnknownVersion,
        Event::Diverged,
        Event::Restored,
        Event::OldConflict { peer: 1 },
    ] {
        refused(&mut life, event);
    }
    // В «Остановлен» комитет запоминают.
    assert_eq!(life.need("S", 7), []);
    assert_eq!(life.node.own(&s()), Some(7));
}

#[test]
fn a_refusal_does_not_stop_the_time() {
    // Сон заметили вместе с событием, которого в «Ищет пиров» не бывает.
    let mut life = Life::ready(1, 500);
    life.now.slept += SECOND;
    let (actions, result) = life.node.handle(life.now, Event::Enough { height: 500 });
    assert_eq!(actions, [Action::Close { peer: 1 }]);
    assert!(result.is_err());
    assert_eq!(life.state(), State::Seeking);
    assert!(!life.node.may_work(&Registry));
    // Срок части кончился: её просят у другого и при отказе.
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    life.now.count += REPLY;
    let (actions, result) = life.node.handle(life.now, Event::Lacking);
    assert!(result.is_err());
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::AskPart { peer: 2, .. }))
    );
}

#[test]
fn a_question_survives_a_new_check_of_the_basis() {
    let mut life = Life::catching_up(2, 500);
    life.send(Event::Stale);
    // Голова без основания вопрос закрывает, но не считается.
    assert_eq!(life.head(1, &Registry, HeadReply::Proven(900)), []);
    assert_eq!(life.state(), State::Checking);
    assert_eq!(polls(&life.send(Event::Enough { height: 500 })), 1);
    life.head(1, &Registry, HeadReply::Proven(500));
    assert_eq!(life.state(), State::CatchingUp);
    life.head(2, &Registry, HeadReply::Proven(500));
    assert_eq!(life.state(), State::Ready);
    // Молчание считают и там: третий пропуск закрывает сеанс.
    let mut life = Life::catching_up(1, 500);
    for _ in 0..2 {
        life.pass(REPLY);
        life.pass(PERIOD);
    }
    life.send(Event::Stale);
    assert_eq!(life.pass(REPLY), [Action::Close { peer: 1 }]);
    assert_eq!(life.state(), State::Seeking);
}

#[test]
fn a_part_below_the_own_head_is_not_saved() {
    let grown = |height| Event::Grown {
        committee: Registry,
        height,
    };
    let mut life = Life::catching_up(2, 500);
    life.head(1, &Registry, HeadReply::Proven(520));
    life.send(grown(505));
    let actions = life.part(&Registry, PartReply::Valid(503));
    assert!(!actions.contains(&Action::Do(Order::SavePart)));
    // Об этой части пира ещё не спрашивали: «нет» было о прежней.
    assert_eq!(life.asked(&Registry), Some((1, 506)));
    life.send(grown(507));
    assert_eq!(
        life.part(&Registry, PartReply::Valid(510))[0],
        Action::Do(Order::SavePart)
    );
    assert_eq!(life.node.own(&Registry), Some(510));
}

#[test]
fn a_caught_up_mark_needs_a_poll_after_the_entry() {
    let mut life = Life::ready(2, 500);
    life.need("S", 500);
    life.answer_all(&s(), HeadReply::Proven(500));
    life.pass(PERIOD);
    life.head(1, &Registry, HeadReply::Proven(601));
    assert_eq!(life.state(), State::CatchingUp);
    life.part(&Registry, PartReply::Valid(601));
    life.head(1, &s(), HeadReply::Proven(602));
    life.part(&s(), PartReply::Valid(600));
    life.head(2, &s(), HeadReply::Proven(650));
    life.head(2, &Registry, HeadReply::Proven(601));
    assert_eq!(life.state(), State::Ready);
    assert!(!life.node.may_work(&s()));
}

#[test]
fn nothing_outlives_its_session() {
    // Часть, которую просили до сна.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    life.now.slept += SECOND;
    life.send(Event::Session { peer: 2 });
    life.send(Event::Enough { height: 0 });
    life.head(2, &Registry, HeadReply::Proven(600));
    assert_eq!(life.asked(&Registry), Some((2, 501)));
    // Поток сеансов, где каждый ответил «нет» и ушёл.
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    life.part(&Registry, PartReply::Missing);
    let size = |life: &Life| format!("{:?}", life.node).len();
    let before = size(&life);
    for peer in 1_000..2_000 {
        life.send(Event::Session { peer });
        assert_eq!(life.asked(&Registry), Some((peer, 501)));
        life.part(&Registry, PartReply::Missing);
        life.send(Event::Gone { peer });
    }
    assert!(size(&life) < before + 100, "{} и {before}", size(&life));
}

#[test]
fn a_confirmed_committee_has_no_start() {
    // Реестр назвал высоту ещё до того, как комитет понадобился.
    let mut life = Life::ready(1, 2_000);
    let committee = Label::new("M").unwrap();
    life.send(Event::Needed {
        committee,
        own: 0,
        named: true,
    });
    assert_eq!(life.head(1, &other("M"), HeadReply::Start), [SEEK]);
    assert!(!life.node.may_work(&other("M")));
    // Подтверждение показал пир, который потом ушёл. Показать его он мог и до принятия точки.
    for is_checking in [false, true] {
        let mut life = Life::catching_up(1, 0);
        if is_checking {
            life.send(Event::Stale);
        }
        life.head(1, &Registry, HeadReply::Proven(9_000));
        life.send(Event::Gone { peer: 1 });
        life.send(Event::Session { peer: 2 });
        life.send(Event::Enough { height: 0 });
        assert_eq!(life.head(2, &Registry, HeadReply::Start), [SEEK]);
        assert_eq!(life.state(), State::CatchingUp);
    }
}

#[test]
fn stall_is_counted_from_the_accepted_point() {
    let mut life = Life::new();
    life.node = Node::new(life.now, Some(G), false, 500);
    life.pass(STALL * 3);
    life.send(Event::Session { peer: 1 });
    life.send(Event::Enough { height: 0 });
    assert_eq!(life.head(1, &Registry, HeadReply::Proven(500)), []);
    assert_eq!(life.pass(SECOND), []);
}

#[test]
fn a_new_round_waits_for_its_own_pause() {
    let mut life = Life::catching_up(1, 500);
    life.head(1, &Registry, HeadReply::Proven(600));
    life.part(&Registry, PartReply::Missing);
    // Новый пир прервал паузу. После его «нет» она начата заново, уже 2 с.
    life.send(Event::Session { peer: 2 });
    life.part(&Registry, PartReply::Missing);
    life.pass(PAUSE[0]);
    assert_eq!(life.asked(&Registry), None);
    life.pass(PAUSE[0]);
    assert_eq!(life.asked(&Registry), Some((1, 501)));
    // Рост своей головы паузу к началу не возвращает: дальше 4 с.
    life.send(Event::Grown {
        committee: Registry,
        height: 510,
    });
    for _ in 0..3 {
        life.part(&Registry, PartReply::Missing);
    }
    life.pass(PAUSE[0] * 3);
    assert_eq!(life.asked(&Registry), None);
    life.pass(PAUSE[0]);
    assert_eq!(life.asked(&Registry), Some((1, 511)));
}

#[test]
fn late_repeated_and_foreign_answers_change_nothing() {
    let mut life = two_committees(2);
    life.pass(PERIOD);
    let (first, second) = (life.heads[&(1, Registry)], life.heads[&(2, Registry)]);
    let far = HeadReply::Proven(9_000);
    life.head(1, &Registry, HeadReply::Proven(2_001));
    let part = life.parts[&Registry];
    let same = |life: &mut Life, event: Event| {
        let before = format!("{:?}", life.node);
        assert_eq!(life.send(event.clone()), [], "{event:?}");
        assert_eq!(format!("{:?}", life.node), before, "{event:?}");
    };
    // Повтор, чужой сеанс, неизвестный номер.
    for (peer, question) in [
        (1, first),
        (1, second),
        (3, second),
        (2, 9_999),
        (2, part.1),
    ] {
        same(
            &mut life,
            Event::Head {
                peer,
                question,
                reply: far,
            },
        );
    }
    for (peer, question) in [(2, part.1), (1, second), (3, part.1)] {
        for reply in [
            PartReply::Valid(2_001),
            PartReply::Wrong,
            PartReply::Missing,
        ] {
            same(
                &mut life,
                Event::Part {
                    peer,
                    question,
                    reply,
                },
            );
        }
    }
    // Опоздали.
    life.pass(REPLY);
    same(
        &mut life,
        Event::Head {
            peer: 2,
            question: second,
            reply: far,
        },
    );
    same(
        &mut life,
        Event::Part {
            peer: 1,
            question: part.1,
            reply: PartReply::Valid(2_001),
        },
    );
    // Срок кончился, а тика не было.
    life.pass(PERIOD);
    life.now.count += REPLY;
    life.head(2, &Registry, far);
    assert_eq!(life.state(), State::Ready);
    assert_eq!(life.node.own(&Registry), Some(2_000));
}

#[test]
fn a_released_committee_is_forgotten() {
    let mut life = two_committees(2);
    life.pass(PERIOD);
    life.answer_all(&Registry, HeadReply::Proven(2_000));
    // Об S ещё ждали: без него опрос завершён.
    life.send(Event::Released(Label::new("S").unwrap()));
    life.heads.clear();
    assert_eq!(life.node.own(&s()), None);
    assert!(!life.node.may_work(&s()));
    assert_eq!(polls(&life.pass(PERIOD)), 2);
    // Снова нужен: о нём отдельный опрос, общий его не ждёт и о нём не судит.
    life.answer_all(&Registry, HeadReply::Proven(2_000));
    life.need("S", 500);
    life.pass(PERIOD);
    life.send(Event::Released(Label::new("S").unwrap()));
    life.heads.retain(|(_, committee), _| *committee != s());
    assert_eq!(polls(&life.need("S", 500)), 2);
    assert_eq!(life.answer_all(&Registry, HeadReply::Proven(2_000)), []);
    life.answer_all(&s(), HeadReply::Proven(500));
    assert!(life.node.may_work(&s()));
}
