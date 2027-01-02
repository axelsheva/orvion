//! Live network and market endpoints. The B101 API stays separate.
use super::*;
use network::admission::{self, Rule, Runner, Spec};
use orvion_simulator::network::{self, Lab, Record};
use serde::Serialize;
use serde_json::json;
mod panel;

pub(crate) struct Network {
    lab: Mutex<Lab>,
    panel: Mutex<panel::Panel>,
    series: Arc<Mutex<Runner>>,
    batches: Arc<tokio::sync::Semaphore>,
    lookups: Arc<tokio::sync::Semaphore>,
    feed: watch::Sender<String>,
}

impl Network {
    pub(crate) fn open(path: Option<PathBuf>) -> io::Result<Self> {
        let series_path = path.as_ref().map(|p| {
            let mut file = p.as_os_str().to_owned();
            file.push(".series");
            PathBuf::from(file)
        });
        let lab = Lab::open(path)?;
        let series = Runner::open(series_path, lab.workspace().to_owned())?;
        let (feed, _) = watch::channel(lab.snapshot().to_string());
        Ok(Self {
            panel: Mutex::new(panel::Panel::new()),
            lab: Mutex::new(lab),
            series: Arc::new(Mutex::new(series)),
            batches: Arc::new(tokio::sync::Semaphore::new(1)),
            lookups: Arc::new(tokio::sync::Semaphore::new(3)),
            feed,
        })
    }
    fn publish(&self, lab: &Lab) {
        self.feed.send_replace(lab.snapshot().to_string());
    }
}

pub(crate) fn routes(app: Router<Shared>) -> Router<Shared> {
    app.route("/api/network/state", get(snapshot))
        .route("/api/network/events", get(events))
        .route("/api/network/admission", post(inspect_admission))
        .route("/api/network/series", get(series))
        .route("/api/network/series/control", post(series_control))
        .route("/api/network/series/{id}/{kind}", get(series_export))
        .route(
            "/api/network/catalog",
            get(async || Json(network::catalog())),
        )
        .route("/api/network/commands", post(command))
        .route("/api/network/panel", post(panel::handle))
        .route("/api/network/market", get(market))
        .route("/api/network/access", get(access))
        .route("/api/network/trust", post(trust))
        .route("/api/network/research", get(research))
        .route("/api/network/quote", post(quote))
        .route(
            "/api/network/auction/{id}/{job}/{frame}/{attempt}",
            get(auction),
        )
        .route("/api/network/cases/{id}/{filter}/{page}", get(cases))
        .route("/api/network/studies", get(studies))
        .route("/api/network/report/{id}", get(report))
        .route("/api/network/at/{id}/{time}", get(historical))
}

