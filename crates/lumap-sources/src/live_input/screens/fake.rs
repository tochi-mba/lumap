//! A deterministic stand-in [`ScreenBackend`] for unit and UI tests.

use super::types::{
    CaptureRequest, DisplayEntry, ScreenBackend, ScreenCatalog, ScreenRect, ScreenStream,
    ScreenTarget, WindowEntry, ERR_NO_GFXCAPTURE, ERR_ONLY_ON_WINDOWS, ERR_PID_MISMATCH,
};
use crate::{Frame, SourceError};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

static NEXT_FAKE_SCREEN_SCOPE: AtomicU64 = AtomicU64::new(10_000);

/// Frame generator function for a fake screen stream: `(target, frame_index, request_size)`.
pub type ScreenFrameFn = Arc<dyn Fn(&ScreenTarget, u64, (u32, u32)) -> Frame + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct FakeSlot {
    latest: Mutex<Option<Arc<Frame>>>,
    seen: AtomicU64,
    error: Mutex<Option<String>>,
}

impl FakeSlot {
    fn publish(&self, frame: Arc<Frame>) {
        *lock(&self.latest) = Some(frame);
        self.seen.fetch_add(1, Ordering::AcqRel);
    }

    fn fail(&self, reason: String) {
        lock(&self.error).get_or_insert(reason);
    }
}

struct FakeScreenStream {
    target: ScreenTarget,
    size: (u32, u32),
    frames: ScreenFrameFn,
    slot: Arc<FakeSlot>,
}

impl FakeScreenStream {
    fn step(&self) {
        if lock(&self.slot.error).is_some() {
            return;
        }
        let n = self.slot.seen.load(Ordering::Acquire);
        let frame = (self.frames)(&self.target, n, self.size);
        self.slot.publish(Arc::new(frame));
    }
}

impl ScreenStream for FakeScreenStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        lock(&self.slot.latest).clone()
    }

    fn frames_seen(&self) -> u64 {
        self.slot.seen.load(Ordering::Acquire)
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn error(&self) -> Option<String> {
        lock(&self.slot.error).clone()
    }

    fn stop(&self, why: &str) {
        self.slot.fail(why.to_string());
    }
}

struct FakeState {
    catalog: ScreenCatalog,
    supported: bool,
    gfxcapture_ok: bool,
    streams: Vec<Weak<FakeScreenStream>>,
    solid_overrides: HashMap<ScreenTarget, Frame>,
    restored: Vec<u64>,
}

/// Stepped fake [`ScreenBackend`] for deterministic unit and `egui_kittest` tests.
pub struct FakeScreenBackend {
    scope: u64,
    state: Mutex<FakeState>,
    frames: Mutex<ScreenFrameFn>,
    opens: AtomicUsize,
    tries: AtomicUsize,
    thumbnails: AtomicUsize,
    listing_active: AtomicBool,
}

impl Default for FakeScreenBackend {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new())
    }
}

impl FakeScreenBackend {
    /// Creates a stepped fake backend pre-populated with `windows` and `displays`.
    #[must_use]
    pub fn new(windows: Vec<WindowEntry>, displays: Vec<DisplayEntry>) -> Self {
        let default_fn: ScreenFrameFn = Arc::new(|target, n, (w, h)| {
            let tint = match target {
                ScreenTarget::Window { hwnd, .. } => ((*hwnd + n) % 200) as u8 + 30,
                ScreenTarget::Display { hmonitor, .. } => ((*hmonitor + n) % 180) as u8 + 40,
            };
            Frame::solid(w.max(2), h.max(2), [tint, 120, 200, 255])
        });
        Self {
            scope: NEXT_FAKE_SCREEN_SCOPE.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(FakeState {
                catalog: ScreenCatalog {
                    windows,
                    displays,
                    error: None,
                    windows_build: Some(22631),
                },
                supported: true,
                gfxcapture_ok: true,
                streams: Vec::new(),
                solid_overrides: HashMap::new(),
                restored: Vec::new(),
            }),
            frames: Mutex::new(default_fn),
            opens: AtomicUsize::new(0),
            tries: AtomicUsize::new(0),
            thumbnails: AtomicUsize::new(0),
            listing_active: AtomicBool::new(false),
        }
    }

    /// Creates a default sample entry for a non-minimised window.
    #[must_use]
    pub fn sample_window(hwnd: u64, pid: u32, app: &str, title: &str) -> WindowEntry {
        WindowEntry {
            hwnd,
            pid,
            app: app.to_string(),
            title: title.to_string(),
            minimised: false,
            cloaked: false,
            rect: ScreenRect {
                x: 100,
                y: 80,
                width: 1280,
                height: 720,
            },
            display: r"\\.\DISPLAY1".to_string(),
            admin: false,
        }
    }

