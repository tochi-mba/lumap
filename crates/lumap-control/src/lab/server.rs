//! The lab's HTTP server: `127.0.0.1` only, every request checked for a local `Host`, no
//! `Origin` and the session token, and a few worker threads that hand requests to the app and
//! wait for its answers.

use super::alias::hide;
use super::errors::{brief_state, classify_error};
use super::routes::{dispatch, Dispatch, Refusal};
use super::{LabRequest, Pace, Pending, Reply};
use serde_json::json;
use std::ffi::OsString;
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The port `lumap --lab` listens on unless `--lab-port` says otherwise.
pub const DEFAULT_PORT: u16 = 7414;

/// Requests the server works on at once; a scan holds one worker for as long as it runs.
const WORKERS: usize = 4;

/// How often a worker waiting for the app checks whether the lab is shutting down.
const SLICE: Duration = Duration::from_millis(50);

/// Starts a named thread.
pub(crate) type Spawn = fn(String, Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>>;

/// Server settings. Tests shorten the timeouts and swap the thread spawner.
#[derive(Clone, Copy)]
pub(crate) struct Config {
    /// How long a client waits for the app.
    pub(crate) reply: Duration,
    /// How long a client waits for a scan, a recording or a re-align.
    pub(crate) long_reply: Duration,
    /// Largest request body, in bytes.
    pub(crate) max_body: usize,
    /// Starts the worker threads.
    pub(crate) spawn: Spawn,
}

impl Config {
    /// What `lumap --lab` uses.
    pub(crate) const DEFAULT: Self = Self {
        reply: Duration::from_secs(30),
        long_reply: Duration::from_mins(15),
        max_body: 8 << 20,
        spawn: os_thread,
    };

    /// How long a client waits for the app's answer to `request`, at instant pace.
    #[cfg(test)]
    pub(crate) fn timeout(&self, request: &LabRequest) -> Duration {
        self.timeout_with_pace(request, Pace::Instant)
    }

    /// Like [`Self::timeout`], adding up to 5 minutes for paced `Act` batches.
    pub(crate) fn timeout_with_pace(&self, request: &LabRequest, pace: Pace) -> Duration {
        match request {
            LabRequest::Scan { .. }
            | LabRequest::Closeup { .. }
            | LabRequest::ProjectorCheck { .. }
            | LabRequest::OutlineCheck { .. }
            | LabRequest::Record { .. }
            // A clip is up to 15 s of film after a camera that may take as long to wake, and
            // looking for a lamp blinks it in front of every projector's scan.
            | LabRequest::PreviewClip { .. }
            | LabRequest::LocateController { .. }
            | LabRequest::Proof { .. }
            | LabRequest::Realign => self.long_reply,
            // The alignment check photographs every projector, maybe for several rounds.
            LabRequest::Act(actions)
                if actions.iter().any(|a| {
                    matches!(
                        a,
                        crate::lab::Action::AlignCheck { .. }
                            | crate::lab::Action::ScanCloser { .. }
                    )
                }) =>
            {
                self.long_reply
            }
            LabRequest::Act(actions) => {
                let extra_ms = pace
                    .per_action_ms()
                    .saturating_mul(actions.len() as u64)
                    .min(300_000);
                self.reply + Duration::from_millis(extra_ms)
            }
            // A photo may first wait for a camera it had to start.
            LabRequest::Camera { .. }
            | LabRequest::CameraDrift
            | LabRequest::Preview { .. }
            | LabRequest::GlareCheck { .. } => self.reply * 2,
            _ => self.reply,
        }
    }
}

pub(crate) fn os_thread(
    name: String,
    work: Box<dyn FnOnce() + Send>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name(name).spawn(work)
}

/// What the server threads share with the [`LabServer`].
#[derive(Default)]
struct Shared {
    /// Set when the server is dropped.
    stop: AtomicBool,
    /// Called after a request is queued for the app.
    waker: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// When the app last took requests.
    drained: Mutex<Option<Instant>>,
    /// Current pace encoded via [`Pace::to_u8`].
    pace: AtomicU8,
}

impl Shared {
    fn wake(&self) {
        if let Ok(waker) = self.waker.lock() {
            if let Some(wake) = waker.as_ref() {
                wake();
            }
        }
    }
}

/// The lab's HTTP server. Dropping it stops the threads; clients still waiting for the app get a
/// `503`.
pub struct LabServer {
    addr: SocketAddr,
    token: String,
    rx: Receiver<Pending>,
    shared: Arc<Shared>,
    server: Arc<tiny_http::Server>,
    session_path: Arc<Mutex<Option<PathBuf>>>,
    workers: Vec<JoinHandle<()>>,
}

impl std::fmt::Debug for LabServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the token: this ends up in logs.
        f.debug_struct("LabServer")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

impl LabServer {
    /// Binds `127.0.0.1:port` (`0` picks a free port), makes a fresh token and starts serving.
    pub fn bind(port: u16) -> Result<Self, String> {
        Self::bind_with(port, Config::DEFAULT)
    }

    pub(crate) fn bind_with(port: u16, config: Config) -> Result<Self, String> {
        let wanted = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let server = Arc::new(
            tiny_http::Server::http(wanted)
                .map_err(|e| format!("cannot start the lab on {wanted}: {e}"))?,
        );
        let addr = server.server_addr().to_ip().unwrap_or(wanted);
        let token = try_new_token()?;
        let (queue, rx) = channel();
        let shared = Arc::new(Shared::default());
        let worker = Worker {
            token: token.as_str().into(),
            port: addr.port(),
            config,
            queue,
            shared: Arc::clone(&shared),
        };
        let (work_tx, work_rx) = channel::<tiny_http::Request>();
        let work_rx = Arc::new(Mutex::new(work_rx));
        let mut started = (0..WORKERS)
            .map(|i| {
                let worker = worker.clone();
                let rx_w = Arc::clone(&work_rx);
                (config.spawn)(
                    format!("lumap-lab-{i}"),
                    Box::new(move || worker.serve(&rx_w)),
                )
            })
            .collect::<std::io::Result<Vec<_>>>();
        if let Ok(ref mut threads) = started {
            let accept_worker = worker;
            let accept_server = Arc::clone(&server);
            match (config.spawn)(
                "lumap-lab-accept".into(),
                Box::new(move || accept_worker.accept_loop(&accept_server, &work_tx)),
            ) {
                Ok(h) => threads.push(h),
                Err(e) => started = Err(e),
            }
        }
        let workers = match started {
            Ok(workers) => workers,
            Err(e) => {
                // Workers that did start leave on these.
                shared.stop.store(true, Ordering::SeqCst);
                for _ in 0..=WORKERS {
                    server.unblock();
                }
                return Err(format!("cannot start the lab's threads: {e}"));
            }
        };
        log::info!("lab listening on http://{addr}");
        Ok(Self {
            addr,
            token,
            rx,
            shared,
            server,
            session_path: Arc::new(Mutex::new(None)),
            workers,
        })
    }

    /// The bound address, always on `127.0.0.1`.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// `http://127.0.0.1:<port>`.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// The token clients send in the `X-Lumap-Lab` header: 128 random bits as 32 hex digits.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Calls `wake` from a server thread whenever a request starts waiting for the app, so an
    /// idle editor repaints and drains it (in egui: `move || ctx.request_repaint()`).
    pub fn set_waker(&self, wake: impl Fn() + Send + 'static) {
        if let Ok(mut slot) = self.shared.waker.lock() {
            *slot = Some(Box::new(wake));
        }
    }

    /// Updates the server's visible pace so `Config::timeout_with_pace` scales `Act` waits.
    pub fn set_pace(&self, pace: Pace) {
        self.shared.pace.store(pace.to_u8(), Ordering::Relaxed);
    }

    /// Requests waiting for the app; call once per frame. Answer each with [`Pending::reply`],
    /// now or in a later frame.
    pub fn drain(&self) -> Vec<Pending> {
        if let Ok(mut at) = self.shared.drained.lock() {
            *at = Some(Instant::now());
        }
        self.rx.try_iter().collect()
    }

    /// Writes `session.json` (`url`, `port`, `token` and `pid`) atomically into `dir` (`0600` on
    /// Unix), creating the folder, and returns the file's path.
    pub fn write_session(&self, dir: &Path) -> std::io::Result<PathBuf> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let path = dir.join("session.json");
        let tmp = dir.join(format!(".session.{}.tmp", std::process::id()));
        let session = json!({
            "url": self.url(),
            "port": self.addr.port(),
            "token": self.token,
            "pid": std::process::id(),
        });
        let content = format!("{session:#}\n");
        // Owner-only from the moment it exists: a file made first and narrowed after could be
        // opened by another user in between, and kept open to read the token.
        let mut f = crate::platform::create_owner_only(&tmp)?;
        if let Err(e) = f.write_all(content.as_bytes()).and_then(|()| f.sync_all()) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        drop(f);
        if let Err(err) = std::fs::rename(&tmp, &path) {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                let _ = std::fs::remove_file(&path);
                if let Err(err2) = std::fs::rename(&tmp, &path) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(err2);
                }
            } else {
                let _ = std::fs::remove_file(&tmp);
                return Err(err);
            }
        }
        if let Ok(mut slot) = self.session_path.lock() {
            *slot = Some(path.clone());
        }
        Ok(path)
    }
}

