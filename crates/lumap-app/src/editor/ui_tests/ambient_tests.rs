use super::*;
use lumap_core::ambient::Phase;
use lumap_core::project::SourceKind;

#[test]
fn the_ambient_card_adds_pieces_shows_them_and_works_while_live() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    assert!(h.query_by_label("Between shows").is_some());
    assert!(
        h.query_by_label("Empty").is_some(),
        "the pill of an empty scene"
    );
    assert!(h
        .query_by_label("Nothing in the ambient scene yet")
        .is_some());

    // The first choices are a clock on the first surface.
    click(&mut h, "Add to ambient");
    said_where(&mut h, "Add to ambient", 1);
    let p = h.state().editor.project.clone();
    assert_eq!(p.ambient.pieces.len(), 1);
    let piece = &p.ambient.pieces[0];
    assert_eq!(piece.surface, p.surfaces[0].id);
    assert!(matches!(
        p.source(&piece.source).unwrap().kind,
        SourceKind::Clock { .. }
    ));
    assert!(h.query_by_label("By hand").is_some());

    // Another surface, another piece: the first stays as it is.
    click(&mut h, "Ambient surface");
    click(&mut h, "logo");
    click(&mut h, "Ambient content");
    click(&mut h, "Clock with digits");
    click(&mut h, "Add to ambient");
    let now = h.state().editor.project.ambient.clone();
    assert_eq!(now.pieces.len(), 2);
    assert_eq!(&now.pieces[0], piece);
    assert_eq!(now.pieces[1].surface, "logo");

    // Shown by hand while editing, and sent away again.
    click(&mut h, "Room: On Now");
    for _ in 0..80 {
        h.run_steps(3);
        std::thread::sleep(std::time::Duration::from_millis(50));
        if h.state().editor.ambient.phase() == Phase::On {
            break;
        }
    }
    assert_eq!(h.state().editor.ambient.phase(), Phase::On);
    assert!(h.query_by_label("On").is_some());
    click(&mut h, "Room: Off");
    assert!(!h.state().editor.ambient.asked_for());
    assert!(!h.state().editor.project.ambient.enabled);

    // Switched on, and changed while live.
    click(&mut h, "Room: Auto Between Shows");
    assert!(h.state().editor.project.ambient.enabled);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let before = h.state().editor.project.ambient.pieces.len();
    let id = h.state().editor.project.ambient.pieces[1].id.clone();
    h.state_mut().editor.ambient_remove(&id);
    settle(&mut h);
    assert_eq!(h.state().editor.project.ambient.pieces.len(), before - 1);
    // A in show mode sends it away or brings it.
    let showing = h.state().editor.ambient.showing() || h.state().editor.ambient.asked_for();
    h.key_press(Key::A);
    settle(&mut h);
    let after = h.state().editor.ambient.asked_for();
    assert!(!(showing && after), "A toggled it");
}

/// When a click that should have left `want` pieces in the scene did not, says where the
/// control and its neighbours are, what the editor said, and whether a second click works.
fn said_where(h: &mut Harness<'static, LumapApp>, label: &str, want: usize) {
    let made = h.state().editor.project.ambient.pieces.len();
    if made >= want {
        return;
    }
    let status = h.state().editor.status.clone();
    let at = whereabouts(
        h,
        &[
            label,
            "Go live",
            "Hide coach bar",
            "Room: On Now",
            "Warm room",
            "Fireside and seasons",
            "Use what is on the wall",
            "Wake on camera motion",
            "Room canvas",
            "Ambient content",
            "Add to ambient",
            "Widget gallery",
            "Adapt to room light",
            "Resize panel",
        ],
    );
    click(h, label);
    let again = h.state().editor.project.ambient.pieces.len();
    let after = whereabouts(h, &[label, "Resize panel"]);
    h.get_by_label(label).click_accesskit();
    h.run_steps(3);
    let by_action = h.state().editor.project.ambient.pieces.len();
    panic!(
        "the click on {label:?} left {made} pieces (status {status:?}); a second click {again}; \
         the accessible action {by_action}. Before: {at}. After the second: {after}"
    );
}

