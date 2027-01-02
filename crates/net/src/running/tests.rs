//! Ответы записаны до первого прогона. Соединения только через 127.0.0.1, ключи TEST.

use super::*;
use crate::exchange::tests::{any, bulk, n, sample, vote, with};
use crate::hostile::Peer;
use crate::tests::{FRIEND, OWN, against, greet, introduction, local, meet, node, shaken};
use format::net::{Class, Envelope, Message, Method};
use format::{Num, write as write_value};
use std::sync::mpsc::channel;
use std::thread::{scope, sleep, spawn};

use Class::{
    Address as K6, Bulk as K5, Client as K3, Consensus as K1, History as K4, Settlement as K2,
};

const CLASSES: [Class; 6] = [K1, K2, K3, K4, K5, K6];
const SECOND: Duration = Duration::from_secs(1);
const SHORT: Duration = Duration::from_millis(50);
/// Дольше здесь не ждёт ни один шаг. Больше — зависание.
const LONG: Duration = Duration::from_secs(20);

/// Зависание должно быть отказом теста, а не вечным прогоном.
fn within<T: Send + 'static>(limit: Duration, act: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, wait) = channel();
    spawn(move || done.send(act()));
    wait.recv_timeout(limit).expect("зависло или упало")
}

/// Узел с двумя потоками и пир, который делает с соединением что хочет.
fn pair(is_client: bool) -> (Running, Session) {
    let tls = Peer::honest(FRIEND).end(!is_client);
    let (own, peer) = against(&node(OWN), is_client, &mut None, tls);
    (own.unwrap().start().unwrap(), peer.unwrap())
}

/// Два узла с потоками.
fn friends() -> (Running, Running) {
    let (own, peer) = pair(true);
    (own, peer.start().unwrap())
}

/// Байты сообщения в сети теста.
fn bytes(message: &Message, number: u64) -> Vec<u8> {
    let envelope = Envelope {
        chain_id: Label::new("ORVION_TEST").unwrap(),
        number: n(number),
        reply_to: None,
    };
    Message::new(message.class(), envelope, message.method().clone())
        .unwrap()
        .write()
}

fn say(peer: &mut Session, message: &Message, number: u64) {
    peer.send(message.class(), &bytes(message, number)).unwrap();
}

fn put(running: &Running, message: &Message) -> bool {
    running.put(with(message, 0, false)).unwrap()
}

fn code(received: Result<Option<Received>, Closed>) -> u8 {
    received.unwrap().unwrap().message.method().code()
}

/// Дождаться, что сеанс закрыт, и ничего из очереди не взять.
fn wait_closed(running: &Running) {
    let end = Instant::now() + LONG;
    while running.shared.lock().closed.is_none() {
        assert!(Instant::now() < end, "сеанс не закрыт");
        sleep(Duration::from_millis(1));
    }
}

/// Ставить, пока очередь не останется полной: значит, пишущий поток ждёт сокета.
fn stuff(running: &Running) {
    let end = Instant::now() + LONG;
    let big = bulk(16_000);
    loop {
        while put(running, &big) {
            assert!(Instant::now() < end, "пир читает");
        }
        sleep(4 * SHORT);
        if !put(running, &big) {
            return;
        }
    }
}

/// Сообщения идут в обе стороны, ожидание пустой очереди кончается в срок.
#[test]
fn messages_go_both_ways() {
    within(LONG, || {
        let (a, b) = friends();
        for (from, to) in [(&a, &b), (&b, &a)] {
            for class in CLASSES {
                assert!(put(from, &any(class)));
                let got = to.receive(LONG).unwrap().unwrap();
                assert_eq!(got.message.method(), any(class).method());
            }
            assert_eq!(to.receive(Duration::ZERO), Ok(None));
            let start = Instant::now();
            assert_eq!(to.receive(SHORT), Ok(None));
            assert!(start.elapsed() >= SHORT);
        }
    });
}