impl Drop for LabServer {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.session_path.lock() {
            if let Some(path) = slot.take() {
                let _ = std::fs::remove_file(path);
            }
        }
        self.shared.stop.store(true, Ordering::SeqCst);
        for _ in &self.workers {
            self.server.unblock();
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

/// The folder `lumap --lab` writes `session.json` to, and where `scripts/lab/lab.py` looks for
/// it: `%LOCALAPPDATA%\lumap\lab` where `LOCALAPPDATA` is set (Windows), else
/// `$XDG_DATA_HOME/lumap/lab`, else `~/.local/share/lumap/lab`. `None` without any of them.
pub fn session_dir() -> Option<PathBuf> {
    session_dir_from(&|name| std::env::var_os(name))
}

/// [`session_dir`] over any environment.
pub(crate) fn session_dir_from(var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let base = get("LOCALAPPDATA")
        .or_else(|| get("XDG_DATA_HOME"))
        .or_else(|| get("HOME").map(|home| home.join(".local").join("share")))?;
    Some(base.join("lumap").join("lab"))
}

/// One server thread's view of the lab.
#[derive(Clone)]
struct Worker {
    token: Arc<str>,
    port: u16,
    config: Config,
    queue: Sender<Pending>,
    shared: Arc<Shared>,
}

impl Worker {
    /// Accepts requests on a dedicated fast loop so `GET /lab/ping` answers immediately even if
    /// all worker threads are busy waiting on long-running app operations.
    fn accept_loop(self, server: &tiny_http::Server, work_tx: &Sender<tiny_http::Request>) {
        while let Ok(request) = server.recv() {
            if self.shared.stop.load(Ordering::SeqCst) {
                break;
            }
            if request.method().as_str().eq_ignore_ascii_case("GET")
                && request.url().split('?').next() == Some("/lab/ping")
            {
                let headers: Vec<(String, String)> = request
                    .headers()
                    .iter()
                    .map(|h| (h.field.as_str().to_string(), h.value.to_string()))
                    .collect();
                let reply = match authorize(&headers, &self.token, self.port) {
                    Ok(()) => Reply::Json(self.ping()),
                    Err((status, msg)) => Reply::Error(status, msg),
                };
                respond(request, reply);
                continue;
            }
            if work_tx.send(request).is_err() {
                break;
            }
        }
    }

    /// Serves queued requests until the accept channel closes on shutdown.
    fn serve(self, rx: &Arc<Mutex<Receiver<tiny_http::Request>>>) {
        loop {
            let next = {
                let Ok(guard) = rx.lock() else {
                    break;
                };
                guard.recv()
            };
            let Ok(request) = next else {
                break;
            };
            self.handle(request);
        }
    }

    fn handle(&self, mut request: tiny_http::Request) {
        let reply = self
            .answer(&mut request)
            .unwrap_or_else(|(status, message)| Reply::Error(status, message));
        log::debug!(
            "lab: {} {} -> {}",
            request.method(),
            request.url(),
            reply.status()
        );
        respond(request, reply);
    }

    fn answer(&self, request: &mut tiny_http::Request) -> Result<Reply, Refusal> {
        let headers: Vec<(String, String)> = request
            .headers()
            .iter()
            .map(|h| (h.field.as_str().to_string(), h.value.to_string()))
            .collect();
        authorize(&headers, &self.token, self.port)?;
        let client = sanitize_client(one(&headers, "X-Lumap-Lab-Client"));
        let declared = request.body_length();
        let body = read_body(request.as_reader(), declared, self.config.max_body)?;
        let (dispatch_url, brief) = parse_brief_query(request.url());
        Ok(
            match dispatch(request.method().as_str(), dispatch_url, &body)? {
                Dispatch::Ping => Reply::Json(self.ping()),
                Dispatch::App(lab_request) => match self.ask(lab_request, client) {
                    Reply::Json(value) if brief => Reply::Json(brief_state(&value)),
                    other => other,
                },
            },
        )
    }

    /// Alive, which lumap, and how long since the app last took requests (`null` before its
    /// first frame; a number that keeps growing means the app is stuck).
    fn ping(&self) -> serde_json::Value {
        let drained = self.shared.drained.lock().ok().and_then(|at| *at);
        json!({
            "ok": true,
            "lumap": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
            "since_drain_ms": drained.map(|at| at.elapsed().as_millis() as u64),
        })
    }

    fn ask(&self, request: LabRequest, client: Option<String>) -> Reply {
        let pace = Pace::from_u8(self.shared.pace.load(Ordering::Relaxed));
        let timeout = self.config.timeout_with_pace(&request, pace);
        let (pending, answer) = Pending::with_client(request, client);
        // This only fails once the server is gone, and then `wait` sees the closed channel.
        let _ = self.queue.send(pending);
        self.shared.wake();
        wait(&answer, timeout, &self.shared.stop)
    }
}

/// Waits for the app's answer: `504` after `timeout`, `500` when the app dropped the request,
/// `503` when the lab shuts down first.
pub(crate) fn wait(answer: &Receiver<Reply>, timeout: Duration, stop: &AtomicBool) -> Reply {
    let deadline = Instant::now() + timeout;
    loop {
        if stop.load(Ordering::SeqCst) {
            return Reply::Error(503, "the lab is shutting down".into());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Reply::Error(
                504,
                format!("lumap did not answer within {timeout:?}; GET /lab/ping shows whether it is still taking requests"),
            );
        }
        match answer.recv_timeout(left.min(SLICE)) {
            Ok(reply) => return reply,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Reply::Error(500, "lumap dropped the request without answering it".into())
            }
        }
    }
}

fn respond(request: tiny_http::Request, reply: Reply) {
    let status = reply.status();
    let mut extra = Vec::new();
    let (mime, body) = match reply {
        Reply::Json(value) => ("application/json", hide(&value.to_string()).into_bytes()),
        Reply::Png(png) => ("image/png", png),
        Reply::Photo {
            png,
            framing,
            captured_at_ms,
            frame_seq,
        } => {
            extra.push(format!("X-Lumap-Framing: {}", hide(&framing.to_string())));
            extra.push(format!("X-Lumap-Captured-At: {captured_at_ms}"));
            extra.push(format!("X-Lumap-Frame: {frame_seq}"));
            ("image/png", png)
        }
        Reply::Structured(_, detail) => (
            "application/json",
            hide(&detail.to_json().to_string()).into_bytes(),
        ),
        Reply::Error(status, message) => {
            let payload = match classify_error(status, &message) {
                Some(detail) => detail.to_json(),
                None => json!({ "error": message }),
            };
            ("application/json", hide(&payload.to_string()).into_bytes())
        }
    };
    let mut response = tiny_http::Response::from_data(body).with_status_code(status);
    for header in [
        format!("Content-Type: {mime}"),
        "Cache-Control: no-store".into(),
        "X-Content-Type-Options: nosniff".into(),
        "X-Frame-Options: DENY".into(),
        "Referrer-Policy: no-referrer".into(),
    ]
    .into_iter()
    .chain(extra)
    {
        if let Ok(header) = header.parse::<tiny_http::Header>() {
            response.add_header(header);
        }
    }
    // A client that hung up has nothing left to be told.
    let _ = request.respond(response);
}

/// Extracts `?brief=1` / `?brief=true` on `/lab/state` without disturbing other route queries.
fn parse_brief_query(url: &str) -> (&str, bool) {
    match url {
        "/lab/state?brief=1" | "/lab/state?brief=true" => ("/lab/state", true),
        "/lab/state?brief=0" | "/lab/state?brief=false" => ("/lab/state", false),
        other => (other, false),
    }
}

/// Checks a request's headers: a local `Host` (DNS rebinding), no `Origin` (browsers send one,
/// so web pages are refused) and the session token. Header names match in any case.
pub(crate) fn authorize(
    headers: &[(String, String)],
    token: &str,
    port: u16,
) -> Result<(), Refusal> {
    let local = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !one(headers, "Host").is_some_and(|host| local.iter().any(|l| l.eq_ignore_ascii_case(host)))
    {
        return Err((
            403,
            format!("the Host header must be {} or {}", local[0], local[1]),
        ));
    }
    if headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("Origin"))
    {
        return Err((
            403,
            "requests from web pages (with an Origin header) are refused".into(),
        ));
    }
    if !one(headers, "X-Lumap-Lab").is_some_and(|given| same(given.as_bytes(), token.as_bytes())) {
        return Err((
            401,
            "missing or wrong X-Lumap-Lab token; it is in the lab's session.json".into(),
        ));
    }
    Ok(())
}

