//! Ответы N13, N15 и N16 из docs/d3/a07-examples.md записаны до первого прогона. Сокета здесь нет.

use super::*;
use crate::json::Json;
use format::moves::{PartAnswer, PartRequest};
use format::net::{Data, Relayed};
use std::collections::BTreeSet;
use std::sync::LazyLock;

const G: &str = "TESTNET";
const MEBIBYTE: usize = 1024 * 1024;

pub(crate) fn n(value: u64) -> Positive {
    Num::new(value).unwrap()
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

/// Байты образца. Файл большой, а берут из него сотни раз.
fn bytes_of(name: &str) -> Vec<u8> {
    static FILE: LazyLock<Json> =
        LazyLock::new(|| Json::read(include_str!("../../../../docs/d2/format-net-samples.json")));
    FILE.at("образцы").at(name).at("hex").hex()
}

/// Имя образца начинается с класса: «К3 статус».
pub(crate) fn sample(name: &str) -> Message {
    let class = name.chars().nth(1).and_then(|digit| digit.to_digit(10));
    Message::read(CLASSES[class.unwrap() as usize - 1], &bytes_of(name)).unwrap()
}

/// По одному сообщению класса, которому вопрос не нужен.
pub(crate) fn any(class: Class) -> Message {
    sample(match class {
        K1 => "К1 голос",
        K2 => "К2 подготовка",
        K3 => "К3 статус",
        K4 => "К4 запрос истории",
        K5 => "К5 пересылаемые данные",
        _ => "К6 запись адреса",
    })
}

pub(crate) fn vote(committee: &str, height: u64) -> Message {
    let message = any(K1);
    let Method::Vote(mut body) = message.method().clone() else {
        panic!("не голос")
    };
    body.message.place.committee = label(committee);
    body.message.place.height = n(height);
    Message::new(K1, message.envelope().clone(), Method::Vote(body)).unwrap()
}

/// Сообщение К5 с `length` байт данных.
pub(crate) fn bulk(length: usize) -> Message {
    let data = Data::new(vec![7; length]).unwrap();
    let method = Method::Relayed(Relayed { relay: n(1), data });
    Message::new(K5, any(K5).envelope().clone(), method).unwrap()
}

/// По одному вопросу класса. В образцах сети вопроса К5 нет.
fn question(class: Class) -> Message {
    if class != K5 {
        return any(class);
    }
    let method = Method::AskPart(PartRequest {
        snapshot: [7; 32],
        number: Num::new(0).unwrap(),
    });
    Message::new(K5, any(K5).envelope().clone(), method).unwrap()
}

/// Ответ К5 «нет такой части».
fn no_part(number: u64) -> Message {
    let envelope = reply("К5 перегрузка", number).envelope().clone();
    Message::new(K5, envelope, Method::Part(PartAnswer::Absent(Nothing {}))).unwrap()
}

/// То же содержание ответом на вопрос `number`.
fn reply(name: &str, number: u64) -> Message {
    let message = sample(name);
    let envelope = Envelope {
        reply_to: Some(n(number)),
        ..message.envelope().clone()
    };
    Message::new(message.class(), envelope, message.method().clone()).unwrap()
}

/// Просьба отправить. Метку берут свою, номер в сообщении ничего не значит.
pub(crate) fn with(message: &Message, mark: u64, is_own_vote: bool) -> Outgoing {
    Outgoing {
        class: message.class(),
        method: message.method().clone(),
        reply_to: message.envelope().reply_to,
        mark,
        is_own_vote,
    }
}

/// Один конец сеанса и поток, который к нему приходит.
struct End {
    exchange: Exchange,
    joiner: Joiner,
    /// Номер последнего сообщения, которое дали через [`End::give`].
    number: u64,
}

impl End {
    fn new() -> Self {
        Self {
            exchange: Exchange::new(label(G)),
            joiner: Joiner::default(),
            number: 0,
        }
    }

    fn feed(&mut self, mut stream: &[u8]) -> Result<(), Closed> {
        while let Some((class, bytes)) = self.joiner.next(&mut stream).map_err(Closed::Form)? {
            self.exchange.accept(&self.joiner, class, &bytes)?;
        }
        Ok(())
    }

    fn bytes(&mut self, class: Class, bytes: &[u8]) -> Result<(), Closed> {
        let parts: Vec<_> = pieces(class, bytes).unwrap().collect();
        self.feed(&parts.concat())
    }

    /// Пир прислал сообщение целиком, со следующим номером.
    fn give(&mut self, message: &Message) -> Result<(), Closed> {
        self.number += 1;
        let message = message.clone().numbered(n(self.number));
        self.bytes(message.class(), &message.write())
    }

    fn fill(&mut self, message: &Message, count: usize) {
        for _ in 0..count {
            assert_eq!(self.give(message), Ok(()));
        }
    }

    fn put(&mut self, message: &Message) -> bool {
        self.exchange.put(with(message, 0, false)).unwrap()
    }

    /// Всё, что ждёт вызывающего.
    fn received(&mut self) -> Vec<Received> {
        std::iter::from_fn(|| self.exchange.receive()).collect()
    }

    fn pieces(&mut self) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| self.exchange.next_piece().unwrap()).collect()
    }

    /// Всё, что ждёт отправки, в порядке завершения.
    fn sent(&mut self) -> Vec<Message> {
        let stream = self.pieces().concat();
        let (mut stream, mut joiner) = (&stream[..], Joiner::default());
        std::iter::from_fn(|| joiner.next(&mut stream).unwrap())
            .map(|(class, bytes)| Message::read(class, &bytes).unwrap())
            .collect()
    }

    /// Ответы, которые ждут отправки: код метода и номер вопроса.
    fn replies(&mut self) -> Vec<(u8, u64)> {
        let replies = self.sent().into_iter();
        replies
            .map(|message| {
                let number = message.envelope().reply_to.expect("не ответ");
                (message.method().code(), number.get())
            })
            .collect()
    }
}

