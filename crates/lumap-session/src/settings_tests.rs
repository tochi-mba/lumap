use super::*;

#[test]
fn settings_that_make_no_sense_are_set_aside_and_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    assert_eq!(Settings::load_or_set_aside(&path).1, None, "a first start");
    std::fs::write(&path, "recent = [").unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(settings.recent, Settings::default().recent);
    assert!(said.unwrap().contains("settings.bad.toml"));
    let aside = std::fs::read_to_string(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(aside, "recent = [", "the old file can still be looked at");
    assert_eq!(Settings::load_or_set_aside(&path).1, None);
}

/// A fresh folder inside this test process's sandbox (see [`crate::folders`]), never the real
/// settings folder.
fn sandboxed_dir() -> tempfile::TempDir {
    let root = crate::folders::sandbox_root();
    std::fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

const MANY_GOOD_ONE_BAD: &str = r#"recent = ["C:/shows/friday.lumap.toml", "C:/shows/gala.lumap.toml"]
osc_port = "loud"
remote_port = 8123
skip_welcome = true
record_folder = "D:/films"
grid_divisions = 16
midi_port = "nanoKONTROL2"

[assistant]
max_budget_usd = 0.4
allow_photos = false

[power]
mode = "always_on"
"#;

#[test]
fn one_bad_value_among_many_good_loses_only_itself() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, MANY_GOOD_ONE_BAD).unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    let said = said.unwrap();
    assert!(said.contains("osc_port"), "{said}");
    assert!(said.contains("settings.bad.toml"), "{said}");
    assert!(!said.contains("remote_port"), "{said}");
    assert_eq!(
        s.osc_port,
        Settings::default().osc_port,
        "the bad one is lumap's own"
    );
    assert_eq!(s.recent.len(), 2);
    assert!(s.recent[0].ends_with("friday.lumap.toml"));
    assert_eq!(s.remote_port, 8123);
    assert!(s.skip_welcome);
    assert_eq!(s.record_folder, "D:/films");
    assert_eq!(s.grid_divisions, 16);
    assert_eq!(s.midi_port, "nanoKONTROL2");
    assert!((s.assistant.max_budget_usd - 0.4).abs() < 1e-9);
    assert_eq!(s.power.mode, PowerMode::AlwaysOn);
    let aside = std::fs::read(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(
        aside,
        MANY_GOOD_ONE_BAD.as_bytes(),
        "the original bytes are kept"
    );
    // The file was rewritten with what was kept, so the next start says nothing.
    let (again, said_again) = Settings::load_or_set_aside(&path);
    assert_eq!(said_again, None);
    assert_eq!(again, s);
}

#[test]
fn a_bad_value_inside_a_table_loses_only_that_key() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let text = r#"remote_port = 8123

[assistant]
max_budget_usd = 0.4
allow_photos = "yes please"

[power]
low_battery_percent = 900
controller_dim_percent = 40

[update.pending]
version = "9.9.9"
stage = "nowhere"

[window]
width = "big"
height = 700
"#;
    std::fs::write(&path, text).unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    let said = said.unwrap();
    for key in [
        "assistant.allow_photos",
        "power.low_battery_percent",
        "update.pending.stage",
        "window",
    ] {
        assert!(said.contains(key), "{key} named in: {said}");
    }
    assert!(!said.contains("max_budget_usd"), "{said}");
    assert!(!said.contains("controller_dim_percent"), "{said}");
    assert_eq!(s.remote_port, 8123);
    assert!((s.assistant.max_budget_usd - 0.4).abs() < 1e-9);
    assert!(!s.assistant.allow_photos, "consent falls back to no");
    assert_eq!(
        s.power.low_battery_percent,
        PowerSettings::default().low_battery_percent
    );
    assert_eq!(s.power.controller_dim_percent, 40);
    let pending = s.update.pending.as_ref().unwrap();
    assert_eq!(pending.version, "9.9.9", "a key beside the bad one stays");
    assert_eq!(s.window, None, "a table that cannot be empty goes whole");
    let aside = std::fs::read_to_string(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(aside, text);
}

