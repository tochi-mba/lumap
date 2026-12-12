//! What a projector's scan says about one surface: how sharp the picture is on it (a box near
//! the projector is out of its depth of field, and text there cannot be read), and how dark it
//! stays with the projector black (a surface that stays dark in daylight keeps a picture's
//! contrast by day).

use super::ScanData;
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::warp::WarpKind;
use lumap_vision::focus::{self, Focus};

/// Black level (0 to 255) under which a surface counts as dark with the projector off.
pub const DARK: u8 = 40;
/// Camera pixels each side of a sample point looked at.
const AROUND: i64 = 2;
/// Grid the surface is sampled on, each way.
const GRID: u32 = 16;

/// What the scan says about a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// How sharp the projector's picture is on it.
    pub focus: Focus,
    /// Its typical brightness with the projector black, 0 to 255.
    pub black: Option<u8>,
    /// Its typical brightening when the projector goes white.
    pub lift: Option<u8>,
    /// The areas the scan read badly that it overlaps (see [`super::Trouble`]).
    pub troubles: Vec<super::Trouble>,
}

impl Seen {
    /// Stays dark with the projector black: a picture keeps its contrast there, by day too.
    pub fn dark(&self) -> bool {
        self.black.is_some_and(|b| b <= DARK)
    }

    /// Out of the projector's focus: text, clocks and thin lines will not read on it.
    pub fn soft(&self) -> bool {
        self.focus.sharpest_px.is_some() && !self.focus.sharp()
    }

    /// Short words for the Content step and the inspector: what not to put on it, `None` when
    /// all is well.
    pub fn warning(&self, name: &str) -> Option<String> {
        if self.soft() {
            return Some(format!("{name} is out of focus: no text or thin lines"));
        }
        self.troubles.first().map(|t| match t.kind.as_str() {
            "clipped" => format!("{name} looked clipped white to the scan: its edges may be off"),
            "washed" => {
                format!("{name} is washed out by the room's light: dark looks will not show")
            }
            _ => format!("{name} read soft in the scan: its edges may be a few pixels out"),
        })
    }

    /// The plain words for a soft surface, `None` when it is sharp or not known.
    pub fn say(&self, name: &str) -> Option<String> {
        let w = self.focus.sharpest_px?;
        (!self.focus.sharp()).then(|| {
            format!(
                "{name} is out of the projector's focus: nothing thinner than about {w} px will \
                 read on it. Keep text, clocks and thin lines off it, or make them bolder."
            )
        })
    }
}

/// What `scan` says about `surface`, `None` when the surface is on another projector or the
/// scan saw none of it.
pub fn seen(scan: &ScanData, surface: &Surface) -> Option<Seen> {
    if surface.output != scan.projector {
        return None;
    }
    let to_camera = camera_point(scan, surface)?;
    let (cw, ch) = (i64::from(scan.white.width), i64::from(scan.white.height));
    let mut at = Vec::new();
    // Inside the surface, clear of its edge, where the camera pixels are its own.
    let inside = (0..GRID).flat_map(|j| {
        (0..GRID).map(move |i| {
            let at = |k: u32| 0.05 + 0.9 * (f64::from(k) + 0.5) / f64::from(GRID);
            Vec2::new(at(i), at(j))
        })
    });
    for uv in inside {
        let Some(cam) = to_camera(uv) else {
            continue;
        };
        let (cx, cy) = (cam.x.round() as i64, cam.y.round() as i64);
        for dy in -AROUND..=AROUND {
            for dx in -AROUND..=AROUND {
                let (x, y) = (cx + dx, cy + dy);
                if (0..cw).contains(&x) && (0..ch).contains(&y) {
                    at.push((x as u32, y as u32));
                }
            }
        }
    }
    if at.is_empty() {
        return None;
    }
    let median = |f: &dyn Fn(u32, u32) -> u8| {
        let mut v: Vec<u8> = at.iter().map(|&(x, y)| f(x, y)).collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied()
    };
    let troubles = scan
        .stats
        .troubles
        .iter()
        .filter(|t| {
            let [x, y, w, h] = t.area;
            at.iter()
                .any(|&(px, py)| (x..x + w).contains(&px) && (y..y + h).contains(&py))
        })
        .cloned()
        .collect();
    Some(Seen {
        troubles,
        focus: focus::of(&scan.sharp, at.iter().copied()),
        black: median(&|x, y| scan.black.get(x, y)),
        lift: median(&|x, y| scan.white.get(x, y).saturating_sub(scan.black.get(x, y))),
    })
}

