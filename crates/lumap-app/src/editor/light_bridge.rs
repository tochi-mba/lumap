//! Projector and Map canvas painter for Ambient Light Bridge: renders the synchronised orb,
//! comet trail, and arrival/launch halo ring in projector space around the controller's location.

use super::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::game::{
    eval_light_bridge, AmbientLampMode, ControllerLocation, LampMode, LampTarget, LightBridgeState,
};
use lumap_core::warp::WarpKind;

/// Resolved projector-space placement for a single optically located controller.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPad {
    /// Normalised `[x, y]` inside the projector frame (or clamped onto its nearest beam edge).
    pub pos: [f32; 2],
    /// True when sitting outside the calibrated projector beam (edge portal jump).
    pub edge: bool,
    /// Sony HID device slot index (`0..=3`), if known.
    pub hid_index: Option<u8>,
    /// Display tag (`"Pad 1"`, `"Pad 2"`, or `"DS4"`).
    pub label: String,
}

#[allow(clippy::cast_possible_truncation)]
fn resolve_one_location(
    editor: &Editor,
    loc: &ControllerLocation,
    output_id: &str,
) -> Option<ResolvedPad> {
    let label = loc.display_label().to_string();
    if loc.projector.as_deref() == Some(output_id) {
        if let Some([px, py]) = loc.projector_pos {
            let edge =
                loc.surface_id.is_none() && (px <= 0.02 || px >= 0.98 || py <= 0.02 || py >= 0.98);
            return Some(ResolvedPad {
                pos: [px as f32, py as f32],
                edge,
                hid_index: loc.hid_index,
                label,
            });
        }
    }
    if loc.projector.is_none() {
        let scans = editor.scans.ready();
        if !scans.is_empty() {
            let best = scans
                .iter()
                .filter_map(|scan| {
                    super::scan::beacon::project_camera_to_scan(scan, loc.camera_pos)
                        .map(|(pn, dist_px)| (scan.projector.as_str(), pn, dist_px))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            return best.and_then(|(proj_id, pn, dist_px)| {
                (proj_id == output_id).then_some(ResolvedPad {
                    pos: [pn[0] as f32, pn[1] as f32],
                    edge: dist_px > super::scan::beacon::IN_BEAM_MAX_DIST_PX,
                    hid_index: loc.hid_index,
                    label,
                })
            });
        }
        let first_enabled = editor.project.outputs.iter().find(|o| o.enabled);
        if first_enabled.is_some_and(|o| o.id == output_id) {
            return Some(ResolvedPad {
                pos: [loc.stage_pos[0] as f32, loc.stage_pos[1] as f32],
                edge: true,
                hid_index: loc.hid_index,
                label,
            });
        }
    }
    None
}

/// Resolves every optically located controller that belongs to `output_id`.
#[must_use]
pub fn resolve_all_pads(editor: &Editor, output_id: &str) -> Vec<ResolvedPad> {
    editor
        .project
        .game
        .located_controllers()
        .into_iter()
        .filter_map(|loc| resolve_one_location(editor, loc, output_id))
        .collect()
}

/// Resolves the active Light Bridge controller's normalised `[x, y]` inside `output_id` and
/// whether it is an off-beam edge portal (`dist_px > IN_BEAM_MAX_DIST_PX` or camera-only fallback).
#[must_use]
pub fn resolve_pad_pos(editor: &Editor, output_id: &str) -> Option<([f32; 2], bool)> {
    let pads = resolve_all_pads(editor, output_id);
    if pads.is_empty() {
        return None;
    }
    let chosen = match editor.project.game.lightbar.target {
        LampTarget::Pad(slot) => pads
            .iter()
            .find(|p| p.hid_index == Some(slot))
            .or_else(|| pads.first()),
        LampTarget::Auto | LampTarget::All => pads.first(),
    };
    chosen.map(|p| (p.pos, p.edge))
}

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
    let (pad, _) = resolve_pad_pos(editor, output_id)?;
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

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::game::ControllerLocation;
    use lumap_core::project::demo_project;

    #[test]
    fn resolve_pad_pos_and_active_for_output_accept_camera_only_location() {
        let mut proj = demo_project();
        let output_id = proj.outputs.iter().find(|o| o.enabled).unwrap().id.clone();
        proj.game.lightbar.lamp_mode = LampMode::Ambient;
        proj.game.lightbar.ambient_lamp = AmbientLampMode::LightBridge;
        proj.game.controller_location = Some(ControllerLocation {
            camera_pos: [0.59, 0.15],
            projector: None,
            projector_pos: None,
            stage_pos: [0.59, 0.15],
            surface_id: None,
            confidence: 0.705,
            hid_index: None,
            label: String::new(),
        });

        let editor = Editor::new(proj, None);
        let (pad, edge) = resolve_pad_pos(&editor, &output_id).unwrap();
        assert!(edge);
        assert!((pad[0] - 0.59).abs() < 1e-4);
        assert!((pad[1] - 0.15).abs() < 1e-4);
        assert!(active_for_output(&editor, &output_id).is_some());
    }
}
