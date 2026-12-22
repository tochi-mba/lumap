//! Rooms: each keeps its own ambient scene, driven the way the app's start and its File menu
//! drive the editor (`use_rooms`, then `adopt_services` and `preserve_room_ambient_from` for
//! New and Open, `make_room` and `enter_new_room` for *This is a new room*).
#![allow(clippy::unwrap_used)]

use super::ambient::{Content, Put};
use super::ambient_room::RoomAmbient;
use super::rooms::{scene_file, Room, FIRST_ROOM, NO_NAME};
use super::Editor;
use lumap_core::project::{demo_project, ClockFace, Project, SourceKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn clock(surface: &str, id: &str) -> Put {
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

/// lumap started with the demo, its rooms kept under `settings`, and a clock put on the wall.
fn started_with_a_clock(settings: &Path, id: &str) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.use_rooms(settings.join("rooms"));
    let wall = e.project.surfaces[0].id.clone();
    e.ambient_put(clock(&wall, id)).unwrap();
    e.ambient_settings(|a| a.enabled = true);
    e
}

/// File > New, as the app does it.
fn new_show(old: &mut Editor) -> Editor {
    let mut fresh = Editor::new(Project::default(), None);
    fresh.adopt_services(old);
    fresh.preserve_room_ambient_from(old);
    fresh
}

/// File > This is a new room, as the app does it.
fn new_room(old: &mut Editor, name: &str) -> Editor {
    let mut fresh = Editor::new(Project::default(), None);
    let room = old.make_room(name).unwrap();
    fresh.adopt_services(old);
    fresh.enter_new_room(&room);
    fresh
}

/// A room called `name` made and gone to with the show that is open.
fn begin(e: &mut Editor, name: &str) -> Room {
    let room = e.make_room(name).unwrap();
    e.enter_new_room(&room);
    room
}

/// File > Open, as the app does it.
fn open(old: &mut Editor, path: &Path) -> Editor {
    let mut opened = Editor::open(path).unwrap();
    opened.adopt_services(old);
    opened.preserve_room_ambient_from(old);
    opened
}

/// The id of the room `e` is in.
fn id(e: &Editor) -> String {
    e.room().unwrap().id.clone()
}

/// True for `name`, a hyphen and six letters or digits.
fn is_own(id: &str, name: &str) -> bool {
    let own = id
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('-'));
    own.is_some_and(|own| {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        own.len() == 6 && own.bytes().all(plain)
    })
}

/// Every file under `dir`, with what is in it.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            all.extend(files(&path));
        } else {
            all.insert(path.clone(), std::fs::read(path).unwrap());
        }
    }
    all
}

fn pieces(e: &Editor) -> Vec<&str> {
    let pieces = &e.project.ambient.pieces;
    pieces.iter().map(|p| p.id.as_str()).collect()
}

