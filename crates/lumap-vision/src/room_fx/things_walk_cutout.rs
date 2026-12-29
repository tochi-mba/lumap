//! Cut-out extraction, walk-permission rules, ledge selection, and home-swap logic for
//! [`super::ThingsWalk`].
//!
//! Each found object outline (`find::Suggestion`) is pulled inward by [`INSET_PX`] and
//! feathered by [`FEATHER_PX`] so no rim of wall clings to the moving copy, sampled from the
//! scan's colour photo with a mild brightness lift for dark-room projection, given a thin edge
//! line so dark objects read on pale walls, and never drawn larger than its real outline.

use crate::find::Suggestion;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Minimum confidence score for an automatic walker (unless overridden by the user).
pub const MIN_SCORE: f64 = 0.35;
/// Minimum share of the projector frame for an automatic walker (1 %).
pub const MIN_AREA_FRACTION: f32 = 0.01;
/// Inward inset in source pixels so no rim of wall clings to the cut-out.
pub const INSET_PX: f32 = 2.0;
/// Soft edge feather width in source pixels.
pub const FEATHER_PX: f32 = 2.0;

/// Whether a found outline is allowed to walk under the automatic rule or user override.
///
/// `user_allow = Some(true)` corresponds to *This one may walk*; `Some(false)` corresponds to
/// *This one stays*; `None` applies [`MIN_SCORE`] and [`MIN_AREA_FRACTION`].
#[must_use]
pub fn may_walk(score: f64, area_fraction: f32, user_allow: Option<bool>) -> bool {
    match user_allow {
        Some(allowed) => allowed,
        None => {
            score.is_finite()
                && score >= MIN_SCORE
                && area_fraction.is_finite()
                && area_fraction >= MIN_AREA_FRACTION
        }
    }
}

/// Pre-rasterized photo cut-out of one real object on the simulation grid.
#[derive(Debug, Clone)]
pub struct CutoutSprite {
    /// Width of the sprite buffer in simulation-grid pixels.
    pub width: usize,
    /// Height of the sprite buffer in simulation-grid pixels.
    pub height: usize,
    /// Brightened object colour (`0..=1` RGB) at each sprite cell.
    pub rgb: Vec<[f32; 3]>,
    /// Inset + feathered opacity (`0..=1`) at each sprite cell.
    pub alpha: Vec<f32>,
    /// Sprite centre in simulation-grid pixels where the real object sits.
    pub home: [f32; 2],
    /// Half-width in simulation-grid pixels (never larger than the object).
    pub half_w: f32,
    /// Half-height in simulation-grid pixels (never larger than the object).
    pub half_h: f32,
    /// Mean visible RGB across the cut-out.
    pub mean_rgb: [f32; 3],
}

impl CutoutSprite {
    /// Draws the real-object cut-out centred at `center` at exact 1:1 scale (never enlarged).
    pub fn draw_into(
        &self,
        bufs: (&mut [f32], &mut [f32], &mut [f32]),
        (gw, gh): (usize, usize),
        center: [f32; 2],
        strength: f32,
    ) {
        if strength <= 0.005 || self.width == 0 || self.height == 0 {
            return;
        }
        let (r_buf, g_buf, b_buf) = bufs;
        let x0 = (center[0] - self.width as f32 * 0.5).round() as isize;
        let y0 = (center[1] - self.height as f32 * 0.5).round() as isize;
        for sy in 0..self.height {
            let gy = y0 + sy as isize;
            if gy < 1 || gy >= gh as isize - 1 {
                continue;
            }
            for sx in 0..self.width {
                let gx = x0 + sx as isize;
                if gx < 1 || gx >= gw as isize - 1 {
                    continue;
                }
                let si = sy * self.width + sx;
                let a = self.alpha[si] * strength;
                if a <= 0.004 {
                    continue;
                }
                let idx = gy as usize * gw + gx as usize;
                let c = self.rgb[si];
                r_buf[idx] = r_buf[idx].max(c[0] * a);
                g_buf[idx] = g_buf[idx].max(c[1] * a);
                b_buf[idx] = b_buf[idx].max(c[2] * a);
            }
        }
    }

