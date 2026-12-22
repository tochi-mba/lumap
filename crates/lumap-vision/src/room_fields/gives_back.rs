//! How much of each colour every spot of the room gives back, worked out from six photos of
//! plain pictures: red, green, blue, white, half grey and black.
//!
//! A camera's red is not a projector's red: on a white wall a projector's green shows in all
//! three of the camera's colours. So a spot is not three numbers but nine: how much of each
//! camera colour comes back for each projector colour. The room's own light is in the black
//! photo and is taken off. A spot the photos cannot tell is unknown, never guessed.

use crate::correspondence::{pixel_at, ProjectorMap};
use crate::exposure::{quantile, CLIPPED};
use crate::image::{Gray, Rgba};

#[cfg(test)]
#[path = "gives_back_tests.rs"]
mod tests;

/// White has to bring back this many of the camera's own steps in its strongest colour. A photo
/// is good to about half a step, so fewer would leave the nine numbers more than 5 % unsure.
const SURE_STEPS: f32 = 25.0;
/// How far, as a share of what white brings back, a spot may be from adding up as the rest of
/// the room does. More than this, and something moved, or the camera squeezed a bright place.
const OUT_OF_STEP: f32 = 0.1;
/// The share of the measured spots that are no brighter than the whitest thing of any size.
const WHITEST: f64 = 0.98;
/// Matte paint sends back no more than white paint does. A spot this many times brighter than
/// the whitest thing of any size is a shine: it is that bright only from where the camera stands.
/// The margin leaves room for a thing that stands closer to the projector than the wall.
const SHINE: f32 = 1.5;
/// The least pixels and the least brightness (of 255) an unlit place needs to tell how the
/// camera's exposure moved.
const MIN_UNLIT: u32 = 64;
const MIN_UNLIT_LEVEL: usize = 12;

/// Where white, half grey and black stand in [`ColourPhotos::all`]; red, green and blue are 0 to 2.
const WHITE: usize = 3;
const GREY: usize = 4;
const BLACK: usize = 5;

/// The camera's photos of six plain pictures, all of one size and in the pixels the scan's map
/// points into.
#[derive(Debug, Clone, Copy)]
pub struct ColourPhotos<'a> {
    /// The projector showing red.
    pub red: &'a Rgba,
    /// The projector showing green.
    pub green: &'a Rgba,
    /// The projector showing blue.
    pub blue: &'a Rgba,
    /// The projector showing white.
    pub white: &'a Rgba,
    /// The projector showing half grey.
    pub grey: &'a Rgba,
    /// The projector showing black: the room's own light.
    pub black: &'a Rgba,
}

impl<'a> ColourPhotos<'a> {
    fn all(&self) -> [&'a Rgba; 6] {
        [
            self.red, self.green, self.blue, self.white, self.grey, self.black,
        ]
    }
}

/// What every projector pixel gives back of each colour, the room's own light taken off.
#[derive(Debug, Clone, PartialEq)]
pub struct GivesBack {
    /// Width in projector pixels.
    pub width: u32,
    /// Height in projector pixels.
    pub height: u32,
    /// One mix a pixel, row by row, `NaN` where it is unknown: read it with [`GivesBack::get`].
    mix: Vec<[[f32; 3]; 3]>,
    /// What red, green and blue bring back together, as a share of what white does (the middle
    /// one of all spots). Near 1 the mixes also tell what white and greys will look like; well
    /// under 1 the projector adds light of its own to white, and only its colours are told.
    pub adds_up: f32,
}

/// One spot, before the spots are compared with each other.
struct Spot {
    at: usize,
    mix: [[f32; 3]; 3],
    white: f32,
    adds: f32,
    grey: f32,
}

