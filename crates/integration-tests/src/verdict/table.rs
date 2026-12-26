//! Список «клетка → прогон» для десяти таблиц docs/d3/a10-ledger.md, которые входят в P0:
//! docs/d4/a19-verification.md#p0-tables. Клетку выводит из шага [`Derive`], а не подпись в списке.
//! Клетки «Остановка» и недостижимые наборы — в [`super::cells`].

use std::cmp::Ordering;
use std::collections::BTreeMap;

use ledger::message::{ToDecider, ToParticipant};
use ledger::participant;
use ledger::record::{Denial, Posting, Verdict as Said};
use simulator::sender::{Input as Heard, Output, Sender, State as K};
use types::{Action, Answer, Height, MAX, Request};

use super::cells::{self, Books, CELLS, SETS, last, read, rows, walk};
use super::*;
use crate::observer::saved;

const A10: &str = include_str!("../../../../docs/d3/a10-ledger.md");
const A19: &str = include_str!("../../../../docs/d4/a19-verification.md");

/// Что исполнил шаг: таблица, строка, столбец, содержание и итог шага. «-» — нечего назвать.
type Cell = [String; 5];

/// Записи одного шага, если они есть.
fn new_record<'a>(before: &[Record], after: &'a [Record]) -> Option<&'a Content> {
    after.get(before.len()).map(|record| &record.content)
}

fn written(content: &Content) -> String {
    let more = match content {
        Content::Result { basis, .. } => match basis {
            Basis::Complete => "набор полон".into(),
            Basis::Refusal(who) => format!("отказ {}", who.as_str()),
            Basis::Deadline => "срок".into(),
        },
        Content::Refuse { reason, .. } => reason.code().into(),
        Content::Deny { denial, .. } => match denial {
            Denial::Expired => "EXPIRED".into(),
            Denial::FeeLimit => "FEE_LIMIT".into(),
        },
        Content::Apply { posting, .. } => posting.outcome().code().into(),
        _ => return content.kind().code().into(),
    };
    format!("{} {more}", content.kind().code())
}

/// Запись и отправки шага по этой X, у остановки — слово «остановка».
fn effect(step: &Step, x: &OpId, record: Option<&Content>) -> String {
    if step.halt.is_some() {
        return "остановка".into();
    }
    let sent = step.sent.iter().filter(|sent| sent.key.x == *x);
    let sent = sent.map(|sent| format!("{}→{}", sent.message.kind(), sent.key.to.code()));
    let all: Vec<_> = record.map(written).into_iter().chain(sent).collect();
    match all.is_empty() {
        true => "-".into(),
        false => all.join(", "),
    }
}

/// Привязка X, которую записала роль.
fn bound_by<'a>(records: &'a [Record], x: &OpId) -> Option<&'a Binding> {
    records.iter().find_map(|record| match &record.content {
        Content::Bind { binding, .. }
        | Content::Prepare { binding, .. }
        | Content::Refuse { binding, .. }
            if binding.op_id == *x =>
        {
            Some(binding)
        }
        _ => None,
    })
}

/// Подготовленные и не закрытые у роли операции.
fn ready(records: &[Record]) -> impl Iterator<Item = &Binding> {
    records.iter().filter_map(|record| match &record.content {
        Content::Prepare { binding, .. } if last_state(records, &binding.op_id) == "READY" => {
            Some(binding)
        }
        _ => None,
    })
}

fn in_time(h: Height, t: Height) -> &'static str {
    match h.cmp(&t) {
        Ordering::Less => "h < T",
        Ordering::Equal => "h = T",
        Ordering::Greater => "h > T",
    }
}

fn height(d: &[Record], start: Height) -> Height {
    let mut heights = d.iter().rev().filter_map(|record| match record.content {
        Content::Height { new, .. } => Some(new),
        _ => None,
    });
    heights.next().unwrap_or(start)
}

/// Клетка отправителя: состояние до шага, что он услышал, и новое состояние.
/// `None` — такой строки или такого столбца в таблице нет.
fn sender_cell(k: &mut Sender, heard: Heard, source: &str, t: Height) -> (Option<Cell>, Output) {
    let named = |state: &K| match state {
        K::Saved => Some("X сохранена"),
        K::Accepted => Some("X принята"),
        K::Known { .. } => Some("Итог известен"),
        K::Done(_) => Some("Завершено"),
        K::Closed => None,
    };
    let row = match &heard {
        Heard::Timeout => Some(("Нет ответа или местное время вышло", "-".into())),
        Heard::Decider { answer, height, .. } => {
            let row = match answer {
                Answer::Accepted => "Ответ «X принята»",
                Answer::StaleMap => "STALE_MAP",
                Answer::IdempotencyConflict => "IDEMPOTENCY_CONFLICT",
                Answer::FormRefusal | Answer::AuthorizationRefusal => "Отказ формы или разрешения",
                Answer::NotBound if *height <= t => "«X не привязана», высота ответа не больше T",
                Answer::NotBound => "«X не привязана», высота ответа больше T",
                Answer::FeeLimit => "FEE_LIMIT",
                Answer::Expired => "EXPIRED",
                Answer::Pending => "PENDING",
                Answer::Final(_) => "COMMIT или ABORT с доказательством",
                other => panic!("D так не отвечает: {other:?}"),
            };
            let what = match answer {
                Answer::FormRefusal => "форма",
                Answer::AuthorizationRefusal => "разрешение",
                Answer::Final(outcome) => outcome.code(),
                _ => "-",
            };
            Some((row, what.into()))
        }
        // Когда итог известен, строку исполняет последний ожидаемый ответ. В остальных состояниях — любой ответ
        // «применён» от стороны, которую K спросила бы.
        Heard::Side { side, applied } => applied.and_then(|outcome| {
            let whole = match k.state() {
                K::Known {
                    outcome: known,
                    waiting,
                } => *known == outcome && waiting[..] == [side.clone()],
                _ => outcome == Outcome::Commit || side.as_str() == source,
            };
            let row = "X применена: COMMIT — у A и у B, ABORT — у A";
            whole.then(|| (row, format!("{} у {}", outcome.code(), side.as_str())))
        }),
    };
    let column = named(k.state());
    let output = k.step(heard);
    let sent = match &output {
        // Ключ отличает повтор R от нового запроса и прежний S от нового.
        Output::Request(request) => {
            let kind = match request.action() {
                Action::Submit(_) => "REQUEST",
                Action::Status { .. } => "STATUS",
            };
            format!("{kind} {}→D, ", request.key().request_id.as_str())
        }
        Output::Ask(sides) => {
            let ask = |side: &Label| format!("ASK→{}, ", side.as_str());
            sides.iter().map(ask).collect()
        }
        Output::Wait => String::new(),
        Output::Stop => "остановка".into(),
    };
    let state = match output {
        Output::Stop => "",
        _ => named(k.state()).unwrap_or("закрыта"),
    };
    let cell = row.zip(column).map(|((row, what), column)| {
        let effect = format!("{sent}{state}");
        ["sender", row, column, &what, &effect].map(str::to_owned)
    });
    (cell, output)
}

/// Выводит клетки одного прогона из событий, журналов до шага, записи и отправок.
struct Derive<'a> {
    input: &'a Input,
    /// Роли, которые стоят по `fault stop`: их шаг пуст и клеткой не считается.
    standing: BTreeSet<Party>,
    losses: u32,
    /// Вторая K: в шаге её состояния нет.
    senders: BTreeMap<OpId, Sender>,
    cells: Vec<Cell>,
}