#[test]
fn two_failures_in_a_row_keep_two_copies_and_the_oldest_go_past_the_cap() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let first = "osc_port = \"loud\"\nremote_port = 8123\n";
    let second = "remote_port = -1\nskip_welcome = true\n";
    std::fs::write(&path, first).unwrap();
    assert!(Settings::load_or_set_aside(&path)
        .1
        .unwrap()
        .contains("settings.bad.toml"));
    std::fs::write(&path, second).unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    assert!(said.unwrap().contains("settings.bad.2.toml"));
    assert!(s.skip_welcome);
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(
        read("settings.bad.toml"),
        first,
        "the first copy is not written over"
    );
    assert_eq!(read("settings.bad.2.toml"), second);
    for n in 3..=8 {
        std::fs::write(&path, format!("osc_port = \"try {n}\"\n")).unwrap();
        let said = Settings::load_or_set_aside(&path).1.unwrap();
        assert!(said.contains(&format!("settings.bad.{n}.toml")), "{said}");
    }
    let copies: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".bad."))
        .collect();
    assert_eq!(copies.len(), salvage::KEEP_BAD, "{copies:?}");
    assert!(
        !dir.path().join("settings.bad.toml").exists(),
        "the oldest went"
    );
    assert_eq!(read("settings.bad.8.toml"), "osc_port = \"try 8\"\n");
}

#[test]
fn a_file_that_is_not_toml_is_still_set_aside_whole_and_numbered() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "\u{0}\u{1} not toml at all [[[").unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    assert_eq!(s.update.mode, crate::update::flow::Mode::Notify, "cautious");
    assert_eq!(s.record_policy, RecordPolicy::Off);
    assert!(!s.assistant.enabled && s.camera_dot);
    let said = said.unwrap();
    assert!(
        said.contains("could not be read") && said.contains("cautious"),
        "{said}"
    );
    let (again, said_again) = Settings::load_or_set_aside(&path);
    assert_eq!(
        said_again, None,
        "said once: the cautious settings took its place"
    );
    assert_eq!(again, s);
    std::fs::write(&path, "recent = [").unwrap();
    assert!(Settings::load_or_set_aside(&path)
        .1
        .unwrap()
        .contains("settings.bad.2.toml"));
    let first = std::fs::read(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(first, "\u{0}\u{1} not toml at all [[[".as_bytes());
    let second = std::fs::read_to_string(dir.path().join("settings.bad.2.toml")).unwrap();
    assert_eq!(second, "recent = [");
}

#[test]
fn round_trip_and_recent_rules() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cfg").join("settings.toml");
    let mut s = Settings::default();
    for i in 0..12 {
        s.push_recent(&dir.path().join(format!("show{i}.toml")));
    }
    assert_eq!(s.recent.len(), MAX_RECENT);
    assert!(s.recent[0].ends_with("show11.toml"));
    s.push_recent(&dir.path().join("show5.toml"));
    assert!(s.recent[0].ends_with("show5.toml"));
    assert_eq!(
        s.recent
            .iter()
            .filter(|p| p.ends_with("show5.toml"))
            .count(),
        1
    );
    s.save_to(&path).unwrap();
    let back = Settings::load_from(&path).unwrap();
    assert_eq!(back, s);
    assert!(back.existing_recent().is_empty(), "none of the files exist");
    std::fs::write(dir.path().join("show5.toml"), "").unwrap();
    assert_eq!(back.existing_recent().len(), 1);
    assert!(Settings::load_from(&dir.path().join("missing.toml")).is_err());
    std::fs::write(&path, "not = [toml").unwrap();
    assert!(Settings::load_from(&path).is_err());
    std::fs::write(dir.path().join("file-as-dir"), b"not a directory").unwrap();
    assert!(Settings::default()
        .save_to(&dir.path().join("file-as-dir").join("x").join("s.toml"))
        .is_err());
}

#[test]
fn the_last_setlist_is_kept_and_says_when_its_file_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let setlist = dir.path().join("friday.lumap-setlist.toml");
    assert_eq!(Settings::default().last_setlist, None);
    let s = Settings {
        last_setlist: Some(setlist.clone()),
        ..Settings::default()
    };
    s.save_to(&path).unwrap();
    let back = Settings::load_from(&path).unwrap();
    assert_eq!(back.last_setlist, Some(setlist.clone()));
    assert_eq!(back.existing_last_setlist(), None, "not written yet");
    std::fs::write(&setlist, "").unwrap();
    assert_eq!(back.existing_last_setlist(), Some(setlist.as_path()));
    // A file from before there was one reads as none, and none is not written.
    Settings::default().save_to(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("last_setlist"), "{text}");
    assert_eq!(Settings::load_from(&path).unwrap().last_setlist, None);
}

