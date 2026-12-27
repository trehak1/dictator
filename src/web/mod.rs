//! The web interface: HTTPS behind a login, so that any computer with a browser can dictate.
//! Browsers give the microphone only to HTTPS pages, hence the self-signed certificate.

mod login;

use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, UdpSocket};
use std::path::Path;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{self, DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_server::tls_rustls::RustlsConfig;
use serde::Deserialize;
use serde_json::{Value, json};

pub use self::login::Login;
use crate::store::{Entry, Store};
use crate::{api_key, paths, transcribe};

/// DICT on a phone keypad.
const PORT: u16 = 3428;
const COOKIE: &str = "dictator";
const MAX_UPLOAD: usize = 256 * 1024 * 1024;
const MIN_PASSWORD: usize = 8;

type Failure = (StatusCode, String);

struct Web {
    store: Store,
    changed: Box<dyn Fn(String) + Send + Sync>,
    /// Lets through one login attempt at a time, so that the delay after a wrong one slows guessing down.
    attempts: tokio::sync::Mutex<()>,
}

#[derive(Deserialize)]
struct Credentials {
    name: String,
    password: String,
}

#[derive(Deserialize)]
struct ApiKey {
    key: String,
}

/// Serves the web interface on its own thread. `changed` gets the id of every recording that the web
/// interface adds, transcribes or deletes.
pub fn start(changed: impl Fn(String) + Send + Sync + 'static) -> Result<JoinHandle<()>, String> {
    Login::load()?;
    let store = Store::open().map_err(|e| e.to_string())?;
    let (certificate, key) = certificate().map_err(|e| format!("certifikát: {e}"))?;
    let listener = listen().map_err(|e| format!("port {PORT}: {e}"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let tls = runtime
        .block_on(RustlsConfig::from_pem(certificate, key))
        .map_err(|e| format!("certifikát: {e}"))?;
    let router = router(Web {
        store,
        changed: Box::new(changed),
        attempts: tokio::sync::Mutex::default(),
    });
    Ok(thread::spawn(move || {
        let served = runtime.block_on(async {
            axum_server::from_tcp_rustls(listener, tls)?
                .serve(router.into_make_service())
                .await
        });
        if let Err(e) = served {
            eprintln!("dictator: web: {e}");
        }
    }))
}

/// The address for other computers.
pub fn url() -> String {
    format!("https://{}:{PORT}", address())
}

/// The address of the interface with the default route; connecting a UDP socket sends nothing.
fn address() -> IpAddr {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
            socket.local_addr()
        })
        .map_or(Ipv4Addr::LOCALHOST.into(), |address| address.ip())
}

fn listen() -> io::Result<TcpListener> {
    let listener = match TcpListener::bind((Ipv6Addr::UNSPECIFIED, PORT)) {
        Err(e) if e.kind() != io::ErrorKind::AddrInUse => TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)),
        result => result,
    }?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// Reads the certificate and its key, or makes a self-signed one on the first start.
fn certificate() -> Result<(Vec<u8>, Vec<u8>), String> {
    let certificate = paths::config_dir().join("web-cert.pem");
    let key = paths::config_dir().join("web-key.pem");
    if !certificate.exists() || !key.exists() {
        let names = ["localhost".to_owned(), address().to_string()];
        let made = rcgen::generate_simple_self_signed(names).map_err(|e| e.to_string())?;
        write(&key, &made.signing_key.serialize_pem())?;
        write(&certificate, &made.cert.pem())?;
    }
    Ok((read(&certificate)?, read(&key)?))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    paths::write_private(path, content.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn router(web: Web) -> Router {
    Router::new()
        .route("/api/recordings", get(recordings).post(add))
        .route("/api/recordings/{id}", get(audio).post(retranscribe).delete(delete))
        .route("/api/key", post(save_key))
        .route("/api/login", axum::routing::put(change_login))
        .route_layer(middleware::from_fn(require_login))
        .route("/api/login", post(log_in).delete(log_out))
        .route("/", get(page))
        .route("/icon.svg", get(icon))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .with_state(Arc::new(web))
}

async fn page() -> impl IntoResponse {
    let policy = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self'; \
                  connect-src 'self'; media-src blob:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";
    (
        [(header::CONTENT_SECURITY_POLICY, policy), (header::CACHE_CONTROL, "no-cache")],
        Html(include_str!("index.html")),
    )
}

async fn icon() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        include_str!("../../data/dev.dictator.Dictator.svg"),
    )
}

async fn require_login(headers: HeaderMap, request: Request, next: Next) -> Result<Response, Failure> {
    let login = Login::load().map_err(internal)?;
    let logged_in = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|cookies| cookies.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .any(|(name, value)| name == COOKIE && login.accepts(value));
    if logged_in {
        Ok(next.run(request).await)
    } else {
        Err((StatusCode::UNAUTHORIZED, "Přihlaste se.".to_owned()))
    }
}

