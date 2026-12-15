//! Brightness-normalised motion and presence zones.
use crate::Gray;
use lumap_core::geom::Vec2;
/// Running-background motion detector.
pub struct MotionDetector {
    background: Vec<f32>,
    /// The last picture, its brightness evened out as the background's is.
    latest: Vec<f32>,
    motion: Gray,
    ready: bool,
}
impl MotionDetector {
    /// Creates a detector.
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            background: vec![0.0; w as usize * h as usize],
            latest: vec![0.0; w as usize * h as usize],
            motion: Gray::new(w, h),
            ready: false,
        }
    }
    /// Updates from a camera frame while ignoring global exposure changes.
    pub fn update(&mut self, f: &Gray) {
        if f.width != self.motion.width || f.height != self.motion.height {
            *self = Self::new(f.width, f.height);
        }
        let mean = f.data.iter().map(|&v| f32::from(v)).sum::<f32>() / f.data.len().max(1) as f32;
        for (i, &v) in f.data.iter().enumerate() {
            let normal = f32::from(v) - mean + 128.0;
            if self.ready {
                let d = (normal - self.background[i]).abs();
                self.motion.data[i] = (d * 5.0).clamp(0.0, 255.0) as u8;
                self.background[i] = self.background[i] * 0.985 + normal * 0.015;
            } else {
                self.background[i] = normal;
            }
            self.latest[i] = normal;
        }
        self.ready = true;
    }
    /// Motion amount inside a normalised polygon.
    pub fn zone(&self, poly: &[Vec2], sensitivity: f64) -> f64 {
        if poly.len() < 3 {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut n = 0;
        for y in 0..self.motion.height {
            for x in 0..self.motion.width {
                let p = Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(self.motion.width),
                    (f64::from(y) + 0.5) / f64::from(self.motion.height),
                );
                if inside(p, poly) {
                    sum += f64::from(self.motion.get(x, y)) / 255.0;
                    n += 1;
                }
            }
        }
        if n == 0 {
            0.0
        } else {
            (sum / f64::from(n) * sensitivity * 5.0).clamp(0.0, 1.0)
        }
    }
    /// Motion over the whole picture, `0..=1` (as [`Self::zone`] of the whole frame at
    /// sensitivity 1), and where it is: the motion-weighted centre in normalised picture
    /// coordinates, or `None` when nothing moves. What room presence reads, so it needs no
    /// zone of its own.
    pub fn presence(&self) -> (f64, Option<Vec2>) {
        let (w, h) = (self.motion.width, self.motion.height);
        let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
        let mut n = 0u64;
        for y in 0..h {
            for x in 0..w {
                let v = f64::from(self.motion.get(x, y)) / 255.0;
                n += 1;
                // Faint sensor noise says nothing about where somebody is.
                if v >= 0.2 {
                    sum += v;
                    sx += v * (f64::from(x) + 0.5);
                    sy += v * (f64::from(y) + 0.5);
                }
            }
        }
        if n == 0 {
            return (0.0, None);
        }
        let all: f64 = self.motion.data.iter().map(|&v| f64::from(v) / 255.0).sum();
        #[allow(clippy::cast_precision_loss)]
        let energy = (all / n as f64 * 5.0).clamp(0.0, 1.0);
        let centre =
            (sum > 1e-9).then(|| Vec2::new(sx / sum / f64::from(w), sy / sum / f64::from(h)));
        (energy, centre)
    }

    /// Debug motion image.
    pub fn motion_image(&self) -> Gray {
        self.motion.clone()
    }
}
/// Places looked at across and down, in a zone and in the whole picture.
const LOOKS: usize = 16;
/// A zone that went quiet and differs by this much (on [`MotionDetector::zone`]'s scale) from
/// how it looked empty has somebody in it.
const SOMEBODY: f64 = 0.25;
/// Somebody who has not moved for this long, in seconds, is taken to be a changed room.
const FORGET: f64 = 300.0;

