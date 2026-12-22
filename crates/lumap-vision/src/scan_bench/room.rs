//! A room in metres (x to the right, y up, z out of the wall), made of flat faces, with the
//! projector and the camera in it; and a random one from a number.

use super::{score, Camera, Sizes};
use crate::testroom::{add, cross, dot, sub, unit, P3};
use lumap_core::geom::Vec2;

/// A projector or a camera: a pinhole with a picture that may lean, be squashed, sit off to one
/// side and bend towards its corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// Where it stands.
    pub at: P3,
    right: P3,
    up: P3,
    forward: P3,
    focal: [f64; 2],
    middle: [f64; 2],
    bend: f64,
    /// Its picture, in pixels.
    pub size: (u32, u32),
}

/// How an [`Eye`]'s picture differs from a plain one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oddity {
    /// How far it leans about its own axis: the tangent of half the angle (0.035 is 4 degrees).
    pub lean: f64,
    /// Its height over what it should be.
    pub squash: f64,
    /// How far the lens is shifted, in widths and heights of the picture.
    pub shift: [f64; 2],
    /// The lens bend: how much longer a ray's way from the middle of the picture gets, as a
    /// share, one focal length out.
    pub bend: f64,
}

impl Default for Oddity {
    fn default() -> Self {
        Self {
            lean: 0.0,
            squash: 1.0,
            shift: [0.0; 2],
            bend: 0.0,
        }
    }
}

/// Cosine and sine from the tangent of half the angle, without the system's own `sin`.
fn turn(half: f64) -> (f64, f64) {
    let d = 1.0 + half * half;
    ((1.0 - half * half) / d, 2.0 * half / d)
}

impl Eye {
    /// One at `at` looking at `to`, whose picture is `across` metres wide there.
    #[must_use]
    pub fn new(at: P3, to: P3, across: f64, size: (u32, u32), odd: Oddity) -> Self {
        let gaze = sub(to, at);
        let forward = unit(gaze);
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let (c, s) = turn(odd.lean);
        let mix = |a: P3, b: P3, s: f64| add([a[0] * c, a[1] * c, a[2] * c], b, s);
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let focal = w * dot(gaze, gaze).sqrt() / across.max(1e-6);
        Self {
            at,
            right: mix(right, up, -s),
            up: mix(up, right, s),
            forward,
            focal: [focal, focal * odd.squash],
            middle: [w * (0.5 + odd.shift[0]), h * (0.5 + odd.shift[1])],
            bend: odd.bend,
            size,
        }
    }

    /// The pixel `p` is seen at, whether or not it is inside the picture; `None` behind it.
    #[must_use]
    pub fn pixel(&self, p: P3) -> Option<Vec2> {
        let d = sub(p, self.at);
        let z = dot(d, self.forward);
        if z <= 1e-6 {
            return None;
        }
        let (x, y) = (dot(d, self.right) / z, -dot(d, self.up) / z);
        let k = 1.0 + self.bend * (x * x + y * y);
        Some(Vec2::new(
            self.middle[0] + self.focal[0] * x * k,
            self.middle[1] + self.focal[1] * y * k,
        ))
    }

    /// The direction the place `p` of the picture looks in.
    #[must_use]
    pub fn ray(&self, p: Vec2) -> P3 {
        let bent = [
            (p.x - self.middle[0]) / self.focal[0],
            (p.y - self.middle[1]) / self.focal[1],
        ];
        let mut n = bent;
        if self.bend != 0.0 {
            for _ in 0..12 {
                let k = 1.0 + self.bend * (n[0] * n[0] + n[1] * n[1]);
                n = [bent[0] / k, bent[1] / k];
            }
        }
        add(add(self.forward, self.right, n[0]), self.up, -n[1])
    }

    /// Whether `p` is inside the picture by `margin` pixels.
    #[must_use]
    pub fn holds(&self, p: Vec2, margin: f64) -> bool {
        p.x >= margin
            && p.y >= margin
            && p.x <= f64::from(self.size.0) - margin
            && p.y <= f64::from(self.size.1) - margin
    }
}