impl Derive<'_> {
    fn add(&mut self, table: &str, row: &str, column: &str, what: &str, effect: &str) {
        let cell = [table, row, column, what, effect].map(str::to_owned);
        self.cells.push(cell);
    }

    fn step(&mut self, step: &Step, before: &Books, after: &Books) {
        self.journals(before, after);
        let party = step.event.target();
        match step.event {
            Event::QuorumDown => self.losses += 1,
            Event::QuorumUp => self.losses -= 1,
            Event::Restart(_) => {
                self.standing.remove(&party);
            }
            _ => {}
        }
        let service = matches!(
            step.event,
            Event::QuorumDown | Event::QuorumUp | Event::Spoil(..)
        );
        // В шаге плановой остановки часть работы пропала: его тоже не считают.
        if step.stop.is_some() {
            self.standing.insert(party);
        }
        if !service && !self.standing.contains(&party) {
            match party {
                Party::K => self.sender(step),
                Party::D if self.losses > 0 => {
                    let quiet = step.record.is_none() && step.sent.is_empty();
                    assert!(quiet && step.halt.is_none(), "без кворума D молчит");
                    self.add("deadline", "Нет кворума D", "-", "-", "-");
                }
                Party::D => self.decider(step, &before.0[2], &after.0[2]),
                Party::A | Party::B => {
                    let own = usize::from(party == Party::B);
                    let record = new_record(&before.0[own], &after.0[own]);
                    self.participant(step, party, before, record);
                }
            }
        }
    }

    /// Признание, сумма в пути и срез: их видно из журналов.
    fn journals(&mut self, before: &Books, after: &Books) {
        let input = self.input;
        let shown = |slice: Slice| match slice {
            Slice::Pending => "PENDING".to_owned(),
            Slice::Full([a, b]) => format!("{a}/{b}"),
        };
        let open = input.ops.iter().any(|op| {
            let states = [&after.0[0], &after.0[1]].map(|records| last_state(records, &op.x));
            let applied = |state| ["COMMIT", "ABORT"].contains(&state);
            states.iter().any(|&state| state != "NONE") && !states.into_iter().all(applied)
        });
        let row = match open {
            true => "Новый полный срез, есть открытая операция",
            false => "Новый полный срез, все операции закрыты",
        };
        self.add("slice", row, "-", "-", &shown(after.2));

        // Дальше — одна операция от A к B, как в таблицах.
        let [op] = &input.ops[..] else { return };
        if op.from != Role::A || op.to != Role::B {
            return;
        }
        if let Some(record @ Content::Result { .. }) = new_record(&before.0[2], &after.0[2]) {
            let row = "Когда известно, чьи это 25 единиц";
            self.add("recognition", row, "-", "-", &written(record));
        }
        let rows = [
            "Когда A может снова потратить связанное",
            "Когда B может их потратить",
        ];
        for (own, row) in rows.into_iter().enumerate() {
            if after.1[own] > before.1[own] {
                let record = new_record(&before.0[own], &after.0[own]).map(written);
                let effect = format!(
                    "{}, {}→{}",
                    record.unwrap_or_default(),
                    before.1[own],
                    after.1[own]
                );
                self.add("recognition", row, "-", "-", &effect);
            }
        }
        if before.2 == Slice::Pending && after.2 != Slice::Pending {
            let row = "Когда клиенту можно показать новые остатки обеих сторон";
            self.add("recognition", row, "-", "-", &shown(after.2));
        }

        let [a, b] = [&after.0[0], &after.0[1]];
        let prepared = |r: &Record| matches!(r.content, Content::Prepare { .. });
        let state = match last_state(a, &op.x) {
            _ if !a.iter().any(prepared) => "Нет подготовки или есть отказ",
            "READY" => "Подготовка, итог не применён",
            "COMMIT" => "Применён COMMIT",
            _ => "Применён ABORT",
        };
        let other = match last_state(b, &op.x) {
            _ if state.starts_with("Нет") => "Любые допустимые",
            "COMMIT" => "COMMIT применён",
            _ => "COMMIT не применён",
        };
        // В пути то, чего нет ни у кого: начало без свободного, комиссии и сожжённого.
        let units = |amount: types::Amount| i128::from(amount.units());
        let charged = a.iter().map(|record| match record.content {
            Content::Apply {
                posting: Posting::Debit {
                    accrued, burned, ..
                },
                ..
            } => units(accrued) + units(burned),
            _ => 0,
        });
        let way =
            units(input.a) + units(input.b) - after.1.iter().sum::<i128>() - charged.sum::<i128>();
        let (m, f) = (units(op.amount), units(op.fee));
        if f > 0 {
            let named = [(m + f, "m + f"), (m, "m"), (f, "f"), (0, "0")];
            let name = named.iter().find(|(sum, _)| *sum == way);
            let name = name.map_or_else(|| way.to_string(), |(_, name)| (*name).to_owned());
            self.add("check", &format!("{state} · {other}"), "-", "-", &name);
        }
    }

    fn decider(&mut self, step: &Step, before: &[Record], after: &[Record]) {
        let record = new_record(before, after);
        let h = height(before, self.input.height);
        if let Event::Message(_, Message::Request { request, fee, .. }) = &step.event {
            return self.intake(step, request, *fee, (before, h), record);
        }
        for op in &self.input.ops {
            let of_x = step.event.x().is_none_or(|x| *x == op.x);
            let state = last_state(before, &op.x);
            if !of_x || state == "NONE" {
                continue;
            }
            let column = if state == "WAIT" { "Ждёт" } else { state };
            let effect = effect(step, &op.x, record);
            let t = op.expiry.height();
            let counted = before.iter().filter_map(|record| match &record.content {
                Content::Evidence {
                    op_id,
                    participant,
                    verdict,
                    ..
                } if *op_id == op.x => Some((participant, *verdict)),
                _ => None,
            });
            let counted: Vec<_> = counted.collect();
            let refused = counted.iter().any(|(_, v)| matches!(v, Said::Refused(_)));
            let in_time = in_time(h, t);
            let (row, what) = match &step.event {
                Event::Message(_, Message::ToDecider(message)) => match message {
                    ToDecider::Evidence {
                        participant,
                        verdict,
                        ..
                    } => {
                        let old = counted.iter().find(|(who, _)| *who == participant);
                        let row = match (old, verdict) {
                            (None, Said::Prepared) => "PREPARED от i, свидетельств i нет",
                            (None, Said::Refused(_)) => "Отказ i, свидетельств i нет",
                            (Some((_, old)), new) if old == new => "То же свидетельство i ещё раз",
                            _ => "Другое свидетельство i",
                        };
                        if state == "WAIT" && old.is_none() {
                            let row = match h <= t {
                                true => "Свидетельство учтено при h ≤ T",
                                false => {
                                    "Свидетельство пришло, когда в журнале D уже записана высота больше T"
                                }
                            };
                            self.add("deadline", row, "-", in_time, &effect);
                        }
                        let what =
                            format!("{} от {}", verdict_code(*verdict), participant.as_str());
                        (
                            row,
                            if state == "WAIT" {
                                format!("{what}, {in_time}")
                            } else {
                                what
                            },
                        )
                    }
                    ToDecider::Applied {
                        participant,
                        outcome,
                        ..
                    } => (
                        "Ответ о применении от i",
                        format!("{} от {}", outcome.code(), participant.as_str()),
                    ),
                    ToDecider::AskOutcome { participant, .. } => (
                        "Запрос итога от участника",
                        format!("от {}", participant.as_str()),
                    ),
                },
                Event::Height(new) if *new > h => ("Подтверждена новая высота", "-".into()),
                Event::Check(_) => {
                    let full = counted.len() == 2 && !refused;
                    let what = match (refused, full) {
                        (true, _) => "отказ учтён",
                        (_, true) => "набор полон",
                        _ => "набор неполон",
                    };
                    if state == "WAIT" {
                        let row = match (refused, full, h > t) {
                            (true, ..) => Some("Учтён отказ участника"),
                            (_, true, true) => {
                                Some("Набор PREPARED полон, h выросла выше T до записи итога")
                            }
                            (_, true, false) => None,
                            (.., true) => Some("Набор неполон, h > T"),
                            _ => Some("Набор неполон, h ≤ T, отказа нет"),
                        };
                        if let Some(row) = row {
                            self.add("deadline", row, "-", in_time, &effect);
                        }
                    }
                    ("Проверка итога", format!("{what}, {in_time}"))
                }
                Event::Timer(..) => ("Истекло местное время", "-".into()),
                Event::Restart(_) => ("Перезапуск", "-".into()),
                _ => continue,
            };
            self.add("decider", row, column, &what, &effect);
        }
    }

    /// Первая сработавшая строка приёма, по запросу и записям D.
    fn intake(
        &mut self,
        step: &Step,
        request: &Request,
        fee: types::Amount,
        (before, h): (&[Record], Height),
        record: Option<&Content>,
    ) {
        let x = request.op_id();
        let effect = effect(step, x, record);
        let old = before
            .iter()
            .find_map(|record| saved(&record.content, request.key()));
        let bound = bound_by(before, x);
        let same_right = match request.action() {
            Action::Submit(intent) => {
                let same = intent.fields().source == intent.fields().recipient;
                let row = "Приём у D · m — целое от 1 до MAX";
                let column = if same {
                    "нарушено"
                } else {
                    "выполнено"
                };
                self.add("limits", row, column, "-", &effect);
                same
            }
            Action::Status { .. } => false,
        };
        let row = if same_right {
            "1 · Неверны форма, сумма, сеть, версия или право обращения"
        } else if let Some((action, _)) = old {
            match (action == *request.action(), request.action()) {
                (true, Action::Submit(_)) => "2 · R уже записан с тем же содержанием",
                (true, Action::Status { .. }) => "статус · повтор S",
                (false, _) => "3 · R уже записан с другим содержанием",
            }
        } else if request.route_map().get() < 5 {
            "4 · Маршрут использует устаревшую карту"
        } else if let Action::Submit(intent) = request.action() {
            if bound.is_some() {
                "5 · X уже привязана, R новый"
            } else if request.authorization().is_none() {
                "6 · Нет действительного разрешения на X"
            } else if h > intent.fields().expiry.height() {
                "8 · h > T"
            } else if fee.units() > intent.fields().fee_limit.units() {
                "9 · f больше `fee_limit`"
            } else {
                "10 · Остальное"
            }
        } else if request.authorization().is_none() {
            "6 · Нет действительного разрешения на X"
        } else {
            match last_state(before, x) {
                "COMMIT" => "статус · COMMIT",
                "ABORT" => "статус · ABORT",
                "WAIT" => "статус · PENDING",
                _ => "статус · X не привязана",
            }
        };
        // Срок смотрят только последние три строки.
        let what = match (request.action(), &row[..2]) {
            (Action::Submit(intent), "8 " | "9 " | "10") => {
                in_time(h, intent.fields().expiry.height())
            }
            _ => "-",
        };
        self.add("intake", row, "-", what, &effect);
    }

    fn participant(&mut self, step: &Step, who: Party, books: &Books, record: Option<&Content>) {
        let own = usize::from(who == Party::B);
        let before = &books.0[own][..];
        let side = who.code();
        for op in &self.input.ops {
            let state = last_state(before, &op.x);
            if step.event.x().is_some_and(|x| *x != op.x) {
                continue;
            }
            let column = match state {
                "NONE" => "Нет записей",
                "READY" => "Готов",
                "REFUSED" => "Отказал",
                "COMMIT" => "Применил COMMIT",
                _ => "Применил ABORT",
            };
            let effect = effect(step, &op.x, record);
            let row = match &step.event {
                Event::Message(_, Message::ToParticipant(message)) => match message {
                    ToParticipant::Prepare(binding) => {
                        // Без записей сравнивают с тем, что привязал D. После ABORT без подготовки сравнивать не с
                        // чем: по A10 действует строка «Запрос подготовки».
                        let known = match state {
                            "NONE" => bound_by(&books.0[2], &op.x),
                            _ => bound_by(before, &op.x),
                        };
                        if state == "NONE" {
                            self.limits(binding, who, before, books.1[own], record);
                        }
                        match known.is_none_or(|known| *known == **binding) {
                            true => "Запрос подготовки",
                            false => "Запрос подготовки той же X с другой привязкой",
                        }
                    }
                    ToParticipant::Decision { outcome, .. } => match outcome {
                        Outcome::Commit => "COMMIT от D",
                        Outcome::Abort => "ABORT от D",
                    },
                    ToParticipant::Pending { .. } => continue,
                },
                Event::Timer(..) => "Истекло местное время",
                // Без записей по X роль на «Перезапуске» не вызывают.
                Event::Restart(_) if state != "NONE" => "Перезапуск",
                _ => continue,
            };
            self.add("participant", row, column, side, &effect);
            if let Some(Content::Apply { posting, .. }) = record {
                let row = match (posting.outcome(), state) {
                    (Outcome::Commit, _) => "COMMIT",
                    (_, "READY") => "ABORT после подготовки",
                    _ => "ABORT без подготовки или после отказа",
                };
                let effect = match posting {
                    Posting::Debit {
                        released,
                        accrued,
                        burned,
                    } => format!(
                        "связано −{}, комиссия +{}, сожжено {}",
                        released.units(),
                        accrued.units(),
                        burned.units()
                    ),
                    Posting::Credit(m) => format!("ожидаемое снято, свободно +{}", m.units()),
                    Posting::Return(sum) => format!("связано −{0}, свободно +{0}", sum.units()),
                    Posting::Cancel(m) => format!("ожидаемое −{}", m.units()),
                    Posting::Nothing => "-".into(),
                };
                // Роль стороны задаёт операция, а не имя участника.
                let pays = op.from.code() == side;
                let column = if pays {
                    "Проводка A"
                } else {
                    "Проводка B"
                };
                self.add("проводки", row, column, "-", &effect);
            }
        }
    }

    /// Проверки до подготовки идут сверху вниз до первой нарушенной.
    fn limits(
        &mut self,
        binding: &Binding,
        who: Party,
        before: &[Record],
        free: i128,
        record: Option<&Content>,
    ) {
        let fields = binding.intent.fields();
        let units = |amount: types::Amount| i128::from(amount.units());
        let whole = |b: &Binding| units(b.intent.fields().amount) + units(b.fee);
        let mine = |b: &&Binding| b.intent.fields().source.as_str() == who.code();
        let held: i128 = ready(before).filter(mine).map(whole).sum();
        let checks = if fields.source.as_str() == who.code() {
            let busy = before.iter().any(|record| match &record.content {
                Content::Prepare { binding, .. } => {
                    let other = binding.intent.fields();
                    other.replay_key == fields.replay_key
                        && last_state(before, &binding.op_id) != "ABORT"
                }
                _ => false,
            });
            [
                (
                    "A · `replay_key` не занят и не израсходован другой X",
                    !busy,
                ),
                ("A · m + f ≤ свободно", whole(binding) <= free),
            ]
        } else {
            let expected = ready(before).filter(|b| !mine(b));
            let expected: i128 = expected.map(|b| units(b.intent.fields().amount)).sum();
            let closed = self.input.no_credit.iter().any(|r| r.code() == who.code());
            let total = free + held + expected + units(fields.amount);
            [
                (
                    "B · Право получателя не закрыто и принимает зачисления",
                    !closed,
                ),
                (
                    "B · свободно + всё связанное + залог + начисленная комиссия + все ожидаемые зачисления + m ≤ MAX",
                    total <= i128::from(MAX),
                ),
            ]
        };
        let effect = record.map_or_else(|| "-".into(), written);
        for (row, met) in checks {
            let column = if met {
                "выполнено"
            } else {
                "нарушено"
            };
            self.add("limits", row, column, "-", &effect);
            if !met {
                break;
            }
        }
    }

    fn sender(&mut self, step: &Step) {
        let Some(x) = step.event.x() else { return };
        let op = self.input.ops.iter().find(|op| op.x == *x).unwrap();
        let requests = step.sent.iter().find_map(|sent| match &sent.message {
            Message::Request { request, .. } => Some(request),
            _ => None,
        });
        if matches!(step.event, Event::Submit(_)) {
            let silent = self.input.control.as_ref().is_some_and(|c| c.silent_k);
            self.senders
                .insert(x.clone(), second(requests.unwrap(), silent));
            return;
        }
        let heard = match &step.event {
            Event::Timer(..) => Heard::Timeout,
            Event::Message(
                _,
                Message::Reply {
                    reply,
                    map,
                    source: Source::Sender,
                    ..
                },
            ) => Heard::Decider {
                answer: reply.answer,
                height: reply.read.map_or(self.input.height, |(_, height)| height),
                map: *map,
            },
            Event::Message(_, Message::State { side, applied, .. }) => Heard::Side {
                side: Label::new(side.code()).unwrap(),
                applied: *applied,
            },
            _ => return,
        };
        let k = self.senders.get_mut(x).unwrap();
        let (cell, output) = sender_cell(k, heard, op.from.code(), op.expiry.height());
        // Вторая K делает то же, что первая.
        let asked: Vec<_> = step.sent.iter().map(|sent| sent.key.to.code()).collect();
        match &output {
            Output::Request(request) => {
                let parts = |r: &Request| {
                    let content = (r.key().clone(), r.action().clone());
                    (content, r.authorization().cloned(), r.route_map())
                };
                assert_eq!(parts(request), parts(requests.unwrap()));
                assert_eq!(asked, ["D"]);
            }
            Output::Ask(sides) => {
                let sides: Vec<_> = sides.iter().map(Label::as_str).collect();
                assert_eq!(asked, sides);
            }
            Output::Wait | Output::Stop => assert!(asked.is_empty()),
        }
        assert_eq!(matches!(output, Output::Stop), step.halt.is_some());
        // Подача закрывает у K только запрещённую клетку.
        if !step.event.is_injected() || step.halt.is_some() {
            self.cells.extend(cell);
        }
    }
}