#[test]
fn the_bedroom_is_byte_for_byte_what_it_was_after_an_evening_in_the_living_room() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    // The bedroom: a clock on the wall, the show saved.
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    assert_eq!(bedroom.room().unwrap().name, FIRST_ROOM);
    let bedroom_show = tmp.path().join("bedroom.lumap.toml");
    bedroom.save_as(&bedroom_show).unwrap();
    assert_eq!(
        Project::load(&bedroom_show).unwrap().room.as_deref(),
        Some(id(&bedroom).as_str()),
        "a saved show names the room it was saved in"
    );
    let bedroom_file = scene_file(&rooms, &id(&bedroom));
    let bedroom_scene = std::fs::read(&bedroom_file).unwrap();
    let bedroom_show_bytes = std::fs::read(&bedroom_show).unwrap();

    // lumap is carried to the living room.
    let mut living = new_room(&mut bedroom, "Living room");
    assert_eq!(living.room().unwrap().name, "Living room");
    assert!(living.status.contains("Living room starts empty"));
    assert!(living.status.contains("My room keeps its scene"));
    assert!(pieces(&living).is_empty(), "nothing of the bedroom is here");
    assert!(living.project.outputs.is_empty() && living.project.surfaces.is_empty());
    // A projector, a wall and a clock of its own.
    living.edit(|p| {
        let demo = demo_project();
        p.outputs = demo.outputs;
        p.surfaces = demo.surfaces;
        p.sources = demo.sources;
    });
    let wall = living.project.surfaces[0].id.clone();
    living.ambient_put(clock(&wall, "sofa-clock")).unwrap();
    living.ambient_settings(|a| a.level = 0.5);
    let living_file = scene_file(&rooms, &id(&living));
    let kept = RoomAmbient::load_from_path(&living_file).unwrap();
    assert_eq!(kept.ambient.pieces[0].id, "sofa-clock");
    assert_eq!(
        std::fs::read(&bedroom_file).unwrap(),
        bedroom_scene,
        "an edit in the living room wrote the bedroom's file"
    );
    let living_show = tmp.path().join("living.lumap.toml");
    living.save_as(&living_show).unwrap();
    // A new show there stays in the living room.
    let mut second = new_show(&mut living);
    assert_eq!(second.room().unwrap().name, "Living room");
    assert_eq!(pieces(&second), ["sofa-clock"]);

    // Back in the bedroom, the bedroom's show is opened.
    let mut back = open(&mut second, &bedroom_show);
    assert_eq!(back.room().unwrap().name, FIRST_ROOM);
    assert_eq!(pieces(&back), ["bedside-clock"]);
    assert!(!back.dirty, "opening it changed nothing");
    assert_eq!(
        back.status,
        "This show is in My room. Its own ambient scene is back."
    );
    assert_eq!(std::fs::read(&bedroom_file).unwrap(), bedroom_scene);
    assert_eq!(std::fs::read(&bedroom_show).unwrap(), bedroom_show_bytes);
    let opened = back.project.clone();
    assert_eq!(opened, Project::load(&bedroom_show).unwrap());
    back.save().unwrap();
    assert_eq!(
        std::fs::read(&bedroom_show).unwrap(),
        bedroom_show_bytes,
        "saving what was opened writes what was there"
    );
    // And an edit there is the bedroom's, not the living room's.
    let living_scene = std::fs::read(&living_file).unwrap();
    back.ambient_settings(|a| a.level = 0.25);
    assert_ne!(std::fs::read(&bedroom_file).unwrap(), bedroom_scene);
    assert_eq!(std::fs::read(&living_file).unwrap(), living_scene);

    // The next start with the living room's show is in the living room.
    let mut again = Editor::open(&living_show).unwrap();
    again.use_rooms(rooms);
    assert_eq!(again.room().unwrap().name, "Living room");
    assert_eq!(pieces(&again), ["sofa-clock"]);
    let names: Vec<String> = again.known_rooms().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Living room", FIRST_ROOM]);
}

#[test]
fn the_single_room_file_of_an_older_lumap_becomes_the_first_room_and_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("ambient-room.toml");
    // What lumap kept before rooms: one file beside the settings, and its last good copy.
    let mut before = Editor::new(demo_project(), None);
    before.use_room_file(old.clone());
    let wall = before.project.surfaces[0].id.clone();
    before.ambient_put(clock(&wall, "hall-clock")).unwrap();
    assert!(Editor::new(demo_project(), None).use_room_file(old.clone()));
    let bytes = std::fs::read(&old).unwrap();
    assert!(tmp.path().join("ambient-room.last.toml").is_file());

    let rooms = tmp.path().join("rooms");
    let mut now = Editor::new(demo_project(), None);
    assert!(now.use_rooms(rooms.clone()), "the scene is taken in");
    assert_eq!(pieces(&now), ["hall-clock"]);
    assert_eq!(now.room().unwrap().name, FIRST_ROOM);
    assert!(is_own(&id(&now), "my-room"), "{}", id(&now));
    let moved = scene_file(&rooms, &id(&now));
    assert_eq!(now.room_file.as_deref(), Some(moved.as_path()));
    assert_eq!(std::fs::read(&moved).unwrap(), bytes);
    assert!(moved.with_extension("last.toml").is_file());
    let copy = tmp.path().join("ambient-room.before-rooms.toml");
    assert_eq!(std::fs::read(&copy).unwrap(), bytes, "the old file is kept");
    assert!(!old.exists(), "and no longer passes for the room");

    // Once: the next start reads the room and says nothing of the move.
    now.ambient_settings(|a| a.level = 0.5);
    let mut next = Editor::new(demo_project(), None);
    assert!(next.use_rooms(rooms.clone()));
    assert!((next.project.ambient.level - 0.5).abs() < 1e-9);
    assert!(!next.status.contains("older lumap"), "{}", next.status);

    // An older lumap run after it finds no file, and writes one of its own.
    let kept = std::fs::read(&moved).unwrap();
    let theirs = b"[ambient]\nenabled = true\n";
    std::fs::write(&old, theirs).unwrap();
    let mut back = Editor::new(demo_project(), None);
    assert!(back.use_rooms(rooms));
    assert!((back.project.ambient.level - 0.5).abs() < 1e-9);
    assert_eq!(std::fs::read(&moved).unwrap(), kept, "the room stays");
    assert_eq!(std::fs::read(&copy).unwrap(), bytes, "so does the original");
    let second = tmp.path().join("ambient-room.before-rooms-2.toml");
    assert_eq!(std::fs::read(&second).unwrap(), theirs);
    assert!(!old.exists());
    assert!(back.status.contains("older lumap"), "{}", back.status);
    assert!(back.status.contains("before-rooms-2"), "{}", back.status);
    assert_eq!(back.known_rooms().len(), 1);
    // And again: every one of them is kept, under the next number.
    let third = b"[ambient]\nenabled = false\n";
    std::fs::write(&old, third).unwrap();
    assert!(Editor::new(demo_project(), None).use_rooms(tmp.path().join("rooms")));
    let aside = tmp.path().join("ambient-room.before-rooms-3.toml");
    assert_eq!(std::fs::read(&aside).unwrap(), third);
    assert_eq!(std::fs::read(&second).unwrap(), theirs);
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
}

