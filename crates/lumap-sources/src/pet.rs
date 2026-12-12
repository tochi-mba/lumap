//! Procedural **Mote** animated character source drawn directly onto transparent RGBA8 frames.

use crate::{Frame, FrameSource};
use lumap_core::pet::{PetConfig, PetMood, PetPose};
use lumap_core::project::SourceKind;
use std::sync::Arc;

const PET_W: u32 = 480;
const PET_H: u32 = 270;

/// Live animated [`FrameSource`] drawing Mote according to [`PetConfig`].
pub struct PetSource {
    config: PetConfig,
    last_t: f64,
    last_key: Option<(PetPose, PetMood, i64, i64, u32)>,
    cached: Option<Arc<Frame>>,
}

impl PetSource {
    /// Creates a new procedural pet source.
    #[must_use]
    pub fn new(config: PetConfig) -> Self {
        Self {
            config,
            last_t: -1.0,
            last_key: None,
            cached: None,
        }
    }
}

impl FrameSource for PetSource {
    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Pet(cfg) = kind {
            if &self.config != cfg {
                self.config = cfg.clone();
                self.last_key = None;
            }
        }
    }

    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let phase_bucket = (t * 24.0).floor() as u32;
        let pos_q = (self.config.position * 1000.0).round() as i64;
        let scale_q = (self.config.scale * 1000.0).round() as i64;
        let key = (
            self.config.pose,
            self.config.mood,
            pos_q,
            scale_q,
            phase_bucket,
        );
        if self.last_key == Some(key) && (t - self.last_t).abs() < 1e-6 {
            return self.cached.clone();
        }
        self.last_t = t;
        self.last_key = Some(key);
        let frame = Arc::new(render_pet(&self.config, t));
        self.cached = Some(Arc::clone(&frame));
        Some(frame)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn render_pet(cfg: &PetConfig, t: f64) -> Frame {
    let [nx, ny] = cfg.point_along_path();
    let cx = nx as f32 * PET_W as f32;
    let speed = match cfg.mood {
        PetMood::Playful => 5.5,
        PetMood::Curious => 3.4,
        PetMood::Calm => 2.2,
        PetMood::Sleepy => 1.0,
    };
    let bob = match cfg.pose {
        PetPose::Walk => ((t * speed).sin().abs() * 7.0) as f32,
        PetPose::Leap => -((t * speed).sin().abs() * 18.0 + 10.0) as f32,
        PetPose::Sleep => 6.0,
        _ => ((t * speed).sin() * 2.5) as f32,
    };
    let cy = (ny as f32 * PET_H as f32 + bob).clamp(24.0, PET_H as f32 - 20.0);
    let r = (cfg.scale.clamp(0.06, 0.5) as f32 * PET_H as f32 * 0.42).max(10.0);
    let body_rx = if cfg.pose == PetPose::Sleep {
        r * 1.25
    } else {
        r
    };
    let body_ry = match cfg.pose {
        PetPose::Sleep => r * 0.58,
        PetPose::Sit => r * 1.05,
        _ => r * 0.85,
    };

    let base_r = (cfg.color[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let base_g = (cfg.color[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let base_b = (cfg.color[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    let base_a = cfg.color[3].clamp(0.0, 1.0);

    let wave_y = if cfg.pose == PetPose::Greet {
        (t * 7.0).sin() as f32 * r * 0.35
    } else {
        0.0
    };
    let tail_angle = (t * speed * 1.4).sin() as f32 * 0.45;
    let tail_x = cx - body_rx * 1.05;
    let tail_y = cy + tail_angle * r * 0.3;

    let head_x = cx
        + if cfg.pose == PetPose::Greet {
            r * 0.1
        } else {
            0.0
        };
    let head_y = cy - body_ry * 0.65;
    let head_r = r * 0.55;

    Frame::from_fn(PET_W, PET_H, |x, y| {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;

        // Soft body ellipse + head + perked ears + tail + greeting paw.
        let bd = (((px - cx) / body_rx).powi(2) + ((py - cy) / body_ry).powi(2)).sqrt();
        let hd = ((px - head_x).powi(2) + (py - head_y).powi(2)).sqrt() / head_r;
        let td = ((px - tail_x).powi(2) + (py - tail_y).powi(2)).sqrt() / (r * 0.28);
        let ear_l = (((px - (head_x - head_r * 0.55)) / (head_r * 0.3)).powi(2)
            + ((py - (head_y - head_r * 0.85)) / (head_r * 0.48)).powi(2))
        .sqrt();
        let ear_r = (((px - (head_x + head_r * 0.55)) / (head_r * 0.3)).powi(2)
            + ((py - (head_y - head_r * 0.85)) / (head_r * 0.48)).powi(2))
        .sqrt();
        let paw = if cfg.pose == PetPose::Greet {
            ((px - (head_x + body_rx * 0.85)).powi(2) + (py - (head_y + wave_y)).powi(2)).sqrt()
                / (r * 0.25)
        } else {
            99.0
        };

        let dist = bd.min(hd).min(td).min(ear_l).min(ear_r).min(paw);
        if dist > 1.2 {
            return [0, 0, 0, 0];
        }

        // Expressive eyes cut out as bright cyan/gold pupils unless sleeping.
        if cfg.pose != PetPose::Sleep {
            let eye_h = if cfg.mood == PetMood::Sleepy {
                head_r * 0.08
            } else {
                head_r * 0.16
            };
            let le = (((px - (head_x - head_r * 0.32)) / (head_r * 0.14)).powi(2)
                + ((py - (head_y - head_r * 0.05)) / eye_h).powi(2))
            .sqrt();
            let re = (((px - (head_x + head_r * 0.32)) / (head_r * 0.14)).powi(2)
                + ((py - (head_y - head_r * 0.05)) / eye_h).powi(2))
            .sqrt();
            if le < 1.0 || re < 1.0 {
                return [32, 36, 44, (255.0 * base_a).round() as u8];
            }
        }

        let cov = if dist <= 1.0 { 1.0 } else { (1.2 - dist) / 0.2 };
        let shade = (1.0 - dist * 0.18).clamp(0.7, 1.0);
        [
            (f32::from(base_r) * shade).round() as u8,
            (f32::from(base_g) * shade).round() as u8,
            (f32::from(base_b) * shade).round() as u8,
            (cov * base_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pet_draws_luminous_silhouette_and_moves_with_position() {
        let left_cfg = PetConfig {
            position: 0.15,
            pose: PetPose::Walk,
            ..Default::default()
        };
        let right_cfg = PetConfig {
            position: 0.85,
            pose: PetPose::Greet,
            ..Default::default()
        };
        let mut src = PetSource::new(left_cfg);
        let f_left = src.frame(0.5).unwrap();
        let left_mass: u64 = f_left
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, px)| (*i as u32 % f_left.width) < f_left.width / 2 && px[3] > 200)
            .count() as u64;
        assert!(left_mass > 100);

        src.configure(&SourceKind::Pet(right_cfg));
        let f_right = src.frame(1.0).unwrap();
        let right_mass: u64 = f_right
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, px)| (*i as u32 % f_right.width) > f_right.width / 2 && px[3] > 200)
            .count() as u64;
        assert!(right_mass > 100);
        assert_ne!(f_left.rgba, f_right.rgba);
    }
}
