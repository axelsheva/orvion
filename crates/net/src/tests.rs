//! Ответы записаны до первого прогона. Соединения только через 127.0.0.1, ключи TEST.

use super::*;
use crate::greeting::{PAIRS, check, choose, hello};
use crate::hostile::{Peer, client, private, server, weak};
use format::Num;
use format::net::{Agree, pieces};
use rustls::CertificateError::{BadSignature, UnsupportedSignatureAlgorithmForPublicKeyContext};
use rustls::crypto::aws_lc_rs as library;
use rustls::{Connection, Error, HandshakeKind, PeerIncompatible, SignatureScheme};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{scope, sleep};

pub(crate) const OWN: u8 = 1;
pub(crate) const FRIEND: u8 = 2;
const STRANGER: u8 = 3;
const G: Hash = [7; 32];
const H: Hash = [8; 32];

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn node_of(genesis_id: Hash, chain: &str, number: u8) -> Node {
    Node::new(genesis_id, label(chain), &private(number)).unwrap()
}

pub(crate) fn node(number: u8) -> Node {
    node_of(G, "ORVION_TEST", number)
}

pub(crate) fn greet(pairs: &[(u16, u16)]) -> Hello {
    hello(G, label("ORVION_TEST"), pairs)
}

fn soon() -> Instant {
    Instant::now() + OPENING
}

fn local() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    (listener, address)
}

/// Соединить узел с пиром, который делает `act` со своим концом сокета.
pub(crate) fn meet<T: Send>(
    node: &Node,
    is_client: bool,
    known: &mut Option<PublicKey>,
    act: impl FnOnce(TcpStream) -> T + Send,
) -> (Result<Session, Closed>, T) {
    let (listener, address) = local();
    scope(|threads| {
        if is_client {
            let peer = threads.spawn(move || act(listener.accept().unwrap().0));
            let own = node.connect(address, known);
            if matches!(own, Err(Closed::Busy)) {
                // Узел не соединялся. Без этого пир ждал бы вечно, и тест висел бы, а не падал.
                drop(TcpStream::connect(address));
            }
            (own, peer.join().unwrap())
        } else {
            let peer = threads.spawn(move || act(TcpStream::connect(address).unwrap()));
            let own = node.accept(listener.accept().unwrap().0);
            (own, peer.join().unwrap())
        }
    })
}

/// То же с пиром, который дальше ведёт себя как верный узел.
pub(crate) fn against(
    node: &Node,
    is_client: bool,
    known: &mut Option<PublicKey>,
    tls: Connection,
) -> (Result<Session, Closed>, Result<Session, Closed>) {
    let hello = greet(&PAIRS);
    meet(node, is_client, known, |socket| {
        open(socket, tls, &hello, soon())
    })
}

/// Сообщения идут в обе стороны.
fn talks(a: &mut Session, b: &mut Session) {
    let big = vec![5; Class::Consensus.limit()];
    for (class, message) in [(Class::Consensus, &big[..]), (Class::Address, b"x")] {
        scope(|threads| {
            threads.spawn(|| a.send(class, message).unwrap());
            assert_eq!(b.receive().unwrap(), (class, message.to_vec()));
        });
        b.send(class, b"answer").unwrap();
        assert_eq!(a.receive().unwrap(), (class, b"answer".to_vec()));
    }
}

/// Отказ ничего не испортил: место свободно, верный сеанс открыт.
fn unharmed(node: &Node, is_client: bool) {
    assert_eq!(node.openings.load(Ordering::Relaxed), 0);
    let peer = Peer::honest(FRIEND);
    let mut known = None;
    let (own, other) = against(node, is_client, &mut known, peer.end(!is_client));
    talks(&mut own.unwrap(), &mut other.unwrap());
}

#[test]
fn honest_nodes_open_and_talk() {
    let (a, b) = (node(OWN), node(FRIEND));
    let (listener, address) = local();
    let mut known = None;
    let (mut x, mut y) = scope(|threads| {
        let y = threads.spawn(|| b.accept(listener.accept().unwrap().0));
        (
            a.connect(address, &mut known).unwrap(),
            y.join().unwrap().unwrap(),
        )
    });
    assert_eq!((x.peer(), y.peer()), (&b.key(), &a.key()));
    assert_eq!(known, Some(b.key()));
    let pair = |session: &Session| {
        (
            session.pair().wire_v.get(),
            session.pair().protection_v.get(),
        )
    };
    assert_eq!((pair(&x), pair(&y)), ((1, 1), (1, 1)));
    talks(&mut x, &mut y);
    drop(x);
    assert_eq!(y.receive(), Err(Closed::Cut));
}

/// Приветствие и подтверждение верного пира, готовые байты.
pub(crate) fn introduction() -> Vec<u8> {
    let hello = greet(&PAIRS);
    let agree = Agree {
        kind: format::net::AgreeKind::Agree,
        chosen: hello.pairs.as_slice()[0].clone(),
        sent: hello.pairs.clone(),
        received: hello.pairs.clone(),
    };
    [format::write(&hello), format::write(&agree)]
        .iter()
        .flat_map(|message| pieces(Class::Hello, message).unwrap().flatten())
        .collect()
}

/// Рукопожатие пира с узлом. Дальше пир делает что хочет.
pub(crate) fn shaken(socket: TcpStream, is_client: bool) -> Link {
    let mut link = Link::new(socket, Peer::honest(FRIEND).end(!is_client));
    link.handshake(Some(soon())).unwrap();
    link
}