    /// Lights the real object at `self.home` with soft plain white inside its exact outline.
    pub fn draw_home_white(
        &self,
        bufs: (&mut [f32], &mut [f32], &mut [f32]),
        (gw, gh): (usize, usize),
        strength: f32,
    ) {
        if strength <= 0.005 || self.width == 0 || self.height == 0 {
            return;
        }
        let (r_buf, g_buf, b_buf) = bufs;
        let x0 = (self.home[0] - self.width as f32 * 0.5).round() as isize;
        let y0 = (self.home[1] - self.height as f32 * 0.5).round() as isize;
        for sy in 0..self.height {
            let gy = y0 + sy as isize;
            if gy < 1 || gy >= gh as isize - 1 {
                continue;
            }
            for sx in 0..self.width {
                let gx = x0 + sx as isize;
                if gx < 1 || gx >= gw as isize - 1 {
                    continue;
                }
                let si = sy * self.width + sx;
                let a = self.alpha[si] * strength;
                if a <= 0.004 {
                    continue;
                }
                let idx = gy as usize * gw + gx as usize;
                r_buf[idx] = r_buf[idx].max(0.95 * a);
                g_buf[idx] = g_buf[idx].max(0.92 * a);
                b_buf[idx] = b_buf[idx].max(0.86 * a);
            }
        }
    }
}

/// Extracts up to `max_count` inset, feathered colour cut-outs from `suggestions` and `photo`.
#[allow(clippy::too_many_arguments)]
pub fn extract_cutouts(
    fields: &RoomFields,
    photo: &Rgba,
    proj_size: (u32, u32),
    suggestions: &[Suggestion],
    allowed: &[Option<bool>],
    (gw, gh): (usize, usize),
    max_count: usize,
) -> Vec<CutoutSprite> {
    if gw < 6
        || gh < 6
        || fields.width == 0
        || fields.height == 0
        || proj_size.0 == 0
        || proj_size.1 == 0
        || photo.width == 0
        || photo.height == 0
        || !photo.is_consistent()
    {
        return Vec::new();
    }
    let frame_area = (proj_size.0 as f32 * proj_size.1 as f32).max(1.0);
    let sx = gw as f32 / proj_size.0 as f32;
    let sy = gh as f32 / proj_size.1 as f32;
    let mut out = Vec::with_capacity(max_count);
    for (idx, s) in suggestions.iter().enumerate() {
        if out.len() >= max_count || s.points.len() < 3 {
            continue;
        }
        let proj_poly: Vec<[f32; 2]> = s
            .points
            .iter()
            .filter(|p| p.is_finite())
            .map(|p| [p.x as f32, p.y as f32])
            .collect();
        if proj_poly.len() < 3 {
            continue;
        }
        let area_frac = polygon_area(&proj_poly) / frame_area;
        let user_allow = allowed.get(idx).copied().flatten();
        if !may_walk(s.score, area_frac, user_allow) {
            continue;
        }
        let grid_poly: Vec<[f32; 2]> = proj_poly.iter().map(|p| [p[0] * sx, p[1] * sy]).collect();
        if let Some(sprite) = rasterize_cutout(fields, photo, &grid_poly, (gw, gh)) {
            out.push(sprite);
        }
    }
    out
}