async fn research(State(server): State<Shared>) -> Response {
    let history = server.network.lab.lock().await.research().clone();
    Json(history).into_response()
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preview {
    terms: network::Terms,
    rules: network::TrustRules,
    rate: u64,
    review_pct: u32,
}
async fn trust(Json(q): Json<Preview>) -> Response {
    if let Err(e) = q.terms.validate().and_then(|_| q.rules.validate()) {
        return conflict(e);
    }
    if q.review_pct > 100 || !(1..=10 * network::UNIT).contains(&q.rate) {
        return conflict("Проверьте ставку и долю проверок.");
    }
    let samples = (0..=20)
        .map(|i| {
            let h = network::History {
                ok: q.rules.initial_ok + i,
                failures: q.rules.initial_failures,
                ..Default::default()
            };
            serde_json::json!({
                "ok":h.ok, "samplePct":h.sample_pct().max(q.review_pct),
                "value":q.terms.score(q.rate,h.ok,h.failures),
                "adaptive":q.terms.score(q.rate,h.ok+q.rules.prior,h.failures)
            })
        })
        .collect::<Vec<_>>();
    Json(samples).into_response()
}

async fn access() -> Response {
    static BASELINE: std::sync::OnceLock<network::Checked<network::Assessment>> =
        std::sync::OnceLock::new();
    let baseline = BASELINE
        .get_or_init(|| network::Research::Policies(network::PolicyPlan::baseline()).evaluate());
    static PROBES: std::sync::OnceLock<network::Checked<Vec<network::Assessment>>> =
        std::sync::OnceLock::new();
    let probes = match PROBES.get_or_init(|| {
        network::ProbePlan::presets()
            .into_iter()
            .map(|p| network::Research::Probe(p).evaluate())
            .collect()
    }) {
        Ok(list) => list,
        Err(e) => return conflict(e),
    };
    match baseline {
        Ok(example) => Json(serde_json::json!({
            "example":example, "scenarios":network::PolicyPlan::scenarios(),
            "probes":probes,
            "trust":network::TrustRules::default(),"gpu":network::first_gpu(),
            "plan":network::first_job_plan(),"control":network::Study::control()
        }))
        .into_response(),
        Err(e) => conflict(e),
    }
}

async fn market() -> Response {
    static EXAMPLE: std::sync::OnceLock<network::Checked<network::Comparison>> =
        std::sync::OnceLock::new();
    let presets = network::studies();
    match EXAMPLE.get_or_init(|| presets[0].compare()) {
        Ok(example) => Json(serde_json::json!({
            "example": example, "presets": presets,
            "control": network::Study::control(), "demo": network::Market::demo()
        }))
        .into_response(),
        Err(e) => conflict(e),
    }
}

async fn snapshot(State(server): State<Shared>) -> Response {
    json(server.network.feed.borrow().clone())
}
async fn events(State(server): State<Shared>) -> Response {
    let stream = WatchStream::new(server.network.feed.subscribe())
        .map(|snapshot| Ok::<_, Infallible>(Event::default().data(snapshot)));
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}
fn conflict(message: &str) -> Response {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({"message":message})),
    )
        .into_response()
}

