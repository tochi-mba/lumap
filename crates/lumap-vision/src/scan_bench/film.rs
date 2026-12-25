//! The photos of a scan as a camera people really have takes them ([`Real`]): the light a pixel
//! gets is worked out once, every pattern is then a sum, and each photo goes through the faults
//! in the order a camera makes them. Unlike [`super::Shoot`] a film remembers: the exposure of a
//! photo depends on the ones before it, so photos are taken in the order of the scan.

#![allow(clippy::trivially_copy_pass_by_ref)]
use super::beam::Beam;
use super::bounce::{Bounce, Stretch};
use super::photo::{arrives, between, ends, luma, straight, Plane};
use super::real::Real;
use super::room::{Paint, Rng, Room};
use super::{grain, jpeg, stamp};
use crate::graycode::PatternFrame;
use crate::testroom::{add, dot, sub};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// How many places are looked at across and down a pixel where two faces meet.
const EDGE: u32 = 4;
/// The noise that is left in the middle one of three frames, as a share of one frame's.
pub(super) const MIDDLE_OF_THREE: f64 = 0.67;
/// How far the glow about a light spreads, as a share of the picture's width.
const GLOW_REACH: f64 = 0.04;
/// Pixels to a side of the small picture the glow is worked out on.
const GLOW_CELL: usize = 8;

/// One place in a camera pixel, and what lights it.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// The pixel, in the part of the picture that shows the room.
    pixel: u32,
    face: u32,
    /// The place in the projector's picture that lights it, and how much of that the spot covers.
    from: [f32; 2],
    wide: [f32; 2],
    /// The place on the face, in shares of its width and height.
    on: [f32; 2],
    direct: f32,
    ambient: f32,
    /// How much lighter or darker the paint is here than the face's own.
    paint: f32,
    soft: f32,
    share: f32,
}

/// A room being photographed for a scan.
#[derive(Debug)]
pub struct Film<'a> {
    /// The room, with the camera in it.
    pub room: &'a Room,
    real: Real,
    spots: Vec<Spot>,
    blurs: [f64; 2],
    bounce: Option<Bounce>,
    /// What the light is multiplied by when the camera is at rest.
    exposure: f64,
    /// The mean light of the picture under black and under white: what the exposure follows.
    meter: [f64; 2],
    /// How much brighter than at rest the last photo's levels were.
    swing: f64,
}

impl<'a> Film<'a> {
    /// Looks at `room` (from [`Real::room`]) and settles the camera on the dark picture a scan
    /// begins from.
    #[must_use]
    pub fn new(room: &'a Room, real: Real) -> Self {
        let mut film = Self {
            room,
            real,
            spots: Vec::new(),
            blurs: [0.0; 2],
            bounce: None,
            exposure: 1.0,
            meter: [0.0, 1.0],
            swing: 1.0,
        };
        film.look();
        if real.bounce > 0.0 {
            film.bounce = Some(Bounce::new(room, &film.stretches(), real.bounce));
        }
        let dark = film.light(&film.beam(&PatternFrame::Black), luma);
        let mut light = film.light(&film.beam(&PatternFrame::White), luma);
        film.meter = [mean(&dark), mean(&light)];
        light.sort_unstable_by(f32::total_cmp);
        let bright = light.get(light.len() * 19 / 20).copied().unwrap_or(1.0);
        // The bright end lands where it was asked to once the camera has settled on white.
        let settled = real.follow.map_or(1.0, |f| f.white);
        film.exposure =
            real.camera.bright / f64::from(bright).max(1e-6) / (settled * settled).max(1e-6);
        film.swing = real.follow.map_or(1.0, |f| f.black);
        film
    }

    /// How much brighter than at rest the last photo's levels were, before the tone curve.
    #[must_use]
    pub fn swing(&self) -> f64 {
        self.swing
    }

    /// Fills in the spots.
    fn look(&mut self) {
        let room = self.room;
        let square = straight(room);
        let [left, top, wide, high] = room.camera.view();
        let origin = Vec2::new(f64::from(left), f64::from(top));
        // What the middle of each pixel sees: a face and whether it is lit.
        let marks: Vec<u32> = (0..wide * high)
            .map(|i| {
                let p = origin + Vec2::new(f64::from(i % wide) + 0.5, f64::from(i / wide) + 0.5);
                room.seen(p).map_or(u32::MAX, |hit| {
                    hit.face as u32 * 2 + u32::from(room.lit(&hit).is_some())
                })
            })
            .collect();
        let mark = |x: i64, y: i64| {
            let x = x.clamp(0, i64::from(wide) - 1) as u32;
            let y = y.clamp(0, i64::from(high) - 1) as u32;
            marks[(y * wide + x) as usize]
        };
        let mut sigmas = Vec::new();
        for pixel in 0..wide * high {
            let (x, y) = (pixel % wide, pixel / wide);
            let here = marks[pixel as usize];
            let mixed = (-1..=1)
                .any(|j| (-1..=1).any(|i| mark(i64::from(x) + i, i64::from(y) + j) != here));
            let n = if mixed { EDGE } else { 1 };
            for k in 0..n * n {
                let p = origin
                    + Vec2::new(
                        f64::from(x) + (f64::from(k % n) + 0.5) / f64::from(n),
                        f64::from(y) + (f64::from(k / n) + 0.5) / f64::from(n),
                    );
                if let Some((spot, sigma)) = spot_at(room, square, p, n) {
                    let number = spot.face as usize;
                    let face = &room.faces[number];
                    let seed = self.real.camera.seed;
                    let paint = grain::at(face, number, spot.on, self.real.grain, seed);
                    self.spots.push(Spot {
                        pixel,
                        paint,
                        ..spot
                    });
                    sigmas.push(sigma);
                }
            }
        }
        self.blurs = ends(&sigmas);
        for (s, sigma) in self.spots.iter_mut().zip(sigmas) {
            s.soft = between(self.blurs, sigma);
        }
    }

