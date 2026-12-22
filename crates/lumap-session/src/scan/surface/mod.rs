//! What a projector's scan says about one surface: how sharp the picture is on it (a box near
//! the projector is out of its depth of field, and text there cannot be read), and how dark it
//! stays with the projector black (a surface that stays dark in daylight keeps a picture's
//! contrast by day).

use super::ScanData;
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::warp::WarpKind;
use lumap_vision::correspondence::pixel_near;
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
        // The pixel the point lies in; it may lie outside the picture.
        let (cx, cy) = (cam.x.floor() as i64, cam.y.floor() as i64);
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
    // What no camera saw past: a glare spot a second camera saw clean is no trouble.
    let troubles = scan
        .open_troubles()
        .into_iter()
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

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp_u32(v: f64, max: u32) -> u32 {
    v.clamp(0.0, f64::from(max)) as u32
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
    let x0 = clamp_u32(min_x.floor(), cw);
    let y0 = clamp_u32(min_y.floor(), ch);
    let x1 = clamp_u32(max_x.ceil(), cw);
    let y1 = clamp_u32(max_y.ceil(), ch);
    lumap_vision::unreached::surface_occlusion_note(
        &scan.unreached,
        [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)],
    )
}

/// Whether the scan says its projector's light reaches the point `at` (0 to 1 across and down
/// the projector's picture): false only where the scan saw the light in a shadow (something
/// stood in its way). A point the camera did not see is taken to be reached: the scan does not
/// say otherwise.
#[must_use]
pub fn reaches(scan: &ScanData, at: Vec2) -> bool {
    let (pw, ph) = (scan.map.proj_w, scan.map.proj_h);
    let mask = &scan.unreached.mask;
    if pw == 0 || ph == 0 || mask.width == 0 || mask.height == 0 || !at.is_finite() {
        return true;
    }
    let at = Vec2::new(at.x * f64::from(pw), at.y * f64::from(ph));
    let (px, py) = pixel_near(at, pw, ph);
    let Some(cam) = scan.map.get(px, py) else {
        return true;
    };
    let (cx, cy) = pixel_near(cam, mask.width, mask.height);
    mask.get(cx, cy) == 0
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

/// Finds the room-wide `up` and per-face `level` plane under `scan`'s full-size white photo
/// and lens calibration, returning `None` when `require_measured_level` is true and the face
/// lacks enough non-upright straight lines (at least 3 lines or 25% of face width).
fn surface_wall_basis(
    scan: &ScanData,
    corners_px: [Vec2; 4],
    require_measured_level: bool,
) -> Option<(
    Option<lumap_vision::lens::LensDistortion>,
    lumap_vision::calib::directions::CameraIntrinsics,
    lumap_vision::calib::directions::FacePlane,
)> {
    use lumap_vision::calib::directions::{
        extract_straight_lines, find_face_level, find_room_up, CameraIntrinsics, FacePlane,
    };

    let lens = scan.lens();
    let (_, seen_cam, _) =
        lumap_vision::square::seen_with_lens(&scan.map, corners_px, lens.as_ref())?;
    let width = 0.5 * ((seen_cam[1] - seen_cam[0]).length() + (seen_cam[2] - seen_cam[3]).length());
    let height =
        0.5 * ((seen_cam[3] - seen_cam[0]).length() + (seen_cam[2] - seen_cam[1]).length());
    if width < 1e-3 || height < 1e-3 {
        return None;
    }

    let cw = scan.white.width.max(scan.corr.cam_w);
    let ch = scan.white.height.max(scan.corr.cam_h);
    let k = CameraIntrinsics::with_lens(cw, ch, None, lens.as_ref());
    let lines = extract_straight_lines(&scan.white, lens.as_ref());
    let up_dir = find_room_up(&lines, &k);
    let level_dir = up_dir
        .as_ref()
        .and_then(|u| find_face_level(&lines, &seen_cam, width, u, &k));
    if require_measured_level && (up_dir.is_none() || level_dir.is_none()) {
        return None;
    }

    let up_ray = up_dir.map_or([0.0, -1.0, 0.0], |d| d.ray);
    let level_ray = if let Some(d) = level_dir {
        d.ray
    } else {
        // Project camera +X orthogonal to `up_ray` as a clean straight-on fallback.
        let raw = [
            1.0 - up_ray[0] * up_ray[0],
            -up_ray[0] * up_ray[1],
            -up_ray[0] * up_ray[2],
        ];
        let norm = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2])
            .sqrt()
            .max(1e-9);
        [raw[0] / norm, raw[1] / norm, raw[2] / norm]
    };
    let middle = (seen_cam[0] + seen_cam[1] + seen_cam[2] + seen_cam[3]).scale(0.25);
    let face = FacePlane::from_directions(&k, level_ray, up_ray, middle)?;
    Some((lens, k, face))
}

