//! Physical shelf/ledge perching geometry for the AI Companion (`companion-knows-this-room`).

use super::{CellState, SafeMap};
use crate::pet::path_along_ledge;
use serde::{Deserialize, Serialize};

/// Candidate ledge segment where the companion can rest its feet on the wall.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LedgePerch {
    /// Left end of the sharp, clear-headroom run (`0..1`).
    pub x0: f32,
    /// Right end of the sharp, clear-headroom run (`0..1`).
    pub x1: f32,
    /// Vertical surface edge (`0..1`, top of the ledge where the companion's feet rest).
    pub y: f32,
    /// Sharpness/clarity score (`0..1`).
    pub score: f32,
}

impl LedgePerch {
    /// Width of the usable ledge run (`0..1`).
    #[must_use]
    pub fn width(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }

    /// Horizontal midpoint of the usable ledge run (`0..1`).
    #[must_use]
    pub fn center_x(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }

    /// Companion screen center `[cx, cy]` so its feet (`cy + screen_size[1] * 0.5`) rest directly
    /// on `self.y`.
    #[must_use]
    pub fn stand_center(&self, screen_size: [f32; 2]) -> [f32; 2] {
        let hw = super::finite_or(screen_size[0], 0.24).clamp(0.06, 0.8) * 0.5;
        let hh = super::finite_or(screen_size[1], 0.24).clamp(0.06, 0.8) * 0.5;
        let cx = self.center_x().clamp(hw, 1.0 - hw);
        let cy = (self.y - hh).clamp(hh, 1.0 - hh);
        [cx, cy]
    }

    /// True when `x` lies within this ledge run (with a small tolerance).
    #[must_use]
    pub fn contains_x(&self, x: f32) -> bool {
        x >= self.x0 - 0.01 && x <= self.x1 + 0.01
    }

    /// True when two perches describe the same physical ledge (used to strike out bad detections).
    #[must_use]
    pub fn same_place(&self, other: &Self) -> bool {
        (self.y - other.y).abs() <= 0.035
            && self.x0 <= other.x1 + 0.02
            && other.x0 <= self.x1 + 0.02
    }
}

/// Scanned horizontal ledge input for [`find_perches`].
#[derive(Debug, Clone, PartialEq)]
pub struct LedgeCandidate {
    /// Ledge name (e.g. `"Long ledge, upper left"`).
    pub label: String,
    /// Ledge outline in normalised projector coordinates (`[tl, tr, br, bl]`).
    pub outline: Vec<[f64; 2]>,
}

const SAMPLES_PER_LEDGE: usize = 64;
const HEADROOM_ROWS: usize = 5;

fn headroom_legibility(
    safe_map: Option<&SafeMap>,
    x: f32,
    edge_y: f32,
    screen_h: f32,
) -> Option<f32> {
    let min_y = (screen_h * 0.72).clamp(0.05, 0.65);
    if edge_y < min_y {
        return None;
    }
    let Some(map) = safe_map else {
        return Some(1.0);
    };
    let top = (edge_y - screen_h * 0.92).max(0.0);
    let bot = (edge_y - 0.012).max(top);
    let mut sum = 0.0_f32;
    let mut clear = 0usize;
    for r in 0..HEADROOM_ROWS {
        let f = if HEADROOM_ROWS <= 1 {
            0.5
        } else {
            r as f32 / (HEADROOM_ROWS - 1) as f32
        };
        let v = top + (bot - top) * f;
        match map.cell_at(x, v) {
            CellState::Clear => {
                clear += 1;
                sum += map.legibility_at(x, v).unwrap_or(1.0);
            }
            CellState::AutoBlur
            | CellState::AutoShadow
            | CellState::AutoClutter
            | CellState::UserDeadZone
            | CellState::Unmapped => return None,
        }
    }
    (clear == HEADROOM_ROWS).then(|| (sum / HEADROOM_ROWS as f32).clamp(0.1, 1.0))
}