/// Where `surface`'s point `uv` (0 to 1 each way) is in the camera's picture, through
/// `scan`; `None` for a surface the scan cannot place.
fn camera_point<'a>(
    scan: &'a ScanData,
    surface: &'a Surface,
) -> Option<impl Fn(Vec2) -> Option<Vec2> + 'a> {
    let quad = match &surface.warp {
        WarpKind::Quad(q) => Some(q.homography().ok()?),
        WarpKind::Bezier(_) => None,
    };
    let (pw, ph) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    Some(move |uv: Vec2| {
        let p = match (&quad, &surface.warp) {
            (Some(h), _) => h.map(uv),
            (None, WarpKind::Bezier(b)) => Some(b.evaluate(uv.x, uv.y)),
            (None, WarpKind::Quad(_)) => None,
        }?;
        scan.map.sample(Vec2::new(p.x * pw, p.y * ph))
    })
}

/// Steps along each edge of a surface when finding its outline in the camera's picture.
const EDGE_STEPS: u32 = 64;

/// Where the projector shows its pictures in the camera's view, as left, top, right, bottom
/// shares of the picture (0 to 1): the box around its visible surfaces as the camera sees
/// them, or, with none the scan can place, around all the light it throws. The light alone
/// also takes in what it spills onto the floor and what shines back, which is not the show.
pub fn shown(scan: &ScanData, surfaces: &[Surface]) -> Option<[f64; 4]> {
    let (w, h) = (f64::from(scan.white.width), f64::from(scan.white.height));
    if w == 0.0 || h == 0.0 {
        return None;
    }
    let mut points = Vec::new();
    for surface in surfaces
        .iter()
        .filter(|s| s.visible && s.output == scan.projector)
    {
        let Some(to_camera) = camera_point(scan, surface) else {
            continue;
        };
        for k in 0..=EDGE_STEPS {
            let t = f64::from(k) / f64::from(EDGE_STEPS);
            for uv in [(t, 0.0), (t, 1.0), (0.0, t), (1.0, t)] {
                points.extend(to_camera(Vec2::new(uv.0, uv.1)));
            }
        }
    }
    if points.is_empty() {
        let [x0, y0, x1, y1] = scan.lit?;
        return Some([
            f64::from(x0) / w,
            f64::from(y0) / h,
            f64::from(x1 + 1) / w,
            f64::from(y1 + 1) / h,
        ]);
    }
    let fold = |f: fn(f64, f64) -> f64, start: f64, get: fn(&Vec2) -> f64| {
        points.iter().map(get).fold(start, f)
    };
    Some([
        (fold(f64::min, f64::INFINITY, |p| p.x) / w).clamp(0.0, 1.0),
        (fold(f64::min, f64::INFINITY, |p| p.y) / h).clamp(0.0, 1.0),
        (fold(f64::max, f64::NEG_INFINITY, |p| p.x) / w).clamp(0.0, 1.0),
        (fold(f64::max, f64::NEG_INFINITY, |p| p.y) / h).clamp(0.0, 1.0),
    ])
}

/// How much of a surface falls inside its output's un-feathered projection area, together
/// with its scanned sharpness and ambient brightness.
#[derive(Debug, Clone, PartialEq)]
pub struct UsableArea {
    /// Share of interior samples inside `[0, 1]^2` that are clear of edge-blend feathers.
    pub clear_fraction: f64,
    /// Bounding rectangle `[x, y, width, height]` in projector pixels of those clear samples.
    pub clear_px: [u32; 4],
    /// Thinnest crisp line width (projector pixels) from the scan, if scanned.
    pub sharpest_px: Option<u32>,
    /// True when the surface is sharp enough for fine text (`<= SHARP_PX`).
    pub sharp: bool,
    /// Median ambient black level (`0..=255`) from the scan.
    pub black: Option<u8>,
    /// Median projector lift (`0..=255`) from the scan.
    pub lift: Option<u8>,
    /// True when ambient black is at or below [`DARK`].
    pub dark: bool,
}

