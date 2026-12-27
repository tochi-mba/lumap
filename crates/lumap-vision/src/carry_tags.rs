//! Handheld-camera tag tracking, frame filtering, and view selection while the user carries
//! the camera into place (`tags-while-you-carry-the-camera`).
//!
//! Works directly on [`crate::tags::Tag`] detections: discards frames with too few tags or
//! excessive motion blur, keeps up to [`MAX_KEPT_VIEWS`] widely separated views that teach
//! genuine parallax or rotation, tracks the 2-second hold-still auto-start countdown, and
//! suggests switching to [`LARGE_DOT`] tags when small tags are hard to read.

use crate::tags::{Tag, DOT, LARGE_DOT};
use lumap_core::geom::{Homography, Vec2};

/// Minimum tags required in a frame before keeping it or staying on small tags.
pub const MIN_TAGS_PER_VIEW: usize = 12;
/// Maximum number of walk views retained for multi-view pose solving.
pub const MAX_KEPT_VIEWS: usize = 8;
/// Maximum corner pairs exported per view to bound solve cost.
pub const MAX_POINTS_PER_VIEW: usize = 500;
/// Maximum median tag-corner motion (camera pixels) for a frame to count as still and sharp.
pub const STILL_MOTION_PX: f64 = 1.0;
/// Seconds the camera must stand still before the scan starts automatically.
pub const STILL_START_SECS: f64 = 2.0;
/// Minimum apparent camera turn (degrees) for a frame to count as a distinct viewpoint.
pub const MIN_NEW_VIEW_TURN_DEG: f64 = 5.0;
/// Minimum median homography residual (camera pixels) proving 3D parallax against kept views.
pub const MIN_HOMOGRAPHY_RESIDUAL_PX: f64 = 0.75;
/// Approximate nominal focal length (px) used to turn a camera-plane shift into degrees when
/// checking viewpoint spacing.
const APPROX_FOCAL_PX: f64 = 700.0;

/// Plain-English line shown while the user carries the camera into place.
pub const CARRY_WALL_LINE: &str = "Carry your camera to its place. lumap is learning the room.";
/// Plain-English line shown during the 2-second hold-still countdown.
pub const HOLD_STILL_LINE: &str = "Hold still... starting";
/// Honest finish line shown when only one viewpoint was captured.
pub const ONE_PLACE_ONLY_LINE: &str =
    "Sizes are a guess: lumap saw the room from one place only. Carry the camera in next time, or move it a step and scan again.";

/// Recommended tag grid density based on how many small tags a camera can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagGridChoice {
    /// Standard 100 px tags (`DOT = 10` projector px per dot).
    Small,
    /// Large 160 px tags (`LARGE_DOT = 16` projector px per dot).
    Large,
}

impl TagGridChoice {
    /// Projector pixels per dot for this grid choice.
    #[must_use]
    pub const fn dot(self) -> u32 {
        match self {
            Self::Small => DOT,
            Self::Large => LARGE_DOT,
        }
    }
}

/// Switches to [`TagGridChoice::Large`] when fewer than [`MIN_TAGS_PER_VIEW`] small tags read.
#[must_use]
pub const fn recommended_grid(small_tags_read: usize) -> TagGridChoice {
    if small_tags_read < MIN_TAGS_PER_VIEW {
        TagGridChoice::Large
    } else {
        TagGridChoice::Small
    }
}

/// One retained still frame of detected tags.
#[derive(Debug, Clone, PartialEq)]
pub struct CarryView {
    /// Monotonic capture timestamp in seconds.
    pub timestamp_s: f64,
    /// Detected tags with projector and camera corners.
    pub tags: Vec<Tag>,
}

impl CarryView {
    /// Mean camera position across all detected tag corners.
    #[must_use]
    pub fn centroid(&self) -> Vec2 {
        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut n = 0.0;
        for tag in &self.tags {
            for c in tag.camera {
                sx += c.x;
                sy += c.y;
                n += 1.0;
            }
        }
        if n > 0.0 {
            Vec2::new(sx / n, sy / n)
        } else {
            Vec2::new(0.0, 0.0)
        }
    }

    /// Exports matched `(projector, camera)` corner pairs, capped at [`MAX_POINTS_PER_VIEW`].
    #[must_use]
    pub fn matched_points(&self) -> Vec<(Vec2, Vec2)> {
        let mut pairs = Vec::with_capacity(self.tags.len() * 4);
        for tag in &self.tags {
            for i in 0..4 {
                pairs.push((tag.projector[i], tag.camera[i]));
            }
        }
        if pairs.len() <= MAX_POINTS_PER_VIEW {
            return pairs;
        }
        let step = pairs.len() as f64 / MAX_POINTS_PER_VIEW as f64;
        (0..MAX_POINTS_PER_VIEW)
            .map(|i| pairs[(i as f64 * step).floor() as usize])
            .collect()
    }
}

