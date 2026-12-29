//! Pure tile-tree vector canvas for the *Endless canvas* Wall app (`app-endless-canvas`).
//!
//! Stores every stroke in its own integer tile ([`TileKey`]) with tile-local `f64` coordinates so
//! drawings remain razor-sharp across depths separated by `2^40` or more (never a single global
//! `f32`). No camera, no I/O, no GPU dependencies.
//!
//! Safety & UX rules encoded directly:
//! - Stroke RGB channels are capped at [`MAX_STROKE_CHANNEL`] (never full white).
//! - Zoom speed never exceeds [`MAX_ZOOM_DEPTH_PER_SEC`] (at most doubling in 0.5 s).
//! - Two-hand zooming requires [`TWO_HAND_ZOOM_HOLD_SECS`] (0.3 s) of continuous presence so a
//!   single misread frame never zooms the wall.
//! - Drawing is ignored while Blackout is active.
//! - Undo removes one stroke or restores a cleared canvas as a single undo step.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Tile title shown in Library -> Wall apps and `Ctrl+K`.
pub const TILE_TITLE: &str = "Endless canvas";

/// Brief wall hint shown for 5 seconds when first opening the app.
pub const WALL_HINT: &str = "One hand draws. Two hands zoom. Open hand moves.";

/// Hint duration on first open (seconds).
pub const WALL_HINT_SECS: f64 = 5.0;

/// Status line shown when no camera is attached.
pub const NO_CAMERA_LINE: &str = "No camera: draw with the mouse or your phone";

/// Confirmation prompt before clearing the entire drawing.
pub const CLEAR_CONFIRM_PROMPT: &str = "Rub out the whole drawing?";

/// Positive clear confirmation button label.
pub const CLEAR_CONFIRM_YES: &str = "Rub it out";

/// Negative clear confirmation button label.
pub const CLEAR_CONFIRM_NO: &str = "Keep it";

/// Lowest zoom depth supported (tile scale `2^depth`).
pub const MIN_DEPTH: i32 = -8;

/// Highest zoom depth supported (`2^60` fits cleanly inside signed `i64` tile indices).
pub const MAX_DEPTH: i32 = 60;

/// Maximum zoom speed in depth octaves per second (doubling in half a second).
pub const MAX_ZOOM_DEPTH_PER_SEC: f64 = 2.0;

/// Continuous two-hand hold required before hand zooming activates (seconds).
pub const TWO_HAND_ZOOM_HOLD_SECS: f64 = 0.3;

/// Ease duration for *Back to the start* (seconds).
pub const RESET_EASE_SECS: f64 = 2.0;

/// Maximum RGB channel value for strokes (never full white).
pub const MAX_STROKE_CHANNEL: u8 = 235;

/// Sub-pixel cull threshold (fraction of viewport): strokes smaller than this are skipped.
pub const MIN_VISIBLE_SHARE: f64 = 0.000_5;

/// Integer address of one square tile at zoom level `depth`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct TileKey {
    /// Zoom octave (`MIN_DEPTH..=MAX_DEPTH`).
    pub depth: i32,
    /// Integer column index at `depth`.
    pub tx: i64,
    /// Integer row index at `depth`.
    pub ty: i64,
}

impl TileKey {
    /// Root tile at depth 0, origin `(0, 0)`.
    pub const ROOT: Self = Self {
        depth: 0,
        tx: 0,
        ty: 0,
    };