fn heights(messages: impl IntoIterator<Item = Message>) -> Vec<u64> {
    let heights = messages.into_iter().map(|message| {
        let (_, height) = height(message.method()).expect("сообщение без высоты");
        height.get()
    });
    heights.collect()
}

const OVERLOAD: u8 = 1;

/// Очередь приёма К5: три сообщения, ровно 2 МиБ.
fn full_of_bytes() -> End {
    let extra = bulk(1).write().len() - 1;
    let mut end = End::new();
    end.fill(&bulk(1_000_000), 2);
    end.fill(&bulk(BYTES - 2 * (1_000_000 + extra) - extra), 1);
    end
}

/// N13 · а–ж и к–м. Отличия от примеров: вместо пары 2/2 стоит (1, 1), другой в P1 нет; длины взяты у образцов.
/// N13 · н — строка 1, её держит открытие сеанса: `tests::nothing_goes_before_the_pair`.
#[test]
fn n13_the_first_matching_row_gives_the_answer() {
    let status = any(K3);

    // а: строка 8.
    let mut end = End::new();
    assert_eq!(end.give(&status), Ok(()));
    let message = status.clone().numbered(n(1));
    let expected = Received {
        message,
        mark: None,
    };
    assert_eq!(end.received(), [expected]);
    assert_eq!(end.sent(), []);

    // б и в: строка 2. Верного К2 в 1 МиБ не бывает, поэтому предел проверен на заголовке куска.
    let header = |total: usize| [&[K2 as u8, 1][..], &(total as u32).to_be_bytes()].concat();
    assert_eq!(End::new().feed(&header(MEBIBYTE)), Ok(()));
    let over = End::new().feed(&header(MEBIBYTE + 1));
    assert_eq!(over, Err(Closed::Form(Refusal::Limit)));

    // г: строка 4.
    let submit = sample("К3 подача");
    let envelope = Envelope {
        chain_id: label("OTHER"),
        ..submit.envelope().clone()
    };
    let other = Message::new(K3, envelope, submit.method().clone()).unwrap();
    assert_eq!(End::new().give(&other), Err(Closed::OtherNetwork));
    // Строка 3 раньше строки 4: неверен и номер.
    let mut end = End::new();
    end.fill(&status, 1);
    let repeated = end.bytes(K3, &other.numbered(n(1)).write());
    assert_eq!(repeated, Err(Closed::Form(Refusal::Order)));

    // д: строка 3.
    let mut bytes = submit.write();
    assert_eq!(bytes[..2], [0, 1], "wire_v");
    bytes[1] = 2;
    let refused = End::new().bytes(K3, &bytes);
    assert_eq!(refused, Err(Closed::Form(Refusal::Version)));

    // е и ж: строка 5. Подпись `net` не проверяет, поэтому ответ одинаков.
    for is_damaged in [false, true] {
        let mut end = End::new();
        end.fill(&status, MESSAGES);
        let mut bytes = submit.clone().numbered(n(65)).write();
        if is_damaged {
            *bytes.last_mut().unwrap() ^= 1;
        }
        assert_eq!(end.bytes(K3, &bytes), Ok(()));
        assert_eq!(end.received().len(), MESSAGES);
        assert_eq!(end.replies(), [(OVERLOAD, 65)]);
    }

    // к: строка 5. Вопроса К2 в 600 КиБ не бывает. Числа примера проверены на очереди, а ответ — на К5,
    // где те же байты занимают данные, а вопрос мал.
    let mut line = Line::default();
    for item in 0..10 {
        assert!(line.put(item, MEBIBYTE * 3 / 2 / 10, |_| None));
    }
    assert!(!line.put(10, 600 * 1024, |_| None));
    let mut end = full_of_bytes();
    assert_eq!(end.give(&question(K5)), Ok(()));
    assert_eq!(end.received().len(), 3);
    assert_eq!(end.replies(), [(OVERLOAD, 4)]);

    // л и м: строка 3.
    let greeting = End::new().bytes(Class::Hello, &bytes_of("приветствие P1"));
    assert!(matches!(greeting, Err(Closed::Form(_))), "{greeting:?}");
    let mut bytes = status.write();
    assert_eq!(bytes[10], 51, "код метода");
    bytes[10] = 200;
    let unknown = End::new().bytes(K3, &bytes);
    assert_eq!(unknown, Err(Closed::Form(Refusal::Code)));
}