/// Decision returned after inspecting one live frame of tag detections.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameVerdict {
    /// Fewer than [`MIN_TAGS_PER_VIEW`] tags were decoded.
    TooFewTags(usize),
    /// Frame moved more than [`STILL_MOTION_PX`] since the previous valid frame.
    Moving {
        /// Median corner displacement in camera pixels.
        motion_px: f64,
    },
    /// Camera was still, but the view was too close to an already-kept viewpoint.
    Duplicate {
        /// Closest estimated turn angle (degrees) to a kept view.
        turn_deg: f64,
        /// Closest median homography residual (camera px) to a kept view.
        residual_px: f64,
    },
    /// Frame was retained as a new viewpoint (possibly replacing a closer one at capacity).
    Kept {
        /// Index in [`CarrySession::kept_views`].
        view_index: usize,
        /// True when a full buffer replaced a less-spread view.
        replaced: bool,
    },
}

fn percentile_in_place(vals: &mut [f64], share: f64) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(f64::total_cmp);
    let idx = ((vals.len() - 1) as f64 * share.clamp(0.0, 1.0)).round() as usize;
    Some(vals[idx.min(vals.len() - 1)])
}

fn median_in_place(vals: &mut [f64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(f64::total_cmp);
    let mid = vals.len() / 2;
    Some(if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    })
}

fn shared_corners(a: &[Tag], b: &[Tag]) -> Vec<(Vec2, Vec2)> {
    let mut pairs = Vec::new();
    for ta in a {
        if let Some(tb) = b.iter().find(|t| t.number == ta.number) {
            for i in 0..4 {
                pairs.push((ta.camera[i], tb.camera[i]));
            }
        }
    }
    pairs
}

/// Median corner displacement (camera pixels) between two frames across shared tag numbers.
#[must_use]
pub fn median_corner_motion(prev: &[Tag], curr: &[Tag]) -> Option<f64> {
    let mut dists: Vec<f64> = shared_corners(prev, curr)
        .into_iter()
        .map(|(p, q)| p.distance(q))
        .collect();
    median_in_place(&mut dists)
}

fn pick_quad_indices(pts: &[Vec2]) -> Option<[usize; 4]> {
    if pts.len() < 4 {
        return None;
    }
    let (mut tl, mut tr, mut br, mut bl) = (0usize, 0usize, 0usize, 0usize);
    let (mut min_s, mut max_s) = (pts[0].x + pts[0].y, pts[0].x + pts[0].y);
    let (mut max_d, mut min_d) = (pts[0].x - pts[0].y, pts[0].x - pts[0].y);
    for (i, p) in pts.iter().enumerate() {
        let s = p.x + p.y;
        let d = p.x - p.y;
        if s < min_s {
            (min_s, tl) = (s, i);
        }
        if s > max_s {
            (max_s, br) = (s, i);
        }
        if d > max_d {
            (max_d, tr) = (d, i);
        }
        if d < min_d {
            (min_d, bl) = (d, i);
        }
    }
    let quad = [tl, tr, br, bl];
    let mut unique = quad;
    unique.sort_unstable();
    unique.windows(2).all(|w| w[0] != w[1]).then_some(quad)
}

/// Estimates `(turn_deg, homography_residual_px)` comparing two tag frames.
#[must_use]
pub fn view_difference(a: &[Tag], b: &[Tag]) -> (f64, f64) {
    let pairs = shared_corners(a, b);
    if pairs.len() < 4 {
        return (
            MIN_NEW_VIEW_TURN_DEG * 2.0,
            MIN_HOMOGRAPHY_RESIDUAL_PX * 2.0,
        );
    }
    let mut shifts: Vec<f64> = pairs.iter().map(|(p, q)| p.distance(*q)).collect();
    let median_shift = median_in_place(&mut shifts).unwrap_or(0.0);
    let turn_deg = (median_shift / APPROX_FOCAL_PX).atan().to_degrees();

    let src_pts: Vec<Vec2> = pairs.iter().map(|(p, _)| *p).collect();
    let Some(idx) = pick_quad_indices(&src_pts) else {
        return (turn_deg, 0.0);
    };
    let src_q = idx.map(|i| pairs[i].0);
    let dst_q = idx.map(|i| pairs[i].1);
    let Ok(h) = Homography::from_points(src_q, dst_q) else {
        return (turn_deg, 0.0);
    };
    let mut residuals: Vec<f64> = pairs
        .iter()
        .filter_map(|(p, q)| h.map(*p).map(|m| m.distance(*q)))
        .collect();
    // Use the 85th percentile so a foreground box covering ~25% of the frame registers as
    // genuine 3D parallax while 1-2 stray corners are still ignored.
    let residual_px = percentile_in_place(&mut residuals, 0.85).unwrap_or(0.0);
    (turn_deg, residual_px)
}