    /// Converts a position in this tile plus `local` offset into `target_depth` coordinates.
    ///
    /// Returns `(tile, local_in_0_1)` while keeping full per-tile `f64` precision.
    #[must_use]
    pub fn reexpress(self, local: [f64; 2], target_depth: i32) -> (Self, [f64; 2]) {
        let tgt = target_depth.clamp(MIN_DEPTH, MAX_DEPTH);
        let src = self.depth.clamp(MIN_DEPTH, MAX_DEPTH);
        let (lx, ly) = (clean(local[0]), clean(local[1]));
        if tgt == src {
            return normalize_tile(tgt, self.tx, self.ty, lx, ly);
        }
        if tgt < src {
            // Zooming out: divide by 2^diff using exact integer shift for tile index.
            let diff = (src - tgt).min(62) as u32;
            let div = (1_u64 << diff) as f64;
            let qx = self.tx.div_euclid(1_i64 << diff);
            let rx = self.tx.rem_euclid(1_i64 << diff) as f64;
            let qy = self.ty.div_euclid(1_i64 << diff);
            let ry = self.ty.rem_euclid(1_i64 << diff) as f64;
            normalize_tile(tgt, qx, qy, (rx + lx) / div, (ry + ly) / div)
        } else {
            // Zooming in: multiply local fraction up cleanly without losing precision.
            let diff = (tgt - src).min(60) as u32;
            let mul = (1_u64 << diff) as f64;
            let ix = self.tx.saturating_mul(1_i64 << diff);
            let iy = self.ty.saturating_mul(1_i64 << diff);
            normalize_tile(tgt, ix, iy, lx * mul, ly * mul)
        }
    }
}

/// One vector stroke anchored inside a single [`TileKey`] for unbounded precision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasStroke {
    /// Monotonic stroke identifier.
    pub id: u64,
    /// Tile holding this stroke's local coordinates.
    pub tile: TileKey,
    /// Vertices expressed in tile-local coordinates (typically `0.0..=1.0`).
    pub points: Vec<[f64; 2]>,
    /// Straight RGB colour, capped at [`MAX_STROKE_CHANNEL`].
    pub color_rgb: [u8; 3],
    /// Line width relative to its own tile size (`> 0`).
    pub width: f64,
}

impl CanvasStroke {
    /// Sanitises colour below full white and enforces positive finite stroke width.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.color_rgb = self.color_rgb.map(|c| c.min(MAX_STROKE_CHANNEL));
        self.width = if self.width.is_finite() && self.width > 0.0 {
            self.width.clamp(0.000_5, 0.25)
        } else {
            0.01
        };
        self.points.retain(|p| p[0].is_finite() && p[1].is_finite());
        self
    }
}

/// View transform anchored to an integer tile plus fractional offset so panning/zooming never
/// suffers `f32` cancellation at extreme depth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CanvasView {
    /// Anchor tile at integer floor depth.
    pub anchor: TileKey,
    /// Fractional offset inside `anchor` (`0.0..1.0`).
    pub local: [f64; 2],
    /// Fractional zoom octave (`0.0..1.0`) above `anchor.depth`.
    pub frac_depth: f64,
}

impl Default for CanvasView {
    fn default() -> Self {
        Self {
            anchor: TileKey::ROOT,
            local: [0.5, 0.5],
            frac_depth: 0.0,
        }
    }
}

impl CanvasView {
    /// Continuous depth number displayed to experts (for example `"Depth 37"`).
    #[must_use]
    pub fn depth_value(self) -> f64 {
        f64::from(self.anchor.depth) + clean(self.frac_depth).clamp(0.0, 1.0)
    }

    /// Formatted expert label (for example `"Depth 37"`).
    #[must_use]
    pub fn depth_label(self) -> String {
        format!("Depth {}", self.depth_value().round() as i32)
    }