/// Вторая K из первого запроса первой.
fn second(first: &Request, silent: bool) -> Sender {
    let Action::Submit(intent) = first.action() else {
        panic!("первый запрос — подача");
    };
    let key = first.key().clone();
    Sender::new(
        intent.clone(),
        first.op_id().clone(),
        key.authority,
        key.request_id,
        first.authorization().cloned(),
        first.route_map(),
        silent,
    )
    .unwrap()
}

fn verdict_code(verdict: Said) -> &'static str {
    match verdict {
        Said::Prepared => "PREPARED",
        Said::Refused(_) => "REFUSED",
    }
}

fn derive(text: &str) -> Vec<Cell> {
    let input = read(text);
    let mut derive = Derive {
        input: &input,
        standing: BTreeSet::new(),
        losses: 0,
        senders: BTreeMap::new(),
        cells: Vec::new(),
    };
    let (steps, books) = walk(text);
    for (step, pair) in steps.iter().zip(books.windows(2)) {
        derive.step(step, &pair[0], &pair[1]);
    }
    derive.cells
}

/// Операции: имя, X, получатель, сумма, комиссия, её база и лимит, `replay_key` и такт подачи. Платит A.
const OPS: &str = "\
X1 | X1 | B | 25 | 0 | 0 | 0 | K1 | 0
поздняя | X1 | B | 25 | 0 | 0 | 0 | K1 | 2
платная | X1 | B | 2500 | 14 | 11 | 14 | K1 | 0
дешёвая | X1 | B | 2500 | 14 | 11 | 13 | K1 | 0
на то же право | X1 | A | 25 | 0 | 0 | 0 | K1 | 0
тот же ключ | X2 | B | 30 | 0 | 0 | 0 | K1 | 1
60 | X1 | B | 60 | 0 | 0 | 0 | K1 | 0
ещё 60 | X2 | B | 60 | 0 | 0 | 0 | K2 | 1
6 | X1 | B | 6 | 0 | 0 | 0 | K1 | 0";

