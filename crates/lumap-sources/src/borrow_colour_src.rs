//! The picture of Borrow a Colour: a ring waits on the wall, the colour held in it floods out
//! along the room's edges with a bright thin lip, and settles into a soft pool of light. Two
//! colours meet across the wall through the hues between them, and left alone the kept colours
//! drift on, one side at a time.
//!
//! What it draws depends only on the show, on what it is told and on the clock, so a render and
//! a wall show the same. The show holds the colours; the editor tells it the rest with
//! [`LastLightRoom`] each frame ([`BorrowTold`]): where the room's edges are, the ring while it
//! is up, and when a colour last changed. Told nothing it draws the colours at rest.
//!
//! `spill.rs` works out how the front runs over the wall, `paint.rs` draws.

mod paint;
mod spill;

use crate::last_light_src::LastLightRoom;
use crate::{Frame, FrameSource};
use lumap_core::borrow_colour::colour::{as_light, through_hue};
use lumap_core::borrow_colour::{read_borrow_colour_state, RingPlacement};
use lumap_core::project::{Project, SourceKind};
use paint::{paint, Lights, Shown, Wall};
use std::sync::Arc;

/// Key under [`Project::extra`] listing source ids driven by Borrow a Colour.
pub const BORROW_COLOUR_SOURCES_EXTRA_KEY: &str = "borrow_colour_sources";

/// The picture has as many pixels as a square this wide.
const SIDE: u32 = 384;
/// Seconds between two pictures while a colour runs out, and while the colours drift.
const RUNS: f64 = 1.0 / 30.0;
const DRIFTS: f64 = 1.0 / 15.0;
/// Seconds the wall is left alone before its colours drift.
const DRIFT_AFTER: f64 = 16.0;
/// Seconds from one change to the next, and that a change takes. Slow enough that nobody sees it
/// move, only that it has.
const DRIFT_STEP: f64 = 20.0;
const DRIFT_TAKES: f64 = 11.0;

/// A light on each side of the wall, linear: the ring's side, then the far one.
pub type TwoLights = [Option<[f32; 3]>; 2];

/// How far every spot of a wall is from the room's nearest real edge.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeDistanceMap {
    /// Cells across the source's picture.
    pub width: u32,
    /// Cells down it; a cell is as tall as it is wide.
    pub height: u32,
    /// The distance in cells, row by row, `0.0` on an edge.
    pub edge_dt: Vec<f32>,
}

impl EdgeDistanceMap {
    /// True when it has a value for every cell.
    fn whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.edge_dt.len() == self.width as usize * self.height as usize
    }
}

/// The ring on the wall while it waits for a thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingShown {
    /// How far it has come up, `0..=1`; the rest of the wall steps back as it does.
    pub open: f32,
    /// How bright its white disc is, linear light.
    pub lamp: f32,
    /// How much of the rim has filled, `0..=1`.
    pub filled: f32,
    /// The colour it fills with, sRGB.
    pub colour: Option<[f32; 3]>,
}

/// A change of colour that runs over the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spill {
    /// When it began, on the sources' clock.
    pub at: f64,
    /// What the wall had before.
    pub was: TwoLights,
}

/// What one Borrow a Colour is told of the room and of the moment.
#[derive(Debug, Clone, Default)]
pub struct BorrowTold {
    /// The room's edges on its picture; `None` when the room is not scanned.
    pub edges: Option<Arc<EdgeDistanceMap>>,
    /// Where the ring is, `0..=1` across and down; `None` for the place the show says.
    pub spot: Option<[f32; 2]>,
    /// The ring, while it is up.
    pub ring: Option<RingShown>,
    /// The last change of colour.
    pub spill: Option<Spill>,
}

impl PartialEq for BorrowTold {
    /// Edges are the same when they are the same map: they are made once for each scan, and
    /// this is asked every frame.
    fn eq(&self, other: &Self) -> bool {
        let edges = match (&self.edges, &other.edges) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        edges && self.spot == other.spot && self.ring == other.ring && self.spill == other.spill
    }
}

/// A light, or none when it is black.
fn lit(colour: [f32; 3]) -> Option<[f32; 3]> {
    colour.iter().any(|v| *v > 0.0).then_some(colour)
}

/// The settings a picture is made from, to tell when they change.
#[derive(Debug, Clone, Default, PartialEq)]
struct Settings {
    lights: TwoLights,
    /// Every kept colour, the two on the wall first.
    kept: Vec<[f32; 3]>,
    seam: f32,
    ring: RingPlacement,
}

impl Settings {
    fn of(project: &Project, source_id: &str) -> Self {
        let state = read_borrow_colour_state(project);
        let light = |rgb: [f32; 3]| lit(as_light(rgb, state.boost_pct));
        let lights = match (&state.primary, project.source(source_id).map(|s| &s.kind)) {
            (Some(first), _) => [
                light(first.rgb),
                state.secondary.as_ref().and_then(|s| light(s.rgb)),
            ],
            // Nothing borrowed yet: the source's own colour, which a show from before the ring
            // has been showing.
            (
                None,
                Some(SourceKind::Solid {
                    color: [r, g, b, _],
                }),
            ) => [lit(as_light([*r, *g, *b], 0.0)), None],
            (None, _) => [None, None],
        };
        Self {
            lights,
            kept: state.kept().iter().filter_map(|s| light(s.rgb)).collect(),
            seam: state.seam,
            ring: state.ring,
        }
    }

