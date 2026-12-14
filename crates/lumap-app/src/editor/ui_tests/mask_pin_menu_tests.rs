//! Right-click menus on the surface inspector's Masks & Pins tab, through the real UI: a
//! shape's row switches its kind, duplicates it, resets its feather and deletes it; a pin's row
//! jumps the canvas to it, renames it and unpins it. One undo step each.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::item;
use super::*;
use crate::editor::panels::steps::mask_pin_menu::{
    kind_item, DELETE_SHAPE, DUPLICATE_SHAPE, FEATHER_RESET, JUMP, NEW_PIN_NAME, RENAME_PIN,
    RESET_FEATHER, UNPIN,
};
use crate::editor::panels::steps::surface_masks::row_label;
use lumap_core::mask::Mask;

/// The logo selected, its inspector on Masks & Pins.
fn on_masks(editor: Editor) -> Harness<'static, LumapApp> {
    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Masks & Pins");
    h
}

fn masks(h: &Harness<'static, LumapApp>) -> Vec<Mask> {
    h.state()
        .editor
        .project
        .surface("logo")
        .unwrap()
        .masks
        .clone()
}

/// Right-clicks the row of shape `index`.
fn row_menu(h: &mut Harness<'static, LumapApp>, index: usize) {
    let label = row_label(&masks(h)[index], index);
    h.get_by_label(&label).scroll_to_me();
    h.run_steps(20);
    h.get_by_label(&label).click_secondary();
    settle(h);
}

#[test]
fn a_shapes_menu_switches_duplicates_softens_and_deletes_it() {
    let _settings = settings_guard();
    let mut h = on_masks(Editor::new(demo_project(), None));
    let before = masks(&h);
    assert_eq!(before.len(), 1);
    assert!(before[0].subtract, "the demo's logo has a cut-out");

    let undo = h.state().editor.history.undo_len();
    row_menu(&mut h, 0);
    item(&mut h, kind_item(true));
    assert!(!masks(&h)[0].subtract, "a window now");
    assert_eq!(h.state().editor.history.undo_len(), undo + 1, "one step");

    row_menu(&mut h, 0);
    item(&mut h, DUPLICATE_SHAPE);
    assert_eq!(masks(&h).len(), 2);
    assert_eq!(masks(&h)[1].subtract, masks(&h)[0].subtract);

    row_menu(&mut h, 1);
    item(&mut h, RESET_FEATHER);
    assert!((masks(&h)[1].feather - FEATHER_RESET).abs() < 1e-9);

    row_menu(&mut h, 1);
    item(&mut h, DELETE_SHAPE);
    assert_eq!(masks(&h).len(), 1);
    assert_eq!(h.state().editor.history.undo_len(), undo + 4);
    h.state_mut().editor.undo();
    assert_eq!(masks(&h).len(), 2, "undo brings it back");
}

/// Right-clicks the pin's name field (there is one pin).
fn pin_menu(h: &mut Harness<'static, LumapApp>) {
    h.get_by_role_and_label(Role::TextInput, "Pin")
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::TextInput, "Pin")
        .click_secondary();
    settle(h);
}

fn pins(h: &Harness<'static, LumapApp>) -> Vec<String> {
    h.state()
        .editor
        .project
        .surface("logo")
        .unwrap()
        .pins
        .iter()
        .map(|p| p.name.clone())
        .collect()
}

#[test]
fn a_pins_menu_jumps_to_it_renames_it_and_unpins_it() {
    let _settings = settings_guard();
    let mut editor = Editor::new(demo_project(), None);
    let middle = editor
        .project
        .surface("logo")
        .unwrap()
        .warp
        .uv_to_output(Vec2::new(0.5, 0.5));
    crate::editor::square::pins::pin(&mut editor, "logo", "nose", middle).unwrap();
    let mut h = on_masks(editor);
    assert_eq!(pins(&h), ["nose"]);

    pin_menu(&mut h);
    item(&mut h, JUMP);
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "logo".into(),
            mask: None
        }
    );
    assert!(h.state().canvas.zoom >= 2.0, "{}", h.state().canvas.zoom);

    pin_menu(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, NEW_PIN_NAME);
    field.focus();
    field.type_text("tip");
    settle(&mut h);
    item(&mut h, RENAME_PIN);
    assert_eq!(pins(&h), ["tip"]);

    pin_menu(&mut h);
    item(&mut h, UNPIN);
    assert!(pins(&h).is_empty());
    h.state_mut().editor.undo();
    assert_eq!(pins(&h), ["tip"], "undo brings it back");
}
