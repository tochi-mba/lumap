//! Interactive canvas overlay for the AI Companion: heat cells, drag-to-draw, move, and
//! resize dead zones, plus dragging the Companion's home/target anchor directly on the canvas.

use super::super::super::Editor;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use lumap_core::companion::{CellState, CompanionCommand, DeadZoneReason};

/// True when the AI Companion is configured to project onto `output_id` (or onto the default
/// first output when `companion.projector` is empty).
#[must_use]
pub fn companion_targets_output(editor: &Editor, output_id: &str) -> bool {
    let target = editor.project.companion.projector.trim();
    if target.is_empty() {
        editor
            .project
            .outputs
            .first()
            .is_some_and(|o| o.id == output_id)
    } else {
        target == output_id
    }
}

/// Draws the dead-zone heatmap, safe anchor spots, interactive dead-zone handles, and the
/// draggable AI Companion anchor on the canvas. Returns `true` when pointer input was consumed.
#[allow(clippy::too_many_lines)]
pub fn canvas_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: Rect,
    editor: &mut Editor,
    comp_ui: &mut super::super::super::canvas::CompanionUiState,
    output_id: &str,
) -> bool {
    if !editor.project.companion.enabled
        || !comp_ui.show_dead_zones
        || !companion_targets_output(editor, output_id)
        || matches!(
            editor.stage_state().companion_status,
            crate::editor::state::stage::CompanionStatus::SuppressedBy(_)
        )
    {
        return false;
    }
    let mut consumed = false;
    let painter = ui.painter_at(clip);
    draw_heatmap_and_spots(ui.ctx(), &painter, rect, editor);

    // Drag-to-draw a new dead zone rectangle on empty canvas space when draw mode is active.
    if comp_ui.draw_dead_zone && rect.width() > 4.0 && rect.height() > 4.0 {
        let draw_resp = ui.interact(rect, ui.make_persistent_id("comp-dz-draw"), Sense::drag());
        draw_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Draw AI dead zone on canvas")
        });
        if draw_resp.drag_started() {
            if let Some(pos) = draw_resp.interact_pointer_pos() {
                comp_ui.dead_zone_drag_start = Some(to_norm(pos, rect));
            }
        }
        if let (Some(start), Some(cur_pos)) = (
            comp_ui.dead_zone_drag_start,
            draw_resp.interact_pointer_pos(),
        ) {
            let cur = to_norm(cur_pos, rect);
            let x0 = start[0].min(cur[0]);
            let y0 = start[1].min(cur[1]);
            let x1 = start[0].max(cur[0]);
            let y1 = start[1].max(cur[1]);
            let preview = to_screen_rect([x0, y0, (x1 - x0).max(0.01), (y1 - y0).max(0.01)], rect);
            painter.rect_filled(preview, 3.0, crate::theme::LIVE.linear_multiply(0.18));
            painter.rect_stroke(
                preview,
                3.0,
                Stroke::new(2.0, crate::theme::LIVE),
                egui::StrokeKind::Inside,
            );
            consumed = true;
        }
        if draw_resp.drag_stopped() {
            if let (Some(start), Some(cur_pos)) = (
                comp_ui.dead_zone_drag_start.take(),
                ui.input(|i| i.pointer.interact_pos()),
            ) {
                let cur = to_norm(cur_pos, rect);
                let x = start[0].min(cur[0]).clamp(0.0, 0.96);
                let y = start[1].min(cur[1]).clamp(0.0, 0.96);
                let w = (start[0].max(cur[0]) - x).clamp(0.04, 1.0 - x);
                let h = (start[1].max(cur[1]) - y).clamp(0.04, 1.0 - y);
                let count = editor.project.companion.dead_zones.len() + 1;
                editor.apply_companion_command(CompanionCommand::AddDeadZone {
                    label: format!("Keep-out {count}"),
                    rect: [x, y, w, h],
                    reason: DeadZoneReason::UserBlocked,
                });
                comp_ui.draw_dead_zone = false;
            }
            consumed = true;
        }
    }

    // Move & corner-resize handles on user dead zones.
    let zones = editor.project.companion.dead_zones.clone();
    let mut updated_rect: Option<(String, [f32; 4])> = None;
    for z in &zones {
        let zr = to_screen_rect(z.rect, rect);
        let hit_zr = Rect::from_center_size(
            zr.center(),
            Vec2::new(zr.width().max(18.0), zr.height().max(18.0)),
        );
        let body_resp = ui.interact(
            hit_zr,
            ui.make_persistent_id(("comp-dz-move", &z.id)),
            Sense::drag(),
        );
        body_resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("Move dead zone {}", z.label),
            )
        });
        let hovered = body_resp.hovered() || body_resp.dragged();
        let stroke = Stroke::new(if hovered { 2.2 } else { 1.5 }, crate::theme::LIVE);
        if z.has_outline() {
            // A blocked surface keeps out its own outline: draw that, with a faint frame for the
            // handles that move and resize it.
            let pts: Vec<Pos2> = z
                .outline
                .iter()
                .map(|p| {
                    Pos2::new(
                        rect.min.x + p[0] * rect.width(),
                        rect.min.y + p[1] * rect.height(),
                    )
                })
                .collect();
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.rect_stroke(
                zr,
                3.0,
                Stroke::new(1.0, crate::theme::LIVE.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_stroke(zr, 3.0, stroke, egui::StrokeKind::Inside);
        }
        painter.text(
            zr.min + Vec2::new(4.0, 4.0),
            Align2::LEFT_TOP,
            &z.label,
            FontId::proportional(11.0),
            crate::theme::LIVE,
        );
        if body_resp.dragged() {
            let d = body_resp.drag_delta();
            let dx = d.x / rect.width().max(1.0);
            let dy = d.y / rect.height().max(1.0);
            let mut r = z.rect;
            r[0] = (r[0] + dx).clamp(0.0, (1.0 - r[2]).max(0.0));
            r[1] = (r[1] + dy).clamp(0.0, (1.0 - r[3]).max(0.0));
            updated_rect = Some((z.id.clone(), r));
            consumed = true;
        }
        let corners = [
            (0usize, zr.left_top(), "top-left"),
            (1usize, zr.right_top(), "top-right"),
            (2usize, zr.right_bottom(), "bottom-right"),
            (3usize, zr.left_bottom(), "bottom-left"),
        ];
        for (idx, pos, cname) in corners {
            let hr = Rect::from_center_size(pos, Vec2::splat(18.0));
            let hresp = ui.interact(
                hr,
                ui.make_persistent_id(("comp-dz-corner", &z.id, idx)),
                Sense::drag(),
            );
            hresp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("Resize dead zone {} ({cname})", z.label),
                )
            });
            painter.rect_filled(
                Rect::from_center_size(pos, Vec2::splat(7.0)),
                2.0,
                if hresp.hovered() || hresp.dragged() {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::LIVE
                },
            );
            if hresp.dragged() {
                if let Some(pointer) = hresp.interact_pointer_pos() {
                    let p = to_norm(pointer, rect);
                    updated_rect = Some((z.id.clone(), resize_zone(z.rect, idx, p)));
                }
                consumed = true;
            }
        }
    }
    if let Some((id, new_rect)) = updated_rect {
        editor.companion_settings_live(false, |c| {
            if let Some(z) = c.dead_zones.iter_mut().find(|z| z.id == id) {
                z.set_rect(new_rect);
            }
        });
    }
    if ui.input(|i| i.pointer.any_released()) {
        editor.commit();
    }

    // Draggable companion screen & anchor dot.
    let [cx, cy] = editor.companion.position;
    let [sw, sh] = editor.companion.screen_size;
    let screen = Rect::from_center_size(
        Pos2::new(
            rect.min.x + cx * rect.width(),
            rect.min.y + cy * rect.height(),
        ),
        Vec2::new(sw * rect.width(), sh * rect.height()),
    );
    painter.rect_stroke(
        screen,
        6.0,
        Stroke::new(2.0, crate::theme::SIGNAL),
        egui::StrokeKind::Outside,
    );
    painter.text(
        screen.left_top() + Vec2::new(4.0, -14.0),
        Align2::LEFT_TOP,
        format!("AI: {}", editor.project.companion.name),
        FontId::proportional(11.0),
        crate::theme::SIGNAL,
    );
    let anchor_rect = Rect::from_center_size(screen.center(), Vec2::splat(18.0));
    let anchor_resp = ui.interact(
        anchor_rect,
        ui.make_persistent_id("comp-anchor-drag"),
        Sense::drag(),
    );
    anchor_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, "Move AI Companion anchor")
    });
    let anchor_col = if anchor_resp.hovered() || anchor_resp.dragged() {
        crate::theme::TEXT
    } else {
        crate::theme::SIGNAL
    };
    painter.circle_filled(screen.center(), 4.5, anchor_col);
    painter.circle_stroke(screen.center(), 8.0, Stroke::new(1.5, crate::theme::SIGNAL));
    if anchor_resp.dragged() {
        if let Some(p) = anchor_resp.interact_pointer_pos() {
            let [nx, ny] = to_norm(p, rect);
            editor.companion_settings_live(false, |c| {
                c.home = [nx.clamp(0.05, 0.95), ny.clamp(0.05, 0.95)];
            });
            editor.apply_companion_command(CompanionCommand::Move {
                x: Some(nx),
                y: Some(ny),
                surface: None,
                size: None,
                instant: true,
            });
        }
        consumed = true;
    }
    if anchor_resp.drag_stopped() {
        editor.commit();
    }

    consumed
}

