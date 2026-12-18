//! Track a compact bright torch or laser spot against projected light or a learned background.
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
/// Detection limits.
#[derive(Debug, Clone)]
pub struct SpotSettings {
    /// Minimum luma brightness above background.
    pub min_brightness: u8,
    /// Minimum spot component area in pixels.
    pub min_area: u32,
    /// Maximum spot component area in pixels.
    pub max_area: u32,
    /// Optional target RGB colour to weight toward.
    pub prefer_color: Option<[u8; 3]>,
}
impl Default for SpotSettings {
    fn default() -> Self {
        Self {
            min_brightness: 220,
            min_area: 1,
            max_area: 400,
            prefer_color: None,
        }
    }
}
/// A detected spot.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    /// Detected spot centroid in camera pixels.
    pub pos: Vec2,
    /// Peak integrated brightness score.
    pub strength: f64,
}
/// Adaptive low-pass filter using the One Euro rule.
#[derive(Debug, Clone, Copy)]
pub struct OneEuro {
    value: Option<f64>,
    derivative: f64,
    last_t: Option<f64>,
    /// Minimum cutoff frequency in Hz.
    pub min_cutoff: f64,
    /// Speed coefficient (higher reduces lag on fast motion).
    pub beta: f64,
    /// Derivative filter cutoff frequency in Hz.
    pub d_cutoff: f64,
}
impl OneEuro {
    /// Creates a filter.
    pub fn new(min_cutoff: f64, beta: f64, d_cutoff: f64) -> Self {
        Self {
            value: None,
            derivative: 0.0,
            last_t: None,
            min_cutoff,
            beta,
            d_cutoff,
        }
    }
    fn alpha(cut: f64, dt: f64) -> f64 {
        let tau = 1.0 / (std::f64::consts::TAU * cut.max(1e-4));
        1.0 / (1.0 + tau / dt.max(1e-4))
    }
    /// Filters one scalar sample.
    pub fn filter(&mut self, v: f64, t: f64) -> f64 {
        let Some(old) = self.value else {
            self.value = Some(v);
            self.last_t = Some(t);
            return v;
        };
        let dt = (t - self.last_t.unwrap_or(t - 1.0 / 60.0)).max(1e-4);
        let d = (v - old) / dt;
        self.derivative += Self::alpha(self.d_cutoff, dt) * (d - self.derivative);
        let a = Self::alpha(self.min_cutoff + self.beta * self.derivative.abs(), dt);
        let out = old + a * (v - old);
        self.value = Some(out);
        self.last_t = Some(t);
        out
    }
}
/// How much brighter than everything known to be there a pixel must be to count as the spot.
const OUTSHINE: f32 = 24.0;
/// How long a spot that is not seen any more is still reported where it was, in seconds.
const KEEP: f64 = 0.15;
/// A floor this bright leaves the camera no room to see a spot above it: the camera saturates
/// before a torch can outshine the projector there, so the pixel says nothing either way.
const UNKNOWN_FLOOR: u8 = 255 - OUTSHINE as u8;
/// How many frames a spot that went over light the camera cannot see past is held where it
/// was last seen, so a stroke painted across bright paint carries on instead of lifting...
const HOLD_FRAMES: u32 = 12;
/// ...and for at most this long, in seconds, however slow the camera.
const HOLD_SECONDS: f64 = 1.0;

/// Where the tracker last saw a spot, unfiltered, and how big it was.
#[derive(Debug, Clone, Copy)]
struct LastSeen {
    spot: Spot,
    t: f64,
    raw: Vec2,
    radius: f64,
    missed: u32,
}

/// Bright-blob tracker.
pub struct SpotTracker {
    s: SpotSettings,
    background: Vec<f32>,
    size: (u32, u32),
    fx: OneEuro,
    fy: OneEuro,
    last: Option<LastSeen>,
    hot: Vec<bool>,
    seen: Vec<bool>,
    stack: Vec<usize>,
}
impl SpotTracker {
    /// Creates a tracker.
    pub fn new(s: SpotSettings) -> Self {
        Self {
            s,
            background: Vec::new(),
            size: (0, 0),
            fx: OneEuro::new(1.0, 0.02, 1.0),
            fy: OneEuro::new(1.0, 0.02, 1.0),
            last: None,
            hot: Vec::new(),
            seen: Vec::new(),
            stack: Vec::new(),
        }
    }
    /// Clears history.
    pub fn reset(&mut self) {
        self.background.clear();
        self.last = None;
    }
    /// Analyses one frame and chooses the strongest compact connected blob. `expected`, the
    /// size of the frame, is the brightest the camera should see each pixel from light that
    /// is known to be there (what a projector shows): a pixel only counts when it outshines
    /// both that and the background the tracker has learned, so a projected picture, the
    /// paint the spot itself has drawn included, is never taken for the spot.
    pub fn update(&mut self, f: &Rgba, expected: Option<&Gray>, t: f64) -> Option<Spot> {
        self.update_inner(f, None, expected, t)
    }

