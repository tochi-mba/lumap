//! Photographs of a drawn [`Room`]: what each camera pixel sees is worked out once, and every
//! photo is then a lookup in the picture the projector shows.

use super::room::{Hit, Rng, Room};
use crate::testroom::{dot, sub, unit};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// The camera's faults. Light is counted as a share of what the sensor can hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Blur, in camera pixels (the spread of the spot a point makes).
    pub blur: f64,
    /// How much darker the corners are, as a share.
    pub vignette: f64,
    /// How many electrons a full pixel holds: fewer is noisier in the light. 0 is no noise.
    pub well: f64,
    /// Noise in the dark, as a share of a full pixel.
    pub read: f64,
    /// How far the exposure of one photo is from the next one's, as a share.
    pub drift: f64,
    /// How much the brightness curve lifts the dark beyond a square root, 0 to 1.
    pub lift: f64,
    /// Where the bright end of the white photo lands, as a share of a full pixel.
    pub bright: f64,
    /// Makes the noise.
    pub seed: u64,
}

impl Camera {
    /// One with a sharp lens and no noise.
    pub const PERFECT: Self = Self {
        blur: 0.35,
        vignette: 0.0,
        well: 0.0,
        read: 0.0,
        drift: 0.0,
        lift: 0.0,
        bright: 0.8,
        seed: 0,
    };

    /// A phone's, somewhere in the range measured on the rig: noise of one to three levels and
    /// an exposure off by about 1 % from photo to photo.
    pub fn random(rng: &mut Rng) -> Self {
        Self {
            blur: rng.between(0.5, 0.95),
            vignette: rng.between(0.0, 0.25),
            well: rng.between(3_000.0, 12_000.0),
            read: rng.between(0.0005, 0.002),
            drift: rng.between(0.002, 0.015),
            lift: rng.between(0.0, 0.3),
            bright: rng.between(0.6, 1.05),
            seed: (rng.unit() * 1e15) as u64,
        }
    }
}

/// Frames whose middle value makes one photo, as in a scan.
const FRAMES: usize = 3;
/// Places looked at in a pixel, across and down: inside a face, and where two meet.
const PLAIN: u32 = 2;
const EDGE: u32 = 6;

/// One place in a camera pixel, and what lights it.
#[derive(Debug, Clone, Copy)]
struct Sample {
    pixel: u32,
    face: u32,
    /// The place in the projector's picture that lights it.
    from: [f32; 2],
    /// How much of the projector's light arrives, 0 in a shadow.
    direct: f32,
    /// How much of the room's.
    ambient: f32,
    /// How blurred the projector is there, from its least (0) to its most (1) in this room.
    soft: f32,
    /// The part of the pixel it stands for.
    share: f32,
}

/// A room ready to be photographed.
#[derive(Debug)]
pub struct Shoot<'a> {
    /// The room.
    pub room: &'a Room,
    camera: Camera,
    samples: Vec<Sample>,
    /// The projector's least and most blur in the room, in its pixels.
    blurs: [f64; 2],
    /// What the light is multiplied by to be a share of a full pixel.
    exposure: f64,
}

impl<'a> Shoot<'a> {
    /// Works out what every pixel of the camera sees and sets the exposure on a white picture.
    #[must_use]
    pub fn new(room: &'a Room, camera: Camera) -> Self {
        let mut shoot = Self {
            room,
            camera,
            samples: Vec::new(),
            blurs: [0.0; 2],
            exposure: 1.0,
        };
        shoot.look();
        let (w, h) = room.projector.size;
        let white = Gray::from_fn(w, h, |_, _| 255);
        let mut light = shoot.light(&white, luma);
        light.sort_unstable_by(f32::total_cmp);
        let bright = light.get(light.len() * 19 / 20).copied().unwrap_or(1.0);
        shoot.exposure = camera.bright / f64::from(bright).max(1e-6);
        shoot
    }

    /// Fills in the samples.
    fn look(&mut self) {
        let room = self.room;
        let (w, h) = room.camera.size;
        let square = straight(room);
        // What the middle of each pixel sees: a face and whether it is lit.
        let marks: Vec<u32> = (0..w * h)
            .map(|i| {
                let p = Vec2::new(f64::from(i % w) + 0.5, f64::from(i / w) + 0.5);
                room.seen(p).map_or(u32::MAX, |hit| {
                    hit.face as u32 * 2 + u32::from(room.lit(&hit).is_some())
                })
            })
            .collect();
        let mark = |x: i64, y: i64| {
            let (x, y) = (
                x.clamp(0, i64::from(w) - 1) as u32,
                y.clamp(0, i64::from(h) - 1) as u32,
            );
            marks[(y * w + x) as usize]
        };
        let mut sigmas = Vec::new();
        for pixel in 0..w * h {
            let (x, y) = (i64::from(pixel % w), i64::from(pixel / w));
            let here = mark(x, y);
            let mixed = (-1..=1).any(|j| (-1..=1).any(|i| mark(x + i, y + j) != here));
            let n = if mixed { EDGE } else { PLAIN };
            for k in 0..n * n {
                let p = Vec2::new(
                    x as f64 + (f64::from(k % n) + 0.5) / f64::from(n),
                    y as f64 + (f64::from(k / n) + 0.5) / f64::from(n),
                );
                let Some(hit) = room.seen(p) else {
                    continue;
                };
                let light = arrives(room, square, &hit);
                let from = light.from.unwrap_or(Vec2::ZERO);
                sigmas.push(light.sigma);
                self.samples.push(Sample {
                    pixel,
                    face: hit.face as u32,
                    from: [from.x as f32, from.y as f32],
                    direct: light.direct as f32,
                    ambient: light.ambient as f32,
                    soft: 0.0,
                    share: 1.0 / (n * n) as f32,
                });
            }
        }
        self.blurs = ends(&sigmas);
        for (s, sigma) in self.samples.iter_mut().zip(sigmas) {
            s.soft = between(self.blurs, sigma);
        }
    }

