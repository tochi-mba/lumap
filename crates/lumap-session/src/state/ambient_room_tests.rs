//! Unit tests for per-room ambient persistence, legacy migration, and non-silent show opens.

use super::*;
use crate::state::ambient::{Content, Put};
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
fn ambient_scene_survives_opening_another_show() {
    let mut prev_proj = demo_project();
    let mut door_surf = prev_proj.surfaces[0].clone();
    door_surf.id = "door-frame".into();
    prev_proj.surfaces.push(door_surf);

    let mut prev = Editor::new(prev_proj, None);
    prev.edit(|p| p.ambient.enabled = true);
    prev.ambient_put(put_clock("door-frame", "hall-piece"))
        .unwrap();

    let mut next_proj = Project::default();
    let mut out = demo_project().outputs[0].clone();
    out.id = "main-proj".into();
    out.enabled = true;
    next_proj.outputs.push(out);

    let mut next = Editor::new(next_proj, None);
    next.preserve_room_ambient_from(&prev);

    assert!(next.project.ambient.enabled);
    assert_eq!(next.project.ambient.pieces.len(), 1);
    assert_eq!(next.project.ambient.pieces[0].id, "hall-piece");
    let src_id = &next.project.ambient.pieces[0].source;
    assert!(next.project.source(src_id).is_some());
    let carried_surf = next.project.surface("door-frame").unwrap();
    assert_eq!(carried_surf.output, "main-proj");
}

#[test]
fn room_ambient_round_trips_through_toml_file() {
    let p = demo_project();
    let mut e = Editor::new(p, None);
    e.edit(|proj| proj.ambient.enabled = true);
    let target = e.project.surfaces[0].id.clone();
    e.ambient_put(put_clock(&target, "p1")).unwrap();
    let captured = RoomAmbient::capture(&e.project).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    captured.save_to_path(&file).unwrap();
    let reloaded = RoomAmbient::load_from_path(&file).unwrap();
    assert_eq!(reloaded, captured);
}

#[test]
fn every_ambient_edit_keeps_the_room_file_and_a_restart_takes_it_back() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut e = Editor::new(demo_project(), None);
    assert!(!e.use_room_file(file.clone()), "nothing kept yet");
    let target = e.project.surfaces[0].id.clone();
    e.ambient_put(put_clock(&target, "lamp-clock")).unwrap();
    e.ambient_settings(|a| a.enabled = true);
    e.flush_disk_writer();
    let kept = RoomAmbient::load_from_path(&file).unwrap();
    assert!(kept.ambient.enabled);
    assert_eq!(kept.ambient.pieces[0].id, "lamp-clock");
    assert_eq!(kept.outputs.len(), 1, "the clock's projector goes with it");

    // The app starts again with the same show, saved before the clock went on.
    let mut restarted = Editor::new(demo_project(), None);
    assert!(restarted.use_room_file(file.clone()));
    assert_eq!(restarted.project.ambient.pieces.len(), 1);
    assert!(restarted.project.ambient.enabled);
    assert!(!restarted.dirty, "the room's scene is not an unsaved edit");

    // Taking every piece out and switching it off leaves an empty room for next time.
    restarted.ambient_clear();
    restarted.flush_disk_writer();
    let cleared = RoomAmbient::load_from_path(&file).unwrap();
    assert!(cleared.ambient.pieces.is_empty());
    // Undo and redo keep the room too.
    assert!(restarted.undo());
    restarted.flush_disk_writer();
    let back = RoomAmbient::load_from_path(&file).unwrap();
    assert_eq!(back.ambient.pieces.len(), 1);
    assert!(restarted.redo());
    restarted.ambient_settings(|a| a.enabled = false);
    restarted.flush_disk_writer();
    let empty = RoomAmbient::load_from_path(&file).unwrap();
    assert!(empty.ambient.pieces.is_empty() && !empty.ambient.enabled);
    let mut again = Editor::new(demo_project(), None);
    assert!(!again.use_room_file(file));
}

#[test]
fn a_damaged_room_file_is_set_aside_and_the_last_good_room_comes_back() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut e = Editor::new(demo_project(), None);
    e.use_room_file(file.clone());
    let target = e.project.surfaces[0].id.clone();
    e.ambient_put(put_clock(&target, "hall-clock")).unwrap();
    e.flush_disk_writer();
    // A good start keeps a copy.
    assert!(Editor::new(demo_project(), None).use_room_file(file.clone()));

    // Bytes that are not text, as a disk that lost power leaves them.
    std::fs::write(&file, [0_u8, 0xff, 0xfe, 0]).unwrap();
    let mut hurt = Editor::new(demo_project(), None);
    assert!(hurt.use_room_file(file.clone()));
    assert_eq!(hurt.project.ambient.pieces[0].id, "hall-clock");
    assert!(hurt.status.contains("damaged"), "{}", hurt.status);
    assert!(hurt.room_health().iter().any(|l| l.contains("damaged")));
    let aside = tmp.path().join("ambient-room.unreadable.toml");
    assert_eq!(std::fs::read(&aside).unwrap(), [0_u8, 0xff, 0xfe, 0]);
    // The next change is kept as ever, and the next start says nothing.
    hurt.ambient_settings(|a| a.enabled = true);
    hurt.flush_disk_writer();
    let mut well = Editor::new(demo_project(), None);
    assert!(well.use_room_file(file));
    assert!(!well.room_health().iter().any(|l| l.contains("damaged")));
    assert!(aside.exists());
}

