//! The biggest straight screen a scan allows. A projector aimed at a wall from the side throws
//! a leaning trapezoid; squaring it up by hand means dragging four corners while walking back
//! and forth to look. A scan already knows where every projector pixel lands in the camera's
//! picture, so the screen can be drawn where it is straight: the largest upright rectangle, as
//! the camera sees it, on the wall. Put the camera where the audience sits and that is a
//! straight screen.
//!
//! Two kinds: the whole picture squared up (anything standing in front of the wall is lit
//! too, as a projector normally would), or only clear wall (the largest rectangle with nothing
//! in front of it).

use crate::correspondence::Correspondence;
use crate::homography::{self, PairTrust, RansacSettings};
use crate::lens::LensDistortion;
use crate::reading_error;
use crate::Rgba;
use lumap_core::geom::{Homography, Vec2};

/// A screen that looks upright and rectangular from where the camera stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Its corners in projector pixels: top-left, top-right, bottom-right and bottom-left as
    /// the camera sees them.
    pub corners: [Vec2; 4],
    /// The rectangle in the camera's picture: left, top, right, bottom.
    pub in_camera: [f64; 4],
}

/// What a straight screen may cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// The whole projection squared up, whatever stands in front of the wall.
    Picture,
    /// Only wall with nothing in front of it.
    ClearWall,
}

/// Cells across the camera's picture the wall is judged in.
const GRID: u32 = 160;
/// The fewest scanned cells a wall can be found from.
const MIN_SAMPLES: usize = 40;
/// The most samples the plane search itself looks at (every sample is then tested against it).
const SEARCH_SAMPLES: usize = 1500;
/// How far, as a share of the projector's longer side, a sample may sit from the wall's plane
/// and still be on the wall: scan noise is a few pixels, a chair in front is many.
const ON_WALL: f64 = 0.006;
/// A screen shorter than this many cells is too small to be worth offering.
const MIN_CELLS: usize = 6;
/// The longest run of unread cells, between wall on both sides, that still counts as wall: a
/// scan leaves thin gaps where a stripe edge misread, and a screen should not shrink around
/// each one.
const BRIDGE: usize = 8;

/// What a cell of the camera's picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// The scan read nothing here.
    Unread,
    /// The wall.
    Wall,
    /// Something off the wall's plane: an object in front of it, or another wall.
    Off,
}

/// The main flat wall of a scan, judged in square cells of the camera's picture.
#[derive(Debug, Clone)]
pub struct Wall {
    /// Camera pixels to projector pixels on the wall's plane: straightened camera pixels (see
    /// `lens`) when the camera's lens bends the picture. [`Wall::to_projector`] takes the
    /// camera's own pixels.
    pub map: Homography,
    /// The camera's lens, when it bends the picture enough to matter: its pixels are
    /// straightened before `map`, so a wide-angle camera's flat wall stays one plane.
    pub lens: Option<LensDistortion>,
    /// Side of a cell in camera pixels.
    pub step: u32,
    /// Cells across and down.
    pub size: (usize, usize),
    /// What each cell shows, row by row.
    pub cells: Vec<Cell>,
    /// For each scanned cell, how far (in projector pixels) it reads from the wall's plane.
    pub off: Vec<Option<f32>>,
}

impl Wall {
    /// The projector pixel the camera's own pixel `c` sees, if it is on the wall's plane.
    #[must_use]
    pub fn to_projector(&self, c: Vec2) -> Option<Vec2> {
        let c = self.lens.map_or(c, |l| l.undistort(c));
        self.map.map(c)
    }
}

/// One reading of a cell: where the camera saw it, the projector pixel it read, how far to
/// trust it, and its place among its cell's readings (the smallest stands for the cell).
type CellReading = (Vec2, Vec2, PairTrust, f64);

/// Finds the wall: the plane most of the scan lies on. One projective map from camera to
/// projector pixels fits a flat wall, and nothing standing in front of it.
pub fn wall(corr: &Correspondence) -> Option<Wall> {
    wall_with_lens(corr, None)
}

