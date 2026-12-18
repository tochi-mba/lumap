//! Separate people's shadows from projected content.
use crate::Gray;
use lumap_core::geom::Vec2;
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
}
