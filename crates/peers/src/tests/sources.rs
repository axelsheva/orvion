//! Опрос источников, ответы о точках и ряд назад: docs/d3/a07-network.md#source-poll, #link.
//! Номера N — из docs/d3/a07-examples.md, эпоха — час.

use super::*;
use format::net::{
    AskSource, CheckpointAnswer, CheckpointFound, CheckpointNumber, CheckpointRequest,
    LastCheckpoint, TimeNow,
};
use node::{External, REPLY, Source};

/// Сеанс источника с местом 0. Пиры — 1 и 2.
const FIRST: u64 = 11;
const SEED: u8 = ANSWERS;
const WAIT: u64 = REPLY.as_millis() as u64;

fn genesis_of() -> &'static Valid<Genesis> {
    &World::new().genesis
}

/// Своя история и та, что отошла с точки 199, 100, 99 или 98.
fn row(from: u64) -> &'static Row {
    static ROWS: [OnceLock<Row>; 5] = [const { OnceLock::new() }; 5];
    let at = [0, 199, 100, 99, 98].iter().position(|own| *own == from);
    ROWS[at.unwrap()].get_or_init(|| {
        let (from, salt) = if from == 0 { (0, 0) } else { (from, 1) };
        Row::new(genesis_of(), 199, from, salt)
    })
}

struct Poor {
    stand: Stand,
    say: Vec<Say>,
    /// Какие точки даёт каждый пир.
    gives: BTreeMap<u64, Vec<Valid<format::net::CheckpointProof>>>,
    /// Сколько раз и о какой точке спрашивали.
    points: Vec<(u64, u64)>,
}

/// Внешняя точка от двух источников.
fn external(proof: &Valid<format::net::CheckpointProof>, network: &node::Network) -> External {
    let node::Answer::Valid(point) = node::check(&write(&proof.confirmation), network, None, None)
    else {
        panic!("точка неверна")
    };
    let known = point.known();
    let (number, block, time) = (known.number, known.id, known.time);
    let keys = [0, 1].map(|who| Source {
        operator: format!("О{who}"),
        key: public(SEED + who),
    });
    let mut poll = Poll::new(keys.to_vec());
    for who in 0..2_u8 {
        let question = SourceQuestion::Latest(Nothing {});
        let nonce = [who; 32];
        poll.ask(who.into(), question.clone(), nonce, reading(0));
        let answer = SourceAnswer::Checkpoint(NamedCheckpoint {
            number: n(number),
            block,
        });
        let answer = reply(genesis_of(), SEED + who, nonce, question, answer);
        poll.hear(who.into(), &answer, network, reading(0)).unwrap();
    }
    let bodies = BTreeMap::from([(block, node::Answer::Valid(point))]);
    let Judgement::Enough(external) = poll.judge(&bodies, &|_, _, _| false, network, Some(time))
    else {
        panic!("источников мало")
    };
    external
}

type Trust = node::Trust<store::Dir>;

/// Принять внешнюю точку до запуска.
fn take(trust: Trust, proof: &Valid<format::net::CheckpointProof>) -> (Trust, Accepted) {
    let external = external(proof, trust.network());
    let closing = Closing {
        recorded: &|_, _| None,
        choices: &[],
    };
    trust.accept(external, &|_| None, closing).unwrap()
}

impl Poor {
    /// Узел без времени, два пира на связи, источники тоже.
    fn new(say: &[Say], prepare: impl FnOnce(Trust) -> Trust) -> Self {
        let mut poor = Self::alone(say, prepare);
        for peer in [1, 2] {
            assert!(poor.stand.core.opened(peer).unwrap());
        }
        for who in 0..say.len() {
            poor.join(who);
        }
        poor
    }

    fn alone(say: &[Say], prepare: impl FnOnce(Trust) -> Trust) -> Self {
        let folder = Folder::new();
        let mut files = World::new().files(&folder);
        files.trust = prepare(files.trust);
        Self::over(say, files, folder)
    }

    fn over(say: &[Say], files: files::Files, folder: Folder) -> Self {
        let sources = say.iter().zip(SEED..).map(|(say, seed)| Source {
            operator: say.operator.into(),
            key: public(seed),
        });
        let sources = sources.collect();
        Self {
            stand: Stand::alone(files, folder, node::Clock::default(), sources),
            say: say.to_vec(),
            gives: BTreeMap::new(),
            points: Vec::new(),
        }
    }

    fn join(&mut self, who: usize) {
        let peer = FIRST + who as u64;
        assert!(self.stand.core.source_opened(peer, who).unwrap());
        self.stand.act();
    }

