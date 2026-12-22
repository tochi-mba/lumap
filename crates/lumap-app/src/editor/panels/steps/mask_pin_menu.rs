//! Right-click menus on the surface inspector's Masks & Pins tab: a shape's row switches it
//! between cut-out and window, duplicates it, resets its feather or deletes it; a pin's row
//! jumps the canvas to it, renames it or unpins it. Each edit is one undo step, through the
//! same editor calls the buttons beside them use.

use super::super::super::{Editor, Selection};
use eframe::egui::{self, RichText};
use lumap_core::geom::Vec2;

/// Copies the shape just after itself, a little down and to the right.
pub const DUPLICATE_SHAPE: &str = "Duplicate shape";
/// Sets the shape's feather back to [`FEATHER_RESET`].
pub const RESET_FEATHER: &str = "Reset feather to 3%";
/// Deletes the shape.
pub const DELETE_SHAPE: &str = "Delete this shape";
/// Centres the canvas on the pin.
pub const JUMP: &str = "Jump to pin";
/// The pin menu's name field.
pub const NEW_PIN_NAME: &str = "New pin name";
/// Renames the pin to what is typed in [`NEW_PIN_NAME`].
pub const RENAME_PIN: &str = "Rename pin";
/// Takes the pin away.
pub const UNPIN: &str = "Unpin";

/// What the feather is reset to: 3 % of the surface.
pub const FEATHER_RESET: f64 = 0.03;
/// How far a duplicated shape is moved, in the surface's 0..1 space.
const NUDGE: f64 = 0.03;

/// The item that switches a shape to the other kind.
#[must_use]
pub fn kind_item(subtract: bool) -> &'static str {
    if subtract {
        "Turn into a window"
    } else {
        "Turn into a cut-out"
    }
}

/// What a shape's menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MaskPick {
    Kind,
    Duplicate,
    Feather,
    Delete,
}

/// Gives shape `index` of surface `id` (its row `r`) its right-click menu.
pub fn mask_menu(r: &egui::Response, editor: &mut Editor, id: &str, index: usize) {
    let Some(mask) = editor
        .project
        .surface(id)
        .and_then(|s| s.masks.get(index))
        .cloned()
    else {
        return;
    };
    let mut pick = None;
    let locked = editor.is_locked(id);
    r.context_menu(|ui| {
        super::lock_ui::unless_locked(ui, locked, |ui| {
            if ui
                .button(kind_item(mask.subtract))
                .on_hover_text(super::surface_masks::kind_hint(!mask.subtract))
                .clicked()
            {
                pick = Some(MaskPick::Kind);
            }
            if ui
                .button(DUPLICATE_SHAPE)
                .on_hover_text("A copy just after it, nudged so both can be seen")
                .clicked()
            {
                pick = Some(MaskPick::Duplicate);
            }
            let soft = (mask.feather - FEATHER_RESET).abs() > 1e-9;
            if ui
                .add_enabled(soft, egui::Button::new(RESET_FEATHER))
                .on_hover_text("A soft edge of 3% of the surface")
                .on_disabled_hover_text("Its edge is already 3% soft.")
                .clicked()
            {
                pick = Some(MaskPick::Feather);
            }
            ui.separator();
            if ui
                .button(RichText::new(DELETE_SHAPE).color(crate::theme::LIVE))
                .on_hover_text("Undo brings it back")
                .clicked()
            {
                pick = Some(MaskPick::Delete);
            }
        });
        if pick.is_some() {
            ui.close();
        }
    });
    if let Some(pick) = pick {
        apply_mask(editor, id, index, pick);
    }
}

fn apply_mask(editor: &mut Editor, id: &str, index: usize, pick: MaskPick) {
    let Some(mut masks) = editor.project.surface(id).map(|s| s.masks.clone()) else {
        return;
    };
    if index >= masks.len() {
        return;
    }
    let mut select = index;
    match pick {
        MaskPick::Kind => masks[index].subtract = !masks[index].subtract,
        MaskPick::Feather => masks[index].feather = FEATHER_RESET,
        MaskPick::Duplicate => {
            let mut copy = masks[index].clone();
            for p in &mut copy.points {
                *p = Vec2::new((p.x + NUDGE).min(1.0), (p.y + NUDGE).min(1.0));
            }
            masks.insert(index + 1, copy);
            select = index + 1;
        }
        MaskPick::Delete => {
            editor.delete_cut_out(id, index);
            return;
        }
    }
    if editor.set_masks(id, masks) {
        editor.commit();
        editor.selection = Selection::Surface {
            id: id.to_string(),
            mask: Some(select),
        };
    }
}

/// Where the canvas is asked to jump: a projector and a point of its picture (0 to 1).
fn jump_id() -> egui::Id {
    egui::Id::unique("lumap-jump-to-pin")
}