/// The share of red, green and blue light a face gives back.
pub type Paint = [f64; 3];

/// A flat rectangle, seen from the front only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// Its lower left corner.
    pub corner: P3,
    /// From there to the lower right one.
    pub across: P3,
    /// From there to the upper left one.
    pub up: P3,
    /// The way it faces.
    pub normal: P3,
    /// Its colour.
    pub paint: Paint,
    /// The share of light it mirrors, on top of what its paint gives back: 0 is matt.
    pub gloss: f64,
    /// The thing it belongs to, by number; the wall is 0.
    pub thing: usize,
}

impl Face {
    fn new(corner: P3, across: P3, up: P3, paint: Paint, thing: usize) -> Self {
        Self {
            corner,
            across,
            up,
            normal: unit(cross(across, up)),
            paint,
            gloss: 0.0,
            thing,
        }
    }

    /// Its corners, going round.
    #[must_use]
    pub fn corners(&self) -> [P3; 4] {
        let right = add(self.corner, self.across, 1.0);
        [
            self.corner,
            right,
            add(right, self.up, 1.0),
            add(self.corner, self.up, 1.0),
        ]
    }

    /// How many times `dir` it is from `from` to the plane of this face, when it is seen from
    /// the front.
    #[must_use]
    pub fn reach(&self, from: P3, dir: P3) -> Option<f64> {
        let toward = dot(dir, self.normal);
        if toward >= -1e-9 {
            return None;
        }
        let t = dot(sub(self.corner, from), self.normal) / toward;
        (t > 1e-6).then_some(t)
    }

    fn covers(&self, p: P3) -> bool {
        let d = sub(p, self.corner);
        let (a, b) = (dot(d, self.across), dot(d, self.up));
        a >= 0.0 && b >= 0.0 && a <= dot(self.across, self.across) && b <= dot(self.up, self.up)
    }
}

/// Something to put in the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thing {
    /// A box: middle of its back and bottom, `[width, height, depth]`, and how far it is turned
    /// (the tangent of half the angle). Its back's nearer corner touches the wall.
    Box {
        /// Left to right, and bottom, of its place on the wall.
        at: [f64; 2],
        /// Width, height and depth.
        size: P3,
        /// Its turn.
        turn: f64,
        /// Its colour.
        paint: Paint,
    },
    /// A rectangle painted on the wall: an edge of colour, with no depth.
    Panel {
        /// Left to right, and bottom, of its middle.
        at: [f64; 2],
        /// Width and height.
        size: [f64; 2],
        /// Its colour.
        paint: Paint,
    },
}

/// The room.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    /// Every face; the first is the wall.
    pub faces: Vec<Face>,
    /// The projector.
    pub projector: Eye,
    /// The camera.
    pub camera: Eye,
    /// The room's own light on a white thing, as a share of the projector's white there.
    pub daylight: f64,
    /// Where most of it comes from.
    pub window: P3,
    /// What the projector's black still gives, as a share of its white.
    pub black: f64,
    /// The projector's blur where it is in focus, in projector pixels.
    pub blur: f64,
    /// How much blurrier it gets with every metre from there.
    pub defocus: f64,
    /// How far from the projector it is in focus, in metres.
    pub focus_at: f64,
}

/// What a ray meets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Which face.
    pub face: usize,
    /// Where.
    pub at: P3,
}

impl Room {
    /// A bare wall.
    #[must_use]
    pub fn new(wall: Paint, projector: Eye, camera: Eye) -> Self {
        let gaze = sub([0.0, 1.3, 0.0], projector.at);
        Self {
            faces: vec![Face::new(
                [-6.0, -4.0, 0.0],
                [12.0, 0.0, 0.0],
                [0.0, 10.0, 0.0],
                wall,
                0,
            )],
            projector,
            camera,
            daylight: 0.05,
            window: unit([-1.0, 0.6, 1.2]),
            black: 0.001,
            blur: 0.5,
            defocus: 0.0,
            focus_at: dot(gaze, gaze).sqrt(),
        }
    }