    fn gives(mut self, peer: u64, row: &Row, numbers: &[u64]) -> Self {
        let points = numbers.iter().map(|number| row.point(*number));
        self.gives.entry(peer).or_default().extend(points);
        self
    }

    /// Вопросы источникам без ответа.
    fn questions(&mut self) -> Vec<(u64, u64, AskSource)> {
        self.stand.act();
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.stand.asked)
            .into_iter()
            .partition(|(.., method)| matches!(method, Method::AskSource(_)));
        self.stand.asked = rest;
        let mine = mine.into_iter().map(|(peer, mark, method)| match method {
            Method::AskSource(asked) => (peer, mark, asked),
            _ => unreachable!(),
        });
        mine.collect()
    }

    /// Запросы точек без ответа.
    fn wanted(&mut self) -> Vec<(u64, u64, u64)> {
        self.stand.act();
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.stand.asked)
            .into_iter()
            .partition(|(.., method)| matches!(method, Method::AskCheckpoint(_)));
        self.stand.asked = rest;
        let mine = mine.into_iter().map(|(peer, mark, method)| match method {
            Method::AskCheckpoint(asked) => (peer, mark, asked.number.get()),
            _ => unreachable!(),
        });
        mine.collect()
    }

    fn give(&mut self, peer: u64, mark: u64, proof: Option<&Valid<format::net::CheckpointProof>>) {
        let answer = match proof {
            Some(proof) => CheckpointAnswer::Found(Box::new(CheckpointFound {
                proof: proof.clone(),
            })),
            None => CheckpointAnswer::Absent(Nothing {}),
        };
        self.stand
            .hear(peer, Some(mark), Method::Checkpoint(answer));
    }

    fn answer(&mut self, questions: Vec<(u64, u64, AskSource)>) {
        for (peer, mark, asked) in questions {
            let who = (peer - FIRST) as usize;
            let answer = self.say[who].answer(LAUNCH, &asked.question, self.stand.now);
            if let Some(answer) = answer {
                let seed = SEED + who as u8;
                let answer = reply(genesis_of(), seed, asked.nonce, asked.question, answer);
                let answer = Method::SourceAnswer(Box::new(answer));
                self.stand.hear(peer, Some(mark), answer);
            }
        }
    }

    /// Источники и пиры отвечают, пока их спрашивают.
    fn talk(&mut self) -> &mut Self {
        self.stand.pass(100);
        loop {
            let (questions, wanted) = (self.questions(), self.wanted());
            if questions.is_empty() && wanted.is_empty() {
                return self;
            }
            self.answer(questions);
            for (peer, mark, number) in wanted {
                self.points.push((peer, number));
                let is_it = |proof: &&Valid<format::net::CheckpointProof>| {
                    proof.confirmation.source.header.place.epoch.get() == number
                };
                let known = self
                    .gives
                    .get(&peer)
                    .into_iter()
                    .flatten()
                    .find(is_it)
                    .cloned();
                self.give(peer, mark, known.as_ref());
            }
        }
    }

    /// Кого из пиров и о чём спросили. Источники спрошены раньше и точек здесь не дают.
    fn asked_peers(&self) -> Vec<(u64, u64)> {
        let peers = self.points.iter().filter(|(peer, _)| *peer < FIRST);
        peers.copied().collect()
    }

    fn is(&self, phase: Phase, why: &str) {
        assert_eq!(self.stand.core.phase(), phase, "{why}: {}", self.stand.told);
        assert!(self.stand.told.contains(why), "{why}: {}", self.stand.told);
    }
}

/// Своя точка P@100.
fn own_100(trust: Trust) -> Trust {
    let (trust, accepted) = take(trust, &row(0).point(100));
    assert_eq!(accepted, Accepted::Checked);
    trust
}

fn same(trust: Trust) -> Trust {
    trust
}

