//! Separate people's shadows from projected content.
use crate::Gray;
use lumap_core::geom::Vec2;
use std::collections::VecDeque;
/// Shadow thresholds.
#[derive(Debug, Clone, Copy)]
pub struct ShadowSettings {
    /// Observed-to-expected brightness ratio below which a pixel counts as shadowed.
    pub ratio: f64,
    /// Minimum grey-level drop below expected brightness.
    pub margin: u8,
    /// Minimum connected shadow component area in pixels.
    pub min_area: u32,
}
impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            ratio: 0.72,
            margin: 18,
            min_area: 40,
        }
    }
}
/// Expected camera brightness for projected luma.
pub fn expected(white: &Gray, black: &Gray, projected: &Gray) -> Gray {
    Gray::from_fn(white.width, white.height, |x, y| {
        let p = projected.get(
            x.min(projected.width.saturating_sub(1)),
            y.min(projected.height.saturating_sub(1)),
        );
        let b = black.get(x, y);
        b.saturating_add(
            ((u16::from(white.get(x, y).saturating_sub(b)) * u16::from(p)) / 255) as u8,
        )
    })
}
fn morph(g: &Gray, dilate: bool) -> Gray {
    Gray::from_fn(g.width, g.height, |x, y| {
        let (x, y) = (i64::from(x), i64::from(y));
        let hit = if dilate {
            (-1..=1).any(|dy| (-1..=1).any(|dx| g.at(x + dx, y + dy) > 0))
        } else {
            (-1..=1).all(|dy| (-1..=1).all(|dx| g.at(x + dx, y + dy) > 0))
        };
        if hit {
            255
        } else {
            0
        }
    })
}
/// Produces a cleaned binary shadow mask.
pub fn mask(observed: &Gray, expected: &Gray, s: &ShadowSettings) -> Gray {
    let raw = Gray::from_fn(observed.width, observed.height, |x, y| {
        let o = observed.get(x, y);
        let e = expected.get(x, y);
        if o.saturating_add(s.margin) < e && f64::from(o) < f64::from(e) * s.ratio {
            255
        } else {
            0
        }
    });
    clean_blobs(morph(&morph(&raw, false), true), s.min_area)
}

/// Produces a cleaned binary shadow mask against the exposure-fitted lower expected bound
/// [`crate::expect::ExpectedRange::lo`], ignoring pixels outside projector reach.
pub fn mask_expected(
    observed: &Gray,
    expected: &crate::expect::ExpectedRange,
    s: &ShadowSettings,
) -> Gray {
    let n = observed.width as usize * observed.height as usize;
    if expected.width != observed.width
        || expected.height != observed.height
        || expected.lo.len() != n
    {
        return Gray::new(observed.width, observed.height);
    }
    let raw = Gray::from_fn(observed.width, observed.height, |x, y| {
        let i = y as usize * observed.width as usize + x as usize;
        if !expected.reach[i] {
            return 0;
        }
        let o = observed.data[i];
        let e = expected.lo[i];
        if o.saturating_add(s.margin) < e && f64::from(o) < f64::from(e) * s.ratio {
            255
        } else {
            0
        }
    });
    clean_blobs(morph(&morph(&raw, false), true), s.min_area)
}

