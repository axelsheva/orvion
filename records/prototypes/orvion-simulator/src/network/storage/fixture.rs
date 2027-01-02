//! Two synthetic RGBA images. The transport swaps the two halves of each
//! 1 MiB part. This reversible mock is deliberately not encryption.
use super::{FileKind, PARTS, Replica};
use ring::digest::{Context, SHA256};
use std::sync::OnceLock;

const MIB: usize = 1 << 20;
type Hash = [u8; 32];

fn hash(left: &[u8], right: &[u8]) -> Hash {
    let mut h = Context::new(&SHA256);
    h.update(left);
    h.update(right);
    finish(h)
}

fn finish(h: Context) -> Hash {
    h.finish().as_ref().try_into().expect("SHA-256")
}

fn hex(hash: &Hash) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for byte in hash {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn band(data: &mut [u8], pixel: [u8; 4]) {
    data[..4].copy_from_slice(&pixel);
    let mut size = 4;
    while size < data.len() {
        data.copy_within(..size, size);
        size *= 2;
    }
}

fn part(file: FileKind, index: u16, damaged: bool) -> Vec<u8> {
    let mut bytes = vec![0; MIB];
    let n = (index - 1) as u8;
    let (second, first) = bytes.split_at_mut(MIB / 2);
    match file {
        FileKind::Atlas => {
            band(first, [n, 110, 255 - n, 255]);
            band(second, [n, 140, 255 - n, 255]);
        }
        FileKind::Halo => {
            band(first, [255 - n, n, 74, 255]);
            band(second, [255 - n, n, 92, 255]);
        }
    }
    if damaged && index == PARTS {
        bytes[MIB - 1] ^= 1;
    }
    bytes
}

fn decode(h: &mut Context, encoded: &[u8]) {
    h.update(&encoded[MIB / 2..]);
    h.update(&encoded[..MIB / 2]);
}

fn tree(leaves: Vec<Hash>) -> Vec<Vec<Hash>> {
    let mut levels = vec![leaves];
    while levels.last().unwrap().len() > 1 {
        let parents = levels
            .last()
            .unwrap()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| hash(&pair[0], &pair[1]))
            .collect();
        levels.push(parents);
    }
    levels
}

#[derive(Debug)]
pub(super) struct Reference {
    original: Hash,
    levels: Vec<Vec<Hash>>,
}

impl Reference {
    pub(super) fn before_placement(file: FileKind) -> &'static Self {
        static ATLAS: OnceLock<Reference> = OnceLock::new();
        static HALO: OnceLock<Reference> = OnceLock::new();
        let slot = match file {
            FileKind::Atlas => &ATLAS,
            FileKind::Halo => &HALO,
        };
        // Only the immutable owner manifest is shared. Replica bytes, reads
        // and validation outcomes never enter this cache.
        slot.get_or_init(|| {
            let mut original = Context::new(&SHA256);
            let leaves = (1..=PARTS)
                .map(|i| {
                    let bytes = part(file, i, false);
                    decode(&mut original, &bytes);
                    hash(&i.to_be_bytes(), &bytes)
                })
                .collect();
            Reference {
                original: finish(original),
                levels: tree(leaves),
            }
        })
    }

    fn root(&self) -> Hash {
        self.levels.last().unwrap()[0]
    }

    pub(super) fn labels(&self) -> [String; 2] {
        [hex(&self.root()), hex(&self.original)]
    }

    fn path_matches(&self, index: u16, bytes: &[u8]) -> bool {
        let mut node = hash(&index.to_be_bytes(), bytes);
        let mut offset = (index - 1) as usize;
        for level in self.levels.iter().take_while(|v| v.len() > 1) {
            let sibling = level[offset ^ 1];
            node = if offset.is_multiple_of(2) {
                hash(&node, &sibling)
            } else {
                hash(&sibling, &node)
            };
            offset /= 2;
        }
        node == self.root()
    }

    pub(super) fn verified(&self, file: FileKind, replica: &Replica, indices: &[u16]) -> u32 {
        indices
            .iter()
            .filter(|&&i| replica.has(i) && self.path_matches(i, &part(file, i, replica.corrupt)))
            .count() as u32
    }
}

/// Fresh per-attempt digest state. Replay reconstructs it from the read steps.
#[derive(Clone)]
pub(super) struct Reader {
    leaves: Vec<Hash>,
    original: Context,
    pub(super) bands: Vec<[u8; 4]>,
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("parts", &self.leaves.len())
            .finish()
    }
}

impl Reader {
    pub(super) fn new() -> Self {
        Self {
            leaves: Vec::with_capacity(PARTS as usize),
            original: Context::new(&SHA256),
            bands: Vec::with_capacity(PARTS as usize * 2),
        }
    }

    pub(super) fn read(&mut self, file: FileKind, replica: &Replica, end: u16) -> u16 {
        for index in self.leaves.len() as u16 + 1..=end {
            if !replica.has(index) {
                break;
            }
            let bytes = part(file, index, replica.corrupt);
            self.leaves.push(hash(&index.to_be_bytes(), &bytes));
            decode(&mut self.original, &bytes);
            // The two catalog images consist of solid 16-row RGBA bands.
            // Capture the pixels from this transfer, in decoded order. Only
            // both matching digests permit publication of this compact copy.
            for offset in [MIB / 2, 0] {
                self.bands
                    .push(bytes[offset..offset + 4].try_into().unwrap());
            }
        }
        self.leaves.len() as u16
    }

    pub(super) fn check(self, reference: &Reference) -> (bool, Option<bool>) {
        let root_ok = self.leaves.len() == PARTS as usize
            && tree(self.leaves).last().unwrap()[0] == reference.root();
        (
            root_ok,
            root_ok.then(|| finish(self.original) == reference.original),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_valid_part_in_the_wrong_position_and_a_bad_sibling_fail_the_path_check() {
        let file = FileKind::Atlas;
        let reference = Reference::before_placement(file);
        let bytes = part(file, 17, false);
        assert!(reference.path_matches(17, &bytes));
        assert!(!reference.path_matches(18, &bytes));
        let mut other = Reference {
            levels: reference.levels.clone(),
            original: reference.original,
        };
        other.levels[2][5][2] ^= 1;
        assert!(!other.path_matches(17, &bytes));
        assert!(!reference.path_matches(PARTS, &part(file, PARTS, true)));
    }
}
