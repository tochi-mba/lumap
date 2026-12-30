//! The reveal while it plays: the moment a scan lands, each scanned projector shows the room it
//! found on the real wall, and the lamps join in from where they stand.
//!
//! What it looks like is [`lumap_vision::reveal`], pure and tested without a window. This is
//! what plays it: the scans and the lamps are turned into its [`Cast`] on a thread, every
//! projector then has a thread that draws its frames ahead of time, and the projector windows,
//! the scan sheet and the wall simulator all show the newest one ([`Reveal::picture`]). One
//! clock runs all of it. It starts when the pictures are ready, so a slow computer waits in the
//! dark instead of missing the beginning, and dropping the [`Reveal`] ends it everywhere.

use super::ScanData;
use crate::room::fields;
use crate::state::Editor;
use lumap_core::game::ControllerLocation;
use lumap_core::geom::{Homography, Vec2};
use lumap_sources::text_mask;
use lumap_vision::reveal::{self, Brush, Cast, Found, Kind, Score, Stand, View};
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::{homography, Gray, Rgba};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long the whole reveal takes, once it has begun.
pub const LENGTH: Duration = Duration::from_millis((reveal::LENGTH * 1000.0) as u64);
/// The widest a frame is drawn; a projector with more pixels stretches it.
const WIDEST: u32 = 720;
/// The widest on a computer that needs longer than [`SLOW`] for a frame that wide: a softer
/// picture that moves is better than a sharp one that stutters.
const NARROW: u32 = 480;
const SLOW: Duration = Duration::from_millis(28);
/// Working it out again, smaller, must be done by then.
const AGAIN_WITHIN: Duration = Duration::from_secs(5);
/// How long the pictures may take to get ready before the reveal is given up.
const READY_WITHIN: Duration = Duration::from_secs(8);
/// How long projector windows opened for the reveal get to fill their displays.
const WINDOWS_OPEN: Duration = Duration::from_millis(700);
/// The time between two frames.
const FRAME: Duration = Duration::from_micros(16_667);
/// How far ahead of the wall a lamp is told what to show, in seconds: about what a report to a
/// controller takes over Bluetooth, on top of a projector's own delay.
const LAMP_AHEAD: f32 = 0.04;

/// A scanned projector the reveal is to play on.
#[derive(Debug, Clone)]
pub struct Projector {
    /// Its id.
    pub id: String,
    /// Its scan.
    pub scan: Arc<ScanData>,
    /// The names somebody gave its found surfaces, in the scan's order. The scan's own words
    /// for them ("Wide panel, left") are for the list on the sheet, not for the wall.
    pub names: Vec<Option<String>>,
}

/// A lamp that joins in.
#[derive(Debug, Clone)]
pub struct LampSeat {
    /// The controller's id.
    pub id: String,
    /// Its number, from 1.
    pub number: usize,
    /// Whether it is switched on.
    pub here: bool,
    /// Where it was located.
    pub place: Option<ControllerLocation>,
}

/// What a reveal plays.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// Which reveal.
    pub kind: Kind,
    /// The projectors, in the show's order.
    pub projectors: Vec<Projector>,
    /// The lamps in the room.
    pub lamps: Vec<LampSeat>,
    /// Less motion and no flashes.
    pub calm: bool,
}

/// One frame of one projector.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    /// How far into the reveal it is, in seconds.
    pub t: f32,
    /// The frame, premultiplied: its alpha is how much of the show it covers.
    pub frame: Rgba,
}

impl Picture {
    /// How much of the show it still covers: 1 until the hand-over, 0 at the end.
    #[must_use]
    pub fn shut(&self) -> f32 {
        (1.0 - (self.t - reveal::MELT) / (reveal::LENGTH - reveal::MELT)).clamp(0.0, 1.0)
    }
}

/// What happened since a reveal was last asked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Told {
    /// The numbers of the lamps the pulse met.
    pub struck: Vec<usize>,
    /// The surfaces that locked on, by how far across the pictures they are, 0 to 1.
    pub locked: Vec<f64>,
    /// A lamp starts to flare: its light bar is to be told at once.
    pub urgent: bool,
}