    /// Re-centers the view by a tile-relative pan delta `(dx, dy)`.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let (tile, loc) = normalize_tile(
            self.anchor.depth,
            self.anchor.tx,
            self.anchor.ty,
            self.local[0] + clean(dx),
            self.local[1] + clean(dy),
        );
        self.anchor = tile;
        self.local = loc;
    }

    /// Applies a clamped zoom step in octaves over `dt_secs` (never faster than doubling in 0.5 s).
    pub fn zoom_by(&mut self, requested_octaves: f64, dt_secs: f64) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(1.0)
        } else {
            0.0
        };
        let max_step = MAX_ZOOM_DEPTH_PER_SEC * dt;
        let step = clean(requested_octaves).clamp(-max_step, max_step);
        let next = (self.depth_value() + step).clamp(f64::from(MIN_DEPTH), f64::from(MAX_DEPTH));
        let next_int = next.floor() as i32;
        let frac = next - f64::from(next_int);
        let (tile, loc) = self.anchor.reexpress(self.local, next_int);
        self.anchor = tile;
        self.local = loc;
        self.frac_depth = frac;
    }

    /// Projects a stroke point into view-local normalised coordinates relative to `self.anchor`
    /// (`[0.0, 0.0]` at view center), preserving full `f64` precision near the current depth.
    #[must_use]
    pub fn project_point(self, tile: TileKey, pt: [f64; 2]) -> [f64; 2] {
        let scale = (self.frac_depth).exp2();
        let diff = tile.depth - self.anchor.depth;
        let (re_tile, re_pt) = if diff.abs() <= 40 {
            tile.reexpress(pt, self.anchor.depth)
        } else {
            return if diff < 0 {
                [0.0, 0.0]
            } else {
                [f64::INFINITY, f64::INFINITY]
            };
        };
        let dx = (re_tile.tx.saturating_sub(self.anchor.tx)) as f64 + (re_pt[0] - self.local[0]);
        let dy = (re_tile.ty.saturating_sub(self.anchor.ty)) as f64 + (re_pt[1] - self.local[1]);
        [dx * scale, dy * scale]
    }
}

/// Gate requiring two hands held continuously for [`TWO_HAND_ZOOM_HOLD_SECS`] before zooming.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TwoHandZoomGate {
    held_secs: f64,
    armed: bool,
}

impl TwoHandZoomGate {
    /// Creates an unarmed zoom gate.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            held_secs: 0.0,
            armed: false,
        }
    }

    /// Updates the gate with whether two hands are currently seen over `dt_secs`.
    ///
    /// Returns `true` only once two hands have been held for at least 0.3 seconds.
    pub fn update(&mut self, two_hands_visible: bool, dt_secs: f64) -> bool {
        if !two_hands_visible {
            self.held_secs = 0.0;
            self.armed = false;
            return false;
        }
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.25)
        } else {
            0.0
        };
        self.held_secs = (self.held_secs + dt).min(10.0);
        self.armed = self.held_secs >= TWO_HAND_ZOOM_HOLD_SECS;
        self.armed
    }

    /// True when zooming is currently allowed.
    #[must_use]
    pub const fn is_armed(self) -> bool {
        self.armed
    }
}

#[derive(Debug, Clone, PartialEq)]
enum UndoEntry {
    Added { tile: TileKey, stroke_id: u64 },
    Cleared(Vec<CanvasStroke>),
}

/// Persistent endless-canvas drawing stored in a sparse tree of integer tiles.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EndlessCanvas {
    #[serde(with = "tile_map_serde")]
    tiles: BTreeMap<TileKey, Vec<CanvasStroke>>,
    next_id: u64,
    #[serde(skip)]
    undo_stack: Vec<UndoEntry>,
}

mod tile_map_serde {
    use super::{CanvasStroke, TileKey};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub(super) fn serialize<S: Serializer>(
        map: &BTreeMap<TileKey, Vec<CanvasStroke>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let entries: Vec<(&TileKey, &Vec<CanvasStroke>)> = map.iter().collect();
        entries.serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<TileKey, Vec<CanvasStroke>>, D::Error> {
        let entries: Vec<(TileKey, Vec<CanvasStroke>)> = Vec::deserialize(deserializer)?;
        Ok(entries.into_iter().collect())
    }
}

impl EndlessCanvas {
    /// Creates an empty canvas.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Total number of strokes across all tiles and depths.
    #[must_use]
    pub fn stroke_count(&self) -> usize {
        self.tiles.values().map(Vec::len).sum()
    }

    /// Adds a stroke to `tile` unless Blackout is active. Returns its stroke id when accepted.
    pub fn add_stroke(
        &mut self,
        tile: TileKey,
        points: Vec<[f64; 2]>,
        color_rgb: [u8; 3],
        width: f64,
        blackout: bool,
    ) -> Option<u64> {
        if blackout || points.is_empty() {
            return None;
        }
        let id = self.next_id;
        let stroke = CanvasStroke {
            id,
            tile,
            points,
            color_rgb,
            width,
        }
        .sanitized();
        if stroke.points.is_empty() {
            return None;
        }
        self.next_id = self.next_id.saturating_add(1);
        self.tiles.entry(tile).or_default().push(stroke);
        self.undo_stack.push(UndoEntry::Added {
            tile,
            stroke_id: id,
        });
        Some(id)
    }