    /// The lights of a wall left alone for `alone` seconds, and whether they are moving.
    fn after(&self, alone: f64) -> (TwoLights, bool) {
        let two = self.lights[1].is_some();
        if self.kept.len() < 2 || alone < DRIFT_AFTER {
            return (self.lights, false);
        }
        let (at, change) = drifted(self.kept.len(), two, alone - DRIFT_AFTER);
        let mut now = at.map(|i| self.kept[i]);
        let mut moves = false;
        if let Some((side, to, gone)) = change {
            now[side] = through_hue(now[side], self.kept[to], gone);
            moves = gone < 1.0;
        }
        ([Some(now[0]), two.then_some(now[1])], moves)
    }
}

/// How long ago `spill` began at clock time `t`. A clock set back (a show started again) has no
/// spill in its future.
fn since(spill: Option<Spill>, t: f64) -> Option<f64> {
    spill.map(|s| t - s.at).filter(|s| *s >= -0.5)
}

/// The lights the Borrow a Colour `source_id` has at clock time `t`, the last change being
/// `spill`: what a new colour runs over.
#[must_use]
pub fn lights_at(project: &Project, source_id: &str, spill: Option<Spill>, t: f64) -> TwoLights {
    let alone = since(spill, t).unwrap_or(t);
    Settings::of(project, source_id).after(alone).0
}

/// Which kept colours the two sides have `secs` after the wall was left alone, and how far the
/// one that changes has gone: at any moment only one side moves.
fn drifted(kept: usize, two: bool, secs: f64) -> ([usize; 2], Option<(usize, usize, f32)>) {
    if secs <= 0.0 || kept < 2 {
        return ([0, 1], None);
    }
    let step = (secs / DRIFT_STEP) as usize;
    let gone = spill::ease(((secs - step as f64 * DRIFT_STEP) / DRIFT_TAKES) as f32);
    let now = |step: usize| -> [usize; 2] {
        if !two {
            [step % kept, 0]
        } else if kept == 2 {
            // Both sides one colour, then the two changed over, then the other colour.
            [[0, 1], [1, 1], [1, 0], [0, 0]][step % 4]
        } else {
            // Each side in turn takes the colour that has been away the longest.
            [2 * step.div_ceil(2) % kept, (2 * (step / 2) + 1) % kept]
        }
    };
    let (from, to) = (now(step), now(step + 1));
    let side = usize::from(from[0] == to[0]);
    (from, Some((side, to[side], gone)))
}

/// Draws Borrow a Colour for one source.
pub struct BorrowColourSource {
    id: String,
    aspect: Option<f64>,
    settings: Settings,
    told: BorrowTold,
    /// The wall's fields, made when they are first needed.
    wall: Option<Wall>,
    /// When the picture was drawn; `None` when it has to be drawn again.
    drawn: Option<f64>,
    /// Seconds until the next picture, `None` when nothing moves.
    next: Option<f64>,
    frame: Arc<Frame>,
}

impl BorrowColourSource {
    /// The picture of the source `id`, `aspect` times as wide as it is tall.
    #[must_use]
    pub fn new(id: String, aspect: Option<f64>) -> Self {
        Self {
            id,
            aspect,
            settings: Settings::default(),
            told: BorrowTold::default(),
            wall: None,
            drawn: None,
            next: None,
            frame: Arc::new(Frame::solid(16, 16, [0, 0, 0, 255])),
        }
    }

    fn size(&self) -> (u32, u32) {
        crate::size_at_aspect(self.aspect.unwrap_or(1.0), SIDE)
    }

    /// Takes what it is told of the room.
    pub fn take_room(&mut self, room: &LastLightRoom) {
        let told = room.borrow.get(&self.id).cloned().unwrap_or_default();
        if told == self.told {
            return;
        }
        let same_edges = match (&told.edges, &self.told.edges) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same_edges || told.spot != self.told.spot {
            self.wall = None;
        }
        self.told = told;
        self.drawn = None;
    }

