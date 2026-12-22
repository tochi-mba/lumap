//! The practice room every film of the Shelf is shot in: a drawn wall with a door, shelves, a
//! cabinet and a lamp, somebody walking through, and one projector. Always the same camera and
//! the same light, so two films can be compared. Nobody's room and nobody's face.
//!
//! Where the projector's light lands, the room is the one
//! [`lumap_session::room_stage::Stage`] scans, so an effect finds the very shelves it is seen
//! on. The door, the floor and the lamp stand outside that light.

use lumap_render::software::{from_light, to_light};
use lumap_session::room_stage::furnished;
use lumap_sources::Frame;
use lumap_vision::testroom::{Block, DrawnRoom, Ellipsoid, Person, Pinhole, P3};

/// The camera: where it stands, what it looks at, and how many metres it sees across there.
const CAMERA: P3 = [0.1, 1.35, 4.6];
const LOOKS_AT: P3 = [0.0, 1.25, 0.0];
const ACROSS: f64 = 4.7;
/// Light looked at across and down each pixel, so edges are smooth.
const FINE: u32 = 2;
/// How far to each side the person starts and ends, out of the camera's picture, and how far
/// from the wall they walk, in metres.
const OFF_STAGE: f64 = 2.6;
const WALK_AT: f64 = 0.7;

/// Paints, as shares of red, green and blue light given back.
const WALL: [f32; 3] = [0.64, 0.61, 0.56];
const FLOOR: [f32; 3] = [0.16, 0.10, 0.06];
const DOOR: [f32; 3] = [0.30, 0.27, 0.24];
const WOOD: [f32; 3] = [1.0, 0.82, 0.62];
/// Evening: the room without its lamp or its projector.
const EVENING: [f32; 3] = [0.030, 0.034, 0.045];
/// The lamp: where, and how strong, warm and dim enough that the show is what is seen.
const LAMP: P3 = [1.80, 1.60, 0.35];
const LAMP_LIGHT: [f32; 3] = [0.035, 0.021, 0.010];

/// A picture in amounts of light, 0 to 1, rows top to bottom.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    light: Vec<[f32; 3]>,
}

impl Picture {
    /// What a projector throws for `frame`: see-through is dark.
    pub(crate) fn of(frame: &Frame) -> Self {
        let table: Vec<f32> = (0..=255u8)
            .map(|c| to_light(f64::from(c) / 255.0) as f32)
            .collect();
        let light = frame
            .rgba
            .chunks_exact(4)
            .map(|p| [0, 1, 2].map(|c| table[usize::from(p[c]) * usize::from(p[3]) / 255]))
            .collect();
        Self {
            width: frame.width,
            height: frame.height,
            light,
        }
    }

    /// The light at a pixel, held to the edge.
    pub(crate) fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let x = x.min(self.width as usize - 1);
        let y = y.min(self.height as usize - 1);
        self.light[y * self.width as usize + x]
    }

    /// The light at `u` across and `v` down, both 0 to 1, between the four nearest pixels.
    fn between(&self, u: f32, v: f32) -> [f32; 3] {
        let x = (u * self.width as f32 - 0.5).max(0.0);
        let y = (v * self.height as f32 - 0.5).max(0.0);
        let (left, top) = (x as usize, y as usize);
        let (a, b) = (x - left as f32, y - top as f32);
        let corners = [
            (self.at(left, top), (1.0 - a) * (1.0 - b)),
            (self.at(left + 1, top), a * (1.0 - b)),
            (self.at(left, top + 1), (1.0 - a) * b),
            (self.at(left + 1, top + 1), a * b),
        ];
        [0, 1, 2].map(|c| corners.iter().map(|(p, share)| p[c] * share).sum())
    }

    /// `share` of `other` and the rest of this one. Both are the same size.
    pub(crate) fn mixed(&self, other: &Self, share: f32) -> Self {
        let light = self
            .light
            .iter()
            .zip(&other.light)
            .map(|(a, b)| [0, 1, 2].map(|c| a[c] * (1.0 - share) + b[c] * share))
            .collect();
        Self { light, ..*self }
    }
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P3, b: P3, s: f64) -> P3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: P3) -> P3 {
    let long = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / long)
}

