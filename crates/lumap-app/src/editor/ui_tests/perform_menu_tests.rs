//! Right-click menus in Perform and Interactive: a cue card's quick fade, follow-on, duplicate
//! and delete, the empty cue list, a song of the music, a show of the setlist, a mapped MIDI
//! control, a camera zone, the controller card (the role of the pad it is opened on) and the
//! companion's face.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::panels::steps::{
    companion_menu, control_menus, controller_menu, cue_menu, music_menus,
};
use egui_kittest::kittest::NodeT;
use lumap_core::haptics::{ControllerRole, LampChoice, LampTile};
use lumap_core::midimap::{MidiKey, MidiMode};
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Right-clicks the centre of the node called `label`, scrolled into view.
fn menu_on(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(6);
    let at = h.get_by_label(label).rect().center();
    right_click_at(h, at);
}

#[test]
fn a_cue_cards_menu_sets_a_quick_fade_follows_on_duplicates_and_deletes() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    h.state_mut().editor.store_cue("opening", 0.5);
    h.state_mut().editor.store_cue("finale", 0.5);
    h.state_mut().editor.selected_cue = None;
    settle(&mut h);

    menu_on(&mut h, "opening");
    item(&mut h, cue_menu::QUICK_FADE);
    item(&mut h, &cue_menu::fade_item(2.0));
    let fade = h.state().editor.project.cues[0].fade_seconds;
    assert!((fade - 2.0).abs() < 1e-9, "{fade}");

    menu_on(&mut h, "opening");
    item(&mut h, cue_menu::QUICK_FADE);
    item(&mut h, &cue_menu::fade_item(0.0));
    assert!(h.state().editor.project.cues[0].fade_seconds.abs() < 1e-9);

    menu_on(&mut h, "opening");
    item(&mut h, cue_menu::WAIT);
    assert!(h.state().editor.project.cues[0].follow_seconds.is_some());
    assert!(h.state().editor.cue_goes_on(0), "it waited, and no longer");

    menu_on(&mut h, "opening");
    item(&mut h, cue_menu::DUPLICATE);
    assert_eq!(h.state().editor.project.cues.len(), 3);
    assert_eq!(h.state().editor.project.cues[1].name, "opening copy");
    assert_eq!(h.state().editor.project.cues[1].id, "opening-2");

    h.state_mut().editor.selected_cue = None;
    settle(&mut h);
    menu_on(&mut h, "opening copy");
    item(&mut h, cue_menu::DELETE);
    assert_eq!(h.state().editor.project.cues.len(), 2);
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.cues.len(), 3);
}

#[test]
fn the_empty_cue_lists_menu_captures_the_live_look() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    menu_on(&mut h, "No cues yet");
    assert!(h.query_by_label(cue_menu::MAKE).is_some());
    item(&mut h, cue_menu::CAPTURE);
    assert_eq!(h.state().editor.project.cues.len(), 1);
}

/// A file as the window system hands it over when it is dropped.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("not read in tests".into())
    }
}

/// The demo with a fake player and ear, and two songs dropped on the window the way a person
/// adds them (each a minute long).
fn with_songs() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    h.state_mut().editor.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    for name in ["intro.mp3", "outro.mp3"] {
        h.input_mut()
            .dropped_files
            .push(Arc::new(Dropped(PathBuf::from(name))));
    }
    h.step();
    let deadline = Instant::now() + Duration::from_secs(20);
    settle(&mut h);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    settle(&mut h);
    assert_eq!(h.state().editor.project.soundtrack.tracks.len(), 2);
    h
}

fn song_labels(h: &Harness<'static, LumapApp>) -> Vec<String> {
    h.state()
        .editor
        .project
        .soundtrack
        .tracks
        .iter()
        .map(lumap_core::soundtrack::Track::label)
        .collect()
}