/// Прогоны: имя, остатки, `nocredit`, высоты, операции из [`OPS`], судьбы первых отправок по X1 и остальные
/// строки входа. Судьба — задержка и вторая копия через `+`, «-» — потеряно.
const RUNS: &str = "\
COMMIT | A=100 B=7 | nocredit=- | none | X1 | - | -
COMMIT, B раньше | A=10000 B=700 | nocredit=- | none | платная | COMMIT:D:A=9 | -
COMMIT, A раньше | A=10000 B=700 | nocredit=- | none | платная | COMMIT:D:B=9 | -
срок, A раньше | A=10000 B=700 | nocredit=- | 4:51 | платная | PREPARED:B:D=9 ABORT:D:B=9 | -
срок, свидетельство поздно | A=100 B=7 | nocredit=- | 4:51 | X1 | PREPARED:B:D=2 | -
срок, отказ поздно | A=100 B=7 | nocredit=B | 4:51 | X1 | REFUSED:B:D=2 | -
срок, отказ после итога | A=100 B=7 | nocredit=B | 4:51 | X1 | REFUSED:B:D=9 | -
набор до срока | A=100 B=7 | nocredit=- | 4:50,10:51 | X1 | PREPARED:B:D=7 | fault stop=D record=4 point=4 for=2
отказ A | A=10 B=7 | nocredit=- | none | X1 | - | -
отказ B | A=100 B=7 | nocredit=B | none | X1 | - | -
свидетельства потеряны | A=100 B=7 | nocredit=- | none | X1 | PREPARED:A:D=- PREPARED:B:D=- | -
отказ A потерян | A=10 B=7 | nocredit=- | none | X1 | REFUSED:A:D=- PREPARED:B:D=- | -
отказ B потерян | A=100 B=7 | nocredit=B | none | X1 | REFUSED:B:D=- PREPARED:A:D=- | -
PREPARED от B потеряно | A=100 B=7 | nocredit=- | none | X1 | PREPARED:B:D=- | -
COMMIT потерян у B | A=100 B=7 | nocredit=- | none | X1 | COMMIT:D:B=- | -
ABORT потерян у B | A=10 B=7 | nocredit=- | none | X1 | ABORT:D:B=- | -
D стоит после одного свидетельства | A=100 B=7 | nocredit=- | none | X1 | - | fault stop=D record=2 point=4 for=2
COMMIT потерян | A=100 B=7 | nocredit=- | none | X1 | COMMIT:D:A=- COMMIT:D:B=- | -
ABORT потерян | A=10 B=7 | nocredit=- | none | X1 | ABORT:D:A=- ABORT:D:B=- | -
копии при COMMIT | A=100 B=7 | nocredit=- | none | X1 | PREPARE:D:A=1+15 PREPARE:D:B=1+15 PREPARED:A:D=1+15 PREPARED:B:D=1+15 COMMIT:D:A=1+15 COMMIT:D:B=1+15 APPLIED:A:D=1+15 ACCEPTED:D:K=1+15 | -
копии при ABORT | A=10 B=7 | nocredit=- | none | X1 | PREPARE:D:A=1+15 PREPARE:D:B=1+15 PREPARED:B:D=1+15 REFUSED:A:D=1+15 ABORT:D:A=1+15 ABORT:D:B=1+15 | -
копия свидетельства до итога | A=100 B=7 | nocredit=- | none | X1 | PREPARED:A:D=1+3 PREPARED:B:D=9 | -
ABORT без подготовки | A=100 B=7 | nocredit=- | 4:51 | X1 | PREPARE:D:A=20 PREPARE:D:B=20 | -
высоты | A=100 B=7 | nocredit=- | 2:41,20:42 | X1 | - | -
высоты при ABORT | A=10 B=7 | nocredit=- | 20:42 | X1 | - | -
нет кворума | A=100 B=7 | nocredit=- | none | X1 | - | fault quorum=D from=2 to=8
A и B стоят при подготовке | A=100 B=7 | nocredit=- | none | X1 | - | fault stop=A record=1 point=4 for=2; fault stop=B record=1 point=4 for=2
A и B стоят при применении | A=100 B=7 | nocredit=- | none | X1 | - | fault stop=A record=2 point=4 for=2; fault stop=B record=2 point=4 for=2
A стоит при отказе | A=10 B=7 | nocredit=- | none | X1 | - | fault stop=A record=1 point=4 for=2; fault stop=B record=2 point=4 for=2
B стоит при отказе | A=100 B=7 | nocredit=B | none | X1 | - | fault stop=A record=2 point=4 for=2; fault stop=B record=1 point=4 for=2
D стоит при привязке | A=100 B=7 | nocredit=- | none | X1 | - | fault stop=D record=1 point=4 for=2
D стоит при COMMIT | A=100 B=7 | nocredit=- | none | X1 | - | fault stop=D record=4 point=4 for=2
D стоит при ABORT | A=10 B=7 | nocredit=- | none | X1 | - | fault stop=D record=4 point=4 for=2
всё при h = T | A=100 B=7 | nocredit=- | 1:50 | поздняя | PREPARED:B:D=9 | -
отказ при h = T | A=100 B=7 | nocredit=B | 1:50 | поздняя | - | -
отказ до срока | A=100 B=7 | nocredit=B | 4:50,10:51 | X1 | REFUSED:B:D=7 | fault stop=D record=4 point=4 for=2
приём | A=100 B=7 | nocredit=- | none | поздняя | PREPARED:B:D=6 | request tick=0 method=STATUS key=S0 X=X1 m=- map=5 auth=1 fee=- fee_base=-; request tick=0 method=REQUEST key=R9 X=X1 m=25 map=5 auth=0 fee=0 fee_base=0; request tick=0 method=REQUEST key=RX1 X=X1 m=25 map=4 auth=1 fee=0 fee_base=0; request tick=4 method=REQUEST key=RX1 X=X1 m=25 map=5 auth=1 fee=0 fee_base=0; request tick=5 method=STATUS key=S X=X1 m=- map=5 auth=1 fee=- fee_base=-; request tick=20 method=STATUS key=S X=X1 m=- map=5 auth=1 fee=- fee_base=-; request tick=24 method=REQUEST key=RX1 X=X1 m=26 map=5 auth=1 fee=0 fee_base=0; request tick=26 method=REQUEST key=R2 X=X1 m=25 map=5 auth=1 fee=0 fee_base=0
приём после срока | A=100 B=7 | nocredit=- | 1:51 | поздняя | - | expect op=X1 reply=EXPIRED
приём при малом лимите | A=10000 B=700 | nocredit=- | none | дешёвая | - | expect op=X1 reply=FEE_LIMIT
приём на то же право | A=100 B=7 | nocredit=- | none | на то же право | - | expect op=X1 reply=FORM
один replay_key | A=100 B=7 | nocredit=- | none | X1, тот же ключ | - | -
занятые деньги | A=100 B=7 | nocredit=- | none | 60, ещё 60 | - | -
предел B | A=10 B=999999999994 | nocredit=- | none | 6 | - | -
другая привязка у A | A=100 B=7 | nocredit=- | none | X1 | - | inject tick=2 to=A body=PREPARE:D:X1:26; expect code=SET
другая привязка у B | A=100 B=7 | nocredit=- | none | X1 | - | inject tick=2 to=B body=PREPARE:D:X1:26; expect code=SET
ответы K до «Завершено» | A=100 B=7 | nocredit=- | none | X1 | ACCEPTED:D:K=1+27 COMMIT:D:K=1+2 | -
ответы K после «Завершено» | A=100 B=7 | nocredit=- | none | X1 | ACCEPTED:D:K=1+40 COMMIT:D:K=1+9 STATE:A:K=1+9 | -
ABORT у K до «Завершено» | A=10 B=7 | nocredit=- | none | X1 | ABORT:D:K=1+2 STATE:A:K=5 | -
ABORT у K после «Завершено» | A=10 B=7 | nocredit=- | none | X1 | ABORT:D:K=1+9 STATE:A:K=1+9 | -
применение потеряно | A=100 B=7 | nocredit=- | none | X1 | STATE:A:K=- STATE:B:K=- | -
PENDING до «Завершено» | A=100 B=7 | nocredit=- | none | X1 | PREPARED:A:D=- PREPARED:B:D=- PENDING:D:K=1+27 | -
PENDING после «Завершено» | A=100 B=7 | nocredit=- | none | X1 | PREPARED:A:D=- PREPARED:B:D=- PENDING:D:K=1+40 | -";

/// Вход прогона по его строке в [`RUNS`].
fn text(name: &str) -> String {
    let [_, start, closed, heights, ops, fates, rest] =
        rows(RUNS).find(|run: &[_; 7]| run[0] == name).unwrap();
    let mut profile = "M1";
    let mut lines = String::new();
    for op in ops.split(", ") {
        let [_, x, to, m, fee, base, limit, key, tick] =
            rows(OPS).find(|own: &[_; 9]| own[0] == op).unwrap();
        if fee != "0" {
            profile = "M3";
        }
        lines += &format!(
            "op X={x} from=A to={to} m={m} fee={fee} fee_base={base} fee_limit={limit} T=50 \
             replay_key={key} tick={tick}\n"
        );
    }
    let rest = rest.split("; ").filter(|line| *line != "-");
    let (requests, rest): (Vec<_>, Vec<_>) = rest.partition(|line| line.starts_with("request "));
    lines.extend(requests.iter().map(|line| format!("{line}\n")));
    for fate in fates.split(' ').filter(|fate| *fate != "-") {
        let (key, fate) = fate.split_once('=').unwrap();
        let (lost, delay) = if fate == "-" { (1, "1") } else { (0, fate) };
        let (delay, copy) = delay.split_once('+').unwrap_or((delay, "-"));
        lines += &format!("decision key={key}:X1:1 lost={lost} delay={delay} copy={copy}\n");
    }
    lines.extend(rest.iter().map(|line| format!("{line}\n")));
    if !lines.contains("\nexpect ") {
        lines += "expect closed=ALL\n";
    }
    format!(
        "trace_v=1 scenario=T profile={profile} queue=Y1 seed=-\nstart {start} h=40 {closed}\n\
         height {heights}\n{lines}limit steps=5000 ticks=5000\n"
    )
}