    /// Analyses one frame using both the shared [`crate::expect::ExpectedRange`] (exposure-fitted)
    /// and any extra per-pixel `floor` (e.g. live light-paint strokes or saturated colours).
    pub fn update_expected(
        &mut self,
        f: &Rgba,
        expected: Option<&crate::expect::ExpectedRange>,
        extra_floor: Option<&Gray>,
        t: f64,
    ) -> Option<Spot> {
        self.update_inner(f, expected, extra_floor, t)
    }

    #[allow(clippy::too_many_lines)]
    fn update_inner(
        &mut self,
        f: &Rgba,
        expected_range: Option<&crate::expect::ExpectedRange>,
        expected: Option<&Gray>,
        t: f64,
    ) -> Option<Spot> {
        let n = f.width as usize * f.height as usize;
        if self.size != (f.width, f.height) || self.background.len() != n {
            self.size = (f.width, f.height);
            self.background = vec![0.0; n];
        }
        let max_area = if self.s.max_area == SpotSettings::default().max_area {
            self.s.max_area.max((n / 200) as u32)
        } else {
            self.s.max_area
        };
        let range = expected_range
            .filter(|r| r.width == f.width && r.height == f.height && r.hi.len() == n);
        self.hot.fill(false);
        self.hot.resize(n, false);
        self.seen.fill(false);
        self.seen.resize(n, false);
        self.stack.clear();
        for (i, is_hot) in self.hot.iter_mut().enumerate() {
            let p = &f.data[i * 4..i * 4 + 3];
            let bright = *p.iter().max().unwrap_or(&0);
            let known_gray = expected
                .and_then(|g| g.data.get(i))
                .copied()
                .map_or(0.0, f32::from);
            let known_range = range
                .filter(|r| r.reach[i])
                .map_or(0.0, |r| f32::from(r.hi[i]));
            let known = known_gray.max(known_range);
            let base = self.background[i].max(known);
            let color_ok = self.s.prefer_color.is_none_or(|want| {
                let d = (0..3)
                    .map(|c| (i32::from(p[c]) - i32::from(want[c])).unsigned_abs())
                    .sum::<u32>();
                d < 280
            });
            let min_b = if range.is_some_and(|r| r.reach[i]) {
                self.s.min_brightness.min(180)
            } else {
                self.s.min_brightness
            };
            *is_hot = bright >= min_b && f32::from(bright) > base + OUTSHINE && color_ok;
            self.background[i] = if self.background[i] == 0.0 {
                f32::from(bright)
            } else {
                self.background[i] * 0.995 + f32::from(bright) * 0.005
            };
        }
        let mut best: Option<(f64, Vec2, usize)> = None;
        for start in 0..n {
            if !self.hot[start] || self.seen[start] {
                continue;
            }
            self.stack.clear();
            self.stack.push(start);
            self.seen[start] = true;
            let (mut sx, mut sy, mut weight, mut count) = (0.0, 0.0, 0.0, 0usize);
            while let Some(i) = self.stack.pop() {
                let (x, y) = (i % f.width as usize, i / f.width as usize);
                let b = f64::from(*f.data[i * 4..i * 4 + 3].iter().max().unwrap_or(&0));
                sx += (x as f64 + 0.5) * b;
                sy += (y as f64 + 0.5) * b;
                weight += b;
                count += 1;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    if xx >= 0 && yy >= 0 && xx < i64::from(f.width) && yy < i64::from(f.height) {
                        let j = yy as usize * f.width as usize + xx as usize;
                        if self.hot[j] && !self.seen[j] {
                            self.seen[j] = true;
                            self.stack.push(j);
                        }
                    }
                }
            }
            if count >= self.s.min_area as usize && count <= max_area as usize {
                let score = weight / (count as f64).sqrt();
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, Vec2::new(sx / weight, sy / weight), count));
                }
            }
        }
        if let Some((_, p, count)) = best {
            let spot = Spot {
                pos: Vec2::new(self.fx.filter(p.x, t), self.fy.filter(p.y, t)),
                strength: (count as f64 / f64::from(max_area.max(1)))
                    .sqrt()
                    .clamp(0.0, 1.0),
            };
            self.last = Some(LastSeen {
                spot,
                t,
                raw: p,
                radius: (count as f64 / std::f64::consts::PI).sqrt() + 2.0,
                missed: 0,
            });
            return Some(spot);
        }
        let last = self.last.as_mut()?;
        last.missed = last.missed.saturating_add(1);
        let since = t - last.t;
        // Gone over light the camera cannot see past (bright paint saturating it): the spot
        // may well still be there, so it is held for a few frames rather than lifted.
        let unknown = expected.is_some_and(|g| unknown_near(g, last.raw, last.radius))
            || range.is_some_and(|r| unknown_near_range(r, last.raw, last.radius));
        let held =
            since <= KEEP || (unknown && last.missed <= HOLD_FRAMES && since <= HOLD_SECONDS);
        held.then_some(last.spot)
    }
}