    /// The part of every face that is in sight.
    fn stretches(&self) -> Vec<Option<Stretch>> {
        let mut out: Vec<Option<Stretch>> = vec![None; self.room.faces.len()];
        for s in &self.spots {
            let [lo, hi] = out[s.face as usize].get_or_insert([s.on; 2]);
            for a in 0..2 {
                lo[a] = lo[a].min(s.on[a]);
                hi[a] = hi[a].max(s.on[a]);
            }
        }
        out
    }

    fn beam(&self, frame: &PatternFrame) -> Beam {
        Beam::new(self.room.projector.size, frame, self.room.black, self.blurs)
    }

    /// The light in every pixel of the part that shows the room, before the exposure, for paint
    /// seen as `tone` says.
    fn light(&self, beam: &Beam, tone: impl Fn(Paint) -> f64) -> Vec<f32> {
        let [_, _, wide, high] = self.room.camera.view();
        let faces = self.room.faces.iter();
        let tones: Vec<f32> = faces.map(|f| tone(f.paint) as f32).collect();
        let bounced = self.bounce.as_ref().map(|b| (b, b.light(beam, &tones)));
        let mut out = Plane {
            width: wide as usize,
            data: vec![0.0; (wide * high) as usize],
        };
        for s in &self.spots {
            let mut light = s.ambient;
            if s.direct > 0.0 {
                light += s.direct * beam.over(s.from, s.wide, s.soft);
            }
            if let Some((bounce, places)) = &bounced {
                light += bounce.at(places, s.face as usize, s.on);
            }
            out.data[s.pixel as usize] += tones[s.face as usize] * s.paint * light * s.share;
        }
        let mut out = out.blurred(self.real.camera.blur);
        let (hw, hh) = (f64::from(wide) / 2.0, f64::from(high) / 2.0);
        let far = hw * hw + hh * hh;
        for (i, v) in out.data.iter_mut().enumerate() {
            let x = (i % wide as usize) as f64 + 0.5 - hw;
            let y = (i / wide as usize) as f64 + 0.5 - hh;
            *v *= (1.0 - self.real.camera.vignette * (x * x + y * y) / far) as f32;
        }
        glow(&mut out, self.real.glow);
        out.data
    }

    /// Lets the exposure follow a picture whose mean light is `seen`, and gives what the light of
    /// photo `number` is multiplied by.
    fn expose(&mut self, seen: f64, number: u64) -> f64 {
        if let Some(follow) = self.real.follow {
            let [dark, light] = self.meter;
            let share = (seen - dark) / (light - dark).max(1e-9);
            self.swing += follow.pace * (follow.settles(share) - self.swing);
        }
        let cam = &self.real.camera;
        let mut of_photo = Rng::new(cam.seed ^ number.wrapping_mul(0xd6e8_feb8_6659_fd93));
        // A level is about the square root of the light.
        self.exposure * self.swing * self.swing * (1.0 + cam.drift * of_photo.bell())
    }

    /// The camera's levels for `light`, multiplied by `gain`.
    fn develop(&self, light: &[f32], gain: f64, number: u64, channel: u64) -> Vec<u8> {
        let cam = &self.real.camera;
        let mut grain = Rng::new(
            cam.seed.rotate_left(17) ^ (number * 4 + channel).wrapping_mul(0xa076_1d64_78bd_642f),
        );
        // A brighter picture of the same light is one made louder, noise and all.
        let louder = self.real.amplify * self.swing * self.swing;
        light
            .iter()
            .map(|&l| {
                let full = f64::from(l) * gain;
                if cam.well <= 0.0 {
                    return self.real.level(full);
                }
                let read = cam.read * louder;
                let spread = MIDDLE_OF_THREE * (full * louder / cam.well + read * read).sqrt();
                self.real.level(full + spread * grain.bell())
            })
            .collect()
    }

