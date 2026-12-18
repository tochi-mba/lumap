//! Non-blocking local microphone capture, privacy gating, wake-word, and offline STT setup
//! for the AI Companion (`companion-real-ears`).

use super::Editor;
pub use lumap_core::companion::privacy::*;
use lumap_core::companion::{CompanionEventKind, CompanionMood, CompanionTurn};
use lumap_sources::live_input::background;
use lumap_sources::live_input::gamepad::GamepadButtons;
use lumap_sources::live_input::os::{host_platform, HostPlatform};
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Platform filename for the separate ear helper executable.
#[must_use]
pub const fn ears_helper_exe_name() -> &'static str {
    match host_platform() {
        HostPlatform::Windows => "lumap-ears.exe",
        HostPlatform::MacOs | HostPlatform::Linux | HostPlatform::Other => "lumap-ears",
    }
}

/// Locates `lumap-ears` beside the running `lumap` executable, when installed.
#[must_use]
pub fn find_ears_helper() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.join(ears_helper_exe_name()))
        .filter(|p| p.is_file())
}

fn pipe_ear_stream(r: impl Read + Send + 'static, tx: Sender<EarEvent>, is_err: bool) {
    let name = if is_err {
        "lumap-ears-stderr"
    } else {
        "lumap-ears-stdout"
    };
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                let ev = if is_err {
                    let m = line.trim().to_string();
                    (!m.is_empty()).then_some(EarEvent::Error {
                        message: m,
                        recoverable: true,
                    })
                } else {
                    parse_ear_line(&line)
                };
                if ev.is_some_and(|e| tx.send(e).is_err()) {
                    break;
                }
            }
        });
}

/// Privacy-gated background subprocess bridge (`lumap-ears` or `LUMAP_STT_CMD`).
#[derive(Default)]
pub struct SystemMicStt {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    rx: Option<Receiver<EarEvent>>,
    last_sent_ctrl: Option<EarControl>,
    retry_after: Option<Instant>,
    ptt_active: bool,
}

impl SystemMicStt {
    fn resolve_command(models_dir: Option<&Path>) -> Option<(String, Vec<String>)> {
        if let Ok(raw) = std::env::var("LUMAP_STT_CMD") {
            let parts = split_command_line(&raw);
            if let Some((prog, args)) = parts.split_first() {
                return Some((prog.clone(), args.to_vec()));
            }
        }
        let dir = models_dir.map(|d| vec!["--models-dir".into(), d.to_string_lossy().into()]);
        Some((
            find_ears_helper()?.to_string_lossy().into(),
            dir.unwrap_or_default(),
        ))
    }

    fn stop_or_reap(&mut self, force: bool) {
        let dead = self
            .child
            .as_mut()
            .is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
        if force || dead {
            (self.stdin, self.last_sent_ctrl) = (None, None);
            if let Some(mut c) = self.child.take() {
                if force {
                    let _ = c.kill();
                }
                let _ = c.wait();
            }
            if !force && dead {
                self.retry_after = Some(Instant::now() + Duration::from_secs(3));
            }
        }
    }

