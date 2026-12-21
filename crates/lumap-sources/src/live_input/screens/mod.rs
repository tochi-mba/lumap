//! Live window and display capture (`gfxcapture` through bundled `ffmpeg` on Windows,
//! with a deterministic [`FakeScreenBackend`] for tests).
//!
//! Opening a show never starts a capture automatically: a [`ScreenSource`] stays black and
//! [`ScreenStatus::Waiting`] until the session attaches a live [`ScreenTarget`]. Window titles
//! remain in memory for the picker only and are never logged or saved.
//!
//! A capture that will not start, or a whole-display capture that ends, is tried again after
//! the same pauses as a camera ([`Pause`]): 2, 4 and then every 8 seconds, never every frame.

pub mod fake;
pub mod types;
#[cfg(target_os = "windows")]
pub mod win;

pub use fake::{FakeScreenBackend, ScreenFrameFn};
pub use types::{
    clamp_even, fade_to_black, filters_have_gfxcapture, gfxcapture_args, gfxcapture_filter,
    is_all_black, parse_catalog_json, sanitize_app_name, CaptureRequest, DisplayEntry,
    ScreenBackend, ScreenCatalog, ScreenRect, ScreenRuntimeInfo, ScreenStatus, ScreenStream,
    ScreenTarget, WindowEntry, ERR_NO_GFXCAPTURE, ERR_ONLY_ON_WINDOWS, ERR_PID_MISMATCH,
    ERR_POWERSHELL_BLOCKED, ERR_PROJECTOR_DISPLAY, ERR_PROJECTOR_MOVED, ERR_WIN10_2004,
    HINT_ADMIN_WINDOW, HINT_COVERED, HINT_EDITOR_EXCLUDED, HINT_MENUS_NOTE, HINT_MINIMISED_NO_SIZE,
    HINT_PROTECTED_BLACK, MIN_EXCLUDE_BUILD,
};

use super::camera::Pause;
use crate::{Frame, FrameSource, SourceError, Standby};
use lumap_core::project::{ScreenShare, ScreenShows, SourceKind};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

const RESIZE_SETTLE: Duration = Duration::from_secs(1);
const FADE_TO_BLACK: Duration = Duration::from_millis(500);
const BLACK_HINT_AFTER: Duration = Duration::from_secs(10);
const STILL_AFTER: Duration = Duration::from_secs(2);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(not(target_os = "windows"))]
struct UnsupportedBackend;

#[cfg(not(target_os = "windows"))]
impl ScreenBackend for UnsupportedBackend {
    fn supported(&self) -> bool {
        false
    }

    fn catalog(&self) -> ScreenCatalog {
        ScreenCatalog::default()
    }

    fn check_capture_support(&self) -> Result<(), String> {
        Err(ERR_ONLY_ON_WINDOWS.to_string())
    }

    fn open(&self, _req: &CaptureRequest) -> Result<Arc<dyn ScreenStream>, SourceError> {
        use std::path::PathBuf;
        Err(SourceError::Video(
            PathBuf::from("screen"),
            ERR_ONLY_ON_WINDOWS.to_string(),
        ))
    }
}

/// Returns the platform's default [`ScreenBackend`] (Windows `gfxcapture`, or a planned stub elsewhere).
#[must_use]
pub fn backend() -> Arc<dyn ScreenBackend> {
    #[cfg(target_os = "windows")]
    {
        Arc::new(win::WinScreenBackend::default())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Arc::new(UnsupportedBackend)
    }
}

/// Returns a [`ScreenRuntime`] backed by the platform's default backend.
#[must_use]
pub fn runtime() -> Arc<ScreenRuntime> {
    ScreenRuntime::new(backend())
}

#[derive(Debug, Clone)]
struct Attachment {
    target: ScreenTarget,
    suggested_size: (u32, u32),
    fps: u32,
    cursor: bool,
    display: Option<String>,
    admin: bool,
    generation: u64,
}

type SharedStreamKey = (ScreenTarget, u32, u32, u32, bool);