fn unknown_near_range(range: &crate::expect::ExpectedRange, at: Vec2, radius: f64) -> bool {
    if range.width == 0 || range.height == 0 {
        return false;
    }
    let (w, h) = (i64::from(range.width), i64::from(range.height));
    let r = radius.ceil() as i64;
    let (cx, cy) = (at.x.floor() as i64, at.y.floor() as i64);
    for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
        for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
            let (dx, dy) = ((x - cx) as f64, (y - cy) as f64);
            let idx = (y * w + x) as usize;
            if dx.hypot(dy) <= radius && range.reach[idx] && range.hi[idx] >= UNKNOWN_FLOOR {
                return true;
            }
        }
    }
    false
}

/// True when some pixel of `floor` within `radius` of `at` is too bright for a spot to be seen
/// above it (see [`UNKNOWN_FLOOR`]).
fn unknown_near(floor: &Gray, at: Vec2, radius: f64) -> bool {
    if floor.width == 0 || floor.height == 0 {
        return false;
    }
    let (w, h) = (i64::from(floor.width), i64::from(floor.height));
    let r = radius.ceil() as i64;
    let (cx, cy) = (at.x.floor() as i64, at.y.floor() as i64);
    for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
        for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
            let (dx, dy) = ((x - cx) as f64, (y - cy) as f64);
            if dx.hypot(dy) <= radius && floor.data[(y * w + x) as usize] >= UNKNOWN_FLOOR {
                return true;
            }
        }
    }
    false
}

/// Detected controller optical beacon in camera pixel & normalised coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeaconHit {
    /// Normalised `(x, y)` in `0.0..=1.0` inside the camera frame.
    pub camera_pos: Vec2,
    /// Camera pixel coordinates `(x, y)` of the beacon's energy centroid.
    pub camera_px: [u32; 2],
    /// Detection confidence in `0.0..=1.0`.
    pub confidence: f64,
}