#[test]
fn a_first_entry_needs_two_sources_that_agree() {
    let (own, other) = (row(0), row(199));
    let say = |operator| Say::new(operator, 200.0);
    // N02 · а: второй источник время назвал, а точек не знает.
    let mut poor = Poor::new(&[say("А").knows(own, 199), say("Б")], same).gives(1, own, &[199]);
    poor.talk().stand.pass(WAIT);
    poor.talk().is(Phase::Checking, "FewSources");
    // N02 · б.
    let both = [say("А").knows(own, 199), say("Б").knows(own, 199)];
    let mut poor = Poor::new(&both, same).gives(2, own, &[199]);
    poor.talk().is(Phase::CatchingUp, "");
    assert_eq!(poor.stand.core.trust().own().id, own.ids[199]);
    assert_eq!(
        poor.asked_peers(),
        [(1, 199), (2, 199)],
        "второго спросили после первого"
    );
    // N02 · в.
    let three = [both[0].clone(), both[1].clone(), say("В").knows(other, 199)];
    let mut poor = Poor::new(&three, same)
        .gives(1, own, &[199])
        .gives(2, other, &[199]);
    poor.talk().is(Phase::Stopped, "две верные точки");
    let Basis::Stopped(Cause::Points(pair)) = poor.stand.core.trust().basis(None) else {
        panic!("причины нет")
    };
    assert_eq!(pair.proofs.as_slice().len(), 2);
    let closed: Vec<_> = poor.stand.closed.into_iter().collect();
    assert_eq!(closed, [1, 2, 11, 12, 13].map(|peer| (peer, false)));
    // Байтов второй точки никто не дал: ни остановки, ни входа.
    let mut poor = Poor::new(&three, same).gives(1, own, &[199]);
    poor.talk().is(Phase::Checking, "Other { number: 199 }");
    // N02 · г: два ключа одного оператора.
    let one = [both[0].clone(), both[0].clone()];
    let mut poor = Poor::new(&one, same).gives(1, own, &[199]);
    poor.talk()
        .is(Phase::Checking, "время не подтверждено, FewSources");
    let two = [both[0].clone(), both[0].clone(), say("Б")];
    let mut poor = Poor::new(&two, same).gives(1, own, &[199]);
    poor.talk().stand.pass(WAIT);
    poor.talk()
        .is(Phase::Checking, "точки недостаточно, FewSources");
    // N02 · е: общая точка старая, а первый знает более позднюю.
    let behind = [both[0].clone(), say("Б").knows(own, 50)];
    let mut poor = Poor::new(&behind, same).gives(1, own, &[50, 199]);
    poor.talk().is(Phase::Checking, "точки недостаточно, Stale");
    // N02 · з: отстали на эпоху.
    let near = [both[0].clone(), say("Б").knows(own, 198)];
    let mut poor = Poor::new(&near, same).gives(1, own, &[198, 199]);
    poor.talk().is(Phase::CatchingUp, "");
    assert_eq!(poor.stand.core.trust().own().number, 198);
}

#[test]
fn a_return_depends_on_the_age_of_the_own_point() {
    let (own, other) = (row(0), row(100));
    // N04 · а: точек у источников не спрашивали.
    let say = [Say::new("А", 109.0), Say::new("Б", 109.0)];
    let mut poor = Poor::new(&say, own_100);
    poor.talk().is(Phase::CatchingUp, "");
    assert!(poor.points.is_empty());
    // N04 · б: своей мало, точек никто не назвал.
    let say = [Say::new("А", 111.0), Say::new("Б", 111.0)];
    let mut poor = Poor::new(&say, own_100);
    poor.talk().stand.pass(WAIT);
    poor.talk().is(Phase::Checking, "FewSources");
    // N04 · в.
    let say = say.map(|say| say.knows(own, 110));
    let mut poor = Poor::new(&say, own_100).gives(1, own, &[110]);
    poor.talk().is(Phase::CatchingUp, "не проверена");
    // N04 · ж: пиры времени не подтверждают.
    let mut poor = Poor::new(&[], own_100);
    poor.talk().is(Phase::Checking, "NoTime");
    // N04 · и и к: ряд от Q назад сошёлся или нет.
    let late = |row| [Say::new("А", 111.0), Say::new("Б", 111.0)].map(|say| say.knows(row, 110));
    let back: Vec<_> = (100..=110).collect();
    let mut poor = Poor::new(&late(own), own_100).gives(1, own, &back);
    poor.talk()
        .is(Phase::CatchingUp, "связь со своей историей проверена");
    assert_eq!(poor.stand.core.trust().wanted(), None);
    let mut poor = Poor::new(&late(other), own_100).gives(2, other, &back);
    poor.talk().is(Phase::Stopped, "противоречит своей истории");
    // Та же высота, другой блок: сверять ряд не нужно.
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)].map(|say| say.knows(other, 100));
    let mut poor = Poor::new(&say, |trust| take(trust, &own.point(89)).0).gives(1, other, &[100]);
    poor.talk().is(Phase::CatchingUp, "не проверена");
}

