//! Tests for live-keys table, `C` store-cue, modal Escape precedence, and safe Delete behavior.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::Editor;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::Harness;
use lumap_core::project::demo_project;

fn app_harness(editor: Editor) -> Harness<'static, LumapApp> {
    let mut app = crate::editor::ui_tests::app(editor);
    app.panels.home = false;
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, app: &mut LumapApp| {
                app.frame(ui);
            },
            app,
        )
}

fn settle(h: &mut Harness<'static, LumapApp>) {
    h.run_steps(2);
}

#[test]
fn key_c_stores_cue_outside_text_fields_and_modals() {
    let mut h = app_harness(Editor::new(demo_project(), None));
    settle(&mut h);
    let before_cues = h.state().editor.project.cues.len();
    let before_undo = h.state().editor.history.undo_len();
    h.state_mut().panels.cue_name = "Verse".into();
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(h.state().editor.project.cues.len(), before_cues + 1);
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
    assert!(h.state().panels.cue_name.is_empty());

    // Blocked when a sheet is open.
    h.state_mut().panels.newer_file = Some(panels::newer_file::Ask { lost: "x".into() });
    settle(&mut h);
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(h.state().editor.project.cues.len(), before_cues + 1);

    // Not consumed while typing in a text field.
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key: Key::C,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut got_store_cue = false;
    let mut out = ctx.run_ui(input, |ui| {
        got_store_cue = ui.ctx().input_mut(|i| read_keys(i, true, false).store_cue);
    });
    out.textures_delta.clear();
    assert!(!got_store_cue);
}

#[test]
fn key_k_marks_lyric_and_r_never_restarts_builtin_game() {
    let mut h = app_harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let ambient_sound_before = h.state().editor.project.ambient.sound;
    h.key_press(Key::K);
    settle(&mut h);
    assert_eq!(live_keys::lyric_mark_count(&h.ctx), 1);
    assert_eq!(h.state().editor.project.ambient.sound, ambient_sound_before);
    assert!(!live_keys::is_live_sound_muted(&h.ctx));
    assert!(h.state().editor.status.starts_with("Lyric marker at "));

    // Built-in game ignores R as restart (restart is a hold on the game's own button).
    let mut g = app_harness(Editor::new(demo_project(), None));
    g.state_mut().editor.start_builtin_game();
    settle(&mut g);
    assert!(g.state().editor.builtin_game_active());
    g.key_press(Key::R);
    settle(&mut g);
    assert!(g.state().editor.builtin_game_active());
    assert!(
        !g.state().editor.status.contains("restart"),
        "R must not restart a built-in game: {}",
        g.state().editor.status
    );
}

#[test]
fn live_m_mutes_all_sound_unsaved_and_restores_when_show_ends() {
    let mut ed = Editor::new(demo_project(), None);
    ed.store_cue("One", 0.0);
    let mut h = app_harness(ed);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let ambient_before = h.state().editor.project.ambient.sound;
    let undo_before = h.state().editor.history.undo_len();
    let dirty_before = h.state().editor.dirty;

    h.key_press(Key::M);
    settle(&mut h);
    assert!(live_keys::is_live_sound_muted(&h.ctx));
    assert!(h.state().editor.jukebox.muted());
    assert!(h.state().live.game_sfx.muted());
    assert_eq!(h.state().editor.project.ambient.sound, ambient_before);
    assert_eq!(h.state().editor.history.undo_len(), undo_before);
    assert_eq!(h.state().editor.dirty, dirty_before);
    assert_eq!(h.state().editor.status, live_keys::LIVE_MUTED_TEXT);
    assert!(h.query_all_by_label(live_keys::LIVE_MUTED_TEXT).count() >= 1);

    // Ending the show clears the unsaved mute automatically.
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    assert!(!live_keys::is_live_sound_muted(&h.ctx));
    assert!(!h.state().live.game_sfx.muted());
}

#[test]
fn live_non_live_key_warns_and_f1_shows_only_live_table() {
    let mut h = app_harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let grid_before = h.state().canvas.show_grid;
    h.key_press(Key::G);
    settle(&mut h);
    assert_eq!(h.state().canvas.show_grid, grid_before);
    assert!(h.query_by_label("G does nothing in a live show.").is_some());

    h.key_press(Key::F1);
    settle(&mut h);
    assert!(h.state().panels.help);
    for entry in live_keys::LIVE_KEYS {
        assert!(
            h.query_by_label(entry.action_label).is_some(),
            "live help missing {}",
            entry.action_label
        );
    }
    assert!(h
        .query_by_label("Duplicate the selected surfaces")
        .is_none());
}