#[test]
fn a_damaged_old_file_is_kept_and_the_last_good_scene_comes_into_the_room() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("ambient-room.toml");
    let mut before = Editor::new(demo_project(), None);
    before.use_room_file(old.clone());
    let wall = before.project.surfaces[0].id.clone();
    before.ambient_put(clock(&wall, "hall-clock")).unwrap();
    assert!(Editor::new(demo_project(), None).use_room_file(old.clone()));
    let torn = [0_u8, 0xff, 0xfe, 0];
    std::fs::write(&old, torn).unwrap();

    let mut now = Editor::new(demo_project(), None);
    assert!(now.use_rooms(tmp.path().join("rooms")));
    assert_eq!(pieces(&now), ["hall-clock"]);
    assert!(now.status.contains("damaged"), "{}", now.status);
    let kept = tmp.path().join("ambient-room.before-rooms.toml");
    assert_eq!(std::fs::read(kept).unwrap(), torn);
}

#[test]
fn a_damaged_file_of_a_room_come_to_unread_is_not_written_over() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    let file = scene_file(&rooms, &id(&bedroom));
    let bedroom_room = id(&bedroom);
    let mut attic = new_room(&mut bedroom, "Attic");
    let torn = [0_u8, 0xff, 0xfe, 0];
    std::fs::write(&file, torn).unwrap();
    // A playlist's next show goes through `adopt_services` only: the room's file is not read.
    let mut show = demo_project();
    show.room = Some(bedroom_room);
    let mut next = Editor::new(show, None);
    next.adopt_services(&mut attic);
    assert_eq!(next.room_file.as_deref(), Some(file.as_path()));
    next.ambient_settings(|a| a.enabled = true);
    let aside = file.with_extension("unreadable.toml");
    assert_eq!(std::fs::read(aside).unwrap(), torn);
    assert!(RoomAmbient::load_from_path(&file).unwrap().ambient.enabled);
}

#[test]
fn undoing_the_choice_of_a_room_takes_it_back_and_writes_no_file() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    let my_room = id(&bedroom);
    new_room(&mut bedroom, "Attic");
    let scenes = |dir: &Path| {
        let mut all = files(dir);
        all.retain(|path, _| path.ends_with("ambient-room.toml"));
        all
    };
    let before = scenes(&rooms);
    // One from a friend, and one from before rooms; neither has a scene of its own.
    for room in [Some("garage-7f3k2a".to_string()), None] {
        let path = tmp.path().join("show.lumap.toml");
        let mut show = demo_project();
        show.room.clone_from(&room);
        show.save(&path).unwrap();
        let mut e = Editor::open(&path).unwrap();
        e.adopt_services(&mut bedroom);
        assert!(e.rooms.waits, "{room:?}");
        let steps = e.history.undo_len();
        assert!(e.put_show_in(&my_room));
        assert_eq!(e.history.undo_len(), steps + 1, "{room:?}");
        assert_eq!(pieces(&e), ["bedside-clock"], "{room:?}");
        assert_eq!(scenes(&rooms), before, "{room:?}: the choice wrote a room");
        assert!(e.undo());
        assert_eq!(e.project.room, room);
        assert!(pieces(&e).is_empty(), "{room:?}");
        assert!(e.rooms.waits && e.room_file.is_none(), "{room:?}");
        e.ambient_settings(|a| a.enabled = true);
        assert_eq!(
            scenes(&rooms),
            before,
            "{room:?}: undone, and still written"
        );
    }
}

