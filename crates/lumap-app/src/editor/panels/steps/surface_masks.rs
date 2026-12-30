//! The surface inspector's cut-outs (masks): shapes that hide what is inside them (a cut-out)
//! or show only what is inside them (a window).

use super::super::super::{Editor, Selection};
use super::surface_values::{parse_percent, percent_text, FEATHER_HINT};
use eframe::egui::{self, RichText};
use lumap_core::lock_guard::LOCKED_HOVER_HINT;
use lumap_core::mask::Mask;
use lumap_core::project::{CutWhenHidden, Surface};
use lumap_session::scan::map_room;

/// How to add a point to a shape, said under the selected one.
pub const ADD_POINT_TIP: &str = "Tip: double-click an edge of the shape on the canvas to add a \
     point there. Click a point and press Delete to take it away.";

/// The two kinds of shape, as the control that switches between them names them.
#[must_use]
pub fn kind_name(subtract: bool) -> &'static str {
    if subtract {
        "Cut-out"
    } else {
        "Window"
    }
}

/// What each kind does, for its tooltip.
#[must_use]
pub fn kind_hint(subtract: bool) -> &'static str {
    if subtract {
        "Hide what is inside the shape: the rest of the surface shows."
    } else {
        "Show only what is inside the shape: the rest of the surface is hidden."
    }
}

/// How a shape is listed: its kind, its number among the surface's shapes, and its points.
#[must_use]
pub fn row_label(mask: &Mask, index: usize) -> String {
    format!(
        "{} {} · {} points",
        kind_name(mask.subtract),
        index + 1,
        mask.points.len()
    )
}

/// The Cut-outs section: the list of shapes, and the settings of the selected one.
pub(super) fn cut_outs(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    mask: Option<usize>,
    surface: &Surface,
) {
    linked_cuts_section(ui, editor, id);
    crate::theme::section_header(ui, "Cut-outs");
    if surface.masks.is_empty() {
        ui.label(
            RichText::new(
                "None. Add a cut-out to hide part of the surface, or a window to show only part.",
            )
            .weak()
            .small(),
        );
    }
    if ui
        .add_enabled(!surface.locked, egui::Button::new("+ cut-out").small())
        .on_disabled_hover_text(LOCKED_HOVER_HINT)
        .clicked()
    {
        editor.add_mask(id);
    }
    for (i, m) in surface.masks.iter().enumerate() {
        let selected = mask == Some(i);
        let row = ui.selectable_label(selected, row_label(m, i));
        if row.clicked() {
            editor.selection = Selection::Surface {
                id: id.to_string(),
                mask: if selected { None } else { Some(i) },
            };
        }
        super::mask_pin_menu::mask_menu(&row, editor, id, i);
        if selected {
            selected_shape(ui, editor, id, i, m, surface);
        }
    }
}

/// Shows lumap-made parent/child cut links on this surface: `"Cut out for: <child>"` with
/// *Remove this cut* on a parent wall, and `"When this is hidden:"` choices on a child.
fn linked_cuts_section(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let parent_locked = editor.project.surface(id).is_some_and(|s| s.locked);
    let cuts = editor.project.cut_by_of(id);
    for entry in &cuts {
        let child_locked = editor
            .project
            .surface(&entry.child)
            .is_some_and(|s| s.locked);
        let locked = parent_locked || child_locked;
        let can_edit = !editor.show_mode && !locked;
        let blocked_msg = if editor.show_mode {
            "Stop the live show to edit cuts."
        } else {
            LOCKED_HOVER_HINT
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Cut out for: {}", entry.child));
            let btn = ui
                .add_enabled_ui(can_edit, |ui| ui.small_button("Remove this cut"))
                .inner
                .on_hover_text(
                    "Remove this automatic cut so the wall lights here again. Ctrl+Z brings it back.",
                )
                .on_disabled_hover_text(blocked_msg);
            if btn.clicked() {
                map_room::remove_linked_cut(editor, id, &entry.child);
            }
        });
        let uncertain = editor
            .project
            .surface(&entry.child)
            .is_some_and(|c| c.shape_guess().is_some());
        if uncertain {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("lumap is not sure this is a thing.")
                        .weak()
                        .small(),
                );
                if ui
                    .add_enabled_ui(can_edit, |ui| {
                        ui.small_button("It is only a shadow: fill the wall in")
                    })
                    .inner
                    .on_hover_text(
                        "Removes this uncertain surface and fills the wall back in. Ctrl+Z brings it back.",
                    )
                    .on_disabled_hover_text(blocked_msg)
                    .clicked()
                {
                    map_room::delete_child_filling_wall(editor, &entry.child);
                }
            });
        }
    }
    child_cut_when_hidden_row(ui, editor, id, parent_locked, !cuts.is_empty());
}