fn clean_blobs(mut clean: Gray, min_area: u32) -> Gray {
    let mut seen = vec![false; clean.data.len()];
    for start in 0..clean.data.len() {
        if clean.data[start] == 0 || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        let mut blob = Vec::new();
        seen[start] = true;
        while let Some(i) = stack.pop() {
            blob.push(i);
            let (x, y) = (
                (i % clean.width as usize) as i64,
                (i / clean.width as usize) as i64,
            );
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (xx, yy) = (x + dx, y + dy);
                if xx >= 0 && yy >= 0 && xx < i64::from(clean.width) && yy < i64::from(clean.height)
                {
                    let j = yy as usize * clean.width as usize + xx as usize;
                    if clean.data[j] > 0 && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if blob.len() < min_area as usize {
            for i in blob {
                clean.data[i] = 0;
            }
        }
    }
    clean
}
/// Resamples a camera mask into projector pixels.
pub fn to_projector(mask: &Gray, w: u32, h: u32, map: &dyn Fn(Vec2) -> Option<Vec2>) -> Gray {
    Gray::from_fn(w, h, |x, y| {
        map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
            .map_or(0, |p| mask.at(p.x.floor() as i64, p.y.floor() as i64))
    })
}

/// Projector-space binary occlusion mask produced from a side camera watching the beam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamMask {
    /// Projector frame width in pixels.
    pub width: u32,
    /// Projector frame height in pixels.
    pub height: u32,
    /// Non-zero where a foreground person or object intercepts the projector beam.
    pub blocked: Vec<u8>,
}

impl BeamMask {
    /// Returns `true` if projector pixel `(x, y)` should be blacked out to spare eyes.
    pub fn is_blocked(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        self.blocked[y as usize * self.width as usize + x as usize] > 0
    }

    /// Number of projector pixels currently suppressed by the side-camera beam mask.
    pub fn blocked_count(&self) -> usize {
        self.blocked.iter().filter(|&&v| v > 0).count()
    }
}

/// Where `observed` is darker than `dimmest` or brighter than `brightest` by at least
/// `settings.margin`, cleaned of specks: something is there that the light on the wall (which
/// was between the two) does not explain.
pub fn outside(
    observed: &Gray,
    dimmest: &Gray,
    brightest: &Gray,
    settings: &ShadowSettings,
) -> Gray {
    let raw = Gray::from_fn(observed.width, observed.height, |x, y| {
        let o = observed.get(x, y);
        let off = dimmest
            .get(x, y)
            .saturating_sub(o)
            .max(o.saturating_sub(brightest.get(x, y)));
        if off >= settings.margin {
            255
        } else {
            0
        }
    });
    clean_blobs(morph(&morph(&raw, false), true), settings.min_area)
}

/// Detect people or objects crossing in front of a projector using a side camera view.
///
/// Any region whose brightness differs from the empty-room `side_expected` reference by at
/// least `settings.margin` (either lit brightly inside the cone or darker against a lit wall) is
/// cleaned with morphology + `min_area` and mapped back into projector coordinates.
pub fn side_camera_beam_mask(
    side_expected: &Gray,
    side_observed: &Gray,
    settings: &ShadowSettings,
    proj_w: u32,
    proj_h: u32,
    side_proj_to_cam: &dyn Fn(Vec2) -> Option<Vec2>,
) -> BeamMask {
    let side_clean = outside(side_observed, side_expected, side_expected, settings);
    let proj_mask = to_projector(&side_clean, proj_w, proj_h, side_proj_to_cam);
    BeamMask {
        width: proj_mask.width,
        height: proj_mask.height,
        blocked: proj_mask.data,
    }
}

/// Zero RGB channels (preserving alpha) in `projector_rgba` wherever `mask` marks a person in
/// the projector beam.
pub fn apply_beam_dimming(projector_rgba: &mut [u8], mask: &BeamMask) {
    for (&blocked, px) in mask.blocked.iter().zip(projector_rgba.chunks_exact_mut(4)) {
        if blocked > 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        }
    }
}

/// Settings for [`ShadowCatcher`], which waits until a shadow holds its shape before taking it.
#[derive(Debug, Clone, Copy)]
pub struct CatchSettings {
    /// Seconds a shadow must keep its shape before latching (about 1 s).
    pub hold_secs: f64,
    /// Minimum overlap (intersection over union) against the streak's initial shape.
    pub min_iou: f64,
    /// Maximum brief dropout (seconds) tolerated without resetting the candidate streak.
    pub max_drop_secs: f64,
    /// Per-frame shadow extraction thresholds used by [`ShadowCatcher::observe`].
    pub shadow: ShadowSettings,
}