    /// A bare white wall, seen by a camera to the right of the projector.
    fn white(sizes: Sizes) -> Self {
        let target = [0.0, 1.3, 0.0];
        let odd = Oddity {
            lean: 0.02,
            shift: [0.03, 0.0],
            ..Oddity::default()
        };
        let projector = Eye::new([-0.1, 1.35, 3.0], target, 2.4, sizes.projector, odd);
        let odd = Oddity {
            bend: -0.03,
            ..Oddity::default()
        };
        let camera = Eye::new([0.3, 1.5, 3.0], target, 3.1, sizes.camera, odd);
        Self::new([0.8; 3], projector, camera)
    }

    /// A white wall with a dark panel painted on it and a grey box, seen by a camera to the
    /// right of the projector: a room every scan should get right.
    #[must_use]
    pub fn plain(sizes: Sizes) -> Self {
        let mut room = Self::white(sizes);
        room.put(Thing::Panel {
            at: [-0.55, 1.0],
            size: [0.6, 0.7],
            paint: [0.25; 3],
        });
        room.put(Thing::Box {
            at: [0.5, 1.0],
            size: [0.6, 0.5, 0.3],
            turn: 0.0,
            paint: [0.3; 3],
        });
        room
    }

    /// A deep white cupboard on a white wall. The camera sees its right side as a narrow strip,
    /// which the projector lights at a slant and which mirrors the wall beside it by `gloss`.
    #[must_use]
    pub fn cupboard(sizes: Sizes, gloss: f64) -> Self {
        let mut room = Self::white(sizes);
        room.put(Thing::Box {
            at: [-0.75, 0.95],
            size: [0.3, 0.7, 0.5],
            turn: 0.0,
            paint: [0.8; 3],
        });
        for face in room.faces.iter_mut().filter(|f| f.normal[0] > 0.5) {
            face.gloss = gloss;
        }
        room
    }

    /// Puts `thing` in the room.
    pub fn put(&mut self, thing: Thing) {
        let id = self.faces.last().map_or(0, |f| f.thing) + 1;
        match thing {
            Thing::Panel { at, size, paint } => self.faces.push(Face::new(
                // A hair off the wall, so that it is what a ray meets first; less than `lit`
                // takes for something in the way, because paint throws no shadow.
                [at[0] - size[0] / 2.0, at[1], 0.0001],
                [size[0], 0.0, 0.0],
                [0.0, size[1], 0.0],
                paint,
                id,
            )),
            Thing::Box {
                at,
                size: [w, h, d],
                turn: half,
                paint,
            } => {
                let (c, s) = turn(half);
                let (ex, ey, ez) = ([c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]);
                let by = |v: P3, k: f64| add([0.0; 3], v, k);
                let place = |x: f64, y: f64, z: f64| {
                    let middle = [at[0], at[1], f64::midpoint(d * c, w * s.abs())];
                    add(add(add(middle, ex, x * w), ey, y * h), ez, z * d)
                };
                let (wide, tall, deep, back) = (by(ex, w), by(ey, h), by(ez, d), by(ez, -d));
                for (corner, across, up) in [
                    (place(-0.5, 0.0, 0.5), wide, tall),
                    (place(0.5, 0.0, 0.5), back, tall),
                    (place(-0.5, 0.0, -0.5), deep, tall),
                    (place(-0.5, 1.0, 0.5), wide, back),
                    (place(-0.5, 0.0, -0.5), wide, deep),
                ] {
                    self.faces.push(Face::new(corner, across, up, paint, id));
                }
            }
        }
    }

    /// The first face a ray meets.
    #[must_use]
    pub fn hit(&self, from: P3, dir: P3) -> Option<Hit> {
        let mut best: Option<(f64, Hit)> = None;
        for (face, f) in self.faces.iter().enumerate() {
            let Some(t) = f.reach(from, dir) else {
                continue;
            };
            if best.as_ref().is_some_and(|b| b.0 <= t) {
                continue;
            }
            let at = add(from, dir, t);
            if f.covers(at) {
                best = Some((t, Hit { face, at }));
            }
        }
        best.map(|b| b.1)
    }