#[derive(Default)]
struct RuntimeInner {
    attachments: HashMap<String, Attachment>,
    infos: HashMap<String, ScreenRuntimeInfo>,
    shared_streams: HashMap<SharedStreamKey, Weak<dyn ScreenStream>>,
    picker_open: bool,
    editor_monitor: Option<String>,
    moved_off: HashMap<String, String>,
    next_gen: u64,
}

/// Shared coordinator between [`ScreenSource`] instances and session UI state.
pub struct ScreenRuntime {
    backend: Arc<dyn ScreenBackend>,
    inner: Mutex<RuntimeInner>,
    open_gate: Mutex<()>,
}

impl ScreenRuntime {
    /// Creates a runtime wrapping `backend`.
    #[must_use]
    pub fn new(backend: Arc<dyn ScreenBackend>) -> Arc<Self> {
        Arc::new(Self {
            backend,
            inner: Mutex::new(RuntimeInner::default()),
            open_gate: Mutex::new(()),
        })
    }

    /// The underlying platform or fake backend.
    #[must_use]
    pub fn backend(&self) -> &Arc<dyn ScreenBackend> {
        &self.backend
    }

    /// True on platforms where screen capture is supported (Windows).
    #[must_use]
    pub fn supported(&self) -> bool {
        self.backend.supported()
    }

    /// Notifies the backend whether the picker is open so listing stops when idle.
    pub fn set_picker_open(&self, open: bool) {
        let active = {
            let mut g = lock(&self.inner);
            g.picker_open = open;
            g.picker_open || !g.attachments.is_empty()
        };
        self.backend.set_listing_active(active);
    }

    /// Updates which OS monitor currently hosts the editor window.
    pub fn set_editor_monitor(&self, monitor: Option<String>) {
        lock(&self.inner).editor_monitor = monitor;
    }

    /// Returns the OS monitor hosting the editor window, if known.
    #[must_use]
    pub fn editor_monitor(&self) -> Option<String> {
        lock(&self.inner).editor_monitor.clone()
    }

    /// Returns the latest catalog snapshot from the backend.
    #[must_use]
    pub fn catalog(&self) -> ScreenCatalog {
        self.backend.catalog()
    }

    /// Checks once whether `gfxcapture` is available.
    pub fn check_capture_support(&self) -> Result<(), String> {
        self.backend.check_capture_support()
    }

    /// Attaches a live window or display target to `source_id`.
    pub fn attach(
        &self,
        source_id: &str,
        target: ScreenTarget,
        suggested_size: (u32, u32),
        fps: u32,
        cursor: bool,
        display: Option<String>,
        admin: bool,
    ) {
        let active = {
            let mut g = lock(&self.inner);
            g.next_gen = g.next_gen.saturating_add(1);
            let generation = g.next_gen;
            g.moved_off.remove(source_id);
            g.attachments.insert(
                source_id.to_string(),
                Attachment {
                    target: target.clone(),
                    suggested_size,
                    fps: fps.max(1),
                    cursor,
                    display: display.clone(),
                    admin,
                    generation,
                },
            );
            let excluded = Self::display_matches(g.editor_monitor.as_deref(), target.display_id());
            g.infos.insert(
                source_id.to_string(),
                ScreenRuntimeInfo {
                    status: ScreenStatus::Starting,
                    target: Some(target),
                    size: None,
                    fps: fps.max(1),
                    display,
                    admin,
                    black_hint: false,
                    error: None,
                    moved_off_display: false,
                    editor_display_excluded: excluded,
                },
            );
            g.picker_open || !g.attachments.is_empty()
        };
        self.backend.set_listing_active(active);
    }

    /// Updates capture fps, cursor flag, or suggested size for an already attached source.
    pub fn update_attachment(
        &self,
        source_id: &str,
        suggested_size: (u32, u32),
        fps: u32,
        cursor: bool,
    ) {
        let mut g = lock(&self.inner);
        if let Some(att) = g.attachments.get_mut(source_id) {
            att.suggested_size = suggested_size;
            att.fps = fps.max(1);
            att.cursor = cursor;
        }
    }