/// N13 · з, и, о, п, р, с: подпись, право и эпоху проверил вызывающий, `net` исполняет реакцию.
#[test]
fn n13_the_verdict_gets_the_reaction_of_the_class() {
    let now = Instant::now();
    let give = |end: &mut End, message: &Message| {
        assert_eq!(end.give(message), Ok(()));
        end.exchange.receive().unwrap()
    };
    let wrong = Verdict::NotPermitted;

    // з и о: первые два отброшены, третье за 5 минут закрывает сеанс. У К1 и К6 так же.
    for class in [K1, K2, K6] {
        let mut end = End::new();
        for (seconds, verdict, expected) in [
            (0, wrong, Ok(true)),
            (150, Verdict::OtherNetwork, Ok(true)),
            (300, wrong, Err(Closed::Wrong)),
        ] {
            let received = give(&mut end, &any(class));
            let now = now + Duration::from_secs(seconds);
            assert_eq!(end.exchange.judge(&received, verdict, now), expected);
        }
        assert_eq!(end.sent(), [], "{class:?}");
    }

    // п.
    for class in [K4, K5] {
        let mut end = End::new();
        let received = give(&mut end, &any(class));
        let result = end.exchange.judge(&received, wrong, now);
        assert_eq!(result, Err(Closed::Wrong));
    }

    // и и р: отказ с номером вопроса, и третий раз тоже.
    let reasons = [
        (Verdict::OtherNetwork, Rejection::Form),
        (wrong, Rejection::Permission),
    ];
    for (verdict, why) in reasons {
        let mut end = End::new();
        for number in 1..=3 {
            let received = give(&mut end, &sample("К3 подача"));
            assert_eq!(end.exchange.judge(&received, verdict, now), Ok(true));
            let sent = end.sent();
            assert_eq!(sent.len(), 1);
            assert_eq!(*sent[0].method(), Method::Reject(why));
            assert_eq!(sent[0].envelope().reply_to, Some(n(number)));
        }
        // Отказы К3 в счёт нарушений не входят.
        let received = give(&mut end, &any(K2));
        assert_eq!(end.exchange.judge(&received, wrong, now), Ok(true));
    }

    // с.
    let mut end = End::new();
    for _ in 0..3 {
        let received = give(&mut end, &any(K2));
        let verdict = Verdict::UnknownEpoch;
        assert_eq!(end.exchange.judge(&received, verdict, now), Ok(true));
    }
    assert_eq!(end.sent(), []);
}

/// На неверный ответ К3 отказом не отвечают: пир ни о чём не спрашивал.
#[test]
fn a_wrong_reply_gets_no_reject() {
    let mut end = End::new();
    assert!(end.put(&any(K3)));
    end.sent();
    end.give(&reply("К3 ответ записью", 1)).unwrap();
    let received = end.exchange.receive().unwrap();
    let now = Instant::now();
    let result = end.exchange.judge(&received, Verdict::NotPermitted, now);
    assert_eq!((result, end.sent()), (Ok(true), vec![]));
}

/// Отказу не хватило места: вызывающий об этом знает.
#[test]
fn a_reject_without_a_place_is_reported() {
    let mut end = End::new();
    end.give(&any(K3)).unwrap();
    let received = end.exchange.receive().unwrap();
    for _ in 0..MESSAGES {
        assert!(end.put(&any(K3)));
    }
    let now = Instant::now();
    let result = end.exchange.judge(&received, Verdict::NotPermitted, now);
    assert_eq!(result, Ok(false));
}

/// Считают нарушения за 10 минут, а не за всё время.
#[test]
fn old_violations_are_forgotten() {
    let start = Instant::now();
    for (third, expected) in [(599, Err(Closed::Wrong)), (600, Ok(true))] {
        let mut end = End::new();
        end.fill(&any(K2), 3);
        let received = end.received();
        let mut judge = |at: usize, seconds| {
            let now = start + Duration::from_secs(seconds);
            end.exchange
                .judge(&received[at], Verdict::NotPermitted, now)
        };
        assert_eq!((judge(0, 0), judge(1, 300)), (Ok(true), Ok(true)));
        assert_eq!(judge(2, third), expected, "{third}");
    }

    // Истекло одно нарушение — остальные ещё в счёте. Три в один миг тоже закрывают сеанс.
    for (seconds, last) in [(&[0, 300, 600, 700][..], 3), (&[0, 0, 0], 2)] {
        let mut end = End::new();
        end.fill(&any(K2), seconds.len());
        for (at, received) in end.received().iter().enumerate() {
            let now = start + Duration::from_secs(seconds[at]);
            let got = end.exchange.judge(received, Verdict::NotPermitted, now);
            assert_eq!(got.is_err(), at == last, "{seconds:?} {at}");
        }
    }
}

/// N15, приём К1 и К6.
#[test]
fn n15_a_full_queue_of_votes_and_addresses() {
    // а: вытеснена решённая высота, хотя она стоит не первой.
    let mut end = End::new();
    end.exchange.finalize(label("KA"), n(500));
    end.fill(&vote("KA", 501), 10);
    end.fill(&vote("KA", 499), 1);
    end.fill(&vote("KA", 501), 53);
    end.give(&vote("KA", 502)).unwrap();
    let got = heights(end.received().into_iter().map(|received| received.message));
    assert_eq!(got, [vec![501; 63], vec![502]].concat());

    // б. Ответа нет, у К1 «перегрузки» не бывает.
    end.fill(&vote("KA", 501), MESSAGES);
    end.give(&vote("KA", 502)).unwrap();
    let got = heights(end.received().into_iter().map(|received| received.message));
    assert_eq!(got, [501; MESSAGES]);
    assert_eq!(end.sent(), []);

    // д.
    end.fill(&any(K6), MESSAGES + 1);
    assert_eq!(end.received().len(), MESSAGES);
    assert_eq!(end.sent(), []);
}

