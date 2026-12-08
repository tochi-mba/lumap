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
}

impl Seen {
    /// Stays dark with the projector black: a picture keeps its contrast there, by day too.
    pub fn dark(&self) -> bool {
        self.black.is_some_and(|b| b <= DARK)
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
    let quad = match &surface.warp {
        WarpKind::Quad(q) => Some(q.homography().ok()?),
        WarpKind::Bezier(_) => None,
    };
    let (pw, ph) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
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
        let p = match (&quad, &surface.warp) {
            (Some(h), _) => h.map(uv),
            (None, WarpKind::Bezier(b)) => Some(b.evaluate(uv.x, uv.y)),
            (None, WarpKind::Quad(_)) => None,
        };
        let Some(cam) = p.and_then(|p| scan.map.sample(Vec2::new(p.x * pw, p.y * ph))) else {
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
    Some(Seen {
        focus: focus::of(&scan.sharp, at.iter().copied()),
        black: median(&|x, y| scan.black.get(x, y)),
        lift: median(&|x, y| scan.white.get(x, y).saturating_sub(scan.black.get(x, y))),
    })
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
        // Another projector's surface, or a scan with no sharpness kept.
        assert_eq!(seen(&scan, &surface("other", 0.1, 0.3)), None);
        scan.sharp = Rgba::new(0, 0);
        let old = seen(&scan, &surface("wall", 0.7, 0.95)).unwrap();
        assert_eq!(old.focus.sharpest_px, None);
        assert!(old.say("x").is_none());
    }
}