#[test]
fn a_room_file_the_system_refuses_is_never_written_over() {
    // A folder of its name is the refusal every system gives alike.
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    std::fs::create_dir(&file).unwrap();
    let mut e = Editor::new(demo_project(), None);
    assert!(!e.use_room_file(file.clone()));
    assert_eq!(e.room_file, None);
    let said = e.room_health().join(" ");
    assert!(
        said.contains("not") && said.contains("start lumap again"),
        "{said}"
    );
    e.ambient_settings(|a| a.enabled = true);
    assert!(file.is_dir());
}

#[test]
fn a_new_show_keeps_the_room_and_its_projector() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut prev = Editor::new(demo_project(), None);
    prev.use_room_file(file.clone());
    let target = prev.project.surfaces[0].id.clone();
    prev.ambient_put(put_clock(&target, "hall-clock")).unwrap();

    // What File > New makes: an empty show, given the old one's room.
    let mut fresh = Editor::new(Project::default(), None);
    fresh.preserve_room_ambient_from(&prev);
    assert_eq!(fresh.room_file.as_deref(), Some(file.as_path()));
    assert_eq!(fresh.project.ambient.pieces[0].id, "hall-clock");
    let surface = fresh.project.surface(&target).unwrap();
    assert!(fresh.project.output(&surface.output).is_some());
    assert!(
        fresh.project.validate().iter().all(|i| !i.error),
        "{:?}",
        fresh.project.validate()
    );
    // A show with its own pieces keeps them.
    let mut own = Editor::new(demo_project(), None);
    own.ambient_put(put_clock(&target, "own-clock")).unwrap();
    own.preserve_room_ambient_from(&prev);
    assert_eq!(own.project.ambient.pieces.len(), 1);
    assert_eq!(own.project.ambient.pieces[0].id, "own-clock");
}

#[test]
fn companion_placements_pins_followers_and_night_mode_persist_at_room_level() {
    use lumap_core::companion::ambient::AmbientOp;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut e = Editor::new(demo_project(), None);
    assert!(!e.use_room_file(file.clone()));
    e.edit(|p| {
        p.companion.enabled = true;
        p.companion.allow_ambient_edits = true;
    });
    let surf_id = e.project.surfaces[0].id.clone();

    // Companion puts a clock on the wall, pins a reminder, pins a follower, and enables wind-down.
    let choice = crate::state::ambient_ask::ambient_choices()
        .into_iter()
        .find(|c| c.name == "clock")
        .unwrap();
    assert!(e.apply_companion_ambient(&AmbientOp::Put {
        choice,
        surface: surf_id.clone(),
        zone: None,
    }));
    let pin = e
        .add_memory_pin(&surf_id, [0.5, 0.5], "Lock back door", None, None, None)
        .unwrap();
    let slot_id = e.add_follower_slot("Companion screen", "__companion__");
    e.pin_follower_slot(&slot_id, Some(&surf_id));
    e.set_night_mode(true);
    e.flush_disk_writer();

    // Opening a brand-new show keeps all four room-mode domains automatically.
    let mut restarted = Editor::new(demo_project(), None);
    assert!(restarted.use_room_file(file));
    assert_eq!(restarted.project.ambient.pieces.len(), 1);
    assert_eq!(restarted.project.ambient.pieces[0].surface, surf_id);
    assert_eq!(restarted.project.memory_pins.pins.len(), 1);
    assert_eq!(restarted.project.memory_pins.pins[0].id, pin.pin.id);
    assert_eq!(restarted.project.followers.slots.len(), 1);
    assert_eq!(
        restarted.project.followers.slots[0]
            .pinned_surface
            .as_deref(),
        Some(surf_id.as_str())
    );
    assert!(restarted.project.night_mode.enabled);
}

