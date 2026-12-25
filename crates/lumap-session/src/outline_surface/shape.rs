//! The true shape of an outline: a rectangle on the very wall (door, table, shelf) the outline
//! is on, level as the room is level, that holds it, with the outline as its cut-out. A picture
//! on such a surface looks like a true picture, however slanted the wall is to the projector.
//!
//! The scan gives the plane the outline is on as a map from the camera's picture to the
//! projector's (`Ruler::carrier`). How that plane leans comes from the room's long straight
//! edges (`Ruler::facing`). Where either is missing the shape is a guess, and says so.

use super::bounding_quad;
use crate::scan::ScanData;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mask::Mask;
use lumap_core::project::{GuessedShape, ShapeGuess, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::calib::directions::{
    extract_straight_lines, find_face_level, find_face_level_from_lines, find_room_up,
    CameraIntrinsics, Direction3, FacePlane, PhotoLine,
};
use lumap_vision::features::{convex_hull, fit_circle, order_quad, polygon_area};
use lumap_vision::homography::{ransac, ransac_undistorted, RansacSettings};
use lumap_vision::lens::LensDistortion;

/// How far, as a share of the projector's longer side, a reading may sit off a plane it is on.
const ON_PLANE: f64 = 0.006;
/// The share of an outline's readings on one plane for it to be flat.
const FLAT: f64 = 0.6;
/// The share of them on the main wall for it to be part of that.
const ON_WALL: f64 = 0.8;
/// The fewest readings a plane is told from, and about the most looked at.
const LEAST: usize = 12;
const MOST: f64 = 1500.0;
/// How much larger the outline is made to look round a thing that itself read as nothing.
const AROUND: f64 = 1.5;
/// Places looked at along an edge, and how far beside it, camera pixels.
const PLACES: u32 = 12;
const BESIDE: f64 = 4.0;
/// The share of the camera's width that lines on a whole wall are measured against: a short
/// stray one does not say how a wall leans.
const WALL_WIDTH: f64 = 0.25;
/// How far, in degrees, a thing's own upright edges must lean from the room's to be believed.
const LEANS: f64 = 4.0;
/// How far, as a share of the rectangle's diagonal, four corners may be from its own to be it.
const SAME: f64 = 0.01;
/// How far off a circle, as a share of its radius, the corners of a round outline may be.
const ROUND: f64 = 0.04;
/// The fewest corners something round has, and the widest gap between two of them, degrees.
const ROUND_CORNERS: usize = 8;
const ROUND_GAP: f64 = 60.0;
/// From so many corners a round outline is drawn as a smooth rim of [`RIM`].
const SMOOTH: usize = 10;
const RIM: u32 = 48;
/// How far past the picture a corner may land, in pictures.
const FAR: f64 = 1.0;

/// Four corners, what is cut out of them, and whether they are a guess.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shape {
    /// The corners, normalised output coordinates.
    pub quad: Quad,
    /// The outline in the surface's own space; `None` when it is the four corners.
    pub cut: Option<Vec<Vec2>>,
    /// Why the shape is a guess, when it is.
    pub guess: Option<ShapeGuess>,
}

impl Shape {
    /// The shape without a scan: the upright box round `outline` in the projector's picture.
    pub fn boxed(outline: &[Vec2]) -> Option<Self> {
        let (quad, local) = bounding_quad(outline)?;
        Some(Self {
            quad,
            cut: Some(local),
            guess: Some(ShapeGuess::Upright),
        })
    }

    /// The masks that show only what is inside the outline.
    pub fn masks(&self) -> Vec<Mask> {
        self.cut.iter().cloned().map(Mask::window).collect()
    }

    /// What the surface keeps of the guess.
    pub fn guessed(&self) -> Option<GuessedShape> {
        self.guess.map(|why| GuessedShape {
            why,
            corners: self.quad.corners,
        })
    }
}