/// What the threads that draw and the windows that show share.
#[derive(Debug, Default)]
struct Stage {
    /// When the clock began (or begins), and what plays.
    set: OnceLock<(Instant, Score)>,
    /// It is over, or somebody ended it.
    gone: AtomicBool,
    /// The newest frame of each projector.
    newest: Vec<Mutex<Option<Arc<Picture>>>>,
}

/// A reveal in flight.
#[derive(Debug)]
pub struct Reveal {
    asked: Instant,
    /// The projectors it plays on.
    projectors: Vec<String>,
    /// Projector windows opened for it, to close when it ends.
    opened: Vec<String>,
    /// The lamps that join in: id and number.
    lamps: Vec<(String, usize)>,
    stage: Arc<Stage>,
    /// Up to where [`Reveal::tell`] has told, in seconds.
    told: f32,
}

impl Drop for Reveal {
    fn drop(&mut self) {
        self.stage.gone.store(true, Ordering::Relaxed);
    }
}

impl Reveal {
    /// A reveal with no pictures, on `projectors`, begun `now`.
    pub fn new(projectors: Vec<String>, opened: Vec<String>, now: Instant) -> Self {
        let stage = Stage::default();
        let _ = stage.set.set((now, Score::new(&Cast::default())));
        Self {
            asked: now,
            projectors,
            opened,
            lamps: Vec::new(),
            stage: Arc::new(stage),
            told: 0.0,
        }
    }

    /// Plays `plan`; `opened` are the windows opened for it. The clock begins once the frames
    /// can be drawn.
    pub fn play(plan: Plan, opened: Vec<String>, now: Instant) -> Self {
        let stage = Arc::new(Stage {
            newest: plan.projectors.iter().map(|_| Mutex::default()).collect(),
            ..Stage::default()
        });
        let out = Self {
            asked: now,
            projectors: plan.projectors.iter().map(|p| p.id.clone()).collect(),
            lamps: plan
                .lamps
                .iter()
                .map(|l| (l.id.clone(), l.number))
                .collect(),
            stage: Arc::clone(&stage),
            told: 0.0,
            opened,
        };
        let from = if out.opened.is_empty() {
            now
        } else {
            now + WINDOWS_OPEN
        };
        let started = std::thread::Builder::new()
            .name("lumap-reveal".into())
            .spawn(move || run(&stage, &plan, from));
        if let Err(e) = started {
            // Nothing will ever be ready: `at` gives it up.
            log::warn!("the reveal cannot be drawn: {e}");
        }
        out
    }

    /// A reveal of `plan` worked out here and now, begun `now`, that draws no frames by itself:
    /// what a test asks about its lamps and its surfaces.
    pub fn at_once(plan: &Plan, now: Instant) -> Self {
        let stage = Stage::default();
        let _ = stage.set.set((now, Score::new(&cast(plan))));
        Self {
            asked: now,
            projectors: plan.projectors.iter().map(|p| p.id.clone()).collect(),
            opened: Vec::new(),
            lamps: plan
                .lamps
                .iter()
                .map(|l| (l.id.clone(), l.number))
                .collect(),
            stage: Arc::new(stage),
            told: 0.0,
        }
    }

    /// True when it plays on this projector.
    pub fn covers(&self, projector: &str) -> bool {
        self.projectors.iter().any(|p| p == projector)
    }

    /// The projectors it plays on.
    pub fn projectors(&self) -> &[String] {
        &self.projectors
    }

    /// The projector windows opened for it.
    pub fn opened(&self) -> &[String] {
        &self.opened
    }

    /// When it was asked for: what tells it from one started since.
    pub fn asked(&self) -> Instant {
        self.asked
    }

    /// How many seconds in it is, or `None` once it is over. 0 while it gets ready.
    pub fn at(&self, now: Instant) -> Option<f32> {
        let Some((begun, _)) = self.stage.set.get() else {
            let waited = now.saturating_duration_since(self.asked);
            return (waited < READY_WITHIN).then_some(0.0);
        };
        let t = now.saturating_duration_since(*begun);
        (t < LENGTH).then_some(t.as_secs_f32())
    }

