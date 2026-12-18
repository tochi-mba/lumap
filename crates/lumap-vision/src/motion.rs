//! Brightness-normalised motion and presence zones.
use crate::expect::{too_dark_to_judge, ExpectedRange};
use crate::Gray;
use lumap_core::geom::Vec2;

/// Background memory time constant in seconds (gives ~0.015 per frame at 30 fps).
const BG_TAU: f64 = 2.2;
/// Per-pixel noise adaptation time constant in seconds.
const NOISE_TAU: f64 = 8.0;
/// Baseline sensor noise floor in grey levels.
const MIN_NOISE: f32 = 4.0;
/// Minimum absolute delta above background to count as motion above noise.
const MIN_DELTA: f32 = 10.0;

/// Running-background motion detector.
pub struct MotionDetector {
    background: Vec<f32>,
    /// Per-pixel running noise estimate in grey levels.
    noise: Vec<f32>,
    /// The last picture, its brightness evened out as the background's is.
    latest: Vec<f32>,
    motion: Gray,
    ready: bool,
    too_dark: bool,
    last_t: Option<f64>,
}
impl MotionDetector {
    /// Creates a detector.
    pub fn new(w: u32, h: u32) -> Self {
        let n = w as usize * h as usize;
        Self {
            background: vec![0.0; n],
            noise: vec![MIN_NOISE; n],
            latest: vec![0.0; n],
            motion: Gray::new(w, h),
            ready: false,
            too_dark: false,
            last_t: None,
        }
    }
    /// Updates from a camera frame while ignoring global exposure changes (assumes 30 fps).
    pub fn update(&mut self, f: &Gray) {
        let t = self.last_t.map_or(0.0, |prev| prev + 1.0 / 30.0);
        self.update_expected(f, None, t);
    }

    /// Updates from camera frame `f` at `t` seconds, subtracting any expected projected light
    /// `expected` (with exposure fit) and using a time-constant background outside projector reach.
    pub fn update_expected(&mut self, f: &Gray, expected: Option<&ExpectedRange>, t: f64) {
        if f.width != self.motion.width || f.height != self.motion.height {
            *self = Self::new(f.width, f.height);
        }
        let n = f.data.len();
        if n == 0 {
            return;
        }
        let dt = self
            .last_t
            .map_or(1.0 / 30.0, |prev| (t - prev).clamp(1e-3, 1.0));
        self.last_t = Some(t);
        let alpha = (1.0 - (-dt / BG_TAU).exp()) as f32;
        let alpha_noise = (1.0 - (-dt / NOISE_TAU).exp()) as f32;
        self.too_dark = too_dark_to_judge(f);

        let exp =
            expected.filter(|e| e.width == f.width && e.height == f.height && e.lo.len() == n);
        let mean = if exp.is_none() {
            f.data.iter().map(|&v| f32::from(v)).sum::<f32>() / n as f32
        } else {
            0.0
        };

        for (i, &v) in f.data.iter().enumerate() {
            let obs = f32::from(v);
            let normal = match exp {
                Some(e) if e.reach[i] => {
                    let lo = f32::from(e.lo[i]);
                    let hi = f32::from(e.hi[i]);
                    let residual = if obs < lo {
                        obs - lo
                    } else if obs > hi {
                        obs - hi
                    } else {
                        0.0
                    };
                    128.0 + residual
                }
                Some(e) => (obs - e.offset) / e.gain.max(0.25),
                None => obs - mean + 128.0,
            };
            if self.ready {
                let d = (normal - self.background[i]).abs();
                let thresh = (self.noise[i] * 2.5).max(MIN_DELTA);
                self.motion.data[i] = if d > thresh {
                    (d * 5.0).clamp(0.0, 255.0) as u8
                } else {
                    if d < self.noise[i] * 3.0 {
                        self.noise[i] = (self.noise[i] * (1.0 - alpha_noise) + d * alpha_noise)
                            .clamp(2.5, 24.0);
                    }
                    0
                };
                self.background[i] = self.background[i] * (1.0 - alpha) + normal * alpha;
            } else {
                self.background[i] = normal;
            }
            self.latest[i] = normal;
        }
        self.ready = true;
    }