/// Список: строка и столбец таблицы, содержание, итог шага и прогон, который дал этот шаг.
/// «роль …» — тест одной роли, правило — docs/d4/a19-verification.md#cells.
const LIST: &[(&str, &str)] = &[
    (
        "recognition",
        "\
Когда A может снова потратить связанное | - | - | APPLY ABORT, 7486→10000 | срок, A раньше
Когда B может их потратить | - | - | APPLY COMMIT, 700→3200 | COMMIT, B раньше
Когда известно, чьи это 25 единиц | - | - | RESULT набор полон | COMMIT, B раньше
Когда клиенту можно показать новые остатки обеих сторон | - | - | 7486/3200 | COMMIT, B раньше",
    ),
    (
        "limits",
        "\
A · `replay_key` не занят и не израсходован другой X | выполнено | - | PREPARE | COMMIT
A · `replay_key` не занят и не израсходован другой X | нарушено | - | REFUSE REPLAY | один replay_key
A · m + f ≤ свободно | выполнено | - | PREPARE | COMMIT
A · m + f ≤ свободно | нарушено | - | REFUSE CONFLICT | занятые деньги
A · m + f ≤ свободно | нарушено | - | REFUSE INSUFFICIENT | отказ A
B · Право получателя не закрыто и принимает зачисления | выполнено | - | PREPARE | COMMIT
B · Право получателя не закрыто и принимает зачисления | нарушено | - | REFUSE RECIPIENT | срок, отказ поздно
B · свободно + всё связанное + залог + начисленная комиссия + все ожидаемые зачисления + m ≤ MAX | выполнено | - | PREPARE | COMMIT
B · свободно + всё связанное + залог + начисленная комиссия + все ожидаемые зачисления + m ≤ MAX | нарушено | - | REFUSE LIMIT | предел B
Приём у D · m — целое от 1 до MAX | выполнено | - | BIND, ACCEPTED→K, PREPARE→A, PREPARE→B | COMMIT
Приём у D · m — целое от 1 до MAX | нарушено | - | FORM→K | приём на то же право",
    ),
    (
        "check",
        "\
Нет подготовки или есть отказ · Любые допустимые | - | - | 0 | COMMIT, B раньше
Подготовка, итог не применён · COMMIT не применён | - | - | m + f | COMMIT, B раньше
Подготовка, итог не применён · COMMIT применён | - | - | f | COMMIT, B раньше
Применён ABORT · COMMIT не применён | - | - | 0 | срок, A раньше
Применён COMMIT · COMMIT не применён | - | - | m | COMMIT, A раньше
Применён COMMIT · COMMIT применён | - | - | 0 | COMMIT, B раньше",
    ),
    (
        "intake",
        "\
1 · Неверны форма, сумма, сеть, версия или право обращения | - | - | FORM→K | приём на то же право
10 · Остальное | - | h < T | BIND, ACCEPTED→K, PREPARE→A, PREPARE→B | COMMIT
10 · Остальное | - | h = T | BIND, ACCEPTED→K, PREPARE→A, PREPARE→B | всё при h = T
2 · R уже записан с тем же содержанием | - | - | ACCEPTED→K | D стоит при привязке
3 · R уже записан с другим содержанием | - | - | IDEMPOTENCY_CONFLICT→K | приём
4 · Маршрут использует устаревшую карту | - | - | STALE_MAP→K | приём
5 · X уже привязана, R новый | - | - | LINK, ACCEPTED→K | приём
6 · Нет действительного разрешения на X | - | - | AUTH→K | приём
8 · h > T | - | h > T | DENY EXPIRED, EXPIRED→K | приём после срока
9 · f больше `fee_limit` | - | h < T | DENY FEE_LIMIT, FEE_LIMIT→K | приём при малом лимите
статус · ABORT | - | - | READ, ABORT→K | срок, A раньше
статус · COMMIT | - | - | READ, COMMIT→K | COMMIT
статус · PENDING | - | - | READ, PENDING→K | свидетельства потеряны
статус · X не привязана | - | - | READ, UNBOUND→K | приём
статус · повтор S | - | - | PENDING→K | приём",
    ),
    (
        "deadline",
        "\
Набор PREPARED полон, h выросла выше T до записи итога | - | h > T | RESULT набор полон, COMMIT→A, COMMIT→B | набор до срока
Набор неполон, h > T | - | h > T | RESULT срок, ABORT→A, ABORT→B | срок, A раньше
Набор неполон, h ≤ T, отказа нет | - | h < T | - | срок, A раньше
Набор неполон, h ≤ T, отказа нет | - | h = T | - | всё при h = T
Нет кворума D | - | - | - | нет кворума
Свидетельство пришло, когда в журнале D уже записана высота больше T | - | h > T | - | срок, свидетельство поздно
Свидетельство учтено при h ≤ T | - | h < T | EVIDENCE | COMMIT
Свидетельство учтено при h ≤ T | - | h = T | EVIDENCE | всё при h = T
Учтён отказ участника | - | h > T | RESULT отказ B, ABORT→A, ABORT→B | отказ до срока
Учтён отказ участника | - | h < T | RESULT отказ A, ABORT→A, ABORT→B | отказ A",
    ),
    (
        "decider",
        "\
PREPARED от i, свидетельств i нет | ABORT | PREPARED от B | ABORT→B | срок, A раньше
PREPARED от i, свидетельств i нет | Ждёт | PREPARED от A, h < T | EVIDENCE | COMMIT
PREPARED от i, свидетельств i нет | Ждёт | PREPARED от B, h > T | - | срок, свидетельство поздно
PREPARED от i, свидетельств i нет | Ждёт | PREPARED от B, h < T | EVIDENCE | COMMIT
Запрос итога от участника | ABORT | от B | ABORT→B | ABORT потерян
Запрос итога от участника | COMMIT | от A | COMMIT→A | COMMIT потерян
Запрос итога от участника | COMMIT | от B | COMMIT→B | COMMIT потерян
Запрос итога от участника | Ждёт | от A | PENDING→A | свидетельства потеряны
Запрос итога от участника | Ждёт | от B | PENDING→B | свидетельства потеряны
Истекло местное время | ABORT | - | ABORT→A, ABORT→B | ABORT потерян
Истекло местное время | COMMIT | - | COMMIT→A, COMMIT→B | COMMIT потерян
Истекло местное время | Ждёт | - | PREPARE→A, PREPARE→B | свидетельства потеряны
Истекло местное время | Ждёт | - | PREPARE→B | PREPARED от B потеряно
Истекло местное время | COMMIT | - | COMMIT→B | COMMIT потерян у B
Истекло местное время | ABORT | - | ABORT→B | ABORT потерян у B
Перезапуск | Ждёт | - | PREPARE→B | D стоит после одного свидетельства
Ответ о применении от i | ABORT | ABORT от A | - | срок, A раньше
Ответ о применении от i | ABORT | ABORT от B | - | срок, A раньше
Ответ о применении от i | COMMIT | COMMIT от A | - | COMMIT
Ответ о применении от i | COMMIT | COMMIT от B | - | COMMIT
Отказ i, свидетельств i нет | ABORT | REFUSED от B | ABORT→B | срок, отказ после итога
Отказ i, свидетельств i нет | Ждёт | REFUSED от A, h < T | EVIDENCE | отказ A
Отказ i, свидетельств i нет | Ждёт | REFUSED от B, h > T | - | срок, отказ поздно
Отказ i, свидетельств i нет | Ждёт | REFUSED от B, h < T | EVIDENCE | отказ B
Перезапуск | ABORT | - | ABORT→A, ABORT→B | D стоит при ABORT
Перезапуск | COMMIT | - | COMMIT→A, COMMIT→B | D стоит при COMMIT
Перезапуск | Ждёт | - | PREPARE→A, PREPARE→B | D стоит при привязке
Подтверждена новая высота | ABORT | - | HEIGHT | высоты при ABORT
Подтверждена новая высота | COMMIT | - | HEIGHT | высоты
Подтверждена новая высота | Ждёт | - | HEIGHT | срок, A раньше
Проверка итога | ABORT | отказ учтён, h < T | - | отказ A
Проверка итога | COMMIT | набор полон, h < T | - | COMMIT
Проверка итога | Ждёт | набор неполон, h > T | RESULT срок, ABORT→A, ABORT→B | срок, A раньше
Проверка итога | Ждёт | набор неполон, h < T | - | срок, A раньше
Проверка итога | Ждёт | набор неполон, h = T | - | всё при h = T
Проверка итога | Ждёт | набор полон, h = T | RESULT набор полон, COMMIT→A, COMMIT→B | всё при h = T
Проверка итога | Ждёт | отказ учтён, h = T | RESULT отказ B, ABORT→A, ABORT→B | отказ при h = T
PREPARED от i, свидетельств i нет | Ждёт | PREPARED от B, h = T | EVIDENCE | всё при h = T
Отказ i, свидетельств i нет | Ждёт | REFUSED от B, h = T | EVIDENCE | отказ при h = T
Проверка итога | Ждёт | набор полон, h > T | RESULT набор полон, COMMIT→A, COMMIT→B | набор до срока
Проверка итога | Ждёт | набор полон, h < T | RESULT набор полон, COMMIT→A, COMMIT→B | COMMIT
Проверка итога | Ждёт | отказ учтён, h > T | RESULT отказ B, ABORT→A, ABORT→B | отказ до срока
Проверка итога | Ждёт | отказ учтён, h < T | RESULT отказ A, ABORT→A, ABORT→B | отказ A
Проверка итога | Ждёт | отказ учтён, h < T | RESULT отказ B, ABORT→A, ABORT→B | отказ B
То же свидетельство i ещё раз | ABORT | PREPARED от B | ABORT→B | копии при ABORT
То же свидетельство i ещё раз | ABORT | REFUSED от A | ABORT→A | ABORT потерян
То же свидетельство i ещё раз | COMMIT | PREPARED от A | COMMIT→A | копии при COMMIT
То же свидетельство i ещё раз | COMMIT | PREPARED от B | COMMIT→B | копии при COMMIT
То же свидетельство i ещё раз | Ждёт | PREPARED от A, h < T | - | копия свидетельства до итога
То же свидетельство i ещё раз | Ждёт | REFUSED от A, h < T | - | отказ A потерян
То же свидетельство i ещё раз | Ждёт | REFUSED от B, h < T | - | отказ B потерян",
    ),
    (
        "participant",
        "\
ABORT от D | Готов | A | APPLY ABORT, APPLIED→D | срок, A раньше
ABORT от D | Готов | B | APPLY ABORT, APPLIED→D | срок, A раньше
ABORT от D | Нет записей | A | APPLY ABORT, APPLIED→D | ABORT без подготовки
ABORT от D | Нет записей | B | APPLY ABORT, APPLIED→D | ABORT без подготовки
ABORT от D | Отказал | A | APPLY ABORT, APPLIED→D | отказ A
ABORT от D | Отказал | B | APPLY ABORT, APPLIED→D | срок, отказ поздно
ABORT от D | Применил ABORT | A | APPLIED→D | ABORT потерян
ABORT от D | Применил ABORT | B | APPLIED→D | срок, A раньше
COMMIT от D | Готов | A | APPLY COMMIT, APPLIED→D | COMMIT
COMMIT от D | Готов | B | APPLY COMMIT, APPLIED→D | COMMIT
COMMIT от D | Применил COMMIT | A | APPLIED→D | COMMIT потерян
COMMIT от D | Применил COMMIT | B | APPLIED→D | COMMIT потерян
Запрос подготовки | Готов | A | PREPARED→D | свидетельства потеряны
Запрос подготовки | Готов | B | PREPARED→D | свидетельства потеряны
Запрос подготовки | Нет записей | A | PREPARE, PREPARED→D | COMMIT
Запрос подготовки | Нет записей | A | REFUSE CONFLICT, REFUSED→D | занятые деньги
Запрос подготовки | Нет записей | A | REFUSE INSUFFICIENT, REFUSED→D | отказ A
Запрос подготовки | Нет записей | A | REFUSE REPLAY, REFUSED→D | один replay_key
Запрос подготовки | Нет записей | B | PREPARE, PREPARED→D | COMMIT
Запрос подготовки | Нет записей | B | REFUSE LIMIT, REFUSED→D | предел B
Запрос подготовки | Нет записей | B | REFUSE RECIPIENT, REFUSED→D | срок, отказ поздно
Запрос подготовки | Отказал | A | REFUSED→D | отказ A потерян
Запрос подготовки | Отказал | B | REFUSED→D | отказ B потерян
Запрос подготовки | Применил ABORT | A | APPLIED→D | копии при ABORT
Запрос подготовки | Применил ABORT | B | APPLIED→D | копии при ABORT
Запрос подготовки | Применил COMMIT | A | APPLIED→D | копии при COMMIT
Запрос подготовки | Применил COMMIT | B | APPLIED→D | копии при COMMIT
Запрос подготовки той же X с другой привязкой | Нет записей | A | PREPARE, PREPARED→D | другая привязка у A
Запрос подготовки той же X с другой привязкой | Нет записей | B | PREPARE, PREPARED→D | другая привязка у B
Истекло местное время | Готов | A | QUERY→D | свидетельства потеряны
Истекло местное время | Готов | B | QUERY→D | свидетельства потеряны
Истекло местное время | Отказал | A | REFUSED→D | отказ A потерян
Истекло местное время | Отказал | B | REFUSED→D | отказ B потерян
Истекло местное время | Применил ABORT | A | - | срок, A раньше
Истекло местное время | Применил ABORT | B | - | срок, A раньше
Истекло местное время | Применил COMMIT | A | - | COMMIT
Истекло местное время | Применил COMMIT | B | - | COMMIT
Перезапуск | Готов | A | QUERY→D | A и B стоят при подготовке
Перезапуск | Готов | B | QUERY→D | A и B стоят при подготовке
Перезапуск | Отказал | A | REFUSED→D | A стоит при отказе
Перезапуск | Отказал | B | REFUSED→D | B стоит при отказе
Перезапуск | Применил ABORT | A | APPLIED→D | B стоит при отказе
Перезапуск | Применил ABORT | B | APPLIED→D | A стоит при отказе
Перезапуск | Применил COMMIT | A | APPLIED→D | A и B стоят при применении
Перезапуск | Применил COMMIT | B | APPLIED→D | A и B стоят при применении
Истекло местное время | Нет записей | A | - | роль A
Истекло местное время | Нет записей | B | - | роль B
Перезапуск | Нет записей | A | - | роль A
Перезапуск | Нет записей | B | - | роль B",
    ),
    (
        "проводки",
        "\
ABORT без подготовки или после отказа | Проводка A | - | - | отказ A
ABORT без подготовки или после отказа | Проводка B | - | - | срок, отказ поздно
ABORT после подготовки | Проводка A | - | связано −2514, свободно +2514 | срок, A раньше
ABORT после подготовки | Проводка B | - | ожидаемое −2500 | срок, A раньше
COMMIT | Проводка A | - | связано −2514, комиссия +9, сожжено 5 | COMMIT, B раньше
COMMIT | Проводка B | - | ожидаемое снято, свободно +2500 | COMMIT, B раньше",
    ),
    (
        "sender",
        "\
COMMIT или ABORT с доказательством | X принята | ABORT | ASK→A, Итог известен | срок, A раньше
COMMIT или ABORT с доказательством | X принята | COMMIT | ASK→A, ASK→B, Итог известен | COMMIT
COMMIT или ABORT с доказательством | Завершено | ABORT | Завершено | ABORT у K после «Завершено»
COMMIT или ABORT с доказательством | Завершено | COMMIT | Завершено | ответы K после «Завершено»
COMMIT или ABORT с доказательством | Итог известен | ABORT | Итог известен | ABORT у K до «Завершено»
COMMIT или ABORT с доказательством | Итог известен | COMMIT | Итог известен | ответы K до «Завершено»
EXPIRED | X сохранена | - | закрыта | приём после срока
FEE_LIMIT | X сохранена | - | закрыта | приём при малом лимите
PENDING | X принята | - | X принята | свидетельства потеряны
PENDING | Завершено | - | Завершено | PENDING после «Завершено»
PENDING | Итог известен | - | Итог известен | PENDING до «Завершено»
X применена: COMMIT — у A и у B, ABORT — у A | Завершено | ABORT у A | Завершено | ABORT у K после «Завершено»
X применена: COMMIT — у A и у B, ABORT — у A | Завершено | COMMIT у A | Завершено | ответы K после «Завершено»
X применена: COMMIT — у A и у B, ABORT — у A | Итог известен | ABORT у A | Завершено | срок, A раньше
X применена: COMMIT — у A и у B, ABORT — у A | Итог известен | COMMIT у B | Завершено | COMMIT
Нет ответа или местное время вышло | X принята | - | STATUS S_X1_1→D, X принята | COMMIT
Нет ответа или местное время вышло | X сохранена | - | REQUEST RX1→D, X сохранена | D стоит при привязке
Нет ответа или местное время вышло | Завершено | - | Завершено | COMMIT
Нет ответа или местное время вышло | Итог известен | - | ASK→A, ASK→B, Итог известен | применение потеряно
Ответ «X принята» | X принята | - | X принята | копии при COMMIT
Ответ «X принята» | X сохранена | - | X принята | COMMIT
Ответ «X принята» | Завершено | - | Завершено | ответы K после «Завершено»
Ответ «X принята» | Итог известен | - | Итог известен | ответы K до «Завершено»
Отказ формы или разрешения | X сохранена | форма | закрыта | приём на то же право
STALE_MAP | X сохранена | - | REQUEST RX1→D, X сохранена | роль K: STALE_MAP
STALE_MAP | X принята | - | REQUEST RX1→D, X принята | роль K: ACCEPTED STALE_MAP
STALE_MAP | X принята | - | STATUS S_X1_1→D, X принята | роль K: ACCEPTED TIMEOUT STALE_MAP
STALE_MAP | Итог известен | - | REQUEST RX1→D, Итог известен | роль K: COMMIT STALE_MAP
STALE_MAP | Итог известен | - | STATUS S_X1_1→D, Итог известен | роль K: ACCEPTED TIMEOUT COMMIT STALE_MAP
STALE_MAP | Завершено | - | Завершено | роль K: COMMIT APPLIED:A:COMMIT APPLIED:B:COMMIT STALE_MAP
Отказ формы или разрешения | X принята | форма | STATUS S_X1_1→D, X принята | роль K: ACCEPTED FORM
Отказ формы или разрешения | Итог известен | форма | STATUS S_X1_1→D, Итог известен | роль K: COMMIT FORM
Отказ формы или разрешения | Завершено | форма | Завершено | роль K: COMMIT APPLIED:A:COMMIT APPLIED:B:COMMIT FORM
Отказ формы или разрешения | X сохранена | разрешение | закрыта | роль K: AUTH
Отказ формы или разрешения | X принята | разрешение | STATUS S_X1_1→D, X принята | роль K: ACCEPTED AUTH
Отказ формы или разрешения | Итог известен | разрешение | STATUS S_X1_1→D, Итог известен | роль K: COMMIT AUTH
Отказ формы или разрешения | Завершено | разрешение | Завершено | роль K: COMMIT APPLIED:A:COMMIT APPLIED:B:COMMIT AUTH
«X не привязана», высота ответа не больше T | X сохранена | - | REQUEST RX1_2→D, X сохранена | роль K: UNBOUND:50
«X не привязана», высота ответа не больше T | X принята | - | X принята | роль K: ACCEPTED UNBOUND:50
«X не привязана», высота ответа не больше T | Итог известен | - | Итог известен | роль K: COMMIT UNBOUND:50
«X не привязана», высота ответа не больше T | Завершено | - | Завершено | роль K: COMMIT APPLIED:A:COMMIT APPLIED:B:COMMIT UNBOUND:50
«X не привязана», высота ответа больше T | X сохранена | - | закрыта | роль K: UNBOUND:51
FEE_LIMIT | X принята | - | STATUS S_X1_1→D, X принята | роль K: ACCEPTED FEE_LIMIT
FEE_LIMIT | Итог известен | - | STATUS S_X1_1→D, Итог известен | роль K: COMMIT FEE_LIMIT
FEE_LIMIT | Завершено | - | Завершено | роль K: COMMIT APPLIED:A:COMMIT APPLIED:B:COMMIT FEE_LIMIT
PENDING | X сохранена | - | X принята | роль K: PENDING
COMMIT или ABORT с доказательством | X сохранена | COMMIT | ASK→A, ASK→B, Итог известен | роль K: COMMIT
COMMIT или ABORT с доказательством | X сохранена | ABORT | ASK→A, Итог известен | роль K: ABORT
X применена: COMMIT — у A и у B, ABORT — у A | X сохранена | COMMIT у A | STATUS S_X1_1→D, X сохранена | роль K: APPLIED:A:COMMIT
X применена: COMMIT — у A и у B, ABORT — у A | X принята | COMMIT у A | STATUS S_X1_1→D, X принята | роль K: ACCEPTED APPLIED:A:COMMIT
X применена: COMMIT — у A и у B, ABORT — у A | X сохранена | COMMIT у B | STATUS S_X1_1→D, X сохранена | роль K: APPLIED:B:COMMIT
X применена: COMMIT — у A и у B, ABORT — у A | X принята | COMMIT у B | STATUS S_X1_1→D, X принята | роль K: ACCEPTED APPLIED:B:COMMIT
X применена: COMMIT — у A и у B, ABORT — у A | X сохранена | ABORT у A | STATUS S_X1_1→D, X сохранена | роль K: APPLIED:A:ABORT
X применена: COMMIT — у A и у B, ABORT — у A | X принята | ABORT у A | STATUS S_X1_1→D, X принята | роль K: ACCEPTED APPLIED:A:ABORT",
    ),
    (
        "slice",
        "\
Новый полный срез, все операции закрыты | - | - | 7486/3200 | COMMIT, B раньше
Новый полный срез, есть открытая операция | - | - | PENDING | COMMIT",
    ),
];

