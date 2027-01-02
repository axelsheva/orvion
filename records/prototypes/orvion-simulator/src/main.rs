//! Loopback-only HTTP + SSE. B101 is transient. Network runs use a local journal.
mod network_http;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{
        Html, IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use orvion_simulator::service::{Command, Session};
use std::{convert::Infallible, env, fs, io, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{Mutex, watch},
    time::sleep,
};
use tokio_stream::{StreamExt, wrappers::WatchStream};

type Shared = Arc<Server>;

struct Server {
    host: String,
    network: network_http::Network,
    session: Mutex<Session>,
    updates: watch::Sender<String>,
    clients: [Bytes; 4],
}

impl Server {
    fn publish(&self, session: &Session) {
        self.updates.send_replace(encode(session));
    }
}

fn encode(s: &Session) -> String {
    serde_json::to_string(&s.snapshot()).expect("JSON snapshot with fixed string keys")
}

fn json(data: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], data).into_response()
}

async fn state(State(server): State<Shared>) -> Response {
    json(server.updates.borrow().clone())
}

async fn events(State(server): State<Shared>) -> Response {
    let stream = WatchStream::new(server.updates.subscribe())
        .map(|snapshot| Ok::<_, Infallible>(Event::default().data(snapshot)));
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}

async fn command(State(server): State<Shared>, Json(command): Json<Command>) -> Response {
    let mut session = server.session.lock().await;
    let revision = session.revision();
    if let Err(message) = session.execute(command) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({"message":message})),
        )
            .into_response();
    }
    if revision != session.revision() {
        server.publish(&session);
    }
    json(server.updates.borrow().clone())
}