    /// The light in every camera pixel, before the exposure, for paint seen as `tone` says.
    fn light(&self, picture: &Gray, tone: impl Fn([f64; 3]) -> f64) -> Vec<f32> {
        let (w, h) = self.room.camera.size;
        let black = self.room.black as f32;
        let sent = picture
            .data
            .iter()
            .map(|&v| {
                let v = f32::from(v) / 255.0;
                black + (1.0 - black) * v * v
            })
            .collect();
        let sent = Plane {
            width: picture.width as usize,
            data: sent,
        };
        let [sharp, soft] = self.blurs.map(|sigma| sent.blurred(sigma));
        let tones: Vec<f32> = self
            .room
            .faces
            .iter()
            .map(|f| tone(f.paint) as f32)
            .collect();
        let mut out = Plane {
            width: w as usize,
            data: vec![0.0; (w * h) as usize],
        };
        for s in &self.samples {
            let mut light = s.ambient;
            if s.direct > 0.0 {
                let [a, b] = [&sharp, &soft].map(|p| p.at(s.from));
                light += s.direct * (a + (b - a) * s.soft);
            }
            out.data[s.pixel as usize] += tones[s.face as usize] * light * s.share;
        }
        let mut out = out.blurred(self.camera.blur);
        let (hw, hh) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
        let far = hw * hw + hh * hh;
        for (i, v) in out.data.iter_mut().enumerate() {
            let x = (i % w as usize) as f64 + 0.5 - hw;
            let y = (i / w as usize) as f64 + 0.5 - hh;
            *v *= (1.0 - self.camera.vignette * (x * x + y * y) / far) as f32;
        }
        out.data
    }

    /// The camera's levels for `light`: photo `number`, whose noise is its own.
    fn develop(&self, light: &[f32], number: u64, channel: u64) -> Vec<u8> {
        let cam = &self.camera;
        // One exposure for the whole photo, whatever the channel.
        let mut of_photo = Rng::new(cam.seed ^ number.wrapping_mul(0xd6e8_feb8_6659_fd93));
        let gain = self.exposure * (1.0 + cam.drift * of_photo.bell());
        let mut grain = Rng::new(
            cam.seed.rotate_left(17) ^ (number * 4 + channel).wrapping_mul(0xa076_1d64_78bd_642f),
        );
        let noisy = cam.well > 0.0;
        light
            .iter()
            .map(|&l| {
                let full = f64::from(l) * gain;
                if !noisy {
                    return self.level(full);
                }
                let spread = (full / cam.well + cam.read * cam.read).sqrt();
                let mut frames = [0u8; FRAMES];
                for f in &mut frames {
                    *f = self.level(full + spread * grain.bell());
                }
                frames.sort_unstable();
                frames[FRAMES / 2]
            })
            .collect()
    }

    /// The brightness curve: a square root, with the dark lifted by some of a fourth root.
    fn level(&self, light: f64) -> u8 {
        let root = light.clamp(0.0, 1.0).sqrt();
        let v = root + self.camera.lift * (root.sqrt() - root);
        (v * 255.0).round() as u8
    }

    /// Photo `number`, in grey, with the projector showing `picture`.
    #[must_use]
    pub fn grey(&self, picture: &Gray, number: u64) -> Gray {
        let (width, height) = self.room.camera.size;
        let light = self.light(picture, luma);
        Gray {
            width,
            height,
            data: self.develop(&light, number, 3),
        }
    }

    /// Photo `number`, in colour.
    #[must_use]
    pub fn color(&self, picture: &Gray, number: u64) -> Rgba {
        let (w, h) = self.room.camera.size;
        let mut out = Rgba::new(w, h);
        out.data.fill(255);
        for c in 0..3 {
            let light = self.light(picture, |p| p[c]);
            let levels = self.develop(&light, number, c as u64);
            for (px, v) in out.data.chunks_exact_mut(4).zip(levels) {
                px[c] = v;
            }
        }
        out
    }
}

/// What reaches a place in the room.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arrival {
    /// The place in the projector's picture that lights it.
    pub from: Option<Vec2>,
    /// How much of the projector's light arrives, 0 in a shadow.
    pub direct: f64,
    /// How much of the room's.
    pub ambient: f64,
    /// How far the projector's picture is blurred there, in its pixels.
    pub sigma: f64,
}