    /// Detaches any active capture for `source_id` and returns to [`ScreenStatus::Waiting`].
    pub fn detach(&self, source_id: &str) {
        let active = {
            let mut g = lock(&self.inner);
            g.attachments.remove(source_id);
            g.infos.remove(source_id);
            g.moved_off.remove(source_id);
            g.picker_open || !g.attachments.is_empty()
        };
        self.backend.set_listing_active(active);
    }

    /// Ends any active whole-display capture on `display_id` when a projector window moves onto it.
    pub fn detach_for_moved_projector(&self, display_id: &str) -> Vec<String> {
        let (ended, active) = {
            let mut g = lock(&self.inner);
            let ended: Vec<String> = g
                .attachments
                .iter()
                .filter(|(_, att)| Self::display_matches(Some(display_id), att.target.display_id()))
                .map(|(id, _)| id.clone())
                .collect();
            for id in &ended {
                g.attachments.remove(id);
                g.moved_off
                    .insert(id.clone(), ERR_PROJECTOR_MOVED.to_string());
                if let Some(info) = g.infos.get_mut(id) {
                    info.status = ScreenStatus::Closed;
                    info.error = Some(ERR_PROJECTOR_MOVED.to_string());
                    info.moved_off_display = true;
                    info.editor_display_excluded = false;
                }
            }
            (ended, g.picker_open || !g.attachments.is_empty())
        };
        self.backend.set_listing_active(active);
        ended
    }

    /// Current live status and metadata for `source_id`.
    #[must_use]
    pub fn info(&self, source_id: &str) -> ScreenRuntimeInfo {
        if !self.supported() {
            return ScreenRuntimeInfo {
                status: ScreenStatus::OnlyOnWindows,
                error: Some(ERR_ONLY_ON_WINDOWS.to_string()),
                ..ScreenRuntimeInfo::default()
            };
        }
        lock(&self.inner)
            .infos
            .get(source_id)
            .cloned()
            .unwrap_or_default()
    }

    /// True while any attached source is capturing the whole display `display_id`.
    #[must_use]
    pub fn is_capturing_display(&self, display_id: &str) -> bool {
        lock(&self.inner)
            .attachments
            .values()
            .any(|att| Self::display_matches(Some(display_id), att.target.display_id()))
    }

    /// True while any capture is currently active on the editor's own display.
    #[must_use]
    pub fn editor_display_captured(&self) -> bool {
        let g = lock(&self.inner);
        let Some(ed) = g.editor_monitor.as_deref() else {
            return false;
        };
        g.attachments
            .values()
            .any(|att| Self::display_matches(Some(ed), att.target.display_id()))
    }

    /// True while any screen capture is active.
    #[must_use]
    pub fn any_active(&self) -> bool {
        !lock(&self.inner).attachments.is_empty()
    }

    /// Requests the OS to un-minimise and focus `hwnd`.
    pub fn restore_window(&self, hwnd: u64) -> Result<(), String> {
        self.backend.restore_window(hwnd)
    }

    fn display_matches(a: Option<&str>, b: Option<&str>) -> bool {
        fn norm(s: &str) -> &str {
            s.trim_start_matches('\\')
        }
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        !a.is_empty() && norm(a).eq_ignore_ascii_case(norm(b))
    }

    fn attachment(&self, source_id: &str) -> Option<Attachment> {
        lock(&self.inner).attachments.get(source_id).cloned()
    }

    fn moved_off_reason(&self, source_id: &str) -> Option<String> {
        lock(&self.inner).moved_off.get(source_id).cloned()
    }

    fn set_info(&self, source_id: &str, info: ScreenRuntimeInfo) {
        lock(&self.inner).infos.insert(source_id.to_string(), info);
    }

