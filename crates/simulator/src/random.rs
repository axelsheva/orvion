//! Генератор и порядок розыгрышей: docs/d4/a19-verification.md#random.
//! Правила операций и остановок: docs/d4/a19-verification.md#orv02.

use crate::model::{Fate, Operation, QuorumLoss, Role, RoleStop, StopAt};
use types::{Amount, Expiry, Height, Label, Number, OpId, Profile, Tick};

/// Конец отказов F профиля Y1: с этого такта ничего не теряется.
const FAULTS_END: u64 = 400;

/// SplitMix64 и число выданных ответов. Копия хранит всё состояние.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
    answers: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed,
            answers: 0,
        }
    }

    pub fn answer(&mut self) -> u64 {
        self.answers += 1;
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn answers(&self) -> u64 {
        self.answers
    }

    /// Следующие `N` ответов по порядку.
    fn take<const N: usize>(&mut self) -> [u64; N] {
        std::array::from_fn(|_| self.answer())
    }
}

/// Всё, что разыгрывают до первой отправки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draw {
    pub ops: [Operation; 3],
    /// В порядке розыгрыша. Из двух остановок на одном событии действует первая.
    pub stops: Vec<RoleStop>,
    pub quorum: Option<QuorumLoss>,
}

/// Порядок: три операции, число остановок, три остановки, кворум.
pub fn draw_run(random: &mut SplitMix64) -> Draw {
    let x1 = operation(1, None, random.take());
    let x2 = operation(2, Some(&x1), random.take());
    let x3 = operation(3, Some(&x2), random.take());
    let count = random.answer() % 4;
    // Разыгрывают все три и только потом отбрасывают лишние.
    let mut stops: Vec<_> = (0..3).map(|_| stop(random.take())).collect();
    stops.truncate(count as usize);
    Draw {
        ops: [x1, x2, x3],
        stops,
        quorum: quorum(random.take()),
    }
}

/// Судьба очередной отправки на такте `tick`.
pub fn draw_fate(random: &mut SplitMix64, tick: Tick) -> Fate {
    fate(random.take(), tick)
}

/// Операция X с номером `number`, `previous` — операция с номером на 1 меньше.
pub fn operation(number: u8, previous: Option<&Operation>, answers: [u64; 5]) -> Operation {
    let [side, amount, term, tick, key] = answers;
    let (from, to) = if side % 2 == 0 {
        (Role::A, Role::B)
    } else {
        (Role::B, Role::A)
    };
    let replay_key = match previous {
        Some(previous) if key % 5 == 0 && previous.from == from => previous.replay_key.clone(),
        _ => label(format!("K{number}")),
    };
    Operation {
        x: OpId(label(format!("X{number}"))),
        from,
        to,
        amount: m1(amount % 60 + 1),
        fee: m1(0),
        fee_base: m1(0),
        fee_limit: m1(0),
        expiry: Expiry::new(Height(small(term % 12 + 44))).expect("срок не меньше 44"),
        replay_key,
        tick: Tick(small(tick % 30)),
    }
}

pub fn stop(answers: [u64; 4]) -> RoleStop {
    let [role, event, point, duration] = answers;
    RoleStop {
        role: [Role::A, Role::B, Role::D][(role % 3) as usize],
        at: StopAt::Event(event % 12 + 1),
        point: (point % 5) as u8 + 1,
        duration: duration % 40 + 1,
    }
}

pub fn quorum(answers: [u64; 3]) -> Option<QuorumLoss> {
    let [lost, from, duration] = answers;
    (lost % 2 == 1).then(|| {
        let from = from % 100;
        QuorumLoss {
            from: Tick(small(from)),
            until: Tick(small(from + duration % 100 + 1)),
        }
    })
}

pub fn fate(answers: [u64; 4], tick: Tick) -> Fate {
    let [loss, delay, copy, copy_delay] = answers;
    Fate {
        lost: loss % 100 < 10 && tick.0.get() < FAULTS_END,
        delay: delay % 20 + 1,
        copy: (copy % 100 < 10).then_some(copy_delay % 20 + 1),
    }
}

// Значения ниже построены из остатков, поэтому всегда лежат в пределах.
fn small(value: u64) -> Number {
    Number::new(value).expect("остаток не больше MAX")
}

fn m1(units: u64) -> Amount {
    Amount::new(Profile::M1, units).expect("остаток не больше MAX")
}

