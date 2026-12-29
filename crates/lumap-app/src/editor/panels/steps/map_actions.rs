//! Pin inputs, surface context menus, canvas floating action bar, and Map step tests.

use super::super::super::canvas::{CanvasState, CanvasView};
use super::super::super::handles::{handles, Mapping};
use super::super::super::{AlignOp, Editor, Selection};
use eframe::egui::{self, Stroke};
use lumap_core::lock_guard::LOCKED_HOVER_HINT;
use lumap_core::project::Surface;
use lumap_core::warp::WarpKind;

/// What the Pins section is titled when the surface has none.
pub const NO_PINS: &str = "No pins yet";

/// What a pin is and how to make one, said while the surface has none.
pub const NO_PINS_HINT: &str = "A pin is a named spot on this surface, such as a keyhole or a \
     nose. It stays on that spot when the surface moves, so content can be aimed at it by \
     name. To add one, scan this projector, open Tools above the canvas, choose Pin a point, \
     and click the spot on the wall photo.";

/// What "Pin a point" does, said on the tool that makes one. The same story as
/// [`NO_PINS_HINT`]: a pin is a named spot that stays with its surface, nothing more.
pub const PIN_HINT: &str = "Mark a spot of the real wall (a light switch, a frame corner) on the selected surface and give it a name. The pin stays on that spot when the surface moves, so content can be aimed at it by name.";

/// The surface's named pins: rename or remove each. With none, what a pin is for and where
/// to make one, so the section is never just missing.
pub(super) fn pins_section(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let names: Vec<String> = editor
        .project
        .surface(id)
        .map(|s| s.pins.iter().map(|p| p.name.clone()).collect())
        .unwrap_or_default();
    crate::theme::section_header(ui, "Pins");
    if names.is_empty() {
        crate::theme::empty_state(ui, NO_PINS, NO_PINS_HINT);
        return;
    }
    for name in names {
        ui.horizontal(|ui| {
            let key = ui.scope_id().with(("pin", id, &name));
            let mut text = ui
                .data_mut(|d| d.get_temp::<String>(key))
                .unwrap_or_else(|| name.clone());
            let label = ui.label("Pin");
            let r = ui
                .add(egui::TextEdit::singleline(&mut text).desired_width(120.0))
                .labelled_by(label.id);
            if r.lost_focus() && text != name {
                if let Err(e) = crate::editor::square::pins::rename(editor, id, &name, &text) {
                    editor.problem(e);
                }
                ui.data_mut(|d| d.remove::<String>(key));
            } else if r.changed() {
                ui.data_mut(|d| d.insert_temp(key, text));
            }
            super::mask_pin_menu::pin_menu(&r, editor, id, &name);
            ui.push_id(("pin-rm", id, &name), |ui| {
                let rm_btn = ui.button("Remove");
                let rm_label = format!("Remove {name}");
                rm_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, rm_label.clone())
                });
                if rm_btn.clicked() {
                    crate::editor::square::pins::unpin(editor, id, &name);
                }
            });
        });
    }
}

/// One picture across surfaces: the selected ones, or the whole room.
fn picture_menu(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, scanned: bool, locked: bool) {
    use crate::editor::square::picture::{lay, own, Frame};
    let mut group = editor.selected_surfaces();
    if !group.iter().any(|s| s == sid) {
        group.push(sid.to_string());
    }
    let shared = editor
        .project
        .surface(sid)
        .is_some_and(|s| s.source_quad.is_some());
    if scanned {
        let source = editor.project.surface(sid).map(|s| s.source.clone());
        if group.len() > 1
            && ui
                .add_enabled(
                    !locked,
                    egui::Button::new(format!("Share one picture ({} surfaces)", group.len())),
                )
                .on_hover_text(
                    "This surface's content, laid across all of them as the camera sees them",
                )
                .on_disabled_hover_text(LOCKED_HOVER_HINT)
                .clicked()
        {
            if let Err(e) = lay(editor, &group, Frame::Together, source.as_deref()) {
                editor.problem(e);
            }
            ui.close();
        }
        if ui
            .add_enabled(!locked, egui::Button::new("Across the room"))
            .on_hover_text(
                "This surface's content laid over the camera's whole view, every surface showing the part where it stands",
            )
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked()
        {
            if let Err(e) = lay(editor, &[], Frame::Room, source.as_deref()) {
                editor.problem(e);
            }
            ui.close();
        }
    }
    if shared
        && ui
            .add_enabled(!locked, egui::Button::new("A picture of its own"))
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked()
    {
        own(editor, &[sid.to_string()]);
        ui.close();
    }
    if scanned || shared {
        ui.separator();
    }
}

