//! Camera passwords a person asked this computer to remember.
//!
//! The password itself is only ever in the computer's own password store ([`PasswordStore`]) and,
//! once it was needed, in this process's memory. What is written elsewhere (`this-computer.toml`)
//! is the list of places that have one, and whoever keeps that list says so with
//! [`kept_places`]: so nothing is asked of the store for a camera that has none.
//!
//! A remembered password belongs to one place: scheme, host and port ([`place_of`]). It goes to
//! no other, also not to another port of the same host, and only once the camera's address has
//! its yes: every open passes that gate first ([`super::allowed`]). Reading it can take a second,
//! so it is read on the thread that opens the camera.
//!
//! A password the camera refused is not sent again until a person types one or asks for another
//! try: many cameras lock after a few wrong ones, and a camera that will not open is tried again
//! every few seconds. That holds for a password typed for this session as well, for the call that
//! wakes a camera, and for the cameras of one recorder that all start at once: the first tries
//! it, and the others wait for how that went.

use super::allowed::{addresses_of, addresses_with_announced, has_a_yes_at};
use super::netcam::{get_stream_credentials, parse_target, CameraCredentials, AUTH_REQUIRED_MSG};
use super::netcam_probe::{probe_camera_with_config, ProbeConfig, ProbeReport};
use super::netcam_wakeup::{parse_camera_url, CameraOrigin};
use super::{is_netcam_key, lock};
use lumap_core::project::WifiCamProtocol;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Said of a camera that did not take the username and password lumap gave it.
pub const PASSWORD_REFUSED_MSG: &str =
    "The camera did not take the username and password lumap has for it, so lumap stopped trying \
     them";

/// Said when the computer's password store could not be asked for a camera's password.
pub const STORE_SILENT_MSG: &str =
    "This computer's password store did not give lumap the camera's password";

/// Said when a call to the computer's password store times out.
pub const STORE_TIMEOUT_MSG: &str = "The password store did not answer";

/// Longest time lumap waits for a single password store call (`save`, `load`, or `forget`).
pub const STORE_TIMEOUT: Duration = Duration::from_secs(2);

/// Outcome of running a password store call under [`STORE_TIMEOUT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoreCallError {
    Timeout,
    Failed,
}

/// RAII guard that clears a scope's in-flight store flag when the worker thread finishes.
struct InFlightGuard(Arc<AtomicBool>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Runs a blocking password store operation on a short-lived thread and gives up after `timeout`.
///
/// Only one call per scope may be in flight at a time: while a previous call is still hung inside
/// a frozen OS keychain, further calls return [`StoreCallError::Timeout`] immediately without
/// spawning unbounded detached threads.
fn call_store<T: Send + 'static>(
    in_flight: &Arc<AtomicBool>,
    timeout: Duration,
    op: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StoreCallError> {
    if in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(StoreCallError::Timeout);
    }
    let guard = InFlightGuard(Arc::clone(in_flight));
    let (tx, rx) = std::sync::mpsc::channel();
    if std::thread::Builder::new()
        .name("lumap-password-store-call".into())
        .spawn(move || {
            let value = op();
            // Clear `in_flight` before sending so the caller's next sequential store call
            // (such as `forget` right after a failed `save`) cannot observe it still set.
            drop(guard);
            let _ = tx.send(value);
        })
        .is_err()
    {
        return Err(StoreCallError::Failed);
    }
    match rx.recv_timeout(timeout) {
        Ok(value) => Ok(value),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(StoreCallError::Timeout),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(StoreCallError::Failed),
    }
}

/// How long a store that did not give a password is left before it is asked again. A camera that
/// will not open is tried every few seconds, and each question may put the system's own window,
/// which asks the person to unlock the store, over a show.
const STORE_REST: Duration = Duration::from_secs(30);

/// The longest a camera waits for another at its place to try their password first.
const TURN_WAIT: Duration = Duration::from_secs(15);

