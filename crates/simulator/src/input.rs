//! Вход прогона: docs/d4/a19-verification.md#input. Форма строк: docs/d4/a19-verification.md#trace.
//! Принимают только ту запись, которую даёт [`Input::to_text`]: ничего не исправляют.

use crate::model::{Fate, MessageKey, Operation, Party, QuorumLoss, Role, RoleStop, StopAt};
use std::collections::BTreeSet;
use types::{Amount, Code, Expiry, Height, Label, Number, OpId, Outcome, Profile, Tick};

/// Высоты D.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heights {
    /// По расписанию Y1.
    Y1,
    None,
    /// Такт и названная высота.
    Pairs(Vec<(Tick, Height)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Request {
        amount: Amount,
        fee: Amount,
        fee_base: Amount,
    },
    Status,
}

/// Дополнительный запрос K: строка `request`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraRequest {
    pub tick: Tick,
    pub ask: Ask,
    pub key: Label,
    pub x: OpId,
    pub map: Number,
    /// Есть ли разрешение.
    pub authorized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Stop(RoleStop),
    /// Всё, что отправлено с такта `since` и раньше такта `until`, теряется.
    Channel {
        from: Party,
        to: Party,
        since: Tick,
        until: Tick,
    },
    Quorum(QuorumLoss),
    /// Остановка всего процесса на шаге с этим номером.
    Process(u64),
}

/// Намеренная подача. Тело разбирает тот, кто её исполняет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inject {
    pub tick: Tick,
    pub to: Party,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    /// K молчит после ответа «X принята».
    pub silent_k: bool,
    /// Какое сообщение шага уходит в точке 5.
    pub point5: Option<MessageKey>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expect {
    Result {
        x: OpId,
        result: Outcome,
        a: Amount,
        b: Amount,
        /// Число записей A, B и D.
        records: [u64; 3],
    },
    /// Ответ на строку `request` с этим номером, от 1. `None` — ответа не должно быть.
    RequestReply {
        request: usize,
        reply: Option<Label>,
    },
    OpReply {
        x: OpId,
        reply: Option<Label>,
    },
    /// Намеренная остановка. Имена клеток задаёт тот, кто их проверяет.
    Stop {
        role: Party,
        cell: String,
    },
    /// Код проверки.
    Code(Label),
    /// Каждая X закрыта у всех ролей, остатки сверяет REF.
    AllClosed,
}

/// Вход прогона. `trace_v` равен 1, очередь Y1: других значений нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub scenario: Label,
    pub profile: Profile,
    pub seed: Option<u64>,
    pub a: Amount,
    pub b: Amount,
    pub height: Height,
    /// Права, которые не принимают зачисления.
    pub no_credit: Vec<Role>,
    pub heights: Heights,
    pub ops: Vec<Operation>,
    pub requests: Vec<ExtraRequest>,
    pub decisions: Vec<(MessageKey, Fate)>,
    pub faults: Vec<Fault>,
    pub injects: Vec<Inject>,
    pub control: Option<Control>,
    pub expects: Vec<Expect>,
    pub max_steps: u64,
    pub max_ticks: u64,
}