#[test]
fn a_songs_menu_moves_removes_and_plays_from_it() {
    let _settings = settings_guard();
    let mut h = with_songs();

    menu_on(&mut h, "intro");
    // Not heard yet: the tempo waits for the show maker, and says so.
    assert!(h.query_by_label(music_menus::HALVE).is_some());
    item(&mut h, music_menus::SONG_DOWN);
    assert_eq!(song_labels(&h), ["outro", "intro"]);

    menu_on(&mut h, "intro");
    item(&mut h, music_menus::REMOVE_SONG);
    assert_eq!(song_labels(&h), ["outro"]);
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(song_labels(&h), ["outro", "intro"]);

    assert!(!h.state().editor.jukebox.playing());
    menu_on(&mut h, "intro");
    item(&mut h, music_menus::PLAY_FROM);
    assert!(h.state().editor.jukebox.playing());
    let now = h.state().editor.sources.time();
    let at = h.state().editor.jukebox.position(now).unwrap();
    assert!(at >= 29.0, "from the second song, not the start: {at}");
}

#[test]
fn a_songs_menu_listens_to_that_song_alone_again() {
    let _settings = settings_guard();
    let mut h = with_songs();
    menu_on(&mut h, "outro");
    item(&mut h, music_menus::LISTEN_ONE);
    let deadline = Instant::now() + Duration::from_secs(20);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    settle(&mut h);
    // Nothing was kept of either song yet, so both were heard and kept.
    assert!(h.state().editor.song_beat(0).is_some());
    assert!(h.state().editor.song_beat(1).is_some());
}

/// Runs frames until the show maker has finished listening.
fn wait_for_maker(h: &mut Harness<'static, LumapApp>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    settle(h);
}

#[test]
fn a_songs_menu_rebuilds_the_cues_of_that_song_alone() {
    use lumap_core::cues::start_times;
    let _settings = settings_guard();
    let mut h = with_songs();
    // No show made yet: the item is greyed out.
    menu_on(&mut h, "outro");
    let node = h
        .get_all_by_label(music_menus::REBUILD_SONG)
        .last()
        .unwrap();
    assert!(node.accesskit_node().is_disabled());
    item(&mut h, music_menus::LISTEN);
    wait_for_maker(&mut h);
    assert!(h.state().editor.has_made_show());
    assert_eq!(h.state().editor.rebuild_song_blocked(1), None);

    // A hand edit in the first song, and a made cue of the second song changed by hand.
    let second = h.state().editor.project.soundtrack.segments()[1].start;
    let times = start_times(&h.state().editor.project.cues);
    let k = times.iter().position(|t| *t > second + 0.5).unwrap();
    h.state_mut().editor.edit(|p| {
        p.cues[0].fade_seconds = 7.5;
        p.cues[k].name = "Edited".into();
    });
    settle(&mut h);
    let steps = h.state().editor.history.undo_len();

    menu_on(&mut h, "outro");
    item(&mut h, music_menus::REBUILD_SONG);
    let cues = &h.state().editor.project.cues;
    assert!(
        (cues[0].fade_seconds - 7.5).abs() < 1e-9,
        "the first song is yours"
    );
    assert!(
        cues.iter().all(|c| c.name != "Edited"),
        "the second is made again"
    );
    assert_eq!(
        h.state().editor.history.undo_len(),
        steps + 1,
        "one undo step"
    );
    assert!(h.state_mut().editor.undo());
    assert!(h
        .state()
        .editor
        .project
        .cues
        .iter()
        .any(|c| c.name == "Edited"));

    // While the show is live it says why it will not.
    h.state_mut().editor.show_mode = true;
    let why = h.state().editor.rebuild_song_blocked(1).unwrap();
    assert!(why.contains("locked live"), "{why}");
}

