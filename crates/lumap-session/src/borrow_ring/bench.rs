//! A made-up room for the tests of this crate and of the app: a wall, a lamp, a camera that
//! leans, and somebody who holds a thing in the ring. The camera sees what the projector really
//! shows, so a ring that was never drawn is never found.

use lumap_core::borrow_colour::colour::{to_linear, to_srgb};
use lumap_core::borrow_colour::RING_RADIUS;
use lumap_core::geom::{Homography, Vec2};
use lumap_sources::Frame;

/// A thing held in the ring.
#[derive(Debug, Clone, Copy)]
pub struct Held {
    /// Its paint, sRGB.
    pub paint: [f32; 3],
    /// The hand that holds it, sRGB.
    pub hand: [f32; 3],
    /// Where the ring is, `0..=1` across and down the wall's picture.
    pub ring: [f32; 2],
}

/// The room.
#[derive(Debug, Clone, Copy)]
pub struct Bench {
    /// The light of the room's lamps on the wall, linear.
    pub lamps: [f32; 3],
    /// How strongly the camera records each channel: its white balance and exposure.
    pub camera: [f32; 3],
}

impl Default for Bench {
    /// A warm lamp, and a camera set for daylight.
    fn default() -> Self {
        Self {
            lamps: [0.10, 0.07, 0.04],
            camera: [1.0, 0.92, 0.80],
        }
    }
}

/// The corners of the projector's picture in the camera's, 320 by 180: twice those of
/// `leaning_scan`, so that its map fits this camera.
const CORNERS: [[f64; 2]; 4] = [[40.0, 30.0], [290.0, 12.0], [300.0, 170.0], [30.0, 140.0]];
/// The wall's paint, linear.
const WALL: [f32; 3] = [0.80, 0.79, 0.76];

impl Bench {
    /// What the camera sees while the projector shows `shown` over its whole picture.
    #[must_use]
    pub fn picture(&self, shown: &Frame, held: Option<&Held>) -> Frame {
        let to_wall = Homography::unit_square_to(CORNERS.map(|[x, y]| Vec2::new(x, y))).ok();
        let (w, h) = (f64::from(shown.width), f64::from(shown.height));
        let shape = (w / h) as f32;
        Frame::from_fn(320, 180, |x, y| {
            let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let on = to_wall
                .as_ref()
                .and_then(|t| t.unmap(at))
                .filter(|p| (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y));
            let (mut light, mut paint) = (self.lamps, WALL);
            if let Some(p) = on {
                let px = shown.pixel((p.x * w) as i64, (p.y * h) as i64);
                for (l, v) in light.iter_mut().zip(px) {
                    *l += to_linear(f32::from(v) / 255.0);
                }
                if let Some(held) = held {
                    let dx = (p.x as f32 - held.ring[0]) * shape.max(1.0) / RING_RADIUS;
                    let dy = (p.y as f32 - held.ring[1]) * (1.0 / shape).max(1.0) / RING_RADIUS;
                    if dx.hypot(dy) < 0.5 {
                        paint = held.paint.map(to_linear);
                    } else if dx.abs() < 0.35 && dy > 0.3 {
                        paint = held.hand.map(to_linear);
                    }
                }
            }
            let byte = |c: usize| (to_srgb(light[c] * paint[c] * self.camera[c]) * 255.0) as u8;
            [byte(0), byte(1), byte(2), 255]
        })
    }
}