/// Camera-assisted squaring items for a quad surface on a scanned projector.
fn square_menu_items(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, locked: bool) {
    for (label, checker, mode, hint) in [
        (
            "Square to the object",
            false,
            crate::editor::square::SquareMode::OnWall,
            "Move the corners so the picture is a rectangle on the wall itself from its edges",
        ),
        (
            "Square, with a checkerboard",
            true,
            crate::editor::square::SquareMode::OnWall,
            "Move the corners so the picture is a rectangle on the wall and show a checkerboard",
        ),
        (
            "Square as I see it",
            false,
            crate::editor::square::SquareMode::AsSeen,
            "Move the corners so the picture is a rectangle in the camera's view, which can look right from the sofa",
        ),
    ] {
        if ui
            .add_enabled(!locked, egui::Button::new(label))
            .on_hover_text(hint)
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked()
        {
            if let Err(e) =
                crate::editor::square::square_surface_with_mode(editor, sid, checker, mode)
            {
                editor.problem(e);
            }
            ui.close();
        }
    }
    ui.separator();
}

/// Right-click on a layer, or on the surface on the canvas.
pub(crate) fn surface_context_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    sid: &str,
    locked: bool,
) {
    let quad = editor
        .project
        .surface(sid)
        .is_some_and(|s| matches!(s.warp, WarpKind::Quad(_)));
    let scanned = editor
        .project
        .surface(sid)
        .is_some_and(|s| editor.scans.get(&s.output).is_some());
    if quad && scanned {
        square_menu_items(ui, editor, sid, locked);
    }
    picture_menu(ui, editor, sid, scanned, locked);
    if ui.button("Duplicate  (Ctrl+D)").clicked() {
        editor.duplicate_surface(sid);
        ui.close();
    }
    if ui
        .button(if locked { "Unlock  (L)" } else { "Lock  (L)" })
        .clicked()
    {
        editor.set_locked(sid, !locked);
        ui.close();
    }
    if ui.button("Bring to front").clicked() {
        editor.send_surface(sid, true);
        ui.close();
    }
    if ui.button("Send to back").clicked() {
        editor.send_surface(sid, false);
        ui.close();
    }
    surface_group_menu_items(ui, editor, sid);
    child_hide_behavior_menu(ui, editor, sid, locked);
    if ui
        .add_enabled(!locked, egui::Button::new("Fill the whole picture"))
        .on_disabled_hover_text(LOCKED_HOVER_HINT)
        .clicked()
    {
        editor.set_warp(sid, WarpKind::default());
        editor.commit();
        ui.close();
    }
    if ui
        .add_enabled(
            !locked,
            egui::Button::new(
                egui::RichText::new("Delete this surface").color(crate::theme::DANGER_FG),
            ),
        )
        .on_disabled_hover_text(LOCKED_HOVER_HINT)
        .clicked()
    {
        editor.selection = Selection::Surface {
            id: sid.to_string(),
            mask: None,
        };
        editor.extra_selected.clear();
        editor.delete_selection();
        ui.close();
    }
}

fn surface_group_menu_items(ui: &mut egui::Ui, editor: &mut Editor, sid: &str) {
    let Some(output) = editor.project.surface(sid).map(|s| s.output.clone()) else {
        return;
    };
    let current_group = editor.project.group_of_surface(sid).map(|g| g.id.clone());
    let output_groups: Vec<(String, String)> = editor
        .project
        .groups
        .iter()
        .filter(|g| g.output == output)
        .map(|g| (g.id.clone(), g.name.clone()))
        .collect();
    if ui.button("New group from selection").clicked() {
        let mut members: Vec<String> = editor
            .selected_surfaces()
            .into_iter()
            .filter(|id| {
                editor
                    .project
                    .surface(id)
                    .is_some_and(|s| s.output == output)
            })
            .collect();
        if !members.iter().any(|m| m == sid) {
            members.push(sid.to_string());
        }
        let n = output_groups.len() + 1;
        editor.create_group(&output, &format!("Group {n}"), &members);
        ui.close();
    }
    if let Some(gid) = current_group.as_deref() {
        if ui.button("Remove from group").clicked() {
            editor.set_surface_group(sid, None);
            ui.close();
        }
        let others: Vec<_> = output_groups.iter().filter(|(id, _)| id != gid).collect();
        if !others.is_empty() {
            ui.menu_button("Move to group", |ui| {
                for (id, name) in others {
                    if ui.button(name).clicked() {
                        editor.set_surface_group(sid, Some(id));
                        ui.close();
                    }
                }
            });
        }
    } else if !output_groups.is_empty() {
        ui.menu_button("Add to group", |ui| {
            for (id, name) in &output_groups {
                if ui.button(name).clicked() {
                    editor.set_surface_group(sid, Some(id));
                    ui.close();
                }
            }
        });
    }
    ui.separator();
}

