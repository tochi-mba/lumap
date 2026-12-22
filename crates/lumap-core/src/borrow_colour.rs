//! Borrow a Colour: the colours taken from things and lent to the wall, and its settings, kept
//! in `Project::extra`. [`ring`] reads a thing held in the ring on the wall, and [`colour`]
//! holds the sums that turn what it is into light.

pub mod colour;
pub mod ring;

use crate::project::Project;
use colour::{clamp_finite, clamp_rgb};
pub use colour::{name_colour, rgb_to_hex};
use serde::{Deserialize, Serialize};

/// Key under [`Project::extra`] storing [`BorrowedColourState`] with zero schema bump.
pub const BORROW_COLOUR_EXTRA_KEY: &str = "borrow_colour";
/// Default boost percentage applied to borrowed colours so they read well as projected light.
pub const DEFAULT_BOOST_PCT: f32 = 50.0;
/// Default number of recent borrowed colours retained for solo drift.
pub const DEFAULT_KEEPS: u8 = 2;
/// Maximum number of borrowed colours retained in `keeps` history.
pub const MAX_KEEPS: u8 = 5;
/// Default seam position between primary and secondary borrowed colours (`0.0..=1.0`).
pub const DEFAULT_SEAM: f32 = 0.5;
/// The ring's radius, on a surface whose shorter side is 1: a hand and what it holds fit in it.
pub const RING_RADIUS: f32 = 0.15;
/// How much of the ring's radius is the white disc the thing is held in; the rest is a dark gap
/// and the rim that fills.
pub const RING_DISC: f32 = 0.84;

/// Where the ring waits on the wall for somebody to hold something in it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingPlacement {
    /// At the left of the wall.
    Left,
    /// At the right of the wall (default).
    #[default]
    Right,
    /// In the middle of the surface with this id.
    Surface(String),
}

impl RingPlacement {
    /// Where the ring's middle is, `[x, y]` in `0..=1`, on a wall `aspect` times as wide as it is
    /// tall: far enough in that the whole ring and its glow lie on it.
    #[must_use]
    pub fn spot(&self, aspect: f32) -> [f32; 2] {
        let aspect = clamp_finite(aspect, 0.25, 4.0, 1.0);
        // On a wall taller than it is wide the shorter side is its width.
        let inset = (1.3 * RING_RADIUS / aspect.max(1.0)).max(0.14);
        match self {
            Self::Left => [inset, 0.50],
            Self::Right => [1.0 - inset, 0.50],
            Self::Surface(_) => [0.50, 0.50],
        }
    }
    /// Plain-English label for UI menus.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Left => "Left".to_string(),
            Self::Right => "Right".to_string(),
            Self::Surface(id) => format!("Surface: {id}"),
        }
    }
}

/// How a borrowed colour swatch entered the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorrowOrigin {
    /// Taken from a thing held in the ring on the wall.
    #[default]
    CameraRing,
    /// Taken with the phone's Match object.
    PhonePalette,
    /// Picked by hand.
    ManualPick,
}

/// One borrowed colour entry kept for dual-colour spilling and solo drift.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BorrowedSwatch {
    /// The thing's own colour, sRGB in `0.0..=1.0`; Boost is laid on when it is drawn.
    pub rgb: [f32; 3],
    /// Lowercase `#rrggbb` hex string.
    pub hex: String,
    /// Plain household colour name (`"yellow"`, `"green"`, `"crimson"`).
    pub name: String,
    /// Where the swatch came from.
    #[serde(default)]
    pub origin: BorrowOrigin,
}

impl BorrowedSwatch {
    /// Builds a swatch from sRGB `[0..=1]` values and an origin.
    #[must_use]
    pub fn new(rgb: [f32; 3], origin: BorrowOrigin) -> Self {
        let clamped = clamp_rgb(rgb);
        Self {
            rgb: clamped,
            hex: rgb_to_hex(clamped),
            name: name_colour(clamped).to_string(),
            origin,
        }
    }
}