#[test]
fn a_move_the_power_cut_short_is_finished_at_the_next_start() {
    /// What was done of the move before the power went.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Done {
        Folder,
        PartOfTheCopy,
        Scene,
        FilesBeside,
        Renamed,
        /// Not a power cut: the old file could not be renamed (Windows, a program holding it).
        SceneAndList,
    }
    for done in [
        Done::Folder,
        Done::PartOfTheCopy,
        Done::Scene,
        Done::FilesBeside,
        Done::Renamed,
        Done::SceneAndList,
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("ambient-room.toml");
        let mut before = Editor::new(demo_project(), None);
        before.use_room_file(old.clone());
        let wall = before.project.surfaces[0].id.clone();
        before.ambient_put(clock(&wall, "hall-clock")).unwrap();
        let bytes = std::fs::read(&old).unwrap();
        std::fs::write(tmp.path().join("ambient-override.toml"), "why = \"x\"\n").unwrap();

        let rooms = tmp.path().join("rooms");
        let scene = scene_file(&rooms, "my-room-7f3k2a");
        std::fs::create_dir_all(rooms.join("my-room-7f3k2a")).unwrap();
        match done {
            Done::Folder => {}
            Done::PartOfTheCopy => {
                let part = scene.with_file_name(".ambient-room.toml.1.tmp");
                std::fs::write(part, &bytes[..bytes.len() / 2]).unwrap();
            }
            _ => std::fs::write(&scene, &bytes).unwrap(),
        }
        if matches!(done, Done::FilesBeside | Done::Renamed) {
            let beside = scene.with_file_name("ambient-override.toml");
            std::fs::write(beside, "why = \"x\"\n").unwrap();
        }
        if done == Done::Renamed {
            std::fs::rename(&old, tmp.path().join("ambient-room.before-rooms.toml")).unwrap();
        }
        if done == Done::SceneAndList {
            let list = "here = \"my-room-7f3k2a\"\n\n[[room]]\nid = \"my-room-7f3k2a\"\n\
                        name = \"My room\"\n";
            std::fs::write(rooms.join("rooms.toml"), list).unwrap();
        }

        let mut e = Editor::new(demo_project(), None);
        assert!(e.use_rooms(rooms.clone()), "{done:?}");
        assert_eq!(pieces(&e), ["hall-clock"], "{done:?}");
        assert_eq!(e.room().unwrap().name, FIRST_ROOM, "{done:?}");
        assert_eq!(std::fs::read(&scene).unwrap(), bytes, "{done:?}");
        let kept = tmp.path().join("ambient-room.before-rooms.toml");
        assert_eq!(std::fs::read(kept).unwrap(), bytes, "{done:?}");
        assert!(!old.exists(), "{done:?}");
        assert!(scene.with_file_name("ambient-override.toml").is_file());
        assert_eq!(id(&e), "my-room-7f3k2a", "{done:?}: the room already begun");
        assert_eq!(e.known_rooms().len(), 1, "{done:?}");
        assert!(!e.status.contains("older lumap"), "{done:?}: {}", e.status);
    }
}