/// Чего в P0 нет: таблица, начало имени строки и причина из #p0-out. Исключены все столбцы строки.
const OUT: &str = "\
limits | A, есть одноразовый вход · | Заказ
limits | A, расчёт за единицу · | Заказ
limits | A, вывод залога или CLOSE · | Вызов контракта, CLOSE, вывод залога
limits | A, возврат или закрытие приложения · | Возврат и закрытие приложения
limits | B, вызов контракта · | Вызов контракта
limits | B, платная запись A15 или A16 · | Вызов контракта, CLOSE, вывод залога, плата за записи
intake | 7 · | Окно W
decider | Ответ «вне окна» от i | Окно W
sender | «Вне окна» | Окно W
slice | Прежний срез | Прежний срез
slice | Остаток одной стороны | Прежний срез и остаток одной стороны";

/// Сколько клеток в P0 и сколько исключено.
const COUNTS: [(&str, usize, usize); 11] = [
    ("recognition", 4, 0),
    ("limits", 10, 14),
    ("check", 6, 0),
    ("intake", 14, 1),
    ("deadline", 7, 0),
    ("decider", 30, 3),
    ("participant", 30, 0),
    ("проводки", 6, 0),
    ("sender", 48, 4),
    ("slice", 2, 2),
    ("impossible", 9, 0),
];