async fn command(State(server): State<Shared>, Json(input): Json<network::Request>) -> Response {
    let net = &server.network;
    if matches!(
        input.action,
        network::Action::Edit {
            edit: network::Edit::Inference { .. }
                | network::Edit::Storage { .. }
                | network::Edit::Cloud { .. }
                | network::Edit::CloudManage { .. }
                | network::Edit::Render { .. }
                | network::Edit::Contest { .. }
        }
    ) {
        return conflict("Запросы кабинета подтверждаются в Desktop.");
    }
    let prepared = if matches!(
        input.action,
        network::Action::Compare { .. } | network::Action::Research { .. }
    ) {
        // Validate again when committing. Let the live clock continue while this runs.
        match net.lab.lock().await.pending(&input) {
            Err(e) => return conflict(e),
            Ok(false) => return json(net.feed.borrow().clone()),
            Ok(true) => {}
        }
        let Ok(permit) = net.batches.clone().try_acquire_owned() else {
            return conflict("Уже идёт расчёт другого опыта.");
        };
        let action = input.action.clone();
        match tokio::task::spawn_blocking(move || {
            let _permit = permit;
            match action {
                network::Action::Research { spec, .. } => network::Prepared::research(&spec),
                network::Action::Compare { spec, .. } => network::Prepared::run(&spec),
                _ => unreachable!(),
            }
        })
        .await
        {
            Ok(Ok(result)) => Some(result),
            Ok(Err(e)) => return conflict(e),
            Err(_) => return conflict("Расчёт прервался."),
        }
    } else {
        None
    };
    let mut lab = net.lab.lock().await;
    let revision = lab.revision();
    if let Err(error) = lab.submit_prepared(input, prepared) {
        net.publish(&lab);
        return conflict(error);
    }
    if lab.revision() != revision {
        net.publish(&lab);
    }
    json(net.feed.borrow().clone())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Quote {
    run: u64,
    draft: network::Draft,
    terms: network::Terms,
}

async fn quote(State(server): State<Shared>, Json(q): Json<Quote>) -> Response {
    let lab = server.network.lab.lock().await;
    if q.run != lab.run() {
        return conflict("Изменился запуск.");
    }
    if let Err(e) = lab.net.validate_order(&q.draft, Some(q.terms)) {
        return conflict(e);
    }
    let bids = lab.net.quotes(&q.draft, &q.terms);
    Json(serde_json::json!({
        "run": lab.run(), "time": lab.net.time,
        "winner": network::winner(&bids, q.terms.strategy),
        "minimum": (q.terms.overhead() + q.draft.limit) * u64::from(q.draft.count),
        "bids": bids
    }))
    .into_response()
}

async fn studies(State(server): State<Shared>) -> Response {
    Json(server.network.lab.lock().await.results().clone()).into_response()
}

async fn cases(
    State(server): State<Shared>,
    Path((id, filter, page)): Path<(u64, String, u32)>,
) -> Response {
    let lab = server.network.lab.lock().await;
    if lab.run() != id {
        return conflict("Изменился запуск.");
    }
    let list = &lab.net.cases;
    let filtered = list
        .iter()
        .rev()
        .filter(|c| c.resolved.is_none() && c.disputed)
        .chain(
            list.iter()
                .rev()
                .filter(|c| c.resolved.is_some() || !c.disputed),
        )
        .filter(|c| match filter.as_str() {
            "pending" => c.resolved.is_none(),
            "active" => c.disputed && c.resolved.is_none(),
            "disputes" => c.disputed,
            "resolved" => c.resolved.is_some(),
            _ => {
                filter == "all"
                    || filter == format!("job-{}", c.job)
                    || filter == format!("job-{}-{}", c.job, c.frame)
                    || filter == format!("node-{}", c.node)
                    || filter == format!("case-{}", c.id)
            }
        });
    let total = filtered.clone().count();
    let rows = filtered
        .skip(page as usize * 10)
        .take(10)
        .collect::<Vec<_>>();
    Json(
        serde_json::json!({"time":lab.net.time,"total":total,"rows":rows,
        "pending":list.iter().filter(|c|c.disputed&&c.resolved.is_none()).count()}),
    )
    .into_response()
}

async fn auction(
    State(server): State<Shared>,
    Path((id, job, frame, attempt)): Path<(u64, u32, u32, u32)>,
) -> Response {
    let Ok(permit) = server.network.lookups.clone().try_acquire_owned() else {
        return conflict("Дождитесь загрузки предыдущих попыток.");
    };
    let input = server.network.lab.lock().await.record(id).cloned();
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        input?.auction(job, frame, attempt)
    })
    .await
    {
        Ok(Ok(data)) => Json(data).into_response(),
        Ok(Err(e)) => conflict(e),
        Err(_) => conflict("Не удалось восстановить аукцион."),
    }
}

async fn report(State(server): State<Shared>, Path(id): Path<u64>) -> Response {
    let input = server.network.lab.lock().await.record(id).cloned();
    match input.and_then(|mut r| {
        let net = r.restore()?;
        // The public export is an economic replay. A canonical test case
        // preserves the verdicts and payouts without exporting Desktop input,
        // private seeds or request tickets. The local journal stays exact.
        let mut inference_replay = None;
        for input in &mut r.edits {
            if let network::Edit::Inference {
                run,
                consent,
                ticket,
            } = &mut input.edit
            {
                use network::inference::{Mode, Sample, Terms};
                inference_replay = Some("financial-only; synthetic input, mode, seed and tickets");
                *ticket = format!("example-{}", run.epoch);
                if let Terms::Launch { seed, .. } = &mut run.terms {
                    *seed = 1;
                }
                if let Some(selection) = consent {
                    selection.choice.mode = Mode::Encrypted;
                    if selection.choice.sample != Sample::Broken {
                        selection.choice.sample = Sample::Brief;
                        selection.skip_trial = false;
                    }
                }
            }
        }
        let data = Report {
            inference_replay,
            record: &r,
            events: &net.events,
            cases: &net.cases,
            frames: net
                .orders
                .iter()
                .map(|order| order.frames.as_slice())
                .collect(),
            balance: net.balance(),
            net: &net,
        };
        Ok(Json(data).into_response())
    }) {
        Ok(response) => response,
        Err(err) => conflict(err),
    }
}