#[test]
fn removing_a_piece_from_the_card_leaves_the_others() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Use what is on the wall");
    said_where(&mut h, "Use what is on the wall", 2);
    let pieces = h.state().editor.project.ambient.pieces.clone();
    assert!(pieces.len() >= 2);
    click(&mut h, &format!("Remove {}", pieces[0].id));
    assert_eq!(h.state().editor.project.ambient.pieces, pieces[1..]);
    // Undo brings it back: one step.
    h.state_mut().editor.undo();
    assert_eq!(h.state().editor.project.ambient.pieces, pieces);
}

#[test]
fn a_pieces_settings_open_in_place_and_customize_holds_style_backdrop_and_sound() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Add to ambient");
    let piece = h.state().editor.project.ambient.pieces[0].clone();
    let backdrop = format!("Backdrop {}", piece.id);

    // The drawer is folded until it is asked for: the row is the piece, when, and three buttons.
    assert!(h.query_by_label("Piece style").is_none());
    assert!(h.query_by_label(&backdrop).is_none());
    assert!(h.query_by_label("No sound attached").is_none());
    click(&mut h, &format!("Customize {}", piece.id));
    assert!(h.query_by_label("Piece style").is_some());
    assert!(h.query_by_label("No sound attached").is_some());
    click(&mut h, &backdrop);
    assert!(h.state().editor.project.ambient.pieces[0].backdrop);
    click(&mut h, "Piece style");
    click(&mut h, "Neon");
    assert_eq!(
        h.state().editor.project.ambient.pieces[0].style_pack,
        Some(lumap_core::style_pack::StylePack::Neon)
    );
    click(&mut h, &format!("Customize {}", piece.id));
    assert!(h.query_by_label(&backdrop).is_none(), "folded again");

    // Settings shows what the piece shows in the right-hand panel, with the way back.
    assert!(h.query_by_label("Room Lamp").is_some());
    click(&mut h, &format!("Settings {}", piece.id));
    assert_eq!(
        h.state().editor.selection,
        Selection::Source(piece.source.clone())
    );
    assert!(h.query_by_label("Back to Ambient").is_some());
    assert!(
        h.query_by_label("Room Lamp").is_none(),
        "the piece's settings take the panel"
    );
    click(&mut h, "Back to Ambient");
    assert_eq!(h.state().editor.selection, Selection::None);
    assert!(h.query_by_label("Room Lamp").is_some());
}

#[test]
fn a_banners_pictures_are_sized_and_framed_from_its_inspector() {
    use lumap_core::project::{FrameHarmony, PictureFrame, NOTICE_IMAGE_PEAK};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Notifications {
        speed: 2.5,
        color: [1.0; 4],
        passes: 2,
        wide: 4.0,
        images: true,
        image_peak: NOTICE_IMAGE_PEAK,
        picture: PictureFrame::default(),
        banner: lumap_core::project::BannerLook::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    design_library(&mut h);
    let picture = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Notifications { picture, .. } => *picture,
        _ => panic!("a banner"),
    };
    for label in [
        "Picture size",
        "Frame notification pictures",
        "Frame colour",
        "Words follow the frame colour",
    ] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
    click(&mut h, "Frame colour");
    click(&mut h, "Split complementary");
    assert_eq!(picture(&h).frame_harmony, FrameHarmony::Split);
    click(&mut h, "Words follow the frame colour");
    assert!(!picture(&h).text_follows_frame);
    click(&mut h, "Frame notification pictures");
    assert!(!picture(&h).frame);
    // Each change is one undo step.
    h.state_mut().editor.undo();
    assert!(picture(&h).frame);
}

