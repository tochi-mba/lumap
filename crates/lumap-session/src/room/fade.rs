//! Runtime state and scan inspection for **Fade the Room** (`light-fade-the-room`).
//!
//! Uses a scan's measured 3x3 wall colour return (`ScanData::gives_back`, `wall_return.bin`)
//! whenever present and usable, and cleanly falls back to `ScanData::photo` on older scans.
//! The [`CorrectionMap`] is built once per scan and setting combination and reused across frames.

use super::Inputs;
use crate::scan::ScanData;
use lumap_core::project::{FadeStage, RoomTuning};
use lumap_vision::room_fields::light_fade::{
    black_mean_luma, build_correction_from_packed, build_correction_from_photo, fade_amount_at,
    render_fade_frame_into, room_is_too_light, CorrectionMap, FadeMode, LightFadeSettings,
    ROOM_TOO_LIGHT_MSG,
};
use lumap_vision::room_fields::wall_return::RESCAN_FOR_COLOUR_MSG;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::LightDrive as Drive;
use lumap_vision::Rgba;

/// Key identifying the exact settings and blur radius a cached [`CorrectionMap`] was built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CacheKey {
    mode: FadeMode,
    light_level_bits: u32,
    blur_radius_px: usize,
    size: (u32, u32),
}

/// Summary of what a scan provides for **Fade the Room**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeScanStatus {
    /// True when the projector has a usable measured `wall_return.bin`.
    pub using_wall_return: bool,
    /// True when the ambient black frame is too bright to fade cleanly.
    pub too_light: bool,
    /// Optional plain-English note when ambient light is too high.
    pub too_light_msg: Option<&'static str>,
    /// Optional plain-English note when falling back to the scan photo instead of wall return.
    pub fallback_msg: Option<&'static str>,
}

/// Inspects `scan` for **Fade the Room** readiness and fallback notices.
#[must_use]
pub fn describe_scan(scan: &ScanData) -> FadeScanStatus {
    let using_wall_return = scan
        .gives_back
        .as_ref()
        .is_some_and(|w| w.summary().is_usable());
    let too_light = room_is_too_light(black_mean_luma(&scan.black));
    FadeScanStatus {
        using_wall_return,
        too_light,
        too_light_msg: too_light.then_some(ROOM_TOO_LIGHT_MSG),
        fallback_msg: (!using_wall_return).then_some(RESCAN_FOR_COLOUR_MSG),
    }
}

/// Converts persisted [`RoomTuning`] fade settings into `lumap-vision`'s [`LightFadeSettings`].
#[must_use]
pub fn to_vision_settings(tuning: &RoomTuning) -> LightFadeSettings {
    let fade = tuning.fade.sane();
    let mode = match fade.stage {
        FadeStage::Colour => FadeMode::Colour,
        FadeStage::BlackAndWhite => FadeMode::BlackAndWhite,
        FadeStage::Blank => FadeMode::Blank,
    };
    LightFadeSettings {
        mode,
        fade_seconds: fade.fade_seconds,
        light_level: fade.light_level,
        people_keep_colour: fade.people_keep_colour,
    }
    .clamped()
}

/// Estimates a gentle blur-softening radius (`0..=4` px) from the scan's focus field.
fn blur_radius_for(fields: &RoomFields) -> usize {
    if fields.blur_px.data.is_empty() {
        return 0;
    }
    let mut sum = 0.0_f64;
    let mut count = 0u32;
    for &v in &fields.blur_px.data {
        if v.is_finite() && v > 0.0 {
            sum += f64::from(v);
            count += 1;
        }
    }
    if count == 0 {
        0
    } else {
        ((sum / f64::from(count)).round() as usize).clamp(0, 4)
    }
}

/// Per-source runtime state holding the cached [`CorrectionMap`] between frames.
#[derive(Debug, Default)]
pub(super) struct FadeRoom {
    key: Option<CacheKey>,
    correction: Option<CorrectionMap>,
    /// Whether the cached map came from measured `wall_return.bin` (false = photo fallback).
    pub(super) using_wall_return: bool,
    /// Number of unfixable (clipped) pixels reported by the cached map.
    pub(super) clipped_pixels: usize,
}

