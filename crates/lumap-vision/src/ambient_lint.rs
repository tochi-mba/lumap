//! Pre-wall ambient frame linter: catches border bleed, clipped digit bands, bright clutter
//! / ledge / pale-paint overdrive caps, and smears across room ledges before a frame goes up.

use crate::image::{Gray, Rgba};
use crate::room_features::{FeatureKind, RoomFeature};
use lumap_core::geom::Vec2;

/// Severity of an ambient lint finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LintSeverity {
    /// Hard issue likely to spill onto adjacent trim or look broken.
    Error,
    /// Soft issue or visibility warning.
    Warning,
}

impl LintSeverity {
    /// Stable lowercase string for JSON output.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// One lint finding returned by `/lab/ambient/lint` and shown on the Ambient card.
#[derive(Debug, Clone, PartialEq)]
pub struct LintFinding {
    /// Stable rule code (`border_bleed`, `digit_band`, `clutter_cap`, `ledge_cap`, `pale_cap`, `ledge_smear`).
    pub code: String,
    /// Finding severity.
    pub severity: LintSeverity,
    /// Concise human explanation.
    pub message: String,
    /// Optional normalised `[x0, y0, x1, y1]` region inside the frame/projector.
    pub rect_norm: Option<[f32; 4]>,
}

/// Inputs required to lint a single candidate ambient frame against its surface & scanned room.
pub struct LintInput<'a> {
    /// Candidate source/frame RGBA pixels.
    pub frame: &'a Rgba,
    /// Surface corners in normalised projector space `[0, 1]^2`.
    pub surface_quad: [Vec2; 4],
    /// Projector pixel dimensions `(width, height)`.
    pub proj_size: (u32, u32),
    /// Scanned room features in normalised projector space `[0, 1]^2`.
    pub features: &'a [RoomFeature],
    /// Optional scan `white` camera photo (or projector-space grey map) used for pale caps.
    pub white: Option<&'a Gray>,
    /// True when the source renders clock digits / banner text (`Clock`, `Notifications`, etc.).
    pub is_text_or_clock: bool,
}

fn px_luma(frame: &Rgba, x: u32, y: u32) -> f32 {
    let i = (y as usize * frame.width as usize + x as usize) * 4;
    if i + 3 >= frame.data.len() {
        return 0.0;
    }
    let a = f32::from(frame.data[i + 3]) / 255.0;
    let r = f32::from(frame.data[i]) / 255.0;
    let g = f32::from(frame.data[i + 1]) / 255.0;
    let b = f32::from(frame.data[i + 2]) / 255.0;
    (0.2126 * r + 0.7152 * g + 0.0722 * b) * a
}

fn aabb_norm(pts: &[Vec2]) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    for p in pts {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    [
        x0.clamp(0.0, 1.0),
        y0.clamp(0.0, 1.0),
        x1.clamp(0.0, 1.0),
        y1.clamp(0.0, 1.0),
    ]
}

fn intersect_norm(a: [f64; 4], b: [f64; 4]) -> Option<[f64; 4]> {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = a[2].min(b[2]);
    let y1 = a[3].min(b[3]);
    (x1 > x0 + 1e-4 && y1 > y0 + 1e-4).then_some([x0, y0, x1, y1])
}

