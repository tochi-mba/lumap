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
    assert!(s.snap && s.edit_on_wall);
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
    let default = settings_path_in(None);
    assert!(default.is_none_or(|p| p.ends_with("lumap/settings.toml")));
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

#[test]
fn an_untouched_old_default_model_moves_to_the_new_one_once_and_says_so() {
    use crate::assistant_anthropic::{DEFAULT_MODEL, OLD_DEFAULT_MODEL};
    assert_eq!(DEFAULT_MODEL, "claude-opus-5-6");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");

    // Saved by a version whose default was the old model: no marker in the file.
    std::fs::write(&path, "[assistant]\nmodel = \"claude-opus-5-5\"\n").unwrap();
    let (settings, said) = Settings::load_or_set_aside(&path);
    assert_eq!(settings.assistant.model, DEFAULT_MODEL);
    let said = said.expect("the person is told");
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
    let dir = tempfile::tempdir().unwrap();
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