impl Default for CatchSettings {
    fn default() -> Self {
        Self {
            hold_secs: 1.0,
            min_iou: 0.70,
            max_drop_secs: 0.15,
            shadow: ShadowSettings::default(),
        }
    }
}

/// Catches a person's shadow only once it has kept its shape for about a second.
///
/// Moving projected visuals and people walking past never latch; once a silhouette holds steady
/// for [`CatchSettings::hold_secs`], [`ShadowCatcher::caught`] returns the consensus mask over
/// that window.
#[derive(Debug, Clone)]
pub struct ShadowCatcher {
    settings: CatchSettings,
    anchor: Option<Gray>,
    frames: VecDeque<(f64, Gray)>,
    streak_start: f64,
    last_seen: f64,
    last_t: Option<f64>,
    caught: Option<Gray>,
}

impl Default for ShadowCatcher {
    fn default() -> Self {
        Self::new(CatchSettings::default())
    }
}

impl ShadowCatcher {
    /// Creates a shadow catcher with `settings`.
    #[must_use]
    pub fn new(settings: CatchSettings) -> Self {
        Self {
            settings,
            anchor: None,
            frames: VecDeque::new(),
            streak_start: 0.0,
            last_seen: 0.0,
            last_t: None,
            caught: None,
        }
    }

    /// Clears any candidate streak and latched shadow.
    pub fn reset(&mut self) {
        self.anchor = None;
        self.frames.clear();
        self.streak_start = 0.0;
        self.last_seen = 0.0;
        self.last_t = None;
        self.caught = None;
    }

    /// Currently latched steady shadow mask, if a shadow has held its shape long enough.
    #[must_use]
    pub fn caught(&self) -> Option<&Gray> {
        self.caught.as_ref()
    }

    /// Progress toward latching the current candidate shape (`0.0..=1.0`).
    #[must_use]
    pub fn stability(&self) -> f64 {
        if self.anchor.is_none() {
            return 0.0;
        }
        if self.caught.is_some() || self.settings.hold_secs <= 0.0 {
            return 1.0;
        }
        ((self.last_seen - self.streak_start) / self.settings.hold_secs).clamp(0.0, 1.0)
    }

    /// Feeds one binary shadow mask (`255` = shadow) captured at time `t` seconds.
    pub fn push_mask(&mut self, mask: &Gray, t: f64) -> Option<&Gray> {
        if !t.is_finite() || mask.width == 0 || mask.height == 0 || !mask.is_consistent() {
            return self.caught.as_ref();
        }
        if self.last_t.is_some_and(|prev| t < prev - 1e-6)
            || self
                .anchor
                .as_ref()
                .is_some_and(|a| a.width != mask.width || a.height != mask.height)
        {
            self.reset();
        }
        self.last_t = Some(t);
        if !mask.data.iter().any(|&v| v > 0) {
            if self.anchor.is_some() && t - self.last_seen > self.settings.max_drop_secs.max(0.0) {
                self.anchor = None;
                self.frames.clear();
                self.caught = None;
            }
            return self.caught.as_ref();
        }
        let same = self
            .anchor
            .as_ref()
            .is_some_and(|a| mask_iou(a, mask) >= self.settings.min_iou);
        if !same {
            self.anchor = Some(mask.clone());
            self.frames.clear();
            self.frames.push_back((t, mask.clone()));
            self.streak_start = t;
            self.last_seen = t;
            self.caught = None;
            return None;
        }
        self.last_seen = t;
        self.frames.push_back((t, mask.clone()));
        let hold = self.settings.hold_secs.max(0.0);
        let window = hold.max(0.25);
        while self.frames.len() > 1 && self.frames.front().is_some_and(|(ft, _)| t - *ft > window) {
            self.frames.pop_front();
        }
        if t - self.streak_start >= hold {
            self.caught = Some(consensus_mask(&self.frames, mask.width, mask.height));
        }
        self.caught.as_ref()
    }

