//! Ключ сообщения и судьба по решениям: docs/d4/a19-verification.md#message-key.

use std::collections::BTreeMap;

use crate::model::{Fate, MessageKey, Party};
use crate::random::{SplitMix64, draw_fate, draw_run};
use types::{Label, OpId, Tick};

/// Сообщение без решения в повторе: один такт, без второй копии.
pub const DEFAULT: Fate = Fate {
    lost: false,
    delay: 1,
    copy: None,
};

/// Режим прогона задаёт вызывающий: seed во входе режим не выбирает.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Draw,
    /// Розыгрыш профилей И1 и И2: из четырёх ответов действует только задержка.
    /// К набору Y1 не относится: docs/d4/a19-verification.md#measure.
    Calm,
    Replay,
}

/// Розыгрыш без числового seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSeed;

/// Решения входа и судьбы отправок прогона. Копия — часть границы ведущего.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fates {
    /// Только в розыгрыше.
    random: Option<SplitMix64>,
    calm: bool,
    given: BTreeMap<MessageKey, Fate>,
    /// Отсюда же берут следующий номер: отдельного счётчика нет.
    recorded: BTreeMap<MessageKey, Fate>,
}

impl Fates {
    pub fn new(
        mode: Mode,
        seed: Option<u64>,
        decisions: &[(MessageKey, Fate)],
    ) -> Result<Self, NoSeed> {
        let random = match mode {
            Mode::Draw | Mode::Calm => {
                let mut random = SplitMix64::new(seed.ok_or(NoSeed)?);
                // Операции, остановки и кворум берут 31 ответ до первой отправки (#random).
                draw_run(&mut random);
                Some(random)
            }
            Mode::Replay => None,
        };
        Ok(Self {
            random,
            calm: mode == Mode::Calm,
            given: decisions.iter().cloned().collect(),
            recorded: BTreeMap::new(),
        })
    }

    /// Одна отправка, в том числе потерянная и в закрытый канал: вызывают до действия канала.
    /// Для второй копии и для намеренной подачи не вызывают.
    pub fn send(
        &mut self,
        kind: Label,
        from: Party,
        to: Party,
        x: OpId,
        tick: Tick,
    ) -> (MessageKey, Fate) {
        let key = self.next_key(kind, from, to, x);
        // Четыре ответа уходят и тогда, когда действует решение: docs/d4/a19-verification.md#random.
        let mut drawn = self.random.as_mut().map(|random| draw_fate(random, tick));
        if self.calm {
            drawn = drawn.map(|fate| Fate {
                delay: fate.delay,
                ..DEFAULT
            });
        }
        let fate = self.given.get(&key).copied().or(drawn).unwrap_or(DEFAULT);
        self.recorded.insert(key.clone(), fate);
        (key, fate)
    }

    /// Ключ, который получит следующая такая отправка. Сам вызов ничего не берёт.
    pub fn next_key(&self, kind: Label, from: Party, to: Party, x: OpId) -> MessageKey {
        let mut key = MessageKey {
            kind,
            from,
            to,
            x,
            number: 0,
        };
        let top = MessageKey {
            number: u64::MAX,
            ..key.clone()
        };
        let last = self.recorded.range(&key..=&top).next_back();
        key.number = last.map_or(1, |(last, _)| last.number + 1);
        key
    }

    /// Судьба каждой отправки прогона.
    pub fn recorded(&self) -> &BTreeMap<MessageKey, Fate> {
        &self.recorded
    }

    /// Ключи решений входа, которые прогон не использовал, по порядку ключей.
    pub fn unused(&self) -> impl Iterator<Item = &MessageKey> {
        self.given
            .keys()
            .filter(|key| !self.recorded.contains_key(key))
    }