fn classify_wall_cells(
    readings: &[Vec<CellReading>],
    map: &Homography,
    lens: Option<LensDistortion>,
    gw: usize,
    gh: usize,
) -> (Vec<Cell>, Vec<Option<f32>>) {
    let straight = |c: Vec2| lens.map_or(c, |l| l.undistort(c));
    let mut cells = vec![Cell::Unread; gw * gh];
    let mut off = vec![None; gw * gh];
    for (i, r) in readings.iter().enumerate() {
        if r.is_empty() {
            continue;
        }
        let mut away: Vec<f64> = Vec::with_capacity(r.len());
        let mut on = 0usize;
        for &(c, p, trust, _) in r {
            let seen = map.map(straight(c));
            let err = seen.map_or(1e6, |q| q.distance(p)).min(1e6);
            if seen.is_some_and(|q| trust.holds(q, p)) {
                on += 1;
            }
            away.push(err);
        }
        away.sort_by(f64::total_cmp);
        let typical = away[away.len() / 2];
        off[i] = Some(typical as f32);
        cells[i] = if on * 2 >= r.len() {
            Cell::Wall
        } else {
            Cell::Off
        };
    }
    bridge(&mut cells, gw, gh);
    (cells, off)
}

/// [`wall`] through a camera whose `lens` bends its picture: each camera pixel is straightened
/// before the plane is fitted and judged, so the far corners of a wide-angle camera's wall are
/// not taken for something standing off it.
pub fn wall_with_lens(corr: &Correspondence, lens: Option<&LensDistortion>) -> Option<Wall> {
    wall_with_errors(corr, lens, None)
}

/// [`wall_with_lens`] with every reading weighed by its own error, across and down, instead of
/// by its band: `errors` is the scan's `cam2proj-error.png` (see [`crate::reading_error`]). A
/// scan without one (`None`, or an empty picture) gives exactly the wall [`wall_with_lens`]
/// does.
pub fn wall_with_errors(
    corr: &Correspondence,
    lens: Option<&LensDistortion>,
    errors: Option<&Rgba>,
) -> Option<Wall> {
    let errors = errors.filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h));
    let lens = lens.filter(|l| !l.is_identity()).copied();
    if corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let clean = corr.clean();
    let tolerance = f64::from(clean.proj_w.max(clean.proj_h)) * ON_WALL;
    let step = (clean.cam_w / GRID).max(1);
    let (gw, gh) = (
        clean.cam_w.div_ceil(step) as usize,
        clean.cam_h.div_ceil(step) as usize,
    );
    // Nine readings a cell (a 3 by 3 of its pixels), so one misread pixel does not blank it.
    let offsets = [
        step / 6,
        step / 2,
        (step * 5 / 6).min(step.saturating_sub(1)),
    ];
    let mut readings: Vec<Vec<CellReading>> = vec![Vec::new(); gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            for oy in offsets {
                for ox in offsets {
                    let x = (gx as u32 * step + ox).min(clean.cam_w - 1);
                    let y = (gy as u32 * step + oy).min(clean.cam_h - 1);
                    let i = y as usize * clean.cam_w as usize + x as usize;
                    if let (Some(p), Some(trust)) = (
                        clean.get(x, y),
                        reading_error::trust_at(errors, &clean, i, tolerance),
                    ) {
                        let rank = if errors.is_some() {
                            1.0 / trust.both().max(1e-12)
                        } else {
                            f64::from(clean.band(i))
                        };
                        let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                        readings[gy * gw + gx].push((c, p, trust, rank));
                    }
                }
            }
        }
    }
    let middles: Vec<CellReading> = readings
        .iter()
        .filter_map(|r| {
            let mid = r.len() / 2;
            r.iter()
                .enumerate()
                .min_by(|(i, a), (j, b)| {
                    (a.3.total_cmp(&b.3)).then(i.abs_diff(mid).cmp(&j.abs_diff(mid)))
                })
                .map(|(_, &item)| item)
        })
        .collect();
    if middles.len() < MIN_SAMPLES {
        return None;
    }
    let every = middles.len().div_ceil(SEARCH_SAMPLES);
    let straight = |c: Vec2| lens.map_or(c, |l| l.undistort(c));
    let (search, trust): (Vec<(Vec2, Vec2)>, Vec<PairTrust>) = middles
        .iter()
        .step_by(every)
        .map(|&(c, p, trust, _)| ((straight(c), p), trust))
        .unzip();
    let settings = RansacSettings {
        threshold: tolerance,
        iterations: 400,
        seed: 7,
    };
    let (map, _) = homography::ransac_trusted(&search, &trust, &settings)?;
    let (cells, off) = classify_wall_cells(&readings, &map, lens, gw, gh);
    Some(Wall {
        map,
        lens,
        step,
        size: (gw, gh),
        cells,
        off,
    })
}

