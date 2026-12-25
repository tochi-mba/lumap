//! Beam dimming: a side camera that scanned a projector watches its beam, and the
//! light is turned off where somebody stands in it.
//!
//! A worker thread per camera compares each new picture with what the camera should see of the
//! empty room under what the projector has been showing, and leaves a raster for the frame loop,
//! which only ever reads the newest one ([`BeamWatch::judge`]). Nothing waits on the camera.
//!
//! What happens when it cannot tell is decided once, here: **the projector goes dark**. With
//! dimming switched on, full light is only let through while a fresh picture says nobody is in
//! it, so a raster that has not been made yet, one older than [`STALE`], a camera that stopped,
//! froze, is held off or was turned since its scan all give [`dark`]. The one exception is a
//! projector this camera never scanned: nothing is known about it and darkness would stop it
//! being scanned, so it is left alone and the camera's card says that it is not protected.
//!
//! Where the light is off, the wall no longer says whether the person is still there (only the
//! room's own light does), so light comes back after [`HOLD`] with nothing seen, and the wait
//! doubles each time somebody turns out to be there still: it does not strobe in their eyes.

use crate::scan::multicam::AuxScanView;
use crate::scan::ScanData;
use lumap_core::geom::Vec2;
use lumap_render::scene::BeamRaster;
use lumap_render::Scene;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::{shadow, Gray};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The raster's size across a projector's frame.
pub const RASTER: (u32, u32) = (160, 90);
/// A judgement older than this lets no light through.
pub const STALE: Duration = Duration::from_secs(1);
/// How often the worker is told what a projector shows.
pub const NOTE_EVERY: Duration = Duration::from_millis(100);
/// Seconds light stays off after somebody was last seen there.
pub const HOLD: f64 = 3.0;
/// The longest that wait grows to.
const HOLD_MAX: f64 = 30.0;
/// Seconds after light came back, on top of the camera's lag, in which somebody seen there
/// again was there all along.
const RELAPSE: f64 = 2.0;
/// How far, in seconds, the camera's measured lag may be out.
const LAG_SLACK: f64 = 0.35;
/// The lag allowed for when the scan did not measure one.
const LAG_UNKNOWN: f64 = 1.5;
/// How many raster pixels wider than what was seen the light is turned off, for the edge of a
/// moving person.
const GROW: usize = 3;
/// The camera's picture is judged at most this many pixels across.
const ACROSS: u32 = 320;

/// No light at all: what a projector shows while nobody can say who stands in its beam.
#[must_use]
pub fn dark() -> BeamRaster {
    BeamRaster {
        width: 1,
        height: 1,
        data: vec![255],
    }
}

/// Both rasters' darkness: two side cameras on one projector each keep people out of the light.
#[must_use]
pub fn both(a: &BeamRaster, b: &BeamRaster) -> BeamRaster {
    let (w, h) = (a.width.max(b.width), a.height.max(b.height));
    let data = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let at = (
                (f64::from(x) + 0.5) / f64::from(w),
                (f64::from(y) + 0.5) / f64::from(h),
            );
            let pass = a.pass(at.0, at.1).min(b.pass(at.0, at.1));
            ((1.0 - pass) * 255.0).round() as u8
        })
        .collect();
    BeamRaster {
        width: w,
        height: h,
        data,
    }
}

/// A side camera's view of one projector, made small and ready to judge pictures with.
struct SideView {
    /// How many camera pixels go into one judged pixel, each way.
    step: u32,
    camera: (u32, u32),
    white: Gray,
    black: Gray,
    /// The projector pixel each judged pixel sees, as a share of the frame.
    projector: Vec<Option<Vec2>>,
    /// The judged pixel that sees each raster pixel.
    cells: Vec<Option<(u32, u32)>>,
}