/// Пир не читает: приём идёт, а закрытие из другого потока кончает оба потока за секунду.
#[test]
fn a_peer_that_does_not_read_stops_nothing() {
    within(2 * LONG, || {
        for is_client in [true, false] {
            let (own, mut peer) = pair(is_client);
            stuff(&own);
            say(&mut peer, &vote("KA", 7), 1);
            assert_eq!(code(own.receive(LONG)), 11);
            within(SECOND, move || {
                scope(|threads| {
                    let waiting = threads.spawn(|| own.receive(LONG));
                    sleep(SHORT);
                    own.close();
                    assert_eq!(waiting.join().unwrap(), Err(Closed::Here));
                });
                assert!(!put(&own, &any(K1)));
                drop(own);
            });
        }
    });
}

/// Пир молчит: отправка идёт, закрытие кончает оба потока за секунду, пир видит обрыв.
#[test]
fn a_silent_peer_stops_nothing() {
    within(2 * LONG, || {
        for is_client in [true, false] {
            let (own, mut peer) = pair(is_client);
            // Читающий поток уже ждёт байтов, пишущий — сообщений.
            sleep(SHORT);
            for _ in 0..3 {
                assert!(put(&own, &any(K1)));
                assert_eq!(peer.receive().unwrap().0, K1);
            }
            within(SECOND, move || drop(own));
            assert_eq!(peer.receive(), Err(Closed::Cut));
        }
    });
}

/// Обе стороны держат все очереди полными. Взаимной остановки нет, каждый класс доходит.
#[test]
fn two_full_sides_do_not_stop_each_other() {
    fn pump(own: &Running) -> [usize; 6] {
        let mut got = [0; 6];
        let end = Instant::now() + LONG;
        while got.iter().any(|count| *count < 20) {
            assert!(Instant::now() < end, "{got:?}");
            for class in CLASSES {
                let message = if class == K5 {
                    bulk(100_000)
                } else {
                    any(class)
                };
                // У К1 место есть всегда: новый голос вытесняет старый.
                for _ in 0..64 {
                    if !put(own, &message) {
                        break;
                    }
                }
            }
            while let Some(received) = own.receive(Duration::ZERO).unwrap() {
                got[received.message.class() as usize - 1] += 1;
            }
        }
        got
    }
    within(3 * LONG, || {
        let (a, b) = friends();
        scope(|threads| {
            // Кто набрал своё, слушает дальше: второй ещё не кончил.
            let (done, wait) = channel::<()>();
            let other = threads.spawn(|| {
                pump(&b);
                let _done = done;
                b
            });
            pump(&a);
            while wait.try_recv() != Err(std::sync::mpsc::TryRecvError::Disconnected) {
                for class in CLASSES {
                    put(&a, &any(class));
                }
                while a.receive(Duration::ZERO).unwrap().is_some() {}
            }
            drop(other.join().unwrap());
        });
    });
}

/// Пир не читает и сам шлёт вопросы: «перегрузки» негде встать, но читающий поток места не ждёт.
#[test]
fn the_reader_never_waits_for_a_place_to_answer() {
    within(2 * LONG, || {
        let (own, mut peer) = pair(true);
        stuff(&own);
        // Вызывающий не берёт: очередь К3 полна, на остальные вопросы нужна «перегрузка».
        for number in 1..=200 {
            say(&mut peer, &any(K3), number);
        }
        say(&mut peer, &vote("KA", 7), 201);
        while code(own.receive(LONG)) != 11 {}
    });
}

