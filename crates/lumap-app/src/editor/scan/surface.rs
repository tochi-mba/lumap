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
}