#[test]
fn confirmation_sheets_consume_escape_hold_edit_keys_and_allow_live_blackout() {
    type SheetCase = (&'static str, ActiveModal, fn(&mut LumapApp, &egui::Context));
    let cases: &[SheetCase] = &[
        ("confirm_delete", ActiveModal::ConfirmDelete, |app, _| {
            app.panels.cut.delete = Some(panels::steps::record_cut::DeleteTake {
                take: lumap_sources::recorder::takes::Take {
                    number: 1,
                    folder: std::path::PathBuf::new(),
                    angles: Vec::new(),
                    cut: None,
                    beats: None,
                },
                confirm: panels::confirm_delete::ConfirmDelete::new("Delete take?", "a.mp4", 10),
            });
        }),
        ("newer_file", ActiveModal::NewerFile, |app, _| {
            app.panels.newer_file = Some(panels::newer_file::Ask { lost: "x".into() });
        }),
        (
            "delete_projector",
            ActiveModal::DeleteProjector,
            |app, ctx| {
                panels::confirm_delete::ask_delete_projector(ctx, &app.editor, "left");
            },
        ),
        ("unused_scans", ActiveModal::UnusedScans, |app, _| {
            app.run_unused_scans(panels::unused_scans::Do::Ask);
        }),
    ];

    for (name, expected_modal, open_sheet) in cases {
        assert_confirmation_sheet_keys(name, *expected_modal, *open_sheet);
    }
}

fn assert_confirmation_sheet_keys(
    name: &'static str,
    expected_modal: ActiveModal,
    open_sheet: fn(&mut LumapApp, &egui::Context),
) {
    let mut ed = Editor::new(demo_project(), None);
    ed.project.cues.clear();
    ed.store_cue("Cue 1", 0.0);
    ed.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    let mut h = app_harness(ed);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let ctx = h.ctx.clone();
    open_sheet(h.state_mut(), &ctx);
    settle(&mut h);
    assert_eq!(
        h.state().active_modal_in(&ctx),
        Some(expected_modal),
        "{name} not active"
    );
    assert_eq!(
        h.state().editor.cues.current,
        None,
        "{name} started with cue"
    );

    // Delete and Space must not act behind the open sheet.
    h.key_press(Key::Delete);
    h.run_steps(1);
    assert_eq!(
        h.state().active_modal_in(&ctx),
        Some(expected_modal),
        "{name} closed on Delete"
    );
    assert_eq!(
        h.state().editor.cues.current,
        None,
        "{name} changed cue on Delete"
    );
    h.key_press(Key::Space);
    h.run_steps(1);
    assert!(h.state().editor.project.surface("logo").is_some(), "{name}");
    assert_eq!(
        h.state().editor.cues.current,
        None,
        "{name} changed cue on Space"
    );
    h.run_steps(1);

    // Blackout (B) still blacks out the wall live over the open sheet.
    h.key_press(Key::B);
    settle(&mut h);
    assert!(
        h.state().editor.project.blackout,
        "{name}: B must black out"
    );
    assert_eq!(
        h.state().active_modal_in(&ctx),
        Some(expected_modal),
        "{name}: sheet stays open"
    );

    // Escape closes the sheet without arming Escape or leaving show mode.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(
        h.state().active_modal_in(&ctx).is_none(),
        "{name}: Escape closes"
    );
    assert!(h.state().editor.show_mode, "{name}: still live");
    assert!(
        h.state().editor.escape_armed.is_none(),
        "{name}: Escape not armed"
    );
}

#[test]
fn escape_clears_extra_selected_and_backspace_deletes_shown_surface() {
    let mut ed = Editor::new(demo_project(), None);
    ed.select_surface("wall-left", false);
    ed.select_surface("logo", true);
    let mut h = app_harness(ed);
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().editor.selection, Selection::None);
    assert!(h.state().editor.extra_selected.is_empty());

    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").is_some());
    assert!(h.state().editor.project.surface("wall-left").is_some());

    // Backspace stays wired as Delete (Mac keyboards).
    h.state_mut().editor.select_surface("logo", false);
    settle(&mut h);
    h.key_press(Key::Backspace);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").is_none());
    assert_eq!(
        h.state().editor.status,
        "Deleted logo. Ctrl+Z brings it back."
    );
}

#[test]
fn delete_on_projector_asks_first_and_undo_reopens_window() {
    let mut ed = Editor::new(demo_project(), None);
    ed.open_outputs.push("left".into());
    ed.selection = Selection::Output("left".into());
    let mut h = app_harness(ed);
    settle(&mut h);

    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(h.state().editor.project.output("left").is_some());
    assert!(panels::confirm_delete::delete_projector_open(&h.ctx));

    // Escape keeps it.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!panels::confirm_delete::delete_projector_open(&h.ctx));
    assert!(h.state().editor.project.output("left").is_some());

    // Re-open, confirm Delete projector, then Undo reopens the window.
    h.key_press(Key::Delete);
    settle(&mut h);
    h.get_by_label(panels::confirm_delete::DELETE_PROJECTOR)
        .click();
    settle(&mut h);
    assert!(h.state().editor.project.output("left").is_none());
    assert!(!h.state().editor.open_outputs.contains(&"left".to_string()));

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert!(h.state().editor.project.output("left").is_some());
    assert!(h.state().editor.open_outputs.contains(&"left".to_string()));
}