fn label(text: String) -> Label {
    Label::new(&text).expect("буква и номер — метка")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(value: u64) -> Tick {
        Tick(Number::new(value).unwrap())
    }

    fn stopped(role: Role, event: u64, point: u8, duration: u64) -> RoleStop {
        RoleStop {
            role,
            at: StopAt::Event(event),
            point,
            duration,
        }
    }

    fn lost_between(from: u64, until: u64) -> Option<QuorumLoss> {
        Some(QuorumLoss {
            from: tick(from),
            until: tick(until),
        })
    }

    /// Стороны, сумма, срок и такт подачи.
    fn facts(op: &Operation) -> (Role, Role, u64, u64, u64) {
        (
            op.from,
            op.to,
            op.amount.units(),
            op.expiry.height().0.get(),
            op.tick.0.get(),
        )
    }

    /// AC-1. Числа из входа Z01: docs/d4/a19-verification-examples.md#inputs.
    #[test]
    fn seed_one_gives_the_answers_of_the_document() {
        let mut random = SplitMix64::new(1);
        let answers: [u64; 5] = std::array::from_fn(|_| random.answer());
        assert_eq!(
            answers,
            [
                10451216379200822465,
                13757245211066428519,
                17911839290282890590,
                8196980753821780235,
                8195237237126968761,
            ]
        );
    }

    /// AC-2: Z01 · б, первую отправку решает тридцать второй ответ.
    #[test]
    fn thirty_one_answers_go_before_the_first_send() {
        let mut random = SplitMix64::new(1);
        draw_run(&mut random);
        assert_eq!(random.answers(), 31);
        let mut same = SplitMix64::new(1);
        let answers: [u64; 35] = std::array::from_fn(|_| same.answer());
        let next: [u64; 4] = answers[31..].try_into().unwrap();
        assert_eq!(draw_fate(&mut random, tick(0)), fate(next, tick(0)));
    }

    /// AC-3: лишние остановки и потеря кворума берут ответы, даже когда не нужны.
    /// Очередь ответов: 15 на операции, 1 на число остановок, 12 на остановки, 3 на кворум.
    #[test]
    fn unused_answers_are_still_taken() {
        let mut counts = [false; 4];
        let mut quorums = [false; 2];
        for seed in 1..=100 {
            let mut random = SplitMix64::new(seed);
            let draw = draw_run(&mut random);
            assert_eq!(random.answers(), 31, "seed {seed}");

            let mut same = SplitMix64::new(seed);
            let answers: [u64; 31] = std::array::from_fn(|_| same.answer());
            let fours = answers[16..28].as_chunks::<4>().0;
            let three: Vec<_> = fours.iter().map(|&four| stop(four)).collect();
            let count = (answers[15] % 4) as usize;
            assert_eq!(draw.stops, three[..count], "seed {seed}");
            assert_eq!(draw.quorum, quorum(answers[28..].try_into().unwrap()));
            assert_eq!(random, same);
            counts[count] = true;
            quorums[usize::from(draw.quorum.is_some())] = true;
        }
        assert_eq!((counts, quorums), ([true; 4], [true; 2]));
    }

    /// AC-3: отправка берёт 4 ответа при любой судьбе.
    #[test]
    fn every_send_takes_four_answers() {
        let mut random = SplitMix64::new(1);
        let mut seen = [false; 4];
        for send in 0..200 {
            let fate = draw_fate(&mut random, tick(send));
            assert_eq!(random.answers(), (send + 1) * 4);
            seen[usize::from(fate.lost) * 2 + usize::from(fate.copy.is_some())] = true;
        }
        assert_eq!(seen, [true; 4]);
    }

    /// AC-4: Z01 · а.
    #[test]
    fn the_first_operation_of_seed_one() {
        let draw = draw_run(&mut SplitMix64::new(1));
        let x1 = &draw.ops[0];
        assert_eq!(facts(x1), (Role::B, Role::A, 20, 50, 5));
        assert_eq!(x1.x.0.as_str(), "X1");
        assert_eq!(x1.replay_key.as_str(), "K1");
        assert_eq!(x1.amount.profile(), Profile::M1);
        for op in &draw.ops {
            for fee in [op.fee, op.fee_base, op.fee_limit] {
                assert_eq!(fee.units(), 0);
            }
        }
        let names: Vec<_> = draw.ops.iter().map(|op| op.x.0.as_str()).collect();
        assert_eq!(names, ["X1", "X2", "X3"]);
        // X2 и X3 посчитаны по алгоритму и таблице документа: ответы 6–10 и 11–15.
        let [_, x2, x3] = &draw.ops;
        assert_eq!(facts(x2), (Role::A, Role::B, 46, 53, 0));
        assert_eq!(x2.replay_key.as_str(), "K2");
        assert_eq!(facts(x3), (Role::B, Role::A, 11, 52, 22));
        assert_eq!(x3.replay_key.as_str(), "K3");
    }

    /// AC-4, R-4 и R-6: `replay_key` по пятому числу. Последний случай — Z15 · з.
    #[test]
    fn replay_key_follows_the_fifth_number() {
        const A: u64 = 0;
        const B: u64 = 1;
        let op = |number, previous: Option<&Operation>, side, fifth| {
            operation(number, previous, [side, 0, 0, 0, fifth])
        };
        let key = |op: &Operation| op.replay_key.as_str().to_owned();

        let x1 = op(1, None, A, 0);
        assert_eq!(key(&x1), "K1");
        let reused = op(2, Some(&x1), A, 0);
        assert_eq!(key(&reused), "K1");
        assert_eq!(key(&op(3, Some(&reused), A, 5)), "K1");

        let own = op(2, Some(&x1), A, 1);
        assert_eq!(key(&own), "K2");
        assert_eq!(key(&op(3, Some(&own), A, 0)), "K2");
        assert_eq!(key(&op(3, Some(&own), A, 4)), "K3");

        // X1 от A, X2 от B, X3 от A.
        let x2 = op(2, Some(&x1), B, 1);
        assert_eq!(key(&op(3, Some(&x2), A, 0)), "K3");
    }

    /// Крайние остатки таблицы операций и правил остановок: #orv02.
    #[test]
    fn answers_become_values_at_the_borders_of_the_rules() {
        let low = operation(1, None, [0, 0, 0, 0, 0]);
        assert_eq!(facts(&low), (Role::A, Role::B, 1, 44, 0));
        let high = operation(1, None, [1, 59, 11, 29, 0]);
        assert_eq!(facts(&high), (Role::B, Role::A, 60, 55, 29));
        assert_eq!(facts(&operation(1, None, [2, 60, 12, 30, 0])), facts(&low));

        assert_eq!(stop([0, 0, 0, 0]), stopped(Role::A, 1, 1, 1));
        assert_eq!(stop([1, 11, 4, 39]), stopped(Role::B, 12, 5, 40));
        assert_eq!(stop([2, 12, 5, 40]), stopped(Role::D, 1, 1, 1));

        assert_eq!(quorum([0, 7, 7]), None);
        assert_eq!(quorum([2, 7, 7]), None);
        assert_eq!(quorum([1, 0, 0]), lost_between(0, 1));
        assert_eq!(quorum([3, 99, 99]), lost_between(99, 199));
        assert_eq!(quorum([1, 100, 100]), lost_between(0, 1));
    }

    /// AC-5: Z01 · в, г и д. Задержка потерянной первой копии всё равно разыграна.
    #[test]
    fn fate_follows_the_y1_rules() {
        let c = fate([209, 39, 110, 24], tick(30));
        assert_eq!((c.lost, c.copy), (true, None));

        let d = fate([209, 39, 110, 24], tick(400));
        assert_eq!((d.lost, d.delay, d.copy), (false, 20, None));
        // Тактом раньше потеря ещё есть.
        assert!(fate([209, 39, 110, 24], tick(399)).lost);

        let e = fate([5, 7, 3, 11], tick(30));
        assert_eq!((e.lost, e.copy.map(|delay| 30 + delay)), (true, Some(42)));
    }

    /// AC-5: потеря и вторая копия при остатке меньше 10, задержка — остаток от 20 плюс 1.
    #[test]
    fn y1_borders_of_loss_copy_and_copy_delay() {
        let y1 = |answers| fate(answers, tick(0));
        assert!(y1([9, 0, 99, 0]).lost);
        assert!(!y1([10, 0, 99, 0]).lost);
        assert_eq!(y1([99, 0, 9, 0]).copy, Some(1));
        assert_eq!(y1([99, 0, 10, 0]).copy, None);
        assert_eq!(y1([99, 0, 0, 19]).copy, Some(20));
        assert_eq!(y1([99, 0, 0, 20]).copy, Some(1));
    }

    /// AC-6.
    #[test]
    fn stops_and_quorum_of_seed_one() {
        let draw = draw_run(&mut SplitMix64::new(1));
        assert_eq!(
            draw.stops,
            [
                stopped(Role::A, 6, 5, 33),
                stopped(Role::B, 1, 1, 37),
                stopped(Role::A, 8, 5, 12),
            ]
        );
        assert_eq!(draw.quorum, lost_between(54, 91));
    }
}