#[test]
fn a_banners_style_entrance_plate_and_colours_are_set_from_its_inspector() {
    use lumap_core::project::{
        BannerEntrance, BannerLook, BannerStyle, PictureFrame, NOTICE_IMAGE_PEAK,
    };
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Notifications {
        speed: 1.8,
        color: [1.0; 4],
        passes: 4,
        wide: 3.9,
        images: true,
        image_peak: NOTICE_IMAGE_PEAK,
        picture: PictureFrame::default(),
        banner: BannerLook::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    design_library(&mut h);
    let look = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Notifications { banner, .. } => *banner,
        _ => panic!("a banner"),
    };
    for label in [
        "Banner style",
        "Banner entrance",
        "Backing plate behind the words",
        "A colour for each app",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    click(&mut h, "Banner entrance");
    click(&mut h, "Letters rise");
    assert_eq!(look(&h).entrance, BannerEntrance::Rise);
    click(&mut h, "Backing plate behind the words");
    assert!(!look(&h).plate);
    click(&mut h, "A colour for each app");
    assert!(!look(&h).app_colours);
    click(&mut h, "Banner style");
    click(&mut h, "Plain (one line)");
    assert_eq!(look(&h).style, BannerStyle::Plain);
    // Each change is one undo step.
    h.state_mut().editor.undo();
    assert_eq!(look(&h).style, BannerStyle::Rich);
    assert!(!look(&h).app_colours);
}

#[test]
fn ambient_one_click_presets_populate_and_show_live_and_yield_to_content() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Ambient");
    assert!(h.query_by_label("Atmosphere").is_some());

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Warm room");
    let p = h.state().editor.project.clone();
    assert!(!p.ambient.pieces.is_empty());
    assert!(p.ambient.enabled);
    // A backdrop behind, the room lamp held at the atmosphere's shade, its sound: one step.
    assert!(p.ambient.pieces[0].backdrop);
    assert_eq!(
        p.game.lightbar.ambient_lamp,
        lumap_core::game::AmbientLampMode::Fixed
    );
    assert!(p.ambient.pieces[0].sound.is_some());
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(h.state().editor.ambient.asked_for() || h.state().editor.ambient.showing());
    assert!(h.query_by_label("Hide ambient").is_some());

    // Applying a Room effect in Step 3 hides the ambient preview so the new content shows at once.
    design_library(&mut h);
    click(&mut h, "Snow that settles");
    assert!(!h.state().editor.ambient.asked_for());
}

#[test]
fn the_room_canvas_picks_a_piece_not_the_surface_and_its_inspector_edits_it() {
    use lumap_core::project::{BlendMode, DAY_PARTS};
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut editor = Editor::new(project, None);
    // A clock over the whole left wall, which covers the middle of the left projector.
    let clock = SourceKind::Clock {
        face: lumap_core::project::ClockFace::Analog,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.0,
        wide: false,
    };
    editor
        .ambient_put(crate::editor::state::ambient::Put {
            id: "lamp".into(),
            surface: "wall-left".into(),
            content: crate::editor::state::ambient::Content::Kind(clock),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    let mut h = harness(editor);
    workspace(&mut h, "Ambient");
    assert!(
        h.query_by_label("Piece lamp").is_none(),
        "nothing picked yet"
    );

    // A click in the middle of the canvas picks the piece, not the wall under it.
    click(&mut h, "Room canvas");
    assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("lamp"));
    assert_eq!(h.state().editor.selection, Selection::None);
    assert!(h.query_by_label("Piece lamp").is_some());

    let piece = |h: &Harness<'static, LumapApp>| {
        h.state()
            .editor
            .project
            .ambient
            .piece("lamp")
            .unwrap()
            .clone()
    };
    click(&mut h, "Piece visible");
    assert!(!piece(&h).visible);
    click(&mut h, "Piece backdrop");
    assert!(piece(&h).backdrop);
    click(&mut h, "Piece blend");
    click(&mut h, "Brighten (add)");
    assert_eq!(piece(&h).blend_mode, BlendMode::Add);

    // The day strip takes several parts at once, and All day clears them.
    click(&mut h, "Show at Morning");
    // Night runs over midnight: its late cell is the strip's last, at the panel's right edge,
    // where the floating scroll bar used to take the click.
    click(&mut h, "Show at Night");
    let p = piece(&h);
    assert!(
        p.in_part(&DAY_PARTS[1]) && p.in_part(&DAY_PARTS[7]),
        "{:?}",
        p.spans()
    );
    assert_eq!(p.spans().len(), 2);
    click(&mut h, "Piece all day");
    assert!(piece(&h).spans().is_empty());

    // A layer goes over it and comes off again.
    click(&mut h, "Add layer");
    click(&mut h, "Starfield");
    assert_eq!(piece(&h).layers.len(), 1);
    // Remove ends its row and Done sits at the inspector's right edge: both under the panel's
    // old floating scroll bar, which took a pointer click there (now a solid bar beside them).
    click(&mut h, "Remove layer layer-1");
    assert!(piece(&h).layers.is_empty());

    // A widget chip clicked drops in the middle of the picked piece's surface, in a zone.
    click(&mut h, "Drop Digits clock on the room");
    let pieces = h.state().editor.project.ambient.pieces.clone();
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[1].surface, "wall-left");
    assert!(pieces[1].zone.is_some());
    assert_eq!(
        h.state().editor.ambient_selected.as_deref(),
        Some(pieces[1].id.as_str())
    );
    click(&mut h, "Send piece back");
    assert_eq!(h.state().editor.project.ambient.pieces[0].id, pieces[1].id);
    click(&mut h, "Close piece inspector");
    assert!(h.state().editor.ambient_selected.is_none());
}

