//! End-to-end File menu (`Pending::New`, `Pending::NewKeepOutputs`, `Pending::Open`) tests
//! proving rooms stay isolated and opening a show never silently merges another show's ambient
//! pieces, pins, followers, or surfaces.

#![allow(clippy::unwrap_used)]

use super::{app, config_dir, settings_guard, Pending};
use crate::editor::state::ambient::{Content, Put};
use crate::editor::state::ambient_room::{read_room_id, write_room_id, RoomAmbient};
use crate::editor::Editor;
use eframe::egui;
use lumap_core::project::{demo_project, ClockFace, SourceKind};

fn put_clock(surface: &str, id: &str) -> Put {
    Put {
        id: id.into(),
        surface: surface.into(),
        content: Content::Kind(SourceKind::Clock {
            face: ClockFace::Analog,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        }),
        opacity: Some(0.9),
        blend: None,
        hours: None,
        sound: None,
    }
}

#[test]
fn pending_open_never_silently_merges_and_keeps_bedroom_byte_for_byte() {
    let _settings = settings_guard();
    let cfg = config_dir();
    let tmp = tempfile::tempdir().unwrap();
    let bed_show = tmp.path().join("bedroom.lumap.toml");
    let liv_show = tmp.path().join("living.lumap.toml");
    let legacy_show = tmp.path().join("legacy.lumap.toml");

    // 1. Save a bedroom show with a clock in its own room file.
    let mut bed_proj = demo_project();
    write_room_id(&mut bed_proj, "bedroom");
    let mut bed_ed = Editor::new(bed_proj, Some(bed_show.clone()));
    bed_ed.use_room_in(&cfg, "bedroom");
    let bed_surf = bed_ed.project.surfaces[0].id.clone();
    bed_ed
        .ambient_put(put_clock(&bed_surf, "bed-clock"))
        .unwrap();
    bed_ed.ambient_settings(|a| a.enabled = true);
    bed_ed.project.save(&bed_show).unwrap();
    let bed_file = RoomAmbient::room_path_in(&cfg, "bedroom");
    let bed_room_bytes = std::fs::read(&bed_file).unwrap();
    let bed_show_bytes = std::fs::read(&bed_show).unwrap();

    // Save a minimal living-room show and a legacy show with no `room` id.
    let mut liv_proj = demo_project();
    write_room_id(&mut liv_proj, "living-room");
    liv_proj.save(&liv_show).unwrap();
    let liv_show_bytes = std::fs::read(&liv_show).unwrap();

    let legacy_proj = demo_project();
    assert_eq!(read_room_id(&legacy_proj), None);
    legacy_proj.save(&legacy_show).unwrap();
    let legacy_bytes = std::fs::read(&legacy_show).unwrap();

    // 2. Drive the real app: start on bedroom, create NewKeepOutputs (stays in bedroom).
    let mut a = app(bed_ed);
    assert!(a.perform(Pending::NewKeepOutputs));
    assert_eq!(read_room_id(&a.editor.project).as_deref(), Some("bedroom"));
    assert_eq!(a.editor.room_file.as_deref(), Some(bed_file.as_path()));
    assert!(!a.editor.project.outputs.is_empty());
    assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);

    // 3. Open the living-room show, edit its room scene + add a pin & follower.
    assert!(a.perform(Pending::Open(liv_show.clone())));
    assert!(!a.editor.dirty, "opening a show never marks it unsaved");
    assert!(a.editor.project.ambient.pieces.is_empty());
    assert!(a.editor.project.memory_pins.pins.is_empty());
    assert_eq!(std::fs::read(&liv_show).unwrap(), liv_show_bytes);
    let liv_surf = a.editor.project.surfaces[0].id.clone();
    a.editor
        .ambient_put(put_clock(&liv_surf, "sofa-clock"))
        .unwrap();
    a.editor
        .add_memory_pin(&liv_surf, [0.5, 0.5], "Sofa note", None, None, None)
        .unwrap();
    let slot_id = a.editor.add_follower_slot("Living screen", "__companion__");
    a.editor.pin_follower_slot(&slot_id, Some(&liv_surf));
    assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);

    // 4. Open a legacy show (no `room` id): attaches the default room file WITHOUT merging
    // living-room pieces, pins, or followers into it, and stays clean.
    assert!(a.perform(Pending::Open(legacy_show.clone())));
    assert!(!a.editor.dirty);
    assert!(a.editor.project.ambient.pieces.is_empty());
    assert!(a.editor.project.memory_pins.pins.is_empty());
    assert!(a.editor.project.followers.slots.is_empty());
    a.editor.project.save(&legacy_show).unwrap();
    assert_eq!(std::fs::read(&legacy_show).unwrap(), legacy_bytes);

    // 5. Open the bedroom show back: bedroom scene and files are byte-for-byte identical.
    assert!(a.perform(Pending::Open(bed_show.clone())));
    assert!(!a.editor.dirty);
    assert_eq!(a.editor.room_file.as_deref(), Some(bed_file.as_path()));
    assert_eq!(a.editor.project.ambient.pieces.len(), 1);
    assert_eq!(a.editor.project.ambient.pieces[0].id, "bed-clock");
    assert!(a.editor.project.memory_pins.pins.is_empty());
    assert!(a.editor.project.followers.slots.is_empty());
    assert!(
        a.editor.status.contains("This show is in bedroom."),
        "{}",
        a.editor.status
    );
    assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);
    a.editor.project.save(&bed_show).unwrap();
    assert_eq!(std::fs::read(&bed_show).unwrap(), bed_show_bytes);

    // 6. Pending::New stays inside the bedroom room.
    assert!(a.perform(Pending::New));
    assert_eq!(read_room_id(&a.editor.project).as_deref(), Some("bedroom"));
    assert_eq!(a.editor.room_file.as_deref(), Some(bed_file.as_path()));
    assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);
}