/// N15 · в: очередь отправки К1 полна, собственный голос стоит первым.
#[test]
fn n15_an_own_vote_stays_and_the_oldest_other_goes() {
    let mut end = End::new();
    let own = with(&vote("KA", 501), 0, true);
    assert_eq!(end.exchange.put(own), Ok(true));
    for round in 0..63 {
        assert!(end.put(&vote("KA", 600 + round)));
    }
    // Последним встало своё сообщение, которое не голос: ему вытеснять можно, и вытеснить его можно.
    assert!(end.put(&vote("KA", 700)));
    let expected: Vec<u64> = [501].into_iter().chain(601..663).chain([700]).collect();
    assert_eq!(heights(end.sent()), expected);
}

/// N15 · г, е, ж: чужая полная очередь не мешает, на запрос К4 уходит «перегрузка», К2 не ставят.
#[test]
fn n15_a_full_queue_stops_only_its_class() {
    // г. То же с полной К3: правило одно.
    for class in [K3, K5] {
        let mut end = End::new();
        end.fill(&any(class), MESSAGES);
        end.give(&vote("KA", 502)).unwrap();
        let first = end.exchange.receive().unwrap();
        assert_eq!(first.message.class(), K1);
        assert_eq!(end.sent(), [], "{class:?}");
    }

    // е: «перегрузка» пришла спросившему с его меткой.
    let (mut asking, mut full) = (End::new(), End::new());
    full.fill(&any(K4), MESSAGES);
    let question = with(&any(K4), 77, false);
    assert_eq!(asking.exchange.put(question), Ok(true));
    let asked = asking.sent().remove(0);
    full.give(&asked).unwrap();
    assert_eq!(full.received().len(), MESSAGES);
    assert_eq!(full.replies(), [(OVERLOAD, 65)]);
    asking.give(&reply("К4 перегрузка", 1)).unwrap();
    let got = asking.exchange.receive().unwrap();
    assert_eq!(
        (got.message.method().code(), got.mark),
        (OVERLOAD, Some(77))
    );

    // ж.
    let mut end = End::new();
    for _ in 0..MESSAGES {
        assert!(end.put(&any(K2)));
    }
    assert!(!end.put(&any(K2)));
    assert_eq!(end.sent().len(), MESSAGES);

    // Ответ К2 и К3 не поместился: «перегрузки» нет, вызывающий повторит сам.
    for (question, answer) in [(any(K2), "К2 свидетельство"), (any(K3), "К3 ответ записью")]
    {
        let mut end = End::new();
        for _ in 0..MESSAGES {
            assert!(end.put(&question));
        }
        assert!(!end.put(&reply(answer, 1)));
        assert_eq!(end.sent().len(), MESSAGES, "{answer}");
    }
}

/// N16 · а и б. N16 · в исполняет вызывающий: счётчик не знает, что записано в журнале, и не кончается.
#[test]
fn n16_pauses_double_to_a_minute() {
    let seconds = |pause: Duration| pause.as_secs_f64();
    let mut pause = Pause::default();
    let pauses: Vec<f64> = (0..100).map(|_| seconds(pause.next(100))).collect();
    assert_eq!(pauses[..8], [1., 2., 4., 8., 16., 32., 60., 60.]);
    assert_eq!(pauses[..7].iter().sum::<f64>(), 123.);
    assert_eq!(pauses[8..], [60.; 92]);

    for chance in (0..=400).chain([u64::MAX]) {
        let mut pause = Pause::default();
        for even in &pauses[..8] {
            let got = seconds(pause.next(chance));
            assert!((even * 0.9..=even * 1.1).contains(&got), "{chance} {got}");
            assert!(got <= 60., "{chance} {got}");
        }
    }
    let differ: BTreeSet<_> = (0..201)
        .map(|chance| Pause::default().next(chance))
        .collect();
    assert_eq!(differ.len(), 201);
}

/// Числа без случая: прогон всегда один.
fn noise() -> impl FnMut() -> usize {
    let mut state = 1u64;
    move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as usize
    }
}

/// 63 набора непустых очередей. Остальные классы пусты или непусты как угодно.
#[test]
fn every_class_gets_five_of_any_hundred_pieces() {
    let mut noise = noise();
    for set in 1..1usize << CLASSES.len() {
        let is_in = |set: usize, class: Class| set >> place(class) & 1 == 1;
        for is_noisy in [false, true] {
            let mut turn = Turn::default();
            let got: Vec<Class> = (0..300)
                .map(|_| {
                    let ready = set | if is_noisy { noise() } else { 0 };
                    turn.next(|class| is_in(ready, class)).unwrap()
                })
                .collect();
            for class in CLASSES.into_iter().filter(|class| is_in(set, *class)) {
                for window in got.windows(100) {
                    let count = window.iter().filter(|got| **got == class).count();
                    assert!(count >= 5, "{set:06b} {is_noisy} {class:?}: {count}");
                }
            }
            if !is_noisy {
                assert!(got.iter().all(|class| is_in(set, *class)));
            }
        }
    }
    assert_eq!(Turn::default().next(|_| false), None);

    // Места К2–К6 не стоят подряд, и на стыке кругов тоже.
    let mut turn = Turn::default();
    let full: Vec<Class> = (0..40).map(|_| turn.next(|_| true).unwrap()).collect();
    assert!(full.windows(2).all(|pair| pair.contains(&K1)));
}

