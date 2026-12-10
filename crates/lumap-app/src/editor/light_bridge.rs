//! Projector and Map canvas painter for Ambient Light Bridge: renders the synchronised orb,
//! comet trail, and arrival/launch halo ring in projector space around the controller's location.

use super::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::game::{eval_light_bridge, AmbientLampMode, LampMode, LightBridgeState};
use lumap_core::warp::WarpKind;

/// Evaluates Ambient Light Bridge for `output_id` if active and the controller sits in its beam.
#[must_use]
pub fn active_for_output(editor: &Editor, output_id: &str) -> Option<(LightBridgeState, f32)> {
    let cfg = &editor.project.game.lightbar;
    if editor.project.blackout
        || editor.scan_pattern.is_some()
        || cfg.ambient_lamp != AmbientLampMode::LightBridge
        || cfg.lamp_mode == LampMode::Off
    {
        return None;
    }
    let loc = editor.project.game.controller_location.as_ref()?;
    if loc.projector.as_deref() != Some(output_id) {
        return None;
    }
    let [px, py] = loc.projector_pos?;
    let pad = [px as f32, py as f32];
    let mix = if cfg.lamp_mode == LampMode::Ambient {
        1.0
    } else {
        editor.ambient_mix() as f32
    };
    if mix <= 0.01 {
        return None;
    }

    let anchors: Vec<[f32; 2]> = editor
        .project
        .surfaces_for_output(output_id)
        .into_iter()
        .filter(|s| s.visible)
        .filter_map(|s| {
            let center = surface_center(&s.warp);
            let dist = (center[0] - pad[0]).hypot(center[1] - pad[1]);
            (dist >= 0.12).then_some(center)
        })
        .collect();

    let state = eval_light_bridge(editor.sources.time(), pad, &anchors);
    Some((state, mix))
}

fn surface_center(warp: &WarpKind) -> [f32; 2] {
    match warp {
        WarpKind::Quad(q) => {
            let sum = q.corners.iter().fold([0.0f32; 2], |acc, c| {
                [acc[0] + c.x as f32, acc[1] + c.y as f32]
            });
            [sum[0] * 0.25, sum[1] * 0.25]
        }
        WarpKind::Bezier(b) => {
            let c = b.evaluate(0.5, 0.5);
            [c.x as f32, c.y as f32]
        }
    }
}

/// Paints the Light Bridge orb, comet tail, and halo rings into `rect`.
pub fn paint(painter: &egui::Painter, rect: Rect, state: &LightBridgeState, mix: f32) {
    let mix = mix.clamp(0.0, 1.0);
    if mix <= 0.01 {
        return;
    }
    let min_dim = rect.width().min(rect.height()).max(16.0);
    let to_screen = |p: [f32; 2]| {
        Pos2::new(
            rect.min.x + p[0].clamp(0.0, 1.0) * rect.width(),
            rect.min.y + p[1].clamp(0.0, 1.0) * rect.height(),
        )
    };
    let [r, g, b] = state.orb_rgb;

    // Arrival, dwell aura, and launch shockwave ring around the physical controller.
    let ring_a = state.ring_alpha * mix;
    if ring_a > 0.01 {
        let centre = to_screen(state.ring_pos);
        let radius = (min_dim * 0.095) * state.ring_radius.max(0.05);
        painter.circle_stroke(
            centre,
            radius * 1.18,
            Stroke::new((min_dim * 0.012).max(2.0), rgba([r, g, b], ring_a * 0.28)),
        );
        painter.circle_stroke(
            centre,
            radius,
            Stroke::new((min_dim * 0.005).max(1.5), rgba([r, g, b], ring_a * 0.85)),
        );
    }

    // Comet trail beads.
    for &(pt, alpha) in &state.trail {
        let a = alpha * mix;
        if a <= 0.01 {
            continue;
        }
        let pos = to_screen(pt);
        let rad = (min_dim * 0.022) * (0.4 + 0.6 * (alpha / 0.62).clamp(0.0, 1.0));
        painter.circle_filled(pos, rad * 1.45, rgba([r, g, b], a * 0.25));
        painter.circle_filled(pos, rad * 0.72, rgba([r, g, b], a * 0.75));
    }

    // Travelling orb of light.
    let orb_a = state.orb_alpha * mix;
    if let (Some(pt), true) = (state.orb_pos, orb_a > 0.01) {
        let pos = to_screen(pt);
        let rad = (min_dim * 0.026) * state.orb_radius.max(0.08);
        painter.circle_filled(pos, rad * 2.5, rgba([r, g, b], orb_a * 0.14));
        painter.circle_filled(pos, rad * 1.45, rgba([r, g, b], orb_a * 0.34));
        painter.circle_filled(pos, rad, rgba([r, g, b], orb_a * 0.88));
        painter.circle_filled(pos, rad * 0.42, rgba([255, 250, 240], orb_a * 0.95));
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rgba(rgb: [u8; 3], alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a)
}