    fn spawn_and_sync(&mut self, ctrl: &EarControl) {
        if self.child.is_none() && self.retry_after.is_none_or(|t| Instant::now() >= t) {
            if let Some((prog, args)) = Self::resolve_command(ctrl.models_dir.as_deref()) {
                let mut cmd = background(&prog);
                cmd.args(&args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                match cmd.spawn() {
                    Ok(mut ch) => {
                        let (tx, rx) = channel();
                        if let Some(o) = ch.stdout.take() {
                            pipe_ear_stream(o, tx.clone(), false);
                        }
                        if let Some(e) = ch.stderr.take() {
                            pipe_ear_stream(e, tx, true);
                        }
                        self.stdin = ch.stdin.take();
                        self.child = Some(ch);
                        self.rx = Some(rx);
                        self.last_sent_ctrl = None;
                        self.retry_after = None;
                    }
                    Err(e) => {
                        self.retry_after = Some(Instant::now() + Duration::from_secs(3));
                        let (tx, rx) = channel();
                        let message = format!("Could not start ear helper {prog:?}: {e}");
                        let _ = tx.send(EarEvent::Error {
                            message,
                            recoverable: false,
                        });
                        self.rx = Some(rx);
                    }
                }
            }
        }
        if self.last_sent_ctrl.as_ref() != Some(ctrl) {
            if let Some(stdin) = &mut self.stdin {
                let line = json!({ "type": "control", "push_to_talk": ctrl.push_to_talk, "ptt_active": ctrl.ptt_active, "deaf": ctrl.deaf, "wake_word": ctrl.wake_word }).to_string();
                if writeln!(stdin, "{line}").is_ok() && stdin.flush().is_ok() {
                    self.last_sent_ctrl = Some(ctrl.clone());
                }
            }
        }
    }
}

impl Drop for SystemMicStt {
    fn drop(&mut self) {
        self.stop_or_reap(true);
    }
}

impl MicSttBridge for SystemMicStt {
    fn poll_events(&mut self) -> Vec<EarEvent> {
        self.stop_or_reap(false);
        self.rx
            .as_ref()
            .map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect())
            .unwrap_or_default()
    }
    fn set_push_to_talk(&mut self, active: bool) {
        self.ptt_active = active;
    }
    fn sync_control(&mut self, ctrl: &EarControl) {
        self.ptt_active = ctrl.ptt_active;
        self.stop_or_reap(false);
        if ctrl.should_run {
            self.spawn_and_sync(ctrl);
        } else {
            self.stop_or_reap(true);
        }
    }
    fn is_running(&self) -> bool {
        self.child.is_some()
    }
    fn is_available(&self) -> bool {
        Self::resolve_command(None).is_some()
    }
}

fn set_dl_progress(sid: u64, step: &str, progress: f32) {
    with_ears(sid, |e| {
        e.models_override = Some(VoiceModelStage::Downloading {
            step: step.into(),
            progress,
        });
    });
}

/// Candidate folders searched for offline voice models (never panics).
#[must_use]
pub fn voice_models_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(env_dir) = std::env::var_os("LUMAP_MODELS") {
        let b = PathBuf::from(env_dir);
        dirs.extend([b.join("voice"), b]);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            dirs.push(p.join("models/voice"));
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        dirs.push(local.join("lumap/models/voice"));
    }
    dirs
}

/// Writable target folder for user-requested offline voice model downloads.
#[must_use]
pub fn writable_voice_models_dir() -> PathBuf {
    if let Some(env_dir) = std::env::var_os("LUMAP_MODELS") {
        return PathBuf::from(env_dir).join("voice");
    }
    if let Some(p) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        if p.join("models").is_dir() {
            return p.join("models/voice");
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("lumap/models/voice")
}

fn inspect_voice_models_any() -> VoiceModelStage {
    let dirs = voice_models_search_dirs();
    for d in &dirs {
        let st = inspect_voice_models_in(d);
        if matches!(st, VoiceModelStage::Ready { .. }) {
            return st;
        }
    }
    inspect_voice_models_in(dirs.first().unwrap_or(&writable_voice_models_dir()))
}

/// Pluggable downloader for offline voice models (`CurlVoiceModelDownloader` in production).
pub trait VoiceModelDownloader: Send + 'static {
    /// Downloads `url` to `dest`, checking `cancel` periodically so cancellation is prompt.
    fn download(&self, url: &str, dest: &Path, cancel: &AtomicBool) -> Result<(), String>;
    /// Unpacks `.tar.bz2` archive `archive` into `dest_dir`.
    fn unpack_tar_bz2(&self, archive: &Path, dest_dir: &Path) -> Result<(), String>;
}

/// Default offline voice model downloader using system `curl` and `tar`.
#[derive(Debug, Default)]
pub struct CurlVoiceModelDownloader;

fn wait_bg_cmd(
    mut child: Child,
    cancel: Option<&AtomicBool>,
    fallback: &str,
) -> Result<(), String> {
    let stderr = child.stderr.take();
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = (child.kill(), child.wait());
            return Err("Download stopped.".into());
        }
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut buf = String::new();
                if let Some(s) = stderr {
                    let _ = BufReader::new(s).read_to_string(&mut buf);
                }
                let m = buf.trim();
                return Err(if m.is_empty() { fallback } else { m }.into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(format!("{fallback} ({e})")),
        }
    }
}