    fn open_shared(&self, req: &CaptureRequest) -> Result<Arc<dyn ScreenStream>, SourceError> {
        let _open_guard = lock(&self.open_gate);
        let key = (
            req.target.clone(),
            req.width.max(2),
            req.height.max(2),
            req.fps,
            req.cursor,
        );
        {
            let mut g = lock(&self.inner);
            g.shared_streams.retain(|_, w| w.strong_count() > 0);
            if let Some(existing) = g
                .shared_streams
                .get(&key)
                .and_then(Weak::upgrade)
                .filter(|s| s.error().is_none())
            {
                return Ok(existing);
            }
        }
        let opened = self.backend.open(req)?;
        let mut g = lock(&self.inner);
        if let Some(existing) = g
            .shared_streams
            .get(&key)
            .and_then(Weak::upgrade)
            .filter(|s| s.error().is_none())
        {
            return Ok(existing);
        }
        g.shared_streams.insert(key, Arc::downgrade(&opened));
        Ok(opened)
    }
}

/// Opens a [`SourceKind::Screen`] source; never spawns a capture on load.
#[must_use]
pub fn open_source_with(
    runtime: Arc<ScreenRuntime>,
    source_id: &str,
    share: ScreenShare,
) -> Box<dyn FrameSource> {
    Box::new(ScreenSource::new(runtime, source_id, share))
}

struct PendingOpen {
    req: CaptureRequest,
    generation: u64,
    rx: Receiver<Result<Arc<dyn ScreenStream>, String>>,
    ready: Option<Arc<dyn ScreenStream>>,
}

/// Live window or display [`FrameSource`].
pub struct ScreenSource {
    id: String,
    share: ScreenShare,
    runtime: Arc<ScreenRuntime>,
    stream: Option<Arc<dyn ScreenStream>>,
    active_req: Option<CaptureRequest>,
    active_gen: u64,
    pending: Option<PendingOpen>,
    resize_candidate: Option<((u32, u32), Instant)>,
    shown: Arc<Frame>,
    fade_from: Option<(Arc<Frame>, Instant)>,
    black_since: Option<Instant>,
    last_seen: u64,
    last_fresh_at: Option<Instant>,
    status: ScreenStatus,
    error: Option<String>,
    minimised: bool,
    closed_permanently: bool,
    display_lost: Option<(u64, String)>,
    /// When to try a capture that would not start, or that ended, again.
    pause: Pause,
    /// When the capture that runs started.
    started: Option<Instant>,
}

impl ScreenSource {
    /// Creates a new screen source in [`ScreenStatus::Waiting`] without starting any capture.
    #[must_use]
    pub fn new(runtime: Arc<ScreenRuntime>, id: &str, share: ScreenShare) -> Self {
        Self {
            id: id.to_string(),
            share,
            runtime,
            stream: None,
            active_req: None,
            active_gen: 0,
            pending: None,
            resize_candidate: None,
            shown: Arc::new(Frame::solid(16, 16, [0, 0, 0, 255])),
            fade_from: None,
            black_since: None,
            last_seen: 0,
            last_fresh_at: None,
            status: ScreenStatus::Waiting,
            error: None,
            minimised: false,
            closed_permanently: false,
            display_lost: None,
            pause: Pause::new(Instant::now()),
            started: None,
        }
    }

    /// Advances the source state at `now` and returns the frame to render (never waits).
    pub fn frame_at(&mut self, now: Instant) -> Arc<Frame> {
        if !self.runtime.supported() {
            self.status = ScreenStatus::OnlyOnWindows;
            self.error = Some(ERR_ONLY_ON_WINDOWS.to_string());
            self.publish_info(None, false);
            return Arc::clone(&self.shown);
        }
        if self.share.shows == ScreenShows::Unknown {
            self.clear_streams();
            self.status = ScreenStatus::ChooseAgain;
            self.publish_info(None, false);
            return Arc::clone(&self.shown);
        }
        let Some(att) = self.runtime.attachment(&self.id) else {
            return self.handle_unattached(now);
        };
        if att.generation != self.active_gen {
            self.reset_for_new_attachment(att.generation, now);
        }
        let catalog = self.runtime.catalog();
        self.poll_pending(now);
        self.reconcile_catalog(&att, &catalog, now);
        self.pull_latest_frame(now);
        self.advance_fade(now);
        self.publish_info(Some(&att), self.black_hint_active(now));
        Arc::clone(&self.shown)
    }

