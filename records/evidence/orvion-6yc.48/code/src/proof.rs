//! Отношения «ставка» и «раскрытие» на деталях voleith 0.5.0: уровень 192, профиль FAST, ADR 0006 #statements.
//! Своего здесь только условия. Хеш, маскировку и доказательство делает библиотека.
use crate::bid::{LABEL, Relation, Statement, preimage};
use crate::node::Raw;
use std::convert::Infallible;
use voleith::gadgets::keccak::{
    Byte, Layout, constrain_permutation, shake256_block, shake256_input,
};
use voleith::rand_core::{TryCryptoRng, TryRng};
use voleith::{Challenge, Eval, L192, Level, Profile, Shape, Val};

const PROFILE: Profile<L192> = Profile::<L192>::FAST;
const LAYOUT: Layout = Layout::DEGREE_16;

/// Группы условий. Опыт выключает по одной: без неё ложный вход обязан пройти.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    /// C = SHAKE256(метка ‖ место ‖ p ‖ r).
    Hash,
    /// Каждый заём M − p посчитан верно.
    MostSteps,
    /// Последний заём M − p равен 0: p ≤ M.
    MostLast,
    /// Каждый заём p − 1 посчитан верно.
    OneSteps,
    /// Последний заём p − 1 равен 0: p ≥ 1.
    OneLast,
}

/// Скрытые биты ставки: p (64), r (256), заёмы M − p (64), заёмы p − 1 (64), состояния хеша.
/// У раскрытия p открыта: r (256), состояния хеша.
struct Circuit<'a> {
    st: &'a Statement,
    without: Option<Group>,
}

const PRICE_AT: usize = 0;
const MOST_AT: usize = 320;
const ONE_AT: usize = 384;

impl Circuit<'_> {
    fn salt_at(&self) -> usize {
        match self.st.relation {
            Relation::Bid => 64,
            Relation::Reveal => 0,
        }
    }
    fn states_at(&self) -> usize {
        match self.st.relation {
            Relation::Bid => 448,
            Relation::Reveal => 256,
        }
    }
    fn has(&self, group: Group) -> bool {
        self.without != Some(group)
    }

    /// Заём x − y: следующий = большинство(не x, y, прежний), начальный равен 0.
    fn subtract<E: Eval>(
        &self,
        e: &mut E,
        (steps, last): (Group, Group),
        at: usize,
        x: impl Fn(&E, usize) -> Val<E::L>,
        y: impl Fn(&E, usize) -> Val<E::L>,
    ) {
        if self.has(steps) {
            let mut borrow = e.constant_bit(0);
            for i in 0..64 {
                let not_x = e.add(x(e, i), e.constant_bit(1));
                let both = e.mul(e.add(not_x, borrow), e.add(y(e, i), borrow));
                let next = e.add(both, borrow);
                borrow = e.bit(at + i);
                e.constrain_zero(e.add(next, borrow));
            }
        }
        if self.has(last) {
            e.constrain_zero(e.bit(at + 63));
        }
    }
}

/// Место бита 2^i цены: байты старшим вперёд, биты в байте младшим вперёд.
fn price_bit(i: usize) -> usize {
    PRICE_AT + 8 * (7 - i / 8) + i % 8
}

impl voleith::Statement for Circuit<'_> {
    type Prepared<L: Level> = ();

    fn witness_bits(&self) -> usize {
        self.states_at() + LAYOUT.committed_bits()
    }
    fn degree(&self) -> usize {
        LAYOUT.degree()
    }
    /// Имя и версия отношения, затем поля постоянной длины: разные утверждения дают разные байты.
    fn write_public(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(match self.st.relation {
            Relation::Bid => b"orvion/bid/1\0\0\0",
            Relation::Reveal => b"orvion/reveal/1",
        });
        out.push(LABEL);
        out.extend_from_slice(&self.st.commitment);
        out.extend_from_slice(&self.st.place);
        out.extend_from_slice(&self.st.value.to_be_bytes());
    }
    fn prepare<L: Level>(&self, _: &Challenge<L>) {}

    fn constraints<L: Level, E: Eval<F = L::Field>>(&self, _: &(), e: &mut E) {
        if self.has(Group::Hash) {
            let price = self.st.value.to_be_bytes();
            let input: [Byte; 73] = std::array::from_fn(|i| match i {
                0 => Byte::Public(LABEL),
                1..33 => Byte::Public(self.st.place[i - 1]),
                33..41 if self.st.relation == Relation::Bid => {
                    Byte::Witness(PRICE_AT + 8 * (i - 33))
                }
                33..41 => Byte::Public(price[i - 33]),
                _ => Byte::Witness(self.salt_at() + 8 * (i - 41)),
            });
            let state = shake256_input(e, &input);
            let out = constrain_permutation(e, &LAYOUT, state, self.states_at(), 256);
            for (i, bit) in out.iter().enumerate() {
                let want = e.constant_bit((self.st.commitment[i / 8] >> (i % 8)) & 1);
                e.constrain_zero(e.add(*bit, want));
            }
            e.give_vals(out);
        }
        if self.st.relation == Relation::Bid {
            let most = self.st.value;
            self.subtract(
                e,
                (Group::MostSteps, Group::MostLast),
                MOST_AT,
                |e, i| e.constant_bit((most >> i) as u8 & 1),
                |e, i| e.bit(price_bit(i)),
            );
            self.subtract(
                e,
                (Group::OneSteps, Group::OneLast),
                ONE_AT,
                |e, i| e.bit(price_bit(i)),
                |e, i| e.constant_bit(u8::from(i == 0)),
            );
        }
    }
}