#[test]
fn the_windows_size_is_kept_and_an_old_file_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let size = WindowSize {
        width: 1400,
        height: 700,
        maximised: true,
    };
    let s = Settings {
        window: Some(size),
        ..Settings::default()
    };
    s.save_to(&path).unwrap();
    assert_eq!(Settings::load_from(&path).unwrap().window, Some(size));
    std::fs::write(&path, "osc_port = 9001\n").unwrap();
    assert_eq!(Settings::load_from(&path).unwrap().window, None);
}

#[test]
fn the_recording_policy_is_kept_and_an_old_files_yes_or_no_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    for policy in RecordPolicy::ALL {
        let s = Settings {
            record_policy: policy,
            ..Settings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().record_policy, policy);
    }
    for (old, policy) in [
        ("record_shows = true\n", RecordPolicy::EveryLiveShow),
        ("record_shows = false\n", RecordPolicy::PlaylistOptIn),
        ("osc_port = 9001\n", RecordPolicy::PlaylistOptIn),
    ] {
        std::fs::write(&path, old).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().record_policy, policy);
    }
}

#[test]
fn partial_files_fill_defaults() {
    let s: Settings = toml::from_str("osc_port = 1").unwrap();
    assert_eq!(s.osc_port, 1);
    assert!(s.snap && s.magnifier && s.edit_on_wall);
    assert_eq!(s.grid_divisions, 10);
    assert_eq!(s.ui_mode, UiMode::Starter);
    let studio: Settings = toml::from_str("ui_mode = \"studio\"").unwrap();
    assert_eq!(studio.ui_mode, UiMode::Studio);
    assert!(studio.ui_mode.is_studio());
    assert_eq!(studio.ui_mode.label(), "Studio");
    assert_eq!(s.text_size, TextSize::Normal);
    let larger: Settings = toml::from_str("text_size = \"larger\"").unwrap();
    assert_eq!(larger.text_size, TextSize::Larger);
    assert!(TextSize::ALL.windows(2).all(|w| w[0].zoom() < w[1].zoom()));
    assert_eq!(UiMode::Starter.label(), "Starter");
    assert!(s.stick_rests.is_empty(), "an old file has no stick rests");
    assert!(s.pads.is_empty(), "nor any controller's name");
}

#[test]
fn the_sound_delays_are_kept_by_output_and_an_old_file_has_none() {
    let old: Settings = toml::from_str("osc_port = 1").unwrap();
    assert!(old.sound_delays_ms.is_empty() && old.projector_delay_ms == 0);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = Settings::default();
    // The computer's default output has no name.
    s.sound_delays_ms.insert(String::new(), 20);
    s.sound_delays_ms.insert("Speakers (JBL Flip)".into(), 190);
    s.projector_delay_ms = 30;
    s.save_to(&path).unwrap();
    let back = Settings::load_from(&path).unwrap();
    assert_eq!(back.sound_delays_ms, s.sound_delays_ms);
    assert_eq!(back.projector_delay_ms, 30);
}

#[test]
fn stick_rests_round_trip_by_pad_id() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = Settings::default();
    s.pads.meet(&["mac:01".into()]);
    assert!(s.pads.rename("mac:01", "Shelf").is_ok());
    s.stick_rests
        .insert("slot:0".into(), [0.0, 0.15, -0.02, 0.0]);
    s.stick_rests
        .insert("mac:aabbccddeeff".into(), [0.01, 0.0, 0.0, 0.0]);
    s.save_to(&path).unwrap();
    let back = Settings::load_from(&path).unwrap();
    assert_eq!(back.stick_rests, s.stick_rests);
    assert_eq!(back.pads.name("mac:01").as_deref(), Some("Shelf"));
}

#[test]
fn env_override_and_default_path() {
    // The override is tested through the pure helper: the process environment is shared
    // with the UI tests running alongside.
    let dir = tempfile::tempdir().unwrap();
    let path = settings_path_in(Some(dir.path().as_os_str().to_owned())).unwrap();
    assert_eq!(path, dir.path().join("settings.toml"));
    // With no override a test build answers its own temporary folder, never the real one.
    let default = settings_path_in(None).unwrap();
    assert_eq!(
        default,
        crate::folders::sandbox_root()
            .join("config")
            .join("settings.toml")
    );
    let s = Settings {
        osc_port: 7,
        ..Settings::default()
    };
    s.save_to(&path).unwrap();
    assert_eq!(Settings::load_from(&path).unwrap().osc_port, 7);
    assert!(settings_path().is_some());
}