/// A box in the room, its paint, and how much light it gives by itself.
struct Thing {
    lo: P3,
    hi: P3,
    paint: [f32; 3],
    glow: [f32; 3],
}

/// Where the ray `from + t * dir` enters a box in front of it: `t`, and the way that side faces.
fn enters(lo: P3, hi: P3, from: P3, dir: P3) -> Option<(f64, P3)> {
    let (mut near, mut far, mut faces) = (f64::MIN, f64::MAX, [0.0; 3]);
    for k in 0..3 {
        if dir[k].abs() < 1e-12 {
            if from[k] < lo[k] || from[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[k] - from[k]) / dir[k], (hi[k] - from[k]) / dir[k]);
        if a.min(b) > near {
            near = a.min(b);
            faces = [0.0; 3];
            faces[k] = -dir[k].signum();
        }
        far = far.min(a.max(b));
    }
    (near <= far && near > 1e-6).then_some((near, faces))
}

/// Where the ray `from + t * dir` meets a body part in front of it: `t`, and the way it faces.
fn meets(e: &Ellipsoid, from: P3, dir: P3) -> Option<(f64, P3)> {
    let round = |v: P3| [0, 1, 2].map(|k| v[k] / e.radii[k]);
    let (o, d) = (round(sub(from, e.center)), round(dir));
    let (a, b, c) = (dot(d, d), dot(o, d), dot(o, o) - 1.0);
    let inside = b * b - a * c;
    if inside < 0.0 || a < 1e-12 {
        return None;
    }
    let t = (-b - inside.sqrt()) / a;
    (t > 1e-6).then(|| (t, unit(round(round(sub(add(from, dir, t), e.center))))))
}

/// The things of the room, front to back in no order.
fn things(room: &DrawnRoom) -> Vec<Thing> {
    let wooden = |b: &Block| Thing {
        lo: b.lo,
        hi: b.hi,
        paint: WOOD.map(|c| c * b.tone as f32),
        glow: [0.0; 3],
    };
    let mut out: Vec<Thing> = room.blocks.iter().map(wooden).collect();
    let mut put = |lo: P3, hi: P3, paint: [f32; 3], glow: [f32; 3]| {
        out.push(Thing {
            lo,
            hi,
            paint,
            glow,
        });
    };
    let dark = [0.0; 3];
    // The door, its frame and its handle, left of the projector's light.
    put([-2.32, 0.0, 0.0], [-1.62, 1.98, 0.03], DOOR, dark);
    put([-2.40, 0.0, 0.0], [-2.32, 2.06, 0.07], WALL, dark);
    put([-1.62, 0.0, 0.0], [-1.54, 2.06, 0.07], WALL, dark);
    put([-2.32, 1.98, 0.0], [-1.62, 2.06, 0.07], WALL, dark);
    put([-1.72, 0.98, 0.03], [-1.68, 1.10, 0.09], [0.7; 3], dark);
    // The lamp: a foot, a pole and a lit shade, right of it.
    let [x, y, z] = LAMP;
    let iron = [0.05; 3];
    put(
        [x - 0.13, 0.0, z - 0.13],
        [x + 0.13, 0.03, z + 0.13],
        iron,
        dark,
    );
    put(
        [x - 0.012, 0.0, z - 0.012],
        [x + 0.012, y, z + 0.012],
        iron,
        dark,
    );
    put(
        [x - 0.14, y - 0.12, z - 0.14],
        [x + 0.14, y + 0.14, z + 0.14],
        [0.6; 3],
        [0.62, 0.36, 0.16],
    );
    out
}

