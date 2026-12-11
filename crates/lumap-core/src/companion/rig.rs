//! Animated avatar rigging (`SpriteSheet` & `Layered`) for the AI Companion.
//!
//! Lets creators supply multi-frame sprite sheets (rows for moods, columns for idle/blink/talk)
//! or separated `base` / `eyes` / `mouth` layers so uploaded avatars blink, lip-sync, and head-bob
//! smoothly alongside static PNG/JPEG portraits.

use super::CompanionMood;
use serde::{Deserialize, Serialize};

/// Multi-frame sprite-sheet avatar rig.
///
/// Default layout uses 4 columns (`0 = idle`, `1 = blink`, `2 = talk-mid`, `3 = talk-open`) and
/// 7 rows in [`CompanionMood::ALL`] order (`Neutral`, `Happy`, `Thinking`, `Listening`,
/// `Speaking`, `Alert`, `Sleepy`). Custom row mappings can be provided in `mood_rows`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteSheetRig {
    /// Image path on disk.
    pub path: String,
    /// Number of columns across the sheet (`>= 1`).
    pub cols: u32,
    /// Number of rows down the sheet (`>= 1`).
    pub rows: u32,
    /// Optional explicit mood -> row mapping; falls back to [`CompanionMood::ALL`] index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mood_rows: Vec<(CompanionMood, u32)>,
    /// Seconds between automatic eye blinks (`<= 0` disables).
    pub blink_interval: f32,
    /// Lip-sync animation frames per second while speaking.
    pub talk_fps: f32,
    /// Subtle vertical head-bob amplitude in normalised head-radius units (`0.0..=0.15`).
    pub head_bob: f32,
}

impl Default for SpriteSheetRig {
    fn default() -> Self {
        Self {
            path: String::new(),
            cols: 4,
            rows: 7,
            mood_rows: Vec::new(),
            blink_interval: 3.8,
            talk_fps: 8.0,
            head_bob: 0.03,
        }
    }
}

impl SpriteSheetRig {
    /// True when the avatar should blink at monotonic session time `t` seconds.
    #[must_use]
    pub fn blink_active(&self, t: f64) -> bool {
        blink_phase(self.blink_interval, t)
    }

    /// Picks the `(col, row)` sprite cell for `(mood, speaking, t)`.
    #[must_use]
    pub fn frame_cell(&self, mood: CompanionMood, speaking: bool, t: f64) -> (u32, u32) {
        let cols = self.cols.max(1);
        let rows = self.rows.max(1);
        let default_row = CompanionMood::ALL
            .iter()
            .position(|&m| m == mood)
            .unwrap_or(0) as u32;
        let row = self
            .mood_rows
            .iter()
            .find(|(m, _)| *m == mood)
            .map_or(default_row, |(_, r)| *r)
            .min(rows - 1);

        let col = if speaking {
            let phase = (t.max(0.0) * f64::from(self.talk_fps.max(1.0))).floor() as u64;
            match phase % 3 {
                0 => 2,
                1 => 3,
                _ => 0,
            }
        } else {
            u32::from(self.blink_active(t) && cols > 1)
        }
        .min(cols - 1);
        (col, row)
    }

    /// Normalised vertical head-bob offset (fraction of portrait radius).
    #[must_use]
    pub fn bob_offset(&self, speaking: bool, t: f64) -> f32 {
        bob_offset(self.head_bob, speaking, t)
    }
}

/// Separate transparent PNG layer rig for head base, eyes open/closed, and mouth closed/open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayeredRig {
    /// Base head / body image path.
    pub base_path: String,
    /// Open-eyes overlay image path.
    pub eyes_open_path: String,
    /// Closed-eyes (blink) overlay image path.
    pub eyes_closed_path: String,
    /// Resting mouth overlay image path.
    pub mouth_closed_path: String,
    /// Speaking open-mouth overlay image path.
    pub mouth_open_path: String,
    /// Seconds between automatic eye blinks (`<= 0` disables).
    pub blink_interval: f32,
    /// Lip-sync animation frames per second while speaking.
    pub talk_fps: f32,
    /// Subtle vertical head-bob amplitude (`0.0..=0.15`).
    pub head_bob: f32,
}

impl Default for LayeredRig {
    fn default() -> Self {
        Self {
            base_path: String::new(),
            eyes_open_path: String::new(),
            eyes_closed_path: String::new(),
            mouth_closed_path: String::new(),
            mouth_open_path: String::new(),
            blink_interval: 3.8,
            talk_fps: 8.0,
            head_bob: 0.03,
        }
    }
}

impl LayeredRig {
    /// True during a short eye blink at session time `t`.
    #[must_use]
    pub fn blink_active(&self, t: f64) -> bool {
        blink_phase(self.blink_interval, t)
    }

    /// True while speaking mouth should use the open-mouth layer at session time `t`.
    #[must_use]
    pub fn mouth_open(&self, speaking: bool, t: f64) -> bool {
        if !speaking {
            return false;
        }
        let step = (t.max(0.0) * f64::from(self.talk_fps.max(1.0))).floor() as u64;
        step.is_multiple_of(2)
    }

    /// Normalised vertical head-bob offset (fraction of portrait radius).
    #[must_use]
    pub fn bob_offset(&self, speaking: bool, t: f64) -> f32 {
        bob_offset(self.head_bob, speaking, t)
    }
}

/// Optional rigged animation setup replacing static portrait rendering for the AI Companion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AvatarRig {
    /// Grid sprite-sheet rig (`cols` x `rows`).
    SpriteSheet(SpriteSheetRig),
    /// Layer-composited rig (`base` + `eyes` + `mouth`).
    Layered(LayeredRig),
}

fn blink_phase(interval_s: f32, t: f64) -> bool {
    if !interval_s.is_finite() || interval_s <= 0.25 {
        return false;
    }
    let period = f64::from(interval_s);
    let phase = t.rem_euclid(period);
    // Natural ~150 ms blink near the end of each period (or `[interval - 0.15, interval)`).
    phase >= period - 0.15
}

fn bob_offset(amp: f32, speaking: bool, t: f64) -> f32 {
    if !amp.is_finite() || amp <= 0.0 {
        return 0.0;
    }
    let amp = amp.clamp(0.0, 0.15);
    let freq = if speaking { 4.2 } else { 1.6 };
    (t * freq).sin() as f32 * amp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_sheet_cell_tracks_mood_blink_and_speaking() {
        let rig = SpriteSheetRig {
            path: "sheet.png".into(),
            cols: 4,
            rows: 7,
            blink_interval: 4.0,
            talk_fps: 8.0,
            ..Default::default()
        };
        assert_eq!(rig.frame_cell(CompanionMood::Neutral, false, 1.0), (0, 0));
        assert_eq!(rig.frame_cell(CompanionMood::Neutral, false, 3.92), (1, 0));
        assert_eq!(rig.frame_cell(CompanionMood::Happy, false, 1.0), (0, 1));
        assert_ne!(rig.frame_cell(CompanionMood::Alert, true, 0.0), (0, 5));
    }

    #[test]
    fn layered_rig_toggles_blink_and_mouth_open() {
        let rig = LayeredRig {
            blink_interval: 3.0,
            talk_fps: 6.0,
            ..Default::default()
        };
        assert!(!rig.blink_active(1.0));
        assert!(rig.blink_active(2.90));
        assert!(!rig.mouth_open(false, 0.0));
        assert!(rig.mouth_open(true, 0.0));
        assert!(!rig.mouth_open(true, 0.2));
    }
}