    /// Evaluates camera frame `observed` at `t` seconds against delay- and exposure-compensated
    /// projector expectations in `expect`, then updates the stability latch.
    pub fn observe(
        &mut self,
        expect: &mut crate::expect::Expect,
        observed: &Gray,
        t: f64,
    ) -> Option<&Gray> {
        let mask = match expect.observe(observed, t) {
            Some(range) => mask_expected(observed, &range, &self.settings.shadow),
            None => Gray::new(observed.width, observed.height),
        };
        self.push_mask(&mask, t)
    }
}

fn mask_iou(a: &Gray, b: &Gray) -> f64 {
    let mut inter = 0u64;
    let mut union = 0u64;
    for (&va, &vb) in a.data.iter().zip(&b.data) {
        let pa = va > 0;
        let pb = vb > 0;
        if pa && pb {
            inter += 1;
        }
        if pa || pb {
            union += 1;
        }
    }
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

fn consensus_mask(frames: &VecDeque<(f64, Gray)>, w: u32, h: u32) -> Gray {
    let n = w as usize * h as usize;
    let mut counts = vec![0usize; n];
    for (_, f) in frames {
        for (dst, &src) in counts.iter_mut().zip(&f.data) {
            if src > 0 {
                *dst += 1;
            }
        }
    }
    let need = frames.len().div_ceil(2);
    let data = counts
        .into_iter()
        .map(|c| if c >= need { 255 } else { 0 })
        .collect();
    Gray {
        width: w,
        height: h,
        data,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn side_camera_person_blacks_only_intercepting_projector_pixels() {
        let expected_cam = Gray::from_fn(40, 30, |_, _| 30);
        let observed_cam = Gray::from_fn(40, 30, |x, y| {
            // Person silhouette occupying side-camera box [12..24, 6..24].
            if (12..24).contains(&x) && (6..24).contains(&y) {
                200
            } else {
                30
            }
        });
        let settings = ShadowSettings {
            ratio: 0.72,
            margin: 25,
            min_area: 20,
        };
        let beam = side_camera_beam_mask(&expected_cam, &observed_cam, &settings, 40, 30, &|p| {
            Some(p)
        });
        assert!(beam.is_blocked(18, 14));
        assert!(!beam.is_blocked(4, 4));
        assert!(beam.blocked_count() > 40);

        let mut rgba = vec![220u8; 40 * 30 * 4];
        apply_beam_dimming(&mut rgba, &beam);
        let hit = (14usize * 40 + 18) * 4;
        assert_eq!(&rgba[hit..hit + 4], &[0, 0, 0, 220]);
        let miss = (4usize * 40 + 4) * 4;
        assert_eq!(&rgba[miss..miss + 4], &[220, 220, 220, 220]);
    }

    fn identity_scan(w: u32, h: u32) -> crate::expect::ScanView {
        let mut proj = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                proj.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        crate::expect::ScanView {
            corr: std::sync::Arc::new(crate::correspondence::Correspondence {
                cam_w: w,
                cam_h: h,
                proj_w: w,
                proj_h: h,
                proj,
                confidence: vec![255; (w * h) as usize],
                band: Vec::new(),
            }),
            white: std::sync::Arc::new(Gray::from_fn(w, h, |_, _| 210)),
            black: std::sync::Arc::new(Gray::from_fn(w, h, |_, _| 20)),
        }
    }

    /// A bright moving visual sweeping across the wall.
    fn moving_visual(w: u32, h: u32, t: f64) -> Gray {
        Gray::from_fn(w, h, |x, _| {
            let phase = (t * 0.9).sin() * 0.5 + 0.5;
            let cx = phase * f64::from(w);
            let dist = (f64::from(x) - cx).abs();
            let bar = (1.0 - (dist / 24.0).min(1.0)) * 180.0;
            (60.0 + bar).clamp(0.0, 255.0) as u8
        })
    }

    /// Camera image of `shown`, darkened to black level where `person` stands.
    fn sim_camera(
        scan: &crate::expect::ScanView,
        shown: &Gray,
        gain: f64,
        person: Option<(u32, u32, u32, u32)>,
    ) -> Gray {
        Gray::from_fn(scan.white.width, scan.white.height, |x, y| {
            let b = f64::from(scan.black.get(x, y));
            if let Some((x0, y0, x1, y1)) = person {
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    return (b * gain).clamp(0.0, 255.0) as u8;
                }
            }
            let w = f64::from(scan.white.get(x, y));
            let s = f64::from(shown.get(x, y)) / 255.0;
            ((b + (w - b) * s) * gain).clamp(0.0, 255.0) as u8
        })
    }

    #[test]
    fn late_camera_with_moving_picture_catches_only_a_still_shadow() {
        let (w, h) = (crate::expect::SHOWN_W, crate::expect::SHOWN_H);
        let scan = identity_scan(w, h);
        let mut exp = crate::expect::Expect::new();
        exp.set_scan("left", scan.clone(), None);
        let mut catcher = ShadowCatcher::default();

        let delay = 1.5;
        let dt = 0.05;
        // 0..=4.0 s: moving picture, nobody stands. Even while Expect warms up its delay fit,
        // moving false shapes never latch.
        for k in 0..=80 {
            let t = f64::from(k) * dt;
            exp.push_shown("left", &moving_visual(w, h, t), t);
            let cam_shown = moving_visual(w, h, (t - delay).max(0.0));
            let cam = sim_camera(&scan, &cam_shown, 1.15, None);
            assert!(
                catcher.observe(&mut exp, &cam, t).is_none(),
                "false shadow latched at t={t:.2}"
            );
        }

        // At t_stand = 4.05 s, a person stands still at [64..84, 25..75].
        // With 1.5 s camera delay, the camera first sees them at t_cam = 5.55 s.
        let t_stand = 4.05;
        let person = (64, 25, 84, 75);
        let mut latched_at = None;
        for k in 81..=160 {
            let t = f64::from(k) * dt;
            exp.push_shown("left", &moving_visual(w, h, t), t);
            let t_cap = t - delay;
            let cam_shown = moving_visual(w, h, t_cap.max(0.0));
            let who = (t_cap >= t_stand).then_some(person);
            let cam = sim_camera(&scan, &cam_shown, 1.15, who);
            if let Some(caught) = catcher.observe(&mut exp, &cam, t) {
                if latched_at.is_none() {
                    latched_at = Some(t);
                    assert_eq!(caught.get(74, 50), 255);
                    assert_eq!(caught.get(15, 15), 0);
                }
            }
        }
        let latched = latched_at.unwrap_or_else(|| panic!("standing shadow should latch"));
        let after_delay = latched - (t_stand + delay);
        assert!(
            (0.95..=1.2).contains(&after_delay),
            "latched {after_delay:.3} s after delay"
        );
    }

    #[test]
    fn transient_and_walking_shapes_never_latch_and_leaving_clears_caught() {
        let mut catcher = ShadowCatcher::default();
        let make = |x0: u32| {
            Gray::from_fn(80, 60, |x, y| {
                if (x0..x0 + 14).contains(&x) && (15..45).contains(&y) {
                    255
                } else {
                    0
                }
            })
        };
        // Walking shape moves 4 px every 0.1 s -> never stable for 1 s.
        for k in 0..30 {
            let t = f64::from(k) * 0.1;
            let x0 = (k * 4) % 60;
            assert!(catcher.push_mask(&make(x0), t).is_none());
        }
        // Standing shape with a single dropped frame still latches within 1.1 s.
        let still = make(20);
        let empty = Gray::new(80, 60);
        let base = 4.0;
        for k in 0..24 {
            let t = base + f64::from(k) * 0.05;
            let m = if k == 8 { &empty } else { &still };
            let _ = catcher.push_mask(m, t);
        }
        assert!(catcher.caught().is_some());
        assert!((catcher.stability() - 1.0).abs() < 1e-9);
        // Stepping away for > max_drop_secs clears the caught shadow.
        assert!(catcher.push_mask(&empty, base + 1.4).is_none());
        assert!(catcher.caught().is_none());
    }
}