    /// What the camera sees at the place `p` of its picture.
    #[must_use]
    pub fn seen(&self, p: Vec2) -> Option<Hit> {
        self.hit(self.camera.at, self.camera.ray(p))
    }

    /// What the camera sees mirrored at `hit`, when the mirror there is turned so that the ray
    /// leaves by `tilt` more along the face's two sides.
    #[must_use]
    pub fn mirrored(&self, hit: &Hit, tilt: [f64; 2]) -> Option<Hit> {
        let face = &self.faces[hit.face];
        let way = unit(sub(hit.at, self.camera.at));
        let back = add(way, face.normal, -2.0 * dot(way, face.normal));
        let back = add(back, unit(face.across), tilt[0]);
        self.hit(hit.at, add(back, unit(face.up), tilt[1]))
    }

    /// Where in the projector's picture the light on `hit` comes from: `None` where the picture
    /// does not reach or something is in the way.
    #[must_use]
    pub fn lit(&self, hit: &Hit) -> Option<Vec2> {
        let way = sub(hit.at, self.projector.at);
        if dot(way, self.faces[hit.face].normal) >= 0.0 {
            return None;
        }
        let p = self.projector.pixel(hit.at)?;
        let shaded = self.faces.iter().any(|f| {
            f.reach(self.projector.at, way)
                .is_some_and(|t| t < 1.0 - 1e-4 && f.covers(add(self.projector.at, way, t)))
        });
        (self.projector.holds(p, 0.0) && !shaded).then_some(p)
    }

    /// The room number `seed`, with the camera that photographs it. Rooms no camera could make
    /// sense of (too little of the projector's picture in sight, nothing with enough sides in
    /// view) are drawn again; `None` when forty tries gave no other.
    #[must_use]
    pub fn random(seed: u64, sizes: Sizes) -> Option<(Self, Camera)> {
        (0..40).find_map(|again| {
            let mut rng = Rng::new(seed ^ (again << 48));
            let room = draw(&mut rng, sizes);
            let camera = Camera::random(&mut rng);
            possible(&room).then_some((room, camera))
        })
    }
}

/// Whether a camera could make sense of the room.
fn possible(room: &Room) -> bool {
    let (w, h) = room.projector.size;
    let mut seen = 0;
    for i in 0..256u32 {
        let p = Vec2::new(
            (f64::from(i % 16) + 0.5) / 16.0 * f64::from(w),
            (f64::from(i / 16) + 0.5) / 16.0 * f64::from(h),
        );
        let hit = room.hit(room.projector.at, room.projector.ray(p));
        let in_view = hit
            .and_then(|hit| room.camera.pixel(hit.at))
            .is_some_and(|c| room.camera.holds(c, 2.0));
        seen += u32::from(in_view);
    }
    // Nine tenths of the picture in sight, and two things' worth of sides to find.
    seen >= 230
        && score::wanted(room)
            .iter()
            .map(|f| f.sides.len())
            .sum::<usize>()
            >= 8
}

/// A near-grey paint from `lo` to `hi`.
fn paint(rng: &mut Rng, lo: f64, hi: f64) -> Paint {
    let tone = rng.between(lo, hi);
    [0, 1, 2].map(|_| (tone * rng.between(0.9, 1.1)).clamp(0.03, 0.95))
}