impl FadeRoom {
    /// Builds (or reuses) the correction map and writes one frame into `out`.
    pub(super) fn render(
        &mut self,
        out: &mut Rgba,
        inputs: &Inputs,
        fields: &RoomFields,
        drive: &Drive<'_>,
        tuning: &RoomTuning,
        size: (u32, u32),
    ) {
        let Some(scan) = inputs.scan.as_deref() else {
            clear_transparent(out, size);
            return;
        };
        let settings = to_vision_settings(tuning);
        let blur_radius_px = blur_radius_for(fields);
        let key = CacheKey {
            mode: settings.mode,
            light_level_bits: settings.light_level.to_bits(),
            blur_radius_px,
            size,
        };
        if self.key != Some(key) || self.correction.is_none() {
            let (map, used_wall_return) =
                build_for_scan(scan, size, &settings, blur_radius_px);
            self.clipped_pixels = map.clipped_pixels;
            self.using_wall_return = used_wall_return;
            self.correction = Some(map);
            self.key = Some(key);
        }
        let Some(correction) = self.correction.as_ref() else {
            clear_transparent(out, size);
            return;
        };
        let amount = fade_amount_at(drive.t, &settings);
        let mask = drive
            .people
            .filter(|m| {
                settings.people_keep_colour
                    && m.width == size.0
                    && m.height == size.1
                    && m.is_consistent()
            })
            .map(|m| m.data.as_slice());
        render_fade_frame_into(out, correction, amount, mask, &settings);
        if drive.respect_clutter && !fields.clutter_keep.data.is_empty() {
            apply_clutter_keep(out, &fields.clutter_keep.data);
        }
    }
}

fn build_for_scan(
    scan: &ScanData,
    (w, h): (u32, u32),
    settings: &LightFadeSettings,
    blur_radius_px: usize,
) -> (CorrectionMap, bool) {
    if let Some(wall) = scan
        .gives_back
        .as_ref()
        .filter(|wall| wall.summary().is_usable())
    {
        return (
            build_correction_from_packed(wall, w, h, settings, blur_radius_px),
            true,
        );
    }
    (
        build_correction_from_photo(&scan.photo, w, h, settings, blur_radius_px),
        false,
    )
}

fn clear_transparent(out: &mut Rgba, (w, h): (u32, u32)) {
    let bytes = w as usize * h as usize * 4;
    if out.width != w || out.height != h || out.data.len() != bytes {
        out.width = w;
        out.height = h;
        out.data.resize(bytes, 0);
    }
    out.data.fill(0);
}