/// Whether somebody stands still in one zone.
///
/// A zone measures movement against a background that learns, so whoever stands still fades
/// into it within seconds and shows as movement again when they leave. This remembers how the
/// zone looked before anybody came: when it goes quiet again and does not look like that,
/// they are still there.
#[derive(Debug, Clone, Default)]
pub struct Stay {
    poly: Vec<Vec2>,
    /// The zone and the whole picture, as they were when nobody was there.
    empty: Option<(Vec<f32>, Vec<f32>)>,
    moving: bool,
    stays: bool,
    moved_at: f64,
}

impl Stay {
    /// Takes the zone's reading `value` from `m` at `t` seconds; `on` and `off` are the
    /// readings movement starts and ends at. True while somebody stands still in it.
    pub fn update(
        &mut self,
        m: &MotionDetector,
        (poly, sensitivity): (&[Vec2], f64),
        value: f64,
        (on, off): (f64, f64),
        t: f64,
    ) -> bool {
        if self.poly != poly {
            *self = Self {
                poly: poly.to_vec(),
                ..Self::default()
            };
        }
        if value >= on {
            self.moving = true;
            self.moved_at = t;
        }
        if value > off {
            return self.stays;
        }
        if std::mem::take(&mut self.moving) {
            let now = (m.look(&m.latest, poly), m.look(&m.latest, &WHOLE));
            self.stays = self.empty.as_ref().is_some_and(|empty| {
                // Somebody elsewhere in the picture shifts its evened brightness: what most
                // of the picture changed by is not a change in the zone.
                let mut all: Vec<f32> = empty.1.iter().zip(&now.1).map(|(a, b)| b - a).collect();
                all.sort_by(f32::total_cmp);
                let shift = all.get(all.len() / 2).copied().unwrap_or(0.0);
                let off = empty
                    .0
                    .iter()
                    .zip(&now.0)
                    .map(|(a, b)| (b - a - shift).abs());
                let off = f64::from(off.sum::<f32>()) / empty.0.len().max(1) as f64;
                off * 5.0 / 255.0 * sensitivity * 5.0 > SOMEBODY
            });
        }
        if t - self.moved_at > FORGET {
            self.stays = false;
        }
        if !self.stays {
            self.empty = Some((m.look(&m.background, poly), m.look(&m.background, &WHOLE)));
        }
        self.stays
    }
}

const WHOLE: [Vec2; 4] = [
    Vec2::new(0.0, 0.0),
    Vec2::new(1.0, 0.0),
    Vec2::new(1.0, 1.0),
    Vec2::new(0.0, 1.0),
];

impl MotionDetector {
    /// What `picture` (one of this detector's) shows inside `poly`: the mean of a small patch
    /// at each of a grid of places.
    fn look(&self, picture: &[f32], poly: &[Vec2]) -> Vec<f32> {
        let (w, h) = (self.motion.width as usize, self.motion.height as usize);
        if w == 0 || h == 0 {
            return Vec::new();
        }
        let ends = |of: fn(&Vec2) -> f64| {
            let v = poly.iter().map(of);
            (
                v.clone().fold(f64::INFINITY, f64::min).clamp(0.0, 1.0),
                v.fold(f64::NEG_INFINITY, f64::max).clamp(0.0, 1.0),
            )
        };
        let ((x0, x1), (y0, y1)) = (ends(|p| p.x), ends(|p| p.y));
        let along = |i: usize, a: f64, b: f64| a + (i as f64 + 0.5) / LOOKS as f64 * (b - a);
        let mut out = Vec::new();
        for j in 0..LOOKS {
            for i in 0..LOOKS {
                let p = Vec2::new(along(i, x0, x1), along(j, y0, y1));
                if !inside(p, poly) {
                    continue;
                }
                let (cx, cy) = ((p.x * w as f64) as usize, (p.y * h as f64) as usize);
                let (mut sum, mut n) = (0.0f32, 0.0f32);
                for y in cy.saturating_sub(2)..(cy + 3).min(h) {
                    for x in cx.saturating_sub(2)..(cx + 3).min(w) {
                        sum += picture[y * w + x];
                        n += 1.0;
                    }
                }
                out.push(if n > 0.0 { sum / n } else { 0.0 });
            }
        }
        out
    }
}

fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut yes = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            yes = !yes;
        }
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_is_how_much_moves_and_where() {
        let mut m = MotionDetector::new(16, 8);
        let (still, nowhere) = m.presence();
        assert!(still.abs() < 1e-12 && nowhere.is_none());
        m.update(&Gray::from_fn(16, 8, |_, _| 50));
        let (first, none) = m.presence();
        assert!(
            first.abs() < 1e-12 && none.is_none(),
            "one frame shows no motion"
        );
        // Somebody appears in the bottom right corner.
        m.update(&Gray::from_fn(16, 8, |x, y| {
            if x >= 14 && y >= 6 {
                255
            } else {
                50
            }
        }));
        let (energy, centre) = m.presence();
        assert!(energy > 0.1, "{energy}");
        let c = centre.unwrap_or_else(|| panic!("it moved somewhere"));
        assert!((c.x - 15.0 / 16.0).abs() < 1e-6, "{c:?}");
        assert!((c.y - 7.0 / 8.0).abs() < 1e-6, "{c:?}");
    }

    /// Thirty pictures a second of a wall with a little noise, and somebody in front of it
    /// while `there` says so (by the second): when the zone was pressed, as the app counts it.
    fn presses(seconds: usize, there: impl Fn(f64) -> bool) -> Vec<f64> {
        use lumap_core::cammap::{CamEvent, CamKey, Presses, PRESS_AT, RELEASE_AT};
        let zone = [
            Vec2::new(0.31, 0.22),
            Vec2::new(0.63, 0.22),
            Vec2::new(0.63, 1.0),
            Vec2::new(0.31, 1.0),
        ];
        let mut m = MotionDetector::new(80, 45);
        let (mut stay, mut presses) = (Stay::default(), Presses::default());
        let dice = std::cell::Cell::new(7u32);
        let mut out = Vec::new();
        for k in 0..seconds * 30 {
            let t = k as f64 / 30.0;
            let somebody = there(t);
            m.update(&Gray::from_fn(80, 45, |x, y| {
                dice.set(dice.get().wrapping_mul(1_103_515_245).wrapping_add(12_345));
                let noise = (dice.get() >> 16) % 4;
                let v = if somebody && (30..45).contains(&x) && y >= 12 {
                    45 + (x * 3 + y * 5) % 11
                } else {
                    110 + (x * 7 + y * 13) % 9
                };
                (v + noise) as u8
            }));
            let value = m.zone(&zone, 1.0);
            let stays = stay.update(&m, (&zone, 1.0), value, (PRESS_AT, RELEASE_AT), t);
            let staying = if stays {
                vec!["door".to_string()]
            } else {
                vec![]
            };
            let key = CamKey::Zone {
                zone: "door".into(),
            };
            if !presses
                .tick(&[CamEvent { key, value }], &staying)
                .is_empty()
            {
                out.push(t);
            }
        }
        out
    }

    #[test]
    fn one_visit_is_one_press_however_long_somebody_stands_still() {
        // In at 5 s, still until 25 s, out; somebody else from 37 s to 40 s.
        let at = presses(50, |t| {
            (5.0..25.0).contains(&t) || (37.0..40.0).contains(&t)
        });
        assert_eq!(at.len(), 2, "{at:?}");
        assert!(
            (at[0] - 5.0).abs() < 0.2 && (at[1] - 37.0).abs() < 0.2,
            "{at:?}"
        );
        // Two people walk through, one after the other: two visits.
        let at = presses(30, |t| (5.0..6.0).contains(&t) || (18.0..19.0).contains(&t));
        assert_eq!(at.len(), 2, "{at:?}");
        assert!(presses(10, |_| false).is_empty());
    }
}