/// One point the camera sees while nobody is in the way.
#[derive(Clone, Copy, Default)]
struct Spot {
    at: [f32; 3],
    /// Its light without the projector.
    dim: [f32; 3],
    /// What it gives back of the projector's light, and where in the projector's picture that
    /// comes from. All 0 where the projector does not reach.
    back: [f32; 3],
    from: [f32; 2],
}

/// The room, looked at once; each picture of a film is then quick.
pub(crate) struct Room {
    size: (u32, u32),
    projector: Pinhole,
    spots: Vec<Spot>,
}

impl Room {
    /// The practice room as the camera sees it in a picture `width` by `height`.
    pub(crate) fn new(width: u32, height: u32) -> Self {
        let drawn = furnished();
        let things = things(&drawn);
        let forward = unit(sub(LOOKS_AT, CAMERA));
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let across = width * FINE;
        // How far to the side a ray goes for one of the fine pixels, a metre ahead.
        let away = sub(LOOKS_AT, CAMERA);
        let step = ACROSS / dot(away, away).sqrt() / f64::from(across);
        let ray = |x: u32, y: u32| {
            let sideways = (f64::from(x) + 0.5 - f64::from(across) / 2.0) * step;
            let upwards = (f64::from(height * FINE) / 2.0 - f64::from(y) - 0.5) * step;
            add(add(forward, right, sideways), up, upwards)
        };
        let mut spots = vec![Spot::default(); (across * height * FINE) as usize];
        let row = across as usize;
        let rows = (height * FINE).div_ceil(4);
        std::thread::scope(|scope| {
            for (part, band) in (0u32..).zip(spots.chunks_mut(row * rows as usize)) {
                let (ray, things, drawn) = (&ray, &things, &drawn);
                scope.spawn(move || {
                    for (i, spot) in (0u32..).zip(band) {
                        let dir = ray(i % across, part * rows + i / across);
                        *spot = look(things, drawn, dir);
                    }
                });
            }
        });
        Self {
            size: (width, height),
            projector: drawn.projector,
            spots,
        }
    }

    /// The room at `seconds` into a film `long` seconds, with the projector throwing `show`.
    /// The person is out of sight when it starts and when it ends.
    pub(crate) fn picture(&self, show: &Picture, seconds: f64, long: f64) -> Frame {
        let floor = |x: f64| [x, 0.0, WALK_AT];
        let person = Person::new(
            1,
            1.72,
            0.22,
            vec![
                (long * 0.2, floor(-OFF_STAGE)),
                (long * 0.8, floor(OFF_STAGE)),
            ],
        );
        let body = person.ellipsoids_at(seconds);
        // A box round the whole body, to pass over most of the room quickly.
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for part in &body {
            for k in 0..3 {
                lo[k] = lo[k].min(part.center[k] - part.radii[k]);
                hi[k] = hi[k].max(part.center[k] + part.radii[k]);
            }
        }
        // The nearest part of the body between two places, how far along, and how it faces.
        let between = |from: P3, to: P3| {
            let dir = sub(to, from);
            enters(lo, hi, from, dir).filter(|(t, _)| *t < 1.0)?;
            body.iter()
                .filter_map(|part| meets(part, from, dir).map(|(t, n)| (t, n, part.tone)))
                .filter(|(t, _, _)| *t < 1.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(t, n, tone)| (add(from, dir, t), n, tone as f32))
        };
        let light = |spot: &Spot| -> [f32; 3] {
            let at = spot.at.map(f64::from);
            if let Some((skin, faces, tone)) = between(CAMERA, at) {
                let dim = ambient(skin, faces);
                let back = reach(&self.projector, skin, faces);
                return [0, 1, 2].map(|c| {
                    let beam = back.map_or(0.0, |(share, [u, v])| share * show.between(u, v)[c]);
                    tone * (dim[c] + beam)
                });
            }
            if spot.back[0] <= 0.0 || between(self.projector.at, at).is_some() {
                return spot.dim;
            }
            let beam = show.between(spot.from[0], spot.from[1]);
            [0, 1, 2].map(|c| spot.dim[c] + spot.back[c] * beam[c])
        };
        let across = self.size.0 * FINE;
        Frame::from_fn_scoped(self.size.0, self.size.1, |x, y| {
            let mut sum = [0.0f32; 3];
            for i in 0..FINE * FINE {
                let (fx, fy) = (x * FINE + i % FINE, y * FINE + i / FINE);
                let one = light(&self.spots[(fy * across + fx) as usize]);
                for c in 0..3 {
                    // Each held to what a camera takes, so a bright edge is still smooth.
                    sum[c] += one[c].min(1.0) / (FINE * FINE) as f32;
                }
            }
            let [r, g, b] = sum.map(|v| (from_light(f64::from(v)) * 255.0).round() as u8);
            [r, g, b, 255]
        })
    }
}