#[test]
fn a_show_that_names_no_room_writes_no_rooms_file_until_it_is_saved_here() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    // A show of the bedroom from before rooms, with a scene of its own.
    let old_show = tmp.path().join("old.lumap.toml");
    let mut old = Editor::new(demo_project(), None);
    let wall = old.project.surfaces[0].id.clone();
    old.ambient_put(clock(&wall, "old-clock")).unwrap();
    old.project.save(&old_show).unwrap();

    // With one room there is no other it could be of: it joins it, as ever.
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    let bedroom_file = scene_file(&rooms, &id(&bedroom));
    let bedroom_scene = std::fs::read(&bedroom_file).unwrap();
    let mut only = open(&mut bedroom, &old_show);
    assert!(!only.rooms.waits);
    assert_eq!(only.room_file, Some(bedroom_file.clone()));

    // Opened in the living room, it might be the bedroom's.
    let mut living = new_room(&mut only, "Living room");
    living.edit(|p| {
        *p = Project {
            room: p.room.clone(),
            ..demo_project()
        }
    });
    living.ambient_put(clock(&wall, "sofa-clock")).unwrap();
    let living_file = scene_file(&rooms, &id(&living));
    let living_scene = std::fs::read(&living_file).unwrap();
    let mut opened = open(&mut living, &old_show);
    assert_eq!(pieces(&opened), ["old-clock"]);
    assert!(
        opened.status.contains("names no room yet") && opened.status.contains("Living room"),
        "{}",
        opened.status
    );
    opened.ambient_settings(|a| a.level = 0.5);
    assert_eq!(std::fs::read(&living_file).unwrap(), living_scene);
    assert_eq!(std::fs::read(&bedroom_file).unwrap(), bedroom_scene);
    // A new show after it is the living room's, with the living room's scene.
    let next = new_show(&mut opened);
    assert_eq!(pieces(&next), ["sofa-clock"]);
    assert_eq!(next.room_file, Some(living_file.clone()));
    // The same at the app's start.
    let mut started = Editor::open(&old_show).unwrap();
    started.use_rooms(rooms.clone());
    assert!(started.status.contains("names no room yet"));
    started.ambient_settings(|a| a.level = 0.25);
    assert_eq!(std::fs::read(&living_file).unwrap(), living_scene);
    // Saved here, it is this room's and its changes are kept.
    started.save().unwrap();
    assert_eq!(started.project.room, Some(id(&living)));
    started.ambient_settings(|a| a.level = 0.75);
    let kept = RoomAmbient::load_from_path(&living_file).unwrap();
    assert_eq!(kept.ambient.pieces[0].id, "old-clock");
}

#[test]
fn what_brings_another_rooms_show_back_goes_to_that_rooms_file() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    let bedroom_file = scene_file(&rooms, &id(&bedroom));
    let bedroom_scene = std::fs::read(&bedroom_file).unwrap();
    let mut living = new_room(&mut bedroom, "Living room");
    living.edit(|p| {
        *p = Project {
            room: p.room.clone(),
            ..demo_project()
        }
    });
    let wall = living.project.surfaces[0].id.clone();
    living.ambient_put(clock(&wall, "sofa-clock")).unwrap();
    // The living room's draft, offered at a start that is in the bedroom.
    let draft = tmp.path().join("draft.lumap.toml");
    living.project.save(&draft).unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.project.room = Some(id(&bedroom));
    e.use_rooms(rooms.clone());
    assert_eq!(e.room().unwrap().name, FIRST_ROOM);
    e.recovery = Some(draft);
    assert!(e.recover());
    assert_eq!(e.room().unwrap().name, "Living room");
    e.ambient_settings(|a| a.level = 0.5);
    assert_eq!(std::fs::read(&bedroom_file).unwrap(), bedroom_scene);
    let kept = RoomAmbient::load_from_path(&scene_file(&rooms, &id(&living))).unwrap();
    assert!((kept.ambient.level - 0.5).abs() < 1e-9);
}

#[test]
fn a_room_that_cannot_be_made_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let e = started_with_a_clock(tmp.path(), "bedside-clock");
    // A folder where the list of rooms should be: the new room cannot be written down.
    let list = tmp.path().join("rooms/rooms.toml");
    std::fs::remove_file(&list).unwrap();
    std::fs::create_dir(&list).unwrap();
    let before = files(&tmp.path().join("rooms"));
    let why = e.make_room("Den").unwrap_err();
    assert!(why.contains("could not be kept"), "{why}");
    assert_eq!(e.room().unwrap().name, FIRST_ROOM);
    assert_eq!(files(&tmp.path().join("rooms")), before);
    assert_eq!(e.known_rooms().len(), 1, "no folder of it is left");
}