#[test]
fn a_halted_network_is_entered_on_the_word_of_two_operators() {
    let own = row(0);
    let say = |operator, time| Say::new(operator, time).knows(own, 0);
    // N20 · 5 и N06 · б: genesis старше окна, оператор о сети ничего не заявил.
    let silent = [say("А", 11.0), say("Б", 11.0)];
    let mut poor = Poor::new(&silent, same);
    poor.talk().is(Phase::Checking, "точки недостаточно, Stale");
    // N06 · в.
    let halted = silent.clone().map(|say| say.halted(11));
    let mut poor = Poor::new(&halted, same);
    poor.talk().is(Phase::CatchingUp, "");
    assert!(poor.points.is_empty(), "байтов genesis не просят");
    // Один оператор — мало.
    let one = [halted[0].clone(), silent[1].clone()];
    let mut poor = Poor::new(&one, same);
    poor.talk().is(Phase::Checking, "точки недостаточно, Stale");
    // N06 · д: третий знает точку следующей эпохи.
    let third = [
        halted[0].clone(),
        halted[1].clone(),
        Say::new("В", 11.0).knows(own, 3),
    ];
    let mut poor = Poor::new(&third, same).gives(1, own, &[3]);
    poor.talk().is(Phase::Checking, "точки недостаточно, Stale");
    // N20 · 4: точка называет высоту, поэтому «начало» голову не доказывает.
    let say = [Say::new("А", 3.0), Say::new("Б", 3.0)].map(|say| say.knows(own, 2));
    let mut poor = Poor::new(&say, |trust| trust).gives(1, own, &[2]);
    poor.stand.pass(0);
    poor.talk().is(Phase::CatchingUp, "");
}

#[test]
fn a_point_is_judged_only_when_every_source_had_its_time() {
    let (own, other) = (row(0), row(199));
    let say = |operator, row| Say::new(operator, 200.0).knows(row, 199);
    let all = [say("А", own), say("Б", own), say("В", other)];
    let mut poor = Poor::alone(&all, same)
        .gives(1, own, &[199])
        .gives(2, other, &[199]);
    for peer in [1, 2] {
        assert!(poor.stand.core.opened(peer).unwrap());
    }
    poor.join(0);
    poor.join(1);
    poor.talk().is(Phase::Checking, "");
    assert!(poor.points.is_empty(), "третьего ждут");
    // Срок первого шага вышел, на втором третий успел.
    poor.stand.pass(WAIT - 200);
    assert!(poor.questions().is_empty());
    poor.stand.pass(200);
    poor.join(2);
    poor.talk().is(Phase::Stopped, "две верные точки");

    // Третьего нет вовсе: его срок вышел дважды.
    let mut poor = Poor::alone(&all, same).gives(1, own, &[199]);
    assert!(poor.stand.core.opened(1).unwrap());
    poor.join(0);
    poor.join(1);
    for _ in 0..2 {
        poor.talk().is(Phase::Checking, "");
        poor.stand.pass(WAIT);
    }
    poor.talk().is(Phase::CatchingUp, "");
}

#[test]
fn a_source_is_not_a_peer() {
    let say = [Say::new("А", 1.0), Say::new("Б", 1.0)];
    let mut poor = Poor::alone(&say, same);
    poor.join(0);
    poor.join(1);
    poor.talk().is(Phase::Seeking, "");
    assert!(poor.stand.asked.is_empty(), "{:?}", poor.stand.asked);
    assert!(poor.stand.core.opened(1).unwrap());
    poor.talk().is(Phase::CatchingUp, "");
    // О голове спросили только пира. Уход источника состояния не меняет.
    assert!(poor.stand.asked.iter().all(|(peer, ..)| *peer == 1));
    assert_eq!(poor.stand.asked.len(), 2);
    poor.stand.core.gone(FIRST).unwrap();
    poor.stand.core.gone(FIRST + 1).unwrap();
    poor.talk().is(Phase::CatchingUp, "");
    poor.stand.core.gone(1).unwrap();
    poor.talk().is(Phase::Seeking, "");
}

#[test]
fn time_is_checked_again_after_an_hour() {
    let say = [Say::new("А", 1.0), Say::new("Б", 1.0)];
    let mut poor = Poor::new(&say, same);
    poor.talk().is(Phase::CatchingUp, "");
    poor.stand.pass(HOUR - 1_000);
    assert!(poor.questions().is_empty());
    poor.stand.pass(1_000);
    let asked = poor.questions();
    assert_eq!(asked.len(), 2);
    let is_time = |question: &_| matches!(question, SourceQuestion::Time(_));
    assert!(asked.iter().all(|(.., asked)| is_time(&asked.question)));
    // Никто не ответил: прежнее время живёт, вопрос повторят после паузы.
    poor.stand.pass(WAIT);
    poor.stand.pass(800);
    assert!(poor.questions().is_empty());
    poor.is(Phase::CatchingUp, "время не подтверждено");
    poor.stand.pass(400);
    assert_eq!(poor.questions().len(), 2);
}