/// Имя клетки из ячейки документа: без ссылок, до конца первого предложения.
fn name(cell: &str) -> String {
    let mut name = String::new();
    let mut rest = cell.trim();
    while let Some((before, link)) = rest.split_once('[') {
        let (shown, after) = link.split_once("](").unwrap();
        name += before;
        name += shown;
        rest = after.split_once(')').unwrap().1;
    }
    name += rest;
    name.split(". ").next().unwrap().to_owned()
}

/// Раздел документа от своего якоря до следующего.
fn section<'a>(doc: &'a str, anchor: &str) -> &'a str {
    let (_, rest) = doc.split_once(&format!("<a id=\"{anchor}\"></a>")).unwrap();
    rest.split_once("<a id=").map_or(rest, |(own, _)| own)
}

/// Таблицы раздела, первая строка каждой — заголовок.
fn tables(anchor: &str) -> Vec<Vec<Vec<String>>> {
    let mut all = vec![Vec::new()];
    for line in section(A10, anchor).lines() {
        if let Some(line) = line.strip_prefix('|') {
            let cells = line.strip_suffix('|').unwrap().split('|');
            all.last_mut().unwrap().push(cells.map(name).collect());
        } else if !all.last().unwrap().is_empty() {
            all.push(Vec::new());
        }
    }
    all.retain(|table| !table.is_empty());
    for table in &mut all {
        table.remove(1);
    }
    all
}

/// Все клетки десяти таблиц, как они стоят в A10: таблица, строка, столбец.
fn document() -> BTreeSet<[String; 3]> {
    let mut all = BTreeSet::new();
    let mut add = |table: &str, row: &str, column: &str| {
        let cell = [table, row, column].map(str::to_owned);
        assert!(all.insert(cell), "две клетки {table} · {row} · {column}");
    };
    let one = |anchor: &str| {
        let [table] = &tables(anchor)[..] else {
            panic!("в разделе {anchor} не одна таблица");
        };
        table.clone()
    };
    let square = |table: &[Vec<String>], name: &str, add: &mut dyn FnMut(&str, &str, &str)| {
        for row in &table[1..] {
            for (column, _) in table[0].iter().zip(row).skip(1) {
                add(name, &row[0], column);
            }
        }
    };
    for anchor in ["recognition", "deadline", "slice"] {
        for row in &one(anchor)[1..] {
            add(anchor, &row[0], "-");
        }
    }
    for anchor in ["check", "intake"] {
        for row in &one(anchor)[1..] {
            add(anchor, &format!("{} · {}", row[0], row[1]), "-");
        }
    }
    for row in &one("limits")[1..] {
        for column in ["выполнено", "нарушено"] {
            add("limits", &format!("{} · {}", row[0], row[1]), column);
        }
    }
    let status =
        "Новый ключ S создаёт запись с ответом PENDING, COMMIT, ABORT или «X не привязана»";
    assert!(section(A10, "intake").contains(status));
    assert!(section(A10, "intake").contains("Повтор S возвращает записанный ответ"));
    for row in ["PENDING", "COMMIT", "ABORT", "X не привязана", "повтор S"] {
        add("intake", &format!("статус · {row}"), "-");
    }
    for anchor in ["decider", "sender"] {
        square(&one(anchor), anchor, &mut add);
    }
    let [transitions, postings] = &tables("participant")[..] else {
        panic!("у участников две таблицы");
    };
    square(transitions, "participant", &mut add);
    square(postings, "проводки", &mut add);
    for line in section(A10, "impossible").lines() {
        if let Some(set) = line.strip_prefix("- ") {
            add("impossible", set.strip_suffix('.').unwrap(), "-");
        }
    }
    all
}

