//! Ключ просмотра и восстановление кошелька: история без доказательств, местный поиск и приватный индекс.
use crate::node::Raw;
use crate::tree::{LOCAL, Tree};
use crate::wallet::{Key, Rng};
use krypton_crypto::field::{Digest, digest_from_bytes, digest_to_bytes};
use krypton_crypto::rescue::{SpendKeys, merkle_node, note_commitment, nullifier};
use krypton_crypto::{aead, kem};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;
use std::time::Instant;

/// Три значения без `sk` и `ak`: ADR 0005 #threats.
pub struct ViewKey {
    /// Секрет шифрования, из него получен `kem`.
    pub seed: [u8; 96],
    kem: kem::SecretKey,
    pub owner: Digest,
    pub nk: Digest,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub place: u64,
    pub value: u64,
    pub rcm: Digest,
    pub spent: bool,
}

/// Полный ключ и ключ просмотра одного поколения.
pub fn generation(rng: &mut Rng) -> (Rc<Key>, ViewKey) {
    let (spend, seed) = (SpendKeys::from_sk(rng.digest()), rng.array());
    let view = ViewKey {
        seed,
        kem: kem::SecretKey::from_seed(&seed),
        owner: spend.owner,
        nk: spend.nk,
    };
    let kem = kem::SecretKey::from_seed(&seed);
    (Rc::new(Key { spend, kem }), view)
}

impl ViewKey {
    fn read(&self, commitment: &Raw, text: &[u8]) -> Option<(u64, Digest)> {
        let (head, body) = text.split_at(kem::CIPHERTEXT_LEN);
        let key = self.kem.decapsulate(head).ok()?;
        let plain = aead::open(&key, &[0; 24], commitment, body).ok()?;
        let value = u64::from_le_bytes(plain[..8].try_into().unwrap());
        let rcm = digest_from_bytes(plain[8..40].try_into().unwrap()).ok()?;
        (digest_to_bytes(&note_commitment(&self.owner, value, &rcm)) == *commitment)
            .then_some((value, rcm))
    }

    /// Свои выходы поддерева и их расход.
    pub fn scan(&self, t: u8, list: &[(Raw, Vec<u8>)], used: &HashSet<Raw>) -> Vec<Found> {
        let mine = |(i, (c, text)): (usize, &(Raw, Vec<u8>))| {
            let (value, rcm) = self.read(c, text)?;
            let place = u64::from(t) << LOCAL | i as u64;
            Some(Found {
                place,
                value,
                rcm,
                spent: used.contains(&digest_to_bytes(&nullifier(&self.nk, place))),
            })
        };
        list.iter().enumerate().filter_map(mine).collect()
    }
}

/// Корень, который даёт путь из `place`.
fn climb(leaf: Digest, place: u64, path: &[Digest]) -> Digest {
    path.iter().enumerate().fold(leaf, |node, (k, side)| {
        if place >> k & 1 == 0 {
            merkle_node(&node, side)
        } else {
            merkle_node(side, &node)
        }
    })
}

/// Ответ индекса кошелёк сверяет с корнем комитета: своё обязательство и путь.
fn confirmed(owner: &Digest, f: &Found, path: &[Digest], root: &Raw) -> bool {
    let leaf = note_commitment(owner, f.value, &f.rcm);
    digest_to_bytes(&climb(leaf, f.place, path)) == *root
}

const T: u8 = 1;
/// Свои выходы по T05: 10, один израсходован.
const OWN: usize = 10;

