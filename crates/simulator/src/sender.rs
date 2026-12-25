//! Роль K, отправитель: docs/d3/a10-ledger.md#sender, отличия P0 — docs/d4/a19-verification.md#roles.
//! K подаёт и повторяет запросы, денег не меняет и исход не решает. Строки «вне окна» в P0 нет.

use types::{Answer, FormError, Height, Intent, Label, Number, OpId, Outcome, Request};

/// Четыре состояния таблицы и пятое, которого в ней нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// «X сохранена».
    Saved,
    /// «X принята».
    Accepted,
    /// «Итог известен». `waiting` — стороны без «применён», по имени роли.
    Known {
        outcome: Outcome,
        waiting: Vec<Label>,
    },
    /// «Завершено».
    Done(Outcome),
    /// Отказ приёма или молчание по `control`: любой ответ пропускают.
    Closed,
}

#[derive(Clone, Debug)]
pub enum Input {
    /// Ответ D. `height` читают только у «X не привязана», `map` — только у STALE_MAP.
    Decider {
        answer: Answer,
        height: Height,
        map: Number,
    },
    /// Ответ A или B на вопрос о применении. `None` — «не применён».
    Side {
        side: Label,
        applied: Option<Outcome>,
    },
    /// Нет ответа или местное время вышло.
    Timeout,
}

#[derive(Clone, Debug)]
pub enum Output {
    Request(Box<Request>),
    /// Вопрос о применении, A раньше B: docs/d4/a19-verification.md#clock.
    Ask(Vec<Label>),
    Wait,
    /// Клетка «Остановка». Состояние не меняется.
    Stop,
}

/// X, R и то, что K узнал о X.
#[derive(Clone, Debug)]
pub struct Sender {
    intent: Intent,
    op_id: OpId,
    authority: Label,
    request_id: Label,
    authorization: Option<Label>,
    map: Number,
    silent: bool,
    resubmits: u64,
    asked: u64,
    state: State,
}

/// Наибольший номер ключа: шаг прогона даёт не больше одного запроса, а предел шагов не больше этого номера.
// shortcut: номер от 10 000 может не влезть в метку, поднять вместе с длиной метки.
pub(crate) const LAST: u64 = 9_999;

fn numbered(base: &str, n: u64) -> Result<Label, FormError> {
    Label::new(&format!("{base}_{n}"))
}

