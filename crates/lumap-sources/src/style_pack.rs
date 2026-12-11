//! Restyles rendered ambient widget [`Frame`]s according to an active [`PackStyle`],
//! transforming foreground strokes/glyphs, adding subtle idle shimmer or glow, and
//! optionally laying down a matte dark floor.

use crate::Frame;
use lumap_core::style_pack::PackStyle;

/// Restyles `frame` in-place to match `style` at playback `time` (seconds).
pub fn apply_pack_to_frame(frame: &mut Frame, style: &PackStyle, time: f64) {
    if frame.rgba.len() < 4 || style.type_scale <= 0.0 {
        return;
    }
    let shimmer = if style.shimmer_amp > 0.0 {
        1.0 - style.shimmer_amp * 0.5 * (1.0 - (time * 1.4).sin() as f32)
    } else {
        1.0
    };
    let floor_a = (style.bg_floor[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    let glow_boost = (style.glow.clamp(0.0, 1.0) * 0.16).min(0.25);

    for px in frame.rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            if floor_a > 0 {
                px[0] = (style.bg_floor[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                px[1] = (style.bg_floor[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                px[2] = (style.bg_floor[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                px[3] = floor_a;
            }
            continue;
        }
        let r = f32::from(px[0]) / 255.0;
        let g = f32::from(px[1]) / 255.0;
        let b = f32::from(px[2]) / 255.0;
        let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = max_c - min_c;

        // Saturated pixels track `accent`; neutral bright pixels track `primary`; mid/dim track `muted`.
        let tint = if sat > 0.22 {
            style.accent
        } else if luma < 0.45 {
            style.muted
        } else {
            style.primary
        };
        let strength = (luma * (0.85 + glow_boost) + 0.15).clamp(0.0, 1.0) * shimmer;
        px[0] = (tint[0] * strength * 255.0).clamp(0.0, 255.0).round() as u8;
        px[1] = (tint[1] * strength * 255.0).clamp(0.0, 255.0).round() as u8;
        px[2] = (tint[2] * strength * 255.0).clamp(0.0, 255.0).round() as u8;

        if floor_a > 0 && a < floor_a {
            px[3] = floor_a;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live_input::camera::FakeCamera;
    use crate::SourceSet;
    use lumap_core::project::{
        BannerLook, ClockFace, DeviceStatus, PictureFrame, Project, Source, SourceKind,
    };
    use lumap_core::style_pack::StylePack;
    use std::path::Path;
    use std::sync::Arc;

    #[test]
    fn switching_style_pack_restyles_three_widgets_in_one_frame() {
        let mut p = Project::default();
        p.sources.push(Source {
            id: "w-clock".into(),
            kind: SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            },
        });
        p.sources.push(Source {
            id: "w-notices".into(),
            kind: SourceKind::Notifications {
                speed: 1.0,
                color: [1.0; 4],
                passes: 1,
                wide: 4.0,
                images: false,
                image_peak: 0.7,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            },
        });
        p.sources.push(Source {
            id: "w-status".into(),
            kind: SourceKind::DeviceStatus(DeviceStatus::default()),
        });
        let cam: Arc<dyn crate::live_input::camera::CameraBackend> =
            Arc::new(FakeCamera::solid("fake", 16, 16, [0, 0, 0, 255]));
        let (mut set, errs) = SourceSet::open_with(&p, Path::new("."), &cam);
        assert!(errs.is_empty(), "{errs:?}");
        crate::live_input::notices::push("Mail", "New message", "Look at the wall");
        set.poll_at(1.0);
        set.poll_at(1.35);
        let before: Vec<Vec<u8>> = ["w-clock", "w-notices", "w-status"]
            .iter()
            .map(|id| set.cache.get(*id).unwrap().rgba.clone())
            .collect();

        // Switch style pack -> single poll_at updates all three widgets immediately.
        let neon = PackStyle::resolve(StylePack::Neon, None);
        set.set_style_pack(Some(neon), std::collections::HashMap::new());
        set.poll_at(1.366);
        let after: Vec<Vec<u8>> = ["w-clock", "w-notices", "w-status"]
            .iter()
            .map(|id| set.cache.get(*id).unwrap().rgba.clone())
            .collect();

        assert_ne!(before[0], after[0], "clock did not restyle in one frame");
        assert_ne!(before[1], after[1], "notifications did not restyle");
        assert_ne!(before[2], after[2], "device status did not restyle");
    }
}