/// N06 · б в одном процессе: время шло, и своей точки перестало хватать.
#[test]
fn a_node_leaves_when_its_point_gets_old() {
    let own = row(0);
    let say = [Say::new("А", 9.999), Say::new("Б", 9.999)].map(|say| say.knows(own, 0));
    let mut poor = Poor::new(&say, same);
    poor.talk().is(Phase::CatchingUp, "");
    poor.stand.pass(5_000);
    poor.talk().is(Phase::Checking, "основание устарело");
    poor.say = poor.say.iter().map(|say| say.clone().halted(10)).collect();
    poor.stand.pass(2_000);
    poor.talk().is(Phase::CatchingUp, "");
}

#[test]
fn sleep_cancels_the_answer_and_the_poll() {
    let say = [Say::new("А", 1.0), Say::new("Б", 1.0)];
    let mut poor = Poor::new(&say, same);
    let questions = poor.questions();
    assert_eq!(questions.len(), 2);
    // Ответ прочли раньше, чем узел заметил сон.
    let asleep = Reading {
        slept: Duration::from_secs(60),
        ..reading(0)
    };
    for (peer, mark, asked) in questions {
        let answer = say[0].answer(LAUNCH, &asked.question, 0).unwrap();
        let seed = SEED + (peer - FIRST) as u8;
        let answer = reply(genesis_of(), seed, asked.nonce, asked.question, answer);
        let message = message(Some(mark), Method::SourceAnswer(Box::new(answer)));
        poor.stand
            .core
            .received(peer, &message, Some(mark), asleep)
            .unwrap();
    }
    poor.stand.act();
    poor.is(Phase::Seeking, "");
    let closed: Vec<_> = poor.stand.closed.iter().collect();
    assert_eq!(
        closed,
        [(&1, &false), (&2, &false), (&11, &false), (&12, &false)]
    );
    // Новые сеансы — новый опрос и вход.
    let core = &mut poor.stand.core;
    assert!(core.opened(3).unwrap());
    assert!(core.source_opened(13, 0).unwrap() && core.source_opened(14, 1).unwrap());
    let later = Reading {
        count: reading(2_000).count,
        ..asleep
    };
    core.tick(later).unwrap();
    let questions = poor.questions();
    assert_eq!(questions.len(), 2);
    for (peer, mark, asked) in questions {
        let answer = say[0].answer(LAUNCH, &asked.question, 2_000).unwrap();
        let seed = SEED + (peer - 13) as u8;
        let answer = reply(genesis_of(), seed, asked.nonce, asked.question, answer);
        let message = message(Some(mark), Method::SourceAnswer(Box::new(answer)));
        poor.stand
            .core
            .received(peer, &message, Some(mark), later)
            .unwrap();
    }
    poor.is(Phase::CatchingUp, "");
}

/// Таблица ответов источника: нарушение закрывает только его сеанс, и ответ в опрос не входит.
#[test]
fn a_bad_source_answer_closes_its_session() {
    let say = [Say::new("А", 1.0), Say::new("Б", 1.0)];
    type Spoil = fn(&AskSource) -> SignedAnswer;
    fn sign(
        seed: u8,
        nonce: Hash,
        question: &SourceQuestion,
        answer: SourceAnswer,
    ) -> SignedAnswer {
        reply(genesis_of(), seed, nonce, question.clone(), answer)
    }
    let bad: [(&str, Spoil); 5] = [
        ("Nonce", |asked| {
            sign(SEED, [77; 32], &asked.question, one_hour())
        }),
        ("Signature", |asked| {
            sign(SEED + 1, asked.nonce, &asked.question, one_hour())
        }),
        ("Question", |asked| {
            sign(
                SEED,
                asked.nonce,
                &SourceQuestion::Latest(Nothing {}),
                one_hour(),
            )
        }),
        ("Unfit", |asked| {
            let missing = SourceAnswer::Missing(LastCheckpoint { last: n(0) });
            sign(SEED, asked.nonce, &asked.question, missing)
        }),
        ("Network", |asked| {
            let other = genesis(LAUNCH + 1);
            reply(
                &other,
                SEED,
                asked.nonce,
                asked.question.clone(),
                one_hour(),
            )
        }),
    ];
    for (why, spoil) in bad {
        let mut poor = Poor::new(&say, same);
        let questions = poor.questions();
        let (peer, mark, asked) = &questions[0];
        let answer = Method::SourceAnswer(Box::new(spoil(asked)));
        poor.stand.hear(*peer, Some(*mark), answer);
        assert_eq!(poor.stand.closed, BTreeMap::from([(FIRST, true)]), "{why}");
        poor.is(Phase::Checking, why);
        // Второй ответил верно, но он один.
        let (peer, mark, asked) = &questions[1];
        let answer = sign(SEED + 1, asked.nonce, &asked.question, one_hour());
        poor.stand
            .hear(*peer, Some(*mark), Method::SourceAnswer(Box::new(answer)));
        poor.talk().is(Phase::Checking, "время не подтверждено");
    }
    // «Перегрузка» и ответ на прежний вопрос сеанса не закрывают.
    let mut poor = Poor::new(&say, same);
    let questions = poor.questions();
    for (peer, mark, _) in &questions {
        poor.stand.hear(*peer, Some(*mark), overload());
    }
    let (peer, mark, asked) = &questions[0];
    let answer = sign(SEED, asked.nonce, &asked.question, one_hour());
    poor.stand
        .hear(*peer, Some(*mark), Method::SourceAnswer(Box::new(answer)));
    poor.is(Phase::Checking, "время не подтверждено");
    assert!(poor.stand.closed.is_empty());
}