/// Числа N1: docs/d3/a07-network.md#n1.
#[test]
fn limits_are_those_of_n1() {
    assert_eq!((OPENING, OPENINGS), (Duration::from_secs(10), 16));
}

#[test]
fn a_key_revoked_during_the_opening_gives_no_session() {
    for is_client in [true, false] {
        let own = node(OWN);
        let mut known = None;
        let (result, _link) = meet(&own, is_client, &mut known, |socket| {
            let mut link = shaken(socket, is_client);
            own.revoke(&node(FRIEND).key());
            link.tls.writer().write_all(&introduction()).unwrap();
            link.handshake(Some(soon())).unwrap();
            link
        });
        assert_eq!(result.err(), Some(Closed::Key(KeyRefusal::Revoked)));
        assert_eq!(known, None);
    }
}

/// Отозванный пир дальше молчит. Отказ приходит с рукопожатием, а не по сроку.
#[test]
fn a_revoked_key_is_refused_in_the_handshake() {
    for is_client in [true, false] {
        let own = node(OWN);
        own.revoke(&node(FRIEND).key());
        let begin = Instant::now();
        let (result, ()) = meet(&own, is_client, &mut None, |socket| {
            let mut link = Link::new(socket, Peer::honest(FRIEND).end(!is_client));
            let _ = link.handshake(Some(soon()));
            let _ = link.socket.read_to_end(&mut Vec::new());
        });
        assert_eq!(result.err(), Some(Closed::Key(KeyRefusal::Revoked)));
        assert!(begin.elapsed() < OPENING / 2);
    }
}

/// Одна ошибка системы значит разное: при соединении, настройке сокета и обмене.
#[test]
fn socket_errors_keep_their_meaning() {
    use ErrorKind::{
        ConnectionReset, HostUnreachable, InvalidInput, NetworkDown, NetworkUnreachable, TimedOut,
    };
    use link::{closed, unconnected, unset};
    let cases = [
        (
            InvalidInput,
            [
                Closed::Io(InvalidInput),
                Closed::Cut,
                Closed::Io(InvalidInput),
            ],
        ),
        (TimedOut, [Closed::Late, Closed::Cut, Closed::Cut]),
        (ConnectionReset, [Closed::Cut, Closed::Cut, Closed::Cut]),
        (HostUnreachable, [Closed::Cut, Closed::Cut, Closed::Cut]),
        (NetworkUnreachable, [Closed::Cut, Closed::Cut, Closed::Cut]),
        (NetworkDown, [Closed::Cut, Closed::Cut, Closed::Cut]),
    ];
    for (kind, want) in cases {
        let found = [unconnected, unset, closed].map(|name| name(kind.into()));
        assert_eq!(found, want, "{kind}");
    }
}

/// Пир ушёл: посреди рукопожатия, сразу после своего приветствия или прощанием TLS.
#[test]
fn a_peer_that_leaves_is_a_cut() {
    let own = node(OWN);
    let hello = format::write(&greet(&PAIRS));
    for is_client in [true, false] {
        let (result, ()) = meet(&own, is_client, &mut None, |mut socket| {
            if is_client {
                // Узел начал рукопожатие, ответа не будет.
                assert!(socket.read(&mut [0; 100]).unwrap() > 0);
            } else {
                let mut first = Vec::new();
                Peer::honest(FRIEND)
                    .end(true)
                    .write_tls(&mut first)
                    .unwrap();
                socket.write_all(&first).unwrap();
                assert!(socket.read(&mut [0; 100]).unwrap() > 0);
            }
        });
        assert_eq!(result.err(), Some(Closed::Cut));
        // Подтверждение узла пир не читает, поэтому соединение сбрасывается.
        for _ in 0..30 {
            let (result, ()) = meet(&own, is_client, &mut None, |socket| {
                let mut link = shaken(socket, is_client);
                link.send(Class::Hello, &hello, Some(soon())).unwrap();
            });
            assert_eq!(result.err(), Some(Closed::Cut));
        }
        let begin = Instant::now();
        let (result, ()) = meet(&own, is_client, &mut None, |socket| {
            let mut link = shaken(socket, is_client);
            link.tls.send_close_notify();
            link.handshake(Some(soon())).unwrap();
            // Сокет открыт: узел обязан понять прощание сам.
            let _ = link.socket.read_to_end(&mut Vec::new());
        });
        assert_eq!(result.err(), Some(Closed::Cut));
        assert!(begin.elapsed() < OPENING / 2);
        unharmed(&own, is_client);
    }
}