    fn handle_unattached(&mut self, now: Instant) -> Arc<Frame> {
        if let Some(reason) = self.runtime.moved_off_reason(&self.id) {
            if self.stream.is_some() {
                self.start_fade(now);
            }
            self.clear_streams();
            self.status = ScreenStatus::Closed;
            self.error = Some(reason);
            self.advance_fade(now);
            self.publish_info(None, false);
            return Arc::clone(&self.shown);
        }
        self.clear_streams();
        self.status = ScreenStatus::Waiting;
        self.error = None;
        self.black_since = None;
        self.shown = Arc::new(Frame::solid(16, 16, [0, 0, 0, 255]));
        self.publish_info(None, false);
        Arc::clone(&self.shown)
    }

    fn reset_for_new_attachment(&mut self, generation: u64, now: Instant) {
        self.clear_streams();
        self.active_gen = generation;
        // Something new was chosen: it is tried at once.
        self.pause = Pause::new(now);
        self.started = None;
        self.closed_permanently = false;
        self.display_lost = None;
        self.minimised = false;
        self.black_since = None;
        self.fade_from = None;
        self.error = None;
        self.status = ScreenStatus::Starting;
    }

    fn clear_streams(&mut self) {
        self.stream = None;
        self.active_req = None;
        self.pending = None;
        self.resize_candidate = None;
    }

    fn start_fade(&mut self, now: Instant) {
        if self.fade_from.is_none() {
            self.fade_from = Some((Arc::clone(&self.shown), now));
        }
    }

    fn advance_fade(&mut self, now: Instant) {
        let Some((from, started)) = &self.fade_from else {
            return;
        };
        let elapsed = now.saturating_duration_since(*started).as_secs_f32();
        let progress = (elapsed / FADE_TO_BLACK.as_secs_f32()).clamp(0.0, 1.0);
        self.shown = Arc::new(fade_to_black(from, progress));
        if progress >= 1.0 {
            self.fade_from = None;
        }
    }

    fn poll_pending(&mut self, now: Instant) {
        let Some(p) = self.pending.as_mut() else {
            return;
        };
        if p.ready.is_none() {
            match p.rx.try_recv() {
                Ok(Ok(stream)) => p.ready = Some(stream),
                Ok(Err(why)) => {
                    self.error = Some(why);
                    if self.stream.is_none() {
                        self.status = ScreenStatus::Closed;
                    }
                    self.pending = None;
                    self.pause.failed(now);
                    return;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.pause.failed(now);
                    return;
                }
            }
        }
        if let Some(new_stream) = p.ready.as_ref() {
            let swap_now = self.stream.is_none() || new_stream.latest().is_some();
            if swap_now {
                let done = self.pending.take();
                if let Some(done) = done {
                    self.active_req = Some(done.req);
                    self.active_gen = done.generation;
                    self.stream = done.ready;
                    self.last_seen = 0;
                    self.error = None;
                    self.pause.started(now);
                    self.started = Some(now);
                }
            }
        }
    }