fn apply_clutter_keep(out: &mut Rgba, keep: &[f32]) {
    for (px, &k) in out.data.chunks_exact_mut(4).zip(keep.iter()) {
        let f = k.clamp(0.0, 1.0);
        if f >= 0.999 {
            continue;
        }
        for c in &mut px[..4] {
            *c = (f32::from(*c) * f).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render as render_room, State};
    use super::*;
    use lumap_core::project::{FadeTuning, RoomEffect, SourceKind};
    use lumap_vision::correspondence::ProjectorMap;
    use lumap_vision::room_fields::wall_return::PackedWallReturn;
    use lumap_vision::room_fields::{ColourPhotos, GivesBack};
    use lumap_vision::Gray;
    use std::sync::Arc;

    fn fade_kind(tuning: RoomTuning) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::FadeTheRoom,
            color: RoomEffect::FadeTheRoom.default_color(),
            speed: 1.0,
            text: String::new(),
            tuning,
        }
    }

    fn packed_for_scan(w: u32, h: u32) -> PackedWallReturn {
        let mut cam = vec![[f32::NAN; 2]; (w * h) as usize];
        for (i, c) in cam.iter_mut().enumerate() {
            let x = (i as u32) % w;
            let y = (i as u32) / w;
            *c = [x as f32 + 0.5, y as f32 + 0.5];
        }
        let map = ProjectorMap {
            proj_w: w,
            proj_h: h,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let solid = |r: u8, g: u8, b: u8| Rgba {
            width: w,
            height: h,
            data: [r, g, b, 255].repeat((w * h) as usize),
        };
        let photos = [
            solid(200, 10, 10),
            solid(10, 180, 10),
            solid(10, 10, 170),
            solid(210, 190, 180),
            solid(145, 130, 125),
            solid(8, 8, 8),
        ];
        let cp = ColourPhotos {
            red: &photos[0],
            green: &photos[1],
            blue: &photos[2],
            white: &photos[3],
            grey: &photos[4],
            black: &photos[5],
        };
        PackedWallReturn::pack(&GivesBack::measure(&cp, None, &map).unwrap())
    }

    #[test]
    fn without_a_scan_fade_the_room_outputs_nothing() {
        let mut state = State::default();
        let frame = render_room(
            &fade_kind(RoomTuning::default()),
            &Inputs::default(),
            &mut state,
            1.0 / 30.0,
            20.0,
            0,
        );
        assert!(frame.rgba.iter().all(|&b| b == 0));
    }

    #[test]
    fn uses_wall_return_when_present_and_falls_back_to_photo_otherwise() {
        let mut base = crate::scan::leaning_scan("left");
        base.gives_back = None;
        base.photo = Rgba {
            width: base.map.proj_w,
            height: base.map.proj_h,
            data: [220, 70, 70, 255].repeat((base.map.proj_w * base.map.proj_h) as usize),
        };
        let fb_status = describe_scan(&base);
        assert!(!fb_status.using_wall_return);
        assert_eq!(fb_status.fallback_msg, Some(RESCAN_FOR_COLOUR_MSG));

        let tuning = RoomTuning {
            camera_react: true,
            fade: FadeTuning {
                stage: FadeStage::BlackAndWhite,
                fade_seconds: 10.0,
                light_level: 0.45,
                people_keep_colour: true,
            },
            ..RoomTuning::default()
        };
        let k = fade_kind(tuning);

        let fb_inputs = Inputs {
            scan: Some(Arc::new(base)),
            ..Inputs::default()
        };
        let mut fb_state = State::default();
        let fb_frame = render_room(&k, &fb_inputs, &mut fb_state, 10.0, 0.0, 0);
        assert!(!fb_state.light.fade.as_ref().unwrap().using_wall_return);
        assert!(fb_frame.rgba.chunks_exact(4).any(|p| p[3] > 0));

        let mut measured = crate::scan::leaning_scan("left");
        measured.gives_back = Some(packed_for_scan(4, 4));
        measured.black = Gray::from_fn(measured.black.width, measured.black.height, |_, _| 30);
        let m_status = describe_scan(&measured);
        assert!(m_status.using_wall_return);
        assert!(m_status.fallback_msg.is_none());
        assert!(m_status.too_light);
        assert_eq!(m_status.too_light_msg, Some(ROOM_TOO_LIGHT_MSG));

        let m_inputs = Inputs {
            scan: Some(Arc::new(measured)),
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        let mut m_state = State::default();
        let _ = render_room(&k, &m_inputs, &mut m_state, 10.0, 0.0, 0);
        assert!(m_state.light.fade.as_ref().unwrap().using_wall_return);
    }

    #[test]
    fn fade_room_caches_correction_and_respects_people_mask() {
        let mut scan = crate::scan::leaning_scan("left");
        scan.gives_back = None;
        scan.photo = Rgba {
            width: scan.map.proj_w,
            height: scan.map.proj_h,
            data: [230, 60, 60, 255].repeat((scan.map.proj_w * scan.map.proj_h) as usize),
        };
        let inputs = Inputs {
            scan: Some(Arc::new(scan)),
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        let tuning = RoomTuning {
            camera_react: true,
            respect_clutter: false,
            fade: FadeTuning {
                stage: FadeStage::Blank,
                fade_seconds: 10.0,
                light_level: 0.45,
                people_keep_colour: true,
            },
            ..RoomTuning::default()
        };
        let k = fade_kind(tuning);
        let mut state = State::default();
        let frame = render_room(&k, &inputs, &mut state, 10.0, 0.0, 0);
        let (w, h) = (frame.width, frame.height);
        let centre = ((h / 2) * w + (w / 2)) as usize * 4;
        // Centre has simulated person shadow -> receives neutral light (R == G == B).
        assert_eq!(frame.rgba[centre], frame.rgba[centre + 1]);
        assert_eq!(frame.rgba[centre + 1], frame.rgba[centre + 2]);
        // Second call with identical settings keeps the same cached map key.
        let key_before = state.light.fade.as_ref().unwrap().key;
        let _ = render_room(&k, &inputs, &mut state, 1.0, 0.0, 0);
        assert_eq!(state.light.fade.as_ref().unwrap().key, key_before);
    }
}