/// То же на самих очередях: в отправке считают куски, в приёме — сообщения.
#[test]
fn queues_are_served_by_the_table() {
    let mut end = End::new();
    // Длинное сообщение начато раньше голосов и не держит их до своего конца.
    assert!(end.put(&bulk(1_000_000)));
    let start = end.exchange.next_piece().unwrap().unwrap();
    assert_eq!(start[..2], [K5 as u8, 1]);
    for class in CLASSES {
        for _ in 0..63 {
            assert!(end.put(&any(class)));
        }
    }
    let pieces = end.pieces();
    let first = pieces[..40].chunks(20);
    for round in first {
        let count = |class| round.iter().filter(|piece| piece[0] == class as u8).count();
        assert_eq!(CLASSES.map(count), [15, 1, 1, 1, 1, 1]);
    }

    let mut end = End::new();
    for class in CLASSES {
        end.fill(&any(class), MESSAGES);
    }
    let received = end.received();
    assert_eq!(received.len(), 6 * MESSAGES);
    for round in received[..80].chunks(20) {
        let count = |class| {
            round
                .iter()
                .filter(|got| got.message.class() == class)
                .count()
        };
        assert_eq!(CLASSES.map(count), [15, 1, 1, 1, 1, 1]);
    }

    // Круги сторон отдельны: при чередовании каждая проходит свой.
    let mut end = End::new();
    for class in CLASSES {
        end.fill(&any(class), 20);
        for _ in 0..20 {
            assert!(end.put(&any(class)));
        }
    }
    let mut counts = [[0; 6]; 2];
    for _ in 0..20 {
        let got = end.exchange.receive().unwrap().message.class();
        let piece = end.exchange.next_piece().unwrap().unwrap();
        counts[0][place(got)] += 1;
        counts[1][usize::from(piece[0]) - 1] += 1;
    }
    assert_eq!(counts, [[15, 1, 1, 1, 1, 1]; 2]);
}

/// 2 МиБ кончаются раньше 64 сообщений, а 64 сообщения — раньше 2 МиБ. Пределы сторон отдельны.
#[test]
fn a_queue_ends_at_bytes_or_at_messages() {
    let history = reply("К4 история", 41);
    let size = history.write().len();
    let fits = BYTES / size;
    assert!(fits < MESSAGES, "{fits}");
    let mut end = End::new();
    for _ in 0..fits {
        assert!(end.put(&history));
    }
    assert!(!end.put(&history));
    // Не поместился ответ К4, поэтому спросившему уходит «перегрузка», и она первая.
    let sent = end.sent();
    assert_eq!(sent.len(), fits + 1);
    assert_eq!(sent[0].method().code(), OVERLOAD);
    assert_eq!(sent[0].envelope().reply_to, Some(n(41)));

    // Ровно 2 МиБ помещаются, ещё одно малое — нет.
    let mut end = full_of_bytes();
    assert_eq!(end.exchange.incoming[place(K5)].bytes, BYTES);
    end.fill(&any(K5), 1);
    assert_eq!(end.received().len(), 3);

    for class in CLASSES {
        let mut end = End::new();
        for _ in 0..MESSAGES {
            assert!(end.put(&any(class)));
        }
        end.sent();
        end.fill(&question(class), MESSAGES + 1);
        assert_eq!(end.received().len(), MESSAGES, "{class:?}");
        let is_answered = !matches!(class, K1 | K6);
        let expected = is_answered.then_some((OVERLOAD, 65));
        assert_eq!(end.replies(), Vec::from_iter(expected), "{class:?}");
        for _ in 0..MESSAGES {
            assert!(end.put(&any(class)));
        }
        if class != K1 {
            assert!(!end.put(&any(class)), "{class:?}");
        }
    }

    // Не поместился и ответ К5.
    let mut end = End::new();
    assert!(end.put(&bulk(1_000_000)) && end.put(&bulk(1_000_000)));
    for number in 1..=62 {
        assert!(end.put(&no_part(number)));
    }
    assert!(!end.put(&no_part(63)));
    assert_eq!(end.sent()[0].envelope().reply_to, Some(n(63)));
}

/// Начатое сообщение держит место, пока не ушёл его последний кусок.
#[test]
fn a_started_message_holds_its_place() {
    let mut end = End::new();
    let big = bulk(1_000_000);
    assert!(end.put(&big) && end.put(&big));
    let count = big.write().len().div_ceil(16_376);
    for at in 0..count {
        assert!(!end.put(&big), "{at}");
        end.exchange.next_piece().unwrap().unwrap();
    }
    assert!(end.put(&big));
    assert!(!end.put(&big));

    let mut end = End::new();
    for _ in 0..MESSAGES {
        assert!(end.put(&bulk(20_000)));
    }
    end.exchange.next_piece().unwrap();
    assert!(!end.put(&any(K5)));
    end.exchange.next_piece().unwrap();
    assert!(end.put(&any(K5)));
}