#[test]
fn two_computers_never_give_two_rooms_the_same_id() {
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut ids = Vec::new();
    for settings in [&mine, &theirs] {
        let mut e = Editor::new(demo_project(), None);
        e.use_rooms(settings.path().join("rooms"));
        assert!(is_own(&id(&e), "my-room"), "{}", id(&e));
        ids.push(id(&e));
        // The next start is in the same room.
        let mut next = Editor::new(demo_project(), None);
        next.use_rooms(settings.path().join("rooms"));
        assert_eq!(id(&next), id(&e));
    }
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn a_friends_show_writes_no_room_of_this_computer_until_one_is_chosen() {
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let rooms = mine.path().join("rooms");
    let show = mine.path().join("friend.lumap.toml");
    let mut friend = started_with_a_clock(theirs.path(), "friend-clock");
    friend.save_as(&show).unwrap();
    let their_room = id(&friend);

    let mut bedroom = started_with_a_clock(mine.path(), "bedside-clock");
    let my_room = id(&bedroom);
    let before = files(&rooms);
    let mut opened = open(&mut bedroom, &show);
    assert!(opened.rooms.waits);
    assert_eq!(opened.room_file, None);
    assert_eq!(pieces(&opened), ["friend-clock"]);
    assert!(!opened.dirty);
    assert!(
        opened.status.contains("does not know")
            && opened.status.contains("Menu > Put this show in My room"),
        "{}",
        opened.status
    );
    // Neither a change nor a save is the choice: the show keeps its friend's room.
    opened.ambient_settings(|a| a.level = 0.5);
    opened.save().unwrap();
    opened.ambient_settings(|a| a.level = 0.6);
    assert_eq!(opened.project.room.as_deref(), Some(their_room.as_str()));
    assert_eq!(files(&rooms), before);
    // One with no scene of its own takes nothing of this computer's room.
    let bare = mine.path().join("bare.lumap.toml");
    let mut project = demo_project();
    project.room = Some(their_room.clone());
    project.save(&bare).unwrap();
    let bare = open(&mut opened, &bare);
    assert!(pieces(&bare).is_empty() && !bare.dirty);
    assert_eq!(files(&rooms), before);

    // The same at the app's start.
    let mut started = Editor::open(&show).unwrap();
    assert!(!started.use_rooms(rooms.clone()));
    assert!(started.status.contains("does not know"));
    started.ambient_settings(|a| a.level = 0.4);
    assert_eq!(files(&rooms), before);
    // A new show after it is in this computer's room, with that room's scene.
    let fresh = new_show(&mut started);
    assert_eq!(pieces(&fresh), ["bedside-clock"]);
    assert_eq!(fresh.room_file, Some(scene_file(&rooms, &my_room)));

    // The choice: only a room there is, and then its file is written.
    let mut chosen = Editor::open(&show).unwrap();
    chosen.use_rooms(rooms.clone());
    assert!(!chosen.put_show_in(&their_room));
    assert!(!chosen.put_show_in("../elsewhere"));
    assert!(chosen.put_show_in(&my_room));
    assert!(chosen.dirty && !chosen.rooms.waits);
    assert_eq!(chosen.project.room.as_deref(), Some(my_room.as_str()));
    chosen.ambient_settings(|a| a.level = 0.3);
    let kept = RoomAmbient::load_from_path(&scene_file(&rooms, &my_room)).unwrap();
    assert_eq!(kept.ambient.pieces[0].id, "friend-clock");
}

#[test]
fn an_old_file_that_cannot_be_moved_stays_the_room_and_is_tried_again() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("ambient-room.toml");
    let mut before = Editor::new(demo_project(), None);
    before.use_room_file(old.clone());
    let wall = before.project.surfaces[0].id.clone();
    before.ambient_put(clock(&wall, "hall-clock")).unwrap();
    let bytes = std::fs::read(&old).unwrap();
    // A file where the rooms folder should be: no folder can be made.
    let rooms = tmp.path().join("rooms");
    std::fs::write(&rooms, "in the way").unwrap();
    let mut e = Editor::new(demo_project(), None);
    assert!(e.use_rooms(rooms.clone()));
    assert_eq!(pieces(&e), ["hall-clock"]);
    assert!(e.status.contains("could not be moved"), "{}", e.status);
    assert_eq!(e.room_file.as_deref(), Some(old.as_path()));
    assert_eq!(e.room(), None);
    assert_eq!(std::fs::read(&old).unwrap(), bytes);
    // With the way clear, the next start moves it.
    std::fs::remove_file(&rooms).unwrap();
    let mut next = Editor::new(demo_project(), None);
    assert!(next.use_rooms(rooms.clone()));
    assert_eq!(
        std::fs::read(scene_file(&rooms, &id(&next))).unwrap(),
        bytes
    );
}