impl SideView {
    fn new(view: &AuxScanView) -> Option<Self> {
        let camera = (view.white.width, view.white.height);
        if camera.0 == 0
            || camera.1 == 0
            || (view.black.width, view.black.height) != camera
            || (view.corr.cam_w, view.corr.cam_h) != camera
            || view.corr.proj_w == 0
            || view.corr.proj_h == 0
        {
            return None;
        }
        let step = camera.0.div_ceil(ACROSS).max(1);
        let white = shrink(&view.white, step);
        let (w, h) = (white.width, white.height);
        let (pw, ph) = (f64::from(view.corr.proj_w), f64::from(view.corr.proj_h));
        let projector = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = |v: u32, end: u32| (v * step + step / 2).min(end - 1);
                view.corr
                    .get(at(x, camera.0), at(y, camera.1))
                    .map(|p| Vec2::new(p.x / pw, p.y / ph))
            })
            .collect();
        let (mw, mh) = (f64::from(view.map.proj_w), f64::from(view.map.proj_h));
        let cells = (0..RASTER.1)
            .flat_map(|y| (0..RASTER.0).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(RASTER.0) * mw,
                    (f64::from(y) + 0.5) / f64::from(RASTER.1) * mh,
                );
                let c = view.map.sample(p)?;
                let (cx, cy) = (c.x.max(0.0) as u32 / step, c.y.max(0.0) as u32 / step);
                (cx < w && cy < h).then_some((cx, cy))
            })
            .collect();
        Some(Self {
            step,
            camera,
            black: shrink(&view.black, step),
            white,
            projector,
            cells,
        })
    }

    /// What the camera should see of the empty room while the projector shows `shown`.
    fn expected(&self, shown: &Gray) -> Gray {
        let projected = Gray::from_fn(self.white.width, self.white.height, |x, y| {
            self.projector[y as usize * self.white.width as usize + x as usize].map_or(0, |p| {
                shown
                    .sample(p.x * f64::from(shown.width), p.y * f64::from(shown.height))
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
        });
        shadow::expected(&self.white, &self.black, &projected)
    }

    /// The raster pixels where `observed` is neither `dimmest` nor `brightest` nor between.
    fn blocked(&self, observed: &Gray, dimmest: &Gray, brightest: &Gray) -> Vec<bool> {
        let usual = shadow::ShadowSettings::default();
        let settings = shadow::ShadowSettings {
            min_area: (usual.min_area / (self.step * self.step)).max(4),
            ..usual
        };
        let seen = shadow::outside(observed, dimmest, brightest, &settings);
        self.cells
            .iter()
            .map(|c| c.is_some_and(|(x, y)| seen.get(x, y) > 0))
            .collect()
    }
}

/// `g` with each `step` by `step` square averaged into one pixel.
fn shrink(g: &Gray, step: u32) -> Gray {
    if step <= 1 {
        return g.clone();
    }
    Gray::from_fn(g.width.div_ceil(step), g.height.div_ceil(step), |x, y| {
        let (mut sum, mut n) = (0u32, 0u32);
        for yy in y * step..((y + 1) * step).min(g.height) {
            for xx in x * step..((x + 1) * step).min(g.width) {
                sum += u32::from(g.get(xx, yy));
                n += 1;
            }
        }
        (sum / n.max(1)) as u8
    })
}

/// How much of a projector's frame `view`'s camera can watch, `0..=1`.
#[must_use]
pub fn watched_share(view: &AuxScanView) -> f64 {
    SideView::new(view).map_or(0.0, |v| {
        v.cells.iter().flatten().count() as f64 / v.cells.len().max(1) as f64
    })
}

/// Keeps light off for a while where somebody was seen (see the module's words).
struct Hold {
    /// When light comes (or came) back to each raster pixel.
    until: Vec<f64>,
    wait: Vec<f64>,
    relapse: f64,
}

impl Hold {
    fn new(lag: f64) -> Self {
        let n = RASTER.0 as usize * RASTER.1 as usize;
        Self {
            until: vec![f64::NEG_INFINITY; n],
            wait: vec![HOLD; n],
            relapse: lag + RELAPSE,
        }
    }

    /// The pixels to keep dark at `t` seconds, when somebody is seen in `seen`.
    fn update(&mut self, seen: &[bool], t: f64) -> Vec<bool> {
        for (i, seen) in seen.iter().enumerate() {
            if !*seen {
                continue;
            }
            if t >= self.until[i] {
                self.wait[i] = if t - self.until[i] < self.relapse {
                    (self.wait[i] * 2.0).min(HOLD_MAX)
                } else {
                    HOLD
                };
            }
            self.until[i] = t + self.wait[i];
        }
        self.until.iter().map(|until| *until > t).collect()
    }
}

/// `dark` with every dark pixel grown by [`GROW`] each way, as a raster.
fn raster(dark: &[bool]) -> Option<BeamRaster> {
    let (w, h) = (RASTER.0 as usize, RASTER.1 as usize);
    let mut data = vec![0u8; w * h];
    for (i, _) in dark.iter().enumerate().filter(|(_, d)| **d) {
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(GROW)..=(y + GROW).min(h - 1) {
            let row = yy * w;
            data[row + x.saturating_sub(GROW)..=row + (x + GROW).min(w - 1)].fill(255);
        }
    }
    BeamRaster::new(RASTER.0, RASTER.1, data)
}

/// Judges one projector's beam, picture by picture. Times are seconds on any one clock.
struct Judge {
    view: SideView,
    lag: Option<f64>,
    /// What the camera should see of what was shown, and since when, oldest first.
    shown: VecDeque<(f64, Gray)>,
    hold: Hold,
}

impl Judge {
    fn new(view: &AuxScanView) -> Option<Self> {
        let lag = (view.lag_ms > 0).then(|| view.lag_ms as f64 / 1000.0);
        Some(Self {
            view: SideView::new(view)?,
            lag,
            shown: VecDeque::new(),
            hold: Hold::new(lag.unwrap_or(LAG_UNKNOWN)),
        })
    }

    /// The projector shows `picture` (luma, the whole frame) from `t` on.
    fn note(&mut self, t: f64, picture: &Gray) {
        self.shown.push_back((t, self.view.expected(picture)));
        let oldest = t - self.window(t).0;
        // The last picture from before the window is what its start showed.
        while self.shown.get(1).is_some_and(|(at, _)| *at <= t - oldest) {
            self.shown.pop_front();
        }
    }

    /// Between which times what a picture that arrives at `t` shows was on the wall.
    fn window(&self, t: f64) -> (f64, f64) {
        match self.lag {
            Some(lag) => (t - lag - LAG_SLACK, (t - lag + LAG_SLACK).min(t)),
            None => (t - LAG_UNKNOWN, t),
        }
    }

    /// Where the light must be off, by the camera's picture `observed` that arrived at `t`.
    /// `None` when it cannot be said: a picture of another size, or one that may show the wall
    /// from before anything is known of what was on it.
    fn look(&mut self, t: f64, observed: &Gray) -> Option<BeamRaster> {
        if (observed.width, observed.height) != self.view.camera {
            return None;
        }
        let (from, to) = self.window(t);
        let start = self.shown.iter().rposition(|(at, _)| *at <= from)?;
        let (_, first) = self.shown.get(start)?;
        let (mut dimmest, mut brightest) = (first.clone(), first.clone());
        for (_, g) in self
            .shown
            .iter()
            .skip(start + 1)
            .take_while(|(at, _)| *at <= to)
        {
            for ((lo, hi), v) in dimmest
                .data
                .iter_mut()
                .zip(&mut brightest.data)
                .zip(&g.data)
            {
                *lo = (*lo).min(*v);
                *hi = (*hi).max(*v);
            }
        }
        let small = shrink(observed, self.view.step);
        let seen = self.view.blocked(&small, &dimmest, &brightest);
        raster(&self.hold.update(&seen, t))
    }
}

/// What the worker is to watch of one projector.
#[derive(Clone)]
pub struct Watched {
    /// The projector.
    pub projector: String,
    /// Its scan, with this camera's view in it.
    pub scan: Arc<ScanData>,
    /// What its window shows, the dimming included; `None` is black.
    pub scene: Option<Arc<Scene>>,
}

/// The newest judgement of one projector's beam, tied to the scan it was made from.
#[derive(Debug, Clone)]
struct Judged {
    at: Instant,
    scan: Arc<ScanData>,
    raster: Arc<BeamRaster>,
}

#[derive(Default)]
struct Shared {
    watched: Mutex<Vec<Watched>>,
    judged: Mutex<HashMap<String, Judged>>,
    stop: AtomicBool,
}

/// A side camera's worker. Dropping it tells the thread to end and does not wait for it.
pub struct BeamWatch {
    shared: Arc<Shared>,
    stream: Arc<dyn CameraStream>,
    view: lumap_core::camview::CameraView,
    noted: Option<Instant>,
    last_watched: Vec<(String, Arc<ScanData>)>,
}

impl BeamWatch {
    /// Starts watching `stream`, the camera in slot `camera_id` oriented as `view`.
    #[must_use]
    pub fn start(
        camera_id: &str,
        view: lumap_core::camview::CameraView,
        stream: Arc<dyn CameraStream>,
    ) -> Self {
        Self::start_with_hold(camera_id, view, stream, Arc::new(AtomicBool::new(false)))
    }

    /// Starts watching `stream`, pausing the worker loop while `hold` is `true` (used by tests).
    #[must_use]
    pub fn start_with_hold(
        camera_id: &str,
        view: lumap_core::camview::CameraView,
        stream: Arc<dyn CameraStream>,
        hold: Arc<AtomicBool>,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let (worker, watched, id) = (
            Arc::clone(&shared),
            Arc::clone(&stream),
            camera_id.to_string(),
        );
        // A thread that cannot start never judges, and the projectors stay dark.
        if let Err(e) = std::thread::Builder::new()
            .name("lumap-beam".into())
            .spawn(move || run(&worker, &watched, &id, &hold))
        {
            log::warn!("beam dimming cannot watch: {e}");
        }
        Self {
            shared,
            stream,
            view,
            noted: None,
            last_watched: Vec::new(),
        }
    }

    /// The camera orientation this worker was started for.
    #[must_use]
    pub fn view(&self) -> lumap_core::camview::CameraView {
        self.view
    }

    /// True while `stream` is the one it watches: a camera started again is a new stream.
    #[must_use]
    pub fn watches(&self, stream: &Arc<dyn CameraStream>) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.stream), Arc::as_ptr(stream))
    }

    /// True when it is time to say again what the projectors show (see [`NOTE_EVERY`]).
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.noted
            .is_none_or(|at| now.saturating_duration_since(at) >= NOTE_EVERY)
    }

    /// True when `watched` (projector id + scan pointer) differs from what was last sent.
    #[must_use]
    pub fn watch_changed(&self, watched: &[(String, Arc<ScanData>)]) -> bool {
        if self.last_watched.len() != watched.len() {
            return true;
        }
        self.last_watched
            .iter()
            .zip(watched)
            .any(|((id_a, scan_a), (id_b, scan_b))| id_a != id_b || !Arc::ptr_eq(scan_a, scan_b))
    }

    /// Says what is to be watched and what each projector shows now. Any cached judgement for a
    /// projector that left or swapped its scan is dropped immediately.
    pub fn watch(&mut self, watched: Vec<Watched>, now: Instant) {
        self.noted = Some(now);
        self.last_watched = watched
            .iter()
            .map(|w| (w.projector.clone(), Arc::clone(&w.scan)))
            .collect();
        self.shared
            .judged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|id, j| {
                watched
                    .iter()
                    .any(|w| w.projector == *id && Arc::ptr_eq(&w.scan, &j.scan))
            });
        *self
            .shared
            .watched
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = watched;
    }

    /// Where `projector`'s light must be off now for `scan`, or `None` when nobody can say (which
    /// is for the caller to turn into [`dark`]): no judgement yet, a judgement from another scan,
    /// an old one, or a camera that ended.
    #[must_use]
    pub fn judge(
        &self,
        projector: &str,
        scan: &Arc<ScanData>,
        now: Instant,
    ) -> Option<Arc<BeamRaster>> {
        if self.stream.error().is_some() {
            return None;
        }
        let judged = self
            .shared
            .judged
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        judged
            .get(projector)
            .filter(|j| Arc::ptr_eq(&j.scan, scan) && now.saturating_duration_since(j.at) <= STALE)
            .map(|j| Arc::clone(&j.raster))
    }
}

