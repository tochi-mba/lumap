//! Built-in procedural room pet (**Mote**): pose, mood, normalised position along a room
//! feature path (ledge, doorframe, shelf), the patrol that walks it along that path by itself,
//! and parameter address support so Mote can walk, sit, sleep, or greet live without
//! pre-rendered video files.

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
}

impl PetPose {
    /// Every supported pose in UI order.
    pub const ALL: [Self; 6] = [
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
        if self.pose == PetPose::Walk && self.patrol.is_finite() {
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
            _ => None,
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
            _ => None,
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
mod tests {
    use super::*;

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn pet_path_interpolation_params_and_toml_round_trip() {
        let mut cfg = PetConfig {
            pose: PetPose::Walk,
            mood: PetMood::Playful,
            position: 0.25,
            scale: 0.22,
            color: [1.0, 0.8, 0.4, 1.0],
            path: vec![[0.1, 0.8], [0.5, 0.4], [0.9, 0.8]],
            patrol: 0.1,
            gaps: Vec::new(),
        };
        let mid = cfg.point_along_path();
        assert!((mid[0] - 0.3).abs() < 1e-9 && (mid[1] - 0.6).abs() < 1e-9);

        assert_eq!(
            cfg.apply(&["pose"], &ParamValue::Text("greet".into())),
            Some(true)
        );
        assert_eq!(cfg.pose, PetPose::Greet);
        assert_eq!(
            cfg.apply(&["position"], &ParamValue::Number(0.75)),
            Some(true)
        );
        assert_eq!(cfg.param(&["position"]), Some(ParamValue::Number(0.75)));

        let toml = toml::to_string(&cfg).unwrap();
        let back: PetConfig = toml::from_str(&toml).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn every_param_reads_writes_and_refuses_the_wrong_type() {
        let mut cfg = PetConfig::default();
        assert_eq!(cfg.apply(&["scale"], &ParamValue::Number(9.0)), Some(true));
        assert_eq!(cfg.param(&["scale"]), Some(ParamValue::Number(0.5)));
        assert_eq!(cfg.apply(&["patrol"], &ParamValue::Number(2.0)), Some(true));
        assert_eq!(cfg.param(&["patrol"]), Some(ParamValue::Number(MAX_PATROL)));
        assert_eq!(
            cfg.apply(&["patrol"], &ParamValue::Text("fast".into())),
            Some(false)
        );
        assert_eq!(
            cfg.apply(&["mood"], &ParamValue::Text("sleepy".into())),
            Some(true)
        );
        assert_eq!(
            cfg.param(&["mood"]),
            Some(ParamValue::Text("sleepy".into()))
        );
        assert_eq!(cfg.apply(&["mood"], &ParamValue::Number(1.0)), Some(false));
        assert_eq!(cfg.apply(&["pose"], &ParamValue::Bool(true)), Some(false));
        assert_eq!(
            cfg.apply(&["pose"], &ParamValue::Text("moonwalk".into())),
            Some(false)
        );
        assert_eq!(cfg.param(&["pose"]), Some(ParamValue::Text("idle".into())));
        assert_eq!(cfg.apply(&["nope"], &ParamValue::Number(1.0)), None);
        assert_eq!(cfg.param(&["nope"]), None);
        for p in PetPose::ALL {
            assert_eq!(PetPose::parse(p.label()), Some(p));
        }
        assert_eq!(PetPose::parse("jump"), Some(PetPose::Leap));
        assert_eq!(PetPose::parse("wave"), Some(PetPose::Greet));
        for m in PetMood::ALL {
            assert_eq!(PetMood::parse(m.label()), Some(m));
            assert!(m.pace() > 0.0);
        }
        assert_eq!(PetMood::parse("grumpy"), None);
    }

    #[test]
    fn a_file_without_a_patrol_speed_gets_the_default_one() {
        let cfg: PetConfig = toml::from_str("pose = \"walk\"\nposition = 0.2\n").unwrap();
        assert_eq!(cfg.pose, PetPose::Walk);
        assert_eq!(cfg.patrol, PetConfig::default().patrol);
        assert!(cfg.patrol_speed() > 0.0);
    }

    #[test]
    fn position_runs_along_the_path_by_distance_not_by_waypoint_count() {
        // A long first leg (0.6) and a short second one (0.2): halfway by distance is 0.4
        // along the first leg, not the corner between them.
        let cfg = PetConfig {
            path: vec![[0.1, 0.5], [0.7, 0.5], [0.7, 0.3]],
            ..PetConfig::default()
        };
        assert!((cfg.path_length() - 0.8).abs() < 1e-9);
        assert!(near(cfg.point_at(0.5), [0.5, 0.5]));
        assert!(near(cfg.point_at(0.75), [0.7, 0.5]));
        assert!(near(cfg.point_at(1.0), [0.7, 0.3]));
        assert!(near(cfg.point_at(0.0), [0.1, 0.5]));
        assert!(near(cfg.tangent_at(0.25), [1.0, 0.0]));
        assert!(near(cfg.tangent_at(0.9), [0.0, -1.0]));
        // Equal steps of progress are equal steps on the wall.
        let step = |a: f64, b: f64| seg_len(cfg.point_at(a), cfg.point_at(b));
        assert!((step(0.1, 0.2) - step(0.5, 0.6)).abs() < 1e-9);
    }

    #[test]
    fn a_broken_path_falls_back_and_a_doubled_waypoint_is_stepped_over() {
        let empty = PetConfig::default();
        assert!(near(empty.point_at(0.0), [0.12, 0.78]));
        assert!(near(empty.point_at(1.0), [0.88, 0.78]));
        let nan = PetConfig {
            path: vec![[f64::NAN, 0.2], [0.4, 0.4]],
            position: f64::NAN,
            ..PetConfig::default()
        };
        // One usable waypoint is no path: the default ledge, at its middle.
        assert!(near(nan.point_along_path(), [0.5, 0.78]));
        let doubled = PetConfig {
            path: vec![[0.2, 0.6], [0.2, 0.6], [0.6, 0.6], [1.4, 0.6]],
            ..PetConfig::default()
        };
        // The last waypoint is kept inside the frame (x 1.0), so the path is 0.8 long.
        assert!((doubled.path_length() - 0.8).abs() < 1e-9);
        assert!(near(doubled.point_at(0.5), [0.6, 0.6]));
        let dot = PetConfig {
            path: vec![[0.3, 0.3], [0.3, 0.3]],
            pose: PetPose::Walk,
            ..PetConfig::default()
        };
        assert!(near(dot.point_at(0.7), [0.3, 0.3]));
        assert!(near(dot.tangent_at(0.7), [1.0, 0.0]));
        // Nowhere to walk: it stays put.
        assert!(!dot.placement(3.0).moving);
    }

    #[test]
    fn mote_walks_the_ledges_and_leaps_the_gap_between_them() {
        // Two ledges: 0.1..0.4 low, then a gap up to 0.6..0.9 higher. Each stretch is 0.3 long
        // (the gap from (0.4, 0.8) to (0.6, 0.5) is sqrt(0.13), about 0.36).
        let at = |position: f64| {
            PetConfig {
                position,
                path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
                gaps: vec![1],
                ..PetConfig::default()
            }
            .placement(0.0)
        };
        let total = 0.3 + 0.13_f64.sqrt() + 0.3;
        // On the first ledge and on the second: walking, feet on the ledge.
        let first = at(0.15 / total);
        assert!(first.leap.is_none() && (first.feet[1] - 0.8).abs() < 1e-9);
        let second = at((total - 0.15) / total);
        assert!(second.leap.is_none() && (second.feet[1] - 0.5).abs() < 1e-9);
        // Take-off and landing are on the ledges.
        assert!(at(0.3 / total).leap.is_none());
        assert!(at((total - 0.3) / total).leap.is_none());
        // Halfway across the gap: in the air, as high as the arc goes.
        let mid = at((0.3 + 0.13_f64.sqrt() * 0.5) / total);
        let h = mid.leap.unwrap();
        assert!((h - 0.5 * 0.13_f64.sqrt()).abs() < 1e-6, "{h}");
        assert!((mid.feet[0] - 0.5).abs() < 1e-6 && (mid.feet[1] - 0.65).abs() < 1e-6);
        // A quarter of the way across it is lower than halfway.
        let early = at((0.3 + 0.13_f64.sqrt() * 0.25) / total).leap.unwrap();
        assert!(early > 0.0 && early < h);
        // Without the join the same path is walked all the way.
        let walked = PetConfig {
            position: 0.5,
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
            ..PetConfig::default()
        };
        assert!(walked.placement(0.0).leap.is_none());
        // A patrol carries it over the gap in the air too.
        let patrol = PetConfig {
            pose: PetPose::Walk,
            mood: PetMood::Calm,
            position: 0.0,
            patrol: 0.1,
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
            gaps: vec![1],
            ..PetConfig::default()
        };
        let travel = total / patrol.patrol_speed();
        let over = patrol.placement(travel * (0.3 + 0.13_f64.sqrt() * 0.5) / total);
        assert!(over.moving && over.leap.is_some_and(|h| h > 0.1));
    }

    #[test]
    fn waypoint_edits_keep_the_joins_on_the_right_stretches() {
        let mut cfg = PetConfig {
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
            gaps: vec![1],
            ..PetConfig::default()
        };
        // A point added on the first ledge pushes the join along with the ledge after it.
        cfg.insert_waypoint(1, [0.25, 0.8]);
        assert_eq!(cfg.gaps, vec![2]);
        assert_eq!(cfg.waypoint_gaps(), vec![2]);
        // Moving one keeps the joins.
        cfg.move_waypoint(3, [0.65, 0.45]);
        assert_eq!(cfg.path[3], [0.65, 0.45]);
        assert_eq!(cfg.gaps, vec![2]);
        // Taking out a point before the gap pulls the join back.
        cfg.remove_waypoint(0);
        assert_eq!(cfg.gaps, vec![1]);
        // Taking out the take-off point removes the leap; one past the end changes nothing.
        cfg.remove_waypoint(1);
        assert!(cfg.gaps.is_empty());
        cfg.remove_waypoint(9);
        assert_eq!(cfg.path.len(), 3);
        // Clearing the path takes its joins with it.
        let mut cleared = PetConfig {
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5]],
            gaps: vec![1],
            ..PetConfig::default()
        };
        cleared.clear_path();
        assert!(cleared.path.is_empty() && cleared.gaps.is_empty());
        // An unusable point in front shifts the waypoints, not the leap.
        let odd = PetConfig {
            path: vec![
                [f64::NAN, 0.1],
                [0.1, 0.8],
                [0.4, 0.8],
                [0.6, 0.5],
                [0.9, 0.5],
            ],
            gaps: vec![2],
            ..PetConfig::default()
        };
        assert_eq!(odd.waypoint_gaps(), vec![1]);
        let mut dragged = odd.clone();
        dragged.move_waypoint(0, [0.12, 0.8]);
        assert_eq!(dragged.path.len(), 4);
        assert_eq!(dragged.gaps, vec![1]);
        // The default ledge has no gaps, whatever stale joins are kept.
        let stale = PetConfig {
            gaps: vec![0],
            ..PetConfig::default()
        };
        assert!(stale.waypoint_gaps().is_empty() && stale.placement(0.0).leap.is_none());
    }

    #[test]
    fn walk_patrols_the_path_end_to_end_and_turns_round() {
        let cfg = PetConfig {
            pose: PetPose::Walk,
            mood: PetMood::Curious,
            position: 0.0,
            patrol: 0.1,
            path: vec![[0.1, 0.7], [0.9, 0.7]],
            ..PetConfig::default()
        };
        // 0.8 long at 0.1 a second: eight seconds a crossing.
        assert!((cfg.patrol_speed() - 0.1).abs() < 1e-12);
        let start = cfg.placement(0.0);
        assert!(start.moving && start.facing > 0.0);
        assert!(near(start.feet, [0.1, 0.7]));
        let mid = cfg.placement(4.0);
        assert!(mid.moving && (mid.progress - 0.5).abs() < 1e-9);
        assert!(near(mid.feet, [0.5, 0.7]));
        // Resting at the far end: still looking ahead, then turned round.
        let rest = cfg.placement(8.0 + PATROL_DWELL * 0.25);
        assert!(!rest.moving && rest.facing > 0.0 && near(rest.feet, [0.9, 0.7]));
        let turned = cfg.placement(8.0 + PATROL_DWELL * 0.75);
        assert!(!turned.moving && turned.facing < 0.0);
        // Walking back.
        let back = cfg.placement(8.0 + PATROL_DWELL + 2.0);
        assert!(back.moving && back.facing < 0.0);
        assert!((back.progress - 0.75).abs() < 1e-9);
        // Resting at the near end, then turned to set out again.
        let home = cfg.placement(16.0 + PATROL_DWELL * 1.25);
        assert!(!home.moving && home.facing < 0.0 && near(home.feet, [0.1, 0.7]));
        let again = cfg.placement(16.0 + PATROL_DWELL * 1.75);
        assert!(!again.moving && again.facing > 0.0);
        // The round repeats, and a clock that is not a number is the start.
        let cycle = 2.0 * (8.0 + PATROL_DWELL);
        assert!((cfg.placement(4.0 + cycle).progress - 0.5).abs() < 1e-9);
        assert_eq!(cfg.placement(f64::NAN), start);
        // It sets out from where `position` puts it.
        let from_half = PetConfig {
            position: 0.5,
            ..cfg.clone()
        };
        assert!((from_half.placement(0.0).progress - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_pet_that_stays_put_looks_along_the_longer_part_of_its_path() {
        let left = PetConfig {
            position: 0.2,
            ..PetConfig::default()
        };
        let p = left.placement(12.0);
        assert!(!p.moving && p.facing > 0.0 && (p.progress - 0.2).abs() < 1e-12);
        let right = PetConfig {
            position: 0.8,
            ..PetConfig::default()
        };
        assert!(right.placement(12.0).facing < 0.0);
        // No patrol speed: the Walk pose walks on the spot.
        let spot = PetConfig {
            pose: PetPose::Walk,
            patrol: 0.0,
            position: 0.3,
            ..PetConfig::default()
        };
        assert_eq!(spot.patrol_speed(), 0.0);
        assert_eq!(spot.placement(5.0), spot.placement(50.0));
        let unset = PetConfig {
            pose: PetPose::Walk,
            patrol: f64::NAN,
            ..PetConfig::default()
        };
        assert_eq!(unset.patrol_speed(), 0.0);
        // On a path that climbs straight up, it looks the way it is heading.
        let up = PetConfig {
            pose: PetPose::Walk,
            position: 0.0,
            path: vec![[0.5, 0.9], [0.5, 0.1]],
            ..PetConfig::default()
        };
        assert!(up.placement(0.1).facing > 0.0);
    }

    #[test]
    fn a_scanned_ledge_becomes_a_left_to_right_path_in_the_picture() {
        // The surface shows the picture over x 0.2..0.8, y 0.1..0.9 of the projector.
        let to_source = |p: [f64; 2]| Some([(p[0] - 0.2) / 0.6, (p[1] - 0.1) / 0.8]);
        // Given right to left: the path still runs left to right.
        let ledge = [[0.65, 0.5], [0.35, 0.5], [0.35, 0.55], [0.65, 0.55]];
        let path = path_along_ledge(&ledge, to_source).unwrap();
        assert_eq!(path.len(), 2, "a straight ledge needs two waypoints");
        assert!(near(path[0], [0.25, 0.5]) && near(path[1], [0.75, 0.5]));

        // A ledge that runs off the picture is cut to the part inside it.
        let wide = [[0.0, 0.5], [1.0, 0.5], [1.0, 0.55], [0.0, 0.55]];
        let cut = path_along_ledge(&wide, to_source).unwrap();
        assert!(cut[0][0] >= 0.0 && cut[cut.len() - 1][0] <= 1.0);
        assert!(cut[cut.len() - 1][0] - cut[0][0] > 0.8);

        // A bent surface keeps the waypoints the bend needs.
        let bent = |p: [f64; 2]| Some([p[0], 0.3 + (p[0] - 0.5).powi(2)]);
        let curve = path_along_ledge(&wide, bent).unwrap();
        assert!(curve.len() > 2);

        // An outline that is not a quad is walked along the top of its bounding box.
        let blob = [[0.3, 0.6], [0.5, 0.4], [0.7, 0.6]];
        let top = path_along_ledge(&blob, to_source).unwrap();
        assert!(near(top[0], [(0.3 - 0.2) / 0.6, 0.375]));
        assert!(near(top[1], [(0.7 - 0.2) / 0.6, 0.375]));

        // Not under the surface, too short, or no outline at all: nothing to walk.
        assert_eq!(path_along_ledge(&ledge, |_| None), None);
        let off = [[0.0, 0.5], [0.15, 0.5], [0.15, 0.55], [0.0, 0.55]];
        assert_eq!(path_along_ledge(&off, to_source), None);
        let stub = [[0.4, 0.5], [0.41, 0.5], [0.41, 0.55], [0.4, 0.55]];
        assert_eq!(path_along_ledge(&stub, to_source), None);
        assert_eq!(path_along_ledge(&[[0.5, 0.5]], to_source), None);
        assert_eq!(path_along_ledge(&[], to_source), None);
    }
}