    fn reconcile_catalog(&mut self, att: &Attachment, cat: &ScreenCatalog, now: Instant) {
        if self.closed_permanently {
            return;
        }
        let resolved = match &att.target {
            ScreenTarget::Window { hwnd, pid } => self.resolve_window(*hwnd, *pid, att, cat, now),
            ScreenTarget::Display { hmonitor, id } => {
                self.resolve_display(*hmonitor, id, att, cat, now)
            }
        };
        let Some((target, size)) = resolved else {
            return;
        };
        if let Some(err) = self.stream.as_ref().and_then(|s| s.error()) {
            if matches!(target, ScreenTarget::Display { .. }) {
                self.display_lost = Some((
                    match &target {
                        ScreenTarget::Display { hmonitor, .. } => *hmonitor,
                        ScreenTarget::Window { .. } => 0,
                    },
                    target.display_id().unwrap_or("").to_string(),
                ));
                self.start_fade(now);
                self.clear_streams();
                self.status = ScreenStatus::Closed;
                self.error = Some(err);
                let ran = self
                    .started
                    .take()
                    .map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
                self.pause.stopped(ran, now);
                return;
            }
            self.mark_closed(Some(err), now);
            return;
        }
        let desired = CaptureRequest {
            target,
            width: clamp_even(size.0),
            height: clamp_even(size.1),
            fps: att.fps.max(1),
            cursor: att.cursor,
        };
        // A capture that would not start, or that ended, waits out its pause: so does a change
        // whose new capture would not start.
        let waiting = !self.pause.due(now);
        if self.stream.is_none() && self.pending.is_none() {
            if !waiting {
                self.begin_open(desired, att.generation);
            }
            return;
        }
        if waiting && self.error.is_some() {
            return;
        }
        self.maybe_reopen_for_change(&desired, att.generation, now);
    }

    fn resolve_window(
        &mut self,
        hwnd: u64,
        pid: u32,
        att: &Attachment,
        cat: &ScreenCatalog,
        now: Instant,
    ) -> Option<(ScreenTarget, (u32, u32))> {
        if let Some(w) = cat.window(hwnd) {
            if w.pid != pid {
                self.mark_closed(Some(ERR_PID_MISMATCH.to_string()), now);
                return None;
            }
            self.minimised = w.minimised;
            if w.minimised {
                self.status = ScreenStatus::Minimised;
                self.black_since = None;
                return None;
            }
            Some((
                att.target.clone(),
                Self::clamp_target_size((w.rect.width, w.rect.height), att.suggested_size),
            ))
        } else if !cat.windows.is_empty() {
            self.mark_closed(None, now);
            None
        } else {
            Some((att.target.clone(), att.suggested_size))
        }
    }

    fn resolve_display(
        &mut self,
        hmonitor: u64,
        id: &str,
        att: &Attachment,
        cat: &ScreenCatalog,
        now: Instant,
    ) -> Option<(ScreenTarget, (u32, u32))> {
        if let Some(d) = cat.display_for(hmonitor, id) {
            self.display_lost = None;
            let target = ScreenTarget::Display {
                hmonitor: d.hmonitor,
                id: d.id.clone(),
            };
            Some((
                target,
                Self::clamp_target_size((d.rect.width, d.rect.height), att.suggested_size),
            ))
        } else if !cat.displays.is_empty() {
            self.display_lost = Some((hmonitor, id.to_string()));
            if self.stream.is_some() {
                self.start_fade(now);
                self.clear_streams();
            }
            self.status = ScreenStatus::Closed;
            None
        } else {
            Some((att.target.clone(), att.suggested_size))
        }
    }

    fn maybe_reopen_for_change(&mut self, desired: &CaptureRequest, generation: u64, now: Instant) {
        let Some(active) = &self.active_req else {
            return;
        };
        let size_changed = (active.width, active.height) != (desired.width, desired.height);
        let settings_changed = active.fps != desired.fps || active.cursor != desired.cursor;
        if settings_changed && self.pending.is_none() {
            self.begin_open(desired.clone(), generation);
        } else if size_changed && self.pending.is_none() {
            let candidate_size = (desired.width, desired.height);
            match self.resize_candidate {
                Some((prev, since)) if prev == candidate_size => {
                    if now.saturating_duration_since(since) >= RESIZE_SETTLE {
                        self.resize_candidate = None;
                        self.begin_open(desired.clone(), generation);
                    }
                }
                _ => self.resize_candidate = Some((candidate_size, now)),
            }
        } else {
            self.resize_candidate = None;
        }
    }

    fn clamp_target_size(actual: (u32, u32), suggested: (u32, u32)) -> (u32, u32) {
        let aw = actual.0.max(2);
        let ah = actual.1.max(2);
        let sw = suggested.0.max(2);
        let sh = suggested.1.max(2);
        (aw.min(sw), ah.min(sh))
    }