#[test]
fn a_show_that_takes_the_rooms_scene_in_is_marked_unsaved_and_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    // A show of this room saved before the room had a scene.
    let bare = tmp.path().join("bare.lumap.toml");
    let mut plain = Editor::new(demo_project(), None);
    plain.use_rooms(tmp.path().join("rooms"));
    plain.save_as(&bare).unwrap();
    let bytes = std::fs::read(&bare).unwrap();
    let mut room = started_with_a_clock(tmp.path(), "hall-clock");

    let mut opened = open(&mut room, &bare);
    assert_eq!(pieces(&opened), ["hall-clock"]);
    assert!(opened.dirty, "the show holds what its file does not");
    assert_eq!(
        opened.status,
        "My room's ambient scene was added to this show, which now has unsaved changes."
    );
    assert_eq!(
        std::fs::read(&bare).unwrap(),
        bytes,
        "the file is as it was"
    );

    // The same at start, with the scene read from the room's file.
    let mut started = Editor::open(&bare).unwrap();
    assert!(started.use_rooms(tmp.path().join("rooms")));
    assert!(started.dirty);
    assert!(started.status.contains("unsaved changes"));
    // A show with no file yet has nothing to differ from.
    let mut untitled = new_show(&mut opened);
    assert_eq!(pieces(&untitled), ["hall-clock"]);
    assert!(!untitled.dirty);
    // What opening the show said is kept, and this said after it.
    let mut offered = Editor::open(&bare).unwrap();
    offered.recovery = Some(PathBuf::from("draft"));
    offered.status = "autosave found.".into();
    offered.adopt_services(&mut untitled);
    offered.preserve_room_ambient_from(&untitled);
    assert!(offered.dirty);
    assert!(
        offered.status.starts_with("autosave found. My room's"),
        "{}",
        offered.status
    );
}

#[test]
fn a_show_from_another_room_takes_nothing_of_the_room_that_was_open() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    // A show of the bedroom and one of the attic, neither with a scene of its own.
    let mut bedroom = started_with_a_clock(tmp.path(), "bedside-clock");
    let mut there = new_room(&mut bedroom, "Attic");
    let attic_room = id(&there);
    let show_in = |file: &str, room: String| {
        let path = tmp.path().join(file);
        let mut show = demo_project();
        show.room = Some(room);
        show.save(&path).unwrap();
        path
    };
    let attic_show = show_in("attic.lumap.toml", attic_room.clone());
    let bedroom_show = show_in("bedroom.lumap.toml", id(&bedroom));
    let bytes = std::fs::read(&attic_show).unwrap();

    let mut bedroom = open(&mut there, &bedroom_show);
    assert_eq!(pieces(&bedroom), ["bedside-clock"]);
    let mut opened = open(&mut bedroom, &attic_show);
    assert_eq!(opened.room().unwrap().name, "Attic");
    assert!(pieces(&opened).is_empty(), "the bedroom's clock came along");
    assert!(!opened.dirty);
    assert_eq!(opened.status, "This show is in Attic.");
    assert_eq!(opened.room_file, Some(scene_file(&rooms, &attic_room)));
    assert_eq!(std::fs::read(&attic_show).unwrap(), bytes);
    // The attic's own scene, once it has one, comes back with it and is said.
    let wall = opened.project.surfaces[0].id.clone();
    opened.ambient_put(clock(&wall, "attic-clock")).unwrap();
    let mut bedroom = open(&mut opened, &bedroom_show);
    assert_eq!(pieces(&bedroom), ["bedside-clock"]);
    assert!(bedroom
        .status
        .starts_with("This show is in My room. My room's ambient scene"));
    let again = open(&mut bedroom, &attic_show);
    assert_eq!(pieces(&again), ["attic-clock"]);
    assert!(again.dirty);
    assert_eq!(
        again.status,
        "This show is in Attic. Attic's ambient scene was added to this show, which now has \
         unsaved changes."
    );
}

