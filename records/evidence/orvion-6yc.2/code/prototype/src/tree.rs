//! Поддерево t: полное дерево глубины 40, в котором заполнена только часть t (ADR 0005, #trees).
use krypton_crypto::field::{Digest, ZERO_DIGEST};
use krypton_crypto::rescue::merkle_node;
use krypton_zk::layout::DEPTH;

/// Уровни внутри поддерева. Старшие 8 бит места — номер t.
pub const LOCAL: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    t: u8,
    empty: Vec<Digest>,
    /// `levels[k]` — узлы уровня k слева направо, без пустых справа.
    levels: Vec<Vec<Digest>>,
}

impl Tree {
    pub fn new(t: u8) -> Self {
        let mut empty = vec![ZERO_DIGEST];
        for k in 0..DEPTH {
            empty.push(merkle_node(&empty[k], &empty[k]));
        }
        Self {
            t,
            empty,
            levels: vec![Vec::new(); LOCAL + 1],
        }
    }

    pub fn len(&self) -> u64 {
        self.levels[0].len() as u64
    }

    /// Полное место листа: номер поддерева, затем место в нём.
    fn place(&self, i: u64) -> u64 {
        u64::from(self.t) << LOCAL | i
    }

    pub fn append(&mut self, leaf: Digest) -> u64 {
        let place = self.len();
        assert!(place < 1 << LOCAL, "поддерево заполнено");
        let (mut i, mut node) = (place as usize, leaf);
        for k in 0..=LOCAL {
            let level = &mut self.levels[k];
            if i == level.len() {
                level.push(node)
            } else {
                level[i] = node
            }
            if k < LOCAL {
                let left = level[i & !1];
                node = merkle_node(&left, level.get(i | 1).unwrap_or(&self.empty[k]));
                i >>= 1;
            }
        }
        self.place(place)
    }

    pub fn root(&self) -> Digest {
        let mut node = *self.levels[LOCAL].first().unwrap_or(&self.empty[LOCAL]);
        for k in LOCAL..DEPTH {
            node = if u64::from(self.t) >> (k - LOCAL) & 1 == 0 {
                merkle_node(&node, &self.empty[k])
            } else {
                merkle_node(&self.empty[k], &node)
            };
        }
        node
    }

    /// Соседи от листа вверх. `place` — полное место.
    pub fn path(&self, place: u64) -> Vec<Digest> {
        (0..DEPTH)
            .map(|k| {
                let sibling = ((place & ((1 << LOCAL) - 1)) >> k ^ 1) as usize;
                if k < LOCAL {
                    *self.levels[k].get(sibling).unwrap_or(&self.empty[k])
                } else {
                    self.empty[k]
                }
            })
            .collect()
    }

    pub fn find(&self, leaf: &Digest) -> Option<u64> {
        self.levels[0]
            .iter()
            .position(|l| l == leaf)
            .map(|i| self.place(i as u64))
    }
}