fn one_hour() -> SourceAnswer {
    SourceAnswer::Time(TimeNow {
        time: n(LAUNCH + HOUR),
    })
}

/// Точку, которую никто не называл, отбрасывают, сеанс цел. Один запрос на номер.
#[test]
fn a_foreign_point_is_dropped_and_another_is_asked() {
    let (own, other) = (row(0), row(199));
    let say = [Say::new("А", 200.0), Say::new("Б", 200.0)].map(|say| say.knows(own, 199));
    let mut poor = Poor::new(&say, same)
        .gives(1, other, &[199])
        .gives(2, own, &[199]);
    poor.talk().is(Phase::CatchingUp, "");
    assert_eq!(poor.asked_peers(), [(1, 199), (2, 199)]);
    assert!(poor.stand.closed.is_empty());
    assert_eq!(poor.stand.core.trust().own().id, own.ids[199]);

    // Молчащего ждут срок ответа, потом спрашивают другого. Поздний ответ не нужен.
    let mut poor = Poor::new(&say, same).gives(2, own, &[199]);
    poor.stand.pass(100);
    let questions = poor.questions();
    poor.answer(questions);
    let questions = poor.questions();
    poor.answer(questions);
    for who in [FIRST, FIRST + 1] {
        let [(peer, mark, 199)] = poor.wanted()[..] else {
            panic!("источник не спросили")
        };
        assert_eq!(peer, who);
        poor.give(peer, mark, None);
    }
    let [(1, mark, 199)] = poor.wanted()[..] else {
        panic!("спросили не одного")
    };
    poor.stand.pass(WAIT - 1);
    assert!(poor.wanted().is_empty());
    poor.stand.pass(1);
    let [(2, second, 199)] = poor.wanted()[..] else {
        panic!("второго не спросили")
    };
    poor.give(1, mark, Some(&own.point(199)));
    poor.is(Phase::Checking, "");
    poor.give(2, second, Some(&own.point(199)));
    poor.is(Phase::CatchingUp, "");
    // Лишнюю точку никто не просил.
    poor.give(2, second, Some(&own.point(198)));
    assert!(poor.stand.closed.is_empty());
}

/// Гость меняет молчащие сеансы: источники спрашивают раньше него, а опрос и круг кончаются.
#[test]
fn a_guest_with_new_sessions_holds_nobody() {
    let own = row(0);
    let say = [Say::new("А", 200.0), Say::new("Б", 200.0)].map(|say| say.knows(own, 199));
    let mut poor = Poor::new(&say, own_100).gives(FIRST + 1, own, &[199]);
    poor.talk().is(Phase::CatchingUp, "не проверена");
    assert_eq!(poor.points[..2], [(FIRST, 199), (FIRST + 1, 199)]);

    // Точки нет ни у кого. Каждый спрошенный гость уходит, и на его место приходит новый.
    let mut poor = Poor::new(&say, own_100);
    poor.stand.pass(100);
    let mut guest = 20;
    for _ in 0..60 {
        let questions = poor.questions();
        poor.answer(questions);
        for (peer, mark, _) in poor.wanted() {
            if (FIRST..FIRST + 2).contains(&peer) {
                poor.give(peer, mark, None);
            } else {
                guest += 1;
                assert!(poor.stand.core.opened(guest).unwrap());
                poor.stand.core.gone(peer).unwrap();
            }
        }
        poor.stand.pass(100);
    }
    poor.is(Phase::Checking, "NoBody { number: 199 }");
}