/// Computes the usable (unfeathered, sharp, ambient-contrast) area of `surface` on `output`.
pub fn usable_area(
    output: &lumap_core::project::Output,
    surface: &Surface,
    scan: Option<&ScanData>,
) -> UsableArea {
    let quad = match &surface.warp {
        WarpKind::Quad(q) => q.homography().ok(),
        WarpKind::Bezier(_) => None,
    };
    let left = output.blend.left.width.clamp(0.0, 1.0);
    let right = 1.0 - output.blend.right.width.clamp(0.0, 1.0);
    let top = output.blend.top.width.clamp(0.0, 1.0);
    let bottom = 1.0 - output.blend.bottom.width.clamp(0.0, 1.0);
    let mut total = 0u32;
    let mut clear = 0u32;
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for j in 0..GRID {
        let v = (f64::from(j) + 0.5) / f64::from(GRID);
        for i in 0..GRID {
            let u = (f64::from(i) + 0.5) / f64::from(GRID);
            let p = match (&quad, &surface.warp) {
                (Some(h), _) => h.map(Vec2::new(u, v)),
                (None, WarpKind::Bezier(b)) => Some(b.evaluate(u, v)),
                (None, WarpKind::Quad(_)) => None,
            };
            let Some(p) = p else {
                continue;
            };
            total += 1;
            if (0.0..=1.0).contains(&p.x)
                && (0.0..=1.0).contains(&p.y)
                && p.x >= left
                && p.x <= right
                && p.y >= top
                && p.y <= bottom
            {
                clear += 1;
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
            }
        }
    }
    let clear_fraction = if total > 0 {
        f64::from(clear) / f64::from(total)
    } else {
        0.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let clear_px = if clear > 0 && min_x.is_finite() {
        let w = f64::from(output.width);
        let h = f64::from(output.height);
        let x0 = (min_x * w).floor().clamp(0.0, w) as u32;
        let y0 = (min_y * h).floor().clamp(0.0, h) as u32;
        let x1 = (max_x * w).ceil().clamp(0.0, w) as u32;
        let y1 = (max_y * h).ceil().clamp(0.0, h) as u32;
        [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
    } else {
        [0, 0, 0, 0]
    };
    let s = scan.and_then(|sc| seen(sc, surface));
    UsableArea {
        clear_fraction,
        clear_px,
        sharpest_px: s.as_ref().and_then(|v| v.focus.sharpest_px),
        sharp: s.as_ref().is_some_and(|v| v.focus.sharp()),
        black: s.as_ref().and_then(|v| v.black),
        lift: s.as_ref().and_then(|v| v.lift),
        dark: s.as_ref().is_some_and(Seen::dark),
    }
}

/// Checks whether a nearer object blocks projector light right beside `surface`'s outline in `scan`,
/// returning a short explanation for the Map panel and `/lab/state`.
pub fn occlusion_note(scan: &ScanData, surface: &Surface) -> Option<String> {
    if surface.output != scan.projector {
        return None;
    }
    let (cw, ch) = (scan.unreached.mask.width, scan.unreached.mask.height);
    if cw == 0 || ch == 0 {
        return None;
    }
    let to_camera = camera_point(scan, surface)?;
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for k in 0..=EDGE_STEPS {
        let t = f64::from(k) / f64::from(EDGE_STEPS);
        for uv in [(t, 0.0), (t, 1.0), (0.0, t), (1.0, t)] {
            if let Some(p) = to_camera(Vec2::new(uv.0, uv.1)) {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
            }
        }
    }
    if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn clamp_u32(v: f64, max: u32) -> u32 {
        v.clamp(0.0, f64::from(max)) as u32
    }
    let x0 = clamp_u32(min_x.floor(), cw);
    let y0 = clamp_u32(min_y.floor(), ch);
    let x1 = clamp_u32(max_x.ceil(), cw);
    let y1 = clamp_u32(max_y.ceil(), ch);
    lumap_vision::unreached::surface_occlusion_note(
        &scan.unreached,
        [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)],
    )
}

fn quad_corners_px(scan: &ScanData, surface: &Surface) -> Option<([Vec2; 4], f64, f64)> {
    if surface.output != scan.projector {
        return None;
    }
    let WarpKind::Quad(q) = &surface.warp else {
        return None;
    };
    let (pw, ph) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    if pw <= 0.0 || ph <= 0.0 {
        return None;
    }
    let px = q.corners.map(|c| Vec2::new(c.x * pw, c.y * ph));
    Some((px, pw, ph))
}

fn corners_to_norm(
    plane: &lumap_core::geom::Homography,
    cam: [Vec2; 4],
    pw: f64,
    ph: f64,
) -> Option<[[f64; 2]; 4]> {
    let mut out = [[0.0_f64; 2]; 4];
    for (slot, c) in out.iter_mut().zip(cam) {
        let p = plane.map(c).filter(|p| p.is_finite())?;
        *slot = [p.x / pw, p.y / ph];
    }
    Some(out)
}

fn line_intersection(a1: Vec2, d1: Vec2, a2: Vec2, d2: Vec2) -> Option<Vec2> {
    let denom = d1.cross(d2);
    if denom.abs() < 1e-6 || !denom.is_finite() {
        return None;
    }
    let t = (a2 - a1).cross(d2) / denom;
    let pt = a1 + d1.scale(t);
    pt.is_finite().then_some(pt)
}

/// Snaps each side of a corner-pinned quad surface onto the strongest image edge in `scan.white`
/// within `reach` camera pixels, moving each side linearly so straight mouldings stay crisp.
pub fn snap_surface_to_edges(
    scan: &ScanData,
    surface: &Surface,
    reach: f64,
) -> Option<[[f64; 2]; 4]> {
    let (corners_px, pw, ph) = quad_corners_px(scan, surface)?;
    let (plane, seen_cam, _) = lumap_vision::square::seen(&scan.map, corners_px)?;
    let white_rgba = lumap_vision::Rgba::from_gray(&scan.white);
    let snapped = lumap_vision::outline::snap_outline(
        &white_rgba,
        &seen_cam,
        reach,
        lumap_vision::outline::Step::Either,
    );
    if snapped.found == 0 || snapped.points.is_empty() {
        return None;
    }
    let area2: f64 = (0..4)
        .map(|i| seen_cam[i].cross(seen_cam[(i + 1) % 4]))
        .sum();
    let side_sign = if area2 < 0.0 { -1.0 } else { 1.0 };

    let mut side_dirs = [Vec2::default(); 4];
    let mut side_normals = [Vec2::default(); 4];
    let mut side_lens = [0.0_f64; 4];
    for i in 0..4 {
        let edge = seen_cam[(i + 1) % 4] - seen_cam[i];
        let len = edge.length();
        if len < 1e-6 || !len.is_finite() {
            return None;
        }
        side_lens[i] = len;
        side_dirs[i] = edge.scale(1.0 / len);
        side_normals[i] = Vec2::new(edge.y, -edge.x).scale(side_sign / len);
    }

    let mut side_offsets: [Vec<f64>; 4] = Default::default();
    for q in &snapped.points {
        let mut best: Option<(usize, f64, f64)> = None;
        for i in 0..4 {
            let rel = *q - seen_cam[i];
            let t = rel.dot(side_dirs[i]) / side_lens[i];
            if !(0.12..=0.88).contains(&t) {
                continue;
            }
            let signed_d = rel.dot(side_normals[i]);
            let abs_d = signed_d.abs();
            if abs_d <= reach.clamp(1.0, lumap_vision::outline::FARTHEST) + 1.0
                && best.is_none_or(|(_, bd, _)| abs_d < bd)
            {
                best = Some((i, abs_d, signed_d));
            }
        }
        if let Some((i, _, signed_d)) = best {
            side_offsets[i].push(signed_d);
        }
    }

    let mut shifted_pts = [Vec2::default(); 4];
    for i in 0..4 {
        let shift = if side_offsets[i].is_empty() {
            0.0
        } else {
            side_offsets[i].sort_by(f64::total_cmp);
            side_offsets[i][side_offsets[i].len() / 2]
        };
        shifted_pts[i] = seen_cam[i] + side_normals[i].scale(shift);
    }

    let mut cam_corners = [Vec2::default(); 4];
    for i in 0..4 {
        let prev = (i + 3) % 4;
        cam_corners[i] = line_intersection(
            shifted_pts[prev],
            side_dirs[prev],
            shifted_pts[i],
            side_dirs[i],
        )?;
    }
    corners_to_norm(&plane, cam_corners, pw, ph)
}

/// Squares a corner-pinned quad surface to real horizontal and vertical axes in the room, using
/// vanishing points of long straight ledges/lines in `scan.features` when available and falling
/// back to camera level/plumb on the surface's fitted wall plane.
pub fn level_surface_on_wall(scan: &ScanData, surface: &Surface) -> Option<[[f64; 2]; 4]> {
    let (corners_px, pw, ph) = quad_corners_px(scan, surface)?;
    let (plane, seen_cam, _) = lumap_vision::square::seen(&scan.map, corners_px)?;
    let middle = (seen_cam[0] + seen_cam[1] + seen_cam[2] + seen_cam[3]).scale(0.25);
    let width = 0.5 * ((seen_cam[1] - seen_cam[0]).length() + (seen_cam[2] - seen_cam[3]).length());
    let height =
        0.5 * ((seen_cam[3] - seen_cam[0]).length() + (seen_cam[2] - seen_cam[1]).length());
    if width < 1e-3 || height < 1e-3 {
        return None;
    }

    let mut horiz_segs: Vec<(Vec2, Vec2)> = Vec::new();
    let mut vert_segs: Vec<(Vec2, Vec2)> = Vec::new();
    for feat in &scan.features {
        if feat.outline.len() < 2 {
            continue;
        }
        for pair in feat.outline.windows(2) {
            let p0 = Vec2::new(pair[0].x * pw, pair[0].y * ph);
            let p1 = Vec2::new(pair[1].x * pw, pair[1].y * ph);
            let (Some(c0), Some(c1)) = (plane.unmap(p0), plane.unmap(p1)) else {
                continue;
            };
            let d = c1 - c0;
            if d.length() < 8.0 {
                continue;
            }
            if d.x.abs() >= d.y.abs() * 2.0 {
                horiz_segs.push((c0, d));
            } else if d.y.abs() >= d.x.abs() * 2.0 {
                vert_segs.push((c0, d));
            }
        }
    }

    let axis_from_vps = |segs: &[(Vec2, Vec2)], fallback: Vec2, ref_dir: Vec2| -> Vec2 {
        if segs.len() >= 2 {
            for i in 0..segs.len() {
                for j in (i + 1)..segs.len() {
                    if let Some(vp) = line_intersection(segs[i].0, segs[i].1, segs[j].0, segs[j].1)
                    {
                        let diff = vp - middle;
                        if diff.length() > width.max(height) * 1.5 {
                            let unit = diff.scale(1.0 / diff.length());
                            return if unit.dot(ref_dir) < 0.0 {
                                unit.scale(-1.0)
                            } else {
                                unit
                            };
                        }
                    }
                }
            }
        }
        fallback
    };

    let u = axis_from_vps(&horiz_segs, Vec2::new(1.0, 0.0), seen_cam[1] - seen_cam[0]);
    let v = axis_from_vps(&vert_segs, Vec2::new(0.0, 1.0), seen_cam[3] - seen_cam[0]);
    let (hu, hv) = (u.scale(width * 0.5), v.scale(height * 0.5));
    let cam_corners = [
        middle - hu - hv,
        middle + hu - hv,
        middle + hu + hv,
        middle - hu + hv,
    ];
    corners_to_norm(&plane, cam_corners, pw, ph)
}

/// Ranked scan suitability of one surface for high-contrast text, clocks, or crisp line art.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRank {
    /// Surface id from the project.
    pub surface_id: String,
    /// Composite readability score in `0.0..=1.0` (higher = cleaner, crisper text).
    pub score: f64,
    /// Median projector lift (`white - black`) inside this surface, when measured.
    pub lift: Option<u8>,
    /// Minimum crisp line width (projector px) inside this surface, when measured.
    pub sharpest_px: Option<u32>,
    /// True when the ambient room level stays dark enough for high contrast.
    pub dark: bool,
    /// True when daylight/room spill washed out parts of this surface.
    pub washed: bool,
    /// Short human summary explaining the score (shown on hover).
    pub reason: String,
}