impl Sender {
    /// Сохраняет X и R до первой передачи, саму передачу даёт [`Self::submit_request`].
    /// `silent` — `control`: K молчит после ответа «X принята».
    pub fn new(
        intent: Intent,
        op_id: OpId,
        authority: Label,
        request_id: Label,
        authorization: Option<Label>,
        map: Number,
        silent: bool,
    ) -> Result<Self, FormError> {
        // Длину будущих ключей проверяют здесь, чтобы шаг не мог отказать.
        numbered(&format!("S_{}", op_id.0.as_str()), LAST)?;
        numbered(request_id.as_str(), LAST)?;
        Ok(Self {
            intent,
            op_id,
            authority,
            request_id,
            authorization,
            map,
            silent,
            resubmits: 0,
            asked: 0,
            state: State::Saved,
        })
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Текущая подача X. Ключ меняется только после «X не привязана».
    pub fn submit_request(&self) -> Request {
        let request_id = match self.resubmits {
            0 => self.request_id.clone(),
            // Первый новый ключ — R_2.
            n => numbered(self.request_id.as_str(), n + 1).expect("длина проверена в new"),
        };
        Request::submit(
            self.intent.fields().chain_id.clone(),
            self.authority.clone(),
            request_id,
            self.op_id.clone(),
            self.intent.clone(),
            self.authorization.clone(),
            self.map,
        )
        .expect("сеть взята из намерения")
    }

    /// Один шаг по таблице отправителя.
    pub fn step(&mut self, input: Input) -> Output {
        if self.state == State::Closed {
            return Output::Wait;
        }
        match input {
            Input::Timeout => match &self.state {
                State::Saved => self.submit(),
                State::Accepted => self.ask_status(),
                State::Known { waiting, .. } => Output::Ask(waiting.clone()),
                State::Done(_) | State::Closed => Output::Wait,
            },
            Input::Side { side, applied } => self.side(&side, applied),
            Input::Decider {
                answer,
                height,
                map,
            } => self.decider(answer, height, map),
        }
    }

    fn decider(&mut self, answer: Answer, height: Height, map: Number) -> Output {
        match answer {
            Answer::Accepted if self.silent => self.close(),
            Answer::Accepted | Answer::Pending => {
                if self.state == State::Saved {
                    self.state = State::Accepted;
                }
                Output::Wait
            }
            Answer::StaleMap => {
                if matches!(self.state, State::Done(_)) {
                    return Output::Wait;
                }
                // Запоздалый ответ несёт старую карту: номер карты не убывает.
                self.map = self.map.max(map);
                // Повторяют последний запрос: R, пока статуса не спрашивали.
                match self.asked {
                    0 => self.submit(),
                    _ => self.status(),
                }
            }
            Answer::IdempotencyConflict => Output::Stop,
            Answer::FormRefusal | Answer::AuthorizationRefusal | Answer::FeeLimit => {
                match self.state {
                    State::Saved => self.close(),
                    // Отказ относится к другому запросу.
                    State::Accepted | State::Known { .. } => self.ask_status(),
                    State::Done(_) | State::Closed => Output::Wait,
                }
            }
            Answer::Expired => match self.state {
                State::Saved => self.close(),
                _ => Output::Stop,
            },
            Answer::NotBound => {
                let late = height > self.intent.fields().expiry.height();
                match (&self.state, late) {
                    (State::Saved, true) => self.close(),
                    (State::Saved, false) => {
                        self.resubmits += 1;
                        self.submit()
                    }
                    (_, true) => Output::Stop,
                    (_, false) => Output::Wait,
                }
            }
            Answer::Final(outcome) => match &self.state {
                State::Saved | State::Accepted => self.learn(outcome),
                State::Known { outcome: known, .. } | State::Done(known) if *known != outcome => {
                    Output::Stop
                }
                _ => Output::Wait,
            },
            // Это ответы участников для D, к K от D они не приходят.
            Answer::Prepared | Answer::Refused(_) | Answer::Applied(_) | Answer::NotApplied => {
                Output::Wait
            }
        }
    }

    /// Итог узнан: в том же шаге спрашивают о применении.
    fn learn(&mut self, outcome: Outcome) -> Output {
        let fields = self.intent.fields();
        let mut waiting = vec![fields.source.clone()];
        if outcome == Outcome::Commit {
            waiting.push(fields.recipient.clone());
        }
        waiting.sort();
        self.state = State::Known {
            outcome,
            waiting: waiting.clone(),
        };
        Output::Ask(waiting)
    }

    fn side(&mut self, side: &Label, applied: Option<Outcome>) -> Output {
        let Some(applied) = applied else {
            return Output::Wait;
        };
        match &mut self.state {
            State::Saved | State::Accepted => self.ask_status(),
            State::Known { outcome, waiting } if *outcome == applied => {
                waiting.retain(|w| w != side);
                if waiting.is_empty() {
                    self.state = State::Done(applied);
                }
                Output::Wait
            }
            _ => Output::Wait,
        }
    }

    fn close(&mut self) -> Output {
        self.state = State::Closed;
        Output::Wait
    }

    fn submit(&self) -> Output {
        Output::Request(Box::new(self.submit_request()))
    }

    fn ask_status(&mut self) -> Output {
        self.asked += 1;
        self.status()
    }

    /// Запрос статуса с номером `asked`.
    fn status(&self) -> Output {
        let x = self.op_id.0.as_str();
        let fields = self.intent.fields();
        Output::Request(Box::new(Request::status(
            fields.chain_id.clone(),
            self.authority.clone(),
            numbered(&format!("S_{x}"), self.asked).expect("длина проверена в new"),
            self.op_id.clone(),
            fields.expiry,
            self.authorization.clone(),
            self.map,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::{
        Action, Amount, Expiry, IntentFields, Kind, Method, Mode, Priority, Profile, RequestKey,
        Version,
    };

    fn label(text: &str) -> Label {
        Label::new(text).unwrap()
    }

    fn number(value: u64) -> Number {
        Number::new(value).unwrap()
    }

    /// T = 50, как в T02: docs/d4/a19-verification.md#t02.
    fn intent(from: &str, to: &str) -> Intent {
        let amount = |units| Amount::new(Profile::M1, units).unwrap();
        Intent::new(IntentFields {
            chain_id: label("N"),
            intent_v: Version::new(1).unwrap(),
            kind: Kind::Transfer,
            source: label(from),
            recipient: label(to),
            amount: amount(25),
            expiry: Expiry::new(Height(number(50))).unwrap(),
            replay_key: label("K1"),
            fee_limit: amount(0),
            priority: Priority::Standard,
            mode: Mode::Model,
            protection_v: Version::new(1).unwrap(),
        })
        .unwrap()
    }

    fn sender(from: &str, to: &str, silent: bool) -> Sender {
        Sender::new(
            intent(from, to),
            OpId(label("X1")),
            label("W"),
            label("RX1"),
            Some(label("U1")),
            number(5),
            silent,
        )
        .unwrap()
    }

    fn answer(answer: Answer, height: u64, map: u64) -> Input {
        Input::Decider {
            answer,
            height: Height(number(height)),
            map: number(map),
        }
    }

    fn d(a: Answer) -> Input {
        answer(a, 40, 5)
    }

    fn not_bound(height: u64) -> Input {
        answer(Answer::NotBound, height, 5)
    }

    /// STALE_MAP с картой новее той, что в R.
    fn stale() -> Input {
        answer(Answer::StaleMap, 40, 6)
    }

    fn applied(side: &str, applied: Option<Outcome>) -> Input {
        Input::Side {
            side: label(side),
            applied,
        }
    }

    fn in_known(outcome: Outcome, waiting: &[&str]) -> State {
        State::Known {
            outcome,
            waiting: waiting.iter().map(|s| label(s)).collect(),
        }
    }

    /// Выход одной строкой: у `Request` нет сравнения целиком.
    fn show(output: &Output) -> String {
        match output {
            Output::Request(r) => {
                let method = match r.action() {
                    Action::Submit(_) => "submit",
                    Action::Status { .. } => "status",
                };
                let (id, map) = (r.key().request_id.as_str(), r.route_map().get());
                format!("{method} {id} map {map}")
            }
            Output::Ask(sides) => {
                let sides: Vec<_> = sides.iter().map(Label::as_str).collect();
                format!("ask {}", sides.join(" "))
            }
            Output::Wait => "wait".to_owned(),
            Output::Stop => "stop".to_owned(),
        }
    }

    fn feed(k: &mut Sender, input: Input) -> (String, State) {
        let output = k.step(input);
        (show(&output), k.state().clone())
    }

    fn expect(k: &mut Sender, input: Input, output: &str, state: State) {
        let shown = format!("{input:?} в {:?}", k.state());
        assert_eq!(feed(k, input), (output.to_owned(), state), "{shown}");
    }

    /// K в состоянии столбца таблицы, A → B.
    fn start(column: State) -> Sender {
        let mut k = sender("A", "B", false);
        let path = match column {
            State::Saved => vec![],
            State::Accepted => vec![d(Answer::Accepted)],
            State::Known { .. } => vec![d(Answer::Final(Outcome::Commit))],
            State::Done(_) => vec![
                d(Answer::Final(Outcome::Commit)),
                applied("A", Some(Outcome::Commit)),
                applied("B", Some(Outcome::Commit)),
            ],
            State::Closed => vec![d(Answer::Expired)],
        };
        for input in path {
            k.step(input);
        }
        assert_eq!(k.state(), &column, "начальное состояние клетки");
        k
    }

    fn cell(column: State, checks: Vec<(Input, &str, State)>) {
        assert!(!checks.is_empty());
        for (input, output, state) in checks {
            expect(&mut start(column.clone()), input, output, state);
        }
    }

    /// AC-2 (R-2). Список «клетка → тест» (docs/d4/a19-verification.md#cells): 12 событий таблицы A10
    /// без «вне окна» на 4 состояния. Имя теста — `<событие>::<состояние>`.
    /// Строка без одной из четырёх клеток не соберётся, число тестов держит ci/tests.txt.
    macro_rules! cells {
        ($($event:ident {
            saved: $saved:expr,
            accepted: $accepted:expr,
            known: $known:expr,
            done: $done:expr,
        })*) => {$(
            mod $event {
                use super::*;

                #[test]
                fn saved() {
                    cell(State::Saved, $saved);
                }

                #[test]
                fn accepted() {
                    cell(State::Accepted, $accepted);
                }

                #[test]
                fn known() {
                    cell(super::in_known(Outcome::Commit, &["A", "B"]), $known);
                }

                #[test]
                fn done() {
                    cell(State::Done(Outcome::Commit), $done);
                }
            }
        )*};
    }

    use Answer::{
        Accepted, AuthorizationRefusal, Expired, FeeLimit, Final, FormRefusal, IdempotencyConflict,
        Pending,
    };
    use Outcome::{Abort, Commit};
    use State::{Closed, Done, Saved};

    fn waiting() -> State {
        in_known(Commit, &["A", "B"])
    }

    cells! {
        accepted_answer {
            saved: vec![(d(Accepted), "wait", State::Accepted)],
            accepted: vec![(d(Accepted), "wait", State::Accepted)],
            known: vec![(d(Accepted), "wait", waiting())],
            done: vec![(d(Accepted), "wait", Done(Commit))],
        }
        timeout {
            saved: vec![(Input::Timeout, "submit RX1 map 5", Saved)],
            accepted: vec![(Input::Timeout, "status S_X1_1 map 5", State::Accepted)],
            known: vec![(Input::Timeout, "ask A B", waiting())],
            done: vec![(Input::Timeout, "wait", Done(Commit))],
        }
        stale_map {
            saved: vec![(stale(), "submit RX1 map 6", Saved)],
            accepted: vec![(stale(), "submit RX1 map 6", State::Accepted)],
            known: vec![(stale(), "submit RX1 map 6", waiting())],
            done: vec![(stale(), "wait", Done(Commit))],
        }
        idempotency_conflict {
            saved: vec![(d(IdempotencyConflict), "stop", Saved)],
            accepted: vec![(d(IdempotencyConflict), "stop", State::Accepted)],
            known: vec![(d(IdempotencyConflict), "stop", waiting())],
            done: vec![(d(IdempotencyConflict), "stop", Done(Commit))],
        }
        form_or_authorization_refusal {
            saved: vec![
                (d(FormRefusal), "wait", Closed),
                (d(AuthorizationRefusal), "wait", Closed),
            ],
            accepted: vec![
                (d(FormRefusal), "status S_X1_1 map 5", State::Accepted),
                (d(AuthorizationRefusal), "status S_X1_1 map 5", State::Accepted),
            ],
            known: vec![
                (d(FormRefusal), "status S_X1_1 map 5", waiting()),
                (d(AuthorizationRefusal), "status S_X1_1 map 5", waiting()),
            ],
            done: vec![
                (d(FormRefusal), "wait", Done(Commit)),
                (d(AuthorizationRefusal), "wait", Done(Commit)),
            ],
        }
        not_bound_up_to_t {
            saved: vec![
                (not_bound(40), "submit RX1_2 map 5", Saved),
                (not_bound(50), "submit RX1_2 map 5", Saved),
            ],
            accepted: vec![(not_bound(50), "wait", State::Accepted)],
            known: vec![(not_bound(50), "wait", waiting())],
            done: vec![(not_bound(50), "wait", Done(Commit))],
        }
        // AC-6 (R-9): в «X сохранена» X закрывается, как при EXPIRED.
        not_bound_after_t {
            saved: vec![(not_bound(51), "wait", Closed)],
            accepted: vec![(not_bound(51), "stop", State::Accepted)],
            known: vec![(not_bound(51), "stop", waiting())],
            done: vec![(not_bound(51), "stop", Done(Commit))],
        }
        fee_limit {
            saved: vec![(d(FeeLimit), "wait", Closed)],
            accepted: vec![(d(FeeLimit), "status S_X1_1 map 5", State::Accepted)],
            known: vec![(d(FeeLimit), "status S_X1_1 map 5", waiting())],
            done: vec![(d(FeeLimit), "wait", Done(Commit))],
        }
        expired {
            saved: vec![(d(Expired), "wait", Closed)],
            accepted: vec![(d(Expired), "stop", State::Accepted)],
            known: vec![(d(Expired), "stop", waiting())],
            done: vec![(d(Expired), "stop", Done(Commit))],
        }
        pending {
            saved: vec![(d(Pending), "wait", State::Accepted)],
            accepted: vec![(d(Pending), "wait", State::Accepted)],
            known: vec![(d(Pending), "wait", waiting())],
            done: vec![(d(Pending), "wait", Done(Commit))],
        }
        final_outcome {
            saved: vec![
                (d(Final(Commit)), "ask A B", waiting()),
                (d(Final(Abort)), "ask A", in_known(Abort, &["A"])),
            ],
            accepted: vec![
                (d(Final(Commit)), "ask A B", waiting()),
                (d(Final(Abort)), "ask A", in_known(Abort, &["A"])),
            ],
            // Тот же итог — повтор, другой — остановка.
            known: vec![
                (d(Final(Commit)), "wait", waiting()),
                (d(Final(Abort)), "stop", waiting()),
            ],
            done: vec![
                (d(Final(Commit)), "wait", Done(Commit)),
                (d(Final(Abort)), "stop", Done(Commit)),
            ],
        }
        applied_by_a_side {
            saved: vec![
                (applied("A", Some(Commit)), "status S_X1_1 map 5", Saved),
                (applied("B", Some(Abort)), "status S_X1_1 map 5", Saved),
            ],
            accepted: vec![
                (applied("A", Some(Commit)), "status S_X1_1 map 5", State::Accepted),
                (applied("B", Some(Abort)), "status S_X1_1 map 5", State::Accepted),
            ],
            // «Завершено» — после обеих, это проверяет `commit_is_done_after_both_sides`.
            known: vec![
                (applied("A", Some(Commit)), "wait", in_known(Commit, &["B"])),
                (applied("B", Some(Commit)), "wait", in_known(Commit, &["A"])),
            ],
            done: vec![(applied("A", Some(Commit)), "wait", Done(Commit))],
        }
    }

    /// Ключ запроса K целиком: сеть из намерения, полномочие из `new`.
    fn key(method: Method, request_id: &str) -> RequestKey {
        RequestKey {
            chain_id: label("N"),
            authority: label("W"),
            method,
            request_id: label(request_id),
        }
    }

    /// AC-1 (R-1): повтор несёт то же R, свежий статус — новый ключ, STALE_MAP — прежний.
    #[test]
    fn retry_keeps_r_and_every_status_takes_a_new_key() {
        let mut k = sender("A", "B", false);
        let first = k.submit_request();
        let Output::Request(again) = k.step(Input::Timeout) else {
            panic!("ждали повтор R");
        };
        assert_eq!(first.key(), &key(Method::Submit, "RX1"));
        assert_eq!(again.key(), first.key());
        assert_eq!(again.action(), first.action());
        assert_eq!(again.action(), &Action::Submit(intent("A", "B")));
        assert_eq!(again.op_id(), &OpId(label("X1")));
        assert_eq!(again.authorization(), Some(&label("U1")));

        k.step(d(Accepted));
        expect(
            &mut k,
            Input::Timeout,
            "status S_X1_1 map 5",
            State::Accepted,
        );
        expect(
            &mut k,
            Input::Timeout,
            "status S_X1_2 map 5",
            State::Accepted,
        );
        expect(&mut k, stale(), "status S_X1_2 map 6", State::Accepted);
        let Output::Request(status) = k.step(Input::Timeout) else {
            panic!("ждали запрос статуса");
        };
        assert_eq!(status.key(), &key(Method::Status, "S_X1_3"));
        assert_eq!(status.authorization(), Some(&label("U1")));
        assert_eq!(status.route_map(), number(6), "новая карта остаётся");
        let content = Action::Status {
            op_id: OpId(label("X1")),
            expiry: Expiry::new(Height(number(50))).unwrap(),
        };
        assert_eq!(status.action(), &content);
    }

    /// Новый R после «X не привязана» становится тем R, который повторяют.
    #[test]
    fn a_new_r_after_not_bound_is_the_one_repeated() {
        let mut k = sender("A", "B", false);
        expect(&mut k, not_bound(40), "submit RX1_2 map 5", Saved);
        expect(&mut k, Input::Timeout, "submit RX1_2 map 5", Saved);
        expect(&mut k, stale(), "submit RX1_2 map 6", Saved);
        expect(&mut k, not_bound(40), "submit RX1_3 map 6", Saved);
        assert_eq!(
            k.submit_request().action(),
            &Action::Submit(intent("A", "B"))
        );
    }

    /// Запоздалый STALE_MAP номер карты не уменьшает.
    #[test]
    fn a_late_stale_map_does_not_lower_the_map() {
        let mut k = sender("A", "B", false);
        expect(&mut k, stale(), "submit RX1 map 6", Saved);
        expect(
            &mut k,
            answer(Answer::StaleMap, 40, 5),
            "submit RX1 map 6",
            Saved,
        );
        expect(&mut k, Input::Timeout, "submit RX1 map 6", Saved);
    }

    /// AC-3 (R-3, R-8): после отказа приёма поздние ответы ничего не меняют.
    #[test]
    fn closed_x_ignores_late_answers() {
        for refusal in [
            d(FormRefusal),
            d(AuthorizationRefusal),
            d(Expired),
            d(FeeLimit),
            not_bound(51),
        ] {
            let mut k = sender("A", "B", false);
            expect(&mut k, refusal.clone(), "wait", Closed);
            for late in [
                refusal,
                d(Expired),
                d(Final(Commit)),
                d(IdempotencyConflict),
                d(Accepted),
                d(Pending),
                stale(),
                not_bound(40),
                applied("A", Some(Commit)),
                Input::Timeout,
            ] {
                expect(&mut k, late, "wait", Closed);
            }
        }
    }

    /// AC-4 (R-4): при COMMIT спрошены обе стороны, повтор — только не ответившую.
    #[test]
    fn commit_is_done_after_both_sides() {
        for (first, second) in [("A", "B"), ("B", "A")] {
            let mut k = sender("A", "B", false);
            expect(&mut k, d(Final(Commit)), "ask A B", waiting());
            let left = in_known(Commit, &[second]);
            expect(&mut k, applied(first, Some(Commit)), "wait", left.clone());
            expect(
                &mut k,
                Input::Timeout,
                &format!("ask {second}"),
                left.clone(),
            );
            // Вторая копия ответа, чужой итог и «не применён» не считают (R-10).
            expect(&mut k, applied(first, Some(Commit)), "wait", left.clone());
            expect(&mut k, applied(second, Some(Abort)), "wait", left.clone());
            expect(&mut k, applied(second, None), "wait", left);
            expect(&mut k, applied(second, Some(Commit)), "wait", Done(Commit));
        }
    }

    /// AC-4 (R-4): деньги шли от B к A, при COMMIT порядок вопросов всё равно A, B.
    #[test]
    fn questions_go_by_role_name() {
        let mut k = sender("B", "A", false);
        expect(&mut k, d(Final(Commit)), "ask A B", waiting());
    }

    /// AC-4: ответ Z15 · к — после ABORT операции от B к A спрашивают только B.
    #[test]
    fn abort_asks_and_waits_only_for_the_source() {
        let mut k = sender("B", "A", false);
        let left = in_known(Abort, &["B"]);
        expect(&mut k, d(Final(Abort)), "ask B", left.clone());
        expect(&mut k, applied("A", Some(Abort)), "wait", left.clone());
        expect(&mut k, applied("B", Some(Commit)), "wait", left.clone());
        expect(&mut k, applied("B", None), "wait", left.clone());
        expect(&mut k, Input::Timeout, "ask B", left);
        expect(&mut k, applied("B", Some(Abort)), "wait", Done(Abort));
        expect(&mut k, d(Final(Commit)), "stop", Done(Abort));
    }

    /// R-10: «не применён» до известного итога — тоже ожидание.
    #[test]
    fn not_applied_is_waiting_in_every_state() {
        for column in [Saved, State::Accepted, waiting(), Done(Commit)] {
            let mut k = start(column.clone());
            expect(&mut k, applied("A", None), "wait", column);
        }
    }

    /// AC-5 (R-5, R-8): с `control` после «X принята» нет ни REQUEST, ни STATUS, ни ASK.
    #[test]
    fn control_silences_k_after_accepted() {
        let mut k = sender("A", "B", true);
        expect(&mut k, Input::Timeout, "submit RX1 map 5", Saved);
        expect(&mut k, d(Accepted), "wait", Closed);
        for later in [
            Input::Timeout,
            stale(),
            d(FeeLimit),
            d(FormRefusal),
            not_bound(40),
            d(Final(Commit)),
            d(Final(Abort)),
            applied("A", Some(Commit)),
            d(IdempotencyConflict),
            d(Accepted),
        ] {
            expect(&mut k, later, "wait", Closed);
        }
    }

    /// Ответы участников для D не приходят к K от D: они ничего не меняют.
    #[test]
    fn answers_of_sides_to_d_are_ignored() {
        for a in [
            Answer::Prepared,
            Answer::Refused(types::Reason::Limit),
            Answer::Applied(Commit),
            Answer::NotApplied,
        ] {
            let mut k = start(State::Accepted);
            expect(&mut k, d(a), "wait", State::Accepted);
        }
    }

    /// Ключи S_<X>_<n> и R_<n> обязаны влезать в метку при любом номере прогона.
    #[test]
    fn too_long_names_are_refused_at_the_start() {
        let new = |x: &str, r: &str| {
            Sender::new(
                intent("A", "B"),
                OpId(label(x)),
                label("W"),
                label(r),
                None,
                number(5),
                false,
            )
            .map(drop)
        };
        let (x, r) = ("X".repeat(25), "R".repeat(27));
        assert_eq!(new(&x, &r), Ok(()));
        assert_eq!(new(&format!("{x}X"), &r), Err(FormError::Label));
        assert_eq!(new(&x, &format!("{r}R")), Err(FormError::Label));
    }
}
