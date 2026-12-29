//! Live runner for *Bring it to life* treatments (`SourceKind::BringToLife`).
//!
//! Runs on its own thread beside [`super::RoomSource`], reading the same scan, shadows, beats
//! and room motion, while drawing at **half** the projector's resolution (`SCALE = 2`) so
//! user photos stay crisp without stalling the show's frame loop.

use super::fields::fields_for;
use super::{Asked, Inputs, ScanData};
use crate::brought_media;
use crate::vision::Shared as VisionShared;
use crate::Editor;
use lumap_core::project::{BringToLife, MediaTreatment, Project, SourceKind};
use lumap_sources::{local_path, resolve, Frame, FrameSource};
use lumap_vision::cutout::{cutout_subject, CutoutOptions, CutoutResult};
use lumap_vision::reach::Reach;
use lumap_vision::room_fields::{Field, RoomFields};
use lumap_vision::room_fx::bring_to_life::{
    BringToLife as FxRunner, BringToLifeConfig, TreatmentKind,
};
use lumap_vision::Rgba;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Frame rate *Bring it to life* treatments render at.
const FPS: f64 = 30.0;
/// Fraction of the projector's resolution treatments draw at (half, sharper than room FX's third).
pub const SCALE: u32 = 2;
/// Minimum `RoomMotion::energy` that starts feeding the shyness check.
const MOTION_FLOOR: f64 = 0.0;
/// Minimum `beat_pulse` value accepted as a beat trigger.
const BEAT_THRESHOLD: f32 = 0.5;
/// Edge offset from the frame sides used when no scan is available.
const FALLBACK_EDGE_MARGIN: u32 = 4;

/// The pixel size a *Bring it to life* treatment draws at: half of the projector's resolution
/// (at least 16 pixels each way), or `960x540` when no scan is loaded yet.
#[must_use]
pub fn source_size(scan: Option<&Arc<ScanData>>) -> (u32, u32) {
    scan.map_or((960, 540), |s| {
        (
            (s.corr.proj_w / SCALE).max(16),
            (s.corr.proj_h / SCALE).max(16),
        )
    })
}

const fn to_fx_kind(treatment: MediaTreatment) -> TreatmentKind {
    match treatment {
        MediaTreatment::BehindTheWardrobe => TreatmentKind::BehindTheWardrobe,
    }
}

/// Resolves a treatment's `content` string to a local picture file path.
///
/// Looks up a show source by id first (resolving its local path against `base_dir`); otherwise
/// checks `<show>.media/` via [`brought_media::resolve_in_show`]. Refuses non-local paths and
/// directory traversal.
#[must_use]
pub fn resolve_picture_path(
    project: &Project,
    show_path: Option<&Path>,
    base_dir: &Path,
    content: &str,
) -> Option<PathBuf> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(src) = project.source(trimmed) {
        let rel = src.kind.path()?;
        if !local_path::is_local(rel) {
            return None;
        }
        return Some(resolve(rel, base_dir));
    }
    if let Some(show) = show_path {
        return brought_media::resolve_in_show(show, trimmed);
    }
    None
}

/// Runs [`cutout_subject`] directly on an RGBA image buffer.
#[must_use]
pub fn cutout_from_rgba(image: &Rgba) -> CutoutResult {
    cutout_subject(image, &CutoutOptions::default())
}

/// Loads a user picture from `path` and cuts out its subject using [`cutout_subject`].
///
/// Returns [`brought_media::BAD_PICTURE_MSG`] if the file cannot be read or decoded.
pub fn load_cutout_picture(path: &Path) -> Result<CutoutResult, String> {
    let frame = Frame::load(path).map_err(|_| brought_media::BAD_PICTURE_MSG.to_string())?;
    let rgba = Rgba {
        width: frame.width,
        height: frame.height,
        data: frame.rgba,
    };
    Ok(cutout_from_rgba(&rgba))
}

/// Returns [`RoomFields`] for `scan` at `size`, or clean left/right surface-edge fallback
/// fields when no room scan is available yet.
#[must_use]
pub fn fields_for_or_fallback(scan: Option<&Arc<ScanData>>, size: (u32, u32)) -> Arc<RoomFields> {
    if let Some(s) = scan {
        return fields_for(s, size);
    }
    let (w, h) = size;
    let margin = FALLBACK_EDGE_MARGIN.min(w / 4);
    let left_edge = margin.max(2);
    let right_edge = w.saturating_sub(margin.max(2) + 1);
    let y_top = h / 8;
    let y_bottom = h.saturating_sub(h / 8).max(y_top.saturating_add(16));
    Arc::new(RoomFields {
        width: w,
        height: h,
        steps_proj: Field::from_fn(w, h, |x, y| {
            let on_y = y >= y_top && y < y_bottom;
            if on_y && (x == left_edge || x == right_edge) {
                1.0
            } else {
                0.0
            }
        }),
        relief: Field::from_fn(w, h, |x, _| {
            if x < left_edge || x > right_edge {
                0.9
            } else {
                0.1
            }
        }),
        clutter_keep: Field::filled(w, h, 1.0),
        ..RoomFields::default()
    })
}