/// Finds the largest rectangle of `aspect` (width over height), upright in the camera's
/// picture, on the main flat wall of a scan. `None` when the scan is too sparse or has no
/// flat wall big enough.
pub fn straight(corr: &Correspondence, aspect: f64, cover: Cover) -> Option<Screen> {
    straight_with_lens(corr, aspect, cover, None)
}

/// [`straight`] through a camera whose `lens` bends its picture (see [`wall_with_lens`]).
pub fn straight_with_lens(
    corr: &Correspondence,
    aspect: f64,
    cover: Cover,
    lens: Option<&LensDistortion>,
) -> Option<Screen> {
    if !(aspect.is_finite() && aspect > 0.0) {
        return None;
    }
    let wall = wall_with_lens(corr, lens)?;
    let (gw, gh) = wall.size;
    let step = f64::from(wall.step);
    let (pw, ph) = (f64::from(corr.proj_w), f64::from(corr.proj_h));
    let usable: Vec<bool> = match cover {
        Cover::ClearWall => wall.cells.iter().map(|c| *c == Cell::Wall).collect(),
        // Wherever the wall's plane, carried on behind whatever stands in front of it, is
        // inside the projector's picture.
        Cover::Picture => (0..gw * gh)
            .map(|i| {
                let c = Vec2::new(
                    ((i % gw) as f64 + 0.5) * step,
                    ((i / gw) as f64 + 0.5) * step,
                );
                wall.to_projector(c)
                    .is_some_and(|p| (0.0..=pw).contains(&p.x) && (0.0..=ph).contains(&p.y))
            })
            .collect(),
    };
    let (x0, y0, cw, ch) = largest_rectangle(&usable, gw, gh, aspect)?;
    if ch < MIN_CELLS {
        return None;
    }
    // Half a cell in from the outermost cells' edges, so the corners sit on scanned wall.
    let inset = step * 0.5;
    let (left, top) = (x0 as f64 * step + inset, y0 as f64 * step + inset);
    let (right, bottom) = (
        (x0 + cw) as f64 * step - inset,
        (y0 + ch) as f64 * step - inset,
    );
    let corner = |x: f64, y: f64| {
        wall.to_projector(Vec2::new(x, y))
            .filter(|p| p.is_finite())
            .map(|p| Vec2::new(p.x.clamp(0.0, pw), p.y.clamp(0.0, ph)))
    };
    Some(Screen {
        corners: [
            corner(left, top)?,
            corner(right, top)?,
            corner(right, bottom)?,
            corner(left, bottom)?,
        ],
        in_camera: [left, top, right, bottom],
    })
}

/// Joins to the wall each short run of unread cells that has wall at both ends, along rows and
/// then columns. A run that touches something off the wall, or the edge of the picture, stays
/// unread: only the wall itself is carried across a gap.
fn bridge(cells: &mut [Cell], w: usize, h: usize) {
    let line = |index: &dyn Fn(usize) -> usize, len: usize, cells: &mut [Cell]| {
        let mut i = 0;
        while i < len {
            if cells[index(i)] != Cell::Unread {
                i += 1;
                continue;
            }
            let start = i;
            while i < len && cells[index(i)] == Cell::Unread {
                i += 1;
            }
            let walled = start > 0
                && i < len
                && cells[index(start - 1)] == Cell::Wall
                && cells[index(i)] == Cell::Wall;
            if walled && i - start <= BRIDGE {
                for j in start..i {
                    cells[index(j)] = Cell::Wall;
                }
            }
        }
    };
    for y in 0..h {
        line(&|x| y * w + x, w, cells);
    }
    for x in 0..w {
        line(&|y| y * w + x, h, cells);
    }
}

