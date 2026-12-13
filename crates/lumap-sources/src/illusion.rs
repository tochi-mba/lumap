//! Live 3D illusion source rendering a perspective [`IllusionShape`] (`Globe`, `BoxHole`,
//! `Sprite3d`) through the chosen [`IllusionViewpoint`]'s calibrated homography.

use crate::{Frame, FrameSource};
use lumap_core::geom::Vec2;
use lumap_core::illusion::{IllusionConfig, IllusionShape, IllusionViewpoint};
use lumap_core::project::{Project, SourceKind};
use std::sync::Arc;

const ILLUSION_W: u32 = 384;
const ILLUSION_H: u32 = 216;

/// Live [`FrameSource`] drawing 3D viewpoint-corrected illusion geometry.
pub struct IllusionSource {
    config: IllusionConfig,
    viewpoints: Vec<IllusionViewpoint>,
    cached: Option<Arc<Frame>>,
    last_t: f64,
}

impl IllusionSource {
    /// Creates an illusion source with no viewpoints loaded yet (populated on `configure_project`).
    #[must_use]
    pub fn new(config: IllusionConfig) -> Self {
        Self::with_viewpoints(config, Vec::new())
    }

    /// Creates an illusion source with explicit viewpoint calibrations (handy in headless tests).
    #[must_use]
    pub fn with_viewpoints(config: IllusionConfig, viewpoints: Vec<IllusionViewpoint>) -> Self {
        Self {
            config,
            viewpoints,
            cached: None,
            last_t: -1.0,
        }
    }
}

impl FrameSource for IllusionSource {
    fn is_live(&self) -> bool {
        self.config.spin_speed.abs() > 0.01 || self.config.shape == IllusionShape::Globe
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Illusion(cfg) = kind {
            if &self.config != cfg {
                self.config = cfg.clone();
                self.cached = None;
            }
        }
    }