/// For a surface cut out of a parent wall, lets the person pick whether hiding it lets the wall
/// fill back in or keeps that spot dark.
fn child_hide_behavior_menu(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, locked: bool) {
    use lumap_core::project::CutWhenHidden;
    let as_child = editor
        .project
        .all_cut_by()
        .into_iter()
        .find_map(|(parent_id, entries)| {
            entries
                .into_iter()
                .find(|e| e.child == sid)
                .map(|e| (parent_id, e))
        });
    let Some((parent_id, entry)) = as_child else {
        return;
    };
    let parent_locked = editor
        .project
        .surface(&parent_id)
        .is_some_and(|s| s.locked);
    let can_edit = !editor.show_mode && !locked && !parent_locked;
    let blocked_msg = if editor.show_mode {
        "Stop the live show to edit cuts."
    } else {
        LOCKED_HOVER_HINT
    };
    ui.menu_button("When this is hidden", |ui| {
        for (choice, label, hint) in [
            (
                CutWhenHidden::FillWall,
                "the wall fills in",
                "Remove the cut while this is hidden so the wall lights behind it",
            ),
            (
                CutWhenHidden::StayDark,
                "it stays dark",
                "Keep the cut dark even while this is hidden",
            ),
        ] {
            let btn = ui
                .add_enabled(
                    can_edit,
                    egui::Button::selectable(entry.when_hidden == choice, label),
                )
                .on_hover_text(hint)
                .on_disabled_hover_text(blocked_msg);
            if btn.clicked() && entry.when_hidden != choice {
                lumap_session::scan::map_room::set_cut_when_hidden(editor, sid, choice);
                ui.close();
            }
        }
    });
    ui.separator();
}

/// The small action bar beside the selected surface on the canvas.
pub fn action_bar(ctx: &egui::Context, editor: &mut Editor, canvas: &CanvasState) {
    let Selection::Surface { id, .. } = editor.selection.clone() else {
        return;
    };
    if canvas.view != CanvasView::Projector {
        return;
    }
    let Some(rect) = canvas.last_rect else {
        return;
    };
    let Some(surface) = editor.project.surface(&id).cloned() else {
        return;
    };
    if canvas.output.as_deref() != Some(surface.output.as_str()) {
        return;
    }
    let map = Mapping { rect };
    let points: Vec<egui::Pos2> = handles(&surface.warp, None)
        .into_iter()
        .map(|(_, p)| map.to_screen(p))
        .collect();
    let bbox = egui::Rect::from_points(&points);
    let vp = ctx.content_rect();
    let above = bbox.top() - 40.0 > rect.top().min(bbox.top());
    let raw_anchor = if above {
        egui::pos2(bbox.left(), bbox.top() - 40.0)
    } else {
        egui::pos2(bbox.left(), bbox.bottom() + 8.0)
    };
    let anchor = egui::pos2(
        raw_anchor
            .x
            .clamp(vp.left() + 8.0, (vp.right() - 280.0).max(vp.left() + 8.0)),
        raw_anchor
            .y
            .clamp(vp.top() + 8.0, (vp.bottom() - 44.0).max(vp.top() + 8.0)),
    );
    egui::Area::new(egui::Id::unique("lumap-surface-actions"))
        .fixed_pos(anchor)
        .constrain_to(vp.shrink(8.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(crate::theme::RAISED)
                .stroke(Stroke::new(1.0, crate::theme::LINE))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| actions(ui, editor, &id, &surface));
                });
        });
}

/// A curved surface as four corners again, or four corners bent into a `cols` x `rows` curve.
#[must_use]
pub fn curve_toggled(warp: &WarpKind, cols: u32, rows: u32) -> Option<WarpKind> {
    match warp {
        WarpKind::Bezier(b) => Some(WarpKind::Quad(b.outer_quad())),
        WarpKind::Quad(_) => warp
            .to_bezier(cols.max(1), rows.max(1))
            .map(WarpKind::Bezier)
            .ok(),
    }
}

/// The accessible name of the action bar's "More" menu.
pub const MORE_MENU: &str = "More surface actions";

/// What a button of the action bar's "More" menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoreAction {
    /// Flip, rotate or fit the surface.
    Align(AlignOp),
    /// Bring it in front of every other surface (`true`) or send it behind them (`false`).
    Send(bool),
}