    /// Creates a default sample display entry.
    #[must_use]
    pub fn sample_display(hmonitor: u64, id: &str, x: i32, primary: bool) -> DisplayEntry {
        DisplayEntry {
            hmonitor,
            id: id.to_string(),
            label: format!("Display {hmonitor} (1920x1080)"),
            rect: ScreenRect {
                x,
                y: 0,
                width: 1920,
                height: 1080,
            },
            primary,
        }
    }

    /// Replaces the frame generator function for newly opened streams.
    pub fn set_frames(&self, f: ScreenFrameFn) {
        *lock(&self.frames) = f;
    }

    /// Forces a specific fixed frame for `target`.
    pub fn set_solid_frame(&self, target: ScreenTarget, frame: Frame) {
        let mut st = lock(&self.state);
        for s in st.streams.iter().filter_map(Weak::upgrade) {
            if s.target == target {
                s.slot.publish(Arc::new(frame.clone()));
            }
        }
        st.solid_overrides.insert(target, frame);
    }

    /// Replaces the window list.
    pub fn set_windows(&self, windows: Vec<WindowEntry>) {
        lock(&self.state).catalog.windows = windows;
    }

    /// Replaces the display list.
    pub fn set_displays(&self, displays: Vec<DisplayEntry>) {
        lock(&self.state).catalog.displays = displays;
    }

    /// Sets or clears a listing error (such as PowerShell blocked).
    pub fn set_catalog_error(&self, err: Option<String>) {
        lock(&self.state).catalog.error = err;
    }

    /// Sets the simulated OS build number (`None` or `>= 19041` supports capture exclusion).
    pub fn set_windows_build(&self, build: Option<u32>) {
        lock(&self.state).catalog.windows_build = build;
    }

    /// Simulates Windows vs macOS/Linux support.
    pub fn set_supported(&self, supported: bool) {
        lock(&self.state).supported = supported;
    }

    /// Simulates ffmpeg with or without `gfxcapture`.
    pub fn set_gfxcapture_supported(&self, ok: bool) {
        lock(&self.state).gfxcapture_ok = ok;
    }

    /// Delivers the next frame to every open non-minimised stream.
    pub fn advance(&self) -> usize {
        let mut st = lock(&self.state);
        st.streams.retain(|s| s.strong_count() > 0);
        let minimised: Vec<u64> = st
            .catalog
            .windows
            .iter()
            .filter(|w| w.minimised)
            .map(|w| w.hwnd)
            .collect();
        let overrides = st.solid_overrides.clone();
        let live: Vec<Arc<FakeScreenStream>> =
            st.streams.iter().filter_map(Weak::upgrade).collect();
        drop(st);
        let mut delivered = 0;
        for s in live {
            if let Some(hwnd) = s.target.hwnd() {
                if minimised.contains(&hwnd) {
                    continue;
                }
            }
            if let Some(frame) = overrides.get(&s.target) {
                s.slot.publish(Arc::new(frame.clone()));
            } else {
                s.step();
            }
            delivered += 1;
        }
        delivered
    }

    /// Simulates a window closing and ending its active capture stream.
    pub fn simulate_close(&self, hwnd: u64) {
        let mut st = lock(&self.state);
        st.catalog.windows.retain(|w| w.hwnd != hwnd);
        for s in st.streams.iter().filter_map(Weak::upgrade) {
            if s.target.hwnd() == Some(hwnd) {
                s.slot.fail("Closed".to_string());
            }
        }
    }

    /// Simulates a display unplugging and ending its active capture stream.
    pub fn simulate_display_gone(&self, id: &str) {
        let mut st = lock(&self.state);
        st.catalog.displays.retain(|d| d.id != id);
        for s in st.streams.iter().filter_map(Weak::upgrade) {
            if s.target.display_id() == Some(id) {
                s.slot.fail("Closed".to_string());
            }
        }
    }

    /// Simulates a display reconnecting.
    pub fn simulate_display_back(&self, display: DisplayEntry) {
        let mut st = lock(&self.state);
        if !st.catalog.displays.iter().any(|d| d.id == display.id) {
            st.catalog.displays.push(display);
        }
    }

    /// Simulates minimising or restoring a window.
    pub fn simulate_minimise(&self, hwnd: u64, minimised: bool) {
        let mut st = lock(&self.state);
        if let Some(w) = st.catalog.windows.iter_mut().find(|w| w.hwnd == hwnd) {
            w.minimised = minimised;
            if minimised {
                w.rect.width = 0;
                w.rect.height = 0;
            } else if w.rect.width == 0 || w.rect.height == 0 {
                w.rect.width = 1280;
                w.rect.height = 720;
            }
        }
    }

    /// Simulates resizing a window in the catalog.
    pub fn simulate_resize(&self, hwnd: u64, width: u32, height: u32) {
        let mut st = lock(&self.state);
        if let Some(w) = st.catalog.windows.iter_mut().find(|w| w.hwnd == hwnd) {
            w.rect.width = width;
            w.rect.height = height;
        }
    }