/// Persistent settings and swatch history for Borrow a Colour stored in [`Project::extra`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BorrowedColourState {
    /// Where the waiting ring sits (`left`, `right`, or a specific surface).
    pub ring: RingPlacement,
    /// Saturation/luminance boost (`0..=100%`, default `50%`).
    pub boost_pct: f32,
    /// Number of borrowed colours kept for solo drift (`1..=5`, default `2`).
    pub keeps: u8,
    /// Active primary borrowed swatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<BorrowedSwatch>,
    /// Optional second borrowed swatch meeting `primary` along `seam`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<BorrowedSwatch>,
    /// Draggable seam position in `0.0..=1.0` separating `primary` and `secondary`.
    pub seam: f32,
    /// Most recent borrowed swatches, newest first, capped to `keeps`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<BorrowedSwatch>,
}

impl Default for BorrowedColourState {
    fn default() -> Self {
        Self {
            ring: RingPlacement::Right,
            boost_pct: DEFAULT_BOOST_PCT,
            keeps: DEFAULT_KEEPS,
            primary: None,
            secondary: None,
            seam: DEFAULT_SEAM,
            history: Vec::new(),
        }
    }
}

fn to_rgba(swatch: Option<&BorrowedSwatch>) -> Option<[f32; 4]> {
    swatch.map(|s| [s.rgb[0], s.rgb[1], s.rgb[2], 1.0])
}

impl BorrowedColourState {
    /// Clamps numeric fields and trims `history` to `keeps`.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.boost_pct = clamp_finite(self.boost_pct, 0.0, 100.0, DEFAULT_BOOST_PCT);
        self.keeps = self.keeps.clamp(1, MAX_KEEPS);
        self.seam = clamp_finite(self.seam, 0.0, 1.0, DEFAULT_SEAM);
        self.history.truncate(usize::from(self.keeps));
        self
    }
    /// True when the state matches defaults and carries no borrowed colours.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.ring == RingPlacement::Right
            && (self.boost_pct - DEFAULT_BOOST_PCT).abs() < 1e-4
            && self.keeps == DEFAULT_KEEPS
            && self.primary.is_none()
            && self.secondary.is_none()
            && (self.seam - DEFAULT_SEAM).abs() < 1e-4
            && self.history.is_empty()
    }
    /// Takes a newly borrowed colour: it becomes `primary`, the light at the ring, and the one
    /// that was there moves over to be `secondary` (or goes, when only one colour is kept).
    pub fn record_borrow(&mut self, rgb: [f32; 3], origin: BorrowOrigin) -> BorrowedSwatch {
        let swatch = BorrowedSwatch::new(rgb, origin);
        self.keeps = self.keeps.clamp(1, MAX_KEEPS);
        let before = self.primary.replace(swatch.clone());
        if self.keeps == 1 {
            self.secondary = None;
        } else if before.as_ref().is_some_and(|s| s.hex != swatch.hex) {
            self.secondary = before;
        }
        self.keep(swatch.clone());
        swatch
    }
    /// Puts a colour in the place of the last one borrowed, which was the wrong one.
    pub fn replace_borrow(&mut self, rgb: [f32; 3], origin: BorrowOrigin) -> BorrowedSwatch {
        let swatch = BorrowedSwatch::new(rgb, origin);
        if let Some(wrong) = self.primary.replace(swatch.clone()) {
            self.history.retain(|s| s.hex != wrong.hex);
        }
        self.keep(swatch.clone());
        swatch
    }
    fn keep(&mut self, swatch: BorrowedSwatch) {
        self.history.retain(|s| s.hex != swatch.hex);
        self.history.insert(0, swatch);
        self.history.truncate(usize::from(self.keeps));
    }
    /// Every colour the wall has to show, newest first, each once: the two on it, then the
    /// others kept.
    #[must_use]
    pub fn kept(&self) -> Vec<&BorrowedSwatch> {
        let mut all: Vec<&BorrowedSwatch> = Vec::new();
        for s in self
            .primary
            .iter()
            .chain(&self.secondary)
            .chain(&self.history)
        {
            if all.iter().all(|k| k.hex != s.hex) {
                all.push(s);
            }
        }
        all.truncate(usize::from(MAX_KEEPS));
        all
    }
    /// Updates `boost_pct` clamped to `0..=100`.
    pub fn set_boost(&mut self, boost_pct: f32) {
        self.boost_pct = clamp_finite(boost_pct, 0.0, 100.0, DEFAULT_BOOST_PCT);
    }
    /// Updates `keeps` clamped to `1..=5` and lets go of the colours beyond it.
    pub fn set_keeps(&mut self, keeps: u8) {
        self.keeps = keeps.clamp(1, MAX_KEEPS);
        self.history.truncate(usize::from(self.keeps));
        if self.keeps == 1 {
            self.secondary = None;
        }
    }
    /// Updates the dual-colour `seam` clamped to `0.0..=1.0`.
    pub fn set_seam(&mut self, seam: f32) {
        self.seam = clamp_finite(seam, 0.0, 1.0, DEFAULT_SEAM);
    }
    /// Primary colour as RGBA `[r, g, b, 1.0]` for `SourceKind::Solid`.
    #[must_use]
    pub fn primary_rgba(&self) -> Option<[f32; 4]> {
        to_rgba(self.primary.as_ref())
    }
    /// Secondary colour as RGBA `[r, g, b, 1.0]`.
    #[must_use]
    pub fn secondary_rgba(&self) -> Option<[f32; 4]> {
        to_rgba(self.secondary.as_ref())
    }
}