/// Rung when a camera has tried the password of its place.
static TURN: Condvar = Condvar::new();

/// Where passwords are kept: the computer's own store, or a stand-in in tests. Every call may
/// take a second and is never made on the thread that draws. What an error says is never shown
/// or logged, because it is the store's own words.
pub trait PasswordStore: Send + Sync {
    /// Keeps `secret` under `name`, in place of any other.
    ///
    /// # Errors
    /// It was not kept.
    fn save(&self, name: &str, secret: &str) -> Result<(), String>;
    /// What is kept under `name`; `None` when nothing is.
    ///
    /// # Errors
    /// The store could not be asked.
    fn load(&self, name: &str) -> Result<Option<String>, String>;
    /// Takes away what is kept under `name`, if anything is.
    ///
    /// # Errors
    /// It may still be there.
    fn forget(&self, name: &str) -> Result<(), String>;
}

/// How a request to keep or forget the password of one place ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasswordNews {
    /// The store has it.
    Kept(String),
    /// The store did not take it.
    NotKept(String),
    /// The store has it no more.
    Forgotten(String),
    /// The store may still have it.
    NotForgotten(String),
}

/// How a camera's password is now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PasswordState {
    /// This computer remembers one for the camera's address.
    pub remembered: bool,
    /// The store is being asked to keep or forget one.
    pub busy: bool,
    /// The camera refused what lumap has, and it is not tried again by itself.
    pub refused: bool,
}

enum Job {
    Keep(String, CameraCredentials),
    Forget(String),
}

impl Job {
    /// What is said of it once it is `done`.
    fn news(self, done: bool) -> PasswordNews {
        match (self, done) {
            (Self::Keep(place, _), true) => PasswordNews::Kept(place),
            (Self::Keep(place, _), false) => PasswordNews::NotKept(place),
            (Self::Forget(place), true) => PasswordNews::Forgotten(place),
            (Self::Forget(place), false) => PasswordNews::NotForgotten(place),
        }
    }
}

/// What is known for the cameras of one scope.
#[derive(Default)]
struct Keeper {
    store: Option<Arc<dyn PasswordStore>>,
    /// The places that have a password in the store.
    places: BTreeSet<String>,
    /// Those read or given in this session.
    read: HashMap<String, CameraCredentials>,
    /// What the cameras at each place refused: two at one recorder may have a password each.
    refused: HashMap<String, Vec<CameraCredentials>>,
    /// The places where a camera is trying a password now.
    trying: BTreeSet<String>,
    /// When the store did not give the password of a place.
    silent: HashMap<String, Instant>,
    jobs: VecDeque<Job>,
    /// A thread is at work on `jobs`: one at a time, in the order they were asked for.
    working: bool,
    /// True while a previous store call in this scope has not yet returned.
    store_in_flight: Arc<AtomicBool>,
    news: Vec<PasswordNews>,
}

fn keepers() -> &'static Mutex<HashMap<u64, Keeper>> {
    static KEEPERS: OnceLock<Mutex<HashMap<u64, Keeper>>> = OnceLock::new();
    KEEPERS.get_or_init(Mutex::default)
}

fn with<T>(scope: u64, act: impl FnOnce(&mut Keeper) -> T) -> T {
    act(lock(keepers()).entry(scope).or_default())
}

/// Where a password for the camera at `url` belongs: scheme, host and port. `None` for an address
/// lumap does not open and for one no store could name safely.
#[must_use]
pub fn place_of(url: &str) -> Option<String> {
    let url = parse_camera_url(url).ok()?;
    let origin = CameraOrigin::of_target(&url)?;
    let host = origin.host();
    // It becomes part of a name handed to the system's own tools.
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':');
    if !host.chars().all(plain) {
        return None;
    }
    Some(if host.contains(':') {
        format!("{}://[{host}]:{}", url.scheme, url.port)
    } else {
        format!("{}://{host}:{}", url.scheme, url.port)
    })
}