/// Причина, по которой вход не принят.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Нет обязательного поля или обязательной строки.
    Missing(&'static str),
    /// Имя поля или строки неизвестно.
    Unknown(String),
    /// Второе поле в строке, вторая единственная строка, вторая X или второй ключ решения.
    Repeated(&'static str),
    /// `trace_v` не равен 1.
    Version,
    /// Неверное значение поля.
    Value(&'static str),
    /// Другой порядок полей или строк.
    Order,
    /// Лишний пробел, пустая строка, табуляция или иной пробельный знак.
    Space,
    LeadingZero,
    /// CR в тексте.
    Cr,
    NoLastLf,
    /// Профиль M2 появится вместе с заказом.
    ProfileM2,
    /// Ссылка на X, которой нет в `op`.
    UnknownOp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputError {
    /// Номер строки с 1. 0 — отказ относится ко всему тексту.
    pub line: usize,
    pub refusal: Refusal,
}

/// Виды строк в порядке таблицы #input. Строка `trace_v` несёт ещё `scenario`, `profile`, `queue` и `seed`.
const KINDS: [&str; 11] = [
    "trace_v", "start", "height", "op", "request", "decision", "fault", "inject", "control",
    "expect", "limit",
];
const SINGLE: [&str; 5] = ["trace_v", "start", "height", "control", "limit"];

impl Input {
    pub fn read(text: &str) -> Result<Self, InputError> {
        let whole = |refusal| InputError { line: 0, refusal };
        if text.contains('\r') {
            return Err(whole(Refusal::Cr));
        }
        let odd = |c: char| c != ' ' && c != '\n' && (c.is_whitespace() || c.is_control());
        if text.contains(odd) {
            return Err(whole(Refusal::Space));
        }
        let body = text
            .strip_suffix('\n')
            .ok_or_else(|| whole(Refusal::NoLastLf))?;
        let mut lines = body.split('\n').zip(1..).map(|(text, line)| {
            let words: Vec<_> = text.split(' ').collect();
            if words.contains(&"") {
                let refusal = Refusal::Space;
                Err(InputError { line, refusal })
            } else {
                Ok((words, line))
            }
        });

        // `split` даёт хотя бы один кусок, поэтому первая строка есть всегда.
        let (first, _) = lines.next().ok_or_else(|| whole(Refusal::NoLastLf))??;
        let mut draft = header(&first).map_err(|refusal| InputError { line: 1, refusal })?;
        let mut seen = [false; KINDS.len()];
        let mut last = 0;
        seen[0] = true;
        for next in lines {
            let (words, line) = next?;
            let fail = |refusal| InputError { line, refusal };
            let kind = match words.iter().any(|w| w.starts_with("trace_v=")) {
                true => "trace_v",
                false => words[0],
            };
            let rank = KINDS
                .iter()
                .position(|k| *k == kind)
                .ok_or_else(|| fail(Refusal::Unknown(kind.to_owned())))?;
            if seen[rank] && SINGLE.contains(&KINDS[rank]) {
                return Err(fail(Refusal::Repeated(KINDS[rank])));
            }
            if rank < last {
                return Err(fail(Refusal::Order));
            }
            seen[rank] = true;
            last = rank;
            draft.line(KINDS[rank], &words[1..]).map_err(fail)?;
        }
        draft.finish().map_err(whole)
    }

    pub fn to_text(&self) -> String {
        let seed = self.seed.map_or("-".into(), |seed| seed.to_string());
        let profile = match self.profile {
            Profile::M1 => "M1",
            Profile::M3 => "M3",
        };
        let mut lines = vec![format!(
            "trace_v=1 scenario={} profile={profile} queue=Y1 seed={seed}",
            self.scenario.as_str()
        )];
        let no_credit: Vec<_> = self.no_credit.iter().map(|r| r.code()).collect();
        lines.push(format!(
            "start A={} B={} h={} nocredit={}",
            self.a.units(),
            self.b.units(),
            self.height.0.get(),
            if no_credit.is_empty() {
                "-".into()
            } else {
                no_credit.join(",")
            }
        ));
        lines.push(match &self.heights {
            Heights::Y1 => "height Y1".into(),
            Heights::None => "height none".into(),
            Heights::Pairs(pairs) => {
                let pairs: Vec<_> = pairs
                    .iter()
                    .map(|(t, h)| format!("{}:{}", t.0.get(), h.0.get()))
                    .collect();
                format!("height {}", pairs.join(","))
            }
        });
        lines.extend(self.ops.iter().map(|op| {
            format!(
                "op X={} from={} to={} m={} fee={} fee_base={} fee_limit={} T={} replay_key={} tick={}",
                op.x.0.as_str(),
                op.from.code(),
                op.to.code(),
                op.amount.units(),
                op.fee.units(),
                op.fee_base.units(),
                op.fee_limit.units(),
                op.expiry.height().0.get(),
                op.replay_key.as_str(),
                op.tick.0.get()
            )
        }));
        lines.extend(self.requests.iter().map(|r| {
            let (method, m, fee, fee_base) = match r.ask {
                Ask::Request {
                    amount,
                    fee,
                    fee_base,
                } => (
                    "REQUEST",
                    amount.units().to_string(),
                    fee.units().to_string(),
                    fee_base.units().to_string(),
                ),
                Ask::Status => ("STATUS", "-".into(), "-".into(), "-".into()),
            };
            format!(
                "request tick={} method={method} key={} X={} m={m} map={} auth={} fee={fee} fee_base={fee_base}",
                r.tick.0.get(),
                r.key.as_str(),
                r.x.0.as_str(),
                r.map.get(),
                u8::from(r.authorized)
            )
        }));
        lines.extend(self.decisions.iter().map(|(key, fate)| {
            format!(
                "decision key={} lost={} delay={} copy={}",
                write_key(key),
                u8::from(fate.lost),
                fate.delay,
                fate.copy.map_or("-".into(), |delay| delay.to_string())
            )
        }));
        lines.extend(self.faults.iter().map(|fault| match *fault {
            Fault::Stop(stop) => {
                let at = match stop.at {
                    StopAt::Event(n) => format!("event={n}"),
                    StopAt::Record(n) => format!("record={n}"),
                };
                format!(
                    "fault stop={} {at} point={} for={}",
                    stop.role.code(),
                    stop.point,
                    stop.duration
                )
            }
            Fault::Channel {
                from,
                to,
                since,
                until,
            } => format!(
                "fault channel={}:{} from={} to={}",
                from.code(),
                to.code(),
                since.0.get(),
                until.0.get()
            ),
            Fault::Quorum(loss) => format!(
                "fault quorum=D from={} to={}",
                loss.from.0.get(),
                loss.until.0.get()
            ),
            Fault::Process(step) => format!("fault process={step}"),
        }));
        lines.extend(self.injects.iter().map(|inject| {
            format!(
                "inject tick={} to={} body={}",
                inject.tick.0.get(),
                inject.to.code(),
                inject.body
            )
        }));
        if let Some(control) = &self.control {
            let mut line = String::from("control");
            if control.silent_k {
                line += " silent=K";
            }
            if let Some(key) = &control.point5 {
                line += &format!(" point5={}", write_key(key));
            }
            lines.push(line);
        }
        lines.extend(self.expects.iter().map(write_expect));
        lines.push(format!(
            "limit steps={} ticks={}",
            self.max_steps, self.max_ticks
        ));
        lines.join("\n") + "\n"
    }
}

pub(crate) fn write_key(key: &MessageKey) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        key.kind.as_str(),
        key.from.code(),
        key.to.code(),
        key.x.0.as_str(),
        key.number
    )
}

fn write_expect(expect: &Expect) -> String {
    let reply = |reply: &Option<Label>| reply.as_ref().map_or("-", Label::as_str).to_owned();
    match expect {
        Expect::Result {
            x,
            result,
            a,
            b,
            records: [ra, rb, rd],
        } => format!(
            "expect X={} result={} A={} B={} records={ra}/{rb}/{rd}",
            x.0.as_str(),
            result.code(),
            a.units(),
            b.units()
        ),
        Expect::RequestReply { request, reply: r } => {
            format!("expect request={request} reply={}", reply(r))
        }
        Expect::OpReply { x, reply: r } => {
            format!("expect op={} reply={}", x.0.as_str(), reply(r))
        }
        Expect::Stop { role, cell } => format!("expect stop={} cell={cell}", role.code()),
        Expect::Code(code) => format!("expect code={}", code.as_str()),
        Expect::AllClosed => "expect closed=ALL".into(),
    }
}

/// Прочитанное до конца текста: обязательные одиночные строки ещё могут отсутствовать.
struct Draft {
    scenario: Label,
    profile: Profile,
    seed: Option<u64>,
    start: Option<(Amount, Amount, Height, Vec<Role>)>,
    heights: Option<Heights>,
    ops: Vec<Operation>,
    requests: Vec<ExtraRequest>,
    decisions: Vec<(MessageKey, Fate)>,
    /// Только для поиска повтора ключа.
    keys: BTreeSet<MessageKey>,
    faults: Vec<Fault>,
    injects: Vec<Inject>,
    control: Option<Control>,
    expects: Vec<Expect>,
    limit: Option<(u64, u64)>,
}

fn header(words: &[&str]) -> Result<Draft, Refusal> {
    let version = words.iter().find_map(|w| w.strip_prefix("trace_v="));
    // Версия первой: у неизвестной версии остальные поля могут быть другими.
    match version {
        None => return Err(Refusal::Missing("trace_v")),
        Some("1") => {}
        Some(_) => return Err(Refusal::Version),
    }
    let [_, scenario, profile, queue, seed] =
        fields(words, ["trace_v", "scenario", "profile", "queue", "seed"])?;
    let profile = match profile {
        "M1" => Profile::M1,
        "M3" => Profile::M3,
        "M2" => return Err(Refusal::ProfileM2),
        _ => return Err(Refusal::Value("profile")),
    };
    if queue != "Y1" {
        return Err(Refusal::Value("queue"));
    }
    Ok(Draft {
        scenario: label(scenario, "scenario")?,
        profile,
        seed: match seed {
            "-" => None,
            _ => Some(natural(seed, "seed")?),
        },
        start: None,
        heights: None,
        ops: Vec::new(),
        requests: Vec::new(),
        decisions: Vec::new(),
        keys: BTreeSet::new(),
        faults: Vec::new(),
        injects: Vec::new(),
        control: None,
        expects: Vec::new(),
        limit: None,
    })
}

impl Draft {
    /// Строка после первой. `words` — без слова вида.
    fn line(&mut self, kind: &str, words: &[&str]) -> Result<(), Refusal> {
        match kind {
            "start" => {
                let [a, b, h, no_credit] = fields(words, ["A", "B", "h", "nocredit"])?;
                let mut rights = Vec::new();
                if no_credit != "-" {
                    for right in no_credit.split(',') {
                        let right = side(right, "nocredit")?;
                        // Порядок формы один: повтор и `B,A` не проходят.
                        if rights.last().is_some_and(|last| *last >= right) {
                            return Err(Refusal::Value("nocredit"));
                        }
                        rights.push(right);
                    }
                }
                let height = Height(bounded(h, "h")?);
                self.start = Some((self.amount(a, "A")?, self.amount(b, "B")?, height, rights));
            }
            "height" => self.heights = Some(heights(words)?),
            "op" => {
                let op = self.operation(words)?;
                if self.ops.iter().any(|other| other.x == op.x) {
                    return Err(Refusal::Repeated("X"));
                }
                self.ops.push(op);
            }
            "request" => {
                let request = self.request(words)?;
                self.requests.push(request);
            }
            "decision" => {
                let [key, lost, delay, copy] = fields(words, ["key", "lost", "delay", "copy"])?;
                let key = message_key(key, "key")?;
                let fate = Fate {
                    lost: flag(lost, "lost")?,
                    delay: positive(delay, "delay")?,
                    copy: match copy {
                        "-" => None,
                        _ => Some(positive(copy, "copy")?),
                    },
                };
                if !self.keys.insert(key.clone()) {
                    return Err(Refusal::Repeated("key"));
                }
                self.decisions.push((key, fate));
            }
            "fault" => self.faults.push(fault(words)?),
            "inject" => {
                let [tick, to, body] = fields(words, ["tick", "to", "body"])?;
                if body.is_empty() {
                    return Err(Refusal::Value("body"));
                }
                self.injects.push(Inject {
                    tick: Tick(bounded(tick, "tick")?),
                    to: code(to, "to")?,
                    body: body.to_owned(),
                });
            }
            "control" => self.control = Some(control(words)?),
            "expect" => {
                let expect = self.expect(words)?;
                self.expects.push(expect);
            }
            // Остался только `limit`: `trace_v` читает `header`, чужой вид отсеян по `KINDS`.
            _ => {
                let [steps, ticks] = fields(words, ["steps", "ticks"])?;
                self.limit = Some((
                    bounded(steps, "steps")?.get(),
                    bounded(ticks, "ticks")?.get(),
                ));
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<Input, Refusal> {
        let (a, b, height, no_credit) = self.start.ok_or(Refusal::Missing("start"))?;
        let heights = self.heights.ok_or(Refusal::Missing("height"))?;
        if self.ops.is_empty() {
            return Err(Refusal::Missing("op"));
        }
        if self.expects.is_empty() {
            return Err(Refusal::Missing("expect"));
        }
        let (max_steps, max_ticks) = self.limit.ok_or(Refusal::Missing("limit"))?;
        Ok(Input {
            scenario: self.scenario,
            profile: self.profile,
            seed: self.seed,
            a,
            b,
            height,
            no_credit,
            heights,
            ops: self.ops,
            requests: self.requests,
            decisions: self.decisions,
            faults: self.faults,
            injects: self.injects,
            control: self.control,
            expects: self.expects,
            max_steps,
            max_ticks,
        })
    }

    fn amount(&self, text: &str, name: &'static str) -> Result<Amount, Refusal> {
        Amount::new(self.profile, natural(text, name)?).map_err(|_| Refusal::Value(name))
    }

    /// База — часть комиссии: docs/d2/records.md, «Комиссия в привязке».
    fn fees(&self, fee: &str, base: &str) -> Result<(Amount, Amount), Refusal> {
        let (fee, base) = (self.fee(fee, "fee")?, self.fee(base, "fee_base")?);
        if base.units() > fee.units() {
            return Err(Refusal::Value("fee_base"));
        }
        Ok((fee, base))
    }

    /// `fee` или `fee_base`: в M1 комиссии нет.
    fn fee(&self, text: &str, name: &'static str) -> Result<Amount, Refusal> {
        let fee = self.amount(text, name)?;
        if self.profile == Profile::M1 && fee.units() != 0 {
            return Err(Refusal::Value(name));
        }
        Ok(fee)
    }

    /// Ссылка на X из строк `op`.
    fn known(&self, text: &str, name: &'static str) -> Result<OpId, Refusal> {
        let x = OpId(label(text, name)?);
        if self.ops.iter().any(|op| op.x == x) {
            Ok(x)
        } else {
            Err(Refusal::UnknownOp)
        }
    }

    fn operation(&self, words: &[&str]) -> Result<Operation, Refusal> {
        let [
            x,
            from,
            to,
            m,
            fee,
            fee_base,
            fee_limit,
            t,
            replay_key,
            tick,
        ] = fields(
            words,
            [
                "X",
                "from",
                "to",
                "m",
                "fee",
                "fee_base",
                "fee_limit",
                "T",
                "replay_key",
                "tick",
            ],
        )?;
        let amount = self.amount(m, "m")?;
        if amount.units() == 0 {
            return Err(Refusal::Value("m"));
        }
        let (fee, fee_base) = self.fees(fee, fee_base)?;
        Ok(Operation {
            x: OpId(label(x, "X")?),
            from: side(from, "from")?,
            to: side(to, "to")?,
            amount,
            fee,
            fee_base,
            fee_limit: self.amount(fee_limit, "fee_limit")?,
            expiry: Expiry::new(Height(bounded(t, "T")?)).map_err(|_| Refusal::Value("T"))?,
            replay_key: label(replay_key, "replay_key")?,
            tick: Tick(bounded(tick, "tick")?),
        })
    }

    fn request(&self, words: &[&str]) -> Result<ExtraRequest, Refusal> {
        let [tick, method, key, x, m, map, auth, fee, fee_base] = fields(
            words,
            [
                "tick", "method", "key", "X", "m", "map", "auth", "fee", "fee_base",
            ],
        )?;
        let ask = match method {
            "REQUEST" => {
                let amount = self.amount(m, "m")?;
                if amount.units() == 0 {
                    return Err(Refusal::Value("m"));
                }
                let (fee, fee_base) = self.fees(fee, fee_base)?;
                Ask::Request {
                    amount,
                    fee,
                    fee_base,
                }
            }
            "STATUS" => {
                for (value, name) in [(m, "m"), (fee, "fee"), (fee_base, "fee_base")] {
                    if value != "-" {
                        return Err(Refusal::Value(name));
                    }
                }
                Ask::Status
            }
            _ => return Err(Refusal::Value("method")),
        };
        Ok(ExtraRequest {
            tick: Tick(bounded(tick, "tick")?),
            ask,
            key: label(key, "key")?,
            x: self.known(x, "X")?,
            map: bounded(map, "map")?,
            authorized: flag(auth, "auth")?,
        })
    }

    fn expect(&self, words: &[&str]) -> Result<Expect, Refusal> {
        let reply = |text| match text {
            "-" => Ok(None),
            _ => label(text, "reply").map(Some),
        };
        Ok(if has(words, "request") {
            let [request, r] = fields(words, ["request", "reply"])?;
            let request = usize::try_from(positive(request, "request")?)
                .ok()
                .filter(|n| *n <= self.requests.len())
                .ok_or(Refusal::Value("request"))?;
            Expect::RequestReply {
                request,
                reply: reply(r)?,
            }
        } else if has(words, "op") {
            let [x, r] = fields(words, ["op", "reply"])?;
            Expect::OpReply {
                x: self.known(x, "op")?,
                reply: reply(r)?,
            }
        } else if has(words, "stop") {
            let [role, cell] = fields(words, ["stop", "cell"])?;
            match cell.split_once(':') {
                Some((event, state)) if !event.is_empty() && !state.is_empty() => {}
                _ => return Err(Refusal::Value("cell")),
            }
            Expect::Stop {
                role: code(role, "stop")?,
                cell: cell.to_owned(),
            }
        } else if has(words, "code") {
            let [check] = fields(words, ["code"])?;
            Expect::Code(label(check, "code")?)
        } else if has(words, "closed") {
            let [closed] = fields(words, ["closed"])?;
            if closed != "ALL" {
                return Err(Refusal::Value("closed"));
            }
            Expect::AllClosed
        } else {
            let [x, result, a, b, records] = fields(words, ["X", "result", "A", "B", "records"])?;
            let records: Vec<_> = records
                .split('/')
                .map(|n| bounded(n, "records").map(Number::get))
                .collect::<Result<_, _>>()?;
            Expect::Result {
                x: self.known(x, "X")?,
                result: code(result, "result")?,
                a: self.amount(a, "A")?,
                b: self.amount(b, "B")?,
                records: records.try_into().map_err(|_| Refusal::Value("records"))?,
            }
        })
    }
}

fn heights(words: &[&str]) -> Result<Heights, Refusal> {
    match words {
        [] => Err(Refusal::Missing("height")),
        ["Y1"] => Ok(Heights::Y1),
        ["none"] => Ok(Heights::None),
        [pairs] => pairs
            .split(',')
            .map(|pair| {
                let (tick, height) = pair.split_once(':').ok_or(Refusal::Value("height"))?;
                Ok((
                    Tick(bounded(tick, "height")?),
                    Height(bounded(height, "height")?),
                ))
            })
            .collect::<Result<_, _>>()
            .map(Heights::Pairs),
        [_, extra, ..] => Err(Refusal::Unknown((*extra).to_owned())),
    }
}

fn fault(words: &[&str]) -> Result<Fault, Refusal> {
    Ok(if has(words, "channel") {
        let [ends, since, until] = fields(words, ["channel", "from", "to"])?;
        let (from, to) = ends.split_once(':').ok_or(Refusal::Value("channel"))?;
        let (since, until) = interval(since, until)?;
        Fault::Channel {
            from: code(from, "channel")?,
            to: code(to, "channel")?,
            since,
            until,
        }
    } else if has(words, "quorum") {
        let [role, from, until] = fields(words, ["quorum", "from", "to"])?;
        if role != "D" {
            return Err(Refusal::Value("quorum"));
        }
        let (from, until) = interval(from, until)?;
        Fault::Quorum(QuorumLoss { from, until })
    } else if has(words, "process") {
        let [step] = fields(words, ["process"])?;
        Fault::Process(positive(step, "process")?)
    } else {
        let at = if has(words, "record") {
            "record"
        } else {
            "event"
        };
        let [role, n, point, duration] = fields(words, ["stop", at, "point", "for"])?;
        let n = positive(n, at)?;
        Fault::Stop(RoleStop {
            role: code(role, "stop")?,
            at: if at == "record" {
                StopAt::Record(n)
            } else {
                StopAt::Event(n)
            },
            point: u8::try_from(positive(point, "point")?)
                .ok()
                .filter(|p| *p <= 5)
                .ok_or(Refusal::Value("point"))?,
            duration: positive(duration, "for")?,
        })
    })
}

/// Такты «от» и «до» отказа: «до» позже «от».
fn interval(from: &str, to: &str) -> Result<(Tick, Tick), Refusal> {
    let (from, to) = (Tick(bounded(from, "from")?), Tick(bounded(to, "to")?));
    if from < to {
        Ok((from, to))
    } else {
        Err(Refusal::Value("to"))
    }
}

fn control(words: &[&str]) -> Result<Control, Refusal> {
    let (silent, point5) = match (has(words, "silent"), has(words, "point5")) {
        (true, true) => {
            let [silent, point5] = fields(words, ["silent", "point5"])?;
            (Some(silent), Some(point5))
        }
        (false, true) => {
            let [point5] = fields(words, ["point5"])?;
            (None, Some(point5))
        }
        _ => {
            let [silent] = fields(words, ["silent"])?;
            (Some(silent), None)
        }
    };
    if silent.is_some_and(|role| role != "K") {
        return Err(Refusal::Value("silent"));
    }
    Ok(Control {
        silent_k: silent.is_some(),
        point5: point5.map(|key| message_key(key, "point5")).transpose()?,
    })
}

fn message_key(text: &str, name: &'static str) -> Result<MessageKey, Refusal> {
    let parts: Vec<_> = text.split(':').collect();
    let [kind, from, to, x, number] = parts[..] else {
        return Err(Refusal::Value(name));
    };
    Ok(MessageKey {
        kind: label(kind, name)?,
        from: code(from, name)?,
        to: code(to, name)?,
        x: OpId(label(x, name)?),
        number: positive(number, name)?,
    })
}

fn has(words: &[&str], name: &str) -> bool {
    words
        .iter()
        .any(|w| w.split_once('=').is_some_and(|(n, _)| n == name))
}

/// Значения полей строки. Набор имён и их порядок должны совпасть с `names`.
fn fields<'a, const N: usize>(
    words: &[&'a str],
    names: [&'static str; N],
) -> Result<[&'a str; N], Refusal> {
    let mut values = [None; N];
    let mut ordered = true;
    for (i, word) in words.iter().enumerate() {
        let (name, value) = word.split_once('=').unwrap_or((word, ""));
        let slot = names
            .iter()
            .position(|n| *n == name)
            .ok_or_else(|| Refusal::Unknown(name.to_owned()))?;
        if values[slot].replace(value).is_some() {
            return Err(Refusal::Repeated(names[slot]));
        }
        ordered &= slot == i;
    }
    let mut found = [""; N];
    for (i, value) in values.into_iter().enumerate() {
        found[i] = value.ok_or(Refusal::Missing(names[i]))?;
    }
    if ordered {
        Ok(found)
    } else {
        Err(Refusal::Order)
    }
}

/// Целое без знака и ведущего нуля.
fn natural(text: &str, name: &'static str) -> Result<u64, Refusal> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refusal::Value(name));
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err(Refusal::LeadingZero);
    }
    text.parse().map_err(|_| Refusal::Value(name))
}

/// Целое не больше MAX.
pub(crate) fn bounded(text: &str, name: &'static str) -> Result<Number, Refusal> {
    Number::new(natural(text, name)?).map_err(|_| Refusal::Value(name))
}

pub(crate) fn positive(text: &str, name: &'static str) -> Result<u64, Refusal> {
    match bounded(text, name)?.get() {
        0 => Err(Refusal::Value(name)),
        n => Ok(n),
    }
}

pub(crate) fn label(text: &str, name: &'static str) -> Result<Label, Refusal> {
    Label::new(text).map_err(|_| Refusal::Value(name))
}

pub(crate) fn code<C: Code>(text: &str, name: &'static str) -> Result<C, Refusal> {
    C::from_code(text).map_err(|_| Refusal::Value(name))
}

/// Право с деньгами: A или B.
pub(crate) fn side(text: &str, name: &'static str) -> Result<Role, Refusal> {
    match code(text, name)? {
        Role::D => Err(Refusal::Value(name)),
        role => Ok(role),
    }
}

fn flag(text: &str, name: &'static str) -> Result<bool, Refusal> {
    match text {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(Refusal::Value(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Вход случая T02 из docs/d4/a19-verification.md#trace, без строк хода.
    const T02: &str = "\
trace_v=1 scenario=T02_COMMIT_A profile=M1 queue=Y1 seed=-
start A=100 B=7 h=40 nocredit=-
height none
op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0
decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=-
control silent=K
expect X=X1 result=COMMIT A=75 B=32 records=2/2/4
limit steps=5000 ticks=5000
";

    /// Все виды строк: docs/d4/a19-verification.md#trace.
    const ALL_KINDS: &str = "\
trace_v=1 scenario=ALL_KINDS profile=M3 queue=Y1 seed=417
start A=10000 B=700 h=40 nocredit=A,B
height 40:51,60:52
op X=X1 from=A to=B m=2500 fee=14 fee_base=11 fee_limit=15 T=50 replay_key=K1 tick=0
op X=X2 from=B to=A m=1 fee=14 fee_base=11 fee_limit=0 T=1 replay_key=K1 tick=7
request tick=3 method=REQUEST key=RX1 X=X1 m=2600 map=5 auth=1 fee=14 fee_base=11
request tick=4 method=STATUS key=S1 X=X2 m=- map=4 auth=0 fee=- fee_base=-
decision key=PREPARED:B:D:X1:2 lost=1 delay=3 copy=12
decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=-
fault stop=A event=6 point=5 for=33
fault stop=D record=2 point=1 for=3
fault channel=K:D from=0 to=60
fault quorum=D from=54 to=91
fault process=17
inject tick=5 to=K body=COMMIT:D:K:X1
control silent=K point5=COMMIT:D:B:X1:1
expect X=X1 result=ABORT A=10000 B=700 records=1/2/4
expect request=1 reply=IDEMPOTENCY_CONFLICT
expect request=2 reply=-
expect op=X2 reply=-
expect stop=K cell=COMMIT:сохранена
expect code=SET
expect closed=ALL
limit steps=5000 ticks=4000
";

    fn label(text: &str) -> Label {
        Label::new(text).unwrap()
    }

    fn number(value: u64) -> Number {
        Number::new(value).unwrap()
    }

    fn tick(value: u64) -> Tick {
        Tick(number(value))
    }

    fn m1(units: u64) -> Amount {
        Amount::new(Profile::M1, units).unwrap()
    }

    fn read(text: &str) -> Input {
        Input::read(text).unwrap_or_else(|e| panic!("{e:?} в\n{text}"))
    }

    /// Текст, в котором один раз заменили `from` на `to`.
    fn with(text: &str, from: &str, to: &str) -> String {
        assert!(text.contains(from), "нет {from:?}");
        text.replacen(from, to, 1)
    }

    fn check(base: &str, cases: &[(&str, &str, Refusal)]) {
        read(base);
        for (from, to, reason) in cases {
            let text = with(base, from, to);
            let got = Input::read(&text).map_err(|e| e.refusal);
            assert_eq!(got, Err(reason.clone()), "{text:?}");
        }
    }

    /// AC-1.
    #[test]
    fn every_field_of_the_t02_example_is_read() {
        let key = MessageKey {
            kind: label("COMMIT"),
            from: Party::D,
            to: Party::B,
            x: OpId(label("X1")),
            number: 1,
        };
        let expected = Input {
            scenario: label("T02_COMMIT_A"),
            profile: Profile::M1,
            seed: None,
            a: m1(100),
            b: m1(7),
            height: Height(number(40)),
            no_credit: vec![],
            heights: Heights::None,
            ops: vec![Operation {
                x: OpId(label("X1")),
                from: Role::A,
                to: Role::B,
                amount: m1(25),
                fee: m1(0),
                fee_base: m1(0),
                fee_limit: m1(0),
                expiry: Expiry::new(Height(number(50))).unwrap(),
                replay_key: label("K1"),
                tick: tick(0),
            }],
            requests: vec![],
            decisions: vec![(
                key,
                Fate {
                    lost: false,
                    delay: 2,
                    copy: None,
                },
            )],
            faults: vec![],
            injects: vec![],
            control: Some(Control {
                silent_k: true,
                point5: None,
            }),
            expects: vec![Expect::Result {
                x: OpId(label("X1")),
                result: Outcome::Commit,
                a: m1(75),
                b: m1(32),
                records: [2, 2, 4],
            }],
            max_steps: 5000,
            max_ticks: 5000,
        };
        assert_eq!(read(T02), expected);
    }

    /// AC-2, R-2: нет обязательного, имя неизвестно, версия не 1. Повтор поля — в тесте R-7.
    #[test]
    fn an_incomplete_input_is_refused_with_its_reason() {
        use Refusal::{Missing, Unknown, Version};
        check(
            T02,
            &[
                ("trace_v=1 ", "", Missing("trace_v")),
                (" scenario=T02_COMMIT_A", "", Missing("scenario")),
                (" profile=M1", "", Missing("profile")),
                (" queue=Y1", "", Missing("queue")),
                (" seed=-", "", Missing("seed")),
                ("start A=100 B=7 h=40 nocredit=-\n", "", Missing("start")),
                (" h=40", "", Missing("h")),
                ("height none\n", "", Missing("height")),
                ("height none", "height", Missing("height")),
                (" tick=0", "", Missing("tick")),
                (
                    "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n",
                    "",
                    Missing("expect"),
                ),
                ("limit steps=5000 ticks=5000\n", "", Missing("limit")),
                (" ticks=5000", "", Missing("ticks")),
                (" h=40", " h=40 zz=1", Unknown("zz".into())),
                ("height none", "height none x", Unknown("x".into())),
                ("control silent=K", "wait silent=K", Unknown("wait".into())),
                ("control silent=K", "control loud=K", Unknown("loud".into())),
                ("control silent=K", "control", Missing("silent")),
                ("trace_v=1", "trace_v=2", Version),
            ],
        );
        assert_eq!(
            Input::read("").map_err(|e| e.refusal),
            Err(Refusal::NoLastLf)
        );
    }

    /// AC-2, R-7: второе имя в строке, вторая единственная строка, второй ключ решения.
    #[test]
    fn a_repeat_is_refused() {
        use Refusal::Repeated;
        let start = "start A=100 B=7 h=40 nocredit=-\n";
        let limit = "limit steps=5000 ticks=5000\n";
        let header = T02.split_inclusive('\n').next().unwrap();
        let op = T02.split_inclusive('\n').nth(3).unwrap();
        check(
            T02,
            &[
                (" A=100", " A=100 A=100", Repeated("A")),
                (" seed=-", " seed=- seed=1", Repeated("seed")),
                (start, &start.repeat(2), Repeated("start")),
                (header, &header.repeat(2), Repeated("trace_v")),
                (
                    "height none\n",
                    "height none\nheight Y1\n",
                    Repeated("height"),
                ),
                (
                    "control silent=K\n",
                    "control silent=K\ncontrol silent=K\n",
                    Repeated("control"),
                ),
                (limit, &limit.repeat(2), Repeated("limit")),
                (op, &op.repeat(2), Repeated("X")),
                (
                    "control",
                    "decision key=COMMIT:D:B:X1:1 lost=1 delay=1 copy=-\ncontrol",
                    Repeated("key"),
                ),
            ],
        );
        // Единственная строка после строк другого вида — тоже повтор, а не порядок.
        check(
            T02,
            &[(limit, &format!("{limit}{start}"), Repeated("start"))],
        );
    }

    /// AC-2, R-8: неверное значение.
    #[test]
    fn a_wrong_value_is_refused_by_its_field() {
        use Refusal::Value;
        let cases: &[(&str, &str, &str)] = &[
            ("scenario=ALL_KINDS", "scenario=all", "scenario"),
            ("profile=M3", "profile=M4", "profile"),
            ("queue=Y1", "queue=Y2", "queue"),
            ("seed=417", "seed=+1", "seed"),
            (" A=10000", " A=1000000000000", "A"),
            (" B=700", " B=-", "B"),
            ("h=40", "h=x", "h"),
            ("nocredit=A,B", "nocredit=D", "nocredit"),
            ("nocredit=A,B", "nocredit=A,A", "nocredit"),
            // Права идут в порядке формы: `-`, `A`, `B`, `A,B`.
            ("nocredit=A,B", "nocredit=B,A", "nocredit"),
            ("height 40:51,60:52", "height -", "height"),
            ("height 40:51,60:52", "height 40:51,", "height"),
            ("op X=X1", "op X=x1", "X"),
            ("from=A", "from=D", "from"),
            ("to=B", "to=K", "to"),
            ("m=2500", "m=0", "m"),
            ("T=50", "T=0", "T"),
            ("replay_key=K1", "replay_key=", "replay_key"),
            ("method=REQUEST", "method=ASK", "method"),
            ("m=- map=4", "m=1 map=4", "m"),
            ("fee=- fee_base=-", "fee=0 fee_base=-", "fee"),
            ("m=2600", "m=0", "m"),
            ("auth=1", "auth=2", "auth"),
            ("key=PREPARED:B:D:X1:2", "key=PREPARED:B:D:X1", "key"),
            ("key=PREPARED:B:D:X1:2", "key=PREPARED:B:E:X1:2", "key"),
            ("key=PREPARED:B:D:X1:2", "key=PREPARED:B:D:X1:0", "key"),
            ("lost=1", "lost=yes", "lost"),
            ("delay=3", "delay=0", "delay"),
            ("copy=12", "copy=0", "copy"),
            ("stop=A event=6", "stop=K event=6", "stop"),
            ("event=6", "event=0", "event"),
            ("record=2", "record=0", "record"),
            ("point=5", "point=6", "point"),
            ("point=5", "point=0", "point"),
            ("for=33", "for=0", "for"),
            ("channel=K:D", "channel=K", "channel"),
            ("from=0 to=60", "from=60 to=60", "to"),
            ("quorum=D", "quorum=A", "quorum"),
            ("from=54 to=91", "from=91 to=54", "to"),
            ("process=17", "process=0", "process"),
            ("to=K body", "to=E body", "to"),
            ("body=COMMIT:D:K:X1", "body=", "body"),
            ("silent=K point5", "silent=D point5", "silent"),
            ("result=ABORT", "result=PENDING", "result"),
            ("records=1/2/4", "records=1/2", "records"),
            ("records=1/2/4", "records=1/2/4/1", "records"),
            ("request=1", "request=0", "request"),
            ("request=1", "request=3", "request"),
            ("reply=IDEMPOTENCY_CONFLICT", "reply=ok", "reply"),
            ("cell=COMMIT:сохранена", "cell=COMMIT", "cell"),
            ("cell=COMMIT:сохранена", "cell=:", "cell"),
            // Положительное поле не больше MAX.
            ("delay=3", "delay=1000000000000", "delay"),
            ("copy=12", "copy=1000000000000", "copy"),
            ("event=6", "event=1000000000000", "event"),
            ("record=2", "record=1000000000000", "record"),
            ("for=33", "for=1000000000000", "for"),
            ("process=17", "process=1000000000000", "process"),
            ("point=5", "point=1000000000000", "point"),
            ("request=1", "request=1000000000000", "request"),
            ("X1:2", "X1:1000000000000", "key"),
            ("code=SET", "code=set", "code"),
            ("closed=ALL", "closed=X1", "closed"),
            ("steps=5000", "steps=-1", "steps"),
        ];
        let cases: Vec<_> = cases
            .iter()
            .map(|&(from, to, field)| (from, to, Value(field)))
            .collect();
        check(ALL_KINDS, &cases);
    }

    /// AC-2, R-8: в M1 комиссия 0 (docs/d3/a10-ledger.md#numbers), и в `op`, и в `request`.
    #[test]
    fn a_fee_in_m1_is_refused() {
        use Refusal::Value;
        let status =
            "request tick=1 method=REQUEST key=S X=X1 m=25 map=5 auth=1 fee=0 fee_base=0\n";
        let text = with(T02, "decision", &format!("{status}decision"));
        check(
            &text,
            &[
                (
                    "fee=0 fee_base=0 fee_limit",
                    "fee=14 fee_base=0 fee_limit",
                    Value("fee"),
                ),
                (
                    "fee_base=0 fee_limit",
                    "fee_base=11 fee_limit",
                    Value("fee_base"),
                ),
                ("auth=1 fee=0", "auth=1 fee=14", Value("fee")),
                (
                    "fee=0 fee_base=0\n",
                    "fee=0 fee_base=11\n",
                    Value("fee_base"),
                ),
            ],
        );
    }

    /// База больше комиссии: docs/d2/records.md, «Комиссия в привязке».
    #[test]
    fn a_fee_base_above_the_fee_is_refused() {
        let row = "request tick=1 method=REQUEST key=S X=X1 m=25 map=5 auth=1 fee=3 fee_base=3\n";
        let text = with(T02, "decision", &format!("{row}decision"));
        let text = with(&text, "profile=M1", "profile=M3");
        assert!(Input::read(&text).is_ok());
        let above = Refusal::Value("fee_base");
        check(
            &text,
            &[
                (
                    "fee_base=0 fee_limit",
                    "fee_base=1 fee_limit",
                    above.clone(),
                ),
                ("fee=3 fee_base=3\n", "fee=3 fee_base=4\n", above),
            ],
        );
    }

    /// AC-2, R-8: порядок, пробелы, нули, концы строк, `op`, неизвестная X и M2.
    #[test]
    fn another_spelling_of_the_input_is_refused() {
        use Refusal::{Cr, LeadingZero, Missing, NoLastLf, Order, ProfileM2, Space, UnknownOp};
        check(
            T02,
            &[
                ("from=A to=B", "to=B from=A", Order),
                (
                    "trace_v=1 scenario=T02_COMMIT_A",
                    "scenario=T02_COMMIT_A trace_v=1",
                    Order,
                ),
                (
                    "start A=100 B=7 h=40 nocredit=-\nheight none\n",
                    "height none\nstart A=100 B=7 h=40 nocredit=-\n",
                    Order,
                ),
                ("height none\n", "height none\nexpect closed=ALL\n", Order),
                ("h=40 ", "h=40  ", Space),
                ("nocredit=-\n", "nocredit=- \n", Space),
                ("height none", " height none", Space),
                ("height none\n", "height none\n\n", Space),
                ("height none", "height\tnone", Space),
                ("height none", "height\u{a0}none", Space),
                ("m=25", "m=025", LeadingZero),
                ("A=100", "A=00", LeadingZero),
                ("X1:1 ", "X1:01 ", LeadingZero),
                ("height none\n", "height none\r\n", Cr),
                ("ticks=5000\n", "ticks=5000", NoLastLf),
                (
                    "decision",
                    "request tick=1 method=STATUS key=S X=X9 m=- map=5 auth=1 fee=- fee_base=-\ndecision",
                    UnknownOp,
                ),
                ("expect X=X1", "expect X=X9", UnknownOp),
                (
                    "expect X=X1",
                    "expect op=X9 reply=-\nexpect X=X1",
                    UnknownOp,
                ),
                ("profile=M1", "profile=M2", ProfileM2),
            ],
        );
        // Без `op` и без ссылок на X.
        let no_op = "\
trace_v=1 scenario=S profile=M1 queue=Y1 seed=-
start A=100 B=7 h=40 nocredit=-
height none
expect closed=ALL
limit steps=5000 ticks=5000
";
        assert_eq!(
            Input::read(no_op).map_err(|e| e.refusal),
            Err(Missing("op"))
        );
    }

    /// AC-2, R-10: отказ называет строку.
    #[test]
    fn a_refusal_names_the_line() {
        let error = Input::read(&with(T02, "m=25", "m=0")).unwrap_err();
        assert_eq!(error.line, 4);
        let error = Input::read(&with(T02, "trace_v=1", "trace_v=2")).unwrap_err();
        assert_eq!(error.line, 1);
    }

    /// AC-3. Комиссия выше лимита и T ниже высоты — тоже верный вход: их проверяет D.
    #[test]
    fn an_input_without_optional_lines_is_accepted() {
        let text = "\
trace_v=1 scenario=S profile=M3 queue=Y1 seed=1
start A=100 B=7 h=40 nocredit=-
height Y1
op X=X1 from=A to=A m=999999999999 fee=14 fee_base=11 fee_limit=0 T=1 replay_key=K1 tick=0
expect closed=ALL
limit steps=5000 ticks=5000
";
        let input = read(text);
        assert_eq!((input.requests.len(), input.decisions.len()), (0, 0));
        assert_eq!((input.faults.len(), input.injects.len()), (0, 0));
        assert_eq!(input.control, None);
        assert_eq!(input.seed, Some(1));
    }

    /// AC-4.
    #[test]
    fn y1_none_and_pairs_are_three_values() {
        let heights = |word: &str| read(&with(T02, "height none", word)).heights;
        assert_eq!(heights("height Y1"), Heights::Y1);
        assert_eq!(heights("height none"), Heights::None);
        let pairs = vec![
            (tick(40), Height(number(51))),
            (tick(60), Height(number(52))),
        ];
        assert_eq!(heights("height 40:51,60:52"), Heights::Pairs(pairs));
    }

    /// AC-5.
    #[test]
    fn writing_gives_the_source_bytes() {
        for text in [T02, ALL_KINDS] {
            assert_eq!(read(text).to_text(), text);
        }
        for (from, to) in [
            (
                "control silent=K point5=COMMIT:D:B:X1:1",
                "control silent=K",
            ),
            (
                "control silent=K point5=COMMIT:D:B:X1:1",
                "control point5=COMMIT:D:B:X1:1",
            ),
            ("nocredit=A,B", "nocredit=B"),
            ("height 40:51,60:52", "height Y1"),
        ] {
            let text = with(ALL_KINDS, from, to);
            assert_eq!(read(&text).to_text(), text);
        }
        check(
            ALL_KINDS,
            &[("fault stop=A", "fault stop=K", Refusal::Value("stop"))],
        );
    }

    /// Строки R-6 дают названные ими значения, а не только пишутся обратно.
    #[test]
    fn the_forms_of_other_lines_give_their_values() {
        let input = read(ALL_KINDS);
        assert_eq!(input.no_credit, [Role::A, Role::B]);
        assert_eq!((input.max_steps, input.max_ticks), (5000, 4000));
        let op = &input.ops[0];
        assert_eq!(
            [op.fee, op.fee_base, op.fee_limit].map(Amount::units),
            [14, 11, 15]
        );
        assert!(matches!(
            input.expects[0],
            Expect::Result {
                records: [1, 2, 4],
                ..
            }
        ));
        assert_eq!(input.requests[1].ask, Ask::Status);
        assert!(!input.requests[1].authorized);
        assert_eq!(
            input.requests[0].ask,
            Ask::Request {
                amount: Amount::new(Profile::M3, 2600).unwrap(),
                fee: Amount::new(Profile::M3, 14).unwrap(),
                fee_base: Amount::new(Profile::M3, 11).unwrap(),
            }
        );
        let stop = |role, at, point, duration| {
            Fault::Stop(RoleStop {
                role,
                at,
                point,
                duration,
            })
        };
        assert_eq!(
            input.faults,
            [
                stop(Role::A, StopAt::Event(6), 5, 33),
                stop(Role::D, StopAt::Record(2), 1, 3),
                Fault::Channel {
                    from: Party::K,
                    to: Party::D,
                    since: tick(0),
                    until: tick(60),
                },
                Fault::Quorum(QuorumLoss {
                    from: tick(54),
                    until: tick(91),
                }),
                Fault::Process(17),
            ]
        );
        assert_eq!(input.injects[0].to, Party::K);
        assert_eq!(
            input.decisions[0].1,
            Fate {
                lost: true,
                delay: 3,
                copy: Some(12),
            }
        );
        assert_eq!(
            input.expects[2],
            Expect::RequestReply {
                request: 2,
                reply: None,
            }
        );
        assert_eq!(
            input.expects[4],
            Expect::Stop {
                role: Party::K,
                cell: "COMMIT:сохранена".into(),
            }
        );
        assert_eq!(input.expects[6], Expect::AllClosed);
    }

    /// AC-6.
    #[test]
    fn seed_takes_the_whole_u64() {
        let seed = |value: &str| with(T02, "seed=-", &format!("seed={value}"));
        assert_eq!(read(&seed("18446744073709551615")).seed, Some(u64::MAX));
        check(
            T02,
            &[(
                "seed=-",
                "seed=18446744073709551616",
                Refusal::Value("seed"),
            )],
        );
    }
}
