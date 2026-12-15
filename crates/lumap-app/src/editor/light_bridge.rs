//! Projector and Map canvas painter for Ambient Light Bridge: renders the synchronised orb,
//! comet trail, and arrival/launch halo ring in projector space around the controller's location.

use super::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::game::{
    bridge_anchors, eval_light_bridge, AmbientLampMode, LampMode, LightBridgeState,
};
use lumap_core::warp::WarpKind;

/// Evaluates Ambient Light Bridge for `output_id` if active: one light for each lamp located in
/// its beam, all in step, so every lamp brightens as its light arrives.
#[must_use]
pub fn active_for_output(editor: &Editor, output_id: &str) -> Vec<(LightBridgeState, f32)> {
    let cfg = &editor.project.game.lightbar;
    if editor.project.blackout
        || editor.scan_pattern.is_some()
        || cfg.ambient_lamp != AmbientLampMode::LightBridge
        || matches!(cfg.lamp_mode, LampMode::Off | LampMode::Manual)
    {
        return Vec::new();
    }
    // Only a lamp located inside this projector's light runs the bridge: the readiness banner
    // on the Controller Lamp card says what is missing otherwise.
    let lamps: Vec<[f32; 2]> = editor
        .room_lamps()
        .iter()
        .filter_map(|l| l.place.as_ref())
        .filter(|at| at.projector.as_deref() == Some(output_id))
        .filter_map(|at| at.projector_pos)
        .map(|[x, y]| [x as f32, y as f32])
        .collect();
    if lamps.is_empty() {
        return Vec::new();
    }
    let mix = if cfg.lamp_mode == LampMode::Ambient {
        1.0
    } else {
        editor.ambient_mix() as f32
    };
    if mix <= 0.01 {
        return Vec::new();
    }
    let pieces = piece_centres(editor, output_id);
    let surfaces: Vec<[f32; 2]> = editor
        .project
        .surfaces_for_output(output_id)
        .into_iter()
        .filter(|s| s.visible)
        .map(|s| surface_center(&s.warp))
        .collect();
    let time = editor.sources.time();
    lamps
        .into_iter()
        .map(|lamp| {
            let anchors = bridge_anchors(lamp, &pieces, &surfaces);
            (eval_light_bridge(time, lamp, &anchors), mix)
        })
        .collect()
}

/// The centres of the surfaces on `output_id` that an ambient piece shows on right now
/// (visible, not faded out, inside its hours), so the light travels between the pieces.
fn piece_centres(editor: &Editor, output_id: &str) -> Vec<[f32; 2]> {
    let ambient = &editor.project.ambient;
    let parts = ambient.effective_day_parts(editor.today_sun());
    let hour = Some(editor.local_hour());
    ambient
        .pieces
        .iter()
        .filter(|p| p.visible && p.opacity > 0.01 && p.shows_at_with_sun(hour, Some(&parts)))
        .filter_map(|p| editor.project.surface(&p.surface))
        .filter(|s| s.output == output_id)
        .map(|s| surface_center(&s.warp))
        .collect()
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