#[test]
fn power_status_dims_controller_on_energy_saver_and_low_battery() {
    use lumap_sources::live_input::device_status::{Phone, Power, Reading};
    use lumap_sources::live_input::gamepad::GamepadState;

    let cfg = PowerSettings::default();
    let ac_reading = Reading {
        laptop: Some(Power {
            percent: 90,
            plugged: true,
        }),
        wifi: None,
        phone: Phone::Unknown,
        energy_saver: false,
    };
    let normal = evaluate_power(&cfg, &ac_reading, None);
    assert!(!normal.eco_active);
    assert_eq!(normal.controller_dim, None);
    assert!((normal.rumble_scale - 1.0).abs() < 1e-6);

    let saver_reading = Reading {
        energy_saver: true,
        ..ac_reading.clone()
    };
    let saver = evaluate_power(&cfg, &saver_reading, None);
    assert!(saver.eco_active);
    assert!(saver.cap_30fps && saver.pause_previews);
    assert_eq!(saver.controller_dim.map(|d| d.factor), Some(0.25));
    assert_eq!(saver.reason, "Windows Energy Saver");

    let dying_pad = GamepadState {
        connected: true,
        battery: Some("Dying"),
        ..GamepadState::default()
    };
    let pad_crit = evaluate_power(&cfg, &ac_reading, Some(&dying_pad));
    assert!(pad_crit.pad_low && pad_crit.pad_critical);
    assert!((pad_crit.rumble_scale - 0.0).abs() < 1e-6);
    assert_eq!(pad_crit.controller_dim.map(|d| d.factor), Some(0.15));
}

#[test]
fn assistant_companion_day_limit_and_model_roundtrip_and_fill_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = Settings::default();
    assert!((s.assistant.companion_day_limit_usd - DEFAULT_COMPANION_DAY_LIMIT_USD).abs() < 1e-9);
    assert!(!s.assistant.companion_use_full_model);
    s.assistant.companion_day_limit_usd = 0.75;
    s.assistant.companion_use_full_model = true;
    s.assistant.today_day = 20_800;
    s.assistant.today_cost_usd = 0.0312;
    s.save_to(&path).unwrap();
    let back = Settings::load_from(&path).unwrap();
    assert_eq!(back.assistant, s.assistant);

    let legacy: Settings = toml::from_str("[assistant]\nenabled = false\n").unwrap();
    assert!(!legacy.assistant.enabled);
    assert!(
        (legacy.assistant.companion_day_limit_usd - DEFAULT_COMPANION_DAY_LIMIT_USD).abs() < 1e-9
    );
    assert!(!legacy.assistant.companion_use_full_model);
}

#[test]
fn allow_close_during_show_defaults_false_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    assert!(!Settings::default().allow_close_during_show);

    std::fs::write(&path, "osc_port = 9001\n").unwrap();
    assert!(!Settings::load_from(&path).unwrap().allow_close_during_show);

    let s = Settings {
        allow_close_during_show: true,
        ..Settings::default()
    };
    s.save_to(&path).unwrap();
    assert!(Settings::load_from(&path).unwrap().allow_close_during_show);
}

/// A file written by a lumap that had every one of these settings, each with a value that
/// cannot be read (and a list with one bad entry).
const UNREADABLE_PERMISSIVE: &str = r#"recent = ["C:/shows/friday.lumap.toml", 7, "C:/shows/gala.lumap.toml"]
osc_lan = true
osc_port = "loud"
remote_port = 8123
record_policy = "sometimes"
camera_dot = "yes"

[update]
mode = "whenever"

[assistant]
enabled = "sure"
auto_approve_read_only = 1
max_budget_usd = "lots"
companion_day_limit_usd = 0.5
today_day = "yesterday"
today_cost_usd = 0.2
"#;

