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

#[test]
fn widget_prefs_and_wall_hud_round_trip() {
    let (mut p, mut prefs) = (Project::default(), WidgetControlPrefs::default());
    let order = ["test_chime", "toggle_24h", "move_to_wall"];
    prefs.set_primary_actions(WidgetControlKind::Clock, order.map(str::to_string).to_vec());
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
