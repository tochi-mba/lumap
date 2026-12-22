//! The Content Library's right-click menu through the real UI: a look goes on the selected
//! surface or the whole projector and opens its settings, paint goes across the room, a look
//! becomes an ambient piece or is reset, and content from a file is copied, relinked and removed.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::item;
use super::*;
use crate::editor::panels::steps::library_menu::{
    ADD_AMBIENT, APPLY_PROJECTOR, APPLY_ROOM, APPLY_SELECTED, INSPECT, MAKE_UNIQUE, RELINK, REMOVE,
};
use egui_kittest::kittest::NodeT;
use lumap_core::looks::find;
use lumap_core::project::{PaintInput, Source, SourceKind};

fn on_library(editor: Editor) -> Harness<'static, LumapApp> {
    let mut h = harness(editor);
    design_library(&mut h);
    h
}

/// Right-clicks the centre of the tile called `label`, once it has scrolled into view.
fn tile_menu(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(20);
    h.get_by_label(label).click_secondary();
    settle(h);
}

fn source_of(h: &Harness<'static, LumapApp>, surface: &str) -> String {
    h.state()
        .editor
        .project
        .surface(surface)
        .unwrap()
        .source
        .clone()
}

#[test]
fn a_looks_menu_puts_it_on_the_selection_or_the_projector_and_opens_its_settings() {
    let _settings = settings_guard();
    let mut h = on_library(Editor::new(demo_project(), None));
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);

    let undo = h.state().editor.history.undo_len();
    tile_menu(&mut h, "Campfire");
    item(&mut h, APPLY_SELECTED);
    assert_eq!(source_of(&h, "logo"), "look-campfire");
    assert_eq!(source_of(&h, "wall-right"), "grid", "only the selection");
    assert_eq!(h.state().editor.history.undo_len(), undo + 1, "one step");

    // The logo's projector is the right one: both its surfaces take the look, the left wall
    // does not.
    tile_menu(&mut h, "Anniversary");
    item(&mut h, APPLY_PROJECTOR);
    assert_eq!(source_of(&h, "logo"), "look-anniversary");
    assert_eq!(source_of(&h, "wall-right"), "look-anniversary");
    assert_eq!(source_of(&h, "wall-left"), "grid");

    tile_menu(&mut h, "Campfire");
    item(&mut h, INSPECT);
    assert_eq!(
        h.state().editor.selection,
        Selection::Source("look-campfire".into())
    );
}

#[test]
fn a_look_becomes_an_ambient_piece_and_paint_goes_across_the_room() {
    let _settings = settings_guard();
    let mut h = on_library(Editor::new(demo_project(), None));
    let pieces = h.state().editor.project.ambient.pieces.len();
    tile_menu(&mut h, "Northern lights");
    item(&mut h, ADD_AMBIENT);
    let after = h.state().editor.project.ambient.pieces.clone();
    assert_eq!(after.len(), pieces + 1);
    assert_eq!(
        after.last().unwrap().surface,
        "wall-left",
        "nothing selected: the projector's first surface"
    );

    tile_menu(&mut h, "Paint with light");
    item(&mut h, APPLY_ROOM);
    assert!(
        h.state().editor.project.sources.iter().any(|s| matches!(
            s.kind,
            SourceKind::Paint {
                input: PaintInput::Light,
                ..
            }
        )),
        "{}",
        h.state().editor.status
    );
}

/// Checks the open menu's *Reset this look* is greyed out and says `reason`, then closes the menu.
fn reset_waits(h: &mut Harness<'static, LumapApp>, reason: &str) {
    let reset = h.get_all_by_label("Reset this look").last().unwrap();
    assert!(reset.accesskit_node().is_disabled());
    reset.hover();
    h.run_steps(6);
    assert!(
        h.query_all_by_label(reason).count() >= 1,
        "it does not say: {reason}"
    );
    h.key_press(Key::Escape);
    settle(h);
}

