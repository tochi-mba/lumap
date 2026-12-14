//! The edges of the room, as content for a room view: lines in the camera's picture with a
//! soft light running along them.
//!
//! Finding the edges needs the projector's scan, which this crate does not read: the app (and
//! `lumap render`) find them once from the scan's dark photo and hand them over as a strength
//! per camera pixel. Until then a room-edges source shows nothing.

use crate::phase::Phase;
use crate::{Frame, FrameSource};
use lumap_core::project::{Playback, SourceKind};
use std::sync::Arc;

/// How often the light along the edges moves on, at most, per second.
const FPS: f64 = 30.0;
/// Waves of light across the picture's width and height together.
const WAVES: f64 = 3.0;

/// How bright an edge pixel at `(x, y)` of a `w` by `h` picture is at time `t` (seconds,
/// already scaled by speed), 0 to 1, before its strength: a light that runs diagonally across.
pub fn light(x: u32, y: u32, w: u32, h: u32, t: f64) -> f64 {
    let along = (f64::from(x) + f64::from(y)) / f64::from((w + h).max(1));
    let wave = (std::f64::consts::TAU * (along * WAVES - t * 0.25)).cos();
    0.45 + 0.55 * (0.5 + 0.5 * wave)
}

/// A room-edges source with its edges found.
pub struct RoomEdgesSource {
    width: u32,
    height: u32,
    /// Edge pixels: index into the picture and strength.
    lines: Vec<(usize, u8)>,
    color: [f32; 4],
    speed: f32,
    /// How far the light has run, carried on smoothly when the speed changes.
    phase: Phase,
    frame: Arc<Frame>,
    last_t: Option<f64>,
}

impl RoomEdgesSource {
    /// Edges `width` by `height`, `strength` one byte per pixel (0 off the edges).
    pub fn new(width: u32, height: u32, strength: &[u8], color: [f32; 4], speed: f32) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        let lines = strength
            .iter()
            .take((w * h) as usize)
            .enumerate()
            .filter(|(_, &s)| s > 0)
            .map(|(i, &s)| (i, s))
            .collect();
        Self {
            width: w,
            height: h,
            lines,
            color,
            speed,
            phase: Phase::new(speed),
            frame: Arc::new(Frame::solid(w, h, [0, 0, 0, 0])),
            last_t: None,
        }
    }

    /// The picture at time `t` (seconds).
    fn draw(&mut self, t: f64) {
        let ts = self.phase.at(t);
        let frame = Arc::make_mut(&mut self.frame);
        let c = self.color.map(|v| f64::from(v.clamp(0.0, 1.0)));
        for &(i, s) in &self.lines {
            let (x, y) = (
                (i % self.width as usize) as u32,
                (i / self.width as usize) as u32,
            );
            let v = light(x, y, self.width, self.height, ts);
            let px = &mut frame.rgba[i * 4..i * 4 + 4];
            px[0] = (v * c[0] * 255.0).round() as u8;
            px[1] = (v * c[1] * 255.0).round() as u8;
            px[2] = (v * c[2] * 255.0).round() as u8;
            px[3] = (f64::from(s) * c[3]).round() as u8;
        }
    }
}

impl FrameSource for RoomEdgesSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let due = match self.last_t {
            None => true,
            Some(_) if self.speed == 0.0 => false,
            Some(last) => (t - last).abs() >= 1.0 / FPS,
        };
        if due {
            self.draw(t);
            self.last_t = Some(t);
        }
        Some(Arc::clone(&self.frame))
    }
    fn is_live(&self) -> bool {
        true
    }
    fn rests(&self) -> bool {
        true
    }
    fn set_playback(&mut self, _playback: &Playback) {}
    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::RoomEdges { color, speed, .. } = kind {
            if (*color, *speed) != (self.color, self.speed) {
                self.color = *color;
                self.phase.set_speed(*speed);
                self.speed = *speed;
                self.last_t = None;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_lit_in_their_colour_and_the_rest_is_clear() {
        let mut strength = vec![0u8; 8 * 4];
        strength[9] = 255;
        strength[10] = 100;
        let mut s = RoomEdgesSource::new(8, 4, &strength, [1.0, 0.5, 0.0, 1.0], 1.0);
        assert!(s.is_live() && s.rests());
        let f = s.frame(0.0).unwrap();
        assert_eq!((f.width, f.height), (8, 4));
        assert_eq!(f.pixel(0, 0), [0, 0, 0, 0]);
        let on = f.pixel(1, 1);
        assert_eq!(on[3], 255);
        assert_eq!(on[2], 0);
        assert!(on[0] > 100 && on[1] > 50, "{on:?}");
        assert_eq!(f.pixel(2, 1)[3], 100);
        // The light moves on, but not more often than it has to.
        let same = s.frame(0.01).unwrap();
        assert!(Arc::ptr_eq(&f, &same) || f == same);
        let later = s.frame(1.0).unwrap();
        assert_ne!(later.pixel(1, 1), on);
        // Speed zero holds it still; a new colour shows at once.
        s.configure(&SourceKind::RoomEdges {
            projector: "p".into(),
            color: [0.0, 1.0, 0.0, 0.5],
            speed: 0.0,
        });
        let still = s.frame(1.02).unwrap().pixel(1, 1);
        assert_eq!(still[0], 0);
        assert_eq!(still[3], 128);
        assert_eq!(s.frame(9.0).unwrap().pixel(1, 1), still);
        s.configure(&SourceKind::Solid { color: [1.0; 4] });
    }

    #[test]
    fn a_new_speed_carries_the_light_on_from_where_it_is() {
        let strength = vec![255u8; 8 * 4];
        let edges = |speed| SourceKind::RoomEdges {
            projector: "p".into(),
            color: [1.0; 4],
            speed,
        };
        let mut s = RoomEdgesSource::new(8, 4, &strength, [1.0; 4], 1.0);
        let before = s.frame(120.0).unwrap();
        s.configure(&edges(4.0));
        assert_eq!(*s.frame(120.0).unwrap(), *before, "no jump");
        let later = s.frame(120.5).unwrap();
        let mut at_speed_one = RoomEdgesSource::new(8, 4, &strength, [1.0; 4], 1.0);
        assert_eq!(
            *later,
            *at_speed_one.frame(122.0).unwrap(),
            "half a second at four times the speed is two seconds on"
        );
    }

    #[test]
    fn the_light_runs_between_dim_and_full() {
        for t in [0.0, 0.3, 1.7] {
            for (x, y) in [(0, 0), (5, 9), (99, 40)] {
                let v = light(x, y, 100, 50, t);
                assert!((0.45..=1.0).contains(&v), "{v}");
            }
        }
        assert!((light(0, 0, 100, 50, 0.0) - 1.0).abs() < 1e-12);
    }
}