    /// True when the last picture was too dark to judge whether anyone is in the room.
    #[must_use]
    pub fn cannot_see(&self) -> bool {
        self.too_dark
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
    /// Motion over the whole picture, `0..=1`, counting only connected patches of at least a
    /// third of a percent of the picture standing well above per-pixel noise, and where it is:
    /// the motion-weighted centre in normalised picture coordinates, or `None` when nothing moves.
    pub fn presence(&self) -> (f64, Option<Vec2>) {
        let (w, h) = (self.motion.width as usize, self.motion.height as usize);
        let n = w * h;
        if n == 0 || !self.ready || self.too_dark {
            return (0.0, None);
        }
        let min_area = ((n as f64 / 300.0).ceil() as usize).max(2);
        let mut seen = vec![false; n];
        let mut stack = Vec::new();
        let mut patch = Vec::new();
        let (mut total_v, mut total_px, mut sx, mut sy) = (0.0, 0usize, 0.0, 0.0);

        for start in 0..n {
            if self.motion.data[start] == 0 || seen[start] {
                continue;
            }
            seen[start] = true;
            stack.push(start);
            patch.clear();
            while let Some(i) = stack.pop() {
                patch.push(i);
                let (x, y) = (i % w, i / w);
                for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let (xx, yy) = (x as isize + dx, y as isize + dy);
                    if xx >= 0 && yy >= 0 && xx < w as isize && yy < h as isize {
                        let j = yy as usize * w + xx as usize;
                        if self.motion.data[j] > 0 && !seen[j] {
                            seen[j] = true;
                            stack.push(j);
                        }
                    }
                }
            }
            if patch.len() < min_area {
                continue;
            }
            for &i in &patch {
                let v = f64::from(self.motion.data[i]) / 255.0;
                let (x, y) = (i % w, i / w);
                total_v += v;
                total_px += 1;
                sx += v * (x as f64 + 0.5);
                sy += v * (y as f64 + 0.5);
            }
        }
        if total_px == 0 || total_v <= 1e-9 {
            return (0.0, None);
        }
        let patch_frac = total_px as f64 / n as f64;
        let mean_v = total_v / total_px as f64;
        let energy = (patch_frac * 20.0 * mean_v).clamp(0.0, 1.0);
        let centre = Vec2::new(sx / total_v / w as f64, sy / total_v / h as f64);
        (energy, Some(centre))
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
#[allow(clippy::unwrap_used)]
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

    #[test]
    fn same_result_at_5_and_30_fps_and_small_figure_wakes_while_noise_does_not() {
        let run = |fps: usize| {
            let mut m = MotionDetector::new(160, 90);
            let mut out = Vec::new();
            for k in 0..fps * 5 {
                let t = k as f64 / fps as f64;
                let g = Gray::from_fn(160, 90, |x, y| {
                    // Somebody enters at t = 1..2 s, then stands still at (70..78, 30..40) (~0.55%).
                    if t >= 1.0 && (70..78).contains(&x) && (30..40).contains(&y) {
                        180
                    } else {
                        50
                    }
                });
                m.update_expected(&g, None, t);
                if (t - 1.2).abs() < 0.11 || (t - 4.8).abs() < 0.11 {
                    out.push((t, m.presence().0));
                }
            }
            out
        };
        let r30 = run(30);
        let r5 = run(5);
        // Right after appearing (t ~ 1.2 s), both wake the room (>= 0.06).
        assert!(r30[0].1 >= 0.06, "30fps early: {r30:?}");
        assert!(r5[0].1 >= 0.06, "5fps early: {r5:?}");
        // After ~3.8 s standing still, both have adapted at the same rate per second (< 0.03).
        let last30 = r30.last().unwrap().1;
        let last5 = r5.last().unwrap().1;
        assert!(
            (last30 - last5).abs() < 0.02,
            "30fps={last30}, 5fps={last5}"
        );

        // Scattered single-pixel speckles do not pass the 1/3% connected-patch requirement.
        let mut m = MotionDetector::new(160, 90);
        m.update_expected(&Gray::from_fn(160, 90, |_, _| 50), None, 0.0);
        m.update_expected(
            &Gray::from_fn(
                160,
                90,
                |x, y| if x % 8 == 0 && y % 8 == 0 { 250 } else { 50 },
            ),
            None,
            0.1,
        );
        assert_eq!(m.presence(), (0.0, None));

        // Too dark to judge sets cannot_see and produces no motion.
        m.update_expected(&Gray::from_fn(160, 90, |_, _| 3), None, 0.2);
        assert!(m.cannot_see());
        assert_eq!(m.presence(), (0.0, None));
    }

    #[test]
    fn moving_look_subtracted_by_expected_range_gives_zero_motion_and_flat_zone_meters() {
        use crate::correspondence::Correspondence;
        use crate::expect::{Expect, ScanView, SHOWN_H, SHOWN_W};
        use std::sync::Arc;

        let mut proj = Vec::with_capacity((SHOWN_W * SHOWN_H) as usize);
        for y in 0..SHOWN_H {
            for x in 0..SHOWN_W {
                proj.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        let scan = ScanView {
            corr: Arc::new(Correspondence {
                cam_w: SHOWN_W,
                cam_h: SHOWN_H,
                proj_w: SHOWN_W,
                proj_h: SHOWN_H,
                proj,
                confidence: vec![255; (SHOWN_W * SHOWN_H) as usize],
                band: Vec::new(),
            }),
            white: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 210)),
            black: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 20)),
        };
        let mut exp = Expect::new();
        exp.set_scan("left", scan.clone(), Some(1.5));
        let mut det = MotionDetector::new(SHOWN_W, SHOWN_H);
        let zone = [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.9, 0.1),
            Vec2::new(0.9, 0.9),
            Vec2::new(0.1, 0.9),
        ];

        let look = |t: f64| {
            Gray::from_fn(SHOWN_W, SHOWN_H, |x, _| {
                let cx = ((t * 0.6).sin() * 0.5 + 0.5) * f64::from(SHOWN_W);
                let dist = (f64::from(x) - cx).abs();
                (30.0 + (1.0 - (dist / 24.0).min(1.0)) * 210.0) as u8
            })
        };
        for k in 0..100 {
            let t = f64::from(k) * 0.05;
            exp.push_shown("left", &look(t), t);
            let shown_cam = look((t - 1.5).max(0.0));
            let cam = Gray::from_fn(SHOWN_W, SHOWN_H, |x, y| {
                let b = f64::from(scan.black.get(x, y));
                let w = f64::from(scan.white.get(x, y));
                let s = f64::from(shown_cam.get(x, y)) / 255.0;
                (b + (w - b) * s).clamp(0.0, 255.0) as u8
            });
            let range = exp.observe(&cam, t);
            det.update_expected(&cam, range.as_ref(), t);
            if t >= 2.0 {
                assert_eq!(det.presence(), (0.0, None), "t={t}");
                assert!(det.zone(&zone, 1.0) < 1e-9, "zone not flat at t={t}");
            }
        }
    }
}