/// Tracks handheld camera motion, selects widely spread views, and drives the hold-still start.
#[derive(Debug, Default)]
pub struct CarrySession {
    prev_tags: Option<Vec<Tag>>,
    still_since_s: Option<f64>,
    kept: Vec<CarryView>,
}

impl CarrySession {
    /// Creates an empty carry session with no retained views.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all state and retained views.
    pub fn reset(&mut self) {
        self.prev_tags = None;
        self.still_since_s = None;
        self.kept.clear();
    }

    /// Currently retained views, in capture order (at most [`MAX_KEPT_VIEWS`]).
    #[must_use]
    pub fn kept_views(&self) -> &[CarryView] {
        &self.kept
    }

    /// Exports matched `(projector, camera)` pairs for every kept view, each capped at
    /// [`MAX_POINTS_PER_VIEW`].
    #[must_use]
    pub fn all_matched_points(&self) -> Vec<Vec<(Vec2, Vec2)>> {
        self.kept.iter().map(CarryView::matched_points).collect()
    }

    /// Progress `0.0..=1.0` toward the 2-second hold-still automatic scan start.
    #[must_use]
    pub fn hold_still_progress(&self, now_s: f64) -> f32 {
        let Some(since) = self.still_since_s else {
            return 0.0;
        };
        if !now_s.is_finite() || now_s < since || self.kept.is_empty() {
            return 0.0;
        }
        ((now_s - since) / STILL_START_SECS).clamp(0.0, 1.0) as f32
    }

    /// True once the camera has held still for [`STILL_START_SECS`] with at least one kept view.
    #[must_use]
    pub fn ready_to_start(&self, now_s: f64) -> bool {
        self.hold_still_progress(now_s) >= 1.0
    }