#[test]
fn a_setting_there_but_unreadable_takes_the_cautious_side() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, UNREADABLE_PERMISSIVE).unwrap();
    let before = crate::assistant_day::current_epoch_day_or(None);
    let (s, said) = Settings::load_or_set_aside(&path);
    let after = crate::assistant_day::current_epoch_day_or(None);
    let said = said.unwrap();
    assert_eq!(s.update.mode, crate::update::flow::Mode::Notify, "{said}");
    assert_eq!(
        s.record_policy,
        RecordPolicy::Off,
        "shows are not recorded unless asked"
    );
    assert!(s.camera_dot, "the camera dot is shown");
    assert!(!s.assistant.enabled);
    assert!(!s.assistant.auto_approve_read_only);
    assert!((s.assistant.max_budget_usd - cautious::CAUTIOUS_BUDGET_USD).abs() < 1e-12);
    assert!(
        !s.osc_lan,
        "an unreadable port listens on this computer only"
    );
    assert_eq!(s.osc_port, Settings::default().osc_port);
    assert_eq!(s.remote_port, 8123, "a readable setting keeps its value");
    // The spending of the day is not known: today counts as spent up to the daily limit.
    assert!((s.assistant.companion_day_limit_usd - 0.5).abs() < 1e-12);
    assert!((before..=after).contains(&s.assistant.today_day));
    assert!((s.assistant.today_cost_usd - 0.5).abs() < 1e-12);
    // One bad entry loses only itself.
    assert_eq!(s.recent.len(), 2, "{said}");
    assert!(s.recent[1].ends_with("gala.lumap.toml"));
    assert!(said.contains("recent[1]"), "{said}");
    assert!(said.contains("cautious choice"), "{said}");
    for key in [
        "update.mode",
        "record_policy",
        "camera_dot",
        "assistant.enabled",
    ] {
        assert!(said.contains(key), "{key} named in: {said}");
    }
    let aside = std::fs::read_to_string(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(aside, UNREADABLE_PERMISSIVE, "the person's file is kept");
    let (again, said_again) = Settings::load_or_set_aside(&path);
    assert_eq!(said_again, None, "said once");
    assert_eq!(again, s);
}

#[test]
fn a_setting_missing_from_an_older_file_takes_the_documented_default() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "remote_port = 8123\n").unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    assert_eq!(said, None);
    let own = Settings::default();
    assert_eq!(s.update.mode, own.update.mode);
    assert_eq!(s.record_policy, own.record_policy);
    assert_eq!(s.camera_dot, own.camera_dot);
    assert_eq!(s.assistant, own.assistant);
    assert_eq!(s.remote_port, 8123);
}

#[test]
fn a_path_that_is_not_utf8_loses_only_itself() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    // A Latin-1 e-acute in one recent path, the rest plain.
    let bytes: &[u8] =
        b"recent = [\"C:/shows/caf\xe9.lumap.toml\", \"C:/shows/gala.lumap.toml\"]\n\
        remote_port = 8123\nrecord_policy = \"every_live_show\"\n";
    std::fs::write(&path, bytes).unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    let said = said.unwrap();
    assert!(said.contains("recent[0]"), "{said}");
    assert!(said.contains("settings.bad.toml"), "{said}");
    assert_eq!(s.recent.len(), 1);
    assert!(s.recent[0].ends_with("gala.lumap.toml"));
    assert_eq!(s.remote_port, 8123, "the rest of the file is kept");
    assert_eq!(s.record_policy, RecordPolicy::EveryLiveShow);
    // Saving afterwards never writes over the person's file.
    s.save_to(&path).unwrap();
    let aside = std::fs::read(dir.path().join("settings.bad.toml")).unwrap();
    assert_eq!(aside, bytes, "the original bytes are kept");
    assert_eq!(Settings::load_or_set_aside(&path).1, None, "said once");
}

#[test]
fn a_byte_order_mark_at_the_start_is_read_as_nothing() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "\u{FEFF}remote_port = 8123\nskip_welcome = true\n").unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    assert_eq!(said, None);
    assert_eq!(s.remote_port, 8123);
    assert!(s.skip_welcome);
    assert!(!dir.path().join("settings.bad.toml").exists());
}

