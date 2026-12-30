//! Clean wall-colour extraction and ambient room-light adaptation helpers.

use lumap_core::geom::Vec2;
use lumap_core::style_pack::{PackStyle, RoomColour};
use lumap_session::scan::ScanData;
use lumap_session::state::stage::WallOwner;
use lumap_session::Editor;
use lumap_sources::room_light::{LightAdaptation, LightSource, RoomLightReading};
use lumap_sources::Frame;

/// Updates `editor.room_light` and pushes `room_light` / `style_pack` to `editor.sources` only
/// when the ambient scene is actually showing.
pub(super) fn apply_ambient_room_light(
    editor: &mut Editor,
    dark_frame: Option<std::sync::Arc<Frame>>,
    room_colour_cache: &mut Option<(usize, RoomColour)>,
) {
    if let Some(f) = dark_frame {
        editor.room_light = Some(RoomLightReading::from_black_frame(&f));
    }
    if editor.room_light.is_none() {
        if let Some(scan) = editor.scans.ready().into_iter().next() {
            let (mut sum, mut n) = (0u64, 0u64);
            let step = (scan.black.data.len() / 256).max(1);
            for &v in scan.black.data.iter().step_by(step) {
                sum += u64::from(v);
                n += 1;
            }
            if n > 0 {
                #[allow(clippy::cast_precision_loss)]
                let luma = ((sum as f32 / n as f32) / 255.0).clamp(0.0, 1.0);
                editor.room_light = Some(RoomLightReading {
                    luma,
                    source: LightSource::CameraBlack,
                });
            }
        }
    }
    let ambient_showing = editor.project.ambient.enabled
        && !editor.project.ambient.pieces.is_empty()
        && (editor.ambient.showing()
            || editor.ambient.asked_for()
            || editor.stage_state().owner == WallOwner::Ambient);
    if !ambient_showing {
        editor.sources.set_room_light(None);
        editor
            .sources
            .set_style_pack(None, std::collections::HashMap::new());
        return;
    }
    let night_active = editor.night_status().active;
    let adapt = editor
        .project
        .ambient
        .adapt_to_room_light
        .then_some(editor.room_light)
        .flatten()
        .map(|r| {
            let mut a = LightAdaptation::for_luma(r.luma);
            if night_active {
                a.peak = 1.0;
                a.warmth = 0.0;
            }
            a
        });
    editor.sources.set_room_light(adapt);

    let room_colour = editor.scans.ready().into_iter().next().and_then(|s| {
        let ptr = std::sync::Arc::as_ptr(&s) as usize;
        if let Some((_, colour)) = (*room_colour_cache).filter(|(c, _)| *c == ptr) {
            return Some(colour);
        }
        let computed = clean_wall_room_colour(&s)?;
        *room_colour_cache = Some((ptr, computed));
        Some(computed)
    });
    let scene_pack = editor
        .project
        .ambient
        .style_pack
        .map(|sp| PackStyle::resolve(sp, room_colour));
    let overrides = editor
        .project
        .ambient
        .pieces
        .iter()
        .filter_map(|p| {
            p.style_pack
                .map(|ov| (p.source.clone(), PackStyle::resolve(ov, room_colour)))
        })
        .collect();
    editor.sources.set_style_pack(scene_pack, overrides);
}

/// Samples clean reached wall pixels from `scan.photo`, skipping `unreached` shadows and
/// `keep_dark` clutter features. Falls back to the whole photo when no clean pixels qualify.
pub(super) fn clean_wall_room_colour(scan: &ScanData) -> Option<RoomColour> {
    let pw = scan.photo.width;
    let ph = scan.photo.height;
    let total = (pw as usize).saturating_mul(ph as usize);
    if pw == 0 || ph == 0 || scan.photo.data.len() < total * 4 {
        return None;
    }
    let mask = &scan.unreached.mask;
    let has_mask = mask.width > 0 && mask.height > 0 && mask.is_consistent();
    let has_map = scan.map.proj_w > 0 && scan.map.proj_h > 0;
    let map_sx = if has_map {
        f64::from(scan.map.proj_w) / f64::from(pw)
    } else {
        1.0
    };
    let map_sy = if has_map {
        f64::from(scan.map.proj_h) / f64::from(ph)
    } else {
        1.0
    };
    let step = (total / 512).max(1);
    let (mut sr, mut sg, mut sb, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0usize);
    for idx in (0..total).step_by(step) {
        let base = idx * 4;
        if scan.photo.data[base + 3] < 8 {
            continue;
        }
        let px = (idx % pw as usize) as u32;
        let py = (idx / pw as usize) as u32;
        if has_map {
            let mx = ((f64::from(px) + 0.5) * map_sx) as u32;
            let my = ((f64::from(py) + 0.5) * map_sy) as u32;
            let Some(cam) = scan
                .map
                .get(mx.min(scan.map.proj_w - 1), my.min(scan.map.proj_h - 1))
            else {
                continue;
            };
            if has_mask {
                let cx = cam.x.round() as i64;
                let cy = cam.y.round() as i64;
                if cx < 0 || cy < 0 || cx >= i64::from(mask.width) || cy >= i64::from(mask.height) {
                    continue;
                }
                if mask.get(cx as u32, cy as u32) > 0 {
                    continue;
                }
            }
        }
        let norm = Vec2::new(
            (f64::from(px) + 0.5) / f64::from(pw),
            (f64::from(py) + 0.5) / f64::from(ph),
        );
        if scan.features.iter().any(|f| f.keep_dark && f.covers(norm)) {
            continue;
        }
        sr += f64::from(scan.photo.data[base]) / 255.0;
        sg += f64::from(scan.photo.data[base + 1]) / 255.0;
        sb += f64::from(scan.photo.data[base + 2]) / 255.0;
        n += 1;
    }
    if n == 0 {
        return RoomColour::from_rgba_slice(&scan.photo.data);
    }
    Some(RoomColour::from_rgb([
        (sr / n as f64) as f32,
        (sg / n as f64) as f32,
        (sb / n as f64) as f32,
    ]))
}