#[test]
fn a_setlist_shows_menu_moves_records_and_removes_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    for path in ["first.lumap.toml", "second.lumap.toml"] {
        h.state_mut()
            .panels
            .playlist
            .playlist
            .add_entry(lumap_core::playlist::PlaylistEntry::new(path));
    }
    settle(&mut h);
    let paths = |h: &Harness<'static, LumapApp>| -> Vec<String> {
        h.state()
            .panels
            .playlist
            .playlist
            .entries
            .iter()
            .map(|e| e.path.clone())
            .collect()
    };

    menu_on(&mut h, "1. first");
    item(&mut h, music_menus::SHOW_LATER);
    assert_eq!(paths(&h), ["second.lumap.toml", "first.lumap.toml"]);

    menu_on(&mut h, "1. second");
    item(&mut h, music_menus::RECORD_IT);
    assert!(h.state().panels.playlist.playlist.entries[0].record);

    // With recording set to Never a tick would do nothing: the card says why it cannot be set.
    assert!(h.query_by_label(music_menus::RECORDING_OFF).is_none());
    h.state_mut().settings.record_policy = crate::settings::RecordPolicy::Off;
    settle(&mut h);
    assert!(h.query_by_label(music_menus::RECORDING_OFF).is_some());

    menu_on(&mut h, "2. first");
    item(&mut h, music_menus::REMOVE_SHOW);
    assert_eq!(paths(&h), ["second.lumap.toml"]);
}

#[test]
fn a_mapped_midi_controls_menu_presses_it_and_forgets_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let go = MidiKey::Note {
        channel: 0,
        note: 60,
    };
    let knob = MidiKey::Cc {
        channel: 0,
        controller: 7,
    };
    h.state_mut()
        .editor
        .edit(|p| p.midi.learn(go, "/show/blackout", MidiMode::Switch));
    h.state_mut().editor.edit(|p| {
        p.midi
            .learn_ranged(knob, "/show/master", MidiMode::Fader, 0.2, 0.8);
    });
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    settle(&mut h);
    let mapped = h.state().editor.project.midi.mappings.clone();
    let row = |i: usize| {
        format!(
            "{} → {} ({})",
            crate::editor::panels::steps::midi::key_label(mapped[i].key),
            lumap_session::plain_words::address(&mapped[i].address),
            if mapped[i].mode == MidiMode::Fader {
                "fader"
            } else {
                "switch"
            }
        )
    };
    let fader = mapped
        .iter()
        .position(|m| m.mode == MidiMode::Fader)
        .unwrap();

    menu_on(&mut h, &row(fader));
    item(&mut h, control_menus::RESET_RANGE);
    let m = &h.state().editor.project.midi.mappings[fader];
    assert!(m.min.abs() < 1e-9 && (m.max - 1.0).abs() < 1e-9);

    let n = h.state().editor.project.midi.mappings.len();
    menu_on(&mut h, &row(fader));
    item(&mut h, control_menus::FORGET);
    assert_eq!(h.state().editor.project.midi.mappings.len(), n - 1);
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.midi.mappings.len(), n);
}

#[test]
fn the_controller_cards_menu_sets_its_lamp_and_tests_the_rumble() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.game_settings(|g| g.vibration = true);
    workspace(&mut h, "Interactive");
    let header = "No controller detected";

    menu_on(&mut h, header);
    item(&mut h, controller_menu::LAMP);
    item(&mut h, &controller_menu::lamp_item(LampTile::Off));
    assert_eq!(
        LampChoice::from_config(&h.state().editor.project.game.lightbar).tile,
        LampTile::Off
    );

    h.state_mut().editor.game.rumble_flash_until = None;
    menu_on(&mut h, header);
    // No controller: finding it says why it waits.
    assert!(h.query_by_label(controller_menu::LOCATE).is_some());
    item(&mut h, controller_menu::RUMBLE);
    assert!(h.state().editor.game.rumble_flash_until.is_some());

    menu_on(&mut h, header);
    item(&mut h, controller_menu::FLASH);
    assert!(h.state().editor.rules.notice_lightbar.is_some());
}

/// A connected DS4 over UDP in `slot`, told apart by `mac`.
fn fake_pad(slot: u8, mac: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
        slot,
        rumble_slot: Some(slot),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::Ds4Udp,
            ..GamepadState::default()
        },
    }
}