impl Drop for BeamWatch {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// One projector as the worker keeps it.
struct Kept {
    scan: Arc<ScanData>,
    judge: Option<Judge>,
    /// The judge has been told what the projector shows, which is `scene`.
    noted: bool,
    scene: Option<Arc<Scene>>,
}

fn run(shared: &Shared, stream: &Arc<dyn CameraStream>, camera_id: &str, hold: &AtomicBool) {
    let started = Instant::now();
    let mut kept: HashMap<String, Kept> = HashMap::new();
    let mut last_frame: Option<Arc<Frame>> = None;
    // Start after any frame taken before this worker (or before a camera turn/mirror).
    let mut seen = stream.frames_seen();
    let mut grey = Gray::default();
    while !shared.stop.load(Ordering::Relaxed) {
        if hold.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let watched = shared
            .watched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        kept.retain(|id, _| watched.iter().any(|w| w.projector == *id));
        for w in watched {
            let same = |k: &Kept| Arc::ptr_eq(&k.scan, &w.scan);
            if !kept.get(&w.projector).is_some_and(same) {
                let judge = w.scan.views.get(camera_id).and_then(Judge::new);
                kept.insert(
                    w.projector.clone(),
                    Kept {
                        scan: Arc::clone(&w.scan),
                        judge,
                        noted: false,
                        scene: None,
                    },
                );
            }
            let Some(k) = kept.get_mut(&w.projector) else {
                continue;
            };
            let unchanged = match (&k.scene, &w.scene) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if k.noted && unchanged {
                continue;
            }
            if let Some(judge) = &mut k.judge {
                let t = started.elapsed().as_secs_f64();
                let picture = w.scene.as_ref().map_or_else(
                    || Gray::new(RASTER.0, RASTER.1),
                    |s| crate::room::shadows::luma(s, RASTER),
                );
                judge.note(t, &picture);
            }
            k.noted = true;
            k.scene = w.scene;
        }
        let count = stream.frames_seen();
        let Some(frame) = (count != seen).then(|| stream.latest()).flatten() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        seen = count;
        // A phone that froze sends its last picture again and again: that says nothing.
        if last_frame.as_ref().is_some_and(|f| f.rgba == frame.rgba) {
            continue;
        }
        let at = Instant::now();
        let t = started.elapsed().as_secs_f64();
        grey.fill_from_rgba_slice(frame.width, frame.height, &frame.rgba);
        last_frame = Some(frame);
        let judged: HashMap<String, Judged> = kept
            .iter_mut()
            .filter_map(|(id, k)| {
                let raster = Arc::new(k.judge.as_mut()?.look(t, &grey)?);
                Some((
                    id.clone(),
                    Judged {
                        at,
                        scan: Arc::clone(&k.scan),
                        raster,
                    },
                ))
            })
            .collect();
        *shared.judged.lock().unwrap_or_else(PoisonError::into_inner) = judged;
    }
}

#[cfg(test)]
#[path = "beam_tests.rs"]
mod tests;