impl VoiceModelDownloader for CurlVoiceModelDownloader {
    fn download(&self, url: &str, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
        if cancel.load(Ordering::Relaxed) {
            return Err("Download stopped.".into());
        }
        let mut cmd = background("curl");
        cmd.args(["-fsSL", "--max-time", "1800", "-o"])
            .arg(dest)
            .arg(url);
        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start curl: {e}"))?;
        wait_bg_cmd(child, Some(cancel), "Model download failed.")
    }

    fn unpack_tar_bz2(&self, archive: &Path, dest_dir: &Path) -> Result<(), String> {
        let mut cmd = background("tar");
        cmd.args(["-xjf"]).arg(archive).arg("-C").arg(dest_dir);
        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not run tar: {e}"))?;
        wait_bg_cmd(child, None, "Could not unpack voice model archive.")
    }
}

fn verify_and_install_voice_models(
    dl: &dyn VoiceModelDownloader,
    dest_dir: &Path,
    cancel: &AtomicBool,
    progress: &impl Fn(&str, f32),
) -> Result<VoiceModelStage, String> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Cannot create {}: {e}", dest_dir.display()))?;
    let m_dir = dest_dir.join(MOONSHINE_BASE_DIR);
    let vad_ok = dest_dir.join(SILERO_VAD_FILE).is_file();
    let m_ok = MOONSHINE_REQUIRED_FILES
        .iter()
        .all(|f| m_dir.join(f).is_file());
    let vad = (
        SILERO_VAD_URL,
        SILERO_VAD_FILE,
        SILERO_VAD_SHA256,
        "Silero VAD (0.6 MB)",
        0.08,
        false,
        vad_ok,
    );
    let moon = (
        MOONSHINE_BASE_URL,
        MOONSHINE_BASE_ARCHIVE,
        MOONSHINE_BASE_SHA256,
        "Moonshine English (~239 MB)",
        0.35,
        true,
        m_ok,
    );
    for (url, file, sha, label, pct, tar, done) in [vad, moon] {
        if done {
            continue;
        }
        let part = dest_dir.join(format!("{file}.part"));
        progress(&format!("Downloading {label}…"), pct);
        dl.download(url, &part, cancel)?;
        progress(&format!("Checking {label} SHA-256…"), pct + 0.35);
        if !crate::update::offer::sha256_file_hex(&part)?.eq_ignore_ascii_case(sha) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{label} download failed its SHA-256 check."));
        }
        if tar {
            progress("Unpacking Moonshine English…", 0.90);
            let res = dl.unpack_tar_bz2(&part, dest_dir);
            let _ = std::fs::remove_file(&part);
            res?;
        } else {
            std::fs::rename(&part, dest_dir.join(file))
                .map_err(|e| format!("Cannot save {file}: {e}"))?;
        }
    }
    match inspect_voice_models_in(dest_dir) {
        ready @ VoiceModelStage::Ready { .. } => Ok(ready),
        _ => Err("Downloaded voice archive was missing expected model files.".into()),
    }
}

#[derive(Default)]
struct EarsSessionEntry {
    snapshot: EarsSnapshot,
    ui_ptt_active: bool,
    models_override: Option<VoiceModelStage>,
    download_cancel: Option<Arc<AtomicBool>>,
    download_done_at: Option<VoiceModelStage>,
}

fn with_ears<R>(sid: u64, f: impl FnOnce(&mut EarsSessionEntry) -> R) -> R {
    static STORE: OnceLock<Mutex<HashMap<u64, EarsSessionEntry>>> = OnceLock::new();
    f(STORE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(sid)
        .or_default())
}

#[derive(Default)]
struct HubState {
    action_ptt: bool,
    started: OnceLock<Instant>,
    test_clock_s: Option<f64>,
    stream_offset_s: f64,
    ptt_tracker: SoundIntervalTracker,
    deaf_tracker: SoundIntervalTracker,
    follow_up_until_s: Option<f64>,
    last_question_sig: Option<String>,
    mic_open: bool,
    device_name: Option<String>,
    level: f32,
    partial: Option<String>,
    error: Option<String>,
    listening_mood_active: bool,
    last_models_check: Option<Instant>,
    cached_models: Option<VoiceModelStage>,
}