    fn draw(&mut self, t: f64) {
        let (w, h) = self.size();
        let aspect = f64::from(w) / f64::from(h);
        let ring = &self.settings.ring;
        let spot = self.told.spot.unwrap_or_else(|| ring.spot(aspect as f32));
        let seam = self.settings.seam;
        let edges = self.told.edges.as_deref();
        let wall = self
            .wall
            .get_or_insert_with(|| Wall::new((w, h), spot, seam, edges));
        if (wall.seam() - seam).abs() > 1e-6 {
            wall.set_seam(seam);
        }
        let secs = since(self.told.spill, t);
        let (now, drifts) = self.settings.after(secs.unwrap_or(t));
        let runs = secs.filter(|s| *s < f64::from(paint::SETTLED_SECS));
        let before = self
            .told
            .spill
            .filter(|_| runs.is_some())
            .and_then(|s| Lights::new(s.was));
        let now = Lights::new(now);
        let shown = Shown {
            now: now.as_ref(),
            was: runs.map(|s| (before.as_ref(), s.max(0.0) as f32)),
            ring: self.told.ring.as_ref(),
        };
        if (self.frame.width, self.frame.height) != (w, h) {
            self.frame = Arc::new(Frame::solid(w, h, [0, 0, 0, 255]));
        }
        if let Some(wall) = &self.wall {
            paint(wall, &shown, &mut Arc::make_mut(&mut self.frame).rgba);
        }
        {
            let i = ((h / 2 * w + w / 2) * 4) as usize;
            eprintln!("BRWDBG draw {:p} t={t:.3} {w}x{h} spill={:?} secs={secs:?} ring={:?} spot={spot:?} edges={} lights={:?} mid={:?}", &raw const self.settings, self.told.spill, self.told.ring, self.told.edges.is_some(), self.settings.lights, &self.frame.rgba[i..i + 4]);
        }
        let alone = secs.unwrap_or(t);
        self.next = if runs.is_some() {
            Some(RUNS)
        } else if drifts {
            Some(DRIFTS)
        } else if self.settings.kept.len() > 1 {
            // Still, but not for good: looked at again when the next change is due.
            Some(until_drift(alone).max(DRIFTS))
        } else {
            None
        };
    }
}

/// Seconds until the next change of a wall left alone for `alone`.
fn until_drift(alone: f64) -> f64 {
    if alone < DRIFT_AFTER {
        DRIFT_AFTER - alone
    } else {
        DRIFT_STEP - (alone - DRIFT_AFTER) % DRIFT_STEP
    }
}

impl FrameSource for BorrowColourSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let due = self.drawn.is_none_or(|last| {
            // A clock set back is another moment.
            t < last || self.next.is_some_and(|wait| t - last >= wait)
        });
        if due {
            self.draw(t);
            self.drawn = Some(t);
        }
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure_project(&mut self, project: &Project) {
        let next = Settings::of(project, &self.id);
        if next == self.settings {
            return;
        }
        if next.ring != self.settings.ring {
            self.wall = None;
        }
        self.settings = next;
        self.drawn = None;
    }

    /// Draws at the new shape, with everything it was told: only the fields are made again.
    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        let before = self.size();
        self.aspect = aspect;
        if self.size() == before {
            return false;
        }
        self.wall = None;
        self.drawn = None;
        true
    }
}

/// A small picture of the effect for its tile: a blue on its way over a yellow.
#[must_use]
pub fn tile_picture(width: u32, height: u32) -> Frame {
    let light = |rgb| Lights::new([Some(as_light(rgb, 60.0)), None]);
    let wall = Wall::new((width, height), [0.80, 0.52], 0.5, None);
    let (blue, yellow) = (light([0.16, 0.40, 0.88]), light([0.95, 0.80, 0.10]));
    let shown = Shown {
        now: blue.as_ref(),
        was: Some((yellow.as_ref(), 0.55)),
        ring: None,
    };
    let mut frame = Frame::solid(width.max(2), height.max(2), [0, 0, 0, 255]);
    paint(&wall, &shown, &mut frame.rgba);
    frame
}

/// What of `project` Borrow a Colour is drawn from beside its sources, for the content thread to
/// tell when it changed: which sources they are, and the colours and settings.
pub(crate) fn stamp(project: &Project) -> [Option<serde_json::Value>; 2] {
    [
        BORROW_COLOUR_SOURCES_EXTRA_KEY,
        lumap_core::borrow_colour::BORROW_COLOUR_EXTRA_KEY,
    ]
    .map(|key| serde_json::to_value(project.extra.get(key)?).ok())
}

/// Returns `true` when `source_id` is registered as a Borrow a Colour source in `project.extra`.
#[must_use]
pub fn is_borrow_colour_source(project: &Project, source_id: &str) -> bool {
    project
        .extra
        .get(BORROW_COLOUR_SOURCES_EXTRA_KEY)
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(source_id)))
}

/// Registers `source_id` as a Borrow a Colour procedural flood source in `project.extra`.
pub fn mark_borrow_colour_source(project: &mut Project, source_id: &str) {
    let mut ids: Vec<String> = project
        .extra
        .get(BORROW_COLOUR_SOURCES_EXTRA_KEY)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if !ids.iter().any(|id| id == source_id) {
        ids.push(source_id.to_string());
    }
    if let Ok(val) = serde_json::from_value(serde_json::Value::Array(
        ids.into_iter().map(serde_json::Value::String).collect(),
    )) {
        project
            .extra
            .insert(BORROW_COLOUR_SOURCES_EXTRA_KEY.to_string(), val);
    }
}

#[cfg(test)]
mod tests;