/// Scores a single scanned [`Seen`] region in `0.0..=1.0` for daytime text/clock contrast and
/// projector focus sharpness.
#[must_use]
pub fn text_readability_score(seen: &Seen) -> f64 {
    let lift_norm = seen.lift.map_or(0.35, |l| f64::from(l) / 255.0);
    let sharp_norm = match seen.focus.sharpest_px {
        Some(px) => (4.0 / f64::from(px.max(4))).clamp(0.15, 1.0),
        None => 0.65,
    };
    let dark_bonus = if seen.dark() { 0.12 } else { 0.0 };
    let washed = seen.troubles.iter().any(|t| t.kind == "washed");
    let wash_penalty = if washed {
        0.35
    } else if !seen.troubles.is_empty() {
        0.15
    } else {
        0.0
    };
    let soft_penalty = if seen.soft() { 0.25 } else { 0.0 };
    (0.50 * lift_norm + 0.45 * sharp_norm + dark_bonus - wash_penalty - soft_penalty)
        .clamp(0.0, 1.0)
}

/// Ranks visible project surfaces that have matching scan coverage from best to worst for
/// readable text, clocks, or UI widgets.
#[must_use]
pub fn rank_surfaces_for_text(scans: &super::ScanStore, surfaces: &[Surface]) -> Vec<TextRank> {
    let mut out = Vec::new();
    for s in surfaces.iter().filter(|s| s.visible) {
        let Some(scan) = scans.get(&s.output) else {
            continue;
        };
        let Some(seen) = seen(&scan, s) else {
            continue;
        };
        let score = text_readability_score(&seen);
        let washed = seen.troubles.iter().any(|t| t.kind == "washed");
        let mut notes = Vec::new();
        match seen.focus.sharpest_px {
            Some(px) if seen.soft() => notes.push(format!("soft ({px} px)")),
            Some(px) => notes.push(format!("sharp ({px} px)")),
            None => {}
        }
        if let Some(lift) = seen.lift {
            notes.push(format!("{lift} lift"));
        }
        if washed {
            notes.push("washed by room light".into());
        } else if seen.dark() {
            notes.push("dark shadow".into());
        }
        let reason = if notes.is_empty() {
            format!("{}% seen", (score * 100.0).round() as u32)
        } else {
            notes.join(" · ")
        };
        out.push(TextRank {
            surface_id: s.id.clone(),
            score,
            lift: seen.lift,
            sharpest_px: seen.focus.sharpest_px,
            dark: seen.dark(),
            washed,
            reason,
        });
    }
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.surface_id.cmp(&b.surface_id))
    });
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::warp::Quad;
    use lumap_vision::{Gray, Rgba};

    fn surface(output: &str, x0: f64, x1: f64) -> Surface {
        let mut s = lumap_core::project::demo_project().surfaces[0].clone();
        s.output = output.into();
        s.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(x0, 0.2),
                Vec2::new(x1, 0.2),
                Vec2::new(x1, 0.8),
                Vec2::new(x0, 0.8),
            ],
        });
        s
    }

    #[test]
    fn a_surface_out_of_focus_is_said_to_be_and_a_dark_one_is_known() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        // The left of the camera's view is sharp and dark; the right soft and pale.
        let sharp = [95, 90, 98, 100];
        let soft = [3, 8, 24, 56];
        scan.sharp = Rgba::from_fn(w, h, |x, _| if x < w / 2 { sharp } else { soft });
        scan.black = Gray::from_fn(w, h, |x, _| if x < w / 2 { 22 } else { 90 });
        scan.white = Gray::from_fn(w, h, |x, _| if x < w / 2 { 200 } else { 120 });
        let left = seen(&scan, &surface("wall", 0.05, 0.3)).unwrap();
        assert_eq!(left.focus.sharpest_px, Some(4));
        assert!(left.dark() && left.say("the wall").is_none());
        assert_eq!(left.lift, Some(178));
        let right = seen(&scan, &surface("wall", 0.7, 0.95)).unwrap();
        assert_eq!(right.focus.sharpest_px, Some(32));
        assert!(!right.dark());
        let say = right.say("the box").unwrap();
        assert!(say.contains("about 32 px"), "{say}");
        assert!(right.soft() && !left.soft());
        assert_eq!(
            right.warning("box").as_deref(),
            Some("box is out of focus: no text or thin lines")
        );
        assert_eq!(left.warning("wall"), None);
        // A sharp surface the scan read badly over is told of that.
        scan.stats.troubles.push(super::super::Trouble {
            kind: "washed".into(),
            area: [0, 0, w / 2, h],
            clipped: 0.0,
            unread: 0,
            text: "washed".into(),
        });
        let washed = seen(&scan, &surface("wall", 0.05, 0.3)).unwrap();
        assert_eq!(washed.troubles.len(), 1);
        assert!(washed.warning("wall").unwrap().contains("washed out"));
        scan.stats.troubles.clear();
        // Another projector's surface, or a scan with no sharpness kept.
        assert_eq!(seen(&scan, &surface("other", 0.1, 0.3)), None);
        scan.sharp = Rgba::new(0, 0);
        let old = seen(&scan, &surface("wall", 0.7, 0.95)).unwrap();
        assert_eq!(old.focus.sharpest_px, None);
        assert!(old.say("x").is_none());
    }

    #[test]
    fn the_show_is_where_the_surfaces_are_not_all_the_light_thrown() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        scan.lit = Some([0, 0, scan.white.width - 1, scan.white.height - 1]);
        let one = shown(&scan, &[surface("wall", 0.3, 0.6)]).unwrap();
        assert!(one[2] - one[0] < 0.6 && one[3] - one[1] < 0.9, "{one:?}");
        // Two surfaces: the box around both.
        let two = shown(
            &scan,
            &[surface("wall", 0.3, 0.6), surface("wall", 0.7, 0.9)],
        )
        .unwrap();
        assert!(two[0] <= one[0] + 1e-9 && two[2] > one[2], "{two:?}");
        // Hidden ones, and another projector's, do not count: the light alone is left.
        let mut hidden = surface("wall", 0.3, 0.6);
        hidden.visible = false;
        assert_eq!(
            shown(&scan, &[hidden, surface("other", 0.1, 0.2)]),
            Some([0.0, 0.0, 1.0, 1.0])
        );
        scan.lit = None;
        assert_eq!(shown(&scan, &[]), None);
    }

    #[test]
    fn usable_area_excludes_edge_blend_borders_and_carries_scan_metrics() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        scan.sharp = Rgba::from_fn(w, h, |_, _| [95, 90, 98, 100]);
        scan.black = Gray::from_fn(w, h, |_, _| 18);
        scan.white = Gray::from_fn(w, h, |_, _| 210);

        let mut output = lumap_core::project::demo_project().outputs[0].clone();
        output.id = "wall".into();
        output.width = 1000;
        output.height = 1000;
        output.blend.left.width = 0.2;
        output.blend.bottom.width = 0.3;

        let s = surface("wall", 0.0, 0.8);
        let u = usable_area(&output, &s, Some(&scan));
        assert!(
            u.clear_fraction > 0.5 && u.clear_fraction < 0.75,
            "fraction={}",
            u.clear_fraction
        );
        assert!(u.clear_px[0] >= 200, "clear_px={:?}", u.clear_px);
        assert!(
            u.clear_px[1] + u.clear_px[3] <= 705,
            "clear_px={:?}",
            u.clear_px
        );
        assert!(u.sharp);
        assert!(u.dark);
        assert_eq!(u.black, Some(18));
        assert_eq!(u.lift, Some(192));
    }

    #[test]
    fn occlusion_note_reports_external_shadow_beside_surface() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        scan.black = Gray::from_fn(w, h, |_, _| 10);
        scan.white = Gray::from_fn(w, h, |x, _| if x < w / 3 { 12 } else { 220 });
        scan.unreached =
            lumap_vision::unreached::compute(&scan.white, &scan.black, Some([0, 0, w - 1, h - 1]));

        let clear = surface("wall", 0.72, 0.92);
        assert_eq!(occlusion_note(&scan, &clear), None);

        // Find the camera pixel at the left edge of a surface and ensure unreached lies right beside it.
        let near = surface("wall", 0.35, 0.55);
        let left_cam = camera_point(&scan, &near).and_then(|to_cam| to_cam(Vec2::new(0.0, 0.5)));
        if let Some(left_cam) = left_cam {
            let cx = left_cam.x.round().max(10.0) as u32;
            let cy = left_cam.y.round().clamp(10.0, f64::from(h - 10)) as u32;
            scan.white = Gray::from_fn(w, h, |x, y| {
                if x < cx && (y as i64 - cy as i64).abs() <= 15 {
                    11
                } else {
                    220
                }
            });
            scan.unreached = lumap_vision::unreached::compute(
                &scan.white,
                &scan.black,
                Some([0, 0, w - 1, h - 1]),
            );
            let note = occlusion_note(&scan, &near).unwrap();
            assert!(note.contains("left edge"), "note={note}");
        }
    }

    #[test]
    fn snap_surface_to_edges_pulls_outline_3px_off_back_to_edge() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        // Draw a sharp bright rectangle in camera space cleanly separated from a dark surround.
        let (rx0, ry0, rx1, ry1) = (w / 4, h / 4, (w * 3) / 4, (h * 3) / 4);
        scan.white = Gray::from_fn(w, h, |x, y| {
            if (rx0..rx1).contains(&x) && (ry0..ry1).contains(&y) {
                230
            } else {
                20
            }
        });
        let s0 = surface("wall", 0.3, 0.7);
        let (px, pw, ph) = quad_corners_px(&scan, &s0).unwrap();
        let (plane, _, _) = lumap_vision::square::seen(&scan.map, px).unwrap();
        // Put the rough quad 3 px inside every true rectangle edge in camera space.
        let rough_cam = [
            Vec2::new(f64::from(rx0) + 3.0, f64::from(ry0) + 3.0),
            Vec2::new(f64::from(rx1) - 3.0, f64::from(ry0) + 3.0),
            Vec2::new(f64::from(rx1) - 3.0, f64::from(ry1) - 3.0),
            Vec2::new(f64::from(rx0) + 3.0, f64::from(ry1) - 3.0),
        ];
        let mut s = s0;
        s.warp = WarpKind::Quad(Quad {
            corners: corners_to_norm(&plane, rough_cam, pw, ph)
                .unwrap()
                .map(|[x, y]| Vec2::new(x, y)),
        });

        let snapped_norm = snap_surface_to_edges(&scan, &s, 8.0).unwrap();
        let snapped_cam: [Vec2; 4] =
            snapped_norm.map(|[x, y]| plane.unmap(Vec2::new(x * pw, y * ph)).unwrap());
        let truth = [
            Vec2::new(f64::from(rx0), f64::from(ry0)),
            Vec2::new(f64::from(rx1), f64::from(ry0)),
            Vec2::new(f64::from(rx1), f64::from(ry1)),
            Vec2::new(f64::from(rx0), f64::from(ry1)),
        ];
        for (got, want) in snapped_cam.iter().zip(&truth) {
            assert!(
                got.distance(*want) <= 1.5,
                "expected snapped corner near {want:?}, got {got:?} (dist={})",
                got.distance(*want)
            );
        }
    }

    #[test]
    fn level_surface_on_wall_squares_tilted_projector_quad_to_real_axes() {
        let scan = crate::editor::wall::tests::leaning_scan("wall");
        let s = surface("wall", 0.25, 0.75);
        let leveled = level_surface_on_wall(&scan, &s).unwrap();
        let (pw, ph) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
        let (px, _, _) = quad_corners_px(&scan, &s).unwrap();
        let (plane, _, _) = lumap_vision::square::seen(&scan.map, px).unwrap();
        let cam = leveled.map(|[x, y]| plane.unmap(Vec2::new(x * pw, y * ph)).unwrap());
        // Top & bottom edges horizontal; left & right edges vertical in camera space.
        assert!((cam[0].y - cam[1].y).abs() < 1.0, "{cam:?}");
        assert!((cam[3].y - cam[2].y).abs() < 1.0, "{cam:?}");
        assert!((cam[0].x - cam[3].x).abs() < 1.0, "{cam:?}");
        assert!((cam[1].x - cam[2].x).abs() < 1.0, "{cam:?}");
    }

    #[test]
    fn text_readability_prefers_sharp_dark_high_lift_over_washed_or_soft() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        let sharp = [95, 90, 98, 100];
        let soft = [3, 8, 24, 56];
        // Left third: sharp & dark; middle third: sharp & pale/washed; right third: soft & dark.
        scan.sharp = Rgba::from_fn(w, h, |x, _| if x < (w * 2) / 3 { sharp } else { soft });
        scan.black = Gray::from_fn(w, h, |x, _| {
            if x >= w / 3 && x < (w * 2) / 3 {
                150
            } else {
                18
            }
        });
        scan.white = Gray::from_fn(w, h, |x, _| {
            if x >= w / 3 && x < (w * 2) / 3 {
                180
            } else {
                210
            }
        });
        scan.stats.troubles.push(super::super::Trouble {
            kind: "washed".into(),
            area: [w / 3, 0, w / 3, h],
            clipped: 0.0,
            unread: 0,
            text: "washed".into(),
        });

        let mut s_good = surface("wall", 0.05, 0.25);
        s_good.id = "dark-alcove".into();
        let mut s_wash = surface("wall", 0.40, 0.60);
        s_wash.id = "sunlit-wall".into();
        let mut s_soft = surface("wall", 0.72, 0.92);
        s_soft.id = "blurry-corner".into();

        let mut store = super::super::ScanStore::default();
        store.put(scan);
        let ranked = rank_surfaces_for_text(&store, &[s_soft, s_wash, s_good]);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].surface_id, "dark-alcove", "{ranked:?}");
        assert!(ranked[0].score > ranked[1].score, "{ranked:?}");
        assert!(ranked[0].dark && !ranked[0].washed);
        assert!(
            ranked
                .iter()
                .find(|r| r.surface_id == "sunlit-wall")
                .unwrap()
                .washed
        );
    }
}