/// The outline a surface lights, normalised output coordinates: that of a four-corner surface
/// with one window cut in it. `None` for any other.
pub(crate) fn lit_outline(s: &Surface) -> Option<Vec<Vec2>> {
    let WarpKind::Quad(quad) = &s.warp else {
        return None;
    };
    let mut windows = s.masks.iter().filter(|m| !m.subtract);
    let window = windows.next().filter(|m| m.points.len() >= 3)?;
    if windows.next().is_some() {
        return None;
    }
    let to_output = quad.homography().ok()?;
    let place = |p: &Vec2| to_output.map(*p).filter(|q| q.is_finite());
    window.points.iter().map(place).collect()
}

/// The upright box round what a surface cut to an outline lights, which is how the scan's list
/// keeps a thing that has no four corners. `None` for a surface that is not one: its window
/// reaches all four sides.
pub(crate) fn lit_box(s: &Surface) -> Option<[Vec2; 4]> {
    let outline = lit_outline(s)?;
    let window = s.masks.iter().find(|m| !m.subtract)?;
    let (lo, hi) = bounds(&window.points);
    let reaches = lo.x < 0.02 && lo.y < 0.02 && hi.x > 0.98 && hi.y > 0.98;
    reaches
        .then(|| bounding_quad(&outline))
        .flatten()
        .map(|(quad, _)| quad.corners)
}

/// Gives a surface that is a box round an outline the outline's true shape. What it lights stays.
pub(crate) fn make_true(s: &mut Surface, ruler: &Ruler<'_>) {
    let Some(shape) = lit_outline(s).and_then(|outline| ruler.shape(&outline)) else {
        return;
    };
    s.masks = shape.masks();
    s.guessed = shape.guessed();
    s.warp = WarpKind::Quad(shape.quad);
}

/// The plane an outline is on.
struct Carrier {
    /// Straightened camera pixels to projector pixels.
    map: Homography,
    /// It is the scan's main wall.
    main_wall: bool,
}

/// What a scan knows to measure outlines by. Reading the photo's edges takes a moment, so one
/// is made for all the outlines of a scan.
pub(crate) struct Ruler<'a> {
    scan: &'a ScanData,
    lens: Option<LensDistortion>,
    camera: CameraIntrinsics,
    lines: Vec<PhotoLine>,
    up: Option<Direction3>,
}

impl<'a> Ruler<'a> {
    /// Reads the room's long straight edges out of the scan's photo.
    pub fn of(scan: &'a ScanData) -> Self {
        let lens = scan.lens();
        let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
        let camera = CameraIntrinsics::with_lens(w, h, None, lens.as_ref());
        let lines = if (scan.white.width, scan.white.height) == (w, h) {
            extract_straight_lines(&scan.white, lens.as_ref())
        } else {
            Vec::new()
        };
        let up = find_room_up(&lines, &camera);
        Self {
            scan,
            lens,
            camera,
            lines,
            up,
        }
    }

    /// The true shape of `outline` (normalised output coordinates), or the best guess at it.
    /// `None` for fewer than three points.
    pub fn shape(&self, outline: &[Vec2]) -> Option<Shape> {
        self.on_its_plane(outline).or_else(|| Shape::boxed(outline))
    }

    /// The one rectangle round several `places` (outlines in normalised output coordinates), with
    /// nothing cut out of it. `None` when they are not nearly all on one plane.
    pub fn shape_round(&self, places: &[Vec<Vec2>]) -> Option<Shape> {
        let round = convex_hull(&places.concat());
        let carrier = self.carrier(&self.pixels(&round))?;
        let (mut read, mut on) = (0usize, 0usize);
        for place in places {
            for (c, p) in self.readings(&self.pixels(place)) {
                let c = self.lens.map_or(c, |lens| lens.undistort(c));
                let there = carrier.map.map(c);
                read += 1;
                on += usize::from(there.is_some_and(|q| q.distance(p) <= self.tolerance()));
            }
        }
        // The share that makes one outline part of the main wall, asked of all of them together.
        if (on as f64) < ON_WALL * read as f64 {
            return None;
        }
        let shape = self.on_its_plane(&round)?;
        Some(Shape { cut: None, ..shape })
    }

    fn pixels(&self, outline: &[Vec2]) -> Vec<Vec2> {
        let size = self.size();
        outline
            .iter()
            .map(|p| Vec2::new(p.x * size.x, p.y * size.y))
            .collect()
    }