/// «Перегрузка» стоит отдельно: место одно, очередь она не меняет, и на неё не отвечают.
#[test]
fn an_overload_has_one_place_of_its_own() {
    for class in [K2, K3, K4, K5] {
        let notice = |number| reply(&format!("К{} перегрузка", class as u8), number);
        let question = question(class);
        for is_first in [true, false] {
            let mut end = End::new();
            for mark in [71, 72] {
                let asked = with(&question, mark, false);
                assert_eq!(end.exchange.put(asked), Ok(true));
            }
            end.sent();
            let fill = |end: &mut End| end.fill(&any(class), MESSAGES);
            if !is_first {
                fill(&mut end);
            }
            end.give(&notice(1)).unwrap();
            end.give(&notice(2)).unwrap();
            if is_first {
                fill(&mut end);
            }
            let received = end.received();
            assert_eq!(received.len(), MESSAGES + 1, "{class:?}");
            assert_eq!(received[0].message.method().code(), OVERLOAD);
            assert_eq!(received[0].mark, Some(71), "{class:?}");
            assert_eq!(end.sent(), [], "{class:?}");
            // Вторую отбросили, поэтому её вопрос ещё ждёт.
            end.give(&notice(2)).unwrap();
            assert_eq!(end.exchange.receive().unwrap().mark, Some(72));
        }

        // В отправке: первая раньше очереди, вторую отбросили. Её ставит и сам вызывающий.
        let mut end = End::new();
        assert!(end.put(&notice(8)));
        for _ in 0..MESSAGES {
            assert!(end.put(&question));
        }
        assert!(!end.put(&notice(9)));
        let sent = end.sent();
        assert_eq!(sent.len(), MESSAGES + 1);
        assert_eq!(sent[0].envelope().reply_to, Some(n(8)), "{class:?}");
    }

    // На сообщение, которое ответа не ждёт, её не посылают.
    for lonely in [
        any(K5),
        reply("К3 ответ записью", 1),
        reply("К4 истории нет", 1),
    ] {
        let class = lonely.class();
        let mut end = End::new();
        assert!(end.put(&question(class)));
        end.sent();
        end.fill(&any(class), MESSAGES);
        end.give(&lonely).unwrap();
        assert_eq!(end.sent(), [], "{class:?}");
    }

    // Начатое сообщение она не обгоняет.
    let mut end = End::new();
    assert!(end.put(&bulk(20_000)) && end.put(&any(K5)));
    let mut stream = end.exchange.next_piece().unwrap().unwrap();
    assert!(end.put(&reply("К5 перегрузка", 8)));
    stream.extend(end.pieces().concat());
    let (mut stream, mut joiner) = (&stream[..], Joiner::default());
    let codes = std::iter::from_fn(|| joiner.next(&mut stream).unwrap())
        .map(|(_, bytes)| bytes[10])
        .collect::<Vec<_>>();
    assert_eq!(codes, [94, OVERLOAD, 94]);
}

/// Не вытесняют собственный голос, начатое сообщение и высоту, которую решил другой комитет.
#[test]
fn votes_that_are_still_needed_stay() {
    // Только собственные голоса: нового не ставят, даже если их высота решена.
    let mut end = End::new();
    end.exchange.finalize(label("KA"), n(500));
    for _ in 0..MESSAGES {
        let own = with(&vote("KA", 499), 0, true);
        assert_eq!(end.exchange.put(own), Ok(true));
    }
    assert!(!end.put(&vote("KA", 502)));
    assert_eq!(heights(end.sent()), [499; MESSAGES]);

    // Предложение начато, и его высота 60 решена. Остальные места — собственные голоса.
    let proposal = sample("К1 предложение");
    let mut end = End::new();
    end.exchange.finalize(label("KA"), n(500));
    assert!(end.put(&proposal));
    let mut stream = end.exchange.next_piece().unwrap().unwrap();
    for _ in 1..MESSAGES {
        let own = with(&vote("KA", 501), 0, true);
        assert_eq!(end.exchange.put(own), Ok(true));
    }
    assert!(!end.put(&vote("KA", 502)));
    stream.extend(end.pieces().concat());
    let ready = Joiner::default().next(&mut &stream[..]).unwrap();
    assert_eq!(ready, Some((K1, proposal.numbered(n(1)).write())));

    // Решена высота комитета KA. Сообщение KB той же высоты нужно, в отправке уходит решённое.
    let mut end = End::new();
    end.exchange.finalize(label("KA"), n(500));
    assert!(end.put(&vote("KB", 499)));
    for _ in 2..MESSAGES {
        assert!(end.put(&vote("KA", 501)));
    }
    assert!(end.put(&vote("KA", 498)));
    assert!(end.put(&vote("KA", 502)));
    let expected = [vec![499], vec![501; 62], vec![502]].concat();
    assert_eq!(heights(end.sent()), expected);
    end.fill(&vote("KB", 499), MESSAGES);
    end.give(&vote("KA", 502)).unwrap();
    let got = heights(end.received().into_iter().map(|received| received.message));
    assert_eq!(got, [499; MESSAGES]);

    // Решённая высота сама входит в решённые. Меньшая её не отменяет, большая — заменяет.
    let mut end = End::new();
    for (last, kept) in [(500, 501), (499, 501), (502, 503)] {
        end.exchange.finalize(label("KA"), n(last));
        end.fill(&vote("KA", 500), 1);
        end.fill(&vote("KA", 501), 1);
        end.fill(&vote("KA", 502), 1);
        end.fill(&vote("KA", 503), MESSAGES - 3);
        end.fill(&vote("KA", 600), 3);
        let received = end.received().into_iter().map(|received| received.message);
        assert_eq!(heights(received)[0], kept, "{last}");
    }

    // Сообщение решённой высоты нужного не вытесняет, а решённое — да.
    let mut end = End::new();
    end.exchange.finalize(label("KA"), n(500));
    for height in 501..565 {
        assert!(end.put(&vote("KA", height)));
    }
    assert!(!end.put(&vote("KA", 499)));
    assert_eq!(heights(end.sent())[0], 501);
    let all = [vec![499], vec![501; 63], vec![498]].concat();
    for height in &all {
        assert!(end.put(&vote("KA", *height)));
        end.give(&vote("KA", *height)).unwrap();
    }
    assert_eq!(heights(end.sent()), all[1..]);
    let received = end.received().into_iter().map(|received| received.message);
    assert_eq!(heights(received), all[1..]);

    // Готовность и нарушение высоты не имеют: решёнными не бывают.
    for name in ["К1 готовность", "К1 нарушение, голоса"] {
        assert_eq!(height(sample(name).method()), None);
    }
    for name in [
        "К1 предложение",
        "К1 голос",
        "К1 кворум предголосов",
        "К1 сертификат раунда",
        "К1 сертификат высоты",
        "К1 запрос тела",
        "К1 тело блока",
    ] {
        let message = sample(name);
        let found = height(message.method());
        assert_eq!(found, Some((label("KA"), n(60))), "{name}");
    }
}

