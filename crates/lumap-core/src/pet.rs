//! Built-in procedural room pet (**Mote**): pose, mood, normalised position along a room
//! feature path (ledge, doorframe, shelf), the patrol that walks it along that path by itself,
//! and parameter address support so Mote can walk, sit, sleep, or greet live without
//! pre-rendered video files.
//!
//! A pet with a [`PetLook`] is one of the new ones: eleven kinds with parts that mix
//! (`look.rs`), a life of its own (`roam.rs`) and a whole random one at a press
//! (`surprise.rs`). One without is the first Mote, which stays exactly as it was.

mod character;
mod look;
mod roam;
mod surprise;

pub use character::{
    NightWindow, PetCharacter, PetContext, PetInteraction, PetLife, PetPeer, PetState, PetStep,
    DEFAULT_NIGHT_END, DEFAULT_NIGHT_START,
};
pub use look::{
    PetBuild, PetEars, PetEyes, PetHat, PetKind, PetLook, PetMade, PetNeck, PetPattern, PetTail,
    CLASSIC, NAME_MAX, NEW_PATROL, NEW_SCALE, OWN, SIZES,
};
pub use roam::{PetAct, PetMoment, CHAPTER, TURN};

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Seconds Mote rests at each end of its path before it turns round on patrol.
pub const PATROL_DWELL: f64 = 1.5;
/// Fastest patrol, in frame widths per second.
pub const MAX_PATROL: f64 = 0.5;
/// The flat ledge Mote stands on when no path is drawn.
const DEFAULT_PATH: [[f64; 2]; 2] = [[0.12, 0.78], [0.88, 0.78]];
/// The shortest stretch of a scanned ledge worth walking, in source widths.
const MIN_LEDGE_RUN: f64 = 0.05;
/// Points tried along a ledge's top edge when it is taken into the pet's picture.
const LEDGE_SAMPLES: usize = 17;

/// Locomotion or expressive pose of the built-in Pet source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetPose {
    /// Upright tail sway.
    #[default]
    Idle,
    /// Walking stride along the configured path.
    Walk,
    /// Compact seated silhouette.
    Sit,
    /// Mid-air arch across gaps.
    Leap,
    /// Curled sleeping silhouette.
    Sleep,
    /// Alert perked ears & greeting wave.
    Greet,
    /// It lives by itself: walks, stops, looks round, sits and naps. The first Mote walks.
    Roam,
}

impl PetPose {
    /// Every supported pose in UI order.
    pub const ALL: [Self; 7] = [
        Self::Roam,
        Self::Idle,
        Self::Walk,
        Self::Sit,
        Self::Leap,
        Self::Sleep,
        Self::Greet,
    ];

    /// Human label shown in the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Walk => "Walk",
            Self::Sit => "Sit",
            Self::Leap => "Leap",
            Self::Sleep => "Sleep",
            Self::Greet => "Greet",
            Self::Roam => "By itself",
        }
    }

    /// Parses a pose name for OSC / parameter updates.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "idle" => Some(Self::Idle),
            "walk" => Some(Self::Walk),
            "sit" => Some(Self::Sit),
            "leap" | "jump" => Some(Self::Leap),
            "sleep" => Some(Self::Sleep),
            "greet" | "wave" => Some(Self::Greet),
            "by itself" | "roam" => Some(Self::Roam),
            _ => None,
        }
    }
}

/// Emotional mood controlling Mote's ear perk, eye brightness, and bounce speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetMood {
    /// Gentle breathing.
    #[default]
    Calm,
    /// Bouncy cadence and bright wide eyes.
    Playful,
    /// Tilted head and inquisitive blinks.
    Curious,
    /// Slow drowsy half-lids.
    Sleepy,
}

impl PetMood {
    /// Every supported mood in UI order.
    pub const ALL: [Self; 4] = [Self::Calm, Self::Playful, Self::Curious, Self::Sleepy];