    fn on_its_plane(&self, outline: &[Vec2]) -> Option<Shape> {
        let size = self.size();
        let px = self.pixels(outline);
        let carrier = self.carrier(&px)?;
        let seen: Vec<Vec2> = px
            .iter()
            .map(|p| carrier.map.unmap(*p).filter(|c| c.is_finite()))
            .collect::<Option<_>>()?;
        let (face, measured) = self.facing(&carrier, &seen)?;
        let flat: Vec<Vec2> = seen
            .iter()
            .map(|c| face.project_to_plane(&self.camera, *c))
            .collect::<Option<_>>()?;
        let to_picture = |on_face: Vec2| {
            let c = face.unproject_from_plane(&self.camera, on_face)?;
            let p = carrier.map.map(c).filter(|p| p.is_finite())?;
            Some(Vec2::new(p.x / size.x, p.y / size.y))
        };

        let (corners, rim) = frame(&flat)?;
        let guess = (!measured).then_some(ShapeGuess::AsSeen);
        if let Some(own) = its_own_corners(&flat, &corners, outline) {
            let quad = Quad { corners: own };
            return sound(&quad, outline).then_some(Shape {
                quad,
                cut: None,
                guess,
            });
        }
        let mut placed = [Vec2::ZERO; 4];
        for (to, corner) in placed.iter_mut().zip(corners) {
            *to = to_picture(corner)?;
        }
        // Whichever way up the camera stood, the surface's top is the one of the projector's
        // picture, as it is for every other surface.
        let quad = Quad {
            corners: order_quad(placed),
        };
        if !sound(&quad, outline) {
            return None;
        }
        let lit: Vec<Vec2> = match rim {
            Some(rim) => rim.into_iter().map(to_picture).collect::<Option<_>>()?,
            None => outline.to_vec(),
        };
        let from_output = quad.homography().ok()?;
        let cut = lit
            .into_iter()
            .map(|p| from_output.unmap(p).filter(|q| q.is_finite()))
            .collect::<Option<_>>()?;
        Some(Shape {
            quad,
            cut: Some(cut),
            guess,
        })
    }

    /// The projector's picture in pixels.
    fn size(&self) -> Vec2 {
        Vec2::new(
            f64::from(self.scan.corr.proj_w),
            f64::from(self.scan.corr.proj_h),
        )
    }

    fn tolerance(&self) -> f64 {
        let size = self.size();
        size.x.max(size.y) * ON_PLANE
    }

    /// The plane that carries an outline in projector pixels: the main wall when the readings
    /// inside it say so, else the plane they fit. A thing too dark to read at all is taken to
    /// lie on the main wall when all round it is. This is the one place that decides it.
    fn carrier(&self, px: &[Vec2]) -> Option<Carrier> {
        let near = self.tolerance();
        let on_wall = |readings: &[(Vec2, Vec2)]| {
            let wall = self.scan.wall.as_ref()?;
            let fits = |(c, p): &&(Vec2, Vec2)| {
                wall.to_projector(*c)
                    .is_some_and(|q| q.distance(*p) <= near)
            };
            let on = readings.iter().filter(fits).count();
            let enough = readings.len() >= LEAST && on as f64 >= ON_WALL * readings.len() as f64;
            enough.then_some(Carrier {
                map: wall.map,
                main_wall: true,
            })
        };
        let inside = self.readings(px);
        if let Some(wall) = on_wall(&inside) {
            return Some(wall);
        }
        if inside.len() < LEAST {
            let middle = middle(px);
            let round: Vec<Vec2> = px
                .iter()
                .map(|p| middle + (*p - middle).scale(AROUND))
                .collect();
            return on_wall(&self.readings(&round));
        }
        let settings = RansacSettings {
            threshold: near,
            iterations: 300,
            seed: 13,
        };
        let (map, on) = match &self.lens {
            Some(lens) => ransac_undistorted(&inside, lens, &settings)?,
            None => ransac(&inside, &settings)?,
        };
        let on = on.iter().filter(|fits| **fits).count();
        (on as f64 >= FLAT * inside.len() as f64).then_some(Carrier {
            map,
            main_wall: false,
        })
    }