/// Reads [`BorrowedColourState`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_borrow_colour_state(project: &Project) -> BorrowedColourState {
    project
        .extra
        .get(BORROW_COLOUR_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<BorrowedColourState>().ok())
        .map_or_else(BorrowedColourState::default, BorrowedColourState::sanitized)
}

/// Persists `state` into `project.extra`, removing the key when equal to default.
pub fn write_borrow_colour_state(project: &mut Project, state: &BorrowedColourState) {
    let clean = state.clone().sanitized();
    if clean.is_default() {
        project.extra.remove(BORROW_COLOUR_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(BORROW_COLOUR_EXTRA_KEY.into(), v);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_colour_is_at_the_ring_and_the_one_before_it_moves_over() {
        let mut p = Project::default();
        let mut state = read_borrow_colour_state(&p);
        assert!(state.is_default() && state.kept().is_empty());
        state.record_borrow([0.95, 0.88, 0.12], BorrowOrigin::CameraRing);
        assert!(state.secondary.is_none());
        state.record_borrow([0.18, 0.42, 0.85], BorrowOrigin::ManualPick);
        write_borrow_colour_state(&mut p, &state);
        let read = read_borrow_colour_state(&Project::from_toml(&p.to_toml().unwrap()).unwrap());
        assert_eq!(read, state);
        let names: Vec<&str> = read.kept().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["blue", "yellow"]);
        assert_eq!(read.secondary.unwrap().name, "yellow");

        // The same thing twice is one colour, and does not push the other away.
        state.record_borrow([0.18, 0.42, 0.85], BorrowOrigin::CameraRing);
        assert_eq!(state.kept().len(), 2);
        // The wrong colour is replaced, not kept beside the right one.
        state.replace_borrow([0.82, 0.14, 0.20], BorrowOrigin::CameraRing);
        let names: Vec<&str> = state.kept().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["red", "yellow"]);
        state.set_keeps(1);
        assert_eq!(state.kept().len(), 1);
        state.record_borrow([0.22, 0.74, 0.24], BorrowOrigin::PhonePalette);
        assert_eq!(state.kept().len(), 1);
        assert_eq!(state.primary.unwrap().name, "green");
    }

    #[test]
    fn the_whole_ring_lies_on_a_wall_of_any_shape() {
        for aspect in [0.3_f32, 0.5, 1.0, 16.0 / 9.0, 3.8] {
            for ring in [
                RingPlacement::Left,
                RingPlacement::Right,
                RingPlacement::Surface("a".into()),
            ] {
                let [x, y] = ring.spot(aspect);
                let across = aspect.max(1.0);
                let tall = (1.0 / aspect).max(1.0);
                assert!(x * across >= RING_RADIUS && (1.0 - x) * across >= RING_RADIUS);
                assert!(y * tall >= RING_RADIUS);
            }
        }
        assert!(RingPlacement::Left.spot(1.5)[0] < 0.5 && RingPlacement::Right.spot(1.5)[0] > 0.5);
    }
}