/// Reads fresh room motion energy (`0.0..=1.0`) from `inputs.vision`.
#[must_use]
pub fn motion_energy(inputs: &Inputs) -> f32 {
    let Some(vision) = inputs.vision.as_ref() else {
        return 0.0;
    };
    let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.stale(Instant::now(), vision.delay()) {
        return 0.0;
    }
    let raw = seen
        .presence
        .map_or(MOTION_FLOOR, |m| m.energy)
        .clamp(0.0, 1.0);
    raw as f32
}

/// What a treatment thread holds between frames.
pub struct TreatmentState {
    scan_key: usize,
    size: (u32, u32),
    reach: Reach,
    picture_key: Option<PathBuf>,
    subject: Option<Rgba>,
    runner: Option<FxRunner>,
    last_cfg: BringToLife,
    out: Rgba,
    error: Option<String>,
    clock_s: f32,
}

impl Default for TreatmentState {
    fn default() -> Self {
        Self {
            scan_key: 0,
            size: (0, 0),
            reach: Reach::whole(16, 16),
            picture_key: None,
            subject: None,
            runner: None,
            last_cfg: BringToLife::default(),
            out: Rgba::new(16, 16),
            error: None,
            clock_s: 0.0,
        }
    }
}

impl TreatmentState {
    /// Sets a cut-out subject directly (used by unit tests without disk I/O).
    #[cfg(test)]
    pub fn set_subject(&mut self, subject: Rgba) {
        self.picture_key = None;
        self.subject = Some(subject);
        self.runner = None;
        self.error = None;
    }

    /// Last picture-load error, if any ([`brought_media::BAD_PICTURE_MSG`]).
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Immediately clears all light (blackout).
    pub fn cut_black(&mut self) {
        if let Some(runner) = self.runner.as_mut() {
            runner.cut_black();
        }
        self.out.data.fill(0);
    }

    /// Triggers an immediate peek (for tests and previews).
    #[cfg(test)]
    pub fn trigger_peek(&mut self) {
        if let Some(runner) = self.runner.as_mut() {
            runner.trigger_peek();
        }
    }

    /// Current peek amount (`0.0..=1.0`) from the inner runner.
    #[cfg(test)]
    #[must_use]
    pub fn peek_amount(&self) -> f32 {
        self.runner.as_ref().map_or(0.0, FxRunner::peek_amount)
    }

    fn reload_picture_if_needed(&mut self, picture: Option<&Path>) {
        let wanted = picture.map(Path::to_path_buf);
        if wanted == self.picture_key {
            return;
        }
        self.picture_key = wanted;
        self.runner = None;
        let Some(path) = picture else {
            self.subject = None;
            self.error = None;
            return;
        };
        match load_cutout_picture(path) {
            Ok(cutout) => {
                self.subject = Some(cutout.image);
                self.error = None;
            }
            Err(msg) => {
                self.subject = None;
                self.error = Some(msg);
            }
        }
    }

    fn rebuild_runner(&mut self, cfg: &BringToLife, inputs: &Inputs) {
        let Some(subject) = self.subject.clone() else {
            self.runner = None;
            return;
        };
        let fields = fields_for_or_fallback(inputs.scan.as_ref(), self.size);
        let fx_cfg = BringToLifeConfig {
            treatment: to_fx_kind(cfg.treatment),
            shyness: cfg.shyness,
            size_fraction: cfg.size,
            every_s: cfg.every_seconds,
            active: true,
            seed: 1,
        };
        let mut runner = FxRunner::new(&fields, subject, fx_cfg);
        if !cfg.hiding_places.is_empty() {
            for idx in 0..runner.edges().len() {
                runner.set_edge_enabled(idx, cfg.hiding_places.contains(&idx));
            }
        }
        self.runner = Some(runner);
        self.last_cfg = cfg.clone();
    }

