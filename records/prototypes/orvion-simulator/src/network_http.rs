//! Version 0.2 endpoints. The B101 API stays separate.
use super::*;
use orvion_simulator::network::{self, Lab, Record};
use serde::Serialize;

pub(crate) struct Network {
    lab: Mutex<Lab>,
    feed: watch::Sender<String>,
}

impl Network {
    pub(crate) fn open(path: Option<PathBuf>) -> io::Result<Self> {
        let lab = Lab::open(path)?;
        let (feed, _) = watch::channel(lab.snapshot().to_string());
        Ok(Self {
            lab: Mutex::new(lab),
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
        .route(
            "/api/network/catalog",
            get(async || Json(network::catalog())),
        )
        .route("/api/network/commands", post(command))
        .route("/api/network/report/{id}", get(report))
        .route("/api/network/at/{id}/{time}", get(historical))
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
    let mut lab = net.lab.lock().await;
    let revision = lab.revision();
    if let Err(error) = lab.submit(input) {
        net.publish(&lab);
        return conflict(error);
    }
    if lab.revision() != revision {
        net.publish(&lab);
    }
    json(net.feed.borrow().clone())
}

async fn report(State(server): State<Shared>, Path(id): Path<u64>) -> Response {
    let input = server.network.lab.lock().await.record(id).cloned();
    match input.and_then(|r| {
        let net = r.restore()?;
        let data = Report {
            record: &r,
            events: &net.events,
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
    record: &'a Record,
    events: &'a [network::Event],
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
        record: Record,
    }
    let input: Export = serde_json::from_reader(io::BufReader::new(fs::File::open(path)?))?;
    let net = input.record.restore()?;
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