/// The point the canvas was asked to centre on, taken once; only when it is on `showing`, the
/// projector the canvas shows (the jump selects the pin's surface, so the canvas shows its
/// projector by the time it looks).
#[must_use]
pub fn take_jump(ctx: &egui::Context, showing: &str) -> Option<[f32; 2]> {
    let (output, at) = ctx.data_mut(|d| d.remove_temp::<(String, [f32; 2])>(jump_id()))?;
    (output == showing).then_some(at)
}

/// Gives pin `name` of surface `id` (its row's field `r`) its right-click menu.
pub fn pin_menu(r: &egui::Response, editor: &mut Editor, id: &str, name: &str) {
    r.context_menu(|ui| {
        if ui
            .button(JUMP)
            .on_hover_text("Select its surface and centre the canvas on the pin")
            .clicked()
        {
            jump(ui.ctx(), editor, id, name);
            ui.close();
        }
        if rename_row(ui, editor, id, name) {
            ui.close();
            return;
        }
        ui.separator();
        if ui
            .button(RichText::new(UNPIN).color(crate::theme::LIVE))
            .on_hover_text("Take the pin away. Undo brings it back.")
            .clicked()
        {
            crate::editor::square::pins::unpin(editor, id, name);
            ui.close();
        }
    });
}

/// Selects surface `id` and asks the canvas to centre on its pin `name`.
fn jump(ctx: &egui::Context, editor: &mut Editor, id: &str, name: &str) {
    let Some(surface) = editor.project.surface(id) else {
        return;
    };
    let Some(pin) = surface.pins.iter().find(|p| p.name == name) else {
        return;
    };
    let at = surface.warp.uv_to_output(pin.at);
    let output = surface.output.clone();
    #[allow(clippy::cast_possible_truncation)]
    let point = [at.x as f32, at.y as f32];
    ctx.data_mut(|d| d.insert_temp(jump_id(), (output, point)));
    editor.selection = Selection::Surface {
        id: id.to_string(),
        mask: None,
    };
    editor.extra_selected.clear();
    editor.status = format!("Pin {name} on {id}");
}

/// The name field and its button. True when the pin was renamed.
fn rename_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str, name: &str) -> bool {
    let key = ui.make_persistent_id(("lumap-rename-pin", id, name));
    let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut renamed = false;
    ui.horizontal(|ui| {
        let label = ui.label(NEW_PIN_NAME);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut typed)
                    .desired_width(110.0)
                    .hint_text(name),
            )
            .labelled_by(label.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clean = typed.trim();
        if (ui.small_button(RENAME_PIN).clicked() || enter) && !clean.is_empty() && clean != name {
            match crate::editor::square::pins::rename(editor, id, name, clean) {
                Ok(()) => renamed = true,
                Err(e) => editor.problem(e),
            }
        }
    });
    if renamed {
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, typed));
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn a_shapes_menu_edits_it_in_one_step_each() {
        let mut e = Editor::new(demo_project(), None);
        let before = e
            .project
            .surface("logo")
            .map(|s| s.masks.clone())
            .unwrap_or_default();
        assert_eq!(before.len(), 1, "the demo's logo has one shape");
        let undo = e.history.undo_len();
        apply_mask(&mut e, "logo", 0, MaskPick::Kind);
        let masks = |e: &Editor| {
            e.project
                .surface("logo")
                .map(|s| s.masks.clone())
                .unwrap_or_default()
        };
        assert_eq!(masks(&e)[0].subtract, !before[0].subtract);
        assert_eq!(e.history.undo_len(), undo + 1);
        apply_mask(&mut e, "logo", 0, MaskPick::Feather);
        assert!((masks(&e)[0].feather - FEATHER_RESET).abs() < 1e-9);
        apply_mask(&mut e, "logo", 0, MaskPick::Duplicate);
        assert_eq!(masks(&e).len(), 2);
        assert!((masks(&e)[1].points[0].x - (before[0].points[0].x + NUDGE).min(1.0)).abs() < 1e-9);
        assert_eq!(
            e.selection,
            Selection::Surface {
                id: "logo".into(),
                mask: Some(1)
            }
        );
        apply_mask(&mut e, "logo", 1, MaskPick::Delete);
        assert_eq!(masks(&e).len(), 1);
        assert_eq!(e.history.undo_len(), undo + 4);
        // Out of range, or no such surface: nothing happens.
        apply_mask(&mut e, "logo", 9, MaskPick::Delete);
        apply_mask(&mut e, "gone", 0, MaskPick::Delete);
        assert_eq!(e.history.undo_len(), undo + 4);
        e.undo();
        assert_eq!(masks(&e).len(), 2, "undo brings the deleted shape back");
    }

    #[test]
    fn the_kind_item_names_the_other_kind() {
        assert_eq!(kind_item(true), "Turn into a window");
        assert_eq!(kind_item(false), "Turn into a cut-out");
        assert!(RESET_FEATHER.contains('3'));
    }
}