    /// Renders one frame at half the projector's resolution (or `960x540` with no scan).
    pub fn render(
        &mut self,
        cfg: &BringToLife,
        picture: Option<&Path>,
        inputs: &Inputs,
        dt: f64,
    ) -> Frame {
        let size = source_size(inputs.scan.as_ref());
        let scan_key = inputs.scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
        if scan_key != self.scan_key || size != self.size {
            self.scan_key = scan_key;
            self.size = size;
            self.reach = inputs
                .scan
                .as_ref()
                .map_or_else(|| Reach::whole(size.0, size.1), |s| s.reach_at(size));
            self.out = Rgba::new(size.0, size.1);
            self.runner = None;
        }
        if picture.is_some() || self.picture_key.is_some() {
            self.reload_picture_if_needed(picture);
        }
        if self.runner.is_none() || self.last_cfg != *cfg {
            self.rebuild_runner(cfg, inputs);
        }
        let step_dt = if inputs.calm {
            dt * super::CALM_TIME_SCALE
        } else {
            dt
        };
        let step_f32 = if step_dt.is_finite() {
            step_dt.clamp(0.0, 0.25) as f32
        } else {
            0.0
        };
        self.clock_s += step_f32;
        if let Some(runner) = self.runner.as_mut() {
            let energy = motion_energy(inputs);
            if energy > 0.0 {
                runner.report_motion(energy);
            }
            if inputs.signals.beat_pulse >= BEAT_THRESHOLD {
                let _ = runner.notify_beat(self.clock_s);
            }
            runner.render(step_f32, &mut self.out);
        } else {
            self.out.data.fill(0);
        }
        let mut rgba = self.out.data.clone();
        if inputs.scan.is_some() {
            self.reach.fade_rgba(&mut rgba);
        }
        Frame {
            width: size.0,
            height: size.1,
            rgba,
        }
    }
}

/// Shared state handed to one [`TreatmentSource`] render thread.
pub(super) struct SharedTreatment {
    pub(super) cfg: BringToLife,
    pub(super) picture: Option<PathBuf>,
    pub(super) inputs: Inputs,
}

/// A live *Bring it to life* treatment source running on its own thread.
pub struct TreatmentSource {
    shared: Arc<Mutex<SharedTreatment>>,
    latest: Arc<Mutex<Option<Arc<Frame>>>>,
    stop: Arc<AtomicBool>,
    asked: Asked,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl TreatmentSource {
    /// Starts rendering `cfg` for source `id` on a dedicated background thread.
    pub(super) fn start(id: &str, shared: Arc<Mutex<SharedTreatment>>) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Asked::new();
        let (sh, l, st, ak) = (
            Arc::clone(&shared),
            Arc::clone(&latest),
            Arc::clone(&stop),
            asked.clone(),
        );
        let thread = std::thread::Builder::new()
            .name(format!("lumap-media-{id}"))
            .spawn(move || treatment_loop(&sh, &l, &st, &ak))
            .ok();
        Self {
            shared,
            latest,
            stop,
            asked,
            thread,
        }
    }
}

impl Drop for TreatmentSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl FrameSource for TreatmentSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.asked.now();
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::BringToLife(cfg) = kind {
            self.shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .cfg = cfg.clone();
        }
    }
}