/// The "More" menu, in order: each button's label, what it says on hover, and what it does.
/// These are the things done now and then; what is done all the time stays on the bar.
pub const MORE: [(&str, &str, MoreAction); 5] = [
    (
        "Flip",
        "Mirror left and right",
        MoreAction::Align(AlignOp::FlipHorizontal),
    ),
    (
        "Rotate",
        "A quarter turn",
        MoreAction::Align(AlignOp::RotateQuarter),
    ),
    (
        "Fill the whole picture",
        "Its corners go to the corners of the projector",
        MoreAction::Align(AlignOp::FitOutput),
    ),
    (
        "Front",
        "Bring in front of every other surface",
        MoreAction::Send(true),
    ),
    (
        "Back",
        "Send behind every other surface",
        MoreAction::Send(false),
    ),
];

/// Whether a button in the action bar's "More" menu is enabled for a surface's lock state.
#[must_use]
pub(crate) const fn more_action_enabled(locked: bool, action: MoreAction) -> bool {
    !locked || matches!(action, MoreAction::Send(_))
}

/// The action bar: Lock, Duplicate and More. What changes the shape, and Delete, are in the
/// inspector of the surface, so neither is on the screen twice.
fn actions(ui: &mut egui::Ui, editor: &mut Editor, id: &str, surface: &Surface) {
    if ui
        .button(if surface.locked { "Unlock" } else { "Lock" })
        .on_hover_text("No handles, no accidental drags (L)")
        .clicked()
    {
        editor.set_locked(id, !surface.locked);
    }
    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
        editor.duplicate_surface(id);
    }
    let more = ui.menu_button("More", |ui| {
        for (label, hint, action) in MORE {
            let enabled = more_action_enabled(surface.locked, action);
            if ui
                .add_enabled(enabled, egui::Button::new(label))
                .on_hover_text(hint)
                .on_disabled_hover_text(LOCKED_HOVER_HINT)
                .clicked()
            {
                match action {
                    MoreAction::Align(op) => {
                        editor.align(id, op);
                    }
                    MoreAction::Send(front) => editor.send_surface(id, front),
                }
                ui.close();
            }
        }
    });
    more.response
        .on_hover_text("Flip, rotate, fill the whole picture, bring to front, send to back")
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, MORE_MENU));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::panels::steps::map::{blend_label, current_projector};
    use lumap_core::project::{demo_project, BlendMode};

    #[test]
    fn blend_modes_have_plain_words_and_the_canvas_follows_the_selection() {
        assert_eq!(blend_label(BlendMode::Add), "Brighten (add)");
        assert_eq!(blend_label(BlendMode::Multiply), "Darken (multiply)");
        let mut e = Editor::new(demo_project(), None);
        let mut canvas = CanvasState::default();
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        canvas.output = Some("right".into());
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("right"));
        e.selection = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        canvas.output = Some("gone".into());
        e.selection = Selection::None;
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        let empty = Editor::new(lumap_core::project::Project::default(), None);
        assert_eq!(current_projector(&empty, &canvas), None);
    }

    #[test]
    fn the_more_menu_keeps_the_occasional_actions_one_click_away() {
        let labels: Vec<&str> = MORE.iter().map(|(label, _, _)| *label).collect();
        assert_eq!(
            labels,
            ["Flip", "Rotate", "Fill the whole picture", "Front", "Back"]
        );
        assert_eq!(MORE[0].2, MoreAction::Align(AlignOp::FlipHorizontal));
        assert_eq!(MORE[2].2, MoreAction::Align(AlignOp::FitOutput));
        assert_eq!(MORE[3].2, MoreAction::Send(true));
        assert_eq!(MORE[4].2, MoreAction::Send(false));
        assert!(MORE.iter().all(|(_, hint, _)| !hint.is_empty()));
    }

    #[test]
    fn locked_more_menu_disables_shape_actions_and_keeps_layer_order() {
        assert_eq!(LOCKED_HOVER_HINT, "Locked. Press L to unlock.");
        for (_, _, action) in MORE {
            assert!(more_action_enabled(false, action));
            let expected = matches!(action, MoreAction::Send(_));
            assert_eq!(more_action_enabled(true, action), expected, "{action:?}");
        }
    }

    #[test]
    fn a_surface_without_pins_is_told_what_a_pin_is_and_where_to_make_one() {
        assert_eq!(NO_PINS, "No pins yet");
        assert!(NO_PINS_HINT.contains("Pin a point"));
        assert!(NO_PINS_HINT.contains("Tools"));
        assert!(NO_PINS_HINT.is_ascii());
    }

    #[test]
    fn the_pin_tool_promises_only_what_a_pin_does() {
        // A pin is a named spot that moves with its surface. Nothing re-aligns a surface from
        // its pins, so neither text may say so.
        for text in [PIN_HINT, NO_PINS_HINT] {
            assert!(text.contains("by name"), "{text}");
            assert!(text.contains("when the surface moves"), "{text}");
            assert!(!text.contains("projector moves"), "{text}");
            assert!(!text.contains("put the surface back"), "{text}");
            assert!(text.is_ascii());
        }
    }
}