#[test]
fn a_file_the_system_will_not_let_lumap_read_is_left_alone_and_not_saved_over() {
    let dir = sandboxed_dir();
    // A folder where the file should be: there, but every read is refused.
    let path = dir.path().join("settings.toml");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("inside.txt"), "kept").unwrap();
    let (s, said) = Settings::load_or_set_aside(&path);
    let said = said.unwrap();
    assert!(said.contains("could not be opened"), "{said}");
    assert!(path.is_dir(), "nothing was moved");
    assert_eq!(
        std::fs::read_to_string(path.join("inside.txt")).unwrap(),
        "kept"
    );
    assert!(
        !dir.path().join("settings.bad.toml").exists(),
        "nothing set aside"
    );
    assert!(salvage::held(&path), "never saved over in this run");
    assert!(s.save_to(&path).is_err());
    assert_eq!(s.record_policy, RecordPolicy::Off, "cautious for this run");
    assert_eq!(s.update.mode, crate::update::flow::Mode::Notify);
}

#[test]
fn a_copy_set_aside_never_writes_over_one_another_lumap_just_made() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "osc_port = \"loud\"\n").unwrap();
    std::fs::write(dir.path().join("settings.bad.toml"), "earlier copy").unwrap();
    // Both lumaps counted the same free number: the second takes the next one.
    let name = salvage::set_aside_from(&path, salvage::Aside::Copy, 1).unwrap();
    assert_eq!(name, "settings.bad.2.toml");
    let read = |n: &str| std::fs::read_to_string(dir.path().join(n)).unwrap();
    assert_eq!(read("settings.bad.toml"), "earlier copy");
    assert_eq!(read("settings.bad.2.toml"), "osc_port = \"loud\"\n");
    assert!(path.exists(), "a copy leaves the file in place");
    let moved = salvage::set_aside_from(&path, salvage::Aside::Move, 1).unwrap();
    assert_eq!(moved, "settings.bad.3.toml");
    assert!(!path.exists(), "a move takes it away");
}

#[test]
fn a_held_settings_file_is_never_saved_over() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "osc_port = 9001\n").unwrap();
    salvage::hold(&path);
    assert!(salvage::held(&path));
    assert!(Settings::default().save_to(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "osc_port = 9001\n");
    assert!(!salvage::held(&dir.path().join("other.toml")));
}

#[test]
fn an_untouched_old_default_model_moves_to_the_new_one_once_and_says_so() {
    use crate::assistant_anthropic::{DEFAULT_MODEL, OLD_DEFAULT_MODEL};
    assert_eq!(DEFAULT_MODEL, "claude-opus-5-6");
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");

    // Saved by a version whose default was the old model: no marker in the file.
    std::fs::write(&path, "[assistant]\nmodel = \"claude-opus-5-5\"\n").unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(settings.assistant.model, DEFAULT_MODEL);
    let said = said.unwrap();
    assert!(said.contains(DEFAULT_MODEL) && said.contains(OLD_DEFAULT_MODEL));

    // It was saved, so the next start is quiet.
    let (again, said) = Settings::load_or_set_aside(&path);
    assert_eq!(again.assistant.model, DEFAULT_MODEL);
    assert_eq!(said, None);

    // Choosing the old model by hand afterwards is a choice and is kept.
    let mut chosen = again;
    chosen.assistant.model = OLD_DEFAULT_MODEL.into();
    chosen.save_to(&path).unwrap();
    let (kept, said) = Settings::load_or_set_aside(&path);
    assert_eq!(kept.assistant.model, OLD_DEFAULT_MODEL);
    assert_eq!(said, None);
}

#[test]
fn a_model_chosen_by_hand_is_kept_when_the_default_changes() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    for chosen in ["claude-haiku-5-5", "claude-fable-5-2", "claude-sonnet-5-5"] {
        std::fs::write(&path, format!("[assistant]\nmodel = \"{chosen}\"\n")).unwrap();
        let (settings, said) = Settings::load_or_set_aside(&path);
        assert_eq!(settings.assistant.model, chosen);
        assert_eq!(said, None);
        assert!(settings.assistant.model_default_moved);
    }
    // Old settings that never named a model get the current default without a word.
    std::fs::write(&path, "[assistant]\nenabled = false\n").unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(
        settings.assistant.model,
        crate::assistant_anthropic::DEFAULT_MODEL
    );
    assert_eq!(said, None);
    // A first start has nothing to move.
    assert!(Settings::default().assistant.model_default_moved);
}

