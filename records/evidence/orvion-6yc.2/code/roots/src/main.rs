//! Наш корень при t = 0 и корень авторов после каждого из 1 000 добавлений (ADR 0005, #trees).
//! Их файл дерева собирает только эта программа, в прототип он не входит.
#[allow(dead_code)]
#[path = "../../../genoryn/crates/krypton-core/src/tree.rs"]
mod authors;
#[allow(dead_code)]
#[path = "../../prototype/src/tree.rs"]
mod ours;

use krypton_crypto::hash::shake;
use krypton_crypto::rescue::merkle_node;

fn main() {
    let (mut a, mut b) = (authors::MemTree::new(), ours::Tree::new(0));
    assert_eq!(a.root(), b.root(), "корень пустого дерева");
    for i in 0..1_000u64 {
        let mut leaf = [0; 32];
        shake("orvion-6yc.2/roots", &i.to_le_bytes(), &mut leaf);
        let leaf = krypton_crypto::field::digest_from_uniform(&leaf);
        assert_eq!(a.append(leaf), b.append(leaf));
        assert_eq!(a.root(), b.root(), "корень после {} добавлений", i + 1);
        // Путь каждого сотого листа сверяют тоже: по нему строят доказательство.
        if i % 100 == 99 {
            for p in 0..=i {
                assert_eq!(a.path(p), b.path(p), "путь листа {p}");
            }
        }
    }
    // Контроль: дерево с другим порядком листьев обязано дать другой корень.
    let (mut c, mut d) = (ours::Tree::new(0), ours::Tree::new(0));
    let (x, y) = (merkle_node(&a.root(), &a.root()), a.root());
    c.append(x);
    c.append(y);
    d.append(y);
    d.append(x);
    assert_ne!(c.root(), d.root());
    println!("корни равны: пустое дерево и 1000 добавлений; пути равны: 10 размеров");
}