/// The light at a place that faces `faces`, without the projector.
fn ambient(at: P3, faces: P3) -> [f32; 3] {
    let open = (0.65 + 0.35 * dot(faces, unit([0.2, 0.8, 0.6]))) as f32;
    let to = sub(LAMP, at);
    // The lamp is a shade 28 cm wide, not a point: it never gets endlessly bright beside it.
    let warm = (dot(faces, unit(to)).max(0.0) / (dot(to, to) + 0.1)) as f32;
    [0, 1, 2].map(|c| EVENING[c] * open + LAMP_LIGHT[c] * warm)
}

/// How squarely the projector's light lands on a place that faces `faces`, and where in its
/// picture (0 to 1 across and down) that light comes from. `None` outside its picture.
fn reach(projector: &Pinhole, at: P3, faces: P3) -> Option<(f32, [f32; 2])> {
    let square = dot(faces, unit(sub(projector.at, at)));
    let pixel = projector.pixel(at).filter(|_| square > 0.02)?;
    let u = pixel.x / f64::from(projector.size.0);
    let v = pixel.y / f64::from(projector.size.1);
    ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v))
        .then_some((square as f32, [u as f32, v as f32]))
}

/// What the camera sees along `dir` with nobody in the room.
fn look(things: &[Thing], room: &DrawnRoom, dir: P3) -> Spot {
    // The wall is z = 0 and the floor y = 0; whichever is nearer along the ray.
    let ahead = |k: usize| {
        if dir[k] < 0.0 {
            -CAMERA[k] / dir[k]
        } else {
            f64::MAX
        }
    };
    let (mut t, mut faces, mut paint, mut glow) = if ahead(1) < ahead(2) {
        (ahead(1), [0.0, 1.0, 0.0], FLOOR, [0.0; 3])
    } else {
        let at = add(CAMERA, dir, ahead(2));
        let stripe = room.paint.iter().find(|p| {
            let [left, bottom, right, top] = p.area;
            (left..right).contains(&at[0]) && (bottom..top).contains(&at[1])
        });
        let tone = stripe.map_or(1.0, |p| p.tone as f32);
        (ahead(2), [0.0, 0.0, 1.0], WALL.map(|c| c * tone), [0.0; 3])
    };
    for thing in things {
        if let Some((near, side)) = enters(thing.lo, thing.hi, CAMERA, dir) {
            if near < t {
                (t, faces, paint, glow) = (near, side, thing.paint, thing.glow);
            }
        }
    }
    let at = add(CAMERA, dir, t);
    // A little off the surface, so it does not shade itself.
    let off = add(at, faces, 1e-4);
    let to = sub(room.projector.at, off);
    let open = things
        .iter()
        .all(|b| enters(b.lo, b.hi, off, to).is_none_or(|(near, _)| near >= 1.0));
    let (share, from) = reach(&room.projector, at, faces)
        .filter(|_| open)
        .unwrap_or_default();
    let dim = ambient(at, faces);
    Spot {
        at: at.map(|v| v as f32),
        dim: [0, 1, 2].map(|c| glow[c] + paint[c] * dim[c]),
        back: paint.map(|c| c * share),
        from,
    }
}