    /// The newest frame for `projector`: the same one for every window that shows it.
    pub fn picture(&self, projector: &str) -> Option<Arc<Picture>> {
        let i = self.projectors.iter().position(|p| p == projector)?;
        let newest = self.stage.newest.get(i)?;
        newest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What each lamp shows at `now`, by controller id, straight RGB; and how much of it is
    /// left of the reveal, 1 until the show comes back and 0 at the end.
    pub fn lights(&self, now: Instant) -> (Vec<(String, [f32; 3])>, f32) {
        let Some(t) = self.at(now) else {
            return (Vec::new(), 0.0);
        };
        let Some((_, score)) = self.stage.set.get() else {
            // Getting ready: every lamp waits in the dark for it.
            let dark = self.lamps.iter().map(|(id, _)| (id.clone(), [0.0; 3]));
            return (dark.collect(), 1.0);
        };
        let t = (t + LAMP_AHEAD).min(reveal::LENGTH - 0.01);
        let lights = self
            .lamps
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (id.clone(), score.lamp(i, t)))
            .collect();
        let left = 1.0 - (t - reveal::MELT) / (reveal::LENGTH - reveal::MELT);
        (lights, left.clamp(0.0, 1.0))
    }

    /// What happened since this was last asked, a lamp's part of it as early as its light is.
    pub fn tell(&mut self, now: Instant) -> Told {
        let (Some(t), Some((_, score))) = (self.at(now), self.stage.set.get()) else {
            return Told::default();
        };
        let (from, to) = (self.told, t + LAMP_AHEAD);
        if to <= from {
            return Told::default();
        }
        self.told = to;
        let struck = score.struck(from, to);
        Told {
            urgent: !struck.is_empty() || score.flashes(from, to),
            struck: struck
                .into_iter()
                .filter_map(|i| self.lamps.get(i).map(|l| l.1))
                .collect(),
            locked: score.locked(from, to),
        }
    }
}

impl Editor {
    /// Ends the reveal, at once and everywhere, and closes the projector windows that were
    /// opened for it. A show keeps its windows.
    pub fn stop_reveal(&mut self) {
        if let Some(reveal) = self.reveal.take() {
            if !self.show_mode {
                self.open_outputs.retain(|id| !reveal.opened().contains(id));
            }
        }
    }
}

/// Gets the reveal ready, starts its clock and draws until it is over.
fn run(stage: &Stage, plan: &Plan, from: Instant) {
    let asked = Instant::now();
    let mut score = Score::new(&cast(plan));
    let took = asked.elapsed();
    if stage.gone.load(Ordering::Relaxed) {
        return;
    }
    if took * 2 < AGAIN_WITHIN && frame_takes(&score) > SLOW {
        score = Score::new(&cast_at(plan, NARROW));
        if stage.gone.load(Ordering::Relaxed) {
            return;
        }
    }
    let begun = from.max(Instant::now());
    let _ = stage.set.set((begun, score));
    let Some((_, score)) = stage.set.get() else {
        return;
    };
    std::thread::scope(|scope| {
        for (view, newest) in stage.newest.iter().enumerate() {
            scope.spawn(move || draw(stage, score, view, begun, newest));
        }
    });
}

/// How long this computer needs for a frame in the middle of `score`, at its best of three.
fn frame_takes(score: &Score) -> Duration {
    let mut brush = Brush::default();
    let mut frame = Rgba::default();
    let once = |_| {
        let began = Instant::now();
        brush.paint(score, 0, reveal::SPREAD, &mut frame);
        began.elapsed()
    };
    (0..3).map(once).min().unwrap_or_default()
}