#[test]
fn moving_the_model_keeps_every_other_setting() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let mut old = Settings {
        remote_port: 8123,
        recent: vec!["C:/shows/gala.lumap.toml".into()],
        ..Settings::default()
    };
    old.assistant.max_budget_usd = 0.75;
    old.assistant.model = crate::assistant_anthropic::OLD_DEFAULT_MODEL.into();
    let text = toml::to_string_pretty(&old).unwrap();
    let marker = "model_default_moved = true\n";
    assert!(text.contains(marker));
    std::fs::write(&path, text.replace(marker, "")).unwrap();
    assert!(Settings::load_or_set_aside(&path).1.is_some());
    old.assistant.model = crate::assistant_anthropic::DEFAULT_MODEL.into();
    assert_eq!(Settings::load_from(&path).unwrap(), old);
}

#[test]
fn a_file_from_a_newer_lumap_is_not_rewritten_by_the_model_move() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let text = "from_the_future = 1\n[assistant]\nmodel = \"claude-opus-5-5\"\n\
                model_default_moved = true\n";
    std::fs::write(&path, text).unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(settings.assistant.model, "claude-opus-5-5");
    assert_eq!(said, None);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_file_that_cannot_be_written_still_moves_the_model_and_is_left_alone() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let text = "[assistant]\nmodel = \"claude-opus-5-5\"\n";
    std::fs::write(&path, text).unwrap();
    salvage::hold(&path);
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(settings.assistant.model, "claude-opus-5-6");
    assert!(said.is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_damaged_file_moves_the_old_model_and_says_both() {
    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let text = "osc_port = \"loud\"\n[assistant]\nmodel = \"claude-opus-5-5\"\n";
    std::fs::write(&path, text).unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    let said = said.unwrap();
    assert_eq!(settings.assistant.model, "claude-opus-5-6");
    assert!(
        said.contains("osc_port") && said.contains("claude-opus-5-6"),
        "{said}"
    );
    assert_eq!(Settings::load_or_set_aside(&path), (settings, None));
}

#[test]
fn omitting_keep_scan_photos_defaults_to_true() {
    let settings: Settings = toml::from_str("osc_port = 9001\n").unwrap();
    assert_eq!(settings.osc_port, 9001);
    assert!(settings.keep_scan_photos);
}

#[test]
fn camera_off_persists_across_restart_and_fails_closed_when_unreadable() {
    use lumap_core::camera_off_restart::{
        CameraStartDecision, CameraSwitchActor, GO_LIVE_OFF_NOTE, PILL_OFF_LABEL,
    };

    let dir = sandboxed_dir();
    let path = dir.path().join("settings.toml");
    let mut settings = Settings::default();
    assert_eq!(
        settings.camera_start_decision(false),
        CameraStartDecision::AllowOpen
    );

    settings.turn_camera_off(CameraSwitchActor::OwnerAtEditor);
    settings.save_to(&path).unwrap();

    let mut reloaded = Settings::load_from(&path).unwrap();
    assert!(reloaded.camera_off);
    assert_eq!(
        reloaded.camera_start_decision(true),
        CameraStartDecision::KeepClosed {
            pill_label: PILL_OFF_LABEL,
            go_live_note: GO_LIVE_OFF_NOTE,
        }
    );

    for non_owner in [
        CameraSwitchActor::Autostart,
        CameraSwitchActor::Mcp,
        CameraSwitchActor::Lab,
        CameraSwitchActor::Automation,
    ] {
        assert!(reloaded.turn_camera_on(non_owner).is_err());
        assert!(reloaded.camera_off);
    }

    assert!(reloaded
        .turn_camera_on(CameraSwitchActor::OwnerAtEditor)
        .is_ok());
    assert!(!reloaded.camera_off);
    assert_eq!(
        reloaded.camera_start_decision(false),
        CameraStartDecision::AllowOpen
    );

    // Corrupt whole file fails closed.
    std::fs::write(&path, "camera_off = [not valid").unwrap();
    let (corrupt, _) = Settings::load_or_set_aside(&path);
    assert!(corrupt.camera_off);

    // Unreadable camera_off key alone also fails closed.
    let path2 = dir.path().join("settings-bad-key.toml");
    std::fs::write(&path2, "camera_off = \"maybe\"\nosc_port = 9002\n").unwrap();
    let (salvaged, _) = Settings::load_or_set_aside(&path2);
    assert!(salvaged.camera_off);
    assert_eq!(salvaged.osc_port, 9002);
}