fn treatment_loop(
    shared: &Mutex<SharedTreatment>,
    latest: &Mutex<Option<Arc<Frame>>>,
    stop: &AtomicBool,
    asked: &Asked,
) {
    let mut last = Instant::now();
    let mut state = TreatmentState::default();
    while !stop.load(Ordering::Relaxed) {
        let drawn = latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if drawn && asked.resting() {
            std::thread::sleep(Duration::from_millis(40));
            last = Instant::now();
            continue;
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64().min(0.1);
        last = now;
        let (cfg, picture, inputs) = {
            let guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
            (
                guard.cfg.clone(),
                guard.picture.clone(),
                guard.inputs.clone(),
            )
        };
        let frame = state.render(&cfg, picture.as_deref(), &inputs, dt);
        *latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(frame));
        let budget = Duration::from_secs_f64(1.0 / FPS);
        if let Some(rest) = budget.checked_sub(now.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

/// Manages every live [`TreatmentSource`] attached to the editor.
#[derive(Default)]
pub(super) struct Treatments {
    attached: HashMap<String, Arc<Mutex<SharedTreatment>>>,
    epoch: Option<u64>,
}

impl Treatments {
    pub(super) fn sync(
        &mut self,
        editor: &mut Editor,
        vision: Option<&Arc<VisionShared>>,
        heard: &super::LiveSignals,
        calm: bool,
    ) {
        if self.epoch != Some(editor.sources_epoch) {
            self.attached
                .retain(|_, shared| Arc::strong_count(shared) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let wanted: Vec<(String, BringToLife)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::BringToLife(cfg) => Some((s.id.clone(), cfg.clone())),
                _ => None,
            })
            .collect();
        self.attached
            .retain(|id, _| wanted.iter().any(|(w, _)| w == id));
        let base_dir = editor.base_dir();
        let show_path = editor.path.clone();
        for (id, cfg) in wanted {
            let scan = editor.scans.get(&cfg.projector);
            let picture = resolve_picture_path(
                &editor.project,
                show_path.as_deref(),
                &base_dir,
                &cfg.content,
            );
            let inputs = Inputs {
                scan,
                vision: vision.cloned(),
                signals: *heard,
                calm,
                ..Inputs::default()
            };
            if let Some(shared) = self.attached.get(&id) {
                let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
                guard.cfg = cfg;
                guard.picture = picture;
                guard.inputs = inputs;
                continue;
            }
            let shared = Arc::new(Mutex::new(SharedTreatment {
                cfg,
                picture,
                inputs,
            }));
            let source = TreatmentSource::start(&id, Arc::clone(&shared));
            editor.sources.insert(id.clone(), Box::new(source));
            self.attached.insert(id, shared);
        }
    }

    #[allow(dead_code)]
    pub(super) fn has(&self, id: &str) -> bool {
        self.attached.contains_key(id)
    }

    #[allow(dead_code)]
    pub(super) fn is_empty(&self) -> bool {
        self.attached.is_empty()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::vision::{RoomMotion, Seen};
    use lumap_core::project::Source;

    fn solid_subject(size: u32) -> Rgba {
        Rgba {
            width: size,
            height: size,
            data: [220u8, 180, 120, 255].repeat((size * size) as usize),
        }
    }

    #[test]
    fn source_size_is_half_projector_or_960x540_without_scan() {
        assert_eq!(source_size(None), (960, 540));
        let scan = Arc::new(crate::scan::leaning_scan("left"));
        let expected = (
            (scan.corr.proj_w / 2).max(16),
            (scan.corr.proj_h / 2).max(16),
        );
        assert_eq!(source_size(Some(&scan)), expected);
    }

    #[test]
    fn resolve_picture_path_handles_sources_and_moved_show_media() {
        let dir_a = tempfile::tempdir().unwrap();
        let dir_b = tempfile::tempdir().unwrap();
        let origin = tempfile::tempdir().unwrap();
        let pic = origin.path().join("cat.png");
        std::fs::write(&pic, b"png").unwrap();

        let show_a = dir_a.path().join("demo.lumap.toml");
        let stored = brought_media::import_picture(&show_a, &pic).unwrap();

        let mut project = Project::default();
        project.sources.push(Source {
            id: "poster".into(),
            kind: SourceKind::Image {
                path: "pics/poster.png".into(),
            },
        });
        assert_eq!(
            resolve_picture_path(&project, Some(&show_a), dir_a.path(), "poster"),
            Some(dir_a.path().join("pics/poster.png"))
        );
        assert_eq!(
            resolve_picture_path(&project, Some(&show_a), dir_a.path(), "../escape.png"),
            None
        );

        // Move show file + sibling <show>.media/ folder to dir_b.
        let show_b = dir_b.path().join("demo.lumap.toml");
        let media_b = brought_media::media_dir_for_show(&show_b);
        std::fs::create_dir_all(&media_b).unwrap();
        std::fs::rename(
            brought_media::media_dir_for_show(&show_a).join(&stored),
            media_b.join(&stored),
        )
        .unwrap();
        assert_eq!(
            resolve_picture_path(&project, Some(&show_b), dir_b.path(), &stored),
            Some(media_b.join(&stored))
        );
    }

    #[test]
    fn bad_picture_returns_plain_message() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("broken.png");
        std::fs::write(&bad, b"not-a-real-png").unwrap();
        assert_eq!(
            load_cutout_picture(&bad),
            Err(brought_media::BAD_PICTURE_MSG.to_string())
        );
    }

    #[test]
    fn fallback_without_scan_renders_and_motion_ducks_under_half_second() {
        let cfg = BringToLife {
            projector: "left".into(),
            content: "cat.png".into(),
            ..BringToLife::default()
        };
        let mut state = TreatmentState::default();
        state.set_subject(solid_subject(32));
        let inputs = Inputs::default();
        let first = state.render(&cfg, None, &inputs, 0.1);
        assert_eq!((first.width, first.height), (960, 540));

        state.trigger_peek();
        for _ in 0..20 {
            let _ = state.render(&cfg, None, &inputs, 0.1);
        }
        assert!(state.peek_amount() > 0.5);

        let vision = Arc::new(VisionShared::default());
        {
            let mut seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
            *seen = Seen {
                at: Some(Instant::now()),
                presence: Some(RoomMotion {
                    energy: 0.9,
                    centre: None,
                }),
                ..Seen::default()
            };
        }
        let moving = Inputs {
            vision: Some(vision),
            ..Inputs::default()
        };
        let mut last = first;
        for _ in 0..5 {
            last = state.render(&cfg, None, &moving, 0.09);
        }
        assert!(state.peek_amount() <= f32::EPSILON);
        assert!(last.rgba.iter().all(|&b| b == 0));
    }
}