/// Заём из каждого бита x − y. Бит i — заём после бита i.
fn borrows(x: u64, y: u64) -> u64 {
    (0..64).fold(0, |out, i| {
        let low = u64::MAX >> (63 - i);
        out | u64::from(x & low < y & low) << i
    })
}

fn witness(circuit: &Circuit, price: u64, salt: &Raw, borrows: [u64; 2]) -> Vec<u8> {
    let mut w = vec![0; voleith::Statement::witness_bits(circuit) / 8];
    if circuit.st.relation == Relation::Bid {
        w[..8].copy_from_slice(&price.to_be_bytes());
        w[MOST_AT / 8..][..8].copy_from_slice(&borrows[0].to_le_bytes());
        w[ONE_AT / 8..][..8].copy_from_slice(&borrows[1].to_le_bytes());
    }
    w[circuit.salt_at() / 8..][..32].copy_from_slice(salt);
    let block = shake256_block(&preimage(&circuit.st.place, price, salt));
    LAYOUT.write_witness(&block, &mut w, circuit.states_at());
    w
}

/// 32 байта случайности, которые библиотека берёт одним запросом. Повтор даёт то же доказательство.
struct Once(Raw);

impl TryRng for Once {
    type Error = Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        unreachable!("библиотека берёт только байты")
    }
    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        unreachable!("библиотека берёт только байты")
    }
    fn try_fill_bytes(&mut self, out: &mut [u8]) -> Result<(), Infallible> {
        out.copy_from_slice(&self.0);
        Ok(())
    }
}
impl TryCryptoRng for Once {}

/// Отказ клиента. Причину не называет: номер условия выдал бы, велика ли цена.
#[derive(Debug)]
pub struct Refused;

pub fn prove(
    st: &Statement,
    price: u64,
    salt: &Raw,
    context: &Raw,
    random: Raw,
) -> Result<Vec<u8>, Refused> {
    let circuit = Circuit { st, without: None };
    let honest = [borrows(st.value, price), borrows(price, 1)];
    let w = witness(&circuit, price, salt, honest);
    voleith::prove(&PROFILE, &circuit, &w, context, &mut Once(random)).map_err(|_| Refused)
}

/// Подделка: доказывает ложный вход в обход проверки клиента. `lie` — заёмы вместо верных: M − p и p − 1.
/// `without` — система, в которой доказывают: полная или без одной группы.
pub fn prove_false(
    st: &Statement,
    (price, salt, lie): (u64, &Raw, Option<[u64; 2]>),
    context: &Raw,
    random: Raw,
    without: Option<Group>,
) -> Vec<u8> {
    let circuit = Circuit { st, without };
    let honest = [borrows(st.value, price), borrows(price, 1)];
    let w = witness(&circuit, price, salt, lie.unwrap_or(honest));
    voleith::proof::prove_unchecked(&PROFILE, &circuit, &w, context, &mut Once(random))
        .expect("подделка")
}

pub fn verify(st: &Statement, context: &Raw, proof: &[u8]) -> bool {
    verify_without(st, context, proof, None)
}

/// Проверка без одной группы условий. Только для опыта.
pub fn verify_without(st: &Statement, context: &Raw, proof: &[u8], without: Option<Group>) -> bool {
    voleith::verify(&PROFILE, &Circuit { st, without }, context, proof).is_ok()
}

/// Скрытые биты и байты доказательства по формуле библиотеки.
pub fn size(st: &Statement) -> (usize, usize) {
    let circuit = Circuit { st, without: None };
    let bits = voleith::Statement::witness_bits(&circuit);
    let shape = Shape::new(PROFILE, bits, LAYOUT.degree()).expect("форма");
    (bits, shape.proof_bytes())
}

/// Паника проверяющего — отказ, узел работает дальше.
pub fn guarded(check: impl FnOnce() -> bool) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).unwrap_or(false)
}