/// Finds the widest sharp run with clear headroom on each scanned ledge (`pet::path_along_ledge`),
/// skipping any perches struck out in `rejected`, sorted highest-scoring first.
#[must_use]
pub fn find_perches(
    ledges: &[LedgeCandidate],
    safe_map: Option<&SafeMap>,
    screen_size: [f32; 2],
    rejected: &[LedgePerch],
) -> Vec<LedgePerch> {
    let min_width = (screen_size[0] * 0.35).clamp(0.05, 0.35);
    let screen_h = screen_size[1].clamp(0.06, 0.8);
    let mut out = Vec::new();
    for ledge in ledges {
        let Some(path) = path_along_ledge(&ledge.outline, Some) else {
            continue;
        };
        let (Some(first), Some(last)) = (path.first(), path.last()) else {
            continue;
        };
        let (a, b) = if first[0] <= last[0] {
            (*first, *last)
        } else {
            (*last, *first)
        };
        let mut best_run: Option<(f32, f32, f32, f32)> = None; // (x0, x1, y, score)
        let mut cur_start: Option<usize> = None;
        let mut cur_leg = 0.0_f32;
        let mut cur_n = 0usize;
        let sample_pos = |i: usize| -> (f32, f32) {
            let f = i as f32 / (SAMPLES_PER_LEDGE - 1) as f32;
            (
                (a[0] as f32 + (b[0] - a[0]) as f32 * f).clamp(0.0, 1.0),
                (a[1] as f32 + (b[1] - a[1]) as f32 * f).clamp(0.0, 1.0),
            )
        };
        let close_run = |start: usize,
                         end_incl: usize,
                         leg_sum: f32,
                         n: usize,
                         best: &mut Option<(f32, f32, f32, f32)>| {
            if n == 0 || end_incl <= start {
                return;
            }
            let (x0, y0) = sample_pos(start);
            let (x1, y1) = sample_pos(end_incl);
            let w = x1 - x0;
            if w < min_width {
                return;
            }
            let avg_leg = (leg_sum / n as f32).clamp(0.1, 1.0);
            let mid_y = (y0 + y1) * 0.5;
            let score = (w * (0.45 + 0.55 * avg_leg)).clamp(0.01, 1.0);
            if best.is_none_or(|b| {
                (x1 - x0) > (b.1 - b.0) || ((x1 - x0 - (b.1 - b.0)).abs() < 1e-4 && score > b.3)
            }) {
                *best = Some((x0, x1, mid_y, score));
            }
        };
        for i in 0..SAMPLES_PER_LEDGE {
            let (x, y) = sample_pos(i);
            if let Some(leg) = headroom_legibility(safe_map, x, y, screen_h) {
                if cur_start.is_none() {
                    cur_start = Some(i);
                    cur_leg = 0.0;
                    cur_n = 0;
                }
                cur_leg += leg;
                cur_n += 1;
            } else if let Some(s) = cur_start.take() {
                close_run(s, i.saturating_sub(1), cur_leg, cur_n, &mut best_run);
            }
        }
        if let Some(s) = cur_start {
            close_run(s, SAMPLES_PER_LEDGE - 1, cur_leg, cur_n, &mut best_run);
        }
        if let Some((x0, x1, y, score)) = best_run {
            let perch = LedgePerch { x0, x1, y, score };
            if !rejected.iter().any(|r| r.same_place(&perch)) {
                out.push(perch);
            }
        }
    }
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.width().total_cmp(&a.width()))
    });
    out
}

fn segment_blocked_hits(a: [f32; 2], b: [f32; 2], safe_map: Option<&SafeMap>) -> usize {
    const STEPS: usize = 16;
    let Some(map) = safe_map else {
        return 0;
    };
    let mut hits = 0usize;
    for i in 1..STEPS {
        let f = i as f32 / STEPS as f32;
        let x = a[0] + (b[0] - a[0]) * f;
        let y = a[1] + (b[1] - a[1]) * f;
        if matches!(
            map.cell_at(x, y),
            CellState::AutoClutter | CellState::UserDeadZone
        ) {
            hits += 1;
        }
    }
    hits
}