/// Checks an ambient frame for border bleed, clipped/dim text bands, clutter/ledge/pale caps,
/// and strokes smearing across structural room ledges.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn check(input: &LintInput<'_>) -> Vec<LintFinding> {
    let mut out = Vec::new();
    let (w, h) = (input.frame.width, input.frame.height);
    if w == 0 || h == 0 || input.frame.data.len() < (w * h * 4) as usize {
        return out;
    }

    // 1. Border bleed: outer 2% rim (at least 1 px) must stay near black (<= 0.08 luma).
    let bx = ((f32::from(w.min(u32::from(u16::MAX)) as u16) * 0.02).ceil() as u32).max(1);
    let by = ((f32::from(h.min(u32::from(u16::MAX)) as u16) * 0.02).ceil() as u32).max(1);
    let mut border_hot = 0usize;
    let mut border_total = 0usize;
    let mut border_peak = 0.0_f32;
    for y in 0..h {
        for x in 0..w {
            if x < bx || x + bx >= w || y < by || y + by >= h {
                border_total += 1;
                let l = px_luma(input.frame, x, y);
                if l > 0.08 {
                    border_hot += 1;
                    border_peak = border_peak.max(l);
                }
            }
        }
    }
    if border_total > 0 && border_hot * 25 > border_total {
        out.push(LintFinding {
            code: "border_bleed".into(),
            severity: if border_peak > 0.35 {
                LintSeverity::Error
            } else {
                LintSeverity::Warning
            },
            message: format!(
                "Lit border bleed in outer frame margin ({border_hot}/{border_total} px, peak {:.0}%)",
                border_peak * 100.0
            ),
            rect_norm: Some([0.0, 0.0, 1.0, 1.0]),
        });
    }

    // 2. Digit/text band check: clock/banner strokes must neither vanish (<25% peak) nor jam hard into top/bottom 4%.
    let mut peak_luma = 0.0_f32;
    for y in 0..h {
        for x in 0..w {
            peak_luma = peak_luma.max(px_luma(input.frame, x, y));
        }
    }
    if input.is_text_or_clock {
        let band_rows = ((h as f32) * 0.04).ceil().max(1.0) as u32;
        let mut band_clipped = 0usize;
        for y in 0..h {
            if y < band_rows || y + band_rows >= h {
                for x in 0..w {
                    if px_luma(input.frame, x, y) > 0.30 {
                        band_clipped += 1;
                    }
                }
            }
        }
        if peak_luma < 0.25 {
            out.push(LintFinding {
                code: "digit_band".into(),
                severity: LintSeverity::Warning,
                message: format!(
                    "Text/clock peak brightness is too dim to read on a wall ({:.0}%)",
                    peak_luma * 100.0
                ),
                rect_norm: Some([0.0, 0.0, 1.0, 1.0]),
            });
        } else if band_clipped > (w as usize / 6).max(2) {
            out.push(LintFinding {
                code: "digit_band".into(),
                severity: LintSeverity::Warning,
                message: "Text/digit band touches the top or bottom 4% margin and may clip on trim"
                    .into(),
                rect_norm: Some([0.0, 0.0, 1.0, 0.04]),
            });
        }
    }

    // 3. Caps & ledge smears against physical room features intersecting surface_quad.
    let surf_box = aabb_norm(&input.surface_quad);
    let sw = (surf_box[2] - surf_box[0]).max(1e-6);
    let sh = (surf_box[3] - surf_box[1]).max(1e-6);
    // An edge the scan is not sure of may be paint: light may lie across that.
    for feat in input.features.iter().filter(|f| f.sure || f.keep_dark) {
        let f_box = aabb_norm(&feat.outline);
        let Some(ov) = intersect_norm(surf_box, f_box) else {
            continue;
        };
        let u0 = ((ov[0] - surf_box[0]) / sw).clamp(0.0, 1.0);
        let v0 = ((ov[1] - surf_box[1]) / sh).clamp(0.0, 1.0);
        let u1 = ((ov[2] - surf_box[0]) / sw).clamp(0.0, 1.0);
        let v1 = ((ov[3] - surf_box[1]) / sh).clamp(0.0, 1.0);
        let px0 = ((u0 * f64::from(w)).floor() as u32).min(w - 1);
        let py0 = ((v0 * f64::from(h)).floor() as u32).min(h - 1);
        let px1 = ((u1 * f64::from(w)).ceil() as u32).clamp(px0 + 1, w);
        let py1 = ((v1 * f64::from(h)).ceil() as u32).clamp(py0 + 1, h);

        let mut region_peak = 0.0_f32;
        let middle = feat.middle();
        let mut lit_above = false;
        let mut lit_below = false;
        for y in py0..py1 {
            for x in px0..px1 {
                // The box round an edge that leans holds much that is not the edge.
                let at = Vec2::new(
                    surf_box[0] + (f64::from(x) + 0.5) / f64::from(w) * sw,
                    surf_box[1] + (f64::from(y) + 0.5) / f64::from(h) * sh,
                );
                if feat.kind.is_edge() && !feat.covers(at) {
                    continue;
                }
                let l = px_luma(input.frame, x, y);
                region_peak = region_peak.max(l);
                if l > 0.20 {
                    if (at - middle).dot(Vec2::new(feat.normal[0], feat.normal[1])) > 0.0 {
                        lit_above = true;
                    } else {
                        lit_below = true;
                    }
                }
            }
        }
        let rn = [ov[0] as f32, ov[1] as f32, ov[2] as f32, ov[3] as f32];
        match feat.kind {
            FeatureKind::Clutter if region_peak > 0.15 => {
                out.push(LintFinding {
                    code: "clutter_cap".into(),
                    severity: LintSeverity::Error,
                    message: format!(
                        "Brightness over clutter `{}` is {:.0}% (keep dark <= 15%)",
                        feat.id,
                        region_peak * 100.0
                    ),
                    rect_norm: Some(rn),
                });
            }
            FeatureKind::Ledge | FeatureKind::Lip | FeatureKind::Upright => {
                if region_peak > 0.35 {
                    out.push(LintFinding {
                        code: "ledge_cap".into(),
                        severity: LintSeverity::Warning,
                        message: format!(
                            "Brightness over ledge/lip `{}` exceeds 35% cap ({:.0}%)",
                            feat.id,
                            region_peak * 100.0
                        ),
                        rect_norm: Some(rn),
                    });
                }
                if lit_above && lit_below {
                    out.push(LintFinding {
                        code: "ledge_smear".into(),
                        severity: LintSeverity::Error,
                        message: format!("Content smears continuously across ledge `{}`", feat.id),
                        rect_norm: Some(rn),
                    });
                }
            }
            _ => {}
        }
    }

    // 4. Pale surface brightness cap using scan white frame when available.
    if let Some(white) = input.white {
        if !white.data.is_empty() && peak_luma > 0.55 {
            let mut sum = 0u64;
            let step = (white.data.len() / 256).max(1);
            let mut cnt = 0u64;
            for &v in white.data.iter().step_by(step) {
                sum += u64::from(v);
                cnt += 1;
            }
            let mean_white = sum.checked_div(cnt).unwrap_or(0);
            if mean_white > 190 {
                out.push(LintFinding {
                    code: "pale_cap".into(),
                    severity: LintSeverity::Warning,
                    message: format!(
                        "Pale wall reflectance (white={mean_white}) with {:.0}% peak frame: lower surface level",
                        peak_luma * 100.0
                    ),
                    rect_norm: None,
                });
            }
        }
    }

    let _ = input.proj_size;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad_full() -> [Vec2; 4] {
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]
    }

    #[test]
    fn clean_centred_clock_passes_with_zero_findings() {
        let mut frame = Rgba::new(64, 64);
        for y in 18..46 {
            for x in 18..46 {
                frame.set(x, y, [180, 180, 180, 255]);
            }
        }
        let findings = check(&LintInput {
            frame: &frame,
            surface_quad: quad_full(),
            proj_size: (1920, 1080),
            features: &[],
            white: None,
            is_text_or_clock: true,
        });
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn catches_border_bleed_digit_clip_and_ledge_smear() {
        let mut frame = Rgba::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                frame.set(x, y, [240, 240, 240, 255]);
            }
        }
        let ledge = RoomFeature {
            normal: [0.0, -1.0],
            score: 0.9,
            ..RoomFeature::from_outline(
                "ledge-1",
                FeatureKind::Ledge,
                vec![
                    Vec2::new(0.1, 0.45),
                    Vec2::new(0.9, 0.45),
                    Vec2::new(0.9, 0.55),
                    Vec2::new(0.1, 0.55),
                ],
            )
        };
        let clutter = RoomFeature {
            normal: [0.0, 0.0],
            score: 0.9,
            ..RoomFeature::from_outline(
                "clutter-1",
                FeatureKind::Clutter,
                vec![
                    Vec2::new(0.2, 0.7),
                    Vec2::new(0.5, 0.7),
                    Vec2::new(0.5, 0.9),
                    Vec2::new(0.2, 0.9),
                ],
            )
        };
        let findings = check(&LintInput {
            frame: &frame,
            surface_quad: quad_full(),
            proj_size: (1920, 1080),
            features: &[ledge, clutter],
            white: Some(&Gray {
                width: 16,
                height: 16,
                data: vec![220; 256],
            }),
            is_text_or_clock: true,
        });
        let codes: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
        for expected in [
            "border_bleed",
            "digit_band",
            "clutter_cap",
            "ledge_cap",
            "ledge_smear",
            "pale_cap",
        ] {
            assert!(codes.contains(&expected), "missing {expected} in {codes:?}");
        }
    }
}