/// Восстановление на `outputs` выходах. Доказательств в этой истории нет.
pub fn restore(rng: &mut Rng, outputs: usize) {
    let start = Instant::now();
    let ((_, old), (_, new), foreign) = (generation(rng), generation(rng), Key::new(rng));
    let publics = [&old, &new].map(|v| v.kem.public().clone());
    // Половина своих выходов — до смены прав, половина — после.
    let mut places = [BTreeSet::new(), BTreeSet::new()];
    for (g, set) in places.iter_mut().enumerate() {
        while set.len() < OWN / 2 {
            set.insert(g * outputs / 2 + rng.next(outputs / 2));
        }
    }
    let spent = *places[0].first().unwrap();
    // Обманный выход: шифртекст открывается прежним ключом, но сумма в нём не та, что в обязательстве.
    let decoy = (0..outputs).find(|i| !places[0].contains(i)).unwrap();
    let (mut tree, mut list) = (Tree::new(T), Vec::with_capacity(outputs));
    let mut truth = [BTreeMap::new(), BTreeMap::new()];
    for i in 0..outputs {
        let g = (0..2).find(|g| places[*g].contains(&i));
        let to = if i == decoy { Some(0) } else { g };
        let (value, rcm) = (1 + rng.next_value(), rng.digest());
        let (owner, public) = match to {
            Some(g) => ([&old, &new][g].owner, &publics[g]),
            None => (foreign.spend.owner, foreign.kem.public()),
        };
        let leaf = note_commitment(&owner, value, &rcm);
        let commitment = digest_to_bytes(&leaf);
        let mut plain = [0; 8 + 32 + 128];
        plain[..8].copy_from_slice(&(value + u64::from(i == decoy)).to_le_bytes());
        plain[8..40].copy_from_slice(&digest_to_bytes(&rcm));
        let (mut text, key) = kem::encapsulate_with_rng(public, rng).unwrap();
        text.extend(aead::seal(&key, &[0; 24], &commitment, &plain));
        assert_eq!(text.len(), crate::node::CIPHERTEXT);
        let place = tree.append(leaf);
        list.push((commitment, text));
        if let Some(g) = g {
            truth[g].insert(place, (value, i == spent));
        }
    }
    // Две метки на операцию из двух выходов. Одна из них — настоящий расход.
    let mut used: HashSet<Raw> = (1..outputs)
        .map(|_| digest_to_bytes(&rng.digest()))
        .collect();
    let real = nullifier(&old.nk, u64::from(T) << LOCAL | spent as u64);
    used.insert(digest_to_bytes(&real));
    let root = digest_to_bytes(&tree.root());
    eprintln!(
        "история {outputs}: секунд {:.1}",
        start.elapsed().as_secs_f32()
    );

    let (start, sum) = (
        Instant::now(),
        |f: &[Found]| -> BTreeMap<u64, (u64, bool)> {
            f.iter().map(|f| (f.place, (f.value, f.spent))).collect()
        },
    );
    let (list, used) = (&list, &used);
    // Местный поиск и индекс — две стороны: каждая читает историю сама.
    let [local_old, local_new, index_old, index_new, rebuilt] = std::thread::scope(|s| {
        let scan = |v: &ViewKey| v.scan(T, list, used);
        let (o, n) = (&old, &new);
        let jobs = [o, n, o, n].map(|v| s.spawn(move || (scan(v), Raw::default())));
        let tree = s.spawn(move || {
            let mut tree = Tree::new(T);
            for (c, _) in list {
                tree.append(digest_from_bytes(c).unwrap());
            }
            (vec![], digest_to_bytes(&tree.root()))
        });
        let [a, b, c, d] = jobs.map(|j| j.join().unwrap());
        [a, b, c, d, tree.join().unwrap()]
    });
    eprintln!(
        "поиск {outputs}: секунд {:.1}",
        start.elapsed().as_secs_f32()
    );
    assert_eq!(rebuilt.1, root, "дерево кошелька и комитета");
    assert_eq!(
        (sum(&local_old.0), sum(&local_new.0)),
        (truth[0].clone(), truth[1].clone())
    );
    let all: Vec<_> = local_old.0.iter().chain(&local_new.0).collect();
    let unspent = all.iter().filter(|f| !f.spent).count();
    assert_eq!((all.len(), unspent), (OWN, OWN - 1));
    println!(
        "{outputs} выходов, местно: своих {}, из них не израсходовано {unspent}, чужих 0, корень сошёлся",
        all.len()
    );
    println!(
        "{outputs} выходов, смена прав: прежний ключ нашёл {} прежних, новый — {} новых, вместе вся история",
        local_old.0.len(),
        local_new.0.len()
    );
    println!("{outputs} выходов, местно: выход с ложной суммой в шифртексте своим не признан");
    if outputs <= 1_000 {
        let mut short = Tree::new(T);
        for (c, _) in &list[1..] {
            short.append(digest_from_bytes(c).unwrap());
        }
        assert_ne!(digest_to_bytes(&short.root()), root);
        println!("{outputs} выходов, местно: пропавший выход пойман, корень другой");
    }

    let mut bytes = 0;
    for (view, found, side) in [(&old, &index_old.0, 0), (&new, &index_new.0, 1)] {
        assert_eq!(sum(found), truth[side]);
        for f in found {
            let path = tree.path(f.place);
            bytes += 8 + 8 + 32 + 1 + 32 * path.len();
            assert!(confirmed(&view.owner, f, &path, &root));
            // Индекс солгал о сумме или месте: сверка с корнем это ловит.
            let lies = [
                Found {
                    value: f.value + 1,
                    ..f.clone()
                },
                Found {
                    place: f.place ^ 1,
                    ..f.clone()
                },
            ];
            assert!(
                lies.iter()
                    .all(|l| !confirmed(&view.owner, l, &path, &root))
            );
            // А ложную отметку расхода — нет: ни обязательство, ни путь её не содержат.
            let lie = Found {
                spent: !f.spent,
                ..f.clone()
            };
            assert!(confirmed(&view.owner, &lie, &path, &root));
        }
    }
    println!(
        "{outputs} выходов, индекс: каждый выход подтверждён путём до корня, ложные сумма и место пойманы, ложная отметка расхода — нет"
    );
    println!(
        "{outputs} выходов, индекс с прежним ключом: новых выходов видит {}",
        index_old
            .0
            .iter()
            .filter(|f| truth[1].contains_key(&f.place))
            .count()
    );
    println!(
        "{outputs} выходов, загрузка: местно {} байт, через индекс {bytes} байт",
        outputs * (32 + crate::node::CIPHERTEXT) + 32 * used.len()
    );
}