/// На macOS принятый сокет наследует режим слушателя.
#[test]
fn a_nonblocking_socket_is_accepted() {
    let own = node(OWN);
    let (listener, address) = local();
    let hello = greet(&PAIRS);
    scope(|threads| {
        let peer = threads.spawn(|| {
            let socket = TcpStream::connect(address).unwrap();
            sleep(Duration::from_millis(50));
            open(socket, Peer::honest(FRIEND).end(true), &hello, soon())
        });
        let socket = listener.accept().unwrap().0;
        socket.set_nonblocking(true).unwrap();
        let mut ours = own.accept(socket).unwrap();
        let mut theirs = peer.join().unwrap().unwrap();
        talks(&mut ours, &mut theirs);
        // Чтение ждёт своего срока. Иначе узел до общего срока впустую занимал бы процессор.
        let mut socket = &ours.link.socket;
        let wait = Duration::from_millis(200);
        socket.set_read_timeout(Some(wait)).unwrap();
        let begin = Instant::now();
        assert_eq!(
            socket.read(&mut [0]).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        assert!(begin.elapsed() >= wait / 2);
    });
}

/// N11: docs/d3/a07-examples.md. Пара — `wire_v`, `protection_v`.
#[test]
fn n11() {
    let pick = |ours: &[(u16, u16)], theirs: &[(u16, u16)], actual| {
        let (ours, theirs) = (greet(ours), greet(theirs));
        choose(ours.pairs.as_slice(), theirs.pairs.as_slice(), actual)
            .map(|pair| (pair.wire_v.get(), pair.protection_v.get()))
    };
    let both = |p: &[_], q: &[_], actual, want: Result<(u64, u64), Closed>| {
        assert_eq!(pick(p, q, actual), want);
        assert_eq!(pick(q, p, actual), want);
    };
    // а, б
    both(&[(1, 1), (1, 2), (2, 2)], &[(1, 1), (1, 2)], 2, Ok((1, 2)));
    both(&[(1, 2), (2, 1)], &[(1, 2), (2, 1)], 2, Ok((1, 2)));
    // в, д: у P отозвана 1/1
    for actual in [1, 2] {
        both(&[(2, 2)], &[(1, 1)], actual, Err(Closed::NoVersion));
    }
    // г: до P дошёл список без 2/2. ж: рукопожатие прошло с защитой 1
    both(&[(1, 1), (2, 2)], &[(1, 1)], 2, Err(Closed::Mismatch));
    both(
        &[(1, 1), (2, 2)],
        &[(1, 1), (2, 2)],
        1,
        Err(Closed::Mismatch),
    );
    // з: для старшей общей защиты общего обмена нет
    both(
        &[(1, 1), (2, 2)],
        &[(1, 1), (1, 2)],
        2,
        Err(Closed::NoVersion),
    );
    // и: другой chain_id при том же genesis ID, и наоборот
    let ours = greet(&PAIRS);
    for theirs in [
        hello(G, label("OTHER"), &PAIRS),
        hello(H, label("ORVION_TEST"), &PAIRS),
        // Сеть сверяют раньше версий.
        hello(H, label("ORVION_TEST"), &[(9, 9)]),
    ] {
        assert_eq!(check(&ours, &theirs, 1), Err(Closed::OtherNetwork));
    }
    // к: приветствие узла с неизвестной парой читается
    let bytes = format::write(&greet(&[(2, 2), (3, 2)]));
    let theirs: Hello = format::read(&bytes).unwrap();
    let chosen = check(&greet(&[(2, 2)]), &theirs, 2).unwrap();
    assert_eq!((chosen.wire_v.get(), chosen.protection_v.get()), (2, 2));
}

/// N11 «е»: после отказа узел предлагает прежний набор, меньшего у него нет.
#[test]
fn a_refusal_does_not_shrink_the_offer() {
    let own = node(OWN);
    let mut offers = Vec::new();
    for _ in 0..2 {
        let peer = Peer::honest(FRIEND);
        let (result, offer) = meet(&own, true, &mut None, |socket| {
            let mut link = Link::new(socket, peer.end(false));
            link.handshake(Some(soon())).unwrap();
            let mut joiner = Joiner::default();
            let offer = loop {
                match link.read(|stream| joiner.next(stream)).unwrap() {
                    Some((_, bytes)) => break bytes,
                    None => link.fill(Some(soon())).unwrap(),
                }
            };
            let other = greet(&[(2, 1)]);
            link.send(Class::Hello, &format::write(&other), Some(soon()))
                .unwrap();
            offer
        });
        assert_eq!(result.err(), Some(Closed::NoVersion));
        offers.push(offer);
    }
    assert_eq!(offers[0], format::write(&greet(&[(1, 1)])));
    assert_eq!(offers[0], offers[1]);
}

/// Две стороны открытия без сети. `change` правит байты приветствия на пути к первой.
fn greetings(
    pairs: [&[(u16, u16)]; 2],
    change: impl Fn(Hello) -> Hello,
) -> [Result<Pair, Closed>; 2] {
    let hellos = pairs.map(greet);
    let mut sides = [&hellos[0], &hellos[1]].map(|ours| Greeting::new(ours, 1));
    let message =
        |bytes: &[u8]| -> Vec<u8> { pieces(Class::Hello, bytes).unwrap().flatten().collect() };
    let agrees =
        [change(hellos[1].clone()), hellos[0].clone()].map(|theirs| format::write(&theirs));
    let said = [0, 1].map(|at| match sides[at].next(&mut &message(&agrees[at])[..]) {
        Ok(Step::Say(agree)) => Ok(agree),
        Err(why) => Err(why),
        Ok(_) => panic!("подтверждения нет"),
    });
    [0, 1].map(|at| {
        said[at].clone()?;
        let theirs = said[1 - at].clone().map_err(|_| Closed::Cut)?;
        match sides[at].next(&mut &message(&theirs)[..])? {
            Step::Open(pair) => Ok(pair),
            _ => panic!("ответа нет"),
        }
    })
}

#[test]
fn a_pair_removed_on_the_way_closes_the_session() {
    let two: &[(u16, u16)] = &[(1, 1), (2, 1)];
    let open = greetings([two, two], |hello| hello);
    assert_eq!(open.map(|side| side.unwrap().wire_v.get()), [2, 2]);
    let cut = greetings([two, two], |_| greet(&[(1, 1)]));
    assert_eq!(cut, [Err(Closed::Mismatch), Err(Closed::Mismatch)]);
    // Выбор прежний, а список всё же другой.
    let grown = greetings([two, two], |_| greet(&[(1, 1), (2, 1), (3, 1)]));
    assert_eq!(grown, [Err(Closed::Mismatch), Err(Closed::Mismatch)]);
}

#[test]
fn a_revoked_pair_is_neither_offered_nor_taken() {
    // Пара 2/1 отозвана: у первой стороны её нет.
    let [ours, theirs] = greetings([&[(1, 1)], &[(1, 1), (2, 1)]], |hello| hello);
    assert_eq!(ours.unwrap().wire_v.get(), 1);
    assert_eq!(theirs.unwrap().wire_v.get(), 1);
    let only = greetings([&[(1, 1)], &[(2, 1)]], |hello| hello);
    assert_eq!(only, [Err(Closed::NoVersion), Err(Closed::NoVersion)]);
    // Пир подтвердил отозванную пару.
    let ours = greet(&[(1, 1)]);
    let theirs = greet(&[(1, 1), (2, 1)]);
    let mut side = Greeting::new(&ours, 1);
    let send = |side: &mut Greeting<'_>, bytes: Vec<u8>| {
        let bytes: Vec<u8> = pieces(Class::Hello, &bytes).unwrap().flatten().collect();
        side.next(&mut &bytes[..])
    };
    let Ok(Step::Say(said)) = send(&mut side, format::write(&theirs)) else {
        panic!("подтверждения нет");
    };
    let said: Agree = format::read(&said).unwrap();
    let forced = Agree {
        chosen: theirs.pairs.as_slice()[1].clone(),
        sent: said.received,
        received: said.sent,
        ..said
    };
    let result = send(&mut side, format::write(&forced));
    assert_eq!(result.err(), Some(Closed::Mismatch));
}

