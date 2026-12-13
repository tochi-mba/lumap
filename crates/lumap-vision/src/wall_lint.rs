//! Projector-space frame lint for `POST /lab/lint`: inspects a candidate projector frame
//! before it hits the wall for feathered-border spill, occlusion/step gaps, bright caps over pale
//! paint, unaligned hard edges against real scanned room edges, and fine lines in soft focus.

use crate::ambient_lint::{LintFinding, LintSeverity};
use crate::correspondence::ProjectorMap;
use crate::depth::Steps;
use crate::{Gray, Rgba};
use lumap_core::blend::EdgeBlend;

/// Inputs to [`check_wall_frame`] for one projector frame.
pub struct WallLintInput<'a> {
    /// Candidate frame in projector coordinates.
    pub frame: &'a Rgba,
    /// Output edge-blend configuration.
    pub blend: EdgeBlend,
    /// Optional projector-to-camera correspondence map from the scan.
    pub map: Option<&'a ProjectorMap>,
    /// Optional camera-space depth step grid from the scan.
    pub steps: Option<&'a Steps>,
    /// Optional projector-space scanned room edge map (`> 0` where real edges exist).
    pub edges: Option<&'a Gray>,
    /// Optional camera white photo from the scan (`> 200` marks pale high-ambient paint).
    pub white: Option<&'a Gray>,
    /// Optional camera sharpness map from the scan.
    pub sharp: Option<&'a Rgba>,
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