impl HubState {
    fn reset_live(&mut self, clear_device: bool) {
        self.mic_open = false;
        self.level = 0.0;
        self.partial = None;
        self.follow_up_until_s = None;
        if clear_device {
            self.device_name = None;
            self.stream_offset_s = 0.0;
        }
    }

    fn apply_event(
        &mut self,
        ev: EarEvent,
        now_s: f64,
        allow: bool,
    ) -> Option<(String, Option<f64>, Option<f64>)> {
        match ev {
            EarEvent::Open { at_s, device } => {
                (self.mic_open, self.device_name, self.error) = (true, device, None);
                if let Some(t) = at_s {
                    self.stream_offset_s = now_s - t;
                }
            }
            EarEvent::Close { .. } => {
                (self.mic_open, self.level, self.partial) = (false, 0.0, None);
            }
            EarEvent::Level { rms, .. } => self.level = if allow { rms } else { 0.0 },
            EarEvent::Partial { text, .. } => {
                self.partial = allow.then_some(text).filter(|s| !s.is_empty());
            }
            EarEvent::Error { message, .. } => self.error = Some(message),
            EarEvent::Final {
                text,
                start_s,
                end_s,
            } => {
                self.partial = None;
                return Some((text, start_s, end_s));
            }
        }
        None
    }

    fn decide(
        &self,
        text: &str,
        s0: Option<f64>,
        s1: Option<f64>,
        now_s: f64,
        ptt: bool,
        wake: &str,
    ) -> UtteranceDecision {
        let a = s0.map(|t| t + self.stream_offset_s);
        let b = s1.map(|t| t + self.stream_offset_s);
        let span = (
            a.or(b).unwrap_or(now_s),
            b.unwrap_or_else(|| a.map_or(now_s, |t| t.max(now_s))),
        );
        let follow = self.follow_up_until_s.is_some_and(|u| now_s <= u);
        decide_utterance(
            text,
            span,
            follow,
            ptt,
            wake,
            &self.ptt_tracker,
            &self.deaf_tracker,
        )
    }
}

/// Companion microphone runtime hub holding push-to-talk, sound-time windows, and bridge.
pub struct CompanionMicHub {
    /// True while push-to-talk key/button/controller is currently held down.
    pub push_to_talk_active: bool,
    bridge: Box<dyn MicSttBridge>,
    s: HubState,
}

impl Default for CompanionMicHub {
    fn default() -> Self {
        let s = HubState {
            ptt_tracker: SoundIntervalTracker::new(PTT_PRE_ROLL_SECS, PTT_POST_ROLL_SECS),
            deaf_tracker: SoundIntervalTracker::new(0.0, SELF_SPEECH_DEAF_TAIL_SECS),
            ..HubState::default()
        };
        Self {
            push_to_talk_active: false,
            bridge: Box::new(SystemMicStt::default()),
            s,
        }
    }
}

impl CompanionMicHub {
    /// Replaces the active STT backend (used in tests via [`FakeMicStt`]).
    pub fn set_bridge(&mut self, bridge: Box<dyn MicSttBridge>) {
        self.bridge = bridge;
        self.s.reset_live(true);
    }

    /// Updates push-to-talk active state from UI/actions and stamps the sound timeline.
    pub fn set_push_to_talk(&mut self, active: bool) {
        (self.s.action_ptt, self.push_to_talk_active) = (active, active);
        let now_s = self.now_secs();
        self.s.ptt_tracker.set_active(active, now_s);
        self.bridge.set_push_to_talk(active);
    }

    /// Overrides the hub's monotonic clock in deterministic unit tests.
    pub fn set_clock_for_test(&mut self, secs: f64) {
        self.s.test_clock_s = Some(secs);
    }

    /// Returns the hub's current monotonic seconds.
    #[must_use]
    pub fn now_secs(&self) -> f64 {
        self.s.test_clock_s.unwrap_or_else(|| {
            self.s
                .started
                .get_or_init(Instant::now)
                .elapsed()
                .as_secs_f64()
        })
    }