/// Draws the frames of one projector until the reveal is over, each for the moment it will be
/// done.
fn draw(
    stage: &Stage,
    score: &Score,
    view: usize,
    begun: Instant,
    newest: &Mutex<Option<Arc<Picture>>>,
) {
    let mut brush = Brush::default();
    let mut took = Duration::ZERO;
    let mut spare: Vec<Arc<Picture>> = Vec::new();
    while !stage.gone.load(Ordering::Relaxed) {
        let started = Instant::now();
        let done = started + took;
        let t = done.saturating_duration_since(begun).as_secs_f32();
        if t >= reveal::LENGTH {
            break;
        }
        // One nobody shows any more is drawn over; three are enough once it runs.
        let free = spare.iter_mut().position(|p| Arc::get_mut(p).is_some());
        let mut picture = free.map_or_else(Arc::default, |i| spare.swap_remove(i));
        if let Some(p) = Arc::get_mut(&mut picture) {
            p.t = t;
            brush.paint(score, view, t, &mut p.frame);
        }
        spare.push(Arc::clone(&picture));
        *newest.lock().unwrap_or_else(PoisonError::into_inner) = Some(picture);
        took = started.elapsed();
        std::thread::sleep(FRAME.saturating_sub(took));
    }
}

/// The size the frames for `scan` are drawn at, at most `widest` wide.
fn size_for(scan: &ScanData, widest: u32) -> (u32, u32) {
    let (pw, ph) = (scan.map.proj_w.max(1), scan.map.proj_h.max(1));
    let w = pw.min(widest);
    let h = (u64::from(ph) * u64::from(w) / u64::from(pw)).max(1) as u32;
    (w, h)
}

/// What the reveal is made from. Takes a while: not on the thread that draws lumap.
#[must_use]
pub fn cast(plan: &Plan) -> Cast {
    cast_at(plan, WIDEST)
}

/// [`cast`] for frames at most `widest` wide.
fn cast_at(plan: &Plan, widest: u32) -> Cast {
    let planes: Vec<Option<Homography>> = plan.projectors.iter().map(|p| plane(&p.scan)).collect();
    let first = plan
        .projectors
        .first()
        .map(|p| (&*p.scan, planes[0].as_ref()));
    let mut beside = 0.0;
    let mut views = Vec::new();
    for (p, plane) in plan.projectors.iter().zip(&planes) {
        let size = size_for(&p.scan, widest);
        let to_room = first
            .and_then(|(scan, own)| room_of(&p.scan, plane.as_ref()?, scan, own?, size))
            .unwrap_or_else(|| next_to(size, beside));
        beside += f64::from(size.0) / f64::from(size.1);
        views.push(View {
            // Without the edges the scan itself doubts: a line on a shadow is a wrong line.
            fields: sure_only(&Arc::new(fields::compute(&p.scan, size)), &p.scan.features),
            to_room,
            found: found(p, size),
        });
    }
    let stands: Vec<Stand> = plan
        .lamps
        .iter()
        .map(|l| {
            l.place
                .as_ref()
                .map_or(Stand::Unknown, |place| stand(place, plan, &views, first))
        })
        .collect();
    // The scan starts from the thing in somebody's hand, where one stands in the light.
    let from = plan.lamps.iter().zip(&stands).position(|(l, s)| match s {
        Stand::In(view, at) if l.here => {
            let fade = &views[*view].fields.reach.fade;
            fade.sample(at.x as f32, at.y as f32) > 0.4
        }
        _ => false,
    });
    Cast {
        kind: plan.kind,
        views,
        lamps: stands,
        from,
        calm: plan.calm,
        words: Some(words),
    }
}

/// A line of text for the wall.
fn words(text: &str, size: f32) -> Gray {
    let (width, height, data) = text_mask::letters(text, size.max(9.0));
    Gray {
        width,
        height,
        data,
    }
}

/// The found surfaces of a projector in the pixels of a frame of `size`, with their names.
fn found(p: &Projector, size: (u32, u32)) -> Vec<Found> {
    let (kx, ky) = (
        f64::from(size.0) / f64::from(p.scan.map.proj_w.max(1)),
        f64::from(size.1) / f64::from(p.scan.map.proj_h.max(1)),
    );
    p.scan
        .found
        .iter()
        .enumerate()
        .map(|(i, s)| Found {
            outline: s
                .points
                .iter()
                .map(|p| Vec2::new(p.x * kx, p.y * ky))
                .collect(),
            name: p.names.get(i).cloned().flatten(),
        })
        .collect()
}