#[test]
fn a_looks_menu_resets_it_in_one_undo_step_and_waits_while_there_is_nothing_to_reset() {
    const AS_IT_COMES: &str = "It has its own colour, speed and answer to the music now.";
    let _settings = settings_guard();
    let campfire = find("Campfire").unwrap();
    let mut project = demo_project();
    assert!(campfire.apply(&mut project, "logo"));
    let mut h = on_library(Editor::new(project, None));
    let kind = |h: &Harness<'static, LumapApp>| {
        let p = &h.state().editor.project;
        p.source("look-campfire").unwrap().kind.clone()
    };
    let own = campfire.source_kind();
    assert_eq!(kind(&h), own);

    // A look the show does not hold, and one that is as it comes: nothing to reset.
    tile_menu(&mut h, "Anniversary");
    reset_waits(
        &mut h,
        "Put it on a surface first: until then it is as it comes.",
    );
    tile_menu(&mut h, "Campfire");
    reset_waits(&mut h, AS_IT_COMES);

    h.state_mut().editor.edit_source("look-campfire", |k| {
        if let SourceKind::Generator { color, speed, .. } = k {
            (*color, *speed) = ([0.1, 0.2, 1.0, 1.0], 0.4);
        }
    });
    settle(&mut h);
    let mine = kind(&h);
    assert_ne!(mine, own);
    let undo = h.state().editor.history.undo_len();
    tile_menu(&mut h, "Campfire");
    item(&mut h, "Reset this look");
    assert_eq!(kind(&h), own);
    assert_eq!(source_of(&h, "logo"), "look-campfire", "still on the wall");
    assert_eq!(h.state().editor.history.undo_len(), undo + 1, "one step");
    let status = &h.state().editor.status;
    assert!(
        status.contains("Undo brings your settings back."),
        "{status}"
    );
    click(&mut h, "Undo");
    assert_eq!(kind(&h), mine);

    // Plain light has no look of its own to go back to.
    tile_menu(&mut h, "White");
    assert!(h.query_by_label(INSPECT).is_some(), "the menu is open");
    assert_eq!(h.query_all_by_label("Reset this look").count(), 0);
}

#[test]
fn file_content_is_made_unique_relinked_and_removed_once_nothing_shows_it() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.sources.push(Source {
        id: "poster".into(),
        kind: SourceKind::Image {
            path: "poster.png".into(),
        },
    });
    if let Some(s) = project.surface_mut("logo") {
        s.source = "poster".into();
    }
    let mut h = on_library(Editor::new(project, None));

    // The logo shows it, so it cannot be taken out.
    tile_menu(&mut h, "poster");
    item(&mut h, REMOVE);
    assert!(h.state().editor.project.source("poster").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);

    // A copy with its own settings; nothing is selected, so the logo keeps the original.
    let undo = h.state().editor.history.undo_len();
    tile_menu(&mut h, "poster");
    item(&mut h, MAKE_UNIQUE);
    assert_eq!(h.state().editor.history.undo_len(), undo + 1);
    assert_eq!(source_of(&h, "logo"), "poster");
    let copy = h
        .state()
        .editor
        .project
        .sources
        .iter()
        .find(|s| s.id != "poster" && matches!(s.kind, SourceKind::Image { .. }))
        .map(|s| s.id.clone())
        .unwrap();

    // The copy is pointed at another file through the file picker.
    let dir = tempfile::tempdir().unwrap();
    let picked = dir.path().join("lumap-relinked-poster.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]))
        .save(&picked)
        .unwrap();
    let chosen = picked.clone();
    fake(&mut h, move |d| d.media = vec![chosen]);
    tile_menu(&mut h, &copy);
    item(&mut h, RELINK);
    settle(&mut h);
    let path = h
        .state()
        .editor
        .project
        .source(&copy)
        .and_then(|s| s.kind.path().map(str::to_string))
        .unwrap();
    assert!(path.ends_with("lumap-relinked-poster.png"), "{path}");

    // Nothing shows the copy: it comes out, and undo puts it back.
    tile_menu(&mut h, &copy);
    item(&mut h, REMOVE);
    assert!(h.state().editor.project.source(&copy).is_none());
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.source(&copy).is_some());
}