#[derive(Serialize)]
struct Report<'a> {
    #[serde(rename = "inferenceReplay", skip_serializing_if = "Option::is_none")]
    inference_replay: Option<&'static str>,
    record: &'a Record,
    events: &'a [network::Event],
    cases: &'a [network::Case],
    frames: Vec<&'a [network::Frame]>,
    balance: network::Balance,
    net: &'a network::Experiment,
}

async fn historical(State(server): State<Shared>, Path((id, time)): Path<(u64, u32)>) -> Response {
    let rec = server
        .network
        .lab
        .lock()
        .await
        .record(id)
        .and_then(|r| r.prefix(time));
    match rec.and_then(|r| r.restore()) {
        Ok(net) => {
            Json(serde_json::json!({"balance":net.balance(),"net":net,"events":net.events.len()}))
                .into_response()
        }
        Err(err) => conflict(err),
    }
}

pub(crate) fn replay(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    #[derive(serde::Deserialize)]
    struct Export {
        admission: Option<Spec>,
        order: Option<u32>,
        sweep: Option<admission::Sweep>,
        count: Option<usize>,
        record: Option<Record>,
        study: Option<network::Study>,
        research: Option<network::Research>,
    }
    let input: Export = serde_json::from_reader(io::BufReader::new(fs::File::open(path)?))?;
    if let Some(spec) = input.admission {
        let trial = spec.trace(input.order.unwrap_or(1))?;
        let (stats, outcomes) = spec.outcomes()?;
        println!(
            "{}",
            json!({"admission":spec,"stats":stats,"trial":trial,"outcomes":outcomes})
        );
        return Ok(());
    }
    if let Some(sweep) = input.sweep {
        let count = input.count.ok_or("Нет числа строк для повтора.")?;
        let rows = sweep.replay(count)?;
        println!("{}", json!({"sweep":sweep,"count":count,"rows":rows}));
        return Ok(());
    }
    if let Some(research) = input.research {
        println!("{}", serde_json::to_string(&research.evaluate()?)?);
        return Ok(());
    }
    if let Some(spec) = input.study {
        println!("{}", serde_json::to_string(&spec.compare()?)?);
        return Ok(());
    }
    let net = input
        .record
        .ok_or("Ожидалась запись или опыт.")?
        .restore()?;
    println!(
        "{}",
        serde_json::json!({"balance":net.balance(),"events":net.events.len(),"stats":net.stats,"time":net.time})
    );
    Ok(())
}