/// Клетка по одной роли, без ведущего: то, до чего прогон не доходит.
fn alone(role: &str, row: &str) -> Cell {
    if let Some(said) = role.strip_prefix("K: ") {
        let (steps, _) = walk(&text("COMMIT"));
        let Message::Request { request, .. } = &steps[0].sent[0].message else {
            panic!("первый шаг — подача");
        };
        let mut k = second(request, false);
        let number = |n| Number::new(n).unwrap();
        let mut cell = None;
        for word in said.split(' ') {
            let parts: Vec<_> = word.split(':').collect();
            let heard = match parts[..] {
                ["TIMEOUT"] => Heard::Timeout,
                ["APPLIED", side, outcome] => Heard::Side {
                    side: Label::new(side).unwrap(),
                    applied: Some(Outcome::from_code(outcome).unwrap()),
                },
                [answer, ref height @ ..] => Heard::Decider {
                    answer: event::answer(answer).unwrap(),
                    height: Height(number(height.first().map_or(40, |h| h.parse().unwrap()))),
                    map: number(5),
                },
                [] => unreachable!(),
            };
            cell = sender_cell(&mut k, heard, "A", Height(number(50))).0;
        }
        return cell.unwrap();
    }
    // У участника записей ещё нет, а X он называет сам: ведущий его здесь не вызывает.
    let x = OpId(Label::new("X1").unwrap());
    let event = match row {
        "Истекло местное время" => participant::Event::Timeout(x),
        "Перезапуск" => participant::Event::Restart(x),
        _ => panic!("{row}: эту клетку исполняет прогон"),
    };
    let input = read(&text("COMMIT"));
    let free = if role == "A" { input.a } else { input.b };
    let ledger = Ledger::participant(Label::new(role).unwrap(), free, true).unwrap();
    let step = participant::step(&ledger, event).unwrap();
    assert_eq!((step.record, step.send.len()), (None, 0));
    ["participant", row, "Нет записей", role, "-"].map(str::to_owned)
}

/// AC-1, AC-2, AC-3.
#[test]
fn every_cell_of_a10_is_executed() {
    let document = document();
    let runs = rows(RUNS).map(|[name, _, _, _, _, _, _]| (name, text(name)));
    let runs: BTreeMap<_, _> = runs.collect();
    assert_eq!(
        runs.len(),
        RUNS.lines().count(),
        "два прогона с одним именем"
    );
    let mut derived = BTreeMap::new();
    for (name, text) in &runs {
        let run = run(text, Mode::Replay);
        assert_eq!(run.verdict, Verdict::Passed, "{name}: {}", last(&run));
        derived.insert(*name, derive(text));
    }
    let key = |table: &str, row: &str, column: &str| [table, row, column].map(str::to_owned);
    // Чем исполнена каждая клетка.
    let mut executed: BTreeMap<[String; 3], BTreeSet<&str>> = BTreeMap::new();
    let (mut used, mut lines) = (BTreeSet::new(), BTreeSet::new());
    for (table, list) in LIST {
        for line @ [row, column, what, effect, by] in rows(list) {
            let shown = format!("{table} · {row} · {column} · {what}: {effect}; {by}");
            assert!(line.iter().all(|part| !part.is_empty()), "пусто: {shown}");
            assert!(
                lines.insert((table, [row, column, what, effect])),
                "дважды: {shown}"
            );
            let cell = [table, row, column, what, effect].map(str::to_owned);
            let kind = if let Some(role) = by.strip_prefix("роль ") {
                assert_eq!(alone(role, row), cell, "{shown}");
                // Тест роли допустим только там, куда прогон не доходит.
                let reached = |seen: &Cell| seen[..4] == cell[..4];
                assert!(
                    !derived.values().flatten().any(reached),
                    "есть прогон: {shown}"
                );
                "роль"
            } else {
                let seen = derived
                    .get(by)
                    .unwrap_or_else(|| panic!("нет прогона: {shown}"));
                assert!(seen.contains(&cell), "прогон не исполнил: {shown}");
                used.insert(by);
                "прогон"
            };
            println!("{shown}");
            executed
                .entry(key(table, row, column))
                .or_default()
                .insert(kind);
        }
    }
    for name in runs.keys() {
        assert!(used.contains(name), "прогон {name} ничего не исполняет");
    }
    for [role, row, column, world, inject, expected] in rows(CELLS) {
        let (table, to) = match role {
            "D" => ("decider", "D"),
            "K" => ("sender", "K"),
            _ => (
                "participant",
                inject
                    .split_once(" to=")
                    .unwrap()
                    .1
                    .split_once(' ')
                    .unwrap()
                    .0,
            ),
        };
        let expect = format!("expect stop={to} cell={expected}\n");
        let cells = derive(&cells::text(
            world,
            &[&format!("inject {inject}\n"), &expect],
        ));
        let stopped = cells.iter().rfind(|cell| cell[4] == "остановка").unwrap();
        assert_eq!(stopped[..3], key(table, row, column), "{inject}");
        println!("{}; {world}, {inject}", stopped.join(" · "));
        executed
            .entry(key(table, row, column))
            .or_default()
            .insert("прогон");
    }
    for row in cells::without_evidence() {
        executed
            .entry(key("decider", row, "COMMIT"))
            .or_default()
            .insert("роль");
    }
    for [set, world, inject, _] in rows(SETS) {
        println!(
            "impossible · {set}; {world}, {inject}; {}",
            last(&cells::named_set(world, inject))
        );
        executed
            .entry(key("impossible", set, "-"))
            .or_default()
            .insert("прогон");
    }

    let mut out = BTreeSet::new();
    for [table, row, reason] in rows(OUT) {
        assert!(
            section(A19, "p0-out").contains(&format!("\n| {reason}")),
            "{reason}"
        );
        let fits = |cell: &&[String; 3]| cell[0] == table && cell[1].starts_with(row);
        let cells: Vec<_> = document.iter().filter(fits).cloned().collect();
        assert!(!cells.is_empty(), "нет строки {table} · {row}");
        for cell in cells {
            assert!(
                !executed.contains_key(&cell),
                "исключена и исполнена: {cell:?}"
            );
            println!("{}; исключена: {reason}", cell.join(" · "));
            assert!(out.insert(cell), "исключена дважды");
        }
    }
    let listed: BTreeSet<_> = executed.keys().chain(&out).cloned().collect();
    let empty: Vec<_> = document.difference(&listed).collect();
    let extra: Vec<_> = listed.difference(&document).collect();
    assert!(empty.is_empty(), "пустые клетки: {empty:#?}");
    assert!(extra.is_empty(), "в A10 таких клеток нет: {extra:#?}");

    // Клетку участников исполняет каждая сторона.
    for cell in document.iter().filter(|cell| cell[0] == "participant") {
        for side in ["A", "B"] {
            let own = |(table, line): &(&&str, [&str; 4])| {
                **table == "participant" && line[..2] == cell[1..] && line[2] == side
            };
            let stop = |[role, row, column, _, inject, _]: [&str; 6]| {
                role == "A и B"
                    && [row, column] == cell[1..]
                    && inject.contains(&format!(" to={side} "))
            };
            assert!(
                lines.iter().any(own) || rows(CELLS).any(stop),
                "{cell:?}: нет стороны {side}"
            );
        }
    }

    let of = |table: &'static str| executed.iter().filter(move |(cell, _)| cell[0] == table);
    let (mut all, mut by_role) = (0, 0);
    for (table, inside, outside) in COUNTS {
        let roles = of(table).filter(|(_, by)| !by.contains("прогон")).count();
        let seen = (
            of(table).count(),
            out.iter().filter(|cell| cell[0] == table).count(),
        );
        println!(
            "{table}: в P0 {}, тестом роли {roles}, исключено {}",
            seen.0, seen.1
        );
        assert_eq!(seen, (inside, outside), "{table}");
        (all, by_role) = (all + seen.0, by_role + roles);
    }
    println!(
        "Клетки A10: в P0 {all}, прогоном {}, тестом роли {by_role}, исключено {}, пустых 0",
        all - by_role,
        out.len()
    );
    // Строка списка на каждое содержание: пропавшее содержание клетку не опустошит.
    assert_eq!((all, lines.len()), (166, 208));
}

/// Шаг роли, которая стоит, клеткой не считается: пустой, он сошёл бы за «ожидание».
#[test]
fn a_standing_role_executes_nothing() {
    let run = text("COMMIT").replace(
        "expect ",
        "decision key=PREPARE:D:A:X1:1 lost=0 delay=1 copy=5\n\
         fault stop=A record=1 point=4 for=9\nexpect ",
    );
    let (steps, _) = walk(&run);
    let kinds = steps.iter().filter(|step| step.event.target() == Party::A);
    let kinds: Vec<_> = kinds.map(|step| step.event.name()).collect();
    assert_eq!(kinds[..3], ["PREPARE", "PREPARE", "RESTART"]);
    let cells = derive(&run);
    let own = cells.iter().find(|c| c[0] == "participant" && c[3] == "A");
    assert_eq!(own.unwrap()[1..], ["Перезапуск", "Готов", "A", "QUERY→D"]);
}