/// How far the projector is from the wall, straight ahead.
pub(super) fn straight(room: &Room) -> f64 {
    let gaze = sub(room.faces[0].corner, room.projector.at);
    dot(gaze, room.faces[0].normal).abs()
}

/// What reaches `hit`, for a projector `square` metres from the wall (see [`straight`]).
pub(super) fn arrives(room: &Room, square: f64, hit: &Hit) -> Arrival {
    let face = &room.faces[hit.face];
    let way = sub(room.projector.at, hit.at);
    let far = dot(way, way);
    let from = room.lit(hit);
    // Full on the wall straight ahead of the projector; less when far or slanting.
    let direct = from.map_or(0.0, |_| dot(unit(way), face.normal) * square * square / far);
    let facing = dot(room.window, face.normal).max(0.0);
    Arrival {
        from,
        direct,
        ambient: room.daylight * (0.5 + 0.5 * facing),
        sigma: room.blur + room.defocus * (far.sqrt() - room.focus_at).abs(),
    }
}

/// The least and the most of some blurs.
pub(super) fn ends(sigmas: &[f64]) -> [f64; 2] {
    let least = sigmas.iter().copied().fold(f64::MAX, f64::min);
    [least, sigmas.iter().copied().fold(least, f64::max)]
}

/// How much of the larger of two blurs to mix with the smaller for one of `sigma`: two blurs
/// mixed spread by the mean of their squares.
pub(super) fn between([least, most]: [f64; 2], sigma: f64) -> f32 {
    let span = (most * most - least * least).max(1e-12);
    (((sigma * sigma) - least * least) / span) as f32
}

/// How bright a paint is to the eye.
pub(super) fn luma(p: [f64; 3]) -> f64 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

/// A picture of light.
#[derive(Debug, Clone)]
pub(super) struct Plane {
    pub width: usize,
    pub data: Vec<f32>,
}

impl Plane {
    /// The light at a place, between pixels too; none outside the picture.
    pub fn at(&self, p: [f32; 2]) -> f32 {
        let height = self.data.len() / self.width.max(1);
        let (x, y) = (p[0] - 0.5, p[1] - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let hold = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        let (xa, xb) = (hold(x0, self.width), hold(x0 + 1.0, self.width));
        let (ya, yb) = (
            hold(y0, height) * self.width,
            hold(y0 + 1.0, height) * self.width,
        );
        let top = self.data[ya + xa] * (1.0 - tx) + self.data[ya + xb] * tx;
        let low = self.data[yb + xa] * (1.0 - tx) + self.data[yb + xb] * tx;
        top * (1.0 - ty) + low * ty
    }

    /// Blurred by a round spot that spreads by `sigma` pixels.
    pub fn blurred(&self, sigma: f64) -> Self {
        let weights = spot(sigma);
        if weights.len() < 2 {
            return self.clone();
        }
        self.across(&weights).across(&weights)
    }

    /// Blurred along its rows and turned on its side: twice is both ways, the right way up.
    fn across(&self, weights: &[f32]) -> Self {
        let (w, n) = (self.width, weights.len() / 2);
        let h = self.data.len() / w.max(1);
        let mut out = vec![0.0; self.data.len()];
        let mut line = vec![0.0f32; w];
        for y in 0..h {
            let row = &self.data[y * w..(y + 1) * w];
            // The scan's stripes make most rows flat, or the same as the one above.
            if y == 0 || row != &self.data[(y - 1) * w..y * w] {
                if row.iter().all(|v| v.to_bits() == row[0].to_bits()) {
                    line.copy_from_slice(row);
                } else {
                    for (x, v) in line.iter_mut().enumerate() {
                        *v = weights
                            .iter()
                            .enumerate()
                            .map(|(k, g)| g * row[(x + k).saturating_sub(n).min(w - 1)])
                            .sum();
                    }
                }
            }
            for (x, v) in line.iter().enumerate() {
                out[x * h + y] = *v;
            }
        }
        Self {
            width: h,
            data: out,
        }
    }
}

/// The weights of a spot that spreads by `sigma` pixels: `(1 - (d / 3 sigma)^2)^3`, which is
/// close to a bell curve and needs no `exp`, summed over each pixel.
pub(super) fn spot(sigma: f64) -> Vec<f32> {
    let reach = 3.0 * sigma;
    let n = (reach - 0.5).ceil().max(0.0) as i32;
    let raw: Vec<f64> = (-n..=n)
        .map(|k| {
            (0..16)
                .map(|i| {
                    let d = (f64::from(k) + (f64::from(i) + 0.5) / 16.0 - 0.5) / reach.max(1e-9);
                    let v = (1.0 - d * d).max(0.0);
                    v * v * v
                })
                .sum()
        })
        .collect();
    let total: f64 = raw.iter().sum::<f64>().max(1e-12);
    raw.iter().map(|v| (v / total) as f32).collect()
}