#[test]
fn switch_offer_brings_in_one_undo_or_leaves_show_untouched() {
    use egui_kittest::kittest::Queryable;
    let _settings = settings_guard();
    let cfg = config_dir();
    let tmp = tempfile::tempdir().unwrap();
    let bed_show = tmp.path().join("bedroom.lumap.toml");
    let liv_show = tmp.path().join("living.lumap.toml");

    let mut bed_proj = demo_project();
    write_room_id(&mut bed_proj, "bedroom");
    let mut bed_ed = Editor::new(bed_proj, Some(bed_show.clone()));
    bed_ed.use_room_in(&cfg, "bedroom");
    let bed_surf = bed_ed.project.surfaces[0].id.clone();
    bed_ed
        .ambient_put(put_clock(&bed_surf, "bed-clock"))
        .unwrap();
    bed_ed.project.save(&bed_show).unwrap();

    let mut liv_proj = demo_project();
    write_room_id(&mut liv_proj, "living-room");
    liv_proj.save(&liv_show).unwrap();

    // Open living-room: offer appears; "Bring it" imports in 1 undo step.
    let mut a = app(bed_ed);
    assert!(a.perform(Pending::Open(liv_show.clone())));
    assert!(!a.editor.dirty);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 220.0))
        .build_ui_state(
            |ui, app: &mut crate::editor::LumapApp| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                crate::editor::room_file::show_room_controls(ui, &mut app.editor);
            },
            a,
        );
    h.run_steps(2);
    assert!(h
        .query_by_label("Bring the bedroom's ambient scene into this show?")
        .is_some());
    assert!(h.query_by_label("Leave this show as it is").is_some());
    h.get_by_label("Bring it").click();
    h.run_steps(2);
    assert_eq!(h.state().editor.project.ambient.pieces.len(), 1);
    assert!(h.state_mut().editor.undo());
    assert!(h.state().editor.project.ambient.pieces.is_empty());

    // Inline room rename works with Enter keeping the new name.
    h.get_by_label("Room: living-room").click();
    h.run_steps(2);
    let input = h.get_by_label("Room name");
    input.focus();
    input.type_text("den");
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    assert!(read_room_id(&h.state().editor.project)
        .as_deref()
        .is_some_and(|s| s.contains("den")));
    // Undoing the rename re-aligns `room_file` back to `living-room` on the next draw.
    assert!(h.state_mut().editor.undo());
    h.run_steps(2);
    assert_eq!(
        read_room_id(&h.state().editor.project).as_deref(),
        Some("living-room")
    );
    assert_eq!(
        h.state().editor.room_file.as_deref(),
        Some(RoomAmbient::room_path_in(&cfg, "living-room").as_path())
    );
}

#[test]
fn damaged_room_file_offers_use_the_last_good_one_and_restores_backup() {
    use egui_kittest::kittest::Queryable;
    let tmp = tempfile::tempdir().unwrap();
    let room_file = tmp.path().join("ambient-room.toml");
    let backup_file = tmp.path().join("ambient-room.last.toml");
    let mut seed = Editor::new(demo_project(), None);
    let surf = seed.project.surfaces[0].id.clone();
    seed.ambient_put(put_clock(&surf, "good-clock")).unwrap();
    let good = RoomAmbient::capture(&seed.project).unwrap();
    good.save_to_path(&backup_file).unwrap();

    let mut ed = Editor::new(demo_project(), None);
    ed.room_file = Some(room_file);
    ed.set_room_note(Some("Damaged room file kept as backup.".into()));

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 180.0))
        .build_ui_state(
            |ui, editor: &mut Editor| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                crate::editor::room_file::show_room_controls(ui, editor);
            },
            ed,
        );
    h.run_steps(2);
    h.get_by_label("Use the last good one").click();
    h.run_steps(2);
    assert_eq!(h.state().project.ambient.pieces.len(), 1);
    assert_eq!(h.state().project.ambient.pieces[0].id, "good-clock");
    assert!(h.state().room_note().is_none());
}