/// Keeps a printable ASCII client display name from `X-Lumap-Lab-Client` (capped at 32 chars).
fn sanitize_client(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(32)
        .collect();
    let trimmed = cleaned.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// The value of a header that is there exactly once.
fn one<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let mut values = headers
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim());
    match (values.next(), values.next()) {
        (Some(value), None) => Some(value),
        _ => None,
    }
}

/// Compares in a time that does not depend on where the inputs differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// Reads a request body of at most `max` bytes: `413` beyond that, `400` when reading fails.
pub(crate) fn read_body(
    reader: &mut dyn Read,
    declared: Option<usize>,
    max: usize,
) -> Result<Vec<u8>, Refusal> {
    let too_big = || (413, format!("request bodies are limited to {max} bytes"));
    if declared.is_some_and(|n| n > max) {
        return Err(too_big());
    }
    let mut body = Vec::new();
    match reader.take(max as u64 + 1).read_to_end(&mut body) {
        Ok(_) if body.len() > max => Err(too_big()),
        Ok(_) => Ok(body),
        Err(e) => Err((400, format!("cannot read the request body: {e}"))),
    }
}

/// A cryptographic 128-bit token as 32 hex digits via `getrandom`, failing instead of falling
/// back to the clock or process id when the OS random source is unavailable.
pub(crate) fn try_new_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| {
        format!("cannot start the lab because the computer has no random numbers right now: {e}")
    })?;
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) fn new_token() -> String {
    try_new_token().unwrap_or_else(|e| panic!("{e}"))
}