/// Where the lamp located at `place` stands: in a picture, or outside them all at the place of
/// the first projector's wall the camera saw it against.
fn stand(
    place: &ControllerLocation,
    plan: &Plan,
    views: &[View],
    first: Option<(&ScanData, Option<&Homography>)>,
) -> Stand {
    if let (Some(id), Some([x, y])) = (&place.projector, place.projector_pos) {
        let view = plan.projectors.iter().position(|p| p.id == *id);
        if let Some(view) = view.filter(|_| x.is_finite() && y.is_finite()) {
            let (w, h) = (views[view].fields.width, views[view].fields.height);
            return Stand::In(
                view,
                Vec2::new(
                    x.clamp(0.0, 1.0) * f64::from(w),
                    y.clamp(0.0, 1.0) * f64::from(h),
                ),
            );
        }
    }
    let Some((scan, Some(plane))) = first else {
        return Stand::Unknown;
    };
    let [x, y] = place.camera_pos;
    let seen = Vec2::new(
        x * f64::from(scan.corr.cam_w),
        y * f64::from(scan.corr.cam_h),
    );
    let straight = scan.lens().map_or(seen, |l| l.undistort(seen));
    plane
        .map(straight)
        .filter(|p| p.is_finite())
        .map_or(Stand::Unknown, |p| {
            Stand::Beyond(p * (1.0 / f64::from(scan.map.proj_h.max(1))))
        })
}

/// The scan's main wall as one map from the camera's straightened pixels to the projector's.
fn plane(scan: &ScanData) -> Option<Homography> {
    if let Some(wall) = &scan.wall {
        return Some(wall.map);
    }
    let lens = scan.lens();
    let (w, h) = (scan.map.proj_w, scan.map.proj_h);
    let pairs: Vec<(Vec2, Vec2)> = (0..12)
        .flat_map(|y| (0..16).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let (px, py) = ((2 * x + 1) * w / 32, (2 * y + 1) * h / 24);
            let seen = scan.map.get(px, py)?;
            let straight = lens.map_or(seen, |l| l.undistort(seen));
            Some((straight, Vec2::new(f64::from(px), f64::from(py))))
        })
        .collect();
    homography::fit(&pairs)
}

fn corners((w, h): (u32, u32)) -> [Vec2; 4] {
    let (w, h) = (f64::from(w), f64::from(h));
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| Vec2::new(x, y))
}

/// From a frame of `scan` to the room's flat map, which is the first projector's picture in
/// heights of it, carried over the wall both see through the same camera. `None` when another
/// camera (or another view of it) scanned it, or the two walls do not make sense together.
fn room_of(
    scan: &ScanData,
    plane: &Homography,
    first: &ScanData,
    first_plane: &Homography,
    size: (u32, u32),
) -> Option<Homography> {
    let of = |s: &ScanData| (s.corr.cam_w, s.corr.cam_h, s.stats.view);
    if scan.stats.camera != first.stats.camera || of(scan) != of(first) {
        return None;
    }
    let from = corners(size);
    let own = corners((scan.map.proj_w, scan.map.proj_h));
    let high = f64::from(first.map.proj_h.max(1));
    let mut to = [Vec2::ZERO; 4];
    for (to, p) in to.iter_mut().zip(own) {
        let over = if std::ptr::eq(scan, first) {
            p
        } else {
            first_plane.map(plane.unmap(p)?)?
        };
        *to = over * (1.0 / high);
    }
    // The right way round, and of a size a neighbour can have.
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).cross(c - b);
    let sane = (0..4).all(|i| {
        let side = to[i].distance(to[(i + 1) % 4]);
        turn(to[i], to[(i + 1) % 4], to[(i + 2) % 4]) > 0.0 && (0.1..12.0).contains(&side)
    });
    if !sane {
        return None;
    }
    Homography::from_points(from, to).ok()
}

/// The place of a picture nothing ties to the first one: to its right, as they stand in the
/// show.
fn next_to(size: (u32, u32), beside: f64) -> Homography {
    let high = f64::from(size.1.max(1));
    let to = corners(size).map(|p| p * (1.0 / high) + Vec2::new(beside, 0.0));
    Homography::from_points(corners(size), to).unwrap_or_else(|_| Homography::identity())
}