#[test]
fn the_living_room_suites_have_cards_and_go_up_from_the_palette() {
    use crate::editor::state::ambient::AmbientPreset;
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Ambient");
    for preset in AmbientPreset::ALL {
        assert!(h.query_by_label(preset.label()).is_some(), "{preset:?}");
    }
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().panels.palette.open);
    h.state_mut().panels.palette.query = "Ambient preset: Breath and sanctuary".into();
    h.state_mut().panels.palette.selected = 0;
    settle(&mut h);
    let steps = h.state().editor.history.undo_len();
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(!h.state().panels.palette.open);
    let p = h.state().editor.project.clone();
    assert_eq!(
        p.game.lightbar.effect,
        lumap_core::game::LampEffect::BreathSync
    );
    assert!(p.game.lightbar.breath_rumble);
    assert!(!p.ambient.pieces.is_empty());
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
}

#[test]
fn atmospheres_theme_and_the_room_switch_work_from_the_live_lock_console() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut h = harness(Editor::new(project, None));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label("LIVE LOCK").is_some());
    click(&mut h, "Atmosphere Rainy day");
    let p = h.state().editor.project.clone();
    assert_eq!(p.ambient.pieces.len(), 3);
    assert_eq!(
        p.ambient.style_pack,
        Some(lumap_core::style_pack::StylePack::RetroLcd)
    );
    assert!(h.state().editor.show_mode, "still live");
    click(&mut h, "Style");
    click(&mut h, "Neon");
    assert_eq!(
        h.state().editor.project.ambient.style_pack,
        Some(lumap_core::style_pack::StylePack::Neon)
    );
    click(&mut h, "Room: Off");
    assert!(!h.state().editor.project.ambient.enabled);
    click(&mut h, "Room: Auto Between Shows");
    assert!(h.state().editor.project.ambient.enabled);
}