/// Plans a waypoint path from `from` to `to` that hops over picture frames / clutter / dead zones
/// and hops between distinct ledges rather than sliding straight through obstacles.
#[must_use]
pub fn plan_hop_path(
    from: [f32; 2],
    to: [f32; 2],
    perches: &[LedgePerch],
    safe_map: Option<&SafeMap>,
    screen_size: [f32; 2],
) -> Vec<[f32; 2]> {
    let dist = (to[0] - from[0]).hypot(to[1] - from[1]);
    if dist < 0.02 {
        return vec![to];
    }
    let direct_hits = segment_blocked_hits(from, to, safe_map);
    let same_ledge = perches.iter().any(|p| {
        (from[1] + screen_size[1] * 0.5 - p.y).abs() < 0.04
            && (to[1] + screen_size[1] * 0.5 - p.y).abs() < 0.04
            && p.contains_x(from[0])
            && p.contains_x(to[0])
    });
    if direct_hits == 0 && (perches.is_empty() || same_ledge) {
        return vec![to];
    }
    let hh = super::finite_or(screen_size[1], 0.24).clamp(0.06, 0.8) * 0.5;
    let mid_x = (from[0] + to[0]) * 0.5;
    let top_y = from[1].min(to[1]);
    let bot_y = from[1].max(to[1]);
    // Candidate hop apex heights: leap above picture frames/clutter, or dip under if near top.
    let mut candidates: Vec<Vec<[f32; 2]>> = Vec::new();
    for lift in [0.08_f32, 0.16, 0.24, 0.34] {
        let ay = (top_y - lift).clamp(hh, 1.0 - hh);
        candidates.push(vec![[mid_x, ay], to]);
        candidates.push(vec![[from[0], ay], [to[0], ay], to]);
        let dy = (bot_y + lift).clamp(hh, 1.0 - hh);
        candidates.push(vec![[mid_x, dy], to]);
    }
    for p in perches {
        let c = p.stand_center(screen_size);
        if (c[0] - from[0]).hypot(c[1] - from[1]) > 0.04
            && (c[0] - to[0]).hypot(c[1] - to[1]) > 0.04
        {
            candidates.push(vec![c, to]);
        }
    }
    let mut best: Option<(usize, f32, Vec<[f32; 2]>)> = None;
    for path in candidates {
        let mut prev = from;
        let mut hits = 0usize;
        let mut len = 0.0_f32;
        for &wp in &path {
            hits += segment_blocked_hits(prev, wp, safe_map);
            len += (wp[0] - prev[0]).hypot(wp[1] - prev[1]);
            prev = wp;
        }
        if hits == 0 {
            return path;
        }
        if best.as_ref().is_none_or(|b| (hits, len) < (b.0, b.1)) {
            best = Some((hits, len, path));
        }
    }
    best.filter(|b| b.0 < direct_hits).map_or_else(
        || vec![[mid_x, (top_y - 0.08).clamp(hh, 1.0 - hh)], to],
        |b| b.2,
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::companion::CompanionConfig;

    #[test]
    fn finds_widest_sharp_run_with_clear_headroom_and_places_feet_within_3px() {
        let cfg = CompanionConfig {
            stay_on_mapped_surfaces: false,
            ..Default::default()
        };
        // 48x27 grid: make left half of the ledge blurry, right half sharp & clear.
        let (gw, gh) = (48_u32, 27_u32);
        let mut blur = vec![Some(2.0_f32); (gw * gh) as usize];
        for y in 0..gh {
            for x in 0..16 {
                blur[(y * gw + x) as usize] = Some(28.0); // blurry left third
            }
        }
        let map = SafeMap::build(&cfg, &[], Some((gw, gh, &blur)), None);
        let ledge_y = 0.65_f64;
        let ledges = vec![LedgeCandidate {
            label: "Shelf".into(),
            outline: vec![
                [0.10, ledge_y],
                [0.90, ledge_y],
                [0.90, ledge_y + 0.03],
                [0.10, ledge_y + 0.03],
            ],
        }];
        let size = [0.20, 0.20];
        let perches = find_perches(&ledges, Some(&map), size, &[]);
        assert_eq!(perches.len(), 1);
        let p = &perches[0];
        assert!(p.x0 >= 0.30, "blurry left part excluded: {p:?}");
        assert!(p.x1 > 0.85, "sharp right part kept: {p:?}");

        let center = p.stand_center(size);
        let feet_y = center[1] + size[1] * 0.5;
        let px_err = (feet_y - ledge_y as f32).abs() * 1080.0;
        assert!(
            px_err <= 3.0,
            "feet_y={feet_y} vs ledge_y={ledge_y} ({px_err} px)"
        );
    }

    #[test]
    fn hops_around_picture_frame_clutter_rather_than_sliding_through() {
        let cfg = CompanionConfig {
            auto_avoid_clutter: true,
            stay_on_mapped_surfaces: false,
            ..Default::default()
        };
        // Picture frame clutter in the middle [0.38..0.62, 0.35..0.75] blocking straight path.
        let clutter = [[0.38, 0.35, 0.24, 0.40]];
        let map = SafeMap::build_with_clutter(&cfg, &[], None, None, &clutter);
        let size = [0.16, 0.16];
        let path = plan_hop_path([0.20, 0.55], [0.80, 0.55], &[], Some(&map), size);
        assert!(path.len() >= 2, "must hop via waypoint: {path:?}");
        let mut prev = [0.20_f32, 0.55];
        for wp in &path {
            assert_eq!(
                segment_blocked_hits(prev, *wp, Some(&map)),
                0,
                "hop segment {prev:?} -> {wp:?} passed through picture frame!"
            );
            prev = *wp;
        }
    }
}
