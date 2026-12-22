use super::*;

#[test]
fn widget_decks_cover_all_kinds_and_live_state() {
    let b = SpatialMenuBindings::default();
    let prefs = WidgetControlPrefs::default();
    let def = WidgetControlState::default();
    for k in WidgetControlKind::ALL {
        let d = deck_for_item(k, "i", k.label(), "w", def.clone(), &prefs);
        let (r, arr) = (d.radial_primary_slices(&b), d.arrange_slices(&b));
        assert!(!d.primary_actions.is_empty() && r.len() <= MAX_RADIAL_PRIMARY_SLICES);
        assert!(r.iter().any(|s| s.kind == MenuActionKind::OpenArrange));
        assert!(arr.iter().any(|s| s.destructive && s.label == "Remove"));
        assert!(arr.iter().any(|s| s.kind == MenuActionKind::Back));
    }
    let mut st = def;
    let on = deck_for_item(WidgetControlKind::Video, "v", "O", "w", st.clone(), &prefs);
    (st.playing, st.muted) = (false, true);
    let off = deck_for_item(WidgetControlKind::Video, "v", "O", "w", st, &prefs);
    assert!(on.primary_actions[0].label == "Pause" && on.supports_volume_slider);
    assert!(on.supports_seek_bar && off.primary_actions[0].label == "Play");
    assert!(off.primary_actions.iter().any(|a| a.label == "Unmute"));
}

/// The buttons every widget has, in order, and what is behind *Arrange...*.
#[test]
fn each_kind_keeps_the_buttons_it_has() {
    use WidgetControlKind as K;
    let (media, move_only) = ("show_hide remove", "remove");
    let wanted = [
        (
            K::Video,
            "toggle_play_pause seek_10 vol_10 toggle_mute vol_-10 seek_-10 toggle_loop",
            media,
        ),
        (
            K::NowPlaying,
            "toggle_play_pause next_track vol_10 toggle_mute vol_-10 prev_track",
            media,
        ),
        (
            K::Clock,
            "chime_mute test_chime cycle_audio_preset toggle_24h",
            media,
        ),
        (
            K::TimerPomodoro,
            "timer_start_pause timer_add_5m timer_reset chime_mute",
            media,
        ),
        (
            K::PhotoFrame,
            "toggle_play_pause next_track prev_track photo_fit",
            media,
        ),
        (
            K::MessageBoard,
            "quick_edit pin_toggle clear_board",
            "pin_toggle show_hide remove",
        ),
        (K::WeatherCalendar, "refresh_data toggle_compact", media),
        (
            K::WebLink,
            "reload_content scroll_1 scroll_-1 zoom_10 zoom_-10",
            media,
        ),
        (K::MemoryPin, "snooze_15m toggle_wake_zone", move_only),
        (
            K::WallButton,
            "trigger_wall_button toggle_wind_down",
            move_only,
        ),
        (
            K::Companion,
            "pin_toggle save_atmosphere toggle_focus",
            "pin_toggle show_hide remove",
        ),
        (
            K::GenericPiece,
            "show_hide save_atmosphere drop_quick_pin",
            media,
        ),
    ];
    assert_eq!(wanted.map(|(k, ..)| k), K::ALL);
    let ids = |list: &[WidgetControlAction]| {
        let ids: Vec<_> = list.iter().map(|a| a.id.as_str()).collect();
        ids.join(" ")
    };
    for (k, primary, arrange) in wanted {
        let (st, prefs) = (WidgetControlState::default(), WidgetControlPrefs::default());
        let d = deck_for_item(k, "i", "I", "w", st, &prefs);
        assert_eq!(ids(&d.primary_actions), primary, "{k:?}");
        let arrange = format!("grab_move move_to_wall {arrange}");
        assert_eq!(ids(&d.arrange_actions), arrange, "{k:?}");
    }
}

#[test]
fn widget_prefs_and_wall_hud_round_trip() {
    let (mut p, mut prefs) = (Project::default(), WidgetControlPrefs::default());
    let order = ["test_chime", "toggle_24h", "move_to_wall"];
    let ids = order.map(str::to_string).to_vec();
    prefs.primary_order.insert(WidgetControlKind::Clock, ids);
    write_widget_control_prefs(&mut p, &prefs);
    let re = read_widget_control_prefs(&p);
    assert_eq!(re, prefs);
    let def = WidgetControlState::default();
    let d = deck_for_item(WidgetControlKind::Clock, "c", "C", "w", def, &re);
    for (i, id) in order.iter().enumerate() {
        assert_eq!(d.primary_actions[i].id, *id);
    }
    let mut day = WallTransportHud::trigger("wall", "Vol 72%", None, false, false);
    let calm = WallTransportHud::trigger("wall", "Vol 72%", None, true, true);
    assert!(calm.opacity() < day.opacity() && day.step(1.0) && !day.step(0.6));
    assert!(day.opacity().abs() <= f32::EPSILON);
}