    /// What the scan read inside an outline in projector pixels: where the camera saw it, and
    /// the projector's pixel.
    fn readings(&self, px: &[Vec2]) -> Vec<(Vec2, Vec2)> {
        let (size, (lo, hi)) = (self.size(), bounds(px));
        let clip = |p: Vec2| Vec2::new(p.x.clamp(0.0, size.x), p.y.clamp(0.0, size.y));
        let (lo, hi) = (clip(lo), clip(hi));
        let step = ((hi.x - lo.x) * (hi.y - lo.y) / MOST).sqrt().max(1.0) as usize;
        let inside = Mask::window(px.to_vec());
        let mut out = Vec::new();
        for y in (lo.y as u32..hi.y as u32).step_by(step) {
            for x in (lo.x as u32..hi.x as u32).step_by(step) {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                if !inside.contains(p) {
                    continue;
                }
                if let Some(c) = self.scan.map.reading(x, y).filter(|c| c.is_finite()) {
                    out.push((c, p));
                }
            }
        }
        out
    }

    /// How the plane of an outline, `seen` in straightened camera pixels, leans in the room, and
    /// whether that was measured. Without edges to tell it is taken to face the camera.
    fn facing(&self, carrier: &Carrier, seen: &[Vec2]) -> Option<(FacePlane, bool)> {
        let camera = &self.camera;
        let at = middle(seen);
        let on: Vec<PhotoLine> = self
            .lines
            .iter()
            .copied()
            .filter(|line| self.lies_on(line, carrier))
            .collect();
        // A door leant on a wall is upright its own way; a wall is upright as the room is.
        let own = (!carrier.main_wall)
            .then(|| find_room_up(&on, camera))
            .flatten()
            .filter(|own| self.up.is_none_or(|room| leans(own, &room)));
        for up in own.iter().chain(&self.up) {
            if let Some(level) = self.level(&on, seen, up) {
                if let Some(face) = FacePlane::from_directions(camera, level.ray, up.ray, at) {
                    return Some((face, true));
                }
            }
        }
        let up = self.up.unwrap_or(CAMERA_UP);
        let level = self
            .level(&on, seen, &up)
            .map_or_else(|| across(up.ray), |level| level.ray);
        FacePlane::from_directions(camera, level, up.ray, at).map(|face| (face, false))
    }

    /// The plane's own level direction: from every long edge on it, else from those in and round
    /// the outline.
    fn level(&self, on: &[PhotoLine], seen: &[Vec2], up: &Direction3) -> Option<Direction3> {
        let (lo, hi) = bounds(seen);
        let width = (hi.x - lo.x).max(1.0);
        let wall = width.max(WALL_WIDTH * f64::from(self.scan.corr.cam_w));
        find_face_level_from_lines(on, wall, up, &self.camera)
            .or_else(|| find_face_level(&self.lines, seen, width, up, &self.camera))
    }

    /// Whether a line of the photo is on the plane: what the scan read just beside it, on one
    /// side at least, fits it.
    fn lies_on(&self, line: &PhotoLine, carrier: &Carrier) -> bool {
        let along = line.along();
        let aside = Vec2::new(-along.y, along.x).scale(BESIDE);
        let (w, h) = (
            f64::from(self.scan.corr.cam_w),
            f64::from(self.scan.corr.cam_h),
        );
        let fits = |c: Vec2| {
            let own = self.lens.map_or(c, |lens| lens.distort(c));
            if !(0.0..w).contains(&own.x) || !(0.0..h).contains(&own.y) {
                return None;
            }
            let read = self.scan.corr.sample(own)?;
            let there = carrier.map.map(c)?;
            Some(there.distance(read) <= self.tolerance())
        };
        let (mut read, mut on) = (0u32, 0u32);
        for i in 0..PLACES {
            let at = line
                .a
                .lerp(line.b, (f64::from(i) + 0.5) / f64::from(PLACES));
            let sides = [fits(at + aside), fits(at - aside)];
            read += u32::from(sides.iter().any(Option::is_some));
            on += u32::from(sides.contains(&Some(true)));
        }
        read * 2 >= PLACES && on * 5 >= read * 4
    }
}