    /// Opens a 6-second follow-up listening window from `now_secs()`.
    pub fn open_follow_up_window(&mut self) {
        self.s.follow_up_until_s = Some(self.now_secs() + FOLLOW_UP_WINDOW_SECS);
    }

    fn models_stage(&mut self, sid: u64) -> VoiceModelStage {
        if let Some(st) = with_ears(sid, |e| {
            if let Some(done) = e.download_done_at.take() {
                e.models_override = Some(done.clone());
                (self.s.cached_models, self.s.last_models_check) =
                    (Some(done), Some(Instant::now()));
            }
            e.models_override.clone()
        }) {
            return st;
        }
        if self
            .s
            .last_models_check
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
            || self.s.cached_models.is_none()
        {
            (self.s.cached_models, self.s.last_models_check) =
                (Some(inspect_voice_models_any()), Some(Instant::now()));
        }
        self.s
            .cached_models
            .clone()
            .unwrap_or_else(inspect_voice_models_any)
    }

    fn store_snapshot(
        &self,
        sid: u64,
        gate: EarsGate,
        models: VoiceModelStage,
        listening_now: bool,
        now_s: f64,
        ptt_active: bool,
    ) {
        let snap = EarsSnapshot {
            gate,
            helper_available: self.bridge.is_available(),
            helper_running: self.bridge.is_running(),
            mic_open: self.s.mic_open,
            device_name: self.s.device_name.clone(),
            listening_now,
            level: self.s.level,
            partial: self.s.partial.clone(),
            error: self.s.error.clone(),
            follow_up_remaining_secs: self
                .s
                .follow_up_until_s
                .map_or(0.0, |u| (u - now_s).max(0.0)),
            ptt_active,
            models,
            testing_fake: self.bridge.is_fake(),
        };
        with_ears(sid, |e| e.snapshot = snap);
    }
}

impl Editor {
    /// Reads the latest non-blocking ear status snapshot for the UI panel.
    #[must_use]
    pub fn ears_snapshot(&self) -> EarsSnapshot {
        let cfg = &self.project.companion;
        let gate = evaluate_ears_gate(
            cfg,
            !self.wall_can_be_borrowed(),
            self.companion.voice.is_speaking(),
        );
        with_ears(self.session_id, |e| {
            let mut snap = e.snapshot.clone();
            if e.snapshot.gate == EarsGate::CompanionOff && cfg.enabled {
                snap.gate = gate;
            }
            if let Some(over) = &e.models_override {
                snap.models = over.clone();
            } else if matches!(snap.models, VoiceModelStage::Missing { .. }) {
                snap.models = inspect_voice_models_any();
            }
            snap
        })
    }

    /// Updates UI push-to-talk hold state immediately for this session.
    pub fn set_ears_ui_ptt(&mut self, active: bool) {
        with_ears(self.session_id, |e| {
            (e.ui_ptt_active, e.snapshot.ptt_active) = (active, active);
        });
    }

    /// Clears any sticky ear error banner once the user dismisses it.
    pub fn clear_ears_error(&mut self) {
        with_ears(self.session_id, |e| {
            e.snapshot.error = None;
            if matches!(e.models_override, Some(VoiceModelStage::Failed { .. })) {
                e.models_override = None;
                e.snapshot.models = inspect_voice_models_any();
            }
        });
    }

    /// Starts downloads + SHA-256 checks for optional offline voice models in the background.
    pub fn start_voice_model_download(&mut self) {
        self.start_voice_model_download_with(
            Box::new(CurlVoiceModelDownloader),
            writable_voice_models_dir(),
        );
    }