    /// Human label shown in the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Playful => "Playful",
            Self::Curious => "Curious",
            Self::Sleepy => "Sleepy",
        }
    }

    /// How briskly this mood walks a patrol, as a multiple of the set patrol speed.
    #[must_use]
    pub const fn pace(self) -> f64 {
        match self {
            Self::Calm => 0.8,
            Self::Playful => 1.6,
            Self::Curious => 1.0,
            Self::Sleepy => 0.4,
        }
    }

    /// Parses a mood name for OSC / parameter updates.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "calm" => Some(Self::Calm),
            "playful" => Some(Self::Playful),
            "curious" => Some(Self::Curious),
            "sleepy" => Some(Self::Sleepy),
            _ => None,
        }
    }
}

/// Where Mote stands at one moment, and which way it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetPlacement {
    /// How far along the path it is, by distance (`0.0..=1.0`).
    pub progress: f64,
    /// Where its feet touch the path, in normalised source `[0, 1]^2` coordinates.
    pub feet: [f64; 2],
    /// `1.0` when it looks towards +x (right), `-1.0` towards -x (left).
    pub facing: f64,
    /// True while a patrol is carrying it along the path (false while it rests or stays put).
    pub moving: bool,
    /// While it is in the air across a gap between two ledges ([`PetConfig::gaps`]): how high
    /// above the straight line from one ledge to the next it is, as a share of the frame's
    /// height (`0.0` at take-off and landing, highest halfway). `feet` stays on that line.
    pub leap: Option<f64>,
}

/// Where along the path a point is: the point, the unit direction there, which stretch of the
/// usable waypoints it is on, how far along that stretch, and the stretch's length.
struct Sample {
    point: [f64; 2],
    tangent: [f64; 2],
    stretch: usize,
    along: f64,
    length: f64,
}

/// Persisted configuration for [`crate::project::SourceKind::Pet`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetConfig {
    /// Current pose.
    pub pose: PetPose,
    /// Current emotional mood.
    pub mood: PetMood,
    /// Normalized progress along `path` (`0.0..=1.0`).
    pub position: f64,
    /// Relative body height as a share of the frame (`0.06..=0.5`).
    pub scale: f64,
    /// Primary fur/glow colour RGBA (`0.0..=1.0`).
    pub color: [f32; 4],
    /// Polyline waypoints in normalised source `[0, 1]^2` coords (empty uses default horizontal ledge).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<[f64; 2]>,
    /// How fast the Walk pose patrols the path by itself, in frame widths per second
    /// (`0.0..=0.5`). `0.0` keeps Mote walking on the spot at `position`.
    pub patrol: f64,
    /// Joins between ledges: `i` means the stretch from `path[i]` to `path[i + 1]` is a gap
    /// Mote leaps across in an arc instead of walking (set by *Roam every ledge*).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<usize>,
    /// What it looks like. Left out, it is the first Mote, drawn as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<PetLook>,
    /// Personality sliders that shape what it chooses to do. Optional for older shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<PetCharacter>,
}

impl Default for PetConfig {
    fn default() -> Self {
        Self {
            pose: PetPose::Idle,
            mood: PetMood::Calm,
            position: 0.5,
            scale: 0.18,
            color: [1.0, 0.72, 0.34, 1.0],
            path: Vec::new(),
            patrol: 0.06,
            gaps: Vec::new(),
            look: None,
            character: None,
        }
    }
}

/// How high Mote's arc over a gap `length` long rises, as a share of the frame.
fn leap_height(length: f64) -> f64 {
    (0.5 * length).clamp(0.04, 0.25)
}