    /// Simulates an HWND being reused by a different process id.
    pub fn simulate_pid_change(&self, hwnd: u64, new_pid: u32) {
        let mut st = lock(&self.state);
        if let Some(w) = st.catalog.windows.iter_mut().find(|w| w.hwnd == hwnd) {
            w.pid = new_pid;
        }
    }

    /// Total streams opened through this backend.
    #[must_use]
    pub fn opens(&self) -> usize {
        self.opens.load(Ordering::Acquire)
    }

    /// Total attempts to open a stream, those that failed included.
    #[must_use]
    pub fn tries(&self) -> usize {
        self.tries.load(Ordering::Acquire)
    }

    /// Total thumbnail captures requested.
    #[must_use]
    pub fn thumbnail_calls(&self) -> usize {
        self.thumbnails.load(Ordering::Acquire)
    }

    /// Whether listing is currently marked active by `ScreenRuntime`.
    #[must_use]
    pub fn listing_active(&self) -> bool {
        self.listing_active.load(Ordering::Acquire)
    }

    /// Window handles passed to `restore_window`.
    #[must_use]
    pub fn restored_windows(&self) -> Vec<u64> {
        lock(&self.state).restored.clone()
    }
}

impl ScreenBackend for FakeScreenBackend {
    fn scope(&self) -> u64 {
        self.scope
    }

    fn supported(&self) -> bool {
        lock(&self.state).supported
    }

    fn set_listing_active(&self, active: bool) {
        self.listing_active.store(active, Ordering::Release);
    }

    fn catalog(&self) -> ScreenCatalog {
        lock(&self.state).catalog.clone()
    }

    fn check_capture_support(&self) -> Result<(), String> {
        let st = lock(&self.state);
        if !st.supported {
            return Err(ERR_ONLY_ON_WINDOWS.to_string());
        }
        if !st.gfxcapture_ok {
            return Err(ERR_NO_GFXCAPTURE.to_string());
        }
        Ok(())
    }

    fn open(&self, req: &CaptureRequest) -> Result<Arc<dyn ScreenStream>, SourceError> {
        self.tries.fetch_add(1, Ordering::AcqRel);
        let st = lock(&self.state);
        if !st.supported {
            return Err(SourceError::Video(
                PathBuf::from("screen"),
                ERR_ONLY_ON_WINDOWS.to_string(),
            ));
        }
        if !st.gfxcapture_ok {
            return Err(SourceError::Video(
                PathBuf::from("screen"),
                ERR_NO_GFXCAPTURE.to_string(),
            ));
        }
        match &req.target {
            ScreenTarget::Window { hwnd, pid } => {
                let Some(w) = st.catalog.window(*hwnd) else {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        "Closed".to_string(),
                    ));
                };
                if w.pid != *pid {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        ERR_PID_MISMATCH.to_string(),
                    ));
                }
            }
            ScreenTarget::Display { hmonitor, id } => {
                if st.catalog.display_for(*hmonitor, id).is_none() {
                    return Err(SourceError::Video(
                        PathBuf::from("screen"),
                        "Closed".to_string(),
                    ));
                }
            }
        }
        drop(st);

        let frames = Arc::clone(&lock(&self.frames));
        let size = (req.width.max(2), req.height.max(2));
        let stream = Arc::new(FakeScreenStream {
            target: req.target.clone(),
            size,
            frames: Arc::clone(&frames),
            slot: Arc::new(FakeSlot::default()),
        });
        let mut st = lock(&self.state);
        let initial = st
            .solid_overrides
            .get(&req.target)
            .cloned()
            .unwrap_or_else(|| (frames)(&req.target, 0, size));
        stream.slot.publish(Arc::new(initial));
        st.streams.push(Arc::downgrade(&stream));
        self.opens.fetch_add(1, Ordering::AcqRel);
        Ok(stream)
    }

    fn thumbnail(&self, req: &CaptureRequest) -> Result<Option<Arc<Frame>>, String> {
        self.thumbnails.fetch_add(1, Ordering::AcqRel);
        let st = lock(&self.state);
        if !st.supported {
            return Err(ERR_ONLY_ON_WINDOWS.to_string());
        }
        if !st.gfxcapture_ok {
            return Err(ERR_NO_GFXCAPTURE.to_string());
        }
        if let Some(frame) = st.solid_overrides.get(&req.target) {
            return Ok(Some(Arc::new(frame.clone())));
        }
        drop(st);
        let frames = Arc::clone(&lock(&self.frames));
        Ok(Some(Arc::new((frames)(
            &req.target,
            0,
            (req.width.max(2), req.height.max(2)),
        ))))
    }

    fn restore_window(&self, hwnd: u64) -> Result<(), String> {
        let mut st = lock(&self.state);
        st.restored.push(hwnd);
        if let Some(w) = st.catalog.windows.iter_mut().find(|w| w.hwnd == hwnd) {
            w.minimised = false;
            if w.rect.width == 0 || w.rect.height == 0 {
                w.rect.width = 1280;
                w.rect.height = 720;
            }
        }
        Ok(())
    }
}