    fn configure_project(&mut self, project: &Project) {
        if self.viewpoints != project.viewpoints {
            self.viewpoints.clone_from(&project.viewpoints);
            self.cached = None;
        }
    }

    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if self.cached.is_some() && !self.is_live() {
            return self.cached.clone();
        }
        if self.cached.is_some() && (t - self.last_t).abs() < 1.0 / 30.0 {
            return self.cached.clone();
        }
        self.last_t = t;
        let vp = self
            .viewpoints
            .iter()
            .find(|v| v.id == self.config.viewpoint);
        let frame = Arc::new(render_illusion(&self.config, vp, t));
        self.cached = Some(Arc::clone(&frame));
        Some(frame)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn render_illusion(cfg: &IllusionConfig, viewpoint: Option<&IllusionViewpoint>, t: f64) -> Frame {
    let homography = viewpoint.and_then(IllusionViewpoint::homography);
    let anchor = Vec2::new(
        f64::from(cfg.position[0].clamp(0.0, 1.0)),
        f64::from(cfg.position[1].clamp(0.0, 1.0)),
    );
    let _depth = cfg.position[2].clamp(0.2, 2.0);
    let rad = f64::from(cfg.radius.clamp(0.04, 0.45));
    let cr = cfg.color[0].clamp(0.0, 1.0);
    let cg = cfg.color[1].clamp(0.0, 1.0);
    let cb = cfg.color[2].clamp(0.0, 1.0);
    let ca = cfg.color[3].clamp(0.0, 1.0);
    let spin = t * f64::from(cfg.spin_speed);

    Frame::from_fn(ILLUSION_W, ILLUSION_H, |px, py| {
        let proj_p = Vec2::new(
            (f64::from(px) + 0.5) / f64::from(ILLUSION_W),
            (f64::from(py) + 0.5) / f64::from(ILLUSION_H),
        );
        let vp_p = homography
            .as_ref()
            .and_then(|h| h.unmap(proj_p))
            .unwrap_or(proj_p);
        let dx = (vp_p.x - anchor.x) / rad;
        let dy = (vp_p.y - anchor.y) / rad;

        match cfg.shape {
            IllusionShape::Globe => {
                let r2 = dx * dx + dy * dy;
                if r2 > 1.0 {
                    return [0, 0, 0, 0];
                }
                let nz = (1.0 - r2).sqrt();
                // Simple directional key light + rotating meridian/latitude bands.
                let diffuse = (dx * -0.45 + dy * -0.45 + nz * 0.77).clamp(0.15, 1.0);
                let lon = (dx.atan2(nz) + spin).rem_euclid(std::f64::consts::TAU);
                let lat = (dy.clamp(-1.0, 1.0)).asin();
                let band = if (lon * 6.0 / std::f64::consts::PI).fract() < 0.14
                    || (lat * 8.0 / std::f64::consts::PI).abs().fract() < 0.12
                {
                    1.28
                } else {
                    0.92
                };
                let k = (diffuse * band).clamp(0.0, 1.0) as f32;
                [
                    (cr * k * 255.0).round() as u8,
                    (cg * k * 255.0).round() as u8,
                    (cb * k * 255.0).round() as u8,
                    (ca * 255.0).round() as u8,
                ]
            }
            IllusionShape::BoxHole => {
                if dx.abs() > 1.0 || dy.abs() > 1.0 {
                    return [0, 0, 0, 0];
                }
                let inner = 0.52_f64;
                let shade: f64 = if dx.abs() < inner && dy.abs() < inner {
                    0.22
                } else if dy.abs() >= dx.abs() {
                    if dy < 0.0 {
                        0.45
                    } else {
                        0.85
                    }
                } else if dx < 0.0 {
                    0.65
                } else {
                    0.55
                };
                let edge_line: f64 =
                    if (dx.abs() - inner).abs() < 0.03 || (dy.abs() - inner).abs() < 0.03 {
                        1.2
                    } else {
                        1.0
                    };
                let k = (shade * edge_line).clamp(0.0, 1.0) as f32;
                [
                    (cr * k * 255.0).round() as u8,
                    (cg * k * 255.0).round() as u8,
                    (cb * k * 255.0).round() as u8,
                    (ca * 255.0).round() as u8,
                ]
            }
            IllusionShape::Sprite3d => {
                let d = (dx * dx + dy * dy).sqrt();
                if d > 1.0 {
                    return [0, 0, 0, 0];
                }
                let glow = ((1.0 - d) * 1.15).clamp(0.0, 1.0) as f32;
                [
                    (cr * glow * 255.0).round() as u8,
                    (cg * glow * 255.0).round() as u8,
                    (cb * glow * 255.0).round() as u8,
                    (glow * ca * 255.0).round() as u8,
                ]
            }
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn two_viewpoints_project_globe_to_distinct_projector_regions() {
        let vp_a = IllusionViewpoint {
            id: "doorway".into(),
            name: "Doorway".into(),
            pairs: vec![
                ([0.0, 0.0], [0.05, 0.1]),
                ([1.0, 0.0], [0.45, 0.1]),
                ([1.0, 1.0], [0.45, 0.9]),
                ([0.0, 1.0], [0.05, 0.9]),
            ],
            white_ref: None,
            black_ref: None,
            camera_id: None,
            azimuth_deg: None,
        };
        let vp_b = IllusionViewpoint {
            id: "sofa".into(),
            name: "Sofa".into(),
            pairs: vec![
                ([0.0, 0.0], [0.55, 0.1]),
                ([1.0, 0.0], [0.95, 0.1]),
                ([1.0, 1.0], [0.95, 0.9]),
                ([0.0, 1.0], [0.55, 0.9]),
            ],
            white_ref: None,
            black_ref: None,
            camera_id: None,
            azimuth_deg: None,
        };
        let mut src_a = IllusionSource::with_viewpoints(
            IllusionConfig {
                viewpoint: "doorway".into(),
                shape: IllusionShape::Globe,
                ..Default::default()
            },
            vec![vp_a, vp_b.clone()],
        );
        let fa = src_a.frame(0.0).unwrap();
        let mut src_b = IllusionSource::with_viewpoints(
            IllusionConfig {
                viewpoint: "sofa".into(),
                shape: IllusionShape::Globe,
                ..Default::default()
            },
            vec![vp_b],
        );
        let fb = src_b.frame(0.0).unwrap();

        let left_lit = fa
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, p)| (*i as u32 % fa.width) < fa.width / 2 && p[3] > 200)
            .count();
        let right_lit = fb
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, p)| (*i as u32 % fb.width) >= fb.width / 2 && p[3] > 200)
            .count();
        assert!(left_lit > 200 && right_lit > 200);
        assert_ne!(fa.rgba, fb.rgba);
    }
}