fn seg_len(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Where a patrol that set out from `home` towards the far end is after `t` seconds, when one
/// crossing of the path takes `travel` seconds: `(progress, heading, moving)`. It walks to the
/// far end, rests there [`PATROL_DWELL`] seconds (turning round halfway through), walks back,
/// rests again, and so on for ever.
fn patrol(home: f64, travel: f64, t: f64) -> (f64, f64, bool) {
    let t = if t.is_finite() { t } else { 0.0 };
    let cycle = 2.0 * (travel + PATROL_DWELL);
    let u = (t + home * travel).rem_euclid(cycle);
    let turned = |rested: f64| rested >= PATROL_DWELL * 0.5;
    if u < travel {
        (u / travel, 1.0, true)
    } else if u < travel + PATROL_DWELL {
        (1.0, if turned(u - travel) { -1.0 } else { 1.0 }, false)
    } else if u < 2.0 * travel + PATROL_DWELL {
        (1.0 - (u - travel - PATROL_DWELL) / travel, -1.0, true)
    } else {
        let rested = u - 2.0 * travel - PATROL_DWELL;
        (0.0, if turned(rested) { 1.0 } else { -1.0 }, false)
    }
}

impl PetConfig {
    /// The usable waypoints (see [`PetConfig::waypoints`]) and, for each stretch between two of
    /// them, whether it is a gap to leap across.
    fn usable(&self) -> (Vec<[f64; 2]>, Vec<bool>) {
        let kept: Vec<(usize, [f64; 2])> = self
            .path
            .iter()
            .enumerate()
            .filter(|(_, p)| p[0].is_finite() && p[1].is_finite())
            .map(|(i, p)| (i, [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)]))
            .collect();
        if kept.len() < 2 {
            return (DEFAULT_PATH.to_vec(), vec![false; DEFAULT_PATH.len() - 1]);
        }
        let gaps = kept
            .windows(2)
            .map(|w| self.gaps.iter().any(|&g| g >= w[0].0 && g < w[1].0))
            .collect();
        (kept.into_iter().map(|(_, p)| p).collect(), gaps)
    }

    /// The path's usable waypoints: the finite ones, kept inside the frame, or the default
    /// ledge `(0.12, 0.78) .. (0.88, 0.78)` when fewer than two are left.
    #[must_use]
    pub fn waypoints(&self) -> Vec<[f64; 2]> {
        self.usable().0
    }

    /// The gaps of [`PetConfig::waypoints`]: `i` when the stretch from waypoint `i` to `i + 1`
    /// is leapt across. The same as [`PetConfig::gaps`] unless the path has unusable points.
    #[must_use]
    pub fn waypoint_gaps(&self) -> Vec<usize> {
        self.usable()
            .1
            .iter()
            .enumerate()
            .filter_map(|(i, gap)| gap.then_some(i))
            .collect()
    }

    /// Moves waypoint `i` to `p`, the path taken as its usable waypoints and their gaps (so a
    /// drag on the canvas keeps the leaps where they were).
    pub fn move_waypoint(&mut self, i: usize, p: [f64; 2]) {
        let (mut pts, _) = self.usable();
        self.gaps = self.waypoint_gaps();
        if let Some(w) = pts.get_mut(i) {
            *w = p;
        }
        self.path = pts;
    }

    /// Puts a new waypoint at index `i` (the end when past it). A point put inside a gap ends
    /// the leap there: Mote lands on it and walks on.
    pub fn insert_waypoint(&mut self, i: usize, p: [f64; 2]) {
        let i = i.min(self.path.len());
        self.path.insert(i, p);
        for g in &mut self.gaps {
            if *g >= i {
                *g += 1;
            }
        }
    }

    /// Takes waypoint `i` out; a gap that started or ended there goes with it.
    pub fn remove_waypoint(&mut self, i: usize) {
        if i >= self.path.len() {
            return;
        }
        self.path.remove(i);
        self.gaps.retain(|&g| g + 1 != i && g != i);
        for g in &mut self.gaps {
            if *g > i {
                *g -= 1;
            }
        }
    }

    /// Empties the path and its joins together, so no leap of the old path comes back once new
    /// waypoints are added.
    pub fn clear_path(&mut self) {
        self.path.clear();
        self.gaps.clear();
    }

    /// Where on the path `progress` of the way along it by distance is.
    fn sample(&self, progress: f64) -> Sample {
        let pts = self.waypoints();
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let total: f64 = pts.windows(2).map(|w| seg_len(w[0], w[1])).sum();
        let mut left = t * total;
        let mut out = Sample {
            point: pts[0],
            tangent: [1.0, 0.0],
            stretch: 0,
            along: 0.0,
            length: 0.0,
        };
        for (k, w) in pts.windows(2).enumerate() {
            let len = seg_len(w[0], w[1]);
            if len <= f64::EPSILON {
                continue;
            }
            let f = (left / len).clamp(0.0, 1.0);
            out = Sample {
                point: [
                    w[0][0] + (w[1][0] - w[0][0]) * f,
                    w[0][1] + (w[1][1] - w[0][1]) * f,
                ],
                tangent: [(w[1][0] - w[0][0]) / len, (w[1][1] - w[0][1]) / len],
                stretch: k,
                along: f,
                length: len,
            };
            if left <= len {
                break;
            }
            left -= len;
        }
        out
    }

    /// Length of the path in normalised frame units.
    #[must_use]
    pub fn path_length(&self) -> f64 {
        self.waypoints()
            .windows(2)
            .map(|w| seg_len(w[0], w[1]))
            .sum()
    }

    /// The point `progress` (`0.0..=1.0`) of the way along the path **by distance**, so equal
    /// steps of `progress` are equal steps on the wall however the waypoints are spaced.
    #[must_use]
    pub fn point_at(&self, progress: f64) -> [f64; 2] {
        self.sample(progress).point
    }

    /// Unit direction of the path at `progress`, pointing from its first waypoint to its last.
    #[must_use]
    pub fn tangent_at(&self, progress: f64) -> [f64; 2] {
        self.sample(progress).tangent
    }

    /// Evaluates normalised `(x, y)` coordinates along `path` at `self.position` (`0.0..=1.0`)
    /// by arc length, falling back to a flat horizontal ledge `(0.12, 0.78) .. (0.88, 0.78)`
    /// when `path` is empty.
    #[must_use]
    pub fn point_along_path(&self) -> [f64; 2] {
        self.point_at(self.position)
    }

    /// Patrol speed along the path in frame widths per second: the set speed at the mood's
    /// pace, `0.0` when the pose is not Walk or no speed is set.
    #[must_use]
    pub fn patrol_speed(&self) -> f64 {
        if matches!(self.pose, PetPose::Walk | PetPose::Roam) && self.patrol.is_finite() {
            self.patrol.clamp(0.0, MAX_PATROL) * self.mood.pace()
        } else {
            0.0
        }
    }

    /// Where Mote stands and which way it looks at frame-clock time `t` seconds.
    ///
    /// In the Walk pose with a patrol speed it walks the path end to end by itself, setting out
    /// from `position` towards the path's last waypoint. Otherwise it stays at `position` and
    /// looks along the longer part of its path. Across a gap between two ledges it is in the
    /// air: `leap` says how high.
    #[must_use]
    pub fn placement(&self, t: f64) -> PetPlacement {
        let home = if self.position.is_finite() {
            self.position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let length = self.path_length();
        let speed = self.patrol_speed();
        let (progress, heading, moving) = if speed > 0.0 && length > f64::EPSILON {
            patrol(home, length / speed, t)
        } else {
            (home, if home > 0.5 { -1.0 } else { 1.0 }, false)
        };
        let at = self.sample(progress);
        let along = at.tangent[0] * heading;
        let facing = if along.abs() > 1e-6 {
            along.signum()
        } else {
            heading
        };
        let in_gap = self.usable().1.get(at.stretch).copied().unwrap_or(false);
        let leap = (in_gap && at.along > 1e-9 && at.along < 1.0 - 1e-9)
            .then(|| 4.0 * leap_height(at.length) * at.along * (1.0 - at.along));
        PetPlacement {
            progress,
            feet: at.point,
            facing,
            moving,
            leap,
        }
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["position"] => Some(ParamValue::Number(self.position)),
            ["scale"] => Some(ParamValue::Number(self.scale)),
            ["patrol"] => Some(ParamValue::Number(self.patrol)),
            ["pose"] => Some(ParamValue::Text(self.pose.label().to_ascii_lowercase())),
            ["mood"] => Some(ParamValue::Text(self.mood.label().to_ascii_lowercase())),
            ["character", name] => self.character.unwrap_or_default().param(name),
            _ => self.look_param(rest),
        }
    }

    /// Writes `/source/<id>/<param>`.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let num = || value.as_f64().filter(|v| v.is_finite());
        match rest {
            ["position"] => Some(num().map(|v| self.position = v.clamp(0.0, 1.0)).is_some()),
            ["scale"] => Some(num().map(|v| self.scale = v.clamp(0.06, 0.5)).is_some()),
            ["patrol"] => Some(
                num()
                    .map(|v| self.patrol = v.clamp(0.0, MAX_PATROL))
                    .is_some(),
            ),
            ["pose"] => match value {
                ParamValue::Text(t) => Some(PetPose::parse(t).map(|p| self.pose = p).is_some()),
                _ => Some(false),
            },
            ["mood"] => match value {
                ParamValue::Text(t) => Some(PetMood::parse(t).map(|m| self.mood = m).is_some()),
                _ => Some(false),
            },
            ["character", name] => {
                let mut ch = self.character.unwrap_or_default();
                let res = ch.apply(name, value)?;
                if res {
                    self.character = Some(ch);
                }
                Some(res)
            }
            _ => self.apply_look(rest, value),
        }
    }
}