    /// Undoes the most recent stroke or restores an entire cleared canvas in one step.
    pub fn undo(&mut self) -> bool {
        let Some(entry) = self.undo_stack.pop() else {
            return false;
        };
        match entry {
            UndoEntry::Added { tile, stroke_id } => {
                if let Some(list) = self.tiles.get_mut(&tile) {
                    list.retain(|s| s.id != stroke_id);
                    if list.is_empty() {
                        self.tiles.remove(&tile);
                    }
                }
            }
            UndoEntry::Cleared(all) => {
                for s in all {
                    self.tiles.entry(s.tile).or_default().push(s);
                }
            }
        }
        true
    }

    /// Clears every stroke across all depths as a single undoable action.
    pub fn clear_all(&mut self) {
        if self.tiles.is_empty() {
            return;
        }
        let mut removed = Vec::new();
        for list in self.tiles.values() {
            removed.extend(list.iter().cloned());
        }
        self.tiles.clear();
        self.undo_stack.push(UndoEntry::Cleared(removed));
    }

    /// Returns strokes visible above the sub-pixel cull threshold at `view`.
    #[must_use]
    pub fn visible_strokes(&self, view: CanvasView) -> Vec<&CanvasStroke> {
        let mut out = Vec::new();
        for (tile, list) in &self.tiles {
            let depth_delta = tile.depth - view.anchor.depth;
            if depth_delta > 12 {
                // Much deeper than the viewer: smaller than a pixel, cull cheaply.
                continue;
            }
            let rel_scale = f64::from(depth_delta).exp2();
            if rel_scale > 1.0 && 1.0 / rel_scale < MIN_VISIBLE_SHARE {
                continue;
            }
            for s in list {
                if depth_delta > 4 && s.width / rel_scale < MIN_VISIBLE_SHARE {
                    continue;
                }
                out.push(s);
            }
        }
        out
    }

    /// Returns a unit vector from `view` pointing toward the nearest stroke if any exist
    /// (so users lost off-screen see an arrow back to their drawing).
    #[must_use]
    pub fn nearest_stroke_direction(&self, view: CanvasView) -> Option<[f64; 2]> {
        let mut best: Option<(f64, [f64; 2])> = None;
        for (tile, list) in &self.tiles {
            for s in list {
                let Some(&pt) = s.points.first() else {
                    continue;
                };
                let p = view.project_point(*tile, pt);
                if !p[0].is_finite() || !p[1].is_finite() {
                    continue;
                }
                let d2 = p[0] * p[0] + p[1] * p[1];
                if best.is_none_or(|(prev, _)| d2 < prev) {
                    best = Some((d2, p));
                }
            }
        }
        let (d2, vec) = best?;
        let d = d2.sqrt();
        (d > 1e-6).then_some([vec[0] / d, vec[1] / d])
    }