async fn results(
    State(server): State<Shared>,
    Path((id, file)): Path<(String, String)>,
) -> Response {
    let simulation = {
        let session = server.session.lock().await;
        if session.id() != id {
            return StatusCode::CONFLICT.into_response();
        }
        session.simulation().clone()
    };
    if file == "frames.zip" {
        return match simulation.archive() {
            Ok(archive) => (
                [
                    (header::CONTENT_TYPE, "application/zip"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"Orvion-B101.zip\"",
                    ),
                ],
                archive,
            )
                .into_response(),
            Err(err) => (StatusCode::CONFLICT, err.to_string()).into_response(),
        };
    }
    match file.parse().ok().and_then(|n| simulation.result_svg(n)) {
        Some(svg) => ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn loopback(State(server): State<Shared>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = headers.get(header::ORIGIN).cloned();
    let allowed = origin.as_ref().is_none_or(|value| {
        value == &format!("http://{}", server.host)
            || matches!(
                value.to_str(),
                Ok("tauri://localhost"
                    | "http://tauri.localhost"
                    | "https://tauri.localhost"
                    | "http://127.0.0.1:5184"
                    | "http://127.0.0.1:5185"
                    | "http://127.0.0.1:5186")
            )
    });
    if host != Some(server.host.as_str()) || !allowed {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = if req.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(req).await
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::VARY, HeaderValue::from_static("Origin"));
    if let Some(origin) = origin {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("content-type"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST, OPTIONS"),
        );
    }
    res
}

async fn drive(server: Shared, period: Duration) {
    loop {
        sleep(period).await;
        let mut session = server.session.lock().await;
        if session.tick() {
            server.publish(&session);
        }
    }
}
struct Config {
    port: u16,
    tick: Duration,
    apps: Option<PathBuf>,
    state: Option<PathBuf>,
    clock: Duration,
}

impl Config {
    fn parse() -> Result<Self, Box<dyn std::error::Error>> {
        let mut args = env::args().skip(1);
        let bundled = env::current_exe()?.with_file_name("apps");
        let mut port = 5191;
        let mut state = None;
        let mut volatile = false;
        let mut clock = 1000;
        let mut ms = 600;
        let mut apps = bundled.is_dir().then_some(bundled);
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--clock-ms" => clock = args.next().ok_or("missing clock duration")?.parse()?,
                "--volatile" => volatile = true,
                "--state" => state = Some(PathBuf::from(args.next().ok_or("missing state file")?)),
                "--port" => port = args.next().ok_or("missing port")?.parse()?,
                "--tick-ms" => ms = args.next().ok_or("missing duration")?.parse()?,
                "--apps" => apps = Some(args.next().ok_or("missing apps folder")?.into()),
                _ => {
                    return Err(
                        "Usage: orvion-simulator [--port 5191] [--tick-ms 600] [--clock-ms 1000] [--apps PATH] [--state PATH | --volatile] or --replay FILE"
                            .into(),
                    );
                }
            }
        }
        if !(1..=60_000).contains(&ms) {
            return Err("tick interval must be 1..60000 ms".into());
        }
        if !(50..=60_000).contains(&clock) || volatile && state.is_some() {
            return Err("Check --clock-ms (50..60000) and choose --state or --volatile.".into());
        }
        if !volatile && state.is_none() && port != 0 {
            let home = env::var_os("HOME")
                .or_else(|| env::var_os("USERPROFILE"))
                .ok_or("Use --state PATH or --volatile")?;
            state = Some(
                PathBuf::from(home)
                    .join(".orvion-simulator")
                    .join(format!("network-{port}.json")),
            );
        }
        Ok(Self {
            port,
            state,
            clock: Duration::from_millis(clock),
            tick: Duration::from_millis(ms),
            apps,
        })
    }

    fn client(&self, role: &str, app: &str, file: &str) -> io::Result<Bytes> {
        let path = if let Some(dir) = &self.apps {
            dir.join(file)
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(app)
                .join("dist")
                .join(file)
        };
        let page = fs::read_to_string(&path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!(
                    "{}: {err}. Run the three portable builds or supply --apps.",
                    path.display()
                ),
            )
        })?;
        if !page.contains("<html ") {
            return Err(io::Error::other("Missing <html> in portable client."));
        }
        Ok(Bytes::from(page.replacen(
            "<html ",
            &format!("<html data-orvion=\"{role}\" "),
            1,
        )))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::args().nth(1).as_deref() == Some("--replay") {
        return network_http::replay(&env::args().nth(2).ok_or("missing exported JSON")?);
    }
    let config = Config::parse()?;
    let clients = [
        config.client("simulator", "orvion-web", "orvion-demo.html")?,
        config.client("web", "orvion-web", "orvion-demo.html")?,
        config.client("desktop", "orvion-desktop", "orvion-desktop.html")?,
        config.client("operator", "orvion-operator", "orvion-operator.html")?,
    ];
    let listener = TcpListener::bind(("127.0.0.1", config.port)).await?;
    let host = listener.local_addr()?.to_string();
    let session = Session::default();
    let (updates, _) = watch::channel(encode(&session));
    let server = Arc::new(Server {
        network: network_http::Network::open(config.state)?,
        host,
        session: Mutex::new(session),
        updates,
        clients,
    });
    let mut app = Router::new()
        .route("/api/state", get(state))
        .route("/api/events", get(events))
        .route("/api/commands", post(command))
        .route("/api/results/{id}/{file}", get(results));
    for (i, path) in ["/", "/web", "/desktop", "/operator"]
        .into_iter()
        .enumerate()
    {
        app = app.route(
            path,
            get(move |State(s): State<Shared>| async move { Html(s.clients[i].clone()) }),
        );
    }
    let app = network_http::routes(app)
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(server.clone(), loopback))
        .with_state(server.clone());
    tokio::spawn(drive(server.clone(), config.tick));
    tokio::spawn(network_http::run_series(server.clone()));
    tokio::spawn(network_http::drive(server.clone(), config.clock));
    println!("http://{}/", server.host);
    axum::serve(listener, app).await?;
    Ok(())
}