/// Вытесняют столько, сколько нужно. Если не хватит и этого, очередь прежняя.
#[test]
fn eviction_is_all_or_nothing() {
    let rank = |item: &u32| (*item < 10).then_some((*item % 2) as u8);
    let full = || {
        let mut line = Line::default();
        for (item, size) in [(1, 10), (20, BYTES - 60), (2, 20), (3, 30)] {
            assert!(line.put(item, size, rank));
        }
        line
    };
    let rest = |mut line: Line<u32>| {
        let items: Vec<u32> = std::iter::from_fn(|| line.take())
            .map(|got| got.0)
            .collect();
        assert_eq!(line.bytes, 0);
        items
    };
    let mut line = full();
    assert!(!line.put(30, 61, rank));
    assert_eq!(rest(line), [1, 20, 2, 3]);
    for (size, expected) in [
        (20, vec![1, 20, 3, 30]),
        (21, vec![20, 3, 30]),
        (31, vec![20, 30]),
    ] {
        let mut line = full();
        assert!(line.put(30, size, rank));
        assert_eq!(rest(line), expected, "{size}");
    }
}

/// Номера растут в порядке начал. К5 начато раньше К1 и закончено позже.
#[test]
fn numbers_follow_the_first_pieces() {
    let long = |number| bulk(20_000).numbered(n(number)).write();
    let short = |number| vote("KA", 1).numbered(n(number)).write();
    let cut = |class, bytes: Vec<u8>| pieces(class, &bytes).unwrap().collect::<Vec<_>>();
    let wrong = Err(Closed::Form(Refusal::Order));
    for (first, second, expected) in [
        (1, 2, Ok(())),
        (5, 90, Ok(())),
        (2, 1, wrong.clone()),
        (2, 2, wrong.clone()),
    ] {
        let (long, short) = (cut(K5, long(first)), cut(K1, short(second)));
        let mut end = End::new();
        assert_eq!(end.feed(&long[0]), Ok(()));
        assert_eq!(end.feed(&short[0]), Ok(()));
        assert_eq!(end.feed(&long[1]), expected, "{first} {second}");
    }
    // Пока К5 не кончено, помнят соседей его места: К1 с номером 2 неверен, хотя после него принят номер 6.
    let parts = cut(K5, long(5));
    let mut end = End::new();
    assert_eq!(end.feed(&parts[0]), Ok(()));
    assert_eq!(end.bytes(K1, &short(2)), Ok(()));
    assert_eq!(end.bytes(K1, &short(6)), Ok(()));
    assert_eq!(end.feed(&parts[1]), wrong);

    let mut end = End::new();
    assert_eq!(end.bytes(K1, &short(7)), Ok(()));
    assert_eq!(end.bytes(K3, &any(K3).numbered(n(7)).write()), wrong);
}

/// Короткая память номеров отвечает так же, как полная.
#[test]
fn numbers_forget_only_what_cannot_matter() {
    let mut noise = noise();
    let (mut good, mut refused) = (0, 0);
    for _ in 0..300 {
        let mut numbers = Numbers::default();
        let mut all: Vec<(u64, u64)> = Vec::new();
        let mut open: Vec<(u64, u64)> = Vec::new();
        for order in 1..=60 {
            // Изредка номер неверен.
            let shift = if noise().is_multiple_of(60) {
                noise() % 9
            } else {
                4
            };
            open.push((order, 2 * order + 8 - shift as u64));
            while open.len() > noise() % 7 {
                let (order, number) = open.remove(noise() % open.len());
                let unfinished: Vec<u64> = open.iter().map(|(order, _)| *order).collect();
                let got = numbers.check(order, number, &unfinished);
                let is_right = all
                    .iter()
                    .all(|known| (known.0 < order) == (known.1 < number) && known.1 != number);
                assert_eq!(got.is_ok(), is_right, "{all:?} {order} {number}");
                if !is_right {
                    break;
                }
                all.push((order, number));
                assert!(numbers.0.len() <= 2 * open.len() + 1);
            }
            if all.len() + open.len() < order as usize {
                break;
            }
        }
        if open.is_empty() && all.len() == 60 {
            good += 1;
        } else {
            refused += 1;
        }
    }
    assert!(good > 0 && refused > 0, "{good} {refused}");
}