    fn begin_open(&mut self, req: CaptureRequest, generation: u64) {
        let (tx, rx) = channel();
        let rt = Arc::clone(&self.runtime);
        let req_clone = req.clone();
        let _ = std::thread::Builder::new()
            .name("lumap-screen-open".into())
            .spawn(move || {
                let res = rt.open_shared(&req_clone).map_err(|e| e.to_string());
                let _ = tx.send(res);
            });
        self.pending = Some(PendingOpen {
            req,
            generation,
            rx,
            ready: None,
        });
        if self.stream.is_none() {
            self.status = ScreenStatus::Starting;
        }
    }

    fn mark_closed(&mut self, err: Option<String>, now: Instant) {
        if self.stream.is_some() {
            self.start_fade(now);
        }
        self.clear_streams();
        self.closed_permanently = true;
        self.status = ScreenStatus::Closed;
        if let Some(why) = err {
            self.error = Some(why);
        }
    }

    fn pull_latest_frame(&mut self, now: Instant) {
        if self.minimised || self.closed_permanently || self.display_lost.is_some() {
            return;
        }
        let Some(stream) = &self.stream else {
            return;
        };
        let seen = stream.frames_seen();
        if let Some(frame) = stream.latest() {
            let fresh = seen != self.last_seen;
            self.last_seen = seen;
            self.shown = frame;
            self.fade_from = None;
            if fresh {
                self.last_fresh_at = Some(now);
            }
            if is_all_black(&self.shown) {
                self.black_since.get_or_insert(now);
            } else {
                self.black_since = None;
            }
            let still = self
                .last_fresh_at
                .is_some_and(|at| now.saturating_duration_since(at) >= STILL_AFTER);
            self.status = if still {
                ScreenStatus::Still
            } else {
                ScreenStatus::Showing
            };
        }
    }

    fn black_hint_active(&self, now: Instant) -> bool {
        !self.minimised
            && !self.closed_permanently
            && self
                .black_since
                .is_some_and(|since| now.saturating_duration_since(since) >= BLACK_HINT_AFTER)
    }

    fn publish_info(&self, att: Option<&Attachment>, black_hint: bool) {
        let editor_mon = self.runtime.editor_monitor();
        let excluded = att.is_some_and(|a| {
            ScreenRuntime::display_matches(editor_mon.as_deref(), a.target.display_id())
        });
        let info = ScreenRuntimeInfo {
            status: self.status,
            target: att.map(|a| a.target.clone()),
            size: self.stream.as_ref().map(|s| s.size()),
            fps: att.map_or(self.share.fps, |a| a.fps),
            display: att.and_then(|a| a.display.clone()),
            admin: att.is_some_and(|a| a.admin),
            black_hint,
            error: self.error.clone(),
            moved_off_display: false,
            editor_display_excluded: excluded,
        };
        self.runtime.set_info(&self.id, info);
    }
}

impl FrameSource for ScreenSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(self.frame_at(Instant::now()))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Screen(share) = kind {
            self.share = share.clone();
            if let Some(att) = self.runtime.attachment(&self.id) {
                self.runtime.update_attachment(
                    &self.id,
                    att.suggested_size,
                    share.fps,
                    share.pointer,
                );
            }
        }
    }

    fn standby(&self) -> Option<Standby> {
        match self.status {
            ScreenStatus::Starting => Some(Standby::Starting),
            ScreenStatus::Minimised => Some(Standby::Retrying("Minimised".to_string())),
            ScreenStatus::Closed => Some(Standby::Retrying("Closed".to_string())),
            ScreenStatus::OnlyOnWindows => Some(Standby::Retrying(ERR_ONLY_ON_WINDOWS.to_string())),
            ScreenStatus::ChooseAgain => Some(Standby::Retrying("Choose again".to_string())),
            _ => None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "tests.rs"]
mod tests;