    /// Сколько ответов выдал генератор. В повторе его нет.
    pub fn answers(&self) -> u64 {
        self.random.as_ref().map_or(0, SplitMix64::answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Queue;
    use crate::random::fate;
    use types::Number;

    fn tick(value: u64) -> Tick {
        Tick(Number::new(value).unwrap())
    }

    fn label(text: &str) -> Label {
        Label::new(text).unwrap()
    }

    fn key(kind: &str, from: Party, to: Party, x: &str, number: u64) -> MessageKey {
        MessageKey {
            kind: label(kind),
            from,
            to,
            x: OpId(label(x)),
            number,
        }
    }

    fn decided(lost: bool, delay: u64, copy: Option<u64>) -> Fate {
        Fate { lost, delay, copy }
    }

    fn send(fates: &mut Fates, kind: &str, from: Party, to: Party, x: &str) -> (MessageKey, Fate) {
        fates.send(label(kind), from, to, OpId(label(x)), tick(30))
    }

    fn prepared(fates: &mut Fates, x: &str) -> (MessageKey, Fate) {
        send(fates, "PREPARED", Party::B, Party::D, x)
    }

    fn replay(decisions: &[(MessageKey, Fate)]) -> Fates {
        Fates::new(Mode::Replay, Some(1), decisions).unwrap()
    }

    fn draw(decisions: &[(MessageKey, Fate)]) -> Fates {
        Fates::new(Mode::Draw, Some(1), decisions).unwrap()
    }

    /// Судьбы по порядку розыгрыша seed 1: до первой отправки уходит 31 ответ (#random).
    fn drawn<const N: usize>() -> [Fate; N] {
        let mut random = SplitMix64::new(1);
        for _ in 0..31 {
            random.answer();
        }
        std::array::from_fn(|_| fate(std::array::from_fn(|_| random.answer()), tick(30)))
    }

    /// AC-1: пример документа `PREPARED:B:D:X1:2`.
    #[test]
    fn the_second_send_of_the_same_message_is_number_two() {
        let mut fates = replay(&[]);
        assert_eq!(
            prepared(&mut fates, "X1").0,
            key("PREPARED", Party::B, Party::D, "X1", 1)
        );
        assert_eq!(
            prepared(&mut fates, "X1").0,
            key("PREPARED", Party::B, Party::D, "X1", 2)
        );
    }

    /// AC-2, розыгрыш: четыре ответа на отправку и с явным решением, действует решение.
    #[test]
    fn draw_takes_four_answers_and_the_decision_wins() {
        let [first, second, third] = drawn();
        let explicit = decided(true, 17, Some(19));
        assert_ne!(second, explicit);
        let second_key = key("PREPARED", Party::B, Party::D, "X1", 2);
        let mut fates = draw(&[(second_key.clone(), explicit)]);
        assert_eq!(fates.answers(), 31);

        assert_eq!(prepared(&mut fates, "X1").1, first);
        assert_eq!(fates.answers(), 31 + 4);
        assert_eq!(prepared(&mut fates, "X1").1, explicit);
        assert_eq!(fates.answers(), 31 + 8);
        assert_eq!(prepared(&mut fates, "X1").1, third);
        assert_eq!(fates.answers(), 31 + 12);
        assert_eq!(fates.recorded()[&second_key], explicit);
    }

    /// R-3: 31 ответ уходит до первой отправки и тогда, когда решений во входе нет.
    #[test]
    fn draw_without_decisions_starts_at_answer_32() {
        let [first] = drawn();
        let mut fates = draw(&[]);
        assert_eq!(fates.answers(), 31);
        assert_eq!(prepared(&mut fates, "X1").1, first);
    }

    /// R-3: такт отправки идёт в розыгрыш, с такта 400 потерь нет (#y1).
    /// Первая отправка seed 3 посчитана по #random: потеря, задержка 18, копии нет.
    #[test]
    fn draw_loses_nothing_from_tick_400() {
        let first_at = |at| {
            let mut fates = Fates::new(Mode::Draw, Some(3), &[]).unwrap();
            let x = OpId(label("X1"));
            fates
                .send(label("PREPARED"), Party::B, Party::D, x, tick(at))
                .1
        };
        assert_eq!(first_at(30), decided(true, 18, None));
        assert_eq!(first_at(400), decided(false, 18, None));
    }

    /// Тот же seed 3: потери нет, задержка та же, ответов взято столько же.
    #[test]
    fn a_calm_draw_keeps_only_the_delay() {
        let sent = |mode| {
            let mut fates = Fates::new(mode, Some(3), &[]).unwrap();
            let sent: Vec<_> = (0..200).map(|_| prepared(&mut fates, "X1").1).collect();
            (sent, fates.answers())
        };
        let ((drawn, answers), (calm, same)) = (sent(Mode::Draw), sent(Mode::Calm));
        assert_eq!(answers, same);
        assert!(drawn.iter().any(|fate| fate.lost));
        assert!(drawn.iter().any(|fate| fate.copy.is_some()));
        let kept: Vec<_> = drawn
            .iter()
            .map(|fate| decided(false, fate.delay, None))
            .collect();
        assert_eq!(calm, kept);
    }

    /// AC-2, повтор: записанные судьбы розыгрыша без генератора, при числовом seed.
    #[test]
    fn replay_of_the_record_gives_the_same_fates_without_the_generator() {
        let mut first = draw(&[]);
        let sent: Vec<_> = (0..20).map(|_| prepared(&mut first, "X1")).collect();
        let mut again = replay(&sent);
        let repeated: Vec<_> = (0..20).map(|_| prepared(&mut again, "X1")).collect();
        assert_eq!(repeated, sent);
        assert_eq!(again.answers(), 0);
        assert_eq!(again.recorded(), first.recorded());
    }

    /// R-3: розыгрыш без числового seed отклоняют, повтору seed не нужен.
    #[test]
    fn draw_without_a_seed_is_refused() {
        assert_eq!(Fates::new(Mode::Draw, None, &[]), Err(NoSeed));
        assert!(Fates::new(Mode::Replay, None, &[]).is_ok());
    }

    /// AC-3 и AC-9: в повторе без решений у каждой отправки записано «один такт, без копии».
    #[test]
    fn a_message_without_a_decision_takes_one_tick() {
        let mut fates = replay(&[]);
        let default = decided(false, 1, None);
        assert_eq!(prepared(&mut fates, "X1").1, default);
        assert_eq!(prepared(&mut fates, "X1").1, default);
        assert_eq!(prepared(&mut fates, "X2").1, default);
        let recorded: Vec<_> = fates.recorded().clone().into_iter().collect();
        assert_eq!(
            recorded,
            [
                (key("PREPARED", Party::B, Party::D, "X1", 1), default),
                (key("PREPARED", Party::B, Party::D, "X1", 2), default),
                (key("PREPARED", Party::B, Party::D, "X2", 1), default),
            ]
        );
        assert_eq!(fates.answers(), 0);
    }

    /// AC-4: без X1, которая слала раньше, судьбы X2 прежние.
    #[test]
    fn removing_an_operation_keeps_the_fates_of_the_other() {
        let mut full = draw(&[]);
        prepared(&mut full, "X1");
        let kept = [prepared(&mut full, "X2"), prepared(&mut full, "X2")];
        let decisions: Vec<_> = full.recorded().clone().into_iter().collect();
        let mut shrunk = replay(&decisions);
        let again = [prepared(&mut shrunk, "X2"), prepared(&mut shrunk, "X2")];
        assert_eq!(again, kept);
    }

    /// AC-5: первая копия потеряна, вторая доходит, и номера она не берёт.
    #[test]
    fn a_lost_first_copy_and_an_arriving_second_one() {
        let explicit = decided(true, 7, Some(12));
        let first = key("PREPARED", Party::B, Party::D, "X1", 1);
        let mut fates = replay(&[(first, explicit)]);
        let (sent, fate) = prepared(&mut fates, "X1");
        assert_eq!(fate, explicit);
        let after = |delay| tick(30 + delay);
        let mut queue = Queue::start(vec![]);
        queue
            .send(
                sent.clone(),
                (!fate.lost).then(|| after(fate.delay)),
                fate.copy.map(after),
                false,
            )
            .unwrap();
        assert_eq!(queue.pop(), Some((tick(42), 2, sent)));
        assert_eq!(queue.pop(), None);
        assert_eq!(prepared(&mut fates, "X1").0.number, 2);
    }

    /// AC-6: каждая из четырёх частей ведёт свой счёт, после потери и копии идёт номер 2.
    #[test]
    fn each_of_the_four_parts_has_its_own_numbers() {
        let variants = [
            ("PREPARED", Party::B, Party::D, "X1"),
            ("REFUSED", Party::B, Party::D, "X1"),
            ("PREPARED", Party::A, Party::D, "X1"),
            ("PREPARED", Party::B, Party::K, "X1"),
            ("PREPARED", Party::B, Party::D, "X2"),
        ];
        for lost in [false, true] {
            // Первая отправка каждого вида потеряна или дошла с копией.
            let decisions: Vec<_> = variants
                .iter()
                .map(|&(kind, from, to, x)| {
                    let copy = (!lost).then_some(3);
                    (key(kind, from, to, x, 1), decided(lost, 2, copy))
                })
                .collect();
            let mut fates = replay(&decisions);
            for number in [1, 2] {
                for (kind, from, to, x) in variants {
                    let sent = send(&mut fates, kind, from, to, x).0;
                    assert_eq!(sent, key(kind, from, to, x, number), "lost {lost}");
                }
            }
        }
    }

    /// AC-7: перечислено только то решение, ключ которого не использован.
    #[test]
    fn unused_decisions_are_listed() {
        let used = key("PREPARED", Party::B, Party::D, "X1", 1);
        let unused = key("PREPARED", Party::B, Party::D, "X1", 2);
        let fate = decided(false, 2, None);
        for mut fates in [
            replay(&[(used.clone(), fate), (unused.clone(), fate)]),
            draw(&[(used.clone(), fate), (unused.clone(), fate)]),
        ] {
            prepared(&mut fates, "X1");
            assert_eq!(fates.unused().collect::<Vec<_>>(), [&unused]);
        }
    }

    /// AC-8: копия продолжает номера, решения и генератор с того же места.
    #[test]
    fn a_copy_goes_on_from_the_same_place() {
        let second = key("PREPARED", Party::B, Party::D, "X1", 3);
        let mut fates = draw(&[(second, decided(true, 5, None))]);
        prepared(&mut fates, "X1");
        let mut copy = fates.clone();
        let next = [prepared(&mut fates, "X1"), prepared(&mut fates, "X1")];
        assert_eq!(next[0].0.number, 2);
        let repeated = [prepared(&mut copy, "X1"), prepared(&mut copy, "X1")];
        assert_eq!(repeated, next);
        assert_eq!(copy, fates);
    }
}