/// The light behind each of a camera's 256 numbers, 0 to 1 (the sRGB curve, which photos and
/// webcam pictures are stored in).
fn light_of() -> [f32; 256] {
    std::array::from_fn(|v| {
        let c = v as f32 / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn is_burnt(p: [u8; 4]) -> bool {
    p[..3].iter().any(|v| *v >= CLIPPED)
}

/// What each colour of `photo` is multiplied by to have the exposure of `black`, told by the
/// places marked in `unlit`: the projector changes nothing there. `None` when they are too few
/// or too dark to tell.
fn scale(photo: &Rgba, black: &Rgba, unlit: &Gray, light: &[f32; 256]) -> Option<[f32; 3]> {
    let (mut sums, mut count) = ([[0.0f64; 3]; 2], 0u32);
    let pixels = photo.data.chunks_exact(4).zip(black.data.chunks_exact(4));
    for ((p, b), _) in pixels.zip(&unlit.data).filter(|(_, u)| **u > 0) {
        if p[..3].iter().chain(&b[..3]).any(|v| *v >= CLIPPED) {
            continue;
        }
        for (sum, px) in sums.iter_mut().zip([p, b]) {
            for (s, v) in sum.iter_mut().zip(px) {
                *s += f64::from(light[usize::from(*v)]);
            }
        }
        count += 1;
    }
    let least = f64::from(light[MIN_UNLIT_LEVEL]) * f64::from(count);
    let told = count >= MIN_UNLIT && sums.iter().flatten().all(|s| *s >= least);
    told.then(|| std::array::from_fn(|c| (sums[1][c] / sums[0][c]) as f32))
}

impl GivesBack {
    /// Works out what every projector pixel gives back from `photos` and the scan's `map`.
    ///
    /// With `unlit` `None` all six photos must have been taken at one exposure. A camera that
    /// will not hold its exposure needs `unlit`: a picture of the photos' size, above 0 where the
    /// projector's light does not reach, by which the photos are scaled to the black one.
    ///
    /// `None` when the pictures differ in size, when the unlit places cannot tell the exposure,
    /// or when no spot could be measured.
    #[must_use]
    pub fn measure(
        photos: &ColourPhotos<'_>,
        unlit: Option<&Gray>,
        map: &ProjectorMap,
    ) -> Option<Self> {
        let all = photos.all();
        let (w, h) = (photos.black.width, photos.black.height);
        if all
            .iter()
            .any(|p| (p.width, p.height) != (w, h) || !p.is_consistent())
        {
            return None;
        }
        let light = light_of();
        let mut scales = [[1.0f32; 3]; 6];
        if let Some(unlit) = unlit {
            if (unlit.width, unlit.height) != (w, h) || !unlit.is_consistent() {
                return None;
            }
            for (s, photo) in scales.iter_mut().zip(all).take(BLACK) {
                *s = scale(photo, photos.black, unlit, &light)?;
            }
        }
        let burnt = Gray::from_fn(w, h, |x, y| {
            u8::from(all.iter().any(|p| is_burnt(p.get(x, y))))
        });
        let mut spots = Vec::new();
        for y in 0..map.proj_h {
            for x in 0..map.proj_w {
                let Some(cam) = map.reading(x, y).and_then(|p| pixel_at(p, w, h)) else {
                    continue;
                };
                // A burnt pixel spills into the ones beside it.
                let (cx, cy) = (i64::from(cam.0), i64::from(cam.1));
                if (-1..=1).any(|dy| (-1..=1).any(|dx| burnt.at(cx + dx, cy + dy) > 0)) {
                    continue;
                }
                let at = y as usize * map.proj_w as usize + x as usize;
                spots.extend(Spot::read(
                    at,
                    all.map(|p| p.get(cam.0, cam.1)),
                    &scales,
                    &light,
                ));
            }
        }
        let reach = |of: fn(&Spot) -> f32, share: f64| {
            let mut values: Vec<f64> = spots.iter().map(|s| f64::from(of(s))).collect();
            quantile(&mut values, share).map(|v| v as f32)
        };
        let whitest = reach(|s| s.white, WHITEST)?;
        let adds_up = reach(|s| s.adds, 0.5)?;
        let grey = reach(|s| s.grey, 0.5)?;
        let mut mix = vec![[[f32::NAN; 3]; 3]; map.proj_w as usize * map.proj_h as usize];
        for s in &spots {
            let in_step =
                (s.adds - adds_up).abs() <= OUT_OF_STEP && (s.grey - grey).abs() <= OUT_OF_STEP;
            if in_step && s.white <= whitest * SHINE {
                mix[s.at] = s.mix;
            }
        }
        Some(Self {
            width: map.proj_w,
            height: map.proj_h,
            mix,
            adds_up,
        })
    }

    /// What projector pixel `(x, y)` gives back: `mix[camera colour][projector colour]`, both red,
    /// green, blue, as light (not as the numbers of a picture), where 1 is the most the camera
    /// can take at the exposure of its black photo. What the camera sees for a colour of light is
    /// this times that colour. `None` where it is unknown, and outside the picture.
    ///
    /// It holds everything between projector and camera, so a corner the projector lights less,
    /// or the camera's lens darkens, reads as giving back less.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> Option<[[f32; 3]; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let mix = self.mix[y as usize * self.width as usize + x as usize];
        mix[0][0].is_finite().then_some(mix)
    }
}

impl Spot {
    /// The spot at `at` from its pixel in each photo; `None` when too little light comes back.
    fn read(
        at: usize,
        px: [[u8; 4]; 6],
        scales: &[[f32; 3]; 6],
        light: &[f32; 256],
    ) -> Option<Self> {
        let seen = |k: usize, c: usize| light[usize::from(px[k][c])] * scales[k][c];
        let back = |k: usize, c: usize| seen(k, c) - seen(BLACK, c);
        let total = |k: usize| (0..3).map(|c| back(k, c)).sum::<f32>();
        // No photo is burnt here, so there is always a next number up.
        let sure = (0..3).any(|c| {
            let v = usize::from(px[WHITE][c]);
            back(WHITE, c) >= SURE_STEPS * (light[v + 1] - light[v]) * scales[WHITE][c]
        });
        let white = total(WHITE);
        (sure && white > 0.0).then(|| Self {
            at,
            mix: std::array::from_fn(|c| std::array::from_fn(|k| back(k, c).max(0.0))),
            white,
            adds: (total(0) + total(1) + total(2)) / white,
            grey: total(GREY) / white,
        })
    }
}
