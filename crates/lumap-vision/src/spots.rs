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
/// Bright-blob tracker.
pub struct SpotTracker {
    s: SpotSettings,
    background: Vec<f32>,
    size: (u32, u32),
    fx: OneEuro,
    fy: OneEuro,
    last: Option<(Spot, f64)>,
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
        let n = f.width as usize * f.height as usize;
        if self.size != (f.width, f.height) || self.background.len() != n {
            self.size = (f.width, f.height);
            self.background = vec![0.0; n];
        }
        self.hot.fill(false);
        self.hot.resize(n, false);
        self.seen.fill(false);
        self.seen.resize(n, false);
        self.stack.clear();
        for (i, is_hot) in self.hot.iter_mut().enumerate() {
            let p = &f.data[i * 4..i * 4 + 3];
            let bright = *p.iter().max().unwrap_or(&0);
            let known = expected
                .and_then(|g| g.data.get(i))
                .copied()
                .map_or(0.0, f32::from);
            let base = self.background[i].max(known);
            let color_ok = self.s.prefer_color.is_none_or(|want| {
                let d = (0..3)
                    .map(|c| (i32::from(p[c]) - i32::from(want[c])).unsigned_abs())
                    .sum::<u32>();
                d < 280
            });
            *is_hot =
                bright >= self.s.min_brightness && f32::from(bright) > base + 24.0 && color_ok;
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
            if count >= self.s.min_area as usize && count <= self.s.max_area as usize {
                let score = weight / (count as f64).sqrt();
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, Vec2::new(sx / weight, sy / weight), count));
                }
            }
        }
        let found = best.map(|(_, p, count)| Spot {
            pos: Vec2::new(self.fx.filter(p.x, t), self.fy.filter(p.y, t)),
            strength: (count as f64 / f64::from(self.s.max_area.max(1)))
                .sqrt()
                .clamp(0.0, 1.0),
        });
        if let Some(s) = found {
            self.last = Some((s, t));
            return Some(s);
        }
        self.last.filter(|(_, at)| t - *at <= 0.15).map(|(s, _)| s)
    }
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
}