#[test]
fn a_show_file_cannot_name_a_folder_outside_the_rooms() {
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("settings").join("rooms");
    let long = "a".repeat(65);
    let bad = [
        "../../elsewhere",
        "/tmp/x",
        "Has Spaces",
        "",
        "a/b",
        "..",
        ".",
        "a\\b",
        "..\\..\\elsewhere",
        "C:",
        "c:\\elsewhere",
        "\\\\server\\share",
        // Names Windows keeps for devices, on every computer, and what it would drop or read
        // as the same folder.
        "con",
        "CON",
        "prn",
        "aux",
        "nul",
        "nul.txt",
        "com1",
        "lpt1",
        "lpt9.toml",
        "den.",
        "den ",
        "Den",
        "-den",
        "my-room/",
        "my-room\0",
        // Letters that only look like plain ones (a Cyrillic o), and a superscript one.
        "my-r\u{43e}om",
        "com\u{b9}",
        long.as_str(),
    ];
    let mut first = Editor::new(demo_project(), None);
    first.use_rooms(rooms.clone());
    let room = id(&first);
    for (n, bad) in bad.into_iter().enumerate() {
        let mut show = demo_project();
        show.room = Some(bad.into());
        let mut e = Editor::new(show, None);
        e.use_rooms(rooms.clone());
        assert_eq!(id(&e), room, "{bad}");
        e.ambient_settings(|a| a.enabled = true);
        assert!(scene_file(&rooms, &room).is_file());
        // And as a show opened later.
        let mut next = Editor::new(Project::default(), None);
        next.project.room = Some(bad.into());
        next.adopt_services(&mut e);
        next.preserve_room_ambient_from(&e);
        assert_eq!(id(&next), room, "{bad}");
        // Saving it puts the name right.
        let file = tmp.path().join(format!("settings/odd-{n}.lumap.toml"));
        next.save_as(&file).unwrap();
        let saved = Project::load(&file).unwrap();
        assert_eq!(saved.room.as_deref(), Some(room.as_str()), "{bad}");
    }
    assert_eq!(first.known_rooms().len(), 1);
    let made: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().flatten().collect();
    assert_eq!(made.len(), 1, "only the settings folder: {made:?}");
    assert!(!tmp.path().join("elsewhere").exists());
}

#[test]
fn a_new_room_needs_a_name_of_its_own_and_waits_for_the_show_to_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    assert_eq!(
        e.room_name_problem("Den"),
        None,
        "no rooms kept, no opinion"
    );
    assert!(e.make_room("Den").is_err());
    e.use_rooms(tmp.path().join("rooms"));
    assert_eq!(e.room_name_problem("  ").as_deref(), Some(NO_NAME));
    assert_eq!(
        e.room_name_problem(" my ROOM ").as_deref(),
        Some("There is already a room called My room.")
    );
    assert_eq!(e.make_room("").unwrap_err(), NO_NAME);
    e.show_mode = true;
    assert!(e.make_room("Den").unwrap_err().contains("Stop the show"));
    assert_eq!(e.room().unwrap().name, FIRST_ROOM);
    e.show_mode = false;
    // Names that make the same folder name get folders of their own.
    let living = begin(&mut e, " Living room ").id;
    let other = begin(&mut e, "Living-Room!").id;
    assert!(is_own(&living, "living-room") && is_own(&other, "living-room"));
    assert_ne!(living, other);
    let dots = begin(&mut e, "...").id;
    assert!(is_own(&dots, "room"), "{dots}");
    assert_eq!(e.project.room, Some(dots));
    assert_eq!(e.known_rooms().len(), 4);
    assert_eq!(e.known_rooms()[0].name, "...");
    // A device's name on Windows and a very long name make folders that are found again.
    assert!(is_own(&begin(&mut e, "Con").id, "con"));
    let long = format!("{} hall", "a".repeat(47));
    for name in [long.clone(), format!("{long} two")] {
        let room = begin(&mut e, &name);
        assert_eq!(e.known_rooms()[0], room);
    }
    assert_eq!(e.known_rooms().len(), 7);
    // A list of rooms that was lost loses names, never rooms.
    let den = begin(&mut e, "Den (upstairs)").id;
    e.ambient_settings(|a| a.enabled = true);
    std::fs::write(tmp.path().join("rooms/rooms.toml"), [0xff, 0xfe]).unwrap();
    let mut next = Editor::new(demo_project(), None);
    next.project.room = Some(den);
    assert!(next.use_rooms(tmp.path().join("rooms")));
    assert_eq!(next.room().unwrap().name, "Den upstairs");
    assert_eq!(next.known_rooms().len(), 8);
}