#[test]
fn other_limits_close_the_session() {
    let own = node(OWN);
    let greeting = greet(&PAIRS);
    for at in 0..6 {
        let mut other = greeting.clone();
        let limits = &mut other.limits;
        let limit = [
            &mut limits.consensus,
            &mut limits.settlement,
            &mut limits.client,
            &mut limits.history,
            &mut limits.bulk,
            &mut limits.address,
        ];
        *limit[at] = Num::new(1).unwrap();
        assert_eq!(check(&greeting, &other, 1), Err(Closed::NoVersion));
    }
    for is_client in [true, false] {
        let mut other = greeting.clone();
        other.limits.address = other.limits.client;
        let peer = Peer::honest(FRIEND).end(!is_client);
        let (result, _) = meet(&own, is_client, &mut None, |socket| {
            open(socket, peer, &other, soon()).err()
        });
        assert_eq!(result.err(), Some(Closed::NoVersion));
        unharmed(&own, is_client);
    }
}

/// N03 «а» и «в»: чужой сеанс закрыт, остальные работают.
#[test]
fn a_foreign_network_is_refused_and_others_go_on() {
    let own = node(OWN);
    let friends = [node(FRIEND), node(STRANGER)];
    let foreign = [
        node_of(H, "ORVION_TEST", 4),
        node_of(G, "ANOTHER_TEST", 4),
        node_of(H, "ANOTHER_TEST", 4),
    ];
    let join = |other: &Node, is_client| {
        meet(&own, is_client, &mut None, |socket| {
            let tls = if is_client {
                other.tls.server()
            } else {
                other.tls.client(None)
            };
            open(socket, tls.unwrap(), &other.hello, soon())
        })
    };
    let mut open: Vec<_> = friends.iter().map(|other| join(other, true)).collect();
    for other in &foreign {
        for is_client in [true, false] {
            let (ours, theirs) = join(other, is_client);
            assert_eq!(ours.err(), Some(Closed::OtherNetwork));
            assert!(theirs.is_err());
        }
    }
    for (ours, theirs) in &mut open {
        talks(ours.as_mut().unwrap(), theirs.as_mut().unwrap());
    }
}