/// A walking path along the top edge of a scanned ledge, in the pet picture's own `[0, 1]^2`.
///
/// `outline` is the ledge in normalised projector space: a quad (top-left, top-right,
/// bottom-right, bottom-left) is walked along its top side, any other outline along the top of
/// its bounding box. `to_source` takes a projector point to the point of the pet's picture the
/// surface shows there, or `None` where it shows nothing. The path runs left to right over the
/// longest stretch of the edge that falls inside the picture, with the waypoints a straight
/// run does not need left out. `None` when less than a twentieth of a picture width of the
/// ledge is inside it.
#[must_use]
pub fn path_along_ledge(
    outline: &[[f64; 2]],
    to_source: impl Fn([f64; 2]) -> Option<[f64; 2]>,
) -> Option<Vec<[f64; 2]>> {
    let (mut a, mut b) = match outline {
        [] | [_] => return None,
        [tl, tr, _, _] => (*tl, *tr),
        pts => {
            let min = |i: usize| pts.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min);
            let max_x = pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            ([min(0), min(1)], [max_x, min(1)])
        }
    };
    if a[0] > b[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let inside = |p: [f64; 2]| {
        let ok = |v: f64| v.is_finite() && (-1e-6..=1.0 + 1e-6).contains(&v);
        (ok(p[0]) && ok(p[1])).then(|| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
    };
    // The longest unbroken run of edge points the picture covers.
    let (mut best, mut run): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (Vec::new(), Vec::new());
    for i in 0..LEDGE_SAMPLES {
        let f = i as f64 / (LEDGE_SAMPLES - 1) as f64;
        let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        match to_source(p).and_then(inside) {
            Some(q) => run.push(q),
            None => run.clear(),
        }
        if run.len() > best.len() {
            best.clone_from(&run);
        }
    }
    // Leave out the waypoints a straight run does not need.
    let mut path: Vec<[f64; 2]> = Vec::new();
    for (i, p) in best.iter().enumerate() {
        let straight = match (path.last(), best.get(i + 1)) {
            (Some(prev), Some(next)) => {
                let cross =
                    (p[0] - prev[0]) * (next[1] - prev[1]) - (p[1] - prev[1]) * (next[0] - prev[0]);
                cross.abs() < 1e-6
            }
            _ => false,
        };
        if !straight {
            path.push(*p);
        }
    }
    let length: f64 = path.windows(2).map(|w| seg_len(w[0], w[1])).sum();
    (path.len() >= 2 && length >= MIN_LEDGE_RUN).then_some(path)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod character_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod look_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