/// The largest `aspect` rectangle of whole cells inside the mask: left, top, width, height.
/// Of all the places the largest one fits, the middle one.
fn largest_rectangle(
    mask: &[bool],
    w: usize,
    h: usize,
    aspect: f64,
) -> Option<(usize, usize, usize, usize)> {
    // Summed-area table: how many wall cells lie above and left of each corner.
    let mut sum = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h {
        for x in 0..w {
            sum[(y + 1) * (w + 1) + x + 1] =
                u32::from(mask[y * w + x]) + sum[y * (w + 1) + x + 1] + sum[(y + 1) * (w + 1) + x]
                    - sum[y * (w + 1) + x];
        }
    }
    let inside = |x: usize, y: usize, cw: usize, ch: usize| {
        let at = |x: usize, y: usize| sum[y * (w + 1) + x];
        at(x + cw, y + ch) + at(x, y) - at(x + cw, y) - at(x, y + ch)
    };
    let width_for = |ch: usize| ((ch as f64 * aspect).round() as usize).max(1);
    let places = |ch: usize| {
        let cw = width_for(ch);
        let mut found = Vec::new();
        if cw > w || ch > h {
            return found;
        }
        for y in 0..=h - ch {
            for x in 0..=w - cw {
                if inside(x, y, cw, ch) as usize == cw * ch {
                    found.push((x, y));
                }
            }
        }
        found
    };
    // A smaller rectangle fits wherever a larger one does, so the largest is a bisection away.
    let (mut lo, mut hi) = (0usize, h);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if places(mid).is_empty() {
            hi = mid - 1;
        } else {
            lo = mid;
        }
    }
    if lo == 0 {
        return None;
    }
    let found = places(lo);
    let n = found.len() as f64;
    let (mx, my) = found.iter().fold((0.0, 0.0), |(sx, sy), &(x, y)| {
        (sx + x as f64 / n, sy + y as f64 / n)
    });
    let (x, y) = found.into_iter().min_by(|a, b| {
        let d = |p: &(usize, usize)| (p.0 as f64 - mx).powi(2) + (p.1 as f64 - my).powi(2);
        d(a).total_cmp(&d(b))
    })?;
    Some((x, y, width_for(lo), lo))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const CW: u32 = 320;
    const CH: u32 = 180;
    const PW: u32 = 640;
    const PH: u32 = 360;

    /// A projector aimed at the wall from the side: its picture is a leaning trapezoid in the
    /// camera's view.
    fn leaning() -> Homography {
        let projector = [
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::from(PW), 0.0),
            Vec2::new(f64::from(PW), f64::from(PH)),
            Vec2::new(0.0, f64::from(PH)),
        ];
        let in_camera = [
            Vec2::new(40.0, 30.0),
            Vec2::new(290.0, 12.0),
            Vec2::new(300.0, 170.0),
            Vec2::new(30.0, 140.0),
        ];
        Homography::from_points(in_camera, projector).unwrap()
    }

    /// What a scan of that wall decodes; `blocked(x, y)` marks camera pixels where something
    /// stands in front of the wall (it reads as projector pixels well off the wall's plane).
    fn scan(blocked: impl Fn(u32, u32) -> bool) -> Correspondence {
        let wall = leaning();
        let mut proj = Vec::new();
        for y in 0..CH {
            for x in 0..CW {
                let p = wall
                    .map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
                    .unwrap();
                let seen =
                    (0.0..f64::from(PW)).contains(&p.x) && (0.0..f64::from(PH)).contains(&p.y);
                proj.push(if !seen {
                    [f32::NAN, f32::NAN]
                } else if blocked(x, y) {
                    [(p.x * 0.8 + 20.0) as f32, (p.y * 0.8 + 30.0) as f32]
                } else {
                    // A little scan noise.
                    let n = ((x * 7 + y * 13) % 5) as f32 * 0.4 - 0.8;
                    [p.x as f32 + n, p.y as f32 - n]
                });
            }
        }
        Correspondence {
            cam_w: CW,
            cam_h: CH,
            proj_w: PW,
            proj_h: PH,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        }
    }

    fn assert_upright(s: &Screen, aspect: f64) {
        let wall = leaning();
        let [l, t, r, b] = s.in_camera;
        assert!(
            ((r - l) / (b - t) - aspect).abs() < 0.08,
            "aspect {}",
            (r - l) / (b - t)
        );
        // Each projector corner lands, in the camera's picture, on the rectangle's corner.
        for (corner, want) in s.corners.iter().zip([(l, t), (r, t), (r, b), (l, b)]) {
            let seen = wall.unmap(*corner).unwrap();
            assert!(
                seen.distance(Vec2::new(want.0, want.1)) < 1.5,
                "{seen:?} should be {want:?}"
            );
        }
    }

    #[test]
    fn a_leaning_projection_gets_an_upright_screen() {
        let s = straight(&scan(|_, _| false), 16.0 / 9.0, Cover::ClearWall).unwrap();
        assert_upright(&s, 16.0 / 9.0);
        let [l, t, r, b] = s.in_camera;
        // It uses most of what the trapezoid allows (about 250 x 130 camera pixels at best).
        assert!(r - l > 180.0 && b - t > 100.0, "{:?}", s.in_camera);
        // The projector corners are no rectangle: that is the keystone it corrects.
        let top = s.corners[1].x - s.corners[0].x;
        let bottom = s.corners[2].x - s.corners[3].x;
        assert!((top - bottom).abs() > 10.0, "{top} against {bottom}");
        // A square fits too, and is a square.
        assert_upright(
            &straight(&scan(|_, _| false), 1.0, Cover::ClearWall).unwrap(),
            1.0,
        );
    }

    #[test]
    fn the_screen_keeps_clear_of_whatever_stands_in_front_of_the_wall() {
        // A chair in the lower middle of the picture.
        let chair = |x: u32, y: u32| (130..200).contains(&x) && y >= 100;
        let s = straight(&scan(chair), 16.0 / 9.0, Cover::ClearWall).unwrap();
        assert_upright(&s, 16.0 / 9.0);
        let [l, t, r, b] = s.in_camera;
        let overlaps = l < 200.0 && r > 130.0 && b > 100.0;
        assert!(!overlaps, "{:?} runs over the chair", s.in_camera);
        assert!(t >= 12.0);
        // The whole picture squared up takes no notice of the chair, and is as big as with
        // no chair at all.
        let picture = straight(&scan(chair), 16.0 / 9.0, Cover::Picture).unwrap();
        assert_upright(&picture, 16.0 / 9.0);
        let bare = straight(&scan(|_, _| false), 16.0 / 9.0, Cover::Picture).unwrap();
        assert_eq!(picture.in_camera, bare.in_camera);
        let [pl, _, pr, pb] = picture.in_camera;
        assert!(
            pl < 200.0 && pr > 130.0 && pb > 100.0,
            "it covers the chair"
        );
        assert!(pr - pl > r - l);
    }

    #[test]
    fn thin_unread_gaps_are_wall_but_a_gap_beside_an_object_is_not() {
        use Cell::{Off, Unread, Wall};
        let mut row = vec![
            Wall, Unread, Unread, Wall, Unread, Off, Unread, Wall, Unread,
        ];
        bridge(&mut row, 9, 1);
        assert_eq!(
            row,
            vec![Wall, Wall, Wall, Wall, Unread, Off, Unread, Wall, Unread]
        );
        // Too long a gap is not assumed to be wall.
        let mut long = vec![Unread; BRIDGE + 3];
        long[0] = Wall;
        long[BRIDGE + 2] = Wall;
        bridge(&mut long, BRIDGE + 3, 1);
        assert_eq!(long[1], Unread);
        // Columns are bridged as well as rows.
        let mut column = vec![Wall, Unread, Wall];
        bridge(&mut column, 1, 3);
        assert_eq!(column, vec![Wall, Wall, Wall]);
    }

    #[test]
    fn pinholes_do_not_shrink_it_and_too_little_wall_gives_none() {
        let whole = straight(&scan(|_, _| false), 16.0 / 9.0, Cover::ClearWall).unwrap();
        // Scattered unread pixels, the way a real scan has them.
        let mut holed = scan(|_, _| false);
        for y in (5..CH).step_by(17) {
            for x in (3..CW).step_by(23) {
                holed.proj[(y * CW + x) as usize] = [f32::NAN, f32::NAN];
            }
        }
        let s = straight(&holed, 16.0 / 9.0, Cover::ClearWall).unwrap();
        let (a, b) = (whole.in_camera, s.in_camera);
        assert!(
            ((b[2] - b[0]) - (a[2] - a[0])).abs() <= 8.0,
            "{a:?} became {b:?}"
        );
        // Nothing scanned, or a nonsense shape: no screen.
        let mut empty = scan(|_, _| false);
        empty.proj.fill([f32::NAN, f32::NAN]);
        assert!(straight(&empty, 16.0 / 9.0, Cover::Picture).is_none());
        assert!(straight(&whole_scan_of_size_zero(), 16.0 / 9.0, Cover::Picture).is_none());
        assert!(straight(&scan(|_, _| false), 0.0, Cover::Picture).is_none());
        assert!(straight(&scan(|_, _| false), f64::NAN, Cover::ClearWall).is_none());
    }

    #[test]
    fn a_wide_angle_camera_s_wall_is_one_plane_once_straightened() {
        // The leaning wall seen through a lens that bends it (barrel distortion).
        let lens = LensDistortion {
            k1: -0.25,
            k2: 0.05,
            cx: f64::from(CW) * 0.5,
            cy: f64::from(CH) * 0.5,
            scale: f64::from(CW.max(CH)) * 0.5,
        };
        let plane = leaning();
        let mut proj = Vec::new();
        for y in 0..CH {
            for x in 0..CW {
                let c = lens.undistort(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                proj.push(match plane.map(c) {
                    Some(p)
                        if (0.0..f64::from(PW)).contains(&p.x)
                            && (0.0..f64::from(PH)).contains(&p.y) =>
                    {
                        [p.x as f32, p.y as f32]
                    }
                    _ => [f32::NAN, f32::NAN],
                });
            }
        }
        let corr = Correspondence {
            cam_w: CW,
            cam_h: CH,
            proj_w: PW,
            proj_h: PH,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        let off = |w: &Wall| w.cells.iter().filter(|c| **c == Cell::Off).count();
        let bent = wall(&corr).unwrap();
        let straightened = wall_with_lens(&corr, Some(&lens)).unwrap();
        assert!(bent.lens.is_none());
        assert_eq!(straightened.lens, Some(lens));
        // Bent, the far parts of the flat wall read as standing off it; straightened, none do.
        assert!(
            off(&bent) > 0,
            "the bend should push some of the wall off its plane"
        );
        assert_eq!(off(&straightened), 0);
        // The camera's own pixel goes to the projector pixel the scan read there.
        let p = straightened.to_projector(Vec2::new(100.5, 70.5)).unwrap();
        assert!(p.distance(corr.get(100, 70).unwrap()) < 1.0, "{p:?}");
        // A lens that bends nothing is no lens.
        let none = LensDistortion::identity(CW, CH);
        assert!(wall_with_lens(&corr, Some(&none)).unwrap().lens.is_none());
        assert!(straight_with_lens(&corr, 16.0 / 9.0, Cover::ClearWall, Some(&lens)).is_some());
    }

    fn whole_scan_of_size_zero() -> Correspondence {
        Correspondence {
            cam_w: 0,
            cam_h: 0,
            proj_w: PW,
            proj_h: PH,
            proj: Vec::new(),
            confidence: Vec::new(),
            band: Vec::new(),
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn one_pixel_checker_roundtrip_has_zero_half_pixel_offset_across_invert_screen_and_lens() {
        let (cw, ch, pw, ph) = (128u32, 96u32, 64u32, 48u32);
        let wall_in_cam = [
            Vec2::new(10.0, 8.0),
            Vec2::new(118.0, 6.0),
            Vec2::new(120.0, 90.0),
            Vec2::new(8.0, 86.0),
        ];
        let proj_corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ];
        let Ok(ideal) = Homography::from_points(wall_in_cam, proj_corners) else {
            panic!("valid quad");
        };
        let true_lens = LensDistortion {
            k1: -0.20,
            k2: 0.04,
            cx: f64::from(cw) * 0.5,
            cy: f64::from(ch) * 0.5,
            scale: f64::from(cw.max(ch)) * 0.5,
        };
        let code = crate::graycode::GrayCode::new(pw, ph);
        let mut dec = crate::graycode::Decoder::new(&code, cw, ch);
        for (idx, frame) in code.frames().iter().enumerate() {
            let pat = code.render(frame);
            let photo = crate::Gray::from_fn(cw, ch, |x, y| {
                let c_obs = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let Some(p) = ideal.map(true_lens.undistort(c_obs)) else {
                    return 10;
                };
                if p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(pw) && p.y < f64::from(ph) {
                    let v = pat.get(p.x.floor() as u32, p.y.floor() as u32);
                    if v > 127 {
                        220
                    } else {
                        20
                    }
                } else {
                    10
                }
            });
            dec.add(idx, &photo);
        }
        let scan = dec.finish(&crate::graycode::DecodeSettings::default());
        let corr = &scan.correspondence;
        let map = corr.invert();
        let Some(lens_fit) = crate::lens::fit_from_scan(corr) else {
            panic!("lens fit should succeed");
        };
        let Some(exact_wall) = wall_with_lens(corr, Some(&true_lens)) else {
            panic!("exact-lens wall fit should succeed");
        };
        let Some(wall) = wall_with_lens(corr, Some(&lens_fit.lens)) else {
            panic!("wall fit should succeed");
        };

        // 1-pixel checker roundtrip through invert + sample, exact-lens wall, and fitted-lens wall.
        let mut checked = 0usize;
        let mut invert_matches = 0usize;
        let mut exact_matches = 0usize;
        let mut exact_sum_dx = 0.0_f64;
        let mut exact_sum_dy = 0.0_f64;
        let mut wall_matches = 0usize;
        let mut wall_sum_dx = 0.0_f64;
        let mut wall_sum_dy = 0.0_f64;
        for py in 6..(ph - 6) {
            for px in 6..(pw - 6) {
                let want_bit = (px ^ py) & 1;
                let p_center = Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);

                let Some(cam_inv) = map.sample(p_center) else {
                    continue;
                };
                let Some(p_inv) = corr.sample(cam_inv) else {
                    continue;
                };
                if ((p_inv.x.floor() as u32) ^ (p_inv.y.floor() as u32)) & 1 == want_bit {
                    invert_matches += 1;
                }

                let Some(exact_u) = exact_wall.map.unmap(p_center) else {
                    panic!("exact unmap failed");
                };
                let Some(p_exact) = ideal.map(exact_u) else {
                    panic!("exact ideal map failed");
                };
                exact_sum_dx += p_exact.x - p_center.x;
                exact_sum_dy += p_exact.y - p_center.y;
                if ((p_exact.x.floor() as u32) ^ (p_exact.y.floor() as u32)) & 1 == want_bit {
                    exact_matches += 1;
                }

                let Some(cam_u) = wall.map.unmap(p_center) else {
                    panic!("unmap failed");
                };
                let cam_obs = lens_fit.lens.distort(cam_u);
                let Some(p_true) = ideal.map(true_lens.undistort(cam_obs)) else {
                    panic!("ideal map failed");
                };
                wall_sum_dx += p_true.x - p_center.x;
                wall_sum_dy += p_true.y - p_center.y;
                if ((p_true.x.floor() as u32) ^ (p_true.y.floor() as u32)) & 1 == want_bit {
                    wall_matches += 1;
                }
                checked += 1;
            }
        }
        assert!(checked > 1000);
        let exact_dx = exact_sum_dx / checked as f64;
        let exact_dy = exact_sum_dy / checked as f64;
        assert!(
            exact_dx.abs() < 0.08 && exact_dy.abs() < 0.08,
            "exact-lens mean signed offset ({exact_dx}, {exact_dy}) should be near 0"
        );
        let mean_dx = wall_sum_dx / checked as f64;
        let mean_dy = wall_sum_dy / checked as f64;
        assert!(
            mean_dx.abs() < 0.20 && mean_dy.abs() < 0.20,
            "fitted-lens mean signed offset ({mean_dx}, {mean_dy}) should stay far below 0.5 px"
        );
        assert!(
            invert_matches * 100 >= checked * 95,
            "invert 1-px checker matched {invert_matches}/{checked}"
        );
        assert!(
            exact_matches * 100 >= checked * 95,
            "exact-lens 1-px checker matched {exact_matches}/{checked}"
        );
        assert!(
            wall_matches * 100 >= checked * 95,
            "wall+lens 1-px checker matched {wall_matches}/{checked}"
        );
    }
}