#[test]
fn presence_is_switched_on_from_the_card_and_resume_auto_ends_a_manual_override() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Add to ambient");
    assert!(
        h.query_by_label("Rest after quiet").is_none(),
        "off: no settings"
    );
    click(&mut h, "Wake on camera motion");
    assert!(h.state().editor.project.ambient.presence.enabled);
    // The badge says what presence makes of the room (Manual only with no camera picture).
    assert!([
        "Manual only",
        "Cannot see",
        "Active",
        "Greeting",
        "Resting",
        "Dark"
    ]
    .iter()
    .any(|s| h.query_by_label(&format!("Presence: {s}")).is_some()));
    assert!(h.query_by_label("Less sensitive").is_some());
    assert!(h.query_by_label("Normal").is_some());
    assert!(h.query_by_label("More sensitive").is_some());
    h.get_by_label("More sensitive").click_accesskit();
    settle(&mut h);
    assert!((h.state().editor.project.ambient.presence.motion_threshold - 0.03).abs() < 1e-6);
    h.get_by_label("Less sensitive").click_accesskit();
    settle(&mut h);
    assert!((h.state().editor.project.ambient.presence.motion_threshold - 0.12).abs() < 1e-6);
    h.get_by_label("Normal").click_accesskit();
    settle(&mut h);
    assert!((h.state().editor.project.ambient.presence.motion_threshold - 0.06).abs() < 1e-6);
    h.get_by_label("Presence fine tuning").scroll_to_me();
    settle(&mut h);
    // Not by the pointer: the card's lines come and go with what presence sees, which moves it.
    h.get_by_label("Presence fine tuning").click_accesskit();
    h.run_steps(20);
    assert!(h.query_by_label("Rest after quiet").is_some());
    assert!(h.query_by_label("Override ends after empty").is_some());

    // On Now by hand is the room taken over; Resume Auto hands it back.
    click(&mut h, "Room: On Now");
    assert!(h.state().editor.presence.takeover.is_some());
    assert!(h.query_by_label("Manual override active").is_some());
    click(&mut h, "Resume Auto");
    assert!(h.state().editor.presence.takeover.is_none());
    assert!(h.query_by_label("Manual override active").is_none());
    assert_eq!(
        h.state().editor.room_mode(),
        crate::editor::state::ambient_studio::RoomMode::Auto
    );
}

/// The pointer's sound no longer offers a file it never played. An old show that chose it opens
/// without a word, is called what it plays, and keeps what it held when it is saved.
#[test]
fn the_pointers_custom_loop_is_gone_and_an_old_show_that_has_it_opens_whole() {
    const PICKER: &str = "Gyro pointer audio";
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.lumap.toml");
    let demo = demo_project().to_toml().unwrap();
    std::fs::write(&path, &demo).unwrap();
    let said = Editor::open(&path).unwrap().status;
    let old = format!(
        "{demo}\n[followers.grab.gyro_audio]\nstyle = \"custom_loop\"\n\
         custom_loop_path = \"audio/beam.ogg\"\n"
    );
    std::fs::write(&path, old).unwrap();
    let editor = Editor::open(&path).unwrap();
    assert_eq!(editor.status, said, "nothing to say about it");
    let mut h = harness(editor);
    workspace(&mut h, "Ambient");
    let picked = |h: &Harness<'static, LumapApp>| {
        h.get_by_role_and_label(Role::ComboBox, PICKER)
            .value()
            .unwrap()
    };
    assert_eq!(picked(&h), "Plain tone");
    assert!(h.query_by_label("Gyro audio volume").is_some());
    assert!(h.query_by_label("Custom loop file").is_none());

    // Another edit of the same card, saved: the old choice and its file are still in the show.
    click(&mut h, "Wall edge detents");
    assert!(!h.state().editor.grab_config().gyro_audio.edge_detents);
    h.state_mut().save();
    settle(&mut h);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("edge_detents = false"), "{saved}");
    assert!(saved.contains("style = \"custom_loop\""), "{saved}");
    assert!(saved.contains("audio/beam.ogg"), "{saved}");

    // The list has the other sounds, in their order, and not that one under either name.
    click(&mut h, PICKER);
    let tops: Vec<f32> = [
        "Air shimmer",
        "Laser hum",
        "Glass harp",
        "Water ripple",
        "Soft synth",
    ]
    .iter()
    .map(|style| h.get_by_label(style).rect().top())
    .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    assert!(h.query_by_label("Custom loop").is_none());
    assert!(h.query_by_label("Plain tone").is_none());
    click(&mut h, "Laser hum");
    assert_eq!(picked(&h), "Laser hum");
    assert!(h.query_by_label("Custom loop file").is_none());
}
