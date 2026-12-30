//! Pure dimming raster ramp and level constants for beam dimming.
//!
//! Darkness comes at once; light rises from dark (`255`) to full (`0`) in no less than
//! [`RISE_SECS`] (0.5 s) on the frame clock, never the camera clock. While somebody was seen
//! in the last [`RECENT_PERSON_SECS`] (10 s), the show's own jump to white is slowed the same
//! way.

use lumap_render::scene::BeamRaster;

/// Full light: lets 100 % through.
pub const CLEAR: u8 = 0;
/// 30 % light ceiling (`255 - 179 = 76`, `76 / 255 = 0.298 <= 0.30`).
pub const DIM_30: u8 = 179;
/// 20 % light ceiling (`255 - 204 = 51`, `51 / 255 = 0.20`).
///
/// Used while probing a silhouette after `Hold`'s wait expires so somebody still standing in the
/// beam is never flashed with full light before the camera answers.
pub const PROBE_20: u8 = 204;
/// 10 % light ceiling (`255 - 230 = 25`, `25 / 255 = 0.098 <= 0.10`).
pub const DIM_10: u8 = 230;
/// No light at all: lets 0 % through.
pub const DARK: u8 = 255;

/// Minimum seconds for light to rise from dark (`255`) to full (`0`).
pub const RISE_SECS: f64 = 0.5;
/// Maximum rise step applied in a single frame tick (`0.1 / 0.5 = 1/5` of full light), so a
/// slow frame or hitch can never flash bright in one step.
pub const MAX_FRAME_RISE_STEP_SECS: f64 = 0.1;
/// Seconds after somebody was last seen during which the show's own jumps to white are slowed
/// by the same [`RISE_SECS`] limit.
pub const RECENT_PERSON_SECS: f64 = 10.0;
/// Maximum sharp switches between light and dark allowed per place per second (owner rule D1).
pub const MAX_SWITCHES_PER_SEC: f64 = 3.0;

/// A uniform 1x1 raster holding the whole frame at `byte` (`0` = clear, `255` = dark).
#[must_use]
pub fn dim_to(byte: u8) -> BeamRaster {
    BeamRaster {
        width: 1,
        height: 1,
        data: vec![byte],
    }
}

/// No light at all: what a projector shows while nobody can say who stands in its beam
/// before the first judgement or while its scan loads.
#[must_use]
pub fn dark() -> BeamRaster {
    dim_to(DARK)
}

/// Whole frame capped at 30 % light (strictly `<= 0.30`).
///
/// Used when the camera cannot tell for a region or (by owner decision D1) when a previously
/// judging camera is lost.
#[must_use]
pub fn dim_30() -> BeamRaster {
    dim_to(DIM_30)
}

/// Whole frame capped at 20 % light (strictly `<= 0.20`).
///
/// Used while probing whether somebody held dark has left the beam.
#[must_use]
pub fn dim_20() -> BeamRaster {
    dim_to(PROBE_20)
}

/// Whole frame capped at 10 % light (strictly `<= 0.10`).
///
/// Used when one connected shadow covers over 45 % of the watched picture (somebody right at
/// the lens, or a sudden room light).
#[must_use]
pub fn dim_10() -> BeamRaster {
    dim_to(DIM_10)
}

/// Both rasters' darkness: two side cameras on one projector each keep people out of the light.
#[must_use]
pub fn both(a: &BeamRaster, b: &BeamRaster) -> BeamRaster {
    let (w, h) = (a.width.max(b.width), a.height.max(b.height));
    let data = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let at = (
                (f64::from(x) + 0.5) / f64::from(w),
                (f64::from(y) + 0.5) / f64::from(h),
            );
            let pass = a.pass(at.0, at.1).min(b.pass(at.0, at.1));
            ((1.0 - pass) * 255.0).round().clamp(0.0, 255.0) as u8
        })
        .collect();
    BeamRaster {
        width: w,
        height: h,
        data,
    }
}

/// Sample byte value (`0` clear, `255` dark) from `raster` at normalized `(x, y)`.
fn sample_byte(raster: &BeamRaster, x: f64, y: f64) -> u8 {
    if raster.width == 0 || raster.height == 0 {
        return DARK;
    }
    let ix = ((x * f64::from(raster.width)).floor() as i64).clamp(0, i64::from(raster.width) - 1);
    let iy = ((y * f64::from(raster.height)).floor() as i64).clamp(0, i64::from(raster.height) - 1);
    raster
        .data
        .get(iy as usize * raster.width as usize + ix as usize)
        .copied()
        .unwrap_or(DARK)
}

