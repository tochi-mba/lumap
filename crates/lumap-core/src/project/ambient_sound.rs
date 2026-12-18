//! Ambient sound: what the room sounds like between shows, heard from where it is seen.
//!
//! A piece of the ambient scene may carry a sound. It is heard from where its surface is on the
//! wall (more in the left speaker for a piece on the left) and as near or as far as it is: a
//! bird on the near wall is loud and bright, one far down the hallway is quiet and muffled.
//! A sound can follow a track (where a character is at each moment of the film's loop), so a
//! pet's footsteps cross the room with it, fade as it walks off down the hallway and go dull
//! while it is hidden behind a door. Pure: the app bakes each sound once and plays it.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A sound a piece makes while the ambient scene is up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PieceSound {
    /// The sound file, relative to the show file.
    pub path: PathBuf,
    /// Its loudness, 0 to 1, before distance.
    #[serde(default = "one")]
    pub level: f64,
    /// How far away it is, 0 (on the near wall) to 1 (far down the hallway). Ignored along a
    /// track, whose scale says it.
    #[serde(default)]
    pub depth: f64,
    /// Where it is heard from, in the output's 0 to 1 coordinates; the middle of the piece's
    /// surface when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// A track to follow (a JSON list of `{t, x, y, scale, visible}` in the output's pixels,
    /// relative to the show file), so the sound moves with what is seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<PathBuf>,
    /// The length of the loop it repeats over, in seconds: the film's length, so sound and
    /// picture stay together. The track's or the file's own length when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_seconds: Option<f64>,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

impl PieceSound {
    /// A sound from `path` on the near wall, at full level.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            level: 1.0,
            depth: 0.0,
            at: None,
            track: None,
            loop_seconds: None,
        }
    }
}

/// How a sound at one place is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hearing {
    /// Loudness, 0 to 1.
    pub gain: f64,
    /// Left (-1) to right (1).
    pub pan: f64,
    /// The highest pitch that still comes through: far and hidden things lose their brightness.
    pub lowpass_hz: f64,
}

/// The brightness of a sound on the near wall.
pub const NEAREST_HZ: f64 = 18_000.0;
/// The brightness of a sound as far away as the scene goes.
pub const FARTHEST_HZ: f64 = 1_500.0;
/// The loudness of a sound as far away as the scene goes.
pub const FARTHEST_GAIN: f64 = 0.3;
/// How far left and right the speakers place a sound at the wall's edges (1 is hard left).
pub const WIDTH: f64 = 0.8;
/// A hidden thing (behind a door, inside its home) is this much quieter,
pub const HIDDEN_GAIN: f64 = 0.45;
/// and no brighter than this.
pub const HIDDEN_HZ: f64 = 900.0;
/// The scale a character is drawn at when it is as far away as the scene goes (the hallway).
pub const FAR_SCALE: f64 = 0.42;

/// How a sound at `x` across the wall (0 left, 1 right) and `depth` away (0 near, 1 far) is
/// heard; `hidden` when it is behind something.
#[must_use]
pub fn hearing(x: f64, depth: f64, hidden: bool) -> Hearing {
    let x = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let (_, gain, lowpass_hz) = crate::room_sound::place_on_wall(x, depth, hidden);
    Hearing {
        gain,
        pan: (x * 2.0 - 1.0) * WIDTH,
        lowpass_hz,
    }
}

/// Room spatial [`crate::room_sound::Place`], distance `gain`, and `lowpass_hz` for a sound at
/// normalised wall `x` (`0..=1`), `depth` (`0..=1`), and cover state `hidden`.
#[must_use]
pub fn place_of(x: f64, depth: f64, hidden: bool) -> (crate::room_sound::Place, f64, f64) {
    crate::room_sound::place_on_wall(x, depth, hidden)
}

