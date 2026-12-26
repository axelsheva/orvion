//! Логические часы и очередь событий: docs/d4/a19-verification.md#clock.

use std::collections::BTreeMap;

use types::{Number, Tick};

/// Вид начального события. Порядок вариантов — порядок номеров при старте.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Start {
    Operation,
    Request,
    Height,
    /// Начало и конец потери кворума: внутри строки сначала начало.
    Quorum,
    Inject,
}

/// Место события внутри шага. `x` — место X среди затронутых, его считает вызывающий:
/// для сообщений и проверок — по первой записи у роли, для повторов — по операциям входа.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Ответ отправителю и любое другое сообщение к D или K.
    Reply(usize),
    A(usize),
    B(usize),
    /// Внутренняя проверка.
    Check(usize),
    /// Возврат остановленной роли.
    Return,
    /// Следующая высота.
    Height,
    Retry(usize),
}

impl Slot {
    /// То же место у X с номером `x`.
    pub fn of(self, x: usize) -> Self {
        match self {
            Self::Reply(_) => Self::Reply(x),
            Self::A(_) => Self::A(x),
            Self::B(_) => Self::B(x),
            Self::Check(_) => Self::Check(x),
            Self::Retry(_) => Self::Retry(x),
            Self::Return | Self::Height => self,
        }
    }
}

/// События шага в порядке постановки. Сообщения идут по X, остальное — по видам.
pub fn in_step_order<T>(mut events: Vec<(Slot, T)>) -> Vec<T> {
    events.sort_by_key(|&(slot, _)| match slot {
        Slot::Reply(x) => (0, x, 0),
        Slot::A(x) => (0, x, 1),
        Slot::B(x) => (0, x, 2),
        Slot::Check(x) => (1, x, 0),
        Slot::Return => (2, 0, 0),
        Slot::Height => (3, 0, 0),
        Slot::Retry(x) => (4, x, 0),
    });
    events.into_iter().map(|(_, event)| event).collect()
}

/// Постановка на такт, который часы уже прошли.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Past;

/// Очередь событий с часами. Клон — снимок для ведущего.
#[derive(Clone, Debug)]
pub struct Queue<E> {
    now: Tick,
    /// Последний выданный номер постановки.
    issued: u64,
    events: BTreeMap<(Tick, u64), E>,
}

impl<E> Queue<E> {
    /// Очередь на такте 0 с начальными событиями. Строки одного вида дают в порядке сценария.
    pub fn start(mut events: Vec<(Start, Tick, E)>) -> Self {
        // Сортировка устойчивая: внутри вида остаётся порядок строк.
        events.sort_by_key(|&(kind, ..)| kind);
        Self {
            now: Tick(Number::new(0).expect("0 — номер")),
            issued: events.len() as u64,
            events: (1..)
                .zip(events)
                .map(|(number, (_, at, event))| ((at, number), event))
                .collect(),
        }
    }

    pub fn now(&self) -> Tick {
        self.now
    }

    /// Ставит событие и возвращает его номер постановки.
    pub fn push(&mut self, at: Tick, event: E) -> Result<u64, Past> {
        if at < self.now {
            return Err(Past);
        }
        let number = self.skip();
        self.events.insert((at, number), event);
        Ok(number)
    }

    /// Занимает номер без постановки: потерянное сообщение.
    pub fn skip(&mut self) -> u64 {
        self.issued += 1;
        self.issued
    }

    /// Отправка по решённой судьбе: такт прихода первой и второй копии, `None` — копия не придёт.
    /// Закрытый канал теряет первую и отменяет вторую: номер у отправки один.
    pub fn send(
        &mut self,
        event: E,
        first: Option<Tick>,
        second: Option<Tick>,
        closed: bool,
    ) -> Result<(), Past>
    where
        E: Clone,
    {
        // Заранее: отказ не должен оставить половину отправки.
        if first.into_iter().chain(second).any(|at| at < self.now) {
            return Err(Past);
        }
        match first {
            Some(at) if !closed => {
                self.push(at, event.clone())?;
            }
            _ => {
                self.skip();
            }
        }
        if let Some(at) = second.filter(|_| !closed) {
            self.push(at, event)?;
        }
        Ok(())
    }

    /// Удаляет события, для которых `keep` ложно. Номера остальных прежние.
    pub fn retain(&mut self, keep: impl Fn(&E) -> bool) {
        self.events.retain(|_, event| keep(event));
    }

    /// События в порядке выхода, часы стоят.
    pub fn events(&self) -> impl Iterator<Item = (Tick, &E)> {
        self.events.iter().map(|(&(at, _), event)| (at, event))
    }

    /// Сколько событий ждут.
    pub fn waiting(&self) -> usize {
        self.events.len()
    }

