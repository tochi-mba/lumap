//! What *Keep your shadow* is told of the room besides the shadows themselves: whether the
//! camera still looks, how late it is, and where a torch shines on the wall.
//!
//! The effect's whole picture stays in what the camera is told to expect (see [`steady`]):
//! the shapes it keeps are dark on a glowing wall, and left out they would be found again as
//! people.

use super::{pen_position, Inputs};
use lumap_core::project::{PaintInput, RoomEffect, SourceKind};
use lumap_vision::room_fx::ShadowWatch;
use std::sync::PoisonError;
use std::time::Instant;

/// Whether what `effect` draws never depends on where people stand this moment, though it
/// reads their shadows. Its picture is then part of what the camera should see.
pub(super) fn steady(effect: RoomEffect) -> bool {
    effect == RoomEffect::KeepShadow
}

/// The projector a torch may write on through `kind`: paint drawn with a light, and glow
/// paint, which any light charges.
pub(super) fn torch_projector(kind: &SourceKind) -> Option<&String> {
    match kind {
        SourceKind::Paint {
            projector,
            input: PaintInput::Light,
            ..
        }
        | SourceKind::Room {
            projector,
            effect: RoomEffect::KeepShadow,
            ..
        } => Some(projector),
        _ => None,
    }
}

/// What the effect is told this frame, `dt` real seconds after the last, on a wall `size` big.
/// `held` is a source whose speed is 0: its clocks stand still too.
pub(super) fn watch(inputs: &Inputs, size: (u32, u32), dt: f64, held: bool) -> ShadowWatch {
    let real = Some(if held { 0.0 } else { dt as f32 });
    if let Some((_, light)) = inputs.sim_pointer {
        // The Simulated Wall: its shadow is as good as a camera with no delay, and its light
        // is a lamp already.
        return ShadowWatch {
            camera: !light,
            real,
            ..ShadowWatch::default()
        };
    }
    let delay = inputs.scan.as_ref().zip(inputs.vision.as_ref());
    let delay = delay.and_then(|(scan, vision)| {
        let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let delay = vision.delay();
        let moves = seen.changed.is_some() && !seen.stale(Instant::now(), delay);
        (moves && seen.shadows.contains_key(&scan.projector)).then_some(delay.as_secs_f32())
    });
    ShadowWatch {
        camera: delay.is_some(),
        delay: delay.unwrap_or(0.0),
        torch: pen_position(inputs, PaintInput::Light, size).map(|p| [p.x as f32, p.y as f32]),
        real,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render, State};
    use super::*;
    use lumap_core::project::RoomTuning;
    use std::sync::Arc;

    const SIZE: (u32, u32) = (160, 90);

    #[test]
    fn with_no_camera_there_is_nobody_to_wait_for() {
        let none = watch(&Inputs::default(), SIZE, 0.04, false);
        assert!(!none.camera && none.torch.is_none() && none.delay <= 0.0);
        assert!(none.real.is_some_and(|r| (r - 0.04).abs() < 1e-6));
        let held = watch(&Inputs::default(), SIZE, 0.04, true);
        assert!(held.real.is_some_and(|r| r <= 0.0));
        // The Simulated Wall's shadow is as good as a camera; its light is a lamp, not a torch.
        let at = |light| Inputs {
            sim_pointer: Some(([0.5, 0.5], light)),
            ..Inputs::default()
        };
        assert!(watch(&at(false), SIZE, 0.04, false).camera);
        let light = watch(&at(true), SIZE, 0.04, false);
        assert!(!light.camera && light.torch.is_none());
    }

    #[test]
    fn a_shadow_on_the_simulated_wall_stays_when_it_has_gone() {
        let kind = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::KeepShadow,
            color: RoomEffect::KeepShadow.default_color(),
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let scan = Arc::new(crate::scan::leaning_scan("left"));
        let mut state = State::default();
        let dark_after = |state: &mut State, stands: bool| {
            let mut inputs = Inputs {
                scan: Some(Arc::clone(&scan)),
                ..Inputs::default()
            };
            let mut frame = None;
            for i in 0..12 * 10 {
                inputs.sim_pointer = (stands && i < 115).then_some(([0.3, 0.5], false));
                frame = Some(render(&kind, &inputs, state, 0.1, f64::from(i) * 0.1, 0));
            }
            let frame = frame.unwrap();
            let light = |x: u32, y: u32| {
                let i = ((y * frame.width + x) * 4) as usize;
                u32::from(frame.rgba[i + 1]) * u32::from(frame.rgba[i + 3]) / 255
            };
            light(frame.width * 3 / 10, frame.height / 2) * 4
                < light(frame.width * 7 / 10, frame.height / 2)
        };
        assert!(
            !dark_after(&mut State::default(), false),
            "nobody, no shape"
        );
        assert!(dark_after(&mut state, true), "it is still there");
    }

    fn pixel_luminance(p: [u8; 4]) -> f64 {
        let alpha = f64::from(p[3]) / 255.0;
        if alpha <= 0.0 {
            return 0.0;
        }
        let part = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        alpha * (0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]))
    }

    fn grid_luminance(frame: &lumap_sources::Frame) -> Vec<f64> {
        const PLACES: usize = 8;
        const POINTS: usize = 4;
        let across = PLACES * POINTS;
        let mut lit = vec![0.0; PLACES * PLACES];
        for y in 0..across {
            for x in 0..across {
                let cx = x * frame.width as usize / across;
                let cy = y * frame.height as usize / across;
                let i = (cy * frame.width as usize + cx) * 4;
                let p = [
                    frame.rgba[i],
                    frame.rgba[i + 1],
                    frame.rgba[i + 2],
                    frame.rgba[i + 3],
                ];
                lit[y / POINTS * PLACES + x / POINTS] +=
                    pixel_luminance(p) / (POINTS * POINTS) as f64;
            }
        }
        lit
    }

    fn max_flashes_per_second(frames: &[Vec<f64>], rate: usize) -> usize {
        const PLACES: usize = 8;
        if frames.is_empty() {
            return 0;
        }
        let worst_second = |lit: &[f64]| {
            let (mut low, mut high) = (lit[0], lit[0]);
            let mut rising = None;
            let mut turns = Vec::new();
            for (i, &v) in lit.iter().enumerate() {
                (low, high) = (low.min(v), high.max(v));
                if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
                    (rising, high) = (Some(true), v);
                    turns.push(i);
                } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
                    (rising, low) = (Some(false), v);
                    turns.push(i);
                }
                match rising {
                    Some(true) => low = v,
                    Some(false) => high = v,
                    None => {}
                }
            }
            let in_sec = |i: &usize| turns.iter().filter(|t| (*i..i + rate).contains(t)).count();
            turns.iter().map(in_sec).max().unwrap_or(0) / 2
        };
        let mut worst: Vec<usize> = (0..PLACES * PLACES)
            .map(|cell| {
                let series: Vec<f64> = frames.iter().map(|s| s[cell]).collect();
                worst_second(&series)
            })
            .collect();
        worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
        worst[worst.len() / 4]
    }

    #[test]
    fn runs_in_every_stage_scene_with_dark_borders_and_safe_flash_rate() {
        use crate::room_stage::{Run, Scene, Stage, FPS};
        use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;

        let stage = Stage::new();
        let limit = PHOTOSAFE_FLASHES_PER_SECOND as usize;
        for scene in Scene::ALL {
            let scan = stage.scan(scene);
            let size = super::super::source_size(Some(scan));
            let reach = scan.reach_at(size);
            let border_pixels: Vec<(u32, u32, usize)> = (0..size.1)
                .flat_map(|y| (0..size.0).map(move |x| (x, y)))
                .filter(|&(x, y)| reach.dt.get(x, y) <= reach.band)
                .map(|(x, y)| (x, y, (y * size.0 + x) as usize * 4))
                .collect();
            let mut run = Run::new(&stage, RoomEffect::KeepShadow, scene, None);
            let mut drew = false;
            let total_frames = 10 * FPS;
            let mut samples = Vec::with_capacity(total_frames as usize);
            for i in 0..total_frames {
                let frame = run.next_frame();
                assert_eq!((frame.width, frame.height), size, "{scene:?}");
                samples.push(grid_luminance(&frame));
                if i % 6 != 0 {
                    continue;
                }
                for &(x, y, offset) in &border_pixels {
                    let px = &frame.rgba[offset..offset + 4];
                    assert_eq!(px, [0; 4], "{scene:?}: border lit at ({x}, {y})");
                }
                for (n, px) in frame.rgba.chunks_exact(4).enumerate() {
                    let (x, y) = (n as u32 % frame.width, n as u32 / frame.width);
                    assert!(
                        px[3] > 0 || px[..3] == [0, 0, 0],
                        "{scene:?}: clear is not black at ({x}, {y})"
                    );
                    drew |= px[3] > 0;
                }
            }
            assert!(drew, "{scene:?}: drew nothing");
            let flashes = max_flashes_per_second(&samples, FPS as usize);
            assert!(
                flashes <= limit,
                "{scene:?}: {flashes} flashes/s exceeds cap of {limit}"
            );
        }
    }
}