fn child_cut_when_hidden_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    parent_locked: bool,
    had_cuts: bool,
) {
    let as_child = editor
        .project
        .all_cut_by()
        .into_iter()
        .find_map(|(parent_id, entries)| {
            entries
                .into_iter()
                .find(|e| e.child == id)
                .map(|e| (parent_id, e))
        });
    if let Some((parent_id, entry)) = as_child {
        let locked = parent_locked || editor.project.surface(&parent_id).is_some_and(|s| s.locked);
        let can_edit = !editor.show_mode && !locked;
        let blocked_msg = if editor.show_mode {
            "Stop the live show to edit cuts."
        } else {
            LOCKED_HOVER_HINT
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("When this is hidden:");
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
                    .add_enabled_ui(can_edit, |ui| {
                        crate::theme::choice(ui, entry.when_hidden == choice, label)
                    })
                    .inner
                    .on_hover_text(hint)
                    .on_disabled_hover_text(blocked_msg);
                if btn.clicked() && entry.when_hidden != choice {
                    map_room::set_cut_when_hidden(editor, id, choice);
                }
            }
        });
        ui.add_space(4.0);
    } else if had_cuts {
        ui.add_space(4.0);
    }
}

/// The Cut-out / Window switch: one framed control of two halves, the current kind lit. True
/// when the kind was changed.
fn kind_switch(ui: &mut egui::Ui, subtract: &mut bool) -> bool {
    let mut changed = false;
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for kind in [true, false] {
                    if crate::theme::choice(ui, *subtract == kind, kind_name(kind))
                        .on_hover_text(kind_hint(kind))
                        .clicked()
                        && *subtract != kind
                    {
                        *subtract = kind;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// The settings of the selected shape: its kind, how soft its edge is, and its points.
fn selected_shape(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    index: usize,
    mask: &Mask,
    surface: &Surface,
) {
    let mut edited = mask.clone();
    let mut live_changed = false;
    let mut commit_now = false;
    let mut feather_resp = None;
    ui.add_enabled_ui(!surface.locked, |ui| {
        if kind_switch(ui, &mut edited.subtract) {
            live_changed = true;
            commit_now = true;
        }
        // Stored as a fraction of the surface, up to 0.3; shown as a percentage.
        let rf = ui
            .add(
                egui::Slider::new(&mut edited.feather, 0.0..=0.3)
                    .text("Feather")
                    .custom_formatter(|v, _| percent_text(v))
                    .custom_parser(parse_percent),
            )
            .on_hover_text(FEATHER_HINT);
        live_changed |= rf.changed();
        feather_resp = Some(rf);
        ui.horizontal(|ui| {
            if ui.button("Add point").clicked() {
                let last = edited.points.last().copied().unwrap_or_default();
                let first = edited.points.first().copied().unwrap_or_default();
                edited.points.push(last.lerp(first, 0.5));
                live_changed = true;
                commit_now = true;
            }
            if crate::theme::danger_button(ui, "Delete cut-out").clicked() {
                editor.selection = Selection::Surface {
                    id: id.to_string(),
                    mask: Some(index),
                };
                editor.delete_selection();
            }
        });
    })
    .response
    .on_disabled_hover_text(LOCKED_HOVER_HINT);
    ui.label(RichText::new(ADD_POINT_TIP).weak().small());
    if live_changed && edited != *mask {
        let mut masks = surface.masks.clone();
        masks[index] = edited;
        editor.set_masks(id, masks);
    }
    if commit_now {
        editor.commit();
    } else if let Some(rf) = feather_resp {
        super::super::finish_drag(editor, &rf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;

    fn shape(subtract: bool) -> Mask {
        Mask {
            points: vec![
                Vec2::new(0.2, 0.2),
                Vec2::new(0.8, 0.2),
                Vec2::new(0.5, 0.8),
            ],
            feather: 0.0,
            subtract,
        }
    }

    #[test]
    fn the_two_kinds_have_plain_names_and_say_what_they_do() {
        assert_eq!(kind_name(true), "Cut-out");
        assert_eq!(kind_name(false), "Window");
        assert!(kind_hint(true).starts_with("Hide what is inside"));
        assert!(kind_hint(false).starts_with("Show only what is inside"));
        assert_eq!(row_label(&shape(true), 0), "Cut-out 1 · 3 points");
        assert_eq!(row_label(&shape(false), 2), "Window 3 · 3 points");
    }

    #[test]
    fn the_tip_says_how_to_add_and_remove_a_point() {
        assert!(ADD_POINT_TIP.contains("double-click an edge"));
        assert!(ADD_POINT_TIP.contains("Delete"));
        assert!(ADD_POINT_TIP.is_ascii());
    }
}