/// Второе приветствие, чужая сеть и неверные данные — нарушения. От обрыва их отличает причина.
#[test]
fn a_violation_is_not_a_cut() {
    within(3 * LONG, || {
        let (own, mut peer) = pair(true);
        say(&mut peer, &any(K1), 1);
        let hello = write_value(&greet(&crate::greeting::PAIRS));
        peer.send(Class::Hello, &hello).unwrap();
        wait_closed(&own);
        let why = own.receive(LONG).unwrap_err();
        assert!(matches!(why, Closed::Form(_)), "{why:?}");
        assert_eq!(peer.receive(), Err(Closed::Cut));

        let (own, mut peer) = pair(false);
        // Образец другой сети.
        peer.send(K3, &any(K3).write()).unwrap();
        assert_eq!(own.receive(LONG), Err(Closed::OtherNetwork));

        // Строка 7: К4 закрывает сразу.
        let (own, mut peer) = pair(false);
        say(&mut peer, &any(K4), 1);
        let received = own.receive(LONG).unwrap().unwrap();
        assert_eq!(own.judge(&received, Verdict::Good), Ok(true));
        let judged = own.judge(&received, Verdict::NotPermitted);
        assert_eq!(judged, Err(Closed::Wrong));
        assert_eq!(own.receive(LONG), Err(Closed::Wrong));
        assert_eq!(peer.receive(), Err(Closed::Cut));

        let (own, peer) = pair(true);
        drop(peer);
        assert_eq!(own.receive(LONG), Err(Closed::Cut));
    });
}

/// Отказ К3 по вердикту и «перегрузка» уходят пиру сами: пишущий поток будят.
#[test]
fn an_answer_of_the_node_wakes_the_writer() {
    within(LONG, || {
        let (own, mut peer) = pair(true);
        say(&mut peer, &any(K3), 1);
        let received = own.receive(LONG).unwrap().unwrap();
        sleep(SHORT);
        assert_eq!(own.judge(&received, Verdict::NotPermitted), Ok(true));
        let (class, bytes) = peer.receive().unwrap();
        let reject = Message::read(class, &bytes).unwrap();
        assert!(matches!(reject.method(), Method::Reject(_)));
        assert_eq!(reject.envelope().reply_to, Some(n(1)));

        for number in 2..=66 {
            say(&mut peer, &any(K3), number);
        }
        let (class, bytes) = peer.receive().unwrap();
        let overload = Message::read(class, &bytes).unwrap();
        assert!(matches!(overload.method(), Method::Overload(_)));
        assert_eq!(overload.envelope().reply_to, Some(n(66)));
    });
}

/// Причина одна и первая.
#[test]
fn the_first_reason_stays() {
    within(2 * LONG, || {
        let (own, mut peer) = pair(true);
        peer.send(K3, &any(K3).write()).unwrap();
        wait_closed(&own);
        own.close();
        assert_eq!(own.receive(LONG), Err(Closed::OtherNetwork));

        // Закрыли сами: поток увидел конец соединения позже.
        let (own, peer) = pair(true);
        own.close();
        drop(peer);
        sleep(SHORT);
        assert_eq!(own.receive(LONG), Err(Closed::Here));
    });
}

/// После прощания целые сообщения отдают. После порченой записи из очереди не отдают ничего.
#[test]
fn whole_messages_survive_a_goodbye_only() {
    within(3 * LONG, || {
        let (own, mut peer) = pair(true);
        for number in 1..=3 {
            say(&mut peer, &any(K1), number);
        }
        // Четвёртое начато и не кончено.
        let long = bytes(&bulk(40_000), 4);
        let first = format::net::pieces(K5, &long).unwrap().next().unwrap();
        peer.link.tls.writer().write_all(&first).unwrap();
        peer.link.tls.send_close_notify();
        let last = pending(&mut peer.link.tls).unwrap();
        peer.link.socket.write_all(&last).unwrap();
        wait_closed(&own);
        for _ in 0..3 {
            assert_eq!(code(own.receive(LONG)), 11);
        }
        assert_eq!(own.receive(LONG), Err(Closed::Cut));

        let (own, mut peer) = pair(true);
        for number in 1..=3 {
            say(&mut peer, &any(K1), number);
        }
        let text = format::net::pieces(K1, &bytes(&any(K1), 4))
            .unwrap()
            .next()
            .unwrap();
        peer.link.tls.writer().write_all(&text).unwrap();
        let mut record = pending(&mut peer.link.tls).unwrap();
        *record.last_mut().unwrap() ^= 1;
        peer.link.socket.write_all(&record).unwrap();
        wait_closed(&own);
        let why = own.receive(LONG).unwrap_err();
        assert!(matches!(why, Closed::Tls(_)), "{why:?}");
    });
}