    /// Puts what the camera saw in its whole picture, black bars and all.
    fn framed(&self, seen: Vec<u8>) -> Gray {
        let (width, height) = self.room.camera.size;
        let [left, top, wide, high] = self.room.camera.view();
        if (wide, high) == (width, height) {
            return Gray {
                width,
                height,
                data: seen,
            };
        }
        let mut out = Gray::new(width, height);
        for (y, row) in seen.chunks_exact(wide as usize).enumerate() {
            let from = (top as usize + y) * width as usize + left as usize;
            out.data[from..from + row.len()].copy_from_slice(row);
        }
        out
    }

    /// Photo `number` of the scan, in grey, with the projector showing `frame`.
    pub fn grey(&mut self, frame: &PatternFrame, number: u64) -> Gray {
        let light = self.light(&self.beam(frame), luma);
        let gain = self.expose(mean(&light), number);
        let mut photo = self.framed(self.develop(&light, gain, number, 3));
        if self.real.stamp {
            stamp::draw(self.room.camera.size, number, |i, v| photo.data[i] = v);
        }
        if let Some(quality) = self.real.jpeg {
            jpeg::grey(&mut photo.data, photo.width as usize, quality);
        }
        photo
    }

    /// Photo `number` of the scan, in colour.
    pub fn color(&mut self, frame: &PatternFrame, number: u64) -> Rgba {
        let beam = self.beam(frame);
        let gain = self.expose(mean(&self.light(&beam, luma)), number);
        let (w, h) = self.room.camera.size;
        let mut photo = Rgba::new(w, h);
        photo.data.fill(255);
        for c in 0..3 {
            let light = self.light(&beam, |p| p[c]);
            let levels = self.framed(self.develop(&light, gain, number, c as u64));
            for (px, v) in photo.data.chunks_exact_mut(4).zip(levels.data) {
                px[c] = v;
            }
        }
        if self.real.stamp {
            stamp::draw((w, h), number, |i, v| photo.data[i * 4..i * 4 + 3].fill(v));
        }
        if let Some(quality) = self.real.jpeg {
            jpeg::color(&mut photo, quality);
        }
        photo
    }
}

/// What the place `p` of the camera's picture sees, one of `n` by `n` in its pixel, and how
/// blurred the projector is there.
fn spot_at(room: &Room, square: f64, p: Vec2, n: u32) -> Option<(Spot, f64)> {
    let hit = room.seen(p)?;
    let face = &room.faces[hit.face];
    let light = arrives(room, square, &hit);
    // How far the projector's picture moves over the spot, on the plane of the face.
    let eye = &room.camera;
    let next = |step: Vec2| {
        let ray = eye.ray(p + step);
        let t = face.reach(eye.at, ray)?;
        room.projector.pixel(add(eye.at, ray, t))
    };
    let step = 1.0 / f64::from(n);
    let mut wide = Vec2::ZERO;
    if let Some(from) = light.from {
        for step in [Vec2::new(step, 0.0), Vec2::new(0.0, step)] {
            if let Some(d) = next(step).map(|q| q - from) {
                wide = wide + Vec2::new(d.x.abs(), d.y.abs());
            }
        }
    }
    let from = light.from.unwrap_or(Vec2::ZERO);
    let d = sub(hit.at, face.corner);
    let on = [face.across, face.up].map(|way| (dot(d, way) / dot(way, way)) as f32);
    let spot = Spot {
        pixel: 0,
        face: hit.face as u32,
        from: [from.x as f32, from.y as f32],
        wide: [wide.x.max(0.25) as f32, wide.y.max(0.25) as f32],
        on,
        direct: light.direct as f32,
        ambient: light.ambient as f32,
        paint: 1.0,
        soft: 0.0,
        share: 1.0 / (n * n) as f32,
    };
    Some((spot, light.sigma))
}

/// Spreads `share` of the light far about the place it belongs to, as a lens with a finger mark
/// does.
pub(super) fn glow(picture: &mut Plane, share: f64) {
    if share <= 0.0 {
        return;
    }
    let (w, h) = (picture.width, picture.data.len() / picture.width.max(1));
    let (sw, sh) = (w.div_ceil(GLOW_CELL), h.div_ceil(GLOW_CELL));
    let mut sums = vec![(0.0f32, 0.0f32); sw * sh];
    for (i, v) in picture.data.iter().enumerate() {
        let cell = &mut sums[i / w / GLOW_CELL * sw + i % w / GLOW_CELL];
        *cell = (cell.0 + v, cell.1 + 1.0);
    }
    let small = Plane {
        width: sw,
        data: sums.iter().map(|(sum, n)| sum / n.max(1.0)).collect(),
    };
    let wide = small.blurred(GLOW_REACH * w as f64 / GLOW_CELL as f64);
    let (cell, share) = (GLOW_CELL as f32, share as f32);
    for (i, v) in picture.data.iter_mut().enumerate() {
        let at = [((i % w) as f32 + 0.5) / cell, ((i / w) as f32 + 0.5) / cell];
        *v += share * (wide.at(at) - *v);
    }
}

fn mean(light: &[f32]) -> f64 {
    light.iter().map(|&v| f64::from(v)).sum::<f64>() / light.len().max(1) as f64
}