/// Байты держат только для названных точек, сколько бы пиров ни дали своих, и только до конца опроса.
#[test]
fn only_named_points_are_kept() {
    let (own, other) = (row(0), row(100));
    // Два номера, об одном из них источники спорят: три названные точки.
    let say = [(own, 199), (own, 198), (other, 198)];
    let names = ["А", "Б", "В"];
    let say = [0, 1, 2].map(|at| Say::new(names[at], 200.0).knows(say[at].0, say[at].1));
    let mut poor = Poor::new(&say, same);
    for peer in 3..8 {
        assert!(poor.stand.core.opened(peer).unwrap());
    }
    // Третья история: её точек не называл никто.
    let foreign = Row::new(genesis_of(), 199, 190, 9);
    let mut most = 0;
    poor.stand.pass(100);
    for _ in 0..200 {
        let questions = poor.questions();
        poor.answer(questions);
        let wanted = poor.wanted();
        let mut numbers: Vec<_> = wanted.iter().map(|(.., number)| *number).collect();
        numbers.sort();
        numbers.dedup();
        assert_eq!(numbers.len(), wanted.len(), "два запроса одного номера");
        for (peer, mark, number) in wanted {
            let row = match peer {
                6 => own,
                7 => other,
                _ => &foreign,
            };
            poor.give(peer, mark, Some(&row.point(number)));
            most = most.max(poor.stand.core.kept());
        }
    }
    // Второй и третий назвали разные точки 198: узел остановлен, байтов больше нет.
    poor.is(Phase::Stopped, "две верные точки");
    // Третья точка закончила опрос, поэтому между ответами видно не больше двух.
    assert_eq!((most, poor.stand.core.kept()), (2, 0));
    assert!(poor.stand.closed.values().all(|is_violation| !is_violation));
}

/// Ряд из трёх точек: негодное звено заменяет другой пир, перезапуск ряд не отменяет.
#[test]
fn the_way_back_survives_a_bad_link_and_a_new_run() {
    let (own, other) = (row(0), row(99));
    let start = |trust: Trust| {
        let (trust, _) = take(trust, &own.point(96));
        let (trust, accepted) = take(trust, &own.point(100));
        assert_eq!(accepted, Accepted::Unchecked);
        trust
    };
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)];
    let mut poor = Poor::new(&say, start)
        .gives(1, other, &[99])
        .gives(2, own, &[99, 98]);
    poor.talk().is(Phase::CatchingUp, "звено 99 негодно");
    assert!(poor.stand.closed.is_empty());
    // Точку 97 не дал никто: пометка остаётся, всех спросили по разу.
    assert_eq!(poor.stand.core.trust().wanted(), Some(97));
    let asked = poor
        .points
        .iter()
        .filter(|(_, number)| *number == 97)
        .count();
    assert_eq!(asked, 4);
    // Новый пир паузы не ждёт.
    assert!(poor.stand.core.opened(3).unwrap());
    assert_eq!(
        poor.wanted()
            .iter()
            .map(|(peer, _, number)| (*peer, *number))
            .collect::<Vec<_>>(),
        [(3, 97)]
    );
    // Перезапуск: ряд ведут от своей точки заново.
    let Poor { stand, .. } = poor;
    let Stand { core, _folder, .. } = stand;
    drop(core);
    let files = World::new().files(&_folder);
    assert_eq!(files.trust.wanted(), Some(99));
    let mut poor = Poor::over(&say, files, _folder).gives(1, own, &[97, 98, 99]);
    assert!(poor.stand.core.opened(1).unwrap());
    poor.join(0);
    poor.join(1);
    poor.talk()
        .is(Phase::CatchingUp, "связь со своей историей проверена");
    assert_eq!(poor.asked_peers(), [(1, 99), (1, 98), (1, 97)]);
    assert_eq!(poor.stand.core.trust().wanted(), None);
}

/// Последний пир ушёл, а источник дал звено, которое расходится со своей точкой. В «Ищет пиров»
/// остановка невозможна, поэтому ответ не берут, а звено просят снова.
#[test]
fn a_link_that_comes_without_peers_is_asked_again() {
    let (own, other) = (row(0), row(99));
    let start = |trust: Trust| take(take(trust, &own.point(99)).0, &other.point(101)).0;
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)];
    let mut poor = Poor::alone(&say, start).gives(3, other, &[100]);
    poor.join(0);
    poor.join(1);
    assert!(poor.stand.core.opened(1).unwrap());
    let [(FIRST, mark, 100)] = poor.wanted()[..] else {
        panic!("источник не спросили")
    };
    poor.stand.core.gone(1).unwrap();
    poor.give(FIRST, mark, Some(&other.point(100)));
    poor.is(Phase::Seeking, "");
    assert_eq!(poor.stand.core.trust().wanted(), Some(100));
    assert!(poor.stand.core.opened(3).unwrap());
    poor.talk().is(Phase::Stopped, "противоречит своей истории");
}