    /// Lossless JSON encoding for show persistence.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Lossless JSON decoding for show persistence.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

fn normalize_tile(depth: i32, tx: i64, ty: i64, lx: f64, ly: f64) -> (TileKey, [f64; 2]) {
    let shift_x = lx.floor();
    let shift_y = ly.floor();
    let nx = tx.saturating_add(shift_x as i64);
    let ny = ty.saturating_add(shift_y as i64);
    let fx = (lx - shift_x).clamp(0.0, 1.0 - f64::EPSILON);
    let fy = (ly - shift_y).clamp(0.0, 1.0 - f64::EPSILON);
    (
        TileKey {
            depth,
            tx: nx,
            ty: ny,
        },
        [fx, fy],
    )
}

#[inline]
fn clean(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_holds_across_three_depths_forty_octaves_apart() {
        let mut canvas = EndlessCanvas::new();
        let t0 = TileKey::ROOT;
        let t20 = TileKey {
            depth: 20,
            tx: 1 << 19,
            ty: 1 << 19,
        };
        let t40 = TileKey {
            depth: 40,
            tx: 1 << 39,
            ty: 1 << 39,
        };

        let _ = canvas.add_stroke(
            t0,
            vec![[0.25, 0.25], [0.75, 0.75]],
            [255, 255, 255],
            0.02,
            false,
        );
        let _ = canvas.add_stroke(
            t20,
            vec![[0.10, 0.20], [0.90, 0.80]],
            [100, 220, 255],
            0.02,
            false,
        );
        let _ = canvas.add_stroke(
            t40,
            vec![
                [0.333_333_333, 0.444_444_444],
                [0.666_666_666, 0.555_555_555],
            ],
            [255, 180, 90],
            0.02,
            false,
        );

        assert_eq!(canvas.stroke_count(), 3);
        let view40 = CanvasView {
            anchor: t40,
            local: [0.333_333_333, 0.444_444_444],
            frac_depth: 0.0,
        };
        let proj = view40.project_point(t40, [0.666_666_666, 0.555_555_555]);
        assert!((proj[0] - 0.333_333_333).abs() < 1e-9);
        assert!((proj[1] - 0.111_111_111).abs() < 1e-9);

        // White stroke is capped below full white.
        let s0 = &canvas.tiles[&t0][0];
        assert_eq!(s0.color_rgb, [MAX_STROKE_CHANNEL; 3]);
    }

    #[test]
    fn two_hand_zoom_requires_hold_and_caps_zoom_speed() {
        let mut gate = TwoHandZoomGate::new();
        // Single frame of two hands does nothing.
        assert!(!gate.update(true, 1.0 / 30.0));
        // Held continuously for >= 0.3 s arms zooming.
        for _ in 0..9 {
            let _ = gate.update(true, 1.0 / 30.0);
        }
        assert!(gate.is_armed());
        assert!(!gate.update(false, 1.0 / 30.0));

        // Zoom rate capped at doubling per 0.5 s (2 octaves/sec).
        let mut view = CanvasView::default();
        view.zoom_by(10.0, 0.25);
        assert!((view.depth_value() - 0.5).abs() < 1e-9);
        assert_eq!(view.depth_label(), "Depth 1");
    }

    #[test]
    fn blackout_blocks_drawing_and_undo_clear_save_round_trip() {
        let mut canvas = EndlessCanvas::new();
        assert_eq!(
            canvas.add_stroke(TileKey::ROOT, vec![[0.1, 0.1]], [200, 100, 50], 0.02, true),
            None
        );
        assert!(canvas
            .add_stroke(
                TileKey::ROOT,
                vec![[0.1, 0.1], [0.2, 0.2]],
                [200, 100, 50],
                0.02,
                false
            )
            .is_some());
        assert!(canvas
            .add_stroke(
                TileKey::ROOT,
                vec![[0.5, 0.5], [0.6, 0.6]],
                [50, 200, 100],
                0.02,
                false
            )
            .is_some());

        canvas.clear_all();
        assert_eq!(canvas.stroke_count(), 0);
        assert!(canvas.undo());
        assert_eq!(canvas.stroke_count(), 2);

        let json = canvas.to_json().unwrap_or_else(|e| panic!("{e}"));
        let reloaded = EndlessCanvas::from_json(&json).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(reloaded.tiles, canvas.tiles);
    }

    #[test]
    fn nearest_stroke_direction_guides_lost_viewer_back_to_drawing() {
        let mut canvas = EndlessCanvas::new();
        let _ = canvas.add_stroke(
            TileKey {
                depth: 0,
                tx: 5,
                ty: 0,
            },
            vec![[0.5, 0.5]],
            [200, 200, 200],
            0.02,
            false,
        );
        let dir = canvas
            .nearest_stroke_direction(CanvasView::default())
            .unwrap_or_else(|| panic!("expected direction"));
        assert!((dir[0] - 1.0).abs() < 1e-6);
        assert!(dir[1].abs() < 1e-6);
    }
}