#[test]
fn the_controller_cards_menu_sets_the_role_of_the_pad_it_was_opened_on() {
    use eframe::egui::accesskit::Toggled;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    let pads = [fake_pad(0, 0x10), fake_pad(1, 0x20)];
    h.state_mut().editor.set_pads(&pads);
    settle(&mut h);

    // Opened on the second pad's card: its role, Player 2 (the free seat it took), is ticked.
    menu_on(&mut h, "Identify Pad 2");
    item(&mut h, controller_menu::ROLE);
    assert!(h.query_by_label("For Pad 2").is_some());
    let ticked = |h: &Harness<'static, LumapApp>, role: ControllerRole| {
        h.get_all_by_label(&controller_menu::role_item(role))
            .last()
            .unwrap()
            .accesskit_node()
            .toggled()
    };
    assert_eq!(ticked(&h, ControllerRole::Player2), Some(Toggled::True));
    assert_eq!(ticked(&h, ControllerRole::Player1), Some(Toggled::False));
    item(
        &mut h,
        &controller_menu::role_item(ControllerRole::ShowRemote),
    );
    let roles = h.state().editor.project.game.controller_roles.clone();
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0].id, ControllerKey::Mac([0x20, 0, 0, 0, 0, 1]).id());
    assert_eq!(roles[0].role, ControllerRole::ShowRemote);

    // The next frame's list gives it that role; the first pad was not touched.
    h.state_mut().editor.set_pads(&pads);
    settle(&mut h);
    assert_eq!(
        h.state().editor.game.pads.pads[1].role,
        ControllerRole::ShowRemote
    );
    assert_eq!(
        h.state().editor.game.pads.pads[0].role,
        ControllerRole::Player1
    );
    menu_on(&mut h, "Identify Pad 1");
    item(&mut h, controller_menu::ROLE);
    assert!(h.query_by_label("For Pad 1").is_some());
    assert_eq!(ticked(&h, ControllerRole::Player1), Some(Toggled::True));
}

#[test]
fn the_companions_face_menu_shares_the_camera_and_exports_the_sdk() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(dir.path().to_path_buf()),
        ..FakeDialogs::default()
    });
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    let before = h.state().editor.project.companion.allow_camera_view;

    menu_on(&mut h, companion_menu::FACE);
    item(&mut h, companion_menu::CAMERA);
    assert_eq!(
        h.state().editor.project.companion.allow_camera_view,
        !before
    );

    menu_on(&mut h, companion_menu::FACE);
    item(&mut h, companion_menu::EXPORT);
    assert!(h.state().editor.companion.last_sdk_export.is_some());
}

#[test]
fn a_companion_dead_zones_menu_renames_and_deletes_it() {
    use crate::editor::panels::steps::companion_studio::StudioTab;
    use lumap_core::companion::{CompanionCommand, DeadZoneReason};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::AddDeadZone {
            label: "Window".into(),
            rect: [0.1, 0.1, 0.2, 0.2],
            reason: DeadZoneReason::Window,
        });
    companion_tests::studio_tab(&mut h, StudioTab::Presence);
    settle(&mut h);
    let id = h.state().editor.project.companion.dead_zones[0].id.clone();
    let handle = companion_menu::dead_zone_handle(&id);

    menu_on(&mut h, &handle);
    let field = h.get_by_role_and_label(Role::TextInput, companion_menu::NEW_DEAD_ZONE_NAME);
    field.focus();
    field.type_text("Bright window");
    settle(&mut h);
    item(&mut h, companion_menu::RENAME_DEAD_ZONE);
    assert_eq!(
        h.state().editor.project.companion.dead_zones[0].label,
        "Bright window"
    );

    menu_on(&mut h, &handle);
    item(&mut h, companion_menu::DELETE_DEAD_ZONE);
    assert!(h.state().editor.project.companion.dead_zones.is_empty());
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.companion.dead_zones.len(), 1);
}