async fn log_in(State(web): State<Arc<Web>>, Json(given): Json<Credentials>) -> Result<Response, Failure> {
    let _attempt = web.attempts.lock().await;
    let login = Login::load().map_err(internal)?;
    if login.matches(given.name.trim(), &given.password) {
        return Ok(remember(&login));
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    Err((StatusCode::FORBIDDEN, "Jméno nebo heslo nesedí.".to_owned()))
}

async fn log_out() -> Response {
    cookie("", Duration::ZERO)
}

async fn change_login(Json(new): Json<Credentials>) -> Result<Response, Failure> {
    let name = new.name.trim();
    if name.is_empty() || new.password.chars().count() < MIN_PASSWORD {
        let message = format!("Vyplňte jméno a heslo aspoň o {MIN_PASSWORD} znacích.");
        return Err((StatusCode::BAD_REQUEST, message));
    }
    Login::save(name, &new.password)
        .map(|login| remember(&login))
        .map_err(internal)
}

fn remember(login: &Login) -> Response {
    cookie(&login.session(), login::REMEMBER)
}

fn cookie(value: &str, age: Duration) -> Response {
    let cookie = format!(
        "{COOKIE}={value}; Max-Age={}; Path=/; Secure; HttpOnly; SameSite=Lax",
        age.as_secs()
    );
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

async fn recordings(State(web): State<Arc<Web>>) -> Result<Json<Value>, Failure> {
    blocking(move || {
        let login = Login::load().map_err(internal)?;
        let recordings: Vec<Value> = web.store.entries().iter().map(describe).collect();
        Ok(Json(json!({
            "recordings": recordings,
            "hasKey": api_key::find().is_some(),
            "name": login.name,
        })))
    })
    .await
}

async fn add(State(web): State<Arc<Web>>, wav: Bytes) -> Result<Json<Value>, Failure> {
    if !wav.starts_with(b"RIFF") {
        return Err((StatusCode::BAD_REQUEST, "Nahrávka není WAV.".to_owned()));
    }
    blocking(move || {
        let entry = web
            .store
            .import(&wav)
            .map_err(|e| internal(format!("Nahrávka nejde uložit: {e}")))?;
        (web.changed)(entry.id.clone());
        Ok(web.transcribe(&entry))
    })
    .await
}

async fn retranscribe(State(web): State<Arc<Web>>, extract::Path(id): extract::Path<String>) -> Result<Json<Value>, Failure> {
    blocking(move || Ok(web.transcribe(&web.find(&id)?))).await
}

async fn audio(State(web): State<Arc<Web>>, extract::Path(id): extract::Path<String>) -> Result<Response, Failure> {
    blocking(move || {
        let audio = web.find(&id)?.audio;
        let data = fs::read(&audio).map_err(|e| internal(e.to_string()))?;
        let format = format!("audio/{}", audio.extension().unwrap_or_default().display());
        Ok(([(header::CONTENT_TYPE, format)], data).into_response())
    })
    .await
}

async fn delete(State(web): State<Arc<Web>>, extract::Path(id): extract::Path<String>) -> Result<StatusCode, Failure> {
    blocking(move || {
        let id = web.find(&id)?.id;
        web.store.delete(&id);
        (web.changed)(id);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn save_key(Json(ApiKey { key }): Json<ApiKey>) -> Result<StatusCode, Failure> {
    blocking(move || {
        let key = key.trim();
        transcribe::check_key(key).map_err(|e| (StatusCode::BAD_REQUEST, format!("Klíč nefunguje: {e}")))?;
        api_key::save(key).map_err(|e| internal(format!("Klíč nejde uložit: {e}")))?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

impl Web {
    fn find(&self, id: &str) -> Result<Entry, Failure> {
        // The id becomes a file name, so it must not lead out of the data directory.
        let valid = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        Some(id)
            .filter(|_| valid)
            .map(|id| self.store.entry(id))
            .filter(|entry| entry.audio.exists())
            .ok_or_else(|| (StatusCode::NOT_FOUND, "Nahrávka neexistuje.".to_owned()))
    }

    fn transcribe(&self, entry: &Entry) -> Json<Value> {
        let result = transcribe::transcribe(&entry.audio).and_then(|text| {
            self.store
                .save_transcript(&entry.id, &text)
                .map_err(|e| format!("přepis nejde uložit: {e}"))
        });
        (self.changed)(entry.id.clone());
        let mut recording = describe(&self.store.entry(&entry.id));
        if let Err(e) = result {
            recording["error"] = e.into();
        }
        Json(recording)
    }
}

fn describe(entry: &Entry) -> Value {
    json!({ "id": entry.id, "title": entry.title(), "text": entry.transcript })
}

fn internal(message: String) -> Failure {
    eprintln!("dictator: web: {message}");
    (StatusCode::INTERNAL_SERVER_ERROR, message)
}

/// Runs work that reads files or waits for OpenAI off the server's only thread. It finishes even when the
/// browser goes away.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| Err(internal(e.to_string())))
}