/// Every place the password of the camera `device` goes to when a person types it: its picture's,
/// that of the address that wakes it when that is the same camera, and where it said its picture
/// is when a backend of `scope` woke it. Empty for one that takes no password.
#[must_use]
pub fn places_of(scope: u64, device: &str) -> BTreeSet<String> {
    let Some(url) = network_target(device) else {
        return BTreeSet::new();
    };
    let Some(camera) = CameraOrigin::of(&url) else {
        return BTreeSet::new();
    };
    let named = addresses_of(device).unwrap_or_default();
    let calls = addresses_with_announced(scope, device).unwrap_or_default();
    let mut own = BTreeSet::new();
    for address in &calls {
        let goes = if named.contains(address) {
            camera.allows(address)
        } else {
            camera.same_host(address)
        };
        own.extend(place_of(address).filter(|_| goes && !falls_to_clear(&url, address)));
    }
    own
}

/// True when the camera is called over an encrypted address and `to` is a plain one: what was
/// typed for the first never goes in the clear.
fn falls_to_clear(camera: &str, to: &str) -> bool {
    let secure =
        |url: &str| parse_camera_url(url).is_ok_and(|u| matches!(&*u.scheme, "https" | "rtsps"));
    secure(camera) && !secure(to)
}

/// The address that wakes the camera `device`, or its own when nothing else does.
fn wakes_at(device: &str) -> Option<String> {
    let calls = addresses_of(device).ok()?;
    calls.get(1).or(calls.first()).cloned()
}

/// The picture's address of a camera that can ask for a password.
fn network_target(device: &str) -> Option<String> {
    if !is_netcam_key(device) {
        return None;
    }
    let target = parse_target(device).ok()?;
    (target.protocol != WifiCamProtocol::Generalplus).then_some(target.url)
}

/// What the password of `place` is called in the store.
#[must_use]
pub fn name_of(place: &str) -> String {
    format!("lumap/camera/{place}")
}