/// Squares a corner-pinned quad surface to real horizontal and vertical axes on its wall plane,
/// using the room's `up` direction and this face's `level` direction from the full-size photo
/// (falling back to camera level/plumb when the face has too few edges).
pub fn level_surface_on_wall(scan: &ScanData, surface: &Surface) -> Option<[[f64; 2]; 4]> {
    let (corners_px, pw, ph) = quad_corners_px(scan, surface)?;
    let (lens, k, face) = surface_wall_basis(scan, corners_px, false)?;
    let leveled =
        lumap_vision::square::level_on_wall(&scan.map, corners_px, lens.as_ref(), &k, &face)?;
    Some(leveled.corners.map(|p| [p.x / pw, p.y / ph]))
}

/// Squares a corner-pinned quad surface **on the wall** using the room's `up` direction and this
/// face's `level` direction from the full-size photo (`None` when the face lacks enough lines).
pub fn square_surface_on_wall(
    scan: &ScanData,
    surface: &Surface,
) -> Option<lumap_vision::square::Squared> {
    let (corners_px, _, _) = quad_corners_px(scan, surface)?;
    let (lens, k, face) = surface_wall_basis(scan, corners_px, true)?;
    lumap_vision::square::square_on_wall(&scan.map, corners_px, lens.as_ref(), &k, &face)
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
    /// Whether a clock or a line of text fits on it, flat, clear and high enough to read from
    /// across the room.
    pub fits: bool,
    /// Why, in plain words (shown on hover).
    pub reason: String,
}

/// The height a clock or a line of text needs to be worth a surface, projector pixels.
const TEXT_PX: u32 = 48;

/// Why a surface suits text or does not, in plain words.
fn text_reason(seen: &Seen, washed: bool, fits: bool) -> String {
    let focus = match seen.focus.sharpest_px {
        Some(_) if seen.soft() => "too soft for small text",
        Some(_) => "sharp",
        None => "focus not measured",
    };
    let light = match seen.lift {
        _ if washed => "washed out by the light in the room",
        Some(90..) => "bright",
        Some(45..) => "fairly bright",
        Some(_) => "dim",
        None => "light not measured",
    };
    let room = if fits {
        ", with room for text you can read from across the room"
    } else {
        ", but no flat and clear part is big enough for text you can read from across the room"
    };
    format!("{focus}, {light}{room}")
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
/// readable text, clocks, or UI widgets: those it fits on first.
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
        let fits = super::text_bands::on_surface(&scan, s, TEXT_PX).is_some();
        let reason = text_reason(&seen, washed, fits);
        out.push(TextRank {
            surface_id: s.id.clone(),
            score,
            lift: seen.lift,
            sharpest_px: seen.focus.sharpest_px,
            dark: seen.dark(),
            washed,
            fits,
            reason,
        });
    }
    out.sort_by(|a, b| {
        b.fits
            .cmp(&a.fits)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.surface_id.cmp(&b.surface_id))
    });
    out
}

#[cfg(test)]
mod tests;