    /// Returns [`ONE_PLACE_ONLY_LINE`] when only zero or one distinct view was collected.
    #[must_use]
    pub fn finish_message(&self) -> Option<&'static str> {
        (self.kept.len() <= 1).then_some(ONE_PLACE_ONLY_LINE)
    }

    /// Processes one live frame of tag detections and returns whether it was kept.
    pub fn feed_frame(&mut self, timestamp_s: f64, tags: &[Tag]) -> FrameVerdict {
        if tags.len() < MIN_TAGS_PER_VIEW {
            self.prev_tags = None;
            self.still_since_s = None;
            return FrameVerdict::TooFewTags(tags.len());
        }
        if let Some(prev) = &self.prev_tags {
            if let Some(motion_px) = median_corner_motion(prev, tags) {
                if motion_px > STILL_MOTION_PX {
                    self.prev_tags = Some(tags.to_vec());
                    self.still_since_s = None;
                    return FrameVerdict::Moving { motion_px };
                }
            }
        }
        self.prev_tags = Some(tags.to_vec());
        if self.still_since_s.is_none() {
            self.still_since_s = Some(timestamp_s);
        }
        let candidate = CarryView {
            timestamp_s,
            tags: tags.to_vec(),
        };
        if self.kept.is_empty() {
            self.kept.push(candidate);
            return FrameVerdict::Kept {
                view_index: 0,
                replaced: false,
            };
        }

        let (mut min_turn, mut min_res) = (f64::INFINITY, f64::INFINITY);
        for view in &self.kept {
            let (t, r) = view_difference(&view.tags, tags);
            min_turn = min_turn.min(t);
            min_res = min_res.min(r);
        }
        if min_turn < MIN_NEW_VIEW_TURN_DEG && min_res < MIN_HOMOGRAPHY_RESIDUAL_PX {
            return FrameVerdict::Duplicate {
                turn_deg: min_turn,
                residual_px: min_res,
            };
        }
        if self.kept.len() < MAX_KEPT_VIEWS {
            self.kept.push(candidate);
            return FrameVerdict::Kept {
                view_index: self.kept.len() - 1,
                replaced: false,
            };
        }

        // At capacity: swap out the tightest existing view only if the new view widens spread.
        let mut worst = (0usize, f64::INFINITY);
        for i in 0..self.kept.len() {
            let nearest = self
                .kept
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, other)| view_difference(&self.kept[i].tags, &other.tags).0)
                .fold(f64::INFINITY, f64::min);
            if nearest < worst.1 {
                worst = (i, nearest);
            }
        }
        let new_spread = self
            .kept
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != worst.0)
            .map(|(_, other)| view_difference(tags, &other.tags).0)
            .fold(f64::INFINITY, f64::min);
        if new_spread > worst.1 {
            self.kept[worst.0] = candidate;
            return FrameVerdict::Kept {
                view_index: worst.0,
                replaced: true,
            };
        }
        FrameVerdict::Duplicate {
            turn_deg: min_turn,
            residual_px: min_res,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn synthetic_grid(shift_x: f64, shift_y: f64, parallax: f64) -> Vec<Tag> {
        let mut out = Vec::with_capacity(16);
        for row in 0..4u32 {
            for col in 0..4u32 {
                let id = row * 4 + col;
                let px = f64::from(col) * 100.0 + 50.0;
                let py = f64::from(row) * 100.0 + 50.0;
                let depth_shift = if (row == 1 || row == 2) && (col == 1 || col == 2) {
                    parallax
                } else {
                    0.0
                };
                let cx = px + shift_x + depth_shift;
                let cy = py + shift_y;
                out.push(Tag {
                    number: id,
                    projector: [
                        Vec2::new(px, py),
                        Vec2::new(px + 40.0, py),
                        Vec2::new(px + 40.0, py + 40.0),
                        Vec2::new(px, py + 40.0),
                    ],
                    camera: [
                        Vec2::new(cx, cy),
                        Vec2::new(cx + 40.0, cy),
                        Vec2::new(cx + 40.0, cy + 40.0),
                        Vec2::new(cx, cy + 40.0),
                    ],
                });
            }
        }
        out
    }

    #[test]
    fn rejects_frames_with_too_few_tags_and_suggests_large_grid() {
        assert_eq!(recommended_grid(11), TagGridChoice::Large);
        assert_eq!(recommended_grid(12), TagGridChoice::Small);
        assert_eq!(TagGridChoice::Large.dot(), LARGE_DOT);

        let mut s = CarrySession::new();
        let few: Vec<Tag> = synthetic_grid(0.0, 0.0, 0.0).into_iter().take(6).collect();
        assert_eq!(s.feed_frame(0.0, &few), FrameVerdict::TooFewTags(6));
        assert!(s.kept_views().is_empty());
        assert!(!s.ready_to_start(5.0));
    }

    #[test]
    fn rejects_blurred_moving_frames_and_resets_still_countdown() {
        let mut s = CarrySession::new();
        let base = synthetic_grid(0.0, 0.0, 0.0);
        assert!(matches!(
            s.feed_frame(0.0, &base),
            FrameVerdict::Kept { view_index: 0, .. }
        ));
        let jumped = synthetic_grid(8.0, 0.0, 0.0);
        assert!(matches!(
            s.feed_frame(0.25, &jumped),
            FrameVerdict::Moving { motion_px } if motion_px > STILL_MOTION_PX
        ));
        assert!(!s.ready_to_start(3.0));
    }

    #[test]
    fn keeps_turned_and_parallax_views_while_dropping_duplicates() {
        let mut s = CarrySession::new();
        let v0 = synthetic_grid(0.0, 0.0, 0.0);
        assert!(matches!(s.feed_frame(0.0, &v0), FrameVerdict::Kept { .. }));

        let dup = synthetic_grid(0.4, 0.0, 0.0);
        assert!(matches!(
            s.feed_frame(0.5, &dup),
            FrameVerdict::Duplicate { .. }
        ));

        // Foreground box parallax on the middle 25% of tags keeps a new viewpoint once still.
        let para_still = synthetic_grid(0.2, 0.0, 4.0);
        assert!(matches!(
            s.feed_frame(1.0, &para_still),
            FrameVerdict::Kept { view_index: 1, .. }
        ));
        assert!(s.finish_message().is_none());
    }

    #[test]
    fn caps_kept_views_at_eight_and_prefers_wider_spread() {
        let mut s = CarrySession::new();
        for i in 0..12 {
            // Large step between distinct viewpoints, then a matching still frame.
            let x = f64::from(i) * 90.0;
            let pre = synthetic_grid(x, 0.0, 0.0);
            let still = synthetic_grid(x + 0.3, 0.0, 0.0);
            let _ = s.feed_frame(f64::from(i) * 2.0, &pre);
            let _ = s.feed_frame(f64::from(i) * 2.0 + 0.25, &still);
        }
        assert!(s.kept_views().len() <= MAX_KEPT_VIEWS);
        assert_eq!(s.kept_views().len(), MAX_KEPT_VIEWS);
        for pts in s.all_matched_points() {
            assert!(pts.len() <= MAX_POINTS_PER_VIEW);
        }
    }

    #[test]
    fn auto_start_triggers_after_two_seconds_still_and_warns_on_single_view() {
        let mut s = CarrySession::new();
        let v0 = synthetic_grid(0.0, 0.0, 0.0);
        assert!(matches!(s.feed_frame(10.0, &v0), FrameVerdict::Kept { .. }));
        assert_eq!(s.finish_message(), Some(ONE_PLACE_ONLY_LINE));
        assert!(!s.ready_to_start(11.5));
        assert!((s.hold_still_progress(11.0) - 0.5).abs() < 1e-5);
        assert!(s.ready_to_start(12.0));
    }
}