/// Сообщение пришло в одном чтении с концом открытия. Новых байтов пир не шлёт.
#[test]
fn a_message_next_to_the_opening_is_not_lost() {
    within(LONG, || {
        for is_client in [true, false] {
            let (own, peer) = meet(&node(OWN), is_client, &mut None, |socket| {
                let mut link = shaken(socket, is_client);
                let message = bytes(&any(K1), 1);
                let message = format::net::pieces(K1, &message).unwrap().flatten();
                let all: Vec<u8> = introduction().into_iter().chain(message).collect();
                link.tls.writer().write_all(&all).unwrap();
                let record = pending(&mut link.tls).unwrap();
                link.socket.write_all(&record).unwrap();
                link
            });
            let own = own.unwrap().start().unwrap();
            assert_eq!(code(own.receive(LONG)), 11, "{is_client}");
            drop(peer);
        }
    });
}

/// Пир сменил ключи и просит сменить их в ответ: сообщения идут дальше в обе стороны.
#[test]
fn a_change_of_keys_breaks_nothing() {
    within(LONG, || {
        let (own, mut peer) = pair(true);
        peer.link.tls.refresh_traffic_keys().unwrap();
        for number in 1..=2 {
            say(&mut peer, &any(K1), number);
            assert_eq!(code(own.receive(LONG)), 11);
            assert!(put(&own, &any(K1)));
            assert_eq!(peer.receive().unwrap().0, K1);
        }
    });
}

/// Малые сообщения ядро не придерживает: и у входящего сеанса, и у исходящего.
#[test]
fn small_messages_are_not_held_back() {
    within(LONG, || {
        for is_client in [true, false] {
            let (own, _peer) = pair(is_client);
            assert!(own.shared.socket.nodelay().unwrap(), "{is_client}");
        }
    });
}

/// Сколько байт возьмёт ядро у сокета без предела, пока пир не читает.
fn kernel_takes() -> usize {
    let (listener, address) = local();
    let mut own = TcpStream::connect(address).unwrap();
    let _peer = listener.accept().unwrap();
    own.set_nonblocking(true).unwrap();
    let (mut count, mut refused) = (0, 0);
    // Ядро растит буферы не сразу.
    while refused < 20 {
        match own.write(&[7; 16_384]) {
            Ok(more) => count += more,
            Err(_) => {
                refused += 1;
                sleep(SHORT / 5);
            }
        }
    }
    count
}

/// Пир не читает, К5 стоит и в очереди, и у ядра. Ядро держит мало, остальное голос обгоняет.
#[test]
fn a_vote_passes_what_the_kernel_did_not_take() {
    within(2 * LONG, || {
        let unlimited = kernel_takes();
        for is_client in [true, false] {
            let (own, mut peer) = pair(is_client);
            stuff(&own);
            assert!(put(&own, &any(K1)));
            let mut before = 0;
            loop {
                match peer.receive().unwrap() {
                    (K1, _) => break,
                    (_, bytes) => before += bytes.len(),
                }
            }
            assert!(before + 65_536 < unlimited, "{before}, {unlimited}");
        }
    });
}

/// Сертификат высоты ставят до `finalize` этой высоты. После неё он сам решён и нужного не вытеснит.
#[test]
fn a_certificate_goes_before_its_height_is_final() {
    let certificate = sample("К1 сертификат высоты");
    for (is_first, expected) in [(true, true), (false, false)] {
        let mut exchange = Exchange::new(Label::new("ORVION_TEST").unwrap());
        for _ in 0..crate::exchange::MESSAGES {
            assert!(exchange.put(with(&vote("KA", 61), 0, false)).unwrap());
        }
        let final_height = |exchange: &mut Exchange| {
            exchange.finalize(Label::new("KA").unwrap(), Num::new(60).unwrap());
        };
        if !is_first {
            final_height(&mut exchange);
        }
        let is_put = exchange.put(with(&certificate, 0, false)).unwrap();
        assert_eq!(is_put, expected);
        if is_first {
            final_height(&mut exchange);
        }
    }
}