fn draw_heatmap_and_spots(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: Rect,
    editor: &Editor,
) {
    if let Some(map) = &editor.companion.safe_map {
        let tex_key = egui::Id::NULL.with("lumap-companion-heatmap-tex");
        let hash_key = egui::Id::NULL.with("lumap-companion-heatmap-hash");
        let mut hash = (map.width as u64) << 32 | (map.height as u64);
        for &c in &map.cells {
            hash = hash.rotate_left(5) ^ u64::from(c as u8).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
        let cached: Option<(u64, egui::TextureHandle)> = ctx.data(|d| {
            let prev_h: Option<u64> = d.get_temp(hash_key);
            let prev_t: Option<egui::TextureHandle> = d.get_temp(tex_key);
            prev_h.zip(prev_t)
        });
        let tex = match cached {
            Some((h, t)) if h == hash => t,
            prev => {
                let (w, h) = (map.width.max(1), map.height.max(1));
                let mut rgba = vec![0u8; w * h * 4];
                for (i, &state) in map.cells.iter().enumerate() {
                    let fill = match state {
                        CellState::AutoBlur => crate::theme::SIGNAL.linear_multiply(0.14),
                        CellState::AutoShadow => crate::theme::OVERLAY_SHADOW.linear_multiply(0.18),
                        CellState::AutoClutter => {
                            crate::theme::OVERLAY_CLUTTER.linear_multiply(0.18)
                        }
                        CellState::UserDeadZone => crate::theme::LIVE.linear_multiply(0.22),
                        CellState::Clear | CellState::Unmapped => continue,
                    };
                    let off = i * 4;
                    rgba[off..off + 4].copy_from_slice(&fill.to_array());
                }
                let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                let tex = match prev {
                    Some((_, mut existing)) => {
                        existing.set(image, egui::TextureOptions::NEAREST);
                        existing
                    }
                    None => ctx.load_texture(
                        "lumap-companion-heatmap",
                        image,
                        egui::TextureOptions::NEAREST,
                    ),
                };
                ctx.data_mut(|d| {
                    d.insert_temp(hash_key, hash);
                    d.insert_temp(tex_key, tex.clone());
                });
                tex
            }
        };
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    for (idx, spot) in editor.companion.safe_spots.iter().take(4).enumerate() {
        let p = Pos2::new(
            rect.min.x + spot.x * rect.width(),
            rect.min.y + spot.y * rect.height(),
        );
        painter.circle_stroke(p, 6.0, Stroke::new(1.5, crate::theme::SIGNAL));
        if idx == 0 {
            painter.text(
                p + Vec2::new(8.0, -6.0),
                Align2::LEFT_CENTER,
                "Best AI spot",
                FontId::proportional(10.0),
                crate::theme::SIGNAL,
            );
        }
    }
}

fn to_norm(pos: Pos2, rect: Rect) -> [f32; 2] {
    [
        ((pos.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0),
        ((pos.y - rect.min.y) / rect.height().max(1.0)).clamp(0.0, 1.0),
    ]
}

fn to_screen_rect(r: [f32; 4], rect: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            rect.min.x + r[0] * rect.width(),
            rect.min.y + r[1] * rect.height(),
        ),
        Vec2::new(r[2] * rect.width(), r[3] * rect.height()),
    )
}

fn resize_zone(r: [f32; 4], corner: usize, p: [f32; 2]) -> [f32; 4] {
    const MIN_SZ: f32 = 0.04;
    let mut x0 = r[0];
    let mut y0 = r[1];
    let mut x1 = r[0] + r[2];
    let mut y1 = r[1] + r[3];
    match corner {
        0 => {
            x0 = p[0].min(x1 - MIN_SZ).clamp(0.0, 1.0);
            y0 = p[1].min(y1 - MIN_SZ).clamp(0.0, 1.0);
        }
        1 => {
            x1 = p[0].max(x0 + MIN_SZ).clamp(0.0, 1.0);
            y0 = p[1].min(y1 - MIN_SZ).clamp(0.0, 1.0);
        }
        2 => {
            x1 = p[0].max(x0 + MIN_SZ).clamp(0.0, 1.0);
            y1 = p[1].max(y0 + MIN_SZ).clamp(0.0, 1.0);
        }
        _ => {
            x0 = p[0].min(x1 - MIN_SZ).clamp(0.0, 1.0);
            y1 = p[1].max(y0 + MIN_SZ).clamp(0.0, 1.0);
        }
    }
    [x0, y0, (x1 - x0).max(MIN_SZ), (y1 - y0).max(MIN_SZ)]
}