/// Spatial hearing adjusted by room presence state (`presence_level` in `0..=1`) and a
/// nearby person's normalized room position `person_xy` (`0..=1`).
#[must_use]
pub fn hearing_with_presence(
    base: Hearing,
    piece_xy: [f64; 2],
    person_xy: Option<[f64; 2]>,
    presence_level: f64,
) -> Hearing {
    let level = if presence_level.is_finite() {
        presence_level.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut gain = base.gain * level;
    let mut lowpass_hz = base.lowpass_hz;
    if let Some([px, py]) = person_xy {
        if px.is_finite() && py.is_finite() && level > 0.01 {
            let d = (px - piece_xy[0]).hypot(py - piece_xy[1]);
            let near = (1.0 - d / 0.45).clamp(0.0, 1.0);
            gain = (gain * (1.0 + 0.25 * near)).clamp(0.0, 1.0);
            lowpass_hz += (NEAREST_HZ - lowpass_hz).max(0.0) * 0.35 * near;
        }
    }
    Hearing {
        gain,
        pan: base.pan,
        lowpass_hz,
    }
}

/// How far away a character drawn at `scale` is: full size is on the near wall, [`FAR_SCALE`]
/// is as far as the scene goes.
#[must_use]
pub fn depth_of(scale: f64) -> f64 {
    if scale.is_finite() {
        ((1.0 - scale) / (1.0 - FAR_SCALE)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// One moment of a track: the shape of the `track.json` files the ambient films are made with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackPoint {
    /// Seconds into the loop.
    pub t: f64,
    /// Across, in the output's pixels.
    pub x: f64,
    /// Down, in the output's pixels.
    pub y: f64,
    /// How big it is drawn: smaller is farther away.
    #[serde(default = "one")]
    pub scale: f64,
    /// Seen at all; unseen is hidden behind something.
    #[serde(default = "yes")]
    pub visible: bool,
}

/// Evaluates a sorted slice of track points at timestamp `t` (seconds) on a wall `width`
/// pixels wide, returning `(x_norm, depth, hidden)`.
fn sample_sorted_track(points: &[&TrackPoint], width: f64, t: f64) -> (f64, f64, bool) {
    let Some(first) = points.first() else {
        return (0.5, 0.0, false);
    };
    let after = points.iter().position(|p| p.t > t);
    let (a, b) = match after {
        None => (points[points.len() - 1], points[points.len() - 1]),
        Some(0) => (*first, *first),
        Some(i) => (points[i - 1], points[i]),
    };
    let f = if b.t > a.t {
        ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let x = a.x + (b.x - a.x) * f;
    let scale = a.scale + (b.scale - a.scale) * f;
    (x / width, depth_of(scale), !a.visible)
}

/// Evaluates `track` live at timestamp `t` (seconds) for a wall `width` pixels across,
/// returning `(x_norm, depth, hidden)`.
#[must_use]
pub fn track_sample(track: &[TrackPoint], width: f64, t: f64) -> (f64, f64, bool) {
    let mut points: Vec<&TrackPoint> = track.iter().filter(|p| p.t.is_finite()).collect();
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    let width = if width > 0.0 { width } else { 1.0 };
    sample_sorted_track(&points, width, t)
}

/// Live spatial `(Place, gain, lowpass_hz)` along `track` at timestamp `t` (seconds) for a
/// wall `width` pixels across.
#[must_use]
pub fn place_along(
    track: &[TrackPoint],
    width: f64,
    t: f64,
) -> (crate::room_sound::Place, f64, f64) {
    let (x, depth, hidden) = track_sample(track, width, t);
    crate::room_sound::place_on_wall(x, depth, hidden)
}

/// The hearing along `track` every `step` seconds from 0 to `length`, for a wall `width` pixels
/// across. Between two points the place and size are eased in a straight line; a hidden stretch
/// stays hidden until the point that shows it again. An empty track is heard from the middle of
/// the near wall.
#[must_use]
pub fn along(track: &[TrackPoint], width: f64, step: f64, length: f64) -> Vec<(f64, Hearing)> {
    let mut points: Vec<&TrackPoint> = track.iter().filter(|p| p.t.is_finite()).collect();
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    let width = if width > 0.0 { width } else { 1.0 };
    let step = if step > 0.0 { step } else { 0.1 };
    let n = (length.max(0.0) / step).floor() as usize;
    (0..=n)
        .map(|i| {
            let t = i as f64 * step;
            let (x, depth, hidden) = sample_sorted_track(&points, width, t);
            (t, hearing(x, depth, hidden))
        })
        .collect()
}

/// The moments of [`along`] as ffmpeg `asendcmd` commands for a chain that has a `volume`, a
/// `stereotools` and a `lowpass` filter: what each is told, and when.
#[must_use]
pub fn commands(moments: &[(f64, Hearing)]) -> String {
    use std::fmt::Write as _;
    moments.iter().fold(String::new(), |mut out, (t, h)| {
        let _ = writeln!(
            out,
            "{t:.3} volume volume {:.4}, stereotools balance_out {:.4}, lowpass f {:.0};",
            h.gain, h.pan, h.lowpass_hz
        );
        out
    })
}

/// A continuity or loop break detected in a character's `track.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct TravelBreak {
    /// Timestamp (seconds into the loop) where the jump or mismatch occurs.
    pub t: f64,
    /// Machine category (`"duplicate_time"`, `"teleport"`, `"hidden_teleport"`, `"loop_jump"`).
    pub kind: &'static str,
    /// Human-readable description of what jumped and why.
    pub message: String,
}

/// Checks a character `track.json` for spatial teleports, simultaneous positions, impossible
/// hidden-passage crossings, or loop-wrap jumps across an output canvas of `(width, height)`.
#[must_use]
pub fn check_track_travel(track: &[TrackPoint], width: f64, height: f64) -> Vec<TravelBreak> {
    let mut points: Vec<&TrackPoint> = track
        .iter()
        .filter(|p| p.t.is_finite() && p.x.is_finite() && p.y.is_finite())
        .collect();
    if points.len() < 2 {
        return Vec::new();
    }
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    let diag = width.max(1.0).hypot(height.max(1.0));
    let mut breaks = Vec::new();
    let mut exit: Option<(f64, f64, f64)> = None;

    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dt = b.t - a.t;
        let dist = (b.x - a.x).hypot(b.y - a.y);
        if a.visible && b.visible {
            if dt.abs() <= 1e-4 {
                if dist > diag * 0.02 {
                    breaks.push(TravelBreak {
                        t: b.t,
                        kind: "duplicate_time",
                        message: format!(
                            "two positions {:.0} px apart at the same timestamp ({:.2}s)",
                            dist, b.t
                        ),
                    });
                }
            } else if dist / (diag * dt) > 1.8 || (dt <= 0.12 && dist > diag * 0.25) {
                breaks.push(TravelBreak {
                    t: b.t,
                    kind: "teleport",
                    message: format!(
                        "jumped {:.0} px in {:.2}s between t={:.2}s and t={:.2}s",
                        dist, dt, a.t, b.t
                    ),
                });
            }
        }
        if a.visible && !b.visible {
            exit = Some((a.t, a.x, a.y));
        } else if !a.visible && b.visible {
            if let Some((ex_t, ex_x, ex_y)) = exit.take() {
                let h_dt = b.t - ex_t;
                let h_dist = (b.x - ex_x).hypot(b.y - ex_y);
                if (h_dt <= 0.05 && h_dist > diag * 0.05)
                    || (h_dt > 0.05 && h_dist / (diag * h_dt) > 0.85)
                {
                    breaks.push(TravelBreak {
                        t: b.t,
                        kind: "hidden_teleport",
                        message: format!(
                            "crossed {:.0} px behind cover in only {:.2}s (t={:.2}s..{:.2}s)",
                            h_dist, h_dt, ex_t, b.t
                        ),
                    });
                }
            }
        }
    }

    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        if first.visible && last.visible {
            let wrap_dist = (first.x - last.x).hypot(first.y - last.y);
            if wrap_dist > diag * 0.22 {
                breaks.push(TravelBreak {
                    t: last.t,
                    kind: "loop_jump",
                    message: format!(
                        "end frame ({:.0},{:.0}) does not return near loop start ({:.0},{:.0}) ({:.0} px apart)",
                        last.x, last.y, first.x, first.y, wrap_dist
                    ),
                });
            }
        }
    }
    breaks
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn point(t: f64, x: f64, scale: f64, visible: bool) -> TrackPoint {
        TrackPoint {
            t,
            x,
            y: 500.0,
            scale,
            visible,
        }
    }

    #[test]
    fn near_is_loud_and_bright_far_is_quiet_and_dull() {
        let near = hearing(0.5, 0.0, false);
        let far = hearing(0.5, 1.0, false);
        assert_eq!(near.gain, 1.0);
        assert!((far.gain - FARTHEST_GAIN).abs() < 1e-9);
        assert!((near.lowpass_hz - NEAREST_HZ).abs() < 1e-6);
        assert!((far.lowpass_hz - FARTHEST_HZ).abs() < 1e-6);
        assert_eq!(near.pan, 0.0);
    }

    #[test]
    fn left_and_right_follow_the_wall() {
        assert!((hearing(0.0, 0.0, false).pan + WIDTH).abs() < 1e-9);
        assert!((hearing(1.0, 0.0, false).pan - WIDTH).abs() < 1e-9);
        assert_eq!(hearing(f64::NAN, f64::NAN, false), hearing(0.5, 0.0, false));
        assert_eq!(hearing(7.0, -3.0, false), hearing(1.0, 0.0, false));
    }

    #[test]
    fn nearby_person_lifts_gain_and_brightness_and_empty_room_quiets() {
        let base = hearing(0.5, 0.6, false);
        let near = hearing_with_presence(base, [0.5, 0.5], Some([0.52, 0.52]), 1.0);
        assert!(near.gain > base.gain && near.lowpass_hz > base.lowpass_hz);
        let far = hearing_with_presence(base, [0.1, 0.1], Some([0.95, 0.95]), 1.0);
        assert!((far.gain - base.gain).abs() < 1e-9);
        let quiet = hearing_with_presence(base, [0.5, 0.5], Some([0.5, 0.5]), 0.0);
        assert_eq!(quiet.gain, 0.0);
    }

    #[test]
    fn a_hidden_thing_is_quieter_and_muffled() {
        let seen = hearing(0.3, 0.2, false);
        let hidden = hearing(0.3, 0.2, true);
        assert!((hidden.gain - seen.gain * HIDDEN_GAIN).abs() < 1e-9);
        assert!(hidden.lowpass_hz <= HIDDEN_HZ);
        assert_eq!(hidden.pan, seen.pan);
    }

    #[test]
    fn drawn_smaller_is_farther() {
        assert_eq!(depth_of(1.0), 0.0);
        assert!((depth_of(FAR_SCALE) - 1.0).abs() < 1e-9);
        assert_eq!(depth_of(0.1), 1.0);
        assert_eq!(depth_of(1.5), 0.0);
        assert_eq!(depth_of(f64::NAN), 0.0);
    }

    #[test]
    fn a_track_is_heard_moving_and_going_far_and_hidden() {
        let track = [
            point(2.0, 1500.0, FAR_SCALE, true),
            point(0.0, 0.0, 1.0, true),
            point(3.0, 1500.0, FAR_SCALE, false),
        ];
        let heard = along(&track, 1920.0, 0.5, 4.0);
        assert_eq!(heard.len(), 9);
        assert_eq!(heard[0].1, hearing(0.0, 0.0, false));
        // Half way: half way across and half way out.
        let mid = heard[2].1;
        assert_eq!(
            mid,
            hearing(
                750.0 / 1920.0,
                depth_of(f64::midpoint(1.0, FAR_SCALE)),
                false
            )
        );
        // From 3 s it is hidden, far away.
        assert_eq!(heard[6].1, hearing(1500.0 / 1920.0, 1.0, true));
        assert_eq!(heard[8].1, heard[6].1);
        assert!(heard[6].1.gain < heard[4].1.gain);
    }

    #[test]
    fn an_empty_or_odd_track_is_heard_from_the_middle() {
        let heard = along(&[], 0.0, 0.0, 0.25);
        assert_eq!(heard.len(), 3);
        assert!(heard.iter().all(|(_, h)| *h == hearing(0.5, 0.0, false)));
        let before = along(&[point(1.0, 1920.0, 1.0, true)], 1920.0, 1.0, 1.0);
        assert_eq!(before[0].1, hearing(1.0, 0.0, false));
    }

    #[test]
    fn the_commands_tell_each_filter_in_time() {
        let cmds = commands(&[
            (0.0, hearing(0.0, 0.0, false)),
            (0.5, hearing(1.0, 1.0, true)),
        ]);
        let lines: Vec<&str> = cmds.lines().collect();
        assert_eq!(
            lines[0],
            "0.000 volume volume 1.0000, stereotools balance_out -0.8000, lowpass f 18000;"
        );
        assert!(lines[1].starts_with("0.500 volume volume 0.1350, stereotools balance_out 0.8000"));
        assert!(lines[1].ends_with("lowpass f 900;"));
    }

    #[test]
    fn a_sound_round_trips_with_its_defaults() {
        assert_eq!(
            toml::from_str::<PieceSound>("path = \"birds.ogg\"").ok(),
            Some(PieceSound::new("birds.ogg"))
        );
        let full = PieceSound {
            depth: 0.6,
            at: Some([0.2, 0.4]),
            track: Some("track.json".into()),
            loop_seconds: Some(48.0),
            ..PieceSound::new("steps.wav")
        };
        let text = toml::to_string(&full).unwrap_or_default();
        assert_eq!(toml::from_str::<PieceSound>(&text).ok(), Some(full));
    }

    #[test]
    fn travel_check_accepts_smooth_walk_and_catches_teleports_and_loop_jumps() {
        let smooth = vec![
            point(0.0, 200.0, 1.0, true),
            point(1.0, 500.0, 0.9, true),
            point(1.5, 650.0, 0.8, false),
            point(3.5, 1100.0, 0.85, true),
            point(5.0, 240.0, 1.0, true),
        ];
        assert!(
            check_track_travel(&smooth, 1920.0, 1080.0).is_empty(),
            "{:?}",
            check_track_travel(&smooth, 1920.0, 1080.0)
        );

        let broken = vec![
            point(0.0, 100.0, 1.0, true),
            point(0.0, 800.0, 1.0, true),
            point(0.1, 1800.0, 1.0, true),
            point(0.5, 1800.0, 0.8, false),
            point(0.7, 100.0, 0.9, true),
            point(2.0, 1500.0, 1.0, true),
        ];
        let breaks = check_track_travel(&broken, 1920.0, 1080.0);
        let kinds: Vec<&str> = breaks.iter().map(|b| b.kind).collect();
        assert!(kinds.contains(&"duplicate_time"), "{breaks:?}");
        assert!(kinds.contains(&"teleport"), "{breaks:?}");
        assert!(kinds.contains(&"hidden_teleport"), "{breaks:?}");
        assert!(kinds.contains(&"loop_jump"), "{breaks:?}");
    }

    #[test]
    fn place_along_tracks_motion_and_hidden_cover_matching_hearing() {
        let track = [
            point(0.0, 0.0, 1.0, true),
            point(2.0, 1920.0, FAR_SCALE, false),
        ];
        let (p0, g0, hz0) = place_along(&track, 1920.0, 0.0);
        let h0 = hearing(0.0, 0.0, false);
        assert!(p0.round < 0.0);
        assert!((g0 - h0.gain).abs() < 1e-9);
        assert!((hz0 - h0.lowpass_hz).abs() < 1e-6);

        let (p2, g2, hz2) = place_along(&track, 1920.0, 2.0);
        let h2 = hearing(1.0, 1.0, true);
        assert!(p2.round > 0.0);
        assert!((g2 - h2.gain).abs() < 1e-9);
        assert!((hz2 - h2.lowpass_hz).abs() < 1e-6);
    }
}