fn rasterize_cutout(
    fields: &RoomFields,
    photo: &Rgba,
    poly: &[[f32; 2]],
    (gw, gh): (usize, usize),
) -> Option<CutoutSprite> {
    let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
    let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
    for &[x, y] in poly {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let home = [0.5 * (min_x + max_x), 0.5 * (min_y + max_y)];
    let fx = home[0] / gw as f32 * fields.width as f32;
    let fy = home[1] / gh as f32 * fields.height as f32;
    if home[0] < 2.0
        || home[1] < 2.0
        || home[0] > (gw - 2) as f32
        || home[1] > (gh - 2) as f32
        || fields.clutter_keep.sample(fx, fy) < 0.25
    {
        return None;
    }
    let x0 = min_x.floor().max(0.0) as usize;
    let x1 = max_x.ceil().min((gw - 1) as f32) as usize;
    let y0 = min_y.floor().max(0.0) as usize;
    let y1 = max_y.ceil().min((gh - 1) as f32) as usize;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let sw = x1 - x0 + 1;
    let sh = y1 - y0 + 1;
    // Scale 2 px inset/feather from source pixels to simulation-grid pixels.
    let sim_per_src = (gw as f32 / fields.width.max(1) as f32).clamp(0.1, 2.0);
    let inset = INSET_PX * sim_per_src;
    let feather = (FEATHER_PX * sim_per_src).max(0.5);
    let mut rgb = vec![[0.0f32; 3]; sw * sh];
    let mut alpha = vec![0.0f32; sw * sh];
    let (mut sum_a, mut sum_r, mut sum_g, mut sum_b) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for sy in 0..sh {
        let gy = (y0 + sy) as f32 + 0.5;
        for sx in 0..sw {
            let gx = (x0 + sx) as f32 + 0.5;
            let sd = polygon_signed_distance([gx, gy], poly) - inset;
            if sd <= 0.0 {
                continue;
            }
            let soft = smoothstep(0.0, feather, sd);
            let col = sample_brightened_photo(photo, gx / gw as f32, gy / gh as f32);
            // Thin subtle outline along the feathered edge so dark objects read on pale walls.
            let rim = if sd < feather * 0.9 { 0.22 } else { 0.0 };
            let i = sy * sw + sx;
            rgb[i] = [
                (col[0] + rim * (0.95 - col[0])).clamp(0.0, 1.0),
                (col[1] + rim * (0.92 - col[1])).clamp(0.0, 1.0),
                (col[2] + rim * (0.85 - col[2])).clamp(0.0, 1.0),
            ];
            alpha[i] = soft;
            sum_a += soft;
            sum_r += rgb[i][0] * soft;
            sum_g += rgb[i][1] * soft;
            sum_b += rgb[i][2] * soft;
        }
    }
    if sum_a <= 0.5 {
        return None;
    }
    Some(CutoutSprite {
        width: sw,
        height: sh,
        rgb,
        alpha,
        home,
        half_w: (0.5 * (max_x - min_x)).max(1.0),
        half_h: (0.5 * (max_y - min_y)).max(1.0),
        mean_rgb: [sum_r / sum_a, sum_g / sum_a, sum_b / sum_a],
    })
}

/// Samples `photo` at normalized `(u, v)` and lifts dark tones gently while keeping hue.
fn sample_brightened_photo(photo: &Rgba, u: f32, v: f32) -> [f32; 3] {
    let x = (u * photo.width as f32).clamp(0.0, (photo.width - 1) as f32) as u32;
    let y = (v * photo.height as f32).clamp(0.0, (photo.height - 1) as f32) as u32;
    let c = photo.get(x, y);
    let raw = [
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    ];
    let peak = raw[0].max(raw[1]).max(raw[2]);
    if peak < 0.01 {
        return [0.22, 0.21, 0.20];
    }
    let lift = if peak < 0.35 { 0.35 / peak } else { 1.0 };
    [
        (raw[0] * lift).clamp(0.0, 1.0),
        (raw[1] * lift).clamp(0.0, 1.0),
        (raw[2] * lift).clamp(0.0, 1.0),
    ]
}

/// Nearest level ledge Y for a walker's centre (feet resting on top), or the foot of the wall.
#[must_use]
pub fn nearest_walk_y(
    home: [f32; 2],
    half_h: f32,
    (gw, gh): (usize, usize),
    fields: &RoomFields,
) -> f32 {
    let foot_y = (gh as f32 - half_h - 4.0).clamp(half_h + 6.0, gh as f32 - half_h - 2.0);
    if fields.width == 0 || fields.height == 0 {
        return foot_y;
    }
    let sx = gw as f32 / fields.width as f32;
    let sy = gh as f32 / fields.height as f32;
    let min_len = gw as f32 * 0.1;
    let mut best: Option<(f32, f32)> = None;
    for rail in fields
        .anchors
        .ledges
        .iter()
        .chain(&fields.anchors.lips)
        .filter(|r| r.is_level())
    {
        let ax = rail.a[0] * sx;
        let bx = rail.b[0] * sx;
        let ry = 0.5 * (rail.a[1] + rail.b[1]) * sy;
        if (bx - ax).abs() < min_len || ry < home[1] - 2.0 {
            continue;
        }
        let walk_y = (ry - half_h - 1.5).clamp(half_h + 6.0, foot_y);
        let horiz_gap = (ax.min(bx) - home[0]).max(home[0] - ax.max(bx)).max(0.0);
        let sure_bias = if rail.sure { 0.0 } else { 12.0 };
        let cost = (ry - home[1]).abs() + horiz_gap * 0.5 + sure_bias;
        if best.is_none_or(|(b_cost, _)| cost < b_cost) {
            best = Some((cost, walk_y));
        }
    }
    best.map_or(foot_y, |(_, y)| y)
}

/// Picks a horizontal walk target along `walk_y`, preferring pale flat wall.
#[must_use]
pub fn pick_walk_target(
    home: [f32; 2],
    walk_y: f32,
    half_w: f32,
    dir: f32,
    max_dist: f32,
    (gw, gh): (usize, usize),
    fields: &RoomFields,
) -> [f32; 2] {
    let lo = half_w + 4.0;
    let hi = (gw as f32 - half_w - 4.0).max(lo);
    let ideal = (home[0] + dir * max_dist.max(8.0)).clamp(lo, hi);
    if fields.width == 0 || fields.height == 0 || max_dist < 4.0 {
        return [ideal, walk_y];
    }
    let mut best = ideal;
    let mut best_score = f32::NEG_INFINITY;
    for k in 0..5u8 {
        let frac = 0.6 + 0.1 * f32::from(k);
        let x = (home[0] + dir * max_dist.max(8.0) * frac).clamp(lo, hi);
        let px = x / gw as f32 * fields.width as f32;
        let py = walk_y / gh as f32 * fields.height as f32;
        if fields.clutter_keep.sample(px, py) < 0.25 {
            continue;
        }
        let pale = fields.albedo_luma.sample(px, py);
        let flat = 1.0 - fields.relief.sample(px, py).clamp(0.0, 1.0);
        let score = pale * 0.6 + flat * 0.4 + frac * 0.1;
        if score > best_score {
            best_score = score;
            best = x;
        }
    }
    [best, walk_y]
}

/// Returns destination homes for returning walkers, optionally rotating slots so two or more
/// walkers come back in each other's places.
#[must_use]
pub fn assign_return_homes(homes: &[[f32; 2]], swap: bool) -> Vec<[f32; 2]> {
    if !swap || homes.len() < 2 {
        return homes.to_vec();
    }
    let n = homes.len();
    (0..n).map(|i| homes[(i + 1) % n]).collect()
}

/// Positive area of a 2D polygon by the shoelace formula.
fn polygon_area(poly: &[[f32; 2]]) -> f32 {
    let mut sum = 0.0f32;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * sum.abs()
}

/// Signed distance from `pt` to polygon `poly` (positive inside, negative outside).
fn polygon_signed_distance(pt: [f32; 2], poly: &[[f32; 2]]) -> f32 {
    let mut inside = false;
    let mut min_d2 = f32::MAX;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let ab = [b[0] - a[0], b[1] - a[1]];
        let len2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9);
        let t = ((pt[0] - a[0]) * ab[0] + (pt[1] - a[1]) * ab[1]) / len2;
        let t = t.clamp(0.0, 1.0);
        let dx = pt[0] - (a[0] + ab[0] * t);
        let dy = pt[1] - (a[1] + ab[1] * t);
        min_d2 = min_d2.min(dx * dx + dy * dy);
        if (a[1] > pt[1]) != (b[1] > pt[1]) {
            let cross_x = a[0] + (pt[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if pt[0] < cross_x {
                inside = !inside;
            }
        }
    }
    let d = min_d2.sqrt();
    if inside {
        d
    } else {
        -d
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