/// Отказы стенда. Сторона, которая отказывает не сама, видит предупреждение TLS или обрыв.
#[test]
fn hostile_peers_are_refused() {
    let bad = Error::InvalidCertificate(BadSignature);
    let renamed = |error: &Error| {
        matches!(
            error,
            Error::InvalidCertificate(UnsupportedSignatureAlgorithmForPublicKeyContext { .. })
        )
    };
    let is = |want: PeerIncompatible| {
        move |error: &Error| *error == Error::PeerIncompatible(want.clone())
    };
    let alien = |change: fn(&mut Peer)| {
        let mut peer = Peer::honest(FRIEND);
        change(&mut peer);
        peer
    };
    let mut wrong = Vec::new();
    type Is<'a> = Box<dyn Fn(&Error) -> bool + 'a>;
    // Пир, причина отказа, видит ли её сам узел-клиент.
    let cases: [(&str, Peer, Is<'_>, bool); 9] = [
        (
            "неверная подпись",
            Peer::liar(FRIEND, private(STRANGER)),
            Box::new(|error| *error == bad),
            true,
        ),
        (
            "подпись ML-DSA-44 при ключе ML-DSA-65",
            Peer::liar(FRIEND, weak(FRIEND)),
            Box::new(|error| *error == bad),
            true,
        ),
        (
            "ML-DSA-44",
            Peer::weak(FRIEND, SignatureScheme::ML_DSA_44),
            Box::new(is(PeerIncompatible::NoSignatureSchemesInCommon)),
            true,
        ),
        (
            "ML-DSA-44 под номером ML-DSA-65",
            Peer::weak(FRIEND, SignatureScheme::ML_DSA_65),
            Box::new(renamed),
            true,
        ),
        (
            "группа X25519",
            alien(|peer| peer.group = library::kx_group::X25519),
            Box::new(is(PeerIncompatible::NoKxGroupsInCommon)),
            false,
        ),
        (
            "группа ML-KEM-768",
            alien(|peer| peer.group = library::kx_group::MLKEM768),
            Box::new(is(PeerIncompatible::NoKxGroupsInCommon)),
            false,
        ),
        (
            "другой шифр",
            alien(|peer| peer.suite = library::cipher_suite::TLS13_AES_128_GCM_SHA256),
            Box::new(is(PeerIncompatible::NoCipherSuitesInCommon)),
            false,
        ),
        (
            "сертификат вместо ключа",
            alien(|peer| peer.is_raw = false),
            Box::new(is(PeerIncompatible::IncorrectCertificateTypeExtension)),
            false,
        ),
        (
            "клиент без ключа",
            alien(|peer| peer.has_key = false),
            Box::new(|error| *error == Error::NoCertificatesPresented),
            true,
        ),
    ];
    let friend = node(FRIEND).key();
    for (title, peer, is_expected, is_own_refusal) in &cases {
        for (is_client, known) in [(true, None), (true, Some(&friend)), (false, None)] {
            if is_client && !peer.has_key {
                continue;
            }
            // Ключ другого вида до подписи не дойдёт, если ждут именно ключ друга.
            let is_key_first = known.is_some() && title.starts_with("ML-DSA-44");
            let own = node(OWN);
            let mut after = known.cloned();
            let (result, _) = against(&own, is_client, &mut after, peer.end(!is_client));
            let is_right = match &result {
                Err(Closed::Key(KeyRefusal::Other)) => is_key_first,
                Err(Closed::Tls(error)) => {
                    !is_key_first && (is_expected(error) || is_client && !is_own_refusal)
                }
                Err(Closed::Cut) => is_client && !is_own_refusal,
                _ => false,
            };
            if !is_right || after.as_ref() != known {
                let got = result.map(|_| "открыт");
                wrong.push(format!("{title}, клиент {is_client}: {got:?}"));
            }
            unharmed(&own, is_client);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_key_is_checked_before_it_is_remembered() {
    let friend = node(FRIEND).key();
    let refused = |own: &Node, is_client, expected: Option<&PublicKey>, peer: &Peer, why| {
        let mut known = expected.cloned();
        let (result, _) = against(own, is_client, &mut known, peer.end(!is_client));
        assert_eq!(result.err(), Some(Closed::Key(why)));
        assert_eq!(known.as_ref(), expected);
    };
    for (is_client, expected) in [(true, None), (true, Some(&friend)), (false, None)] {
        // Свой ключ у пира, с верной подписью и без неё.
        let own = node(OWN);
        for peer in [Peer::honest(OWN), Peer::liar(OWN, private(STRANGER))] {
            refused(&own, is_client, expected, &peer, KeyRefusal::Own);
        }
        unharmed(&own, is_client);
        // Отзыв действует со следующего сеанса и на знакомый ключ. Новый ключ пира работает.
        let mut known = expected.cloned();
        let old = Peer::honest(FRIEND);
        let (first, _) = against(&own, is_client, &mut known, old.end(!is_client));
        assert_eq!(first.unwrap().peer(), &friend);
        own.revoke(&friend);
        refused(&own, is_client, expected, &old, KeyRefusal::Revoked);
        let new = Peer::honest(STRANGER).end(!is_client);
        let (next, _) = against(&own, is_client, &mut None, new);
        assert_eq!(next.unwrap().peer(), &node(STRANGER).key());
    }
    // Ждали друга, ответил посторонний.
    let own = node(OWN);
    let stranger = Peer::honest(STRANGER);
    refused(&own, true, Some(&friend), &stranger, KeyRefusal::Other);
    unharmed(&own, true);
    // Ключ сверяют целиком: у ожидаемого другой только последний байт.
    let mut near = friend.clone();
    near[1951] ^= 1;
    let honest = Peer::honest(FRIEND);
    refused(&own, true, Some(&near), &honest, KeyRefusal::Other);
    // Первый сеанс запомнил друга: теперь его ключ с чужой подписью и чужой ключ не проходят.
    let mut known = None;
    let (first, _) = against(&own, true, &mut known, Peer::honest(FRIEND).end(false));
    first.unwrap();
    assert_eq!(known.as_ref(), Some(&friend));
    let liar = Peer::liar(FRIEND, private(STRANGER));
    let (result, _) = against(&own, true, &mut known, liar.end(false));
    let bad = Closed::Tls(Error::InvalidCertificate(BadSignature));
    assert_eq!(result.err(), Some(bad));
    refused(&own, true, Some(&friend), &stranger, KeyRefusal::Other);
}

/// Обе стороны согласны на TLS вне профиля. Узел обязан увидеть это сам.
#[test]
fn a_session_outside_the_profile_is_closed() {
    let mut group = Peer::honest(FRIEND);
    group.group = library::kx_group::X25519;
    let mut suite = Peer::honest(FRIEND);
    suite.suite = library::cipher_suite::TLS13_AES_128_GCM_SHA256;
    for peer in [group, suite] {
        let (listener, address) = local();
        let hello = greet(&PAIRS);
        let results = scope(|threads| {
            let server = threads.spawn(|| {
                let socket = listener.accept().unwrap().0;
                open(socket, peer.end(false), &hello, soon()).err()
            });
            let socket = TcpStream::connect(address).unwrap();
            let client = open(socket, peer.end(true), &hello, soon()).err();
            [client, server.join().unwrap()]
        });
        assert_eq!(results, [Some(Closed::Mismatch), Some(Closed::Mismatch)]);
    }
}

/// Билеты и 0-RTT: пир их выдаёт, просит и помнит. Каждый сеанс всё равно полный.
#[test]
fn sessions_are_never_resumed() {
    let own = node(OWN);
    let peer = Peer::honest(FRIEND);
    let (generous_client, generous_server) = (peer.client_config(), peer.server_config());
    let friend = node(FRIEND).key();
    for expected in [None, None, Some(&friend), Some(&friend)] {
        let mut known = expected.cloned();
        let end = server(generous_server.clone());
        let (ours, theirs) = against(&own, true, &mut known, end);
        let (mut ours, mut theirs) = (ours.unwrap(), theirs.unwrap());
        talks(&mut ours, &mut theirs);
        let Connection::Client(inner) = &mut ours.link.tls else {
            panic!("узел — клиент");
        };
        assert_eq!(inner.handshake_kind(), Some(HandshakeKind::Full));
        assert!(inner.tls13_tickets_received() > 0 && !inner.is_early_data_accepted());
        let Connection::Server(inner) = &theirs.link.tls else {
            panic!("пир — сервер");
        };
        assert_eq!(inner.server_name(), None);
    }
    // Контроль: два щедрых пира сеанс возобновляют.
    let hello = greet(&PAIRS);
    for want in [HandshakeKind::Full, HandshakeKind::Resumed] {
        let (listener, address) = local();
        let kind = scope(|threads| {
            let server = threads.spawn(|| {
                let socket = listener.accept().unwrap().0;
                open(socket, server(generous_server.clone()), &hello, soon()).unwrap()
            });
            let socket = TcpStream::connect(address).unwrap();
            let mut ours = open(socket, client(generous_client.clone()), &hello, soon()).unwrap();
            talks(&mut ours, &mut server.join().unwrap());
            ours.link.tls.handshake_kind()
        });
        assert_eq!(kind, Some(want));
    }
    // Тот же клиент несёт узлу чужой билет, затем возвращается к узлу.
    for _ in 0..3 {
        let end = client(generous_client.clone());
        let (ours, theirs) = against(&own, false, &mut None, end);
        let (mut ours, mut theirs) = (ours.unwrap(), theirs.unwrap());
        talks(&mut ours, &mut theirs);
        assert_eq!(ours.link.tls.handshake_kind(), Some(HandshakeKind::Full));
        let Connection::Client(inner) = &theirs.link.tls else {
            panic!("пир — клиент");
        };
        assert_eq!(inner.tls13_tickets_received(), 0);
    }
}

/// Те же байты второй раз: в том же сеансе и в новом.
#[test]
fn replayed_bytes_are_refused() {
    let own = node(OWN);
    let peer = Peer::honest(FRIEND);
    let (ours, theirs) = against(&own, false, &mut None, peer.end(true));
    let (mut ours, mut theirs) = (ours.unwrap(), theirs.unwrap());
    let piece = pieces(Class::Client, b"once").unwrap().next().unwrap();
    theirs.link.tls.writer().write_all(&piece).unwrap();
    let mut record = Vec::new();
    theirs.link.tls.write_tls(&mut record).unwrap();
    theirs.link.socket.write_all(&record).unwrap();
    assert_eq!(ours.receive().unwrap(), (Class::Client, b"once".to_vec()));
    theirs.link.socket.write_all(&record).unwrap();
    assert_eq!(ours.receive(), Err(Closed::Tls(Error::DecryptError)));

    // Записать всё, что верный клиент сказал узлу.
    let (mut client, mut server) = (peer.end(true), own.tls.server().unwrap());
    let pass = |from: &mut Connection, to: &mut Connection| {
        let mut bytes = Vec::new();
        while from.wants_write() {
            from.write_tls(&mut bytes).unwrap();
        }
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            to.read_tls(&mut rest).unwrap();
            to.process_new_packets().unwrap();
        }
        bytes
    };
    let mut sent = Vec::new();
    while client.is_handshaking() || server.is_handshaking() {
        sent.extend(pass(&mut client, &mut server));
        pass(&mut server, &mut client);
    }
    let (result, _) = meet(&own, false, &mut None, |mut socket| {
        socket.write_all(&sent).unwrap();
        let _ = socket.read_to_end(&mut Vec::new());
    });
    assert_eq!(result.err(), Some(Closed::Tls(Error::DecryptError)));
    unharmed(&own, false);
}

/// Не TLS 1.3: клиент TLS 1.2 без расширений, сервер TLS 1.2 и просто текст.
#[test]
fn other_protocols_are_refused() {
    let own = node(OWN);
    let hello_of = |kind: u8, tail: &[u8]| {
        let mut body = vec![3, 3];
        body.extend([9; 32]);
        body.extend(tail);
        let size = body.len() as u8;
        let mut record = vec![22, 3, 3, 0, size + 4, kind, 0, 0, size];
        record.extend(body);
        record
    };
    let old_client = hello_of(1, &[0, 0, 2, 0xc0, 0x30, 1, 0]);
    let old_server = hello_of(2, &[0, 0xc0, 0x30, 0]);
    let text = b"GET / HTTP/1.1\r\n\r\n".to_vec();
    for (is_client, bytes) in [
        (false, &old_client),
        (true, &old_server),
        (false, &text),
        (true, &text),
    ] {
        let (result, _) = meet(&own, is_client, &mut None, |mut socket| {
            socket.write_all(bytes).unwrap();
            let _ = socket.read_to_end(&mut Vec::new());
        });
        assert!(matches!(result.err(), Some(Closed::Tls(_))), "{bytes:?}");
        unharmed(&own, is_client);
    }
}

/// Кусок другого класса закрывает сеанс сразу, а не по сроку: иначе узел копил бы шесть сообщений.
#[test]
fn a_foreign_class_ends_the_opening_at_once() {
    let own = node(OWN);
    let hello = format::write(&greet(&PAIRS));
    let hello: Vec<u8> = pieces(Class::Hello, &hello).unwrap().flatten().collect();
    for is_client in [true, false] {
        for class in [Class::Consensus, Class::Bulk, Class::Address] {
            for before in [&[][..], &hello] {
                let part = pieces(class, &[1; 20_000]).unwrap().next().unwrap();
                let begin = Instant::now();
                let (result, ()) = meet(&own, is_client, &mut None, |socket| {
                    let mut link = shaken(socket, is_client);
                    link.tls.writer().write_all(before).unwrap();
                    link.tls.writer().write_all(&part).unwrap();
                    let _ = link.handshake(Some(soon()));
                    let _ = link.socket.read_to_end(&mut Vec::new());
                });
                assert_eq!(result.err(), Some(Closed::Early));
                assert!(begin.elapsed() < OPENING / 2);
            }
        }
    }
}

#[test]
fn nothing_is_taken_before_the_pair_is_confirmed() {
    let own = node(OWN);
    let ours = format::write(&greet(&PAIRS));
    let theirs = greet(&PAIRS);
    let agree = format::write(&Agree {
        kind: format::net::AgreeKind::Agree,
        chosen: theirs.pairs.as_slice()[0].clone(),
        sent: theirs.pairs.clone(),
        received: theirs.pairs.clone(),
    });
    let whole = |class, bytes: &[u8]| pieces(class, bytes).unwrap().collect::<Vec<_>>();
    let part = || whole(Class::Consensus, &[1; 20_000]).swap_remove(0);
    let (hello, agree) = (whole(Class::Hello, &ours), whole(Class::Hello, &agree));
    let vote = whole(Class::Consensus, b"vote");
    for (pieces, want) in [
        // Контроль: сразу после подтверждения сообщение принято.
        (vec![&hello[0], &agree[0], &vote[0]], None),
        (vec![&vote[0]], Some(Closed::Early)),
        (vec![&hello[0], &vote[0]], Some(Closed::Early)),
        (vec![&hello[0], &part(), &agree[0]], Some(Closed::Early)),
        (vec![&part(), &hello[0], &agree[0]], Some(Closed::Early)),
        (
            vec![&hello[0], &hello[0]],
            Some(Closed::Form(Refusal::Code)),
        ),
        (vec![&agree[0]], Some(Closed::Form(Refusal::Code))),
    ] {
        for is_client in [true, false] {
            let end = Peer::honest(FRIEND).end(!is_client);
            let (result, _link) = meet(&own, is_client, &mut None, |socket| {
                let mut link = Link::new(socket, end);
                link.handshake(Some(soon())).unwrap();
                for piece in &pieces {
                    link.tls.writer().write_all(piece).unwrap();
                }
                // Узел мог закрыть сеанс раньше, чем все байты ушли.
                let _ = link.handshake(Some(soon()));
                link
            });
            match result {
                Ok(mut session) => {
                    assert_eq!(want, None);
                    let vote = (Class::Consensus, b"vote".to_vec());
                    assert_eq!(session.receive().unwrap(), vote);
                }
                Err(why) => assert_eq!(Some(why), want),
            }
        }
    }
}

/// Молчание в рукопожатии, до приветствия и до подтверждения, а ещё байт в секунду. Срок один на всё открытие.
#[test]
fn a_stuck_opening_ends_in_time() {
    #[derive(Clone, Copy, Debug)]
    enum Stuck {
        Silent,
        Drip,
        NoHello,
        NoAgree,
    }
    let own = node(OWN);
    // Пир ждёт, пока узел закроет сокет, но дольше срока. Без срока узел увидел бы обрыв.
    let hold = |mut socket: &TcpStream| {
        let over = OPENING + Duration::from_secs(6);
        socket.set_read_timeout(Some(over)).unwrap();
        while socket.read(&mut [0; 4096]).is_ok_and(|count| count > 0) {}
    };
    let act = |stuck, is_client: bool, mut socket: TcpStream| match stuck {
        Stuck::Silent => hold(&socket),
        Stuck::Drip => {
            // Заголовок обещает 512 байт рукопожатия.
            socket.write_all(&[22, 3, 3, 2, 0]).unwrap();
            for _ in 0..16 {
                if socket.write_all(&[1]).is_err() {
                    break;
                }
                sleep(Duration::from_secs(1));
            }
        }
        Stuck::NoHello | Stuck::NoAgree => {
            let mut link = Link::new(socket, Peer::honest(FRIEND).end(!is_client));
            link.handshake(Some(soon())).unwrap();
            if matches!(stuck, Stuck::NoAgree) {
                let hello = format::write(&greet(&PAIRS));
                link.send(Class::Hello, &hello, Some(soon())).unwrap();
            }
            hold(&link.socket);
        }
    };
    scope(|threads| {
        for stuck in [Stuck::Silent, Stuck::Drip, Stuck::NoHello, Stuck::NoAgree] {
            for is_client in [true, false] {
                let (own, act) = (&own, &act);
                threads.spawn(move || {
                    let begin = Instant::now();
                    let (result, ()) = meet(own, is_client, &mut None, |socket| {
                        act(stuck, is_client, socket);
                    });
                    let title = format!("{stuck:?}, клиент {is_client}");
                    assert_eq!(result.err(), Some(Closed::Late), "{title}");
                    let took = begin.elapsed();
                    assert!(
                        (OPENING..OPENING * 3 / 2).contains(&took),
                        "{title}: {took:?}"
                    );
                });
            }
        }
    });
    unharmed(&own, true);
}

#[test]
fn an_extra_opening_is_refused_before_the_handshake() {
    let own = node(OWN);
    let (listener, address) = local();
    let count = || own.openings.load(Ordering::Relaxed);
    let wait = |want| {
        let end = soon();
        while count() != want {
            assert!(Instant::now() < end, "открытий {}", count());
            sleep(Duration::from_millis(5));
        }
    };
    scope(|threads| {
        let mut silent = Vec::new();
        for at in 0..OPENINGS {
            let own = &own;
            if at % 2 == 0 {
                silent.push(TcpStream::connect(address).unwrap());
                let socket = listener.accept().unwrap().0;
                threads.spawn(move || assert_eq!(own.accept(socket).err(), Some(Closed::Cut)));
            } else {
                threads.spawn(move || {
                    let result = own.connect(address, &mut None);
                    assert_eq!(result.err(), Some(Closed::Cut));
                });
                silent.push(listener.accept().unwrap().0);
            }
        }
        wait(OPENINGS);
        let (result, said) = meet(&own, false, &mut None, |mut socket| {
            let mut said = Vec::new();
            let _ = socket.write_all(&[22]);
            let _ = socket.read_to_end(&mut said);
            said
        });
        assert_eq!((result.err(), said), (Some(Closed::Busy), Vec::new()));
        // Исходящее открытие тоже лишнее: до сокета дело не дошло.
        assert_eq!(own.connect(address, &mut None).err(), Some(Closed::Busy));
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err());
        assert_eq!(count(), OPENINGS);
        // Закрылось одно — место есть у одного.
        drop(silent.pop());
        wait(OPENINGS - 1);
        let friend = Peer::honest(FRIEND);
        let (next, _) = against(&own, false, &mut None, friend.end(true));
        next.unwrap();
        drop(silent);
    });
    unharmed(&own, false);
}

/// Настройка одна на все сеансы: у сервера и у клиента на каждый ожидаемый ключ.
#[test]
fn settings_outlive_sessions() {
    let own = node(OWN);
    let friend = node(FRIEND).key();
    for _ in 0..3 {
        for expected in [None, Some(&friend)] {
            own.tls.client(expected).unwrap();
        }
    }
    let settings = own.tls.settings();
    assert_eq!(
        settings,
        "клиентов 2, ранние данные 0, билетов 0 и 0, ранних байтов 0"
    );
}

/// Условие 4 допуска сеанса: records/reports/2026-12-29-orvion-x09.11.md#decisions.
#[test]
fn node_code_never_exports_secrets() {
    // Имена собраны из частей, чтобы поиск не нашёл сам себя.
    let banned = [
        ["key", "_log"].concat(),
        ["enable_secret", "_extraction"].concat(),
        ["dangerous_into", "_kernel_connection"].concat(),
        ["dangerous_extract", "_secrets"].concat(),
    ];
    let find = |text: &str| {
        banned
            .iter()
            .filter(|name| text.contains(&name[..]))
            .count()
    };
    for name in &banned {
        assert_eq!(find(&format!("config.{name} = x;")), 1);
    }
    let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                files += 1;
                let text = std::fs::read_to_string(&path).unwrap();
                assert_eq!(find(&text), 0, "{}", path.display());
            }
        }
    }
    assert!(files > 50, "файлов {files}");
}

#[test]
fn a_wrong_key_file_is_refused() {
    let chain = || label("ORVION_TEST");
    let good = private(OWN);
    for bad in [&[][..], &good[1..], &good[..good.len() - 1], &weak(OWN)] {
        assert!(Node::new(G, chain(), bad).is_none());
    }
}