/// Пауза вышла, пока новый пир ещё думает: второго запроса того же номера нет.
#[test]
fn one_link_is_asked_once_at_a_time() {
    let own = row(0);
    let start = |trust: Trust| take(take(trust, &own.point(96)).0, &own.point(99)).0;
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)];
    let mut poor = Poor::new(&say, start);
    poor.talk().is(Phase::CatchingUp, "");
    assert!(poor.stand.core.opened(3).unwrap());
    let [(3, mark, 98)] = poor.wanted()[..] else {
        panic!("нового пира не спросили")
    };
    poor.stand.pass(5_000);
    assert!(poor.wanted().is_empty(), "второй запрос");
    poor.give(3, mark, Some(&own.point(98)));
    assert_eq!(poor.stand.core.trust().wanted(), Some(97));
}

/// Опрос и ряд назад просят один номер, источники назвали на нём две точки: запрос в пути один.
#[test]
fn the_poll_takes_over_the_question_of_the_way_back() {
    let (own, other) = (row(0), row(98));
    let start = |trust: Trust| take(take(trust, &own.point(96)).0, &own.point(99)).0;
    let say = ["А", "Б", "В"].map(|operator| Say::new(operator, 111.0));
    let [a, b, c] = say;
    let say = [a.knows(own, 98), b.knows(own, 98), c.knows(other, 98)];
    let mut poor = Poor::alone(&say, start);
    for who in 0..3 {
        poor.join(who);
    }
    assert!(poor.stand.core.opened(1).unwrap());
    let [(FIRST, mark, 98)] = poor.wanted()[..] else {
        panic!("звено не просят")
    };
    for _ in 0..4 {
        let questions = poor.questions();
        poor.answer(questions);
    }
    assert!(poor.wanted().is_empty(), "второй запрос");
    poor.give(FIRST, mark, Some(&own.point(98)));
    assert_eq!(poor.stand.core.kept(), 1, "ответ потерян");
    let wanted = poor.wanted();
    assert!(matches!(wanted[..], [(12, _, 98)]), "{wanted:?}");
}

/// Никто не дал звена: всех спрашивают снова после паузы повтора.
#[test]
fn a_missing_link_is_asked_again_after_a_pause() {
    let own = row(0);
    let start = |trust: Trust| take(take(trust, &own.point(97)).0, &own.point(99)).0;
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)];
    let mut poor = Poor::new(&say, start);
    poor.talk().is(Phase::CatchingUp, "");
    assert_eq!(poor.points.len(), 4);
    poor.stand.pass(500);
    assert!(poor.wanted().is_empty());
    poor.stand.pass(700);
    poor.talk();
    assert_eq!(poor.points.len(), 8);
}

/// Семнадцатая сверка: узел жив, состояние прежнее, оператор видит оба действия.
#[test]
fn too_many_open_links_do_not_end_the_node() {
    let own = row(0);
    let many = |trust: Trust| {
        let numbers = (0..17).map(|at| 101 + 2 * at);
        numbers.fold(trust, |trust, number| take(trust, &own.point(number)).0)
    };
    let say = [Say::new("А", 199.0), Say::new("Б", 199.0)].map(|say| say.knows(own, 199));
    let mut poor = Poor::new(&say, many).gives(1, own, &[199]);
    poor.talk().is(
        Phase::Checking,
        "ждите старых точек или начните журнал основания заново",
    );
    assert_eq!(poor.stand.core.trust().own().number, 133);
    // Повтор того же оператору не говорят.
    let told = poor.stand.told.matches("слишком много").count();
    poor.stand.pass(2_000);
    poor.talk();
    assert_eq!(
        (told, poor.stand.told.matches("слишком много").count()),
        (1, 1)
    );
}

/// Узел сам не источник, а из точек даёт только свою последнюю.
#[test]
fn a_node_gives_only_its_last_point() {
    let own = row(0);
    let say = [Say::new("А", 101.0), Say::new("Б", 101.0)];
    let mut poor = Poor::new(&say, own_100);
    poor.talk();
    let ask = |number| Method::AskCheckpoint(CheckpointRequest { number: n(number) });
    for (number, is_known) in [(100, true), (99, false), (101, false)] {
        poor.stand.hear(1, None, ask(number));
        let Some(Method::Checkpoint(answer)) = poor.stand.replies.pop() else {
            panic!("ответа нет")
        };
        match answer {
            CheckpointAnswer::Found(found) if is_known => {
                let header = &found.proof.confirmation.source.header;
                assert_eq!(proof::block_id(header), own.ids[100]);
            }
            CheckpointAnswer::Absent(_) if !is_known => {}
            other => panic!("{number}: {other:?}"),
        }
    }
    let question = SourceQuestion::Checkpoint(CheckpointNumber { number: n(100) });
    let nonce = [5; 32];
    poor.stand
        .hear(1, None, Method::AskSource(AskSource { nonce, question }));
    assert_eq!(poor.stand.replies.pop(), Some(overload()));
}
