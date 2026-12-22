//! The surface inspector's cut-outs (masks): shapes that hide what is inside them (a cut-out)
//! or show only what is inside them (a window).

use super::super::super::{Editor, Selection};
use super::super::missing::waiting;
use super::map_actions::LOCKED;
use super::surface_values::{parse_percent, percent_text, FEATHER_HINT};
use eframe::egui::{self, RichText};
use lumap_core::mask::Mask;
use lumap_core::project::Surface;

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
    let add = egui::Button::new("+ cut-out").small();
    if waiting(ui, !surface.locked, add, LOCKED).clicked() {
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
            ui.add_enabled_ui(!surface.locked, |ui| {
                selected_shape(ui, editor, id, i, m, surface);
            })
            .response
            .on_disabled_hover_text(LOCKED);
        }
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
    ui.label(RichText::new(ADD_POINT_TIP).weak().small());
    if live_changed && edited != *mask {
        let mut masks = surface.masks.clone();
        masks[index] = edited;
        editor.set_masks(id, masks);
    }
    if commit_now {
        editor.commit();
    } else {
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