#[test]
fn per_room_ids_migration_isolation_and_recovery() {
    assert_eq!(sanitize_room_id(""), DEFAULT_ROOM_ID);
    assert_eq!(sanitize_room_id("../Escape/Room"), "escape-room");
    assert_eq!(sanitize_room_id("CON"), "room-con");
    let mut p = demo_project();
    assert_eq!(read_room_id(&p), None);
    assert_eq!(room_id_for(&p), DEFAULT_ROOM_ID);
    write_room_id(&mut p, "Bedroom");
    let loaded = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(read_room_id(&loaded).as_deref(), Some("bedroom"));
    assert_eq!(loaded.schema_version, p.schema_version);

    // One-time legacy migration keeps the original intact and ignores damaged legacy files.
    let tmp = tempfile::tempdir().unwrap();
    let legacy = tmp.path().join("ambient-room.toml");
    let mut seed = Editor::new(demo_project(), None);
    seed.use_room_file(legacy.clone());
    let surf = seed.project.surfaces[0].id.clone();
    seed.ambient_put(put_clock(&surf, "old-clock")).unwrap();
    seed.flush_disk_writer();
    let legacy_bytes = std::fs::read(&legacy).unwrap();
    let mut def = Editor::new(demo_project(), None);
    assert!(def.use_room_in(tmp.path(), DEFAULT_ROOM_ID));
    assert_eq!(def.project.ambient.pieces[0].id, "old-clock");
    let def_file = RoomAmbient::room_path_in(tmp.path(), DEFAULT_ROOM_ID);
    assert_eq!(std::fs::read(&def_file).unwrap(), legacy_bytes);
    assert_eq!(std::fs::read(&legacy).unwrap(), legacy_bytes);
    assert_eq!(migrate_legacy_file(tmp.path()).unwrap(), None);

    // Two rooms stay isolated and a damaged room recovers from its own .last.toml.
    let mut liv_proj = Project::default();
    write_room_id(&mut liv_proj, "living-room");
    let mut liv = Editor::new(liv_proj, None);
    liv.preserve_room_ambient_from(&def);
    assert!(liv.project.ambient.pieces.is_empty());
    let liv_file = RoomAmbient::room_path_in(tmp.path(), "living-room");
    assert_eq!(liv.room_file.as_deref(), Some(liv_file.as_path()));
    liv.edit(|pr| {
        pr.outputs.push(demo_project().outputs[0].clone());
        pr.surfaces.push(demo_project().surfaces[0].clone());
    });
    liv.ambient_put(put_clock(&surf, "sofa-clock")).unwrap();
    liv.flush_disk_writer();
    assert_eq!(std::fs::read(&def_file).unwrap(), legacy_bytes);
    assert!(Editor::new(demo_project(), None).use_room_in(tmp.path(), "living-room"));
    std::fs::write(&liv_file, "bad = [[[").unwrap();
    let mut hurt = Editor::new(demo_project(), None);
    assert!(hurt.use_room_in(tmp.path(), "living-room"));
    assert_eq!(hurt.project.ambient.pieces[0].id, "sofa-clock");
    assert!(hurt.status.contains("living-room") && hurt.status.contains("damaged"));
    assert_eq!(std::fs::read(&def_file).unwrap(), legacy_bytes);

    let bad_dir = tempfile::tempdir().unwrap();
    let bad = bad_dir.path().join("ambient-room.toml");
    std::fs::write(&bad, [0_u8, 0xff, 0xfe]).unwrap();
    assert!(migrate_legacy_file(bad_dir.path()).is_err());
    assert_eq!(std::fs::read(&bad).unwrap(), [0_u8, 0xff, 0xfe]);
    assert!(!RoomAmbient::room_path_in(bad_dir.path(), DEFAULT_ROOM_ID).exists());
}

#[test]
fn opening_a_saved_show_never_silently_merges_and_room_switch_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let mut prev_proj = demo_project();
    write_room_id(&mut prev_proj, "bedroom");
    let mut prev = Editor::new(prev_proj, None);
    prev.use_room_in(tmp.path(), "bedroom");
    let surf = prev.project.surfaces[0].id.clone();
    prev.ambient_put(put_clock(&surf, "bed-clock")).unwrap();

    // Opening a saved show in a different room switches rooms cleanly and announces it.
    let mut living = demo_project();
    write_room_id(&mut living, "living-room");
    let living_path = tmp.path().join("living.lumap.toml");
    living.save(&living_path).unwrap();
    let living_bytes = std::fs::read(&living_path).unwrap();
    let mut opened_living = Editor::open(&living_path).unwrap();
    opened_living.preserve_room_ambient_from(&prev);
    assert!(!opened_living.dirty);
    assert!(opened_living.project.ambient.pieces.is_empty());
    assert_eq!(opened_living.status, room_switch_notice("living-room"));
    opened_living.save().unwrap();
    assert_eq!(std::fs::read(&living_path).unwrap(), living_bytes);

    // Opening a saved legacy show (no room id) does NOT silently merge prev's ambient scene.
    let plain = demo_project();
    let plain_path = tmp.path().join("plain.lumap.toml");
    plain.save(&plain_path).unwrap();
    let plain_bytes = std::fs::read(&plain_path).unwrap();
    let mut opened_plain = Editor::open(&plain_path).unwrap();
    let before_undo = opened_plain.history.undo_len();
    opened_plain.preserve_room_ambient_from(&prev);
    assert!(!opened_plain.dirty);
    assert!(opened_plain.project.ambient.pieces.is_empty());
    assert_eq!(opened_plain.status, room_merge_question("bedroom"));
    opened_plain.save().unwrap();
    assert_eq!(std::fs::read(&plain_path).unwrap(), plain_bytes);

    // Explicit opt-in merge runs as one undo step and reverts cleanly.
    let room = RoomAmbient::capture(&prev.project).unwrap();
    assert!(opened_plain.apply_room_merge(&room));
    assert_eq!(opened_plain.project.ambient.pieces.len(), 1);
    assert_eq!(opened_plain.history.undo_len(), before_undo + 1);
    assert!(opened_plain.undo());
    assert!(opened_plain.project.ambient.pieces.is_empty());
}