/// Pure per-pixel ramp in byte space (`0.0` = clear, `255.0` = dark).
///
/// Going darker (`wanted >= current`) happens at once. Going brighter (`wanted < current`)
/// moves by at most `255.0 * dt_secs / rise_secs`.
#[must_use]
pub fn ramp_level(current: f64, wanted: f64, dt_secs: f64, rise_secs: f64) -> f64 {
    let cur = current.clamp(0.0, 255.0);
    let target = wanted.clamp(0.0, 255.0);
    if target >= cur {
        return target;
    }
    let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
        dt_secs
    } else {
        0.0
    };
    let span = if rise_secs.is_finite() && rise_secs > 0.0 {
        rise_secs
    } else {
        RISE_SECS
    };
    let max_drop = 255.0 * (dt / span);
    (cur - max_drop).max(target)
}

/// Pure raster ramp without external fractional state.
///
/// Dark comes at once; light rises by at most `floor(255.0 * dt_secs / RISE_SECS)` bytes per
/// call, so it can never rise faster than [`RISE_SECS`] from dark to full.
#[must_use]
pub fn ramp(last: &BeamRaster, wanted: &BeamRaster, dt_secs: f64) -> BeamRaster {
    let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
        dt_secs
    } else {
        0.0
    };
    let max_drop = (255.0 * (dt / RISE_SECS)).floor().clamp(0.0, 255.0) as u8;
    let (w, h) = (last.width.max(wanted.width), last.height.max(wanted.height));
    let (w, h) = (w.max(1), h.max(1));
    let data = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let nx = (f64::from(x) + 0.5) / f64::from(w);
            let ny = (f64::from(y) + 0.5) / f64::from(h);
            let cur = sample_byte(last, nx, ny);
            let target = sample_byte(wanted, nx, ny);
            if target >= cur {
                target
            } else {
                cur.saturating_sub(max_drop).max(target)
            }
        })
        .collect();
    BeamRaster {
        width: w,
        height: h,
        data,
    }
}

/// Safe rise span (seconds from dark to full) for climbing above 30 % so the wall changes by
/// less than `2 * margin` (at most 10 % of full = 25.5 levels on 0..255, strictly `< 36`) in
/// one camera window of `window_secs`.
#[must_use]
pub fn climb_rise_secs(window_secs: f64) -> f64 {
    let w = if window_secs.is_finite() && window_secs > 0.0 {
        window_secs
    } else {
        1.5
    };
    (w * 10.0).max(RISE_SECS)
}

/// Camera window width in seconds for `lag_ms` (`0` = unmeasured).
#[must_use]
pub const fn window_width_secs(lag_ms: u64) -> f64 {
    if lag_ms == 0 {
        1.5
    } else {
        0.7
    }
}

/// Per-projector fractional ramp state driven on the frame clock.
///
/// Keeps sub-byte precision so high refresh rates (120 Hz, 240 Hz) rise smoothly in exact
/// [`RISE_SECS`] rather than stalling at integer truncation, while guaranteeing dark arrives
/// at once and no single frame jumps brighter by more than `MAX_FRAME_RISE_STEP_SECS / RISE_SECS`.
#[derive(Debug, Clone)]
pub struct RasterRamp {
    width: u32,
    height: u32,
    levels: Vec<f64>,
}

impl Default for RasterRamp {
    fn default() -> Self {
        Self::new_dark()
    }
}

impl RasterRamp {
    /// Starts completely dark (`255`).
    #[must_use]
    pub fn new_dark() -> Self {
        Self {
            width: 1,
            height: 1,
            levels: vec![f64::from(DARK)],
        }
    }

    /// Forces the state immediately darker to at least `raster` (for example, `dark()` when a
    /// scan starts loading).
    pub fn reset_dark(&mut self) {
        self.width = 1;
        self.height = 1;
        self.levels = vec![f64::from(DARK)];
    }

    /// The current quantized raster without advancing time.
    #[must_use]
    pub fn current(&self) -> BeamRaster {
        BeamRaster {
            width: self.width,
            height: self.height,
            data: self
                .levels
                .iter()
                .map(|v| v.ceil().clamp(0.0, 255.0) as u8)
                .collect(),
        }
    }

    /// Advances toward `wanted` by `dt_secs` (clamped to [`MAX_FRAME_RISE_STEP_SECS`] for
    /// brightening so no frame jumps more than a fifth of full light).
    ///
    /// When `hold_mask` has `true` for a pixel, that pixel holds its current level instead of
    /// rising (used when a pixel is `Changing` only because of lumap's own dimming ramp).
    /// Darkness (`wanted > current`) always overrides `hold_mask` and applies at once.
    pub fn step(
        &mut self,
        wanted: &BeamRaster,
        dt_secs: f64,
        hold_mask: Option<&[bool]>,
    ) -> BeamRaster {
        self.step_paced(wanted, dt_secs, hold_mask, RISE_SECS)
    }