/// Locates a compact lit optical beacon (such as the `DualShock` 4 lightbar turned white) by
/// subtracting a baseline `dark` frame from a `lit` frame of the same camera size. Static lights
/// and walls cancel out; the strongest compact compact positive delta blob (`2..=2400` px) wins.
pub fn locate_beacon(dark: &Rgba, lit: &Rgba) -> Option<BeaconHit> {
    if dark.width != lit.width || dark.height != lit.height || lit.width == 0 || lit.height == 0 {
        return None;
    }
    let w = lit.width as usize;
    let h = lit.height as usize;
    let n = w * h;
    if dark.data.len() < n * 4 || lit.data.len() < n * 4 {
        return None;
    }

    let mut energy = vec![0u16; n];
    for (i, e) in energy.iter_mut().enumerate() {
        let base = i * 4;
        let dr = lit.data[base].saturating_sub(dark.data[base]);
        let dg = lit.data[base + 1].saturating_sub(dark.data[base + 1]);
        let db = lit.data[base + 2].saturating_sub(dark.data[base + 2]);
        let peak = dr.max(dg).max(db);
        let sum = u16::from(dr) + u16::from(dg) + u16::from(db);
        if peak >= 28 && sum >= 65 {
            *e = sum;
        }
    }

    let mut seen = vec![false; n];
    let mut best: Option<(f64, Vec2, f64)> = None;
    for start in 0..n {
        if energy[start] == 0 || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let (mut sx, mut sy, mut weight, mut count) = (0.0, 0.0, 0.0, 0usize);
        let mut max_e = 0u16;
        while let Some(idx) = stack.pop() {
            let x = idx % w;
            let y = idx / w;
            let e = energy[idx];
            max_e = max_e.max(e);
            let ef = f64::from(e);
            sx += (x as f64 + 0.5) * ef;
            sy += (y as f64 + 0.5) * ef;
            weight += ef;
            count += 1;
            for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize {
                    let j = ny as usize * w + nx as usize;
                    if energy[j] > 0 && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if (2..=2400).contains(&count) && weight > 0.0 {
            let score = weight / (count as f64).sqrt();
            if best.is_none_or(|b| score > b.0) {
                let cx = sx / weight;
                let cy = sy / weight;
                let conf = ((f64::from(max_e) / 600.0).min(1.0) * (count as f64 / 6.0).min(1.0))
                    .clamp(0.15, 1.0);
                best = Some((score, Vec2::new(cx, cy), conf));
            }
        }
    }

    best.map(|(_, c, confidence)| {
        let cam_px_x = (c.x.round() as i64).clamp(0, i64::from(lit.width - 1)) as u32;
        let cam_px_y = (c.y.round() as i64).clamp(0, i64::from(lit.height - 1)) as u32;
        BeaconHit {
            camera_pos: Vec2::new(
                (c.x / f64::from(lit.width)).clamp(0.0, 1.0),
                (c.y / f64::from(lit.height)).clamp(0.0, 1.0),
            ),
            camera_px: [cam_px_x, cam_px_y],
            confidence,
        }
    })
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod beacon_tests {
    use super::*;

    #[test]
    fn locate_beacon_ignores_static_bright_wall_and_finds_led_delta() {
        let (w, h) = (64, 48);
        let mut dark = Rgba::new(w, h);
        // Static bright room lamp / window patch present in both frames.
        for y in 4..14 {
            for x in 4..14 {
                dark.set(x, y, [245, 245, 240, 255]);
            }
        }
        let lit_static_only = dark.clone();
        assert!(locate_beacon(&dark, &lit_static_only).is_none());

        let mut lit = dark.clone();
        for y in 30..34 {
            for x in 46..52 {
                lit.set(x, y, [255, 255, 255, 255]);
            }
        }
        let hit = locate_beacon(&dark, &lit).expect("controller beacon should be detected");
        assert!((hit.camera_pos.x - 49.0 / 64.0).abs() < 0.05);
        assert!((hit.camera_pos.y - 32.0 / 48.0).abs() < 0.05);
        assert!(hit.confidence > 0.5);
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tracker_tests {
    use super::*;

    /// A dark 64 by 48 camera frame with each `(x0, y0, x1, y1)` block lit `rgb`.
    fn frame(blocks: &[((u32, u32, u32, u32), [u8; 3])]) -> Rgba {
        let mut f = Rgba::new(64, 48);
        for &((x0, y0, x1, y1), [r, g, b]) in blocks {
            for y in y0..y1 {
                for x in x0..x1 {
                    f.set(x, y, [r, g, b, 255]);
                }
            }
        }
        f
    }

    #[test]
    fn light_the_projector_put_there_is_never_taken_for_the_torch() {
        // A painted line on the wall: bright blue, and small enough to pass for a spot.
        let line = ((10, 20, 40, 23), [40, 60, 255]);
        let painted = frame(&[line]);
        // Left to learn the room by itself, the tracker follows the paint.
        let mut alone = SpotTracker::new(SpotSettings::default());
        let followed = alone.update(&painted, None, 0.0);
        assert!(
            followed
                .is_some_and(|s| (s.pos.x - 25.0).abs() < 0.01 && (s.pos.y - 21.5).abs() < 0.01),
            "{followed:?}"
        );
        // Told what the projector shows, it does not...
        let mut shown = Gray::new(64, 48);
        for y in 20..23 {
            for x in 10..40 {
                shown.set(x, y, 250);
            }
        }
        let mut told = SpotTracker::new(SpotSettings::default());
        assert!(told.update(&painted, Some(&shown), 0.0).is_none());
        // ...and it still finds a torch that comes on beside the line.
        let torch = frame(&[line, ((50, 8, 54, 12), [255, 255, 255])]);
        let spot = told
            .update(&torch, Some(&shown), 0.033)
            .expect("the torch is brighter than anything expected there");
        assert!(
            (spot.pos.x - 52.0).abs() < 0.01 && (spot.pos.y - 10.0).abs() < 0.01,
            "{spot:?}"
        );
        assert!((spot.strength - 0.2).abs() < 1e-9);
    }

    #[test]
    fn a_spot_over_light_the_camera_cannot_see_past_is_held_not_lifted() {
        // Paint the projector lights so bright that the camera saturates there.
        let paint = (24, 0, 40, 48);
        let mut floor = Gray::new(64, 48);
        for y in 0..48 {
            for x in 24..40 {
                floor.set(x, y, 250);
            }
        }
        let at = |x0: u32| frame(&[(paint, [255, 255, 255]), ((x0, 20, x0 + 4, 24), [255; 3])]);
        let mut tracker = SpotTracker::new(SpotSettings::default());
        let mut t = 0.0;
        // Learn the room with the torch off, then bring it in from the left.
        assert!(tracker
            .update(&frame(&[(paint, [255; 3])]), Some(&floor), t)
            .is_none());
        let mut last_x = 0.0;
        for x0 in (6..60).step_by(3) {
            t += 1.0 / 30.0;
            let spot = tracker.update(&at(x0), Some(&floor), t);
            let spot = spot.unwrap_or_else(|| panic!("the pen lifted with the torch at {x0}"));
            if !(24..40).contains(&x0) {
                last_x = spot.pos.x;
            }
        }
        assert!(last_x > 45.0, "{last_x}");
        // Over a plain wall a spot that goes is let go after a moment, as before...
        t += 1.0 / 30.0;
        let plain = frame(&[(paint, [255; 3])]);
        assert!(tracker.update(&plain, Some(&floor), t).is_some());
        assert!(tracker.update(&plain, Some(&floor), t + 0.2).is_none());
        // ...and over the saturated paint it is held for a few frames, not for ever.
        let mut tracker = SpotTracker::new(SpotSettings::default());
        t = 0.0;
        tracker.update(&plain, Some(&floor), t);
        t += 1.0 / 30.0;
        assert!(tracker.update(&at(21), Some(&floor), t).is_some());
        let mut held = 0;
        for _ in 0..40 {
            t += 1.0 / 30.0;
            if tracker.update(&plain, Some(&floor), t).is_some() {
                held += 1;
            }
        }
        assert_eq!(held, HOLD_FRAMES);
    }

    #[test]
    fn a_light_that_stays_is_the_room_and_a_picture_of_no_size_says_nothing() {
        let lamp = frame(&[((30, 30, 34, 34), [240, 240, 240])]);
        let dark = Gray::new(64, 48);
        let mut tracker = SpotTracker::new(SpotSettings::default());
        assert!(tracker.update(&lamp, Some(&dark), 0.0).is_some());
        // Still there a second later: learned, as it is without a picture of the projector.
        assert!(tracker.update(&lamp, Some(&dark), 1.0).is_none());
        // Forgotten, it is new again; and a picture with no pixels expects nothing of any.
        tracker.reset();
        assert!(tracker.update(&lamp, Some(&Gray::default()), 5.0).is_some());
    }

    #[test]
    fn bloomed_torch_in_hd_frame_is_kept_by_picture_scaled_limits() {
        let mut f = Rgba::new(640, 360);
        // 30x30 = 900 pixel bloomed torch (> 400 px old cap, < 640*360/200 = 1152).
        for y in 100..130 {
            for x in 200..230 {
                f.set(x, y, [255, 255, 255, 255]);
            }
        }
        let mut tracker = SpotTracker::new(SpotSettings::default());
        let spot = tracker
            .update(&f, None, 0.0)
            .expect("900px bloomed torch in 640x360 frame should be found");
        assert!((spot.pos.x - 215.0).abs() < 0.1);
        assert!((spot.pos.y - 115.0).abs() < 0.1);
    }
}