    /// Starts background voice model download using a custom downloader and destination folder.
    pub fn start_voice_model_download_with(
        &mut self,
        downloader: Box<dyn VoiceModelDownloader>,
        dest_dir: PathBuf,
    ) {
        let sid = self.session_id;
        if with_ears(sid, |e| {
            matches!(e.models_override, Some(VoiceModelStage::Downloading { .. }))
        }) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = Arc::clone(&cancel);
        with_ears(sid, |e| e.download_cancel = Some(cancel));
        set_dl_progress(sid, "Starting model download…", 0.02);
        let _ = std::thread::Builder::new()
            .name("lumap-voice-models-dl".into())
            .spawn(move || {
                let outcome = verify_and_install_voice_models(
                    downloader.as_ref(),
                    &dest_dir,
                    &cancel_bg,
                    &|s, p| set_dl_progress(sid, s, p),
                );
                let stage = outcome.unwrap_or_else(|m| {
                    if cancel_bg.load(Ordering::Relaxed) {
                        inspect_voice_models_in(&dest_dir)
                    } else {
                        VoiceModelStage::Failed { message: m }
                    }
                });
                with_ears(sid, |e| {
                    e.download_cancel = None;
                    e.download_done_at = Some(stage);
                });
            });
    }

    /// Cancels an in-progress offline voice model download without blocking the UI.
    pub fn cancel_voice_model_download(&mut self) {
        let sid = self.session_id;
        if with_ears(sid, |e| {
            if let Some(f) = &e.download_cancel {
                f.store(true, Ordering::Relaxed);
            }
            matches!(e.models_override, Some(VoiceModelStage::Downloading { .. }))
        }) {
            set_dl_progress(sid, "Stopping download…", 0.0);
        }
    }

    fn sync_question_and_face(
        &mut self,
        hub: &mut CompanionMicHub,
        gate: EarsGate,
        listening_now: bool,
    ) {
        let q = self
            .companion
            .tell
            .context
            .open_question
            .as_ref()
            .map(|q| q.message.clone())
            .or_else(|| {
                if let CompanionTurn::AskedYou { question, .. } = &self.companion.turn.turn {
                    Some(question.clone())
                } else {
                    None
                }
            });
        if q.is_some() && q != hub.s.last_question_sig && gate.allows_helper_process() {
            hub.open_follow_up_window();
        }
        hub.s.last_question_sig = q;
        let (s, c) = (&mut hub.s, &mut self.companion);
        let mut mood = None;
        if listening_now && !s.listening_mood_active {
            if matches!(
                c.turn.turn,
                CompanionTurn::Idle | CompanionTurn::AskedYou { .. }
            ) {
                c.turn.start_listening(c.camera_person);
                mood = Some(CompanionMood::Listening);
            }
            s.listening_mood_active = true;
        } else if !listening_now && s.listening_mood_active {
            if matches!(c.turn.turn, CompanionTurn::Listening) {
                mood = Some(c.turn.finish());
            }
            s.listening_mood_active = false;
        }
        if let Some(m) = mood {
            c.mood = m;
            self.push_companion_render_state(self.companion.turn_clock);
        }
    }

    fn pad_push_to_talk(&self) -> bool {
        let share = GamepadButtons::SHARE;
        let local = self.game.gamepad_state.connected && self.game.gamepad_state.buttons.has(share);
        let remote_state = self.remote_pad();
        let remote = remote_state.connected && remote_state.buttons.has(share);
        !self.builtin_game_active() && !self.project.game.enabled && (remote || local)
    }

    fn drain_mic_events(
        &mut self,
        hub: &mut CompanionMicHub,
        gate: EarsGate,
        now_s: f64,
        ptt_mode: bool,
        wake: &str,
    ) -> usize {
        let mut emitted = 0usize;
        for ev in hub.bridge.poll_events() {
            let Some((text, s0, s1)) = hub.s.apply_event(ev, now_s, gate.allows_capture()) else {
                continue;
            };
            match hub.s.decide(&text, s0, s1, now_s, ptt_mode, wake) {
                UtteranceDecision::Emit(utt) => {
                    hub.s.follow_up_until_s = None;
                    let data = json!({ "transcript": utt, "push_to_talk": ptt_mode });
                    self.push_companion_event(
                        CompanionEventKind::UserSpeech,
                        format!("User said: {utt}"),
                        None,
                        Some(data),
                    );
                    self.remote_dirty = true;
                    let _ = self.tell_companion(&utt, super::companion_tell::TellFrom::Speech);
                    emitted += 1;
                }
                UtteranceDecision::OpenFollowUp => hub.open_follow_up_window(),
                UtteranceDecision::Drop if hub.s.follow_up_until_s.is_some_and(|u| now_s <= u) => {
                    hub.s.follow_up_until_s = None;
                }
                UtteranceDecision::Drop => {}
            }
        }
        emitted
    }