    /// Следующее событие: такт, номер, содержание. Часы встают на его такт.
    pub fn pop(&mut self) -> Option<(Tick, u64, E)> {
        let ((at, number), event) = self.events.pop_first()?;
        self.now = at;
        Some((at, number, event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(value: u64) -> Tick {
        Tick(Number::new(value).unwrap())
    }

    fn drain<E>(queue: &mut Queue<E>) -> Vec<(u64, E)> {
        std::iter::from_fn(|| queue.pop().map(|(_, number, event)| (number, event))).collect()
    }

    /// Очередь Z02: такт 9 номер 14, такт 7 номер 21, такт 7 номер 12, такт 8 номер 3.
    fn z02() -> Queue<&'static str> {
        let mut queue = Queue::start(Vec::new());
        for (number, at) in [(3, 8), (12, 7), (14, 9), (21, 7)] {
            while queue.issued + 1 < number {
                queue.skip();
            }
            assert_eq!(queue.push(tick(at), ""), Ok(number));
        }
        queue
    }

    /// AC-1, Z02 · а.
    #[test]
    fn smaller_tick_leaves_first_then_smaller_number() {
        let numbers: Vec<u64> = drain(&mut z02()).into_iter().map(|(n, _)| n).collect();
        assert_eq!(numbers, [12, 21, 3, 14]);
    }

    /// AC-1, Z02 · б.
    #[test]
    fn check_put_on_the_same_tick_waits_for_smaller_number() {
        let mut queue = z02();
        assert_eq!(queue.pop(), Some((tick(7), 12, "")));
        assert_eq!(queue.push(tick(7), "check"), Ok(22));
        assert_eq!(queue.pop(), Some((tick(7), 21, "")));
        assert_eq!(queue.pop(), Some((tick(7), 22, "check")));
    }

    /// AC-2: виды в порядке A19, две строки одного вида — в порядке сценария.
    #[test]
    fn start_numbers_go_by_kind_then_by_scenario_row() {
        let rows = [
            (Start::Inject, "inject"),
            (Start::Operation, "op X2"),
            (Start::Quorum, "quorum from"),
            (Start::Request, "request 1"),
            (Start::Height, "height"),
            (Start::Operation, "op X1"),
            (Start::Quorum, "quorum to"),
            (Start::Request, "request 2"),
        ];
        let events = rows.map(|(kind, name)| (kind, tick(5), name)).to_vec();

        let out = drain(&mut Queue::start(events));

        let expected = [
            (1, "op X2"),
            (2, "op X1"),
            (3, "request 1"),
            (4, "request 2"),
            (5, "height"),
            (6, "quorum from"),
            (7, "quorum to"),
            (8, "inject"),
        ];
        assert_eq!(out, expected);
    }

    /// AC-3, Z02 · г.
    #[test]
    fn binding_messages_go_to_k_a_b() {
        let events = vec![(Slot::B(0), "B"), (Slot::Reply(0), "K"), (Slot::A(0), "A")];
        assert_eq!(in_step_order(events), ["K", "A", "B"]);
    }

    /// AC-3: все виды шага и два X.
    #[test]
    fn step_sends_by_x_then_check_return_height_retries() {
        let events = vec![
            (Slot::Retry(1), "retry X2"),
            (Slot::Height, "height"),
            (Slot::B(1), "B X2"),
            (Slot::Check(1), "check X2"),
            (Slot::A(0), "A X1"),
            (Slot::Return, "return"),
            (Slot::Reply(1), "reply X2"),
            (Slot::Retry(0), "retry X1"),
            (Slot::B(0), "B X1"),
            (Slot::Check(0), "check X1"),
            (Slot::A(1), "A X2"),
            (Slot::Reply(0), "reply X1"),
        ];

        let expected = [
            "reply X1", "A X1", "B X1", "reply X2", "A X2", "B X2", "check X1", "check X2",
            "return", "height", "retry X1", "retry X2",
        ];
        assert_eq!(in_step_order(events), expected);
    }

    /// AC-4, Z02 · д.
    #[test]
    fn lost_first_copy_and_second_copy_take_two_numbers() {
        let mut queue = Queue::start(Vec::new());
        queue.send("m", None, Some(tick(4)), false).unwrap();
        assert_eq!(queue.issued, 2);
        assert_eq!(drain(&mut queue), [(2, "m")]);
    }

    /// AC-4: без второй копии отправка берёт один номер, дошла она или потеряна.
    #[test]
    fn send_without_second_copy_takes_one_number() {
        for first in [Some(tick(4)), None] {
            let mut queue = Queue::start(Vec::new());
            queue.send("m", first, None, false).unwrap();
            assert_eq!(queue.issued, 1);
        }
    }

    /// AC-4: один и тот же розыгрыш со второй копией при открытом и закрытом канале.
    #[test]
    fn closed_channel_takes_exactly_one_number() {
        let mut open = Queue::start(Vec::new());
        open.send("m", Some(tick(6)), Some(tick(4)), false).unwrap();
        assert_eq!(drain(&mut open), [(2, "m"), (1, "m")]);

        let mut closed = Queue::start(Vec::new());
        closed
            .send("m", Some(tick(6)), Some(tick(4)), true)
            .unwrap();
        assert_eq!(closed.issued, 1);
        assert_eq!(closed.pop(), None);
    }

    /// AC-6: часы равны такту вышедшего события, прошедший такт отвергнут без расхода номера.
    #[test]
    fn past_tick_is_rejected_and_clock_follows_events() {
        let mut queue = Queue::start(vec![(Start::Height, tick(10), "height")]);
        assert_eq!(queue.now(), tick(0));
        queue.pop();
        assert_eq!(queue.now(), tick(10));

        assert_eq!(queue.push(tick(9), "late"), Err(Past));
        assert_eq!(
            queue.send("late", Some(tick(12)), Some(tick(9)), false),
            Err(Past)
        );
        assert_eq!(queue.issued, 1);
        assert_eq!(queue.pop(), None);
        assert_eq!(queue.now(), tick(10));
    }
}