    /// Like [`Self::step`], pacing upward climbs above 30 % (`cur < DIM_30`) with `climb_secs`
    /// so the wall changes by less than `2 * margin` per camera window and never triggers
    /// self-undoing `Changing` oscillation (Option A, strictly D1-safe).
    pub fn step_paced(
        &mut self,
        wanted: &BeamRaster,
        dt_secs: f64,
        hold_mask: Option<&[bool]>,
        climb_secs: f64,
    ) -> BeamRaster {
        let rise_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(MAX_FRAME_RISE_STEP_SECS)
        } else {
            0.0
        };
        let climb = if climb_secs.is_finite() && climb_secs > RISE_SECS {
            climb_secs
        } else {
            RISE_SECS
        };
        self.advance(wanted, rise_dt, hold_mask, climb)
    }

    /// Like [`Self::step`], without clamping `dt_secs` (for unit tests measuring arbitrary steps).
    pub fn step_unclamped(
        &mut self,
        wanted: &BeamRaster,
        dt_secs: f64,
        hold_mask: Option<&[bool]>,
    ) -> BeamRaster {
        self.advance(wanted, dt_secs, hold_mask, RISE_SECS)
    }

    fn advance(
        &mut self,
        wanted: &BeamRaster,
        dt_secs: f64,
        hold_mask: Option<&[bool]>,
        climb_secs: f64,
    ) -> BeamRaster {
        let (w, h) = (
            self.width.max(wanted.width).max(1),
            self.height.max(wanted.height).max(1),
        );
        let mut next = Vec::with_capacity(w as usize * h as usize);
        let mut data = Vec::with_capacity(w as usize * h as usize);
        for y in 0..h {
            for x in 0..w {
                let nx = (f64::from(x) + 0.5) / f64::from(w);
                let ny = (f64::from(y) + 0.5) / f64::from(h);
                let cur = self.sample_f64(nx, ny);
                let target = f64::from(sample_byte(wanted, nx, ny));
                let hold = hold_mask.is_some_and(|m| {
                    if m.len() == w as usize * h as usize {
                        m[y as usize * w as usize + x as usize]
                    } else {
                        false
                    }
                });
                // SelfRising only freezes during the upward ramp from dark/30 % (`cur >= DIM_30`).
                // Brighter than 30 %, an unsure pixel falls back to DIM_30 rather than staying
                // held at up to 100 % light where a wide camera window could hide a person (D1).
                let v = if target > cur {
                    target
                } else if hold {
                    if cur >= f64::from(DIM_30) {
                        cur
                    } else {
                        f64::from(DIM_30)
                    }
                } else {
                    let span = if cur < f64::from(DIM_30) {
                        climb_secs
                    } else {
                        RISE_SECS
                    };
                    let stepped = ramp_level(cur, target, dt_secs, span);
                    if climb_secs > RISE_SECS
                        && cur > f64::from(DIM_30)
                        && stepped < f64::from(DIM_30)
                    {
                        f64::from(DIM_30)
                    } else {
                        stepped
                    }
                };
                next.push(v);
                // Ceiling ensures we never release MORE light than the exact ramped level.
                data.push(v.ceil().clamp(0.0, 255.0) as u8);
            }
        }
        self.width = w;
        self.height = h;
        self.levels = next;
        BeamRaster {
            width: w,
            height: h,
            data,
        }
    }

    fn sample_f64(&self, x: f64, y: f64) -> f64 {
        if self.width == 0 || self.height == 0 {
            return f64::from(DARK);
        }
        let ix = ((x * f64::from(self.width)).floor() as i64).clamp(0, i64::from(self.width) - 1);
        let iy = ((y * f64::from(self.height)).floor() as i64).clamp(0, i64::from(self.height) - 1);
        self.levels
            .get(iy as usize * self.width as usize + ix as usize)
            .copied()
            .unwrap_or(f64::from(DARK))
    }
}

/// Slows the show's own jump to white when somebody was seen in the last
/// [`RECENT_PERSON_SECS`].
///
/// Updates `prev_luma` to the brightness actually allowed through this frame and returns a
/// raster capping any pixel that tried to jump faster than `255.0 * dt_secs / RISE_SECS`.
#[must_use]
pub fn limit_show_jump(
    prev_luma: &mut Vec<f64>,
    cur_luma: &[u8],
    width: u32,
    height: u32,
    dt_secs: f64,
) -> BeamRaster {
    let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
        dt_secs.min(MAX_FRAME_RISE_STEP_SECS)
    } else {
        0.0
    };
    let max_step = 255.0 * (dt / RISE_SECS);
    if prev_luma.len() != cur_luma.len() {
        *prev_luma = cur_luma.iter().map(|v| f64::from(*v)).collect();
        return dim_to(CLEAR);
    }
    let mut data = vec![CLEAR; cur_luma.len()];
    for ((prev, &cur), out) in prev_luma.iter_mut().zip(cur_luma).zip(&mut data) {
        let cur_f = f64::from(cur);
        if cur_f <= *prev + max_step {
            *prev = cur_f;
            *out = CLEAR;
        } else {
            let allowed = (*prev + max_step).min(255.0);
            *prev = allowed;
            if cur_f > 0.0 {
                let pass = (allowed / cur_f).clamp(0.0, 1.0);
                *out = ((1.0 - pass) * 255.0).ceil().clamp(0.0, 255.0) as u8;
            }
        }
    }
    BeamRaster {
        width,
        height,
        data,
    }
}