    /// Evaluates privacy gates, manages the ear helper, drains events, and emits `UserSpeech`.
    pub fn poll_companion_mic(&mut self, hub: &mut CompanionMicHub) -> usize {
        let (now_s, cfg) = (hub.now_secs(), self.project.companion.clone());
        let ptt_held = hub.s.action_ptt
            || with_ears(self.session_id, |e| e.ui_ptt_active)
            || self.pad_push_to_talk();
        hub.push_to_talk_active = ptt_held;
        hub.s.ptt_tracker.set_active(ptt_held, now_s);
        let bubble = self
            .companion
            .speech
            .as_ref()
            .is_some_and(|s| s.speaking && self.companion.turn_clock <= s.expires_at);
        hub.s.deaf_tracker.set_active(
            self.companion.voice.is_speaking() || (cfg.speak_audio && bubble),
            now_s,
        );
        let self_deaf = hub.s.deaf_tracker.is_active_or_tail(now_s);
        let gate = evaluate_ears_gate(&cfg, !self.wall_can_be_borrowed(), self_deaf);
        let (wake_word, models) = (
            effective_wake_word(&cfg).to_string(),
            hub.models_stage(self.session_id),
        );
        let models_dir = match &models {
            VoiceModelStage::Ready { path, .. } => Some(path.clone()),
            _ => None,
        };
        hub.bridge.sync_control(&EarControl {
            should_run: gate.allows_helper_process(),
            push_to_talk: cfg.mic.push_to_talk,
            ptt_active: ptt_held,
            deaf: self_deaf,
            wake_word: wake_word.clone(),
            models_dir,
        });
        let (emitted, listening_now) = if gate.allows_helper_process() {
            self.sync_question_and_face(hub, gate, false);
            let emitted = self.drain_mic_events(hub, gate, now_s, cfg.mic.push_to_talk, &wake_word);
            let follow_open = hub.s.follow_up_until_s.is_some_and(|u| now_s <= u);
            if !follow_open {
                hub.s.follow_up_until_s = None;
            }
            (
                emitted,
                gate.allows_capture() && ((cfg.mic.push_to_talk && ptt_held) || follow_open),
            )
        } else {
            let _ = hub.bridge.poll_events();
            hub.s.reset_live(false);
            (0, false)
        };
        self.sync_question_and_face(hub, gate, listening_now);
        hub.store_snapshot(
            self.session_id,
            gate,
            models,
            listening_now,
            now_s,
            ptt_held,
        );
        emitted
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::companion::{PrivacyTier, SpeechBubble};
    use lumap_core::project::demo_project;

    struct Rig {
        ed: Editor,
        hub: CompanionMicHub,
        fake: FakeMicStt,
    }
    impl Rig {
        fn new() -> Self {
            let (mut ed, fake, mut hub) = (
                Editor::new(demo_project(), None),
                FakeMicStt::default(),
                CompanionMicHub::default(),
            );
            ed.project.companion.enabled = true;
            ed.project.companion.name = "Nova".into();
            hub.set_bridge(Box::new(fake.clone()));
            Self { ed, hub, fake }
        }
        fn poll(&mut self, t: f64, want: usize) {
            self.hub.set_clock_for_test(t);
            assert_eq!(self.ed.poll_companion_mic(&mut self.hub), want);
        }
        fn ptt(&mut self, t: f64, held: bool) {
            self.hub.set_clock_for_test(t);
            self.hub.set_push_to_talk(held);
            self.poll(t, 0);
        }
        fn say(&mut self, t: f64, msg: &str, s: f64, e: f64, want: usize) {
            self.fake.push_final(msg, Some(s), Some(e));
            self.poll(t, want);
        }
        fn batch(&mut self, msgs: &[&str], ptt: bool, want: usize) {
            let v = msgs.iter().map(|s| (*s).to_string()).collect();
            self.hub
                .set_bridge(Box::new(FakeMicStt::with_transcripts(v, ptt)));
            assert_eq!(self.ed.poll_companion_mic(&mut self.hub), want);
        }
    }

    #[test]
    fn wake_word_ptt_mute_and_show_pause_gate_companion_mic_events() {
        let mut r = Rig::new();
        let m = &mut r.ed.project.companion.mic;
        (m.enabled, m.push_to_talk, m.wake_word) = (true, false, "Nova".into());
        r.batch(&["chatter", "Nova, dim the doorway"], false, 1);
        let j = r.ed.cached_companion_events_json();
        let evs = j["events"].as_array().unwrap();
        assert_eq!(
            (evs.len(), evs[0]["data"]["transcript"].as_str()),
            (1, Some("dim the doorway"))
        );

        r.ed.project.companion.mic.muted = true;
        r.batch(&["Nova, turn brighter"], false, 0);
        r.ed.project.companion.mic.muted = false;
        r.ed.project.companion.mic.push_to_talk = true;
        r.hub.set_push_to_talk(true);
        r.batch(&["switch to night look"], true, 1);
    }

    #[test]
    fn private_tier_never_starts_and_ptt_sound_stamps_and_wake_rename_and_deaf_work() {
        let mut r = Rig::new();
        r.fake.push_final("Nova, dim the doorway", None, None);
        PrivacyTier::Private.apply(&mut r.ed.project.companion);
        r.poll(1.0, 0);
        assert_eq!(r.fake.with_state(|s| s.start_count), 0);
        PrivacyTier::Open.apply(&mut r.ed.project.companion);
        // A transcript received while private must not leak into the next session.
        r.poll(2.0, 0);
        r.say(2.1, "Nova, dim the doorway", 2.0, 2.1, 1);
        assert_eq!(r.fake.with_state(|s| s.start_count), 1);
        PrivacyTier::Private.apply(&mut r.ed.project.companion);
        r.poll(3.0, 0);
        assert_eq!(r.fake.with_state(|s| (s.stop_count, s.running)), (1, false));

        PrivacyTier::AskFirst.apply(&mut r.ed.project.companion);
        r.ptt(10.0, true);
        r.ptt(12.0, false);
        r.say(13.0, "dim the doorway", 9.8, 12.4, 1);
        r.say(13.0, "chatter", 13.0, 14.0, 0);

        PrivacyTier::Open.apply(&mut r.ed.project.companion);
        r.ed.project.companion.name = "Lumen".into();
        r.ed.project.companion.speak_audio = true;
        r.say(15.0, "Hey Lumen", 14.5, 15.0, 0);
        assert_eq!(r.ed.companion.mood, CompanionMood::Listening);
        r.say(19.0, "dimmer", 18.2, 18.9, 1);
        r.ed.companion.speech = Some(SpeechBubble {
            text: "Hi!".into(),
            speaking: true,
            started_at: 0.0,
            expires_at: 30.0,
        });
        r.poll(22.0, 0);
        r.ed.companion.speech = None;
        r.say(23.0, "Lumen, dimmer", 22.4, 23.2, 0);
        r.ed.companion.turn.ask_you("Which shelf?", 40.0);
        r.poll(24.0, 0);
        r.say(26.0, "the left shelf", 25.4, 25.9, 1);
    }

    #[test]
    fn background_model_downloader_rejects_bad_sha256_and_clears_error() {
        struct BadDl;
        impl VoiceModelDownloader for BadDl {
            fn download(&self, _u: &str, d: &Path, _c: &AtomicBool) -> Result<(), String> {
                std::fs::write(d, b"bad").map_err(|e| e.to_string())
            }
            fn unpack_tar_bz2(&self, _a: &Path, _d: &Path) -> Result<(), String> {
                Ok(())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut ed = Editor::new(demo_project(), None);
        ed.start_voice_model_download_with(Box::new(BadDl), dir.path().to_path_buf());
        let is_failed =
            |e: &Editor| matches!(e.ears_snapshot().models, VoiceModelStage::Failed { .. });
        for _ in 0..40 {
            ed.poll_companion_mic(&mut CompanionMicHub::default());
            if is_failed(&ed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(is_failed(&ed));
        ed.clear_ears_error();
        assert!(matches!(
            ed.ears_snapshot().models,
            VoiceModelStage::Missing { .. }
        ));
    }
}