#[test]
fn delete_on_three_point_mask_vertex_refuses_without_deleting_cutout() {
    let mut ed = Editor::new(demo_project(), None);
    ed.add_mask("logo");
    let mask_idx = ed.project.surface("logo").unwrap().masks.len() - 1;
    assert!(ed.delete_mask_vertex("logo", mask_idx, 0));
    let mut h = app_harness(ed);
    h.state_mut().canvas.handles.active = Some(crate::editor::handles::Handle::Mask(0));
    settle(&mut h);

    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().masks[mask_idx]
            .points
            .len(),
        3
    );
    assert_eq!(
        h.state().editor.status,
        "A cut-out needs three points. To remove the whole cut-out, select it and press Delete."
    );
}

#[test]
fn smart_home_ask_consumes_escape_and_blocks_edit_keys() {
    let mut ed = Editor::new(demo_project(), None);
    let computer = tempfile::tempdir().unwrap();
    ed.use_this_computer_in(computer.path());
    ed.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    ed.edit(|p| {
        p.sources.push(lumap_core::project::Source {
            id: "Garden".into(),
            kind: lumap_core::project::SourceKind::Camera {
                device: "http://192.0.2.7/video".into(),
            },
        });
    });
    let mut h = app_harness(ed);
    settle(&mut h);
    let ctx = h.ctx.clone();
    assert_eq!(
        h.state().active_modal_in(&ctx),
        Some(ActiveModal::SmartHomeAsk)
    );
    let cues_before = h.state().editor.project.cues.len();
    h.key_press(Key::Delete);
    h.key_press(Key::C);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").is_some());
    assert_eq!(h.state().editor.project.cues.len(), cues_before);

    h.key_press(Key::Escape);
    settle(&mut h);
    assert_ne!(
        h.state().active_modal_in(&ctx),
        Some(ActiveModal::SmartHomeAsk)
    );
    assert!(h.state().editor.project.surface("logo").is_some());
}

#[test]
fn film_kit_modals_consume_escape_and_block_edit_keys() {
    for (button, title, expected) in [
        (
            panels::steps::game_kit::film_kit::FILM_KIT,
            panels::steps::game_kit::film_kit::FILM_KIT_TITLE,
            ActiveModal::FilmKitExport,
        ),
        (
            panels::steps::game_kit::film_kit::IMPORT_CREATOR_FILM,
            panels::steps::game_kit::film_kit::IMPORT_FILM_TITLE,
            ActiveModal::FilmKitImport,
        ),
    ] {
        let mut ed = Editor::new(demo_project(), None);
        ed.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let mut app = crate::editor::ui_tests::app(ed);
        app.panels.home = false;
        app.panels.ui_mode = crate::settings::UiMode::Studio;
        app.panels.workspace = panels::shell::Workspace::Interactive;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 1600.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| {
                    app.frame(ui);
                },
                app,
            );
        settle(&mut h);
        h.get_by_label(button).scroll_to_me();
        h.run_steps(20);
        h.get_by_label(button).scroll_to_me();
        h.run_steps(6);
        h.get_by_label(button).click();
        settle(&mut h);
        let ctx = h.ctx.clone();
        assert!(
            h.query_by_label(title).is_some(),
            "{title} modal did not render after clicking {button}"
        );
        assert_eq!(h.state().active_modal_in(&ctx), Some(expected));

        let cues_before = h.state().editor.project.cues.len();
        h.key_press(Key::Delete);
        h.key_press(Key::C);
        settle(&mut h);
        assert!(h.state().editor.project.surface("logo").is_some());
        assert_eq!(h.state().editor.project.cues.len(), cues_before);

        h.key_press(Key::Escape);
        settle(&mut h);
        assert_eq!(h.state().active_modal_in(&ctx), None);
    }
}

#[test]
fn versions_sheet_consumes_escape_and_blocks_edit_keys() {
    let mut ed = Editor::new(demo_project(), None);
    ed.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    let mut h = app_harness(ed);
    let ctx = h.ctx.clone();
    h.state_mut().run_versions(panels::versions::Do::List, &ctx);
    settle(&mut h);
    assert_eq!(h.state().active_modal_in(&ctx), Some(ActiveModal::Versions));
    let cues_before = h.state().editor.project.cues.len();
    h.key_press(Key::Delete);
    h.key_press(Key::C);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").is_some());
    assert_eq!(h.state().editor.project.cues.len(), cues_before);

    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().active_modal_in(&ctx), None);
}