/// Inspects a projector-space RGBA frame against edge blends and available scan maps.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
pub fn check_wall_frame(input: &WallLintInput<'_>) -> Vec<LintFinding> {
    let (w, h) = (input.frame.width, input.frame.height);
    if w == 0 || h == 0 || input.frame.data.len() < (w * h * 4) as usize {
        return Vec::new();
    }
    let step_x = (w / 160).max(1);
    let step_y = (h / 90).max(1);
    let (wf, hf) = (f64::from(w), f64::from(h));

    let mut feather_hits = 0usize;
    let mut gap_hits = 0usize;
    let mut bright_pale_hits = 0usize;
    let mut unaligned_edges = 0usize;
    let mut thin_soft_hits = 0usize;

    for y in (0..h).step_by(step_y as usize) {
        let ny = (f64::from(y) + 0.5) / hf;
        for x in (0..w).step_by(step_x as usize) {
            let l = px_luma(input.frame, x, y);
            let nx = (f64::from(x) + 0.5) / wf;

            // 1. Lit pixels landing in a projector edge-blend feather strip.
            if l > 0.12 && input.blend.linear_factor(nx, ny) < 0.95 {
                feather_hits += 1;
            }

            // 4. Hard straight edges in the frame that are not near any real scanned room edge.
            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let gx = (px_luma(input.frame, x + 1, y) - px_luma(input.frame, x - 1, y)).abs();
                let gy = (px_luma(input.frame, x, y + 1) - px_luma(input.frame, x, y - 1)).abs();
                let grad = gx.max(gy);
                if grad > 0.45 {
                    if let Some(edges) = input.edges {
                        let ex = ((nx * f64::from(edges.width)).floor() as i64)
                            .clamp(0, i64::from(edges.width.max(1)) - 1);
                        let ey = ((ny * f64::from(edges.height)).floor() as i64)
                            .clamp(0, i64::from(edges.height.max(1)) - 1);
                        let near_real = (-3..=3).any(|dy| {
                            (-3..=3).any(|dx| {
                                let sx =
                                    (ex + dx).clamp(0, i64::from(edges.width.max(1)) - 1) as u32;
                                let sy =
                                    (ey + dy).clamp(0, i64::from(edges.height.max(1)) - 1) as u32;
                                edges.get(sx, sy) > 20
                            })
                        });
                        if !near_real {
                            unaligned_edges += 1;
                        }
                    }
                }
            }

            if l <= 0.10 {
                continue;
            }
            if let Some(map) = input.map {
                let mx = ((nx * f64::from(map.proj_w)).floor() as u32).min(map.proj_w.max(1) - 1);
                let my = ((ny * f64::from(map.proj_h)).floor() as u32).min(map.proj_h.max(1) - 1);
                match map.get(mx, my) {
                    None => gap_hits += 1,
                    Some(cam) => {
                        // 2. Occlusion / depth-step crossings.
                        if input.steps.is_some_and(|st| st.is_step(cam)) {
                            gap_hits += 1;
                        }
                        let cx = (cam.x.round() as i64).max(0) as u32;
                        let cy = (cam.y.round() as i64).max(0) as u32;
                        // 3. Bright overdrive caps on pale high-ambient surfaces.
                        if l > 0.80 {
                            if let Some(white) = input.white {
                                if cx < white.width && cy < white.height && white.get(cx, cy) > 200
                                {
                                    bright_pale_hits += 1;
                                }
                            }
                        }
                        // 5. Thin bright strokes landing in soft-focus zones.
                        if l > 0.35 && x > 1 && x + 2 < w && y > 1 && y + 2 < h {
                            let thin_x = px_luma(input.frame, x - 2, y) < 0.08
                                && px_luma(input.frame, x + 2, y) < 0.08;
                            let thin_y = px_luma(input.frame, x, y - 2) < 0.08
                                && px_luma(input.frame, x, y + 2) < 0.08;
                            if thin_x || thin_y {
                                if let Some(sharp) = input.sharp {
                                    let f = crate::focus::of(sharp, [(cx, cy)]);
                                    if f.sharpest_px.is_some_and(|px| px > 8) {
                                        thin_soft_hits += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut out = Vec::new();
    if feather_hits > 0 {
        out.push(LintFinding {
            code: "feathered_border".into(),
            severity: LintSeverity::Warning,
            message: format!("{feather_hits} sampled lit px fall inside feathered blend borders"),
            rect_norm: None,
        });
    }
    if gap_hits > 0 {
        out.push(LintFinding {
            code: "occlusion_gap".into(),
            severity: LintSeverity::Error,
            message: format!("{gap_hits} sampled lit px cross depth steps or unseen camera gaps"),
            rect_norm: None,
        });
    }
    if bright_pale_hits > 0 {
        out.push(LintFinding {
            code: "bright_cap".into(),
            severity: LintSeverity::Warning,
            message: format!("{bright_pale_hits} bright px overheat pale surfaces"),
            rect_norm: None,
        });
    }
    if unaligned_edges > 2 {
        out.push(LintFinding {
            code: "unaligned_edge".into(),
            severity: LintSeverity::Warning,
            message: format!(
                "{unaligned_edges} hard straight frame edges do not match scanned room edges"
            ),
            rect_norm: None,
        });
    }
    if thin_soft_hits > 0 {
        out.push(LintFinding {
            code: "too_thin_for_focus".into(),
            severity: LintSeverity::Warning,
            message: format!("{thin_soft_hits} thin 1-3 px strokes fall in soft projector focus"),
            rect_norm: None,
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::blend::BlendEdge;
    use lumap_core::geom::Vec2;

    #[test]
    fn wall_lint_flags_border_gap_bright_pale_unaligned_edges_and_thin_soft() {
        let mut map = ProjectorMap {
            proj_w: 64,
            proj_h: 36,
            cam: vec![[32.0, 18.0]; 64 * 36],
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        // Leave bottom-right quarter unseen to trigger occlusion_gap.
        for y in 20..36 {
            for x in 40..64 {
                map.cam[y * 64 + x] = [f32::NAN, f32::NAN];
            }
        }
        let steps = Steps {
            spacing: 6,
            size: (12, 8),
            jump: vec![Some(0.0); 96],
        };
        let edges = Gray::from_fn(64, 36, |_, _| 0);
        let white = Gray::from_fn(64, 36, |_, _| 230);
        let sharp = Rgba::from_fn(64, 36, |_, _| [4, 8, 25, 65]);
        let blend = EdgeBlend {
            left: BlendEdge {
                width: 0.2,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut frame = Rgba::from_fn(64, 36, |_, _| [0, 0, 0, 255]);
        // Bright strip in left blend border + unseen quarter + isolated 1px horizontal line across middle.
        for x in 0..64 {
            frame.set(x, 18, [255, 255, 255, 255]);
            if x < 10 {
                frame.set(x, 4, [240, 240, 240, 255]);
            }
        }
        for y in 22..34 {
            for x in 44..60 {
                frame.set(x, y, [240, 240, 240, 255]);
            }
        }
        let findings = check_wall_frame(&WallLintInput {
            frame: &frame,
            blend,
            map: Some(&map),
            steps: Some(&steps),
            edges: Some(&edges),
            white: Some(&white),
            sharp: Some(&sharp),
        });
        let codes: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
        for expected in [
            "feathered_border",
            "occlusion_gap",
            "bright_cap",
            "unaligned_edge",
            "too_thin_for_focus",
        ] {
            assert!(codes.contains(&expected), "missing {expected} in {codes:?}");
        }
        let _ = Vec2::ZERO;
    }
}