fn draw(rng: &mut Rng, sizes: Sizes) -> Room {
    let target = [rng.between(-0.2, 0.2), rng.between(1.2, 1.4), 0.0];
    let away = rng.between(2.2, 3.6);
    let at = [
        target[0] + rng.between(-0.6, 0.6),
        target[1] + rng.between(-0.5, 0.4),
        away,
    ];
    let across = away * rng.between(0.7, 0.9);
    let odd = Oddity {
        lean: rng.between(-0.035, 0.035),
        squash: rng.between(0.85, 1.15),
        shift: [rng.between(-0.06, 0.06), rng.between(-0.06, 0.06)],
        bend: rng.between(-0.01, 0.01),
    };
    let projector = Eye::new(at, target, across, sizes.projector, odd);
    // The camera stands beside it, a fifth to a thirtieth of the way to the wall.
    let beside = away * rng.between(1.0 / 30.0, 1.0 / 5.0);
    let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let camera = Eye::new(
        [
            at[0] + side * beside,
            at[1] + beside * rng.between(-0.5, 0.8),
            away * rng.between(0.95, 1.1),
        ],
        target,
        across * rng.between(1.25, 1.5),
        sizes.camera,
        Oddity {
            lean: rng.between(-0.02, 0.02),
            bend: rng.between(-0.06, 0.03),
            ..Oddity::default()
        },
    );
    let mut room = Room::new(paint(rng, 0.45, 0.85), projector, camera);
    room.daylight = rng.between(0.01, 0.15);
    room.window = unit([rng.between(-1.0, 1.0), rng.between(0.2, 1.0), 0.8]);
    room.black = rng.between(0.0005, 0.003);
    // The blur is the lens's, so in pixels it grows with the picture.
    let fine = f64::from(sizes.projector.0) / 1920.0;
    room.blur = 0.35 + rng.between(0.2, 1.0) * fine;
    room.defocus = rng.between(0.5, 4.0) * fine;
    room.focus_at = away * rng.between(0.9, 1.05);
    furnish(rng, &mut room, target, across);
    room
}

/// Two to five things on the wall, none over another's place.
fn furnish(rng: &mut Rng, room: &mut Room, target: P3, across: f64) {
    let many = 2 + (rng.unit() * 4.0) as usize;
    let mut taken: Vec<[f64; 4]> = Vec::new();
    for _ in 0..24 {
        if taken.len() == many {
            break;
        }
        let kind = (rng.unit() * 4.0) as u32;
        let (w, h) = match kind {
            // A shelf is wide and low; the rest are of any shape.
            0 => (rng.between(0.3, 0.55), rng.between(0.06, 0.12)),
            _ => (rng.between(0.12, 0.4), rng.between(0.12, 0.35)),
        };
        let (w, h) = (w * across, h * across);
        let at = [
            target[0] + rng.between(-0.32, 0.32) * across,
            target[1] + rng.between(-0.2, 0.2) * across - h / 2.0,
        ];
        let place = [at[0] - w / 2.0, at[1], at[0] + w / 2.0, at[1] + h];
        let gap = 0.05 * across;
        if taken.iter().any(|t| {
            place[0] < t[2] + gap
                && t[0] < place[2] + gap
                && place[1] < t[3] + gap
                && t[1] < place[3] + gap
        }) {
            continue;
        }
        taken.push(place);
        let paint = paint(rng, 0.08, 0.9);
        room.put(match kind {
            1 => Thing::Panel {
                at,
                size: [w, h],
                paint,
            },
            // A picture frame stands off the wall by a few centimetres.
            2 => Thing::Box {
                at,
                size: [w, h, rng.between(0.015, 0.05)],
                turn: 0.0,
                paint,
            },
            _ => Thing::Box {
                at,
                size: [w, h, rng.between(0.1, 0.45)],
                turn: if kind == 0 {
                    0.0
                } else {
                    rng.between(-0.2, 0.2)
                },
                paint,
            },
        });
    }
}

/// Random numbers that are the same on every system (splitmix64).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// The numbers that begin with `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut rng = Self(seed);
        Self(rng.next())
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// One from 0 up to 1.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// One from `lo` up to `hi`.
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// One about 0, spread by 1, near enough to a bell curve: four even ones added up.
    pub fn bell(&mut self) -> f64 {
        let x = self.next();
        let sum = (x & 0xffff) + (x >> 16 & 0xffff) + (x >> 32 & 0xffff) + (x >> 48);
        // The sum's middle is 4 * 32767.5 and its spread is 65536 / sqrt(3).
        (sum as f64 - 131_070.0) / 37_837.227_2
    }
}