/// Straight up in the camera's picture, for a room that shows no upright edges.
const CAMERA_UP: Direction3 = Direction3 {
    ray: [0.0, -1.0, 0.0],
    error_rad: 0.1,
    cov: [[0.0; 3]; 3],
    inliers: 0,
    total_length: 0.0,
};

/// Whether a thing's own upright edges surely run another way than the room's.
fn leans(own: &Direction3, room: &Direction3) -> bool {
    let along: f64 = own.ray.iter().zip(room.ray).map(|(a, b)| a * b).sum();
    let apart = along.abs().min(1.0).acos();
    apart > LEANS.to_radians().max(3.0 * own.error_rad)
}

/// Level across the camera's picture, square to `up`.
fn across(up: [f64; 3]) -> [f64; 3] {
    [1.0 - up[0] * up[0], -up[0] * up[1], -up[0] * up[2]]
}

fn middle(points: &[Vec2]) -> Vec2 {
    points
        .iter()
        .fold(Vec2::ZERO, |sum, p| sum + *p)
        .scale(1.0 / points.len().max(1) as f64)
}

fn bounds(points: &[Vec2]) -> (Vec2, Vec2) {
    points.iter().fold(
        (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    )
}

/// The level rectangle round points on a plane, and a smooth rim when they are round: then the
/// rectangle is a square.
fn frame(flat: &[Vec2]) -> Option<([Vec2; 4], Option<Vec<Vec2>>)> {
    let round = round(flat);
    let (lo, hi) = round.map_or_else(
        || bounds(flat),
        |(c, r)| (c - Vec2::new(r, r), c + Vec2::new(r, r)),
    );
    if hi.x - lo.x < 1e-9 || hi.y - lo.y < 1e-9 {
        return None;
    }
    let rim = round.filter(|_| flat.len() >= SMOOTH).map(|(c, r)| {
        (0..RIM)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / f64::from(RIM);
                c + Vec2::new(a.cos(), a.sin()).scale(r)
            })
            .collect()
    });
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    Some((corners, rim))
}

/// The circle that points on a plane go all the way round, if they do.
fn round(flat: &[Vec2]) -> Option<(Vec2, f64)> {
    if flat.len() < ROUND_CORNERS {
        return None;
    }
    let (c, r) = fit_circle(flat)?;
    if flat.iter().any(|p| (p.distance(c) - r).abs() > ROUND * r) {
        return None;
    }
    let mut angles: Vec<f64> = flat
        .iter()
        .map(|p| (p.y - c.y).atan2(p.x - c.x).to_degrees())
        .collect();
    angles.sort_by(f64::total_cmp);
    let last = angles[0] + 360.0 - angles[angles.len() - 1];
    let widest = angles.windows(2).map(|w| w[1] - w[0]).fold(last, f64::max);
    (widest <= ROUND_GAP).then_some((c, r))
}

/// The outline's own four corners, in order, when they are the rectangle `corners` already.
fn its_own_corners(flat: &[Vec2], corners: &[Vec2; 4], outline: &[Vec2]) -> Option<[Vec2; 4]> {
    let own: [Vec2; 4] = outline.try_into().ok()?;
    let near = SAME * corners[0].distance(corners[2]);
    corners
        .iter()
        .all(|c| flat.iter().any(|p| p.distance(*c) <= near))
        .then(|| order_quad(own))
}

/// Whether corners make a surface: no fold, near enough to the picture, and round the outline.
fn sound(quad: &Quad, outline: &[Vec2]) -> bool {
    let c = &quad.corners;
    let near = |v: f64| (-FAR..=1.0 + FAR).contains(&v);
    let turns = |i: usize| (c[(i + 1) % 4] - c[i]).cross(c[(i + 2) % 4] - c[(i + 1) % 4]);
    c.iter().all(|p| near(p.x) && near(p.y))
        && (0..4).all(|i| turns(i) > 1e-12)
        && polygon_area(c) >= 0.9 * polygon_area(outline)
        && quad.homography().is_ok()
}