/// Both words as one line of plain ASCII, which every system's own tools hand back unchanged.
fn pack(creds: &CameraCredentials) -> String {
    let json = serde_json::json!({
        "username": creds.username,
        "password": creds.password,
    })
    .to_string();
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0_u16; 2];
            for unit in c.encode_utf16(&mut units) {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

fn unpack(secret: &str) -> Option<CameraCredentials> {
    let json: serde_json::Value = serde_json::from_str(secret).ok()?;
    let word = |name: &str| json.get(name)?.as_str().map(str::to_string);
    Some(CameraCredentials {
        username: word("username")?,
        password: word("password").filter(|p| !p.is_empty())?,
    })
}

/// Gives the cameras of `scope` a store to remember passwords in. Without one nothing is
/// remembered, and asking for it says so.
pub fn use_store(scope: u64, store: Arc<dyn PasswordStore>) {
    with(scope, |k| k.store = Some(store));
}

/// Says which places have a password in the store. What was read for any other is dropped.
pub fn kept_places(scope: u64, places: &BTreeSet<String>) {
    with(scope, |k| {
        if k.places != *places {
            k.places.clone_from(places);
            k.read.retain(|place, _| places.contains(place));
        }
    });
}

/// Keeps `creds` for `places` in the store, on a thread of its own. They count at once; how it
/// went comes with [`password_news`].
pub fn keep_password(scope: u64, places: &BTreeSet<String>, creds: &CameraCredentials) {
    with(scope, |k| {
        for place in places {
            k.places.insert(place.clone());
            k.read.insert(place.clone(), creds.clone());
            k.refused.remove(place);
            k.silent.remove(place);
            k.jobs.push_back(Job::Keep(place.clone(), creds.clone()));
        }
    });
    work(scope);
}

/// Forgets the passwords of `places`: here at once, in the store on a thread of its own.
pub fn forget_password(scope: u64, places: &BTreeSet<String>) {
    with(scope, |k| {
        for place in places {
            k.places.remove(place);
            k.read.remove(place);
            k.refused.remove(place);
            k.jobs.push_back(Job::Forget(place.clone()));
        }
    });
    work(scope);
}

/// How the requests ended since this was asked last.
#[must_use]
pub fn password_news(scope: u64) -> Vec<PasswordNews> {
    with(scope, |k| std::mem::take(&mut k.news))
}

/// Does what is asked of the store, one after another, on a thread that ends when there is no
/// more.
fn work(scope: u64) {
    let start = with(scope, |k| {
        !k.jobs.is_empty() && !std::mem::replace(&mut k.working, true)
    });
    if !start {
        return;
    }
    let started = std::thread::Builder::new()
        .name("lumap-camera-password".into())
        .spawn(move || while do_one(scope) {});
    if started.is_err() {
        with(scope, |k| {
            k.working = false;
            let undone = k.jobs.drain(..).map(|job| job.news(false));
            k.news.extend(undone);
        });
    }
}

/// The next request, if there is one.
fn do_one(scope: u64) -> bool {
    let next = with(scope, |k| {
        let job = k.jobs.pop_front();
        k.working = job.is_some();
        job.map(|job| (job, k.store.clone(), Arc::clone(&k.store_in_flight)))
    });
    let Some((job, store, in_flight)) = next else {
        return false;
    };
    // The lock is not held while the store thinks: a frame asks how it stands.
    let mut timed_out = false;
    let done = store.is_some_and(|store| match &job {
        Job::Keep(place, creds) => {
            let name = name_of(place);
            let packed = pack(creds);
            let s = Arc::clone(&store);
            let n = name.clone();
            match call_store(&in_flight, STORE_TIMEOUT, move || s.save(&n, &packed)) {
                Ok(Ok(())) => true,
                Ok(Err(_)) => {
                    // It goes off the list, so neither the one before nor half of this one may
                    // stay behind where nothing could forget it.
                    if matches!(
                        call_store(&in_flight, STORE_TIMEOUT, move || store.forget(&name)),
                        Err(StoreCallError::Timeout)
                    ) {
                        timed_out = true;
                        log::warn!("{STORE_TIMEOUT_MSG}");
                    }
                    false
                }
                Err(StoreCallError::Timeout) => {
                    timed_out = true;
                    log::warn!("{STORE_TIMEOUT_MSG}");
                    false
                }
                Err(StoreCallError::Failed) => false,
            }
        }
        Job::Forget(place) => {
            let name = name_of(place);
            match call_store(&in_flight, STORE_TIMEOUT, move || store.forget(&name)) {
                Ok(Ok(())) => true,
                Err(StoreCallError::Timeout) => {
                    timed_out = true;
                    log::warn!("{STORE_TIMEOUT_MSG}");
                    false
                }
                Ok(Err(_)) | Err(StoreCallError::Failed) => false,
            }
        }
    });
    if !done {
        log::warn!("the computer's password store did not do what lumap asked for a camera");
    }
    with(scope, |k| {
        if timed_out {
            let place = match &job {
                Job::Keep(place, _) | Job::Forget(place) => place.clone(),
            };
            k.silent.insert(place, Instant::now());
        }
        k.news.push(job.news(done));
    });
    true
}

/// The password remembered for the very place `url` is at. Asks the store the first time, which
/// can take a second, and one that did not give it no sooner than [`STORE_REST`] after.
///
/// # Errors
/// [`STORE_SILENT_MSG`] when there is one and the store did not give it.
pub(super) fn remembered_for(scope: u64, url: &str) -> Result<Option<CameraCredentials>, String> {
    let Some(place) = place_of(url) else {
        return Ok(None);
    };
    let known = with(scope, |k| {
        let has = k.places.contains(&place);
        let rests = k.silent.get(&place);
        let rests = rests.is_some_and(|at| at.elapsed() < STORE_REST);
        has.then(|| {
            (
                k.read.get(&place).cloned(),
                k.store.clone(),
                Arc::clone(&k.store_in_flight),
                rests,
            )
        })
    });
    let (store, in_flight) = match known {
        None => return Ok(None),
        Some((Some(creds), _, _, _)) => return Ok(Some(creds)),
        Some((None, _, _, true)) => return Err(STORE_SILENT_MSG.to_string()),
        Some((None, store, in_flight, false)) => (store, in_flight),
    };
    let name = name_of(&place);
    let outcome = match store {
        Some(store) => call_store(&in_flight, STORE_TIMEOUT, move || store.load(&name)),
        None => Err(StoreCallError::Failed),
    };
    let secret = match outcome {
        Ok(Ok(value)) => value,
        Err(StoreCallError::Timeout) => {
            log::warn!("{STORE_TIMEOUT_MSG}");
            with(scope, |k| k.silent.insert(place, Instant::now()));
            return Err(format!("{STORE_SILENT_MSG}: {STORE_TIMEOUT_MSG}"));
        }
        Ok(Err(_)) | Err(StoreCallError::Failed) => None,
    };
    let Some(creds) = secret.as_deref().and_then(unpack) else {
        log::warn!("the computer's password store did not give a camera's password");
        with(scope, |k| k.silent.insert(place, Instant::now()));
        return Err(STORE_SILENT_MSG.to_string());
    };
    Ok(with(scope, |k| {
        // Forgotten, or typed anew, while the store was asked.
        let still = k.places.contains(&place);
        still.then(|| k.read.entry(place).or_insert(creds).clone())
    }))
}

/// How the password of the camera `device` is now. Never waits.
#[must_use]
pub fn password_state(scope: u64, device: &str) -> PasswordState {
    let Some(url) = network_target(device) else {
        return PasswordState::default();
    };
    let Some(place) = place_of(&url) else {
        return PasswordState::default();
    };
    let typed = get_stream_credentials(device)
        .or_else(|| get_stream_credentials(&url))
        .filter(|c| !c.password.is_empty());
    with(scope, |k| {
        let has = typed.as_ref().or_else(|| k.read.get(&place));
        let refused = k.refused.get(&place).zip(has);
        PasswordState {
            remembered: k.places.contains(&place),
            busy: k.working,
            refused: refused.is_some_and(|(all, has)| all.iter().any(|no| same_words(no, has))),
        }
    })
}

/// A person typed a password for the camera `device`, or asked for another try with the one
/// lumap has: it may be sent once more. A remembered one is read again, because another lumap
/// window may have kept a newer one.
pub fn try_password_again(scope: u64, device: &str) {
    let places = places_of(scope, device);
    with(scope, |k| {
        for place in &places {
            k.refused.remove(place);
            k.silent.remove(place);
            if !k.working {
                k.read.remove(place);
            }
        }
    });
}

/// The camera `device` is opened again by hand: a store that did not give its password is asked
/// at once. A password the camera refused stays refused.
pub fn ask_store_again(scope: u64, device: &str) {
    let places = places_of(scope, device);
    with(scope, |k| {
        k.silent.retain(|place, _| !places.contains(place));
    });
}

/// The username and password one opening of a camera uses, and where they may go.
pub(super) struct Login {
    scope: u64,
    /// The address the camera is named by.
    named: String,
    /// Where its picture is: the same, unless the camera said otherwise when it was woken.
    now: String,
    creds: Option<CameraCredentials>,
    /// They were remembered, so they belong to one place and not to the whole host.
    remembered: bool,
    /// The place other cameras wait for this one to have tried its password at.
    leads: Option<String>,
    /// The call that wakes the camera goes without the password it refused there.
    withheld: bool,
    /// The camera did not let itself be woken with the password lumap has.
    not_woken: bool,
}

impl Drop for Login {
    fn drop(&mut self) {
        if let Some(place) = self.leads.take() {
            with(self.scope, |k| k.trying.remove(&place));
            TURN.notify_all();
        }
    }
}

/// True when the camera at `url` refused these very words before.
fn is_refused(scope: u64, url: &str, creds: &CameraCredentials) -> bool {
    let place = place_of(url);
    place.is_some_and(|place| {
        with(scope, |k| {
            let refused = k.refused.get(&place);
            refused.is_some_and(|all| all.iter().any(|no| same_words(no, creds)))
        })
    })
}

/// True when `has` is what was refused as `no`. A username left out was filled in from the show
/// when it was sent.
fn same_words(no: &CameraCredentials, has: &CameraCredentials) -> bool {
    no.password == has.password && (has.username.is_empty() || no.username == has.username)
}

/// Keeps in mind that the camera at `url` refused `creds`.
fn note_refused(scope: u64, url: &str, creds: &CameraCredentials) {
    let Some(place) = place_of(url) else {
        return;
    };
    with(scope, |k| {
        let refused = k.refused.entry(place).or_default();
        if !refused.contains(creds) {
            refused.push(creds.clone());
        }
    });
}

impl Login {
    /// `typed`, what a person gave for this session, or else what is remembered for `url`.
    ///
    /// # Errors
    /// The camera refused them before, or the store did not give them: it is not called.
    pub(super) fn find(
        scope: u64,
        url: &str,
        typed: Option<CameraCredentials>,
    ) -> Result<Self, String> {
        let mut login = Self {
            scope,
            named: url.to_string(),
            now: url.to_string(),
            creds: typed,
            remembered: false,
            leads: None,
            withheld: false,
            not_woken: false,
        };
        login.take_turn();
        login.recall()?;
        login.not_refused()?;
        Ok(login)
    }

    /// Waits while another camera at this place tries a password, once and not for long: eight
    /// cameras of one recorder that start together would send it a wrong one eight times.
    fn take_turn(&mut self) {
        let Some(place) = place_of(&self.now) else {
            return;
        };
        let typed = self.has_password();
        let mut all = lock(keepers());
        let k = all.entry(self.scope).or_default();
        if !typed && !k.places.contains(&place) {
            return;
        }
        if k.trying.insert(place.clone()) {
            self.leads = Some(place);
            return;
        }
        let scope = self.scope;
        let tries = |all: &mut HashMap<u64, Keeper>| {
            all.get(&scope).is_some_and(|k| k.trying.contains(&place))
        };
        drop(TURN.wait_timeout_while(all, TURN_WAIT, tries));
    }

    /// An error when the camera refused these very words where its picture is.
    fn not_refused(&self) -> Result<(), String> {
        let creds = self.creds.as_ref();
        if creds.is_some_and(|creds| is_refused(self.scope, &self.now, creds)) {
            return Err(PASSWORD_REFUSED_MSG.to_string());
        }
        Ok(())
    }

    fn has_password(&self) -> bool {
        self.creds.as_ref().is_some_and(|c| !c.password.is_empty())
    }

    /// Takes what is remembered for where the picture is when no password is held. It was kept
    /// with its own username, which counts more than one a show names.
    fn recall(&mut self) -> Result<(), String> {
        if self.has_password() {
            return Ok(());
        }
        if let Some(mut kept) = remembered_for(self.scope, &self.now)? {
            if kept.username.is_empty() {
                kept.username = self.creds.take().unwrap_or_default().username;
            }
            self.creds = Some(kept);
            self.remembered = true;
        }
        Ok(())
    }

    pub(super) fn creds(&self) -> Option<&CameraCredentials> {
        self.creds.as_ref()
    }

    /// What goes with the call that wakes the camera `device`: what was typed (which
    /// `maybe_wakeup` keeps to the camera's own host), or what is remembered for that very place.
    /// Nothing the camera refused there before, and nothing in the clear for an encrypted camera.
    pub(super) fn for_wakeup(&mut self, device: &str) -> Option<CameraCredentials> {
        let wakes = wakes_at(device)?;
        if falls_to_clear(&self.named, &wakes) {
            return None;
        }
        let creds = if self.remembered {
            remembered_for(self.scope, &wakes).ok().flatten()
        } else {
            self.creds.clone()
        }?;
        self.withheld = is_refused(self.scope, &wakes, &creds);
        (!self.withheld).then_some(creds)
    }

    /// The camera `device` answered the call that wakes it with `status`, having got `sent` from
    /// [`Self::for_wakeup`]. A password it refused is not sent there again: a camera that stays
    /// asleep for want of the right one is called every few seconds.
    ///
    /// # Errors
    /// Its picture is at the same place, where the same password is not tried a second time.
    pub(super) fn woken(
        &mut self,
        device: &str,
        sent: Option<&CameraCredentials>,
        status: Option<u16>,
    ) -> Result<(), String> {
        if status != Some(401) {
            return Ok(());
        }
        self.not_woken = self.withheld;
        let camera = CameraOrigin::of(&self.named);
        let wakes = wakes_at(device).filter(|w| camera.is_some_and(|c| c.allows(w)));
        if let Some((wakes, sent)) = wakes.zip(sent.filter(|c| !c.password.is_empty())) {
            note_refused(self.scope, &wakes, sent);
            self.not_woken = true;
        }
        self.not_refused()
    }

    /// The camera, just woken, has its picture at `url`: what is remembered for another place
    /// does not go there, nor what was typed for an encrypted address to a plain one.
    ///
    /// # Errors
    /// As [`Self::find`].
    pub(super) fn moved_to(&mut self, url: &str) -> Result<(), String> {
        self.now = url.to_string();
        let elsewhere = self.remembered && place_of(url) != place_of(&self.named);
        if elsewhere || falls_to_clear(&self.named, url) {
            self.creds = None;
            self.remembered = false;
        }
        self.recall()?;
        self.not_refused()
    }

    /// What to say when the camera did not open because of its password, and `None` when `why`
    /// is about something else. A password it refused is kept in mind, so it is not sent again
    /// and again.
    pub(super) fn refused(&self, why: &str) -> Option<String> {
        if !why.contains(AUTH_REQUIRED_MSG) {
            let asleep = self.not_woken;
            return asleep.then(|| PASSWORD_REFUSED_MSG.to_string());
        }
        let Some(creds) = self.creds.as_ref().filter(|_| self.has_password()) else {
            return Some(AUTH_REQUIRED_MSG.to_string());
        };
        for url in [&self.named, &self.now] {
            note_refused(self.scope, url, creds);
        }
        Some(PASSWORD_REFUSED_MSG.to_string())
    }
}

/// Tests the camera at `url` with the password remembered for that very place, where a person
/// said yes to an address there: that address alone is asked, no other port of its host. Without
/// one, or with one the camera refused before, it is tested with none. Takes some seconds.
pub fn probe_remembered(
    scope: u64,
    url: &str,
    bind_addr: Option<Ipv4Addr>,
    on_step: impl FnMut(&str),
) -> ProbeReport {
    let creds = place_of(url)
        .filter(|place| has_a_yes_at(scope, place))
        .and_then(|_| remembered_for(scope, url).ok().flatten())
        .filter(|creds| !is_refused(scope, url, creds));
    let mut config = ProbeConfig {
        scope,
        only_this_address: creds.is_some(),
        ..ProbeConfig::default()
    };
    if creds.is_some() {
        let port = parse_camera_url(url).map(|u| u.port);
        config.scan_ports = port.into_iter().collect();
    }
    let report = probe_camera_with_config(url, bind_addr, creds.as_ref(), &config, on_step);
    if let Some(creds) = creds.filter(|_| report.needs_auth) {
        note_refused(scope, url, &creds);
    }
    report
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "remembered_tests.rs"]
mod tests;