/// Номер ставят, когда уходит первый кусок: голос поставлен позже, а номер у него первый.
#[test]
fn a_number_is_given_at_the_first_piece() {
    let (mut own, mut peer) = (End::new(), End::new());
    assert!(own.put(&bulk(40_000)));
    assert!(own.put(&any(K3)));
    assert!(own.put(&vote("KA", 1)));
    let parts = own.pieces();
    let classes: Vec<u8> = parts.iter().map(|part| part[0]).collect();
    assert_eq!(classes, [1, 3, 5, 5, 5]);
    for part in &parts {
        assert_eq!(peer.feed(part), Ok(()));
    }
    let number = |got: &Received| got.message.envelope().number.get();
    let mut numbers: Vec<_> = peer
        .received()
        .iter()
        .map(|got| (got.message.class() as u8, number(got)))
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, [(1, 1), (3, 2), (5, 3)]);
}

/// Ответ доходит с меткой вопроса один раз. Чужой, забытый и неподходящий отброшены.
#[test]
fn a_reply_finds_its_question() {
    let ask = |end: &mut End, mark| {
        let question = with(&any(K3), mark, false);
        assert_eq!(end.exchange.put(question), Ok(true));
        assert_eq!(end.sent().len(), 1);
    };
    let marks = |end: &mut End| -> Vec<Option<u64>> {
        let received = end.received().into_iter();
        received.map(|got| got.mark).collect()
    };
    let answer = |number| reply("К3 ответ записью", number);

    let mut end = End::new();
    ask(&mut end, 0);
    ask(&mut end, 71);
    end.give(&answer(3)).unwrap();
    end.give(&reply("К3 срез", 2)).unwrap();
    assert_eq!(marks(&mut end), []);
    end.give(&answer(2)).unwrap();
    end.give(&answer(2)).unwrap();
    end.give(&answer(1)).unwrap();
    assert_eq!(marks(&mut end), [Some(71), Some(0)]);
    assert_eq!(end.sent(), []);

    // Ответ не поместился: вопрос остался, и повтор дойдёт.
    ask(&mut end, 72);
    end.fill(&any(K3), MESSAGES);
    end.give(&answer(3)).unwrap();
    assert_eq!(marks(&mut end), [None; MESSAGES]);
    end.give(&answer(3)).unwrap();
    assert_eq!(marks(&mut end), [Some(72)]);

    // 65-й вопрос вытеснил из памяти первый.
    let mut end = End::new();
    for mark in 1..=65 {
        ask(&mut end, mark);
    }
    end.give(&answer(1)).unwrap();
    assert_eq!(marks(&mut end), []);
    end.give(&answer(2)).unwrap();
    end.give(&answer(65)).unwrap();
    assert_eq!(marks(&mut end), [Some(2), Some(65)]);

    // Память у каждого класса своя: 64 вопроса К3 не вытеснили вопрос К2, и наоборот.
    let mut end = End::new();
    let prepare = with(&any(K2), 80, false);
    assert_eq!(end.exchange.put(prepare), Ok(true));
    end.sent();
    for mark in 1..=64 {
        ask(&mut end, mark);
    }
    end.give(&answer(2)).unwrap();
    end.give(&reply("К2 STALE_MAP", 1)).unwrap();
    assert_eq!(marks(&mut end), [Some(80), Some(1)]);

    // Свидетельство — и ответ, и вопрос. Итог на него доходит с его меткой.
    let witness = |number| reply("К2 свидетельство", number);
    let mut end = End::new();
    let asked = with(&witness(9), 81, false);
    assert_eq!(end.exchange.put(asked), Ok(true));
    end.sent();
    end.give(&reply("К2 итог", 1)).unwrap();
    assert_eq!(marks(&mut end), [Some(81)]);

    // Ему не нашлось места: «перегрузка» называет его номер, а вопрос, на который оно отвечает, остался.
    let mut end = End::new();
    let prepare = with(&any(K2), 82, false);
    assert_eq!(end.exchange.put(prepare), Ok(true));
    end.sent();
    end.fill(&any(K2), MESSAGES);
    end.give(&witness(1)).unwrap();
    assert_eq!(end.replies(), [(OVERLOAD, 65)]);
    assert_eq!(marks(&mut end), [None; MESSAGES]);
    end.give(&witness(1)).unwrap();
    assert_eq!(marks(&mut end), [Some(82)]);

    // Голос ответа не ждёт, и «перегрузка» на данные К5 тоже ничья.
    let mut end = End::new();
    assert!(end.put(&any(K5)));
    end.sent();
    end.give(&reply("К5 перегрузка", 1)).unwrap();
    assert_eq!(marks(&mut end), []);

    // Вопрос другого класса с тем же номером не подходит.
    let mut end = End::new();
    ask(&mut end, 73);
    end.give(&reply("К2 PENDING", 1)).unwrap();
    assert_eq!(marks(&mut end), []);
}

/// Ошибка вызывающего: очередь не меняется.
#[test]
fn a_wrong_request_is_refused() {
    let mut end = End::new();
    let mut lonely = with(&reply("К3 отказ", 1), 0, false);
    lonely.reply_to = None;
    assert_eq!(end.exchange.put(lonely), Err(Refusal::Link));
    assert_eq!(end.sent(), []);
}