pub(crate) async fn drive(server: Shared, period: Duration) {
    let mut fraction = 0;
    let mut version = 0;
    loop {
        sleep(period / 5).await;
        let net = &server.network;
        let mut lab = net.lab.lock().await;
        if !lab.playing() || version != lab.run() {
            fraction = 0;
            version = lab.run();
        }
        if !lab.playing() {
            continue;
        }
        fraction += lab.speed();
        if fraction >= 5 {
            let step = fraction / 5;
            fraction %= 5;
            // On a failed write Lab rolls back and publishes the paused state.
            if let Err(err) = lab.tick(step) {
                eprintln!("Network: {err}");
            }
            net.publish(&lab);
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Inspection {
    spec: Option<Spec>,
    order: u32,
}

async fn inspect_admission(
    State(server): State<Shared>,
    Json(input): Json<Inspection>,
) -> Response {
    // The same offer update wakes all four clients. Queue the fourth preview
    // without raising the CPU concurrency limit or holding the live clock.
    let Ok(Ok(permit)) = tokio::time::timeout(
        Duration::from_secs(3),
        server.network.lookups.clone().acquire_owned(),
    )
    .await
    else {
        return conflict("Ожидание расчёта превысило три секунды.");
    };
    let spec = input.spec.unwrap_or_default();
    let task = tokio::task::spawn_blocking(move || -> network::Checked<String> {
        let _permit = permit;
        let trial = spec.trace(input.order)?;
        let (stats, outcomes) = spec.outcomes()?;
        let mut comparison = vec![];
        for rule in Rule::ALL {
            let s = Spec { rule, ..spec };
            comparison.push(json!({"rule":rule,"stats":if rule == spec.rule { stats } else { s.evaluate()? },"budget":s.budget(),"exposure":s.exposure()}));
        }
        Ok(
            json!({"spec":spec,"trial":trial,"outcomes":outcomes,"comparison":comparison,"gpu":spec.test_gpu()?,
            "rates":{"ceiling":admission::CEILING,"veteran":admission::VETERAN_RATE,
                "bid":admission::NEW_RATE,"verify":admission::VERIFY,"fee":admission::FEE}})
            .to_string(),
        )
    });
    match task.await {
        Ok(Ok(data)) => json(data),
        Ok(Err(e)) => conflict(e),
        Err(_) => conflict("Опыт прерван."),
    }
}

async fn series(State(server): State<Shared>) -> Response {
    let Ok(permit) = server.network.lookups.clone().try_acquire_owned() else {
        return conflict("Дождитесь предыдущего отчёта.");
    };
    let runner = server.network.series.clone();
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        runner.blocking_lock().state().report()
    })
    .await
    {
        Ok(data) => Json(data).into_response(),
        Err(_) => conflict("Не удалось собрать отчёт."),
    }
}

async fn series_control(
    State(server): State<Shared>,
    Json(input): Json<admission::Control>,
) -> Response {
    let runner = server.network.series.clone();
    let task = tokio::task::spawn_blocking(move || {
        let snapshot = {
            let mut r = runner.blocking_lock();
            r.control(input)?;
            r.state().clone()
        };
        Ok::<_, &'static str>(snapshot.report())
    });
    match task.await {
        Ok(Ok(data)) => Json(data).into_response(),
        Ok(Err(e)) => conflict(e),
        Err(_) => conflict("Команда серии прервалась."),
    }
}

async fn series_export(
    State(server): State<Shared>,
    Path((id, kind)): Path<(u64, String)>,
) -> Response {
    let Ok(permit) = server.network.lookups.clone().try_acquire_owned() else {
        return conflict("Дождитесь окончания выгрузки.");
    };
    let snapshot = server.network.series.lock().await.state().clone();
    if snapshot.id != id || id == 0 {
        return conflict("Серия изменилась. Обновите отчёт.");
    }
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        match kind.as_str() {
            "csv" => snapshot.csv().map(|data| {
                ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], data).into_response()
            }),
            "json" => Ok(json(snapshot.export())),
            _ => Err("Выберите CSV или JSON."),
        }
    });
    match task.await {
        Ok(Ok(res)) => res,
        Ok(Err(e)) => conflict(e),
        Err(_) => conflict("Выгрузка прервалась."),
    }
}

// No simulation lock is held during numerical work, checkpoints or export.
// Only this task can compute a series chunk. A new control revision invalidates
// work that was already in flight, including a quick pause followed by resume.
pub(crate) async fn run_series(server: Shared) {
    let runner = &server.network.series;
    loop {
        let work = runner.lock().await.next();
        let Some(work) = work else {
            sleep(Duration::from_millis(90)).await;
            continue;
        };
        let target = runner.clone();
        let result = tokio::task::spawn_blocking(move || {
            let completed = work.compute();
            target.blocking_lock().accept(completed)
        })
        .await;
        match result {
            Ok(Ok(())) => (),
            Ok(Err(e)) => eprintln!("Series: {e}"),
            Err(_) => runner
                .lock()
                .await
                .fail("Расчёт прервался. Продолжите с последней записи."),
        }
    }
}
