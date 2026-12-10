use super::*;
use lumap_core::project::{GeneratorKind, NowPlaying, NowPlayingStyle, SourceKind};

fn np_panel(h: &Harness<'static, LumapApp>, id: &str) -> NowPlaying {
    match &h.state().editor.project.source(id).unwrap().kind {
        SourceKind::NowPlaying(np) => np.clone(),
        other => panic!("not a now playing panel: {other:?}"),
    }
}

#[test]
fn now_playing_inspector_switches_styles_and_toggles() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::NowPlaying(NowPlaying::default()));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    step(&mut h, "3 Content");
    assert_eq!(np_panel(&h, &id).style, NowPlayingStyle::Atelier);
    for style in [
        NowPlayingStyle::Neon,
        NowPlayingStyle::Retro,
        NowPlayingStyle::Minimal,
        NowPlayingStyle::Atelier,
    ] {
        click(&mut h, "Now playing style");
        click(&mut h, style.label());
        assert_eq!(np_panel(&h, &id).style, style);
    }
    click(&mut h, "Show album art");
    assert!(!np_panel(&h, &id).show_art);
    click(&mut h, "Show visualizer");
    assert!(!np_panel(&h, &id).show_visualizer);
    click(&mut h, "Show volume bar");
    assert!(!np_panel(&h, &id).show_volume);
    click(&mut h, "Show track progress");
    assert!(!np_panel(&h, &id).show_progress);
    click(&mut h, "Now playing colour of its own");
    assert!(np_panel(&h, &id).color.is_some());
    assert!(h.state_mut().editor.undo());
    assert!(np_panel(&h, &id).color.is_none());
}

#[test]
fn content_library_offers_widgets_scenes_and_illusions_out_of_the_box() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "3 Content");

    click(&mut h, "Scenes");
    assert!(h.query_by_label("Astrolabe vault").is_some());
    assert!(h.query_by_label("Kyoto rain window").is_some());
    click(&mut h, "Astrolabe vault");
    let src_id = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    assert!(matches!(
        h.state().editor.project.source(&src_id).unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::AstrolabeVault,
            ..
        }
    ));

    click(&mut h, "Illusions");
    assert!(h.query_by_label("Cafe wall").is_some());
    click(&mut h, "Cafe wall");
    let src_id = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    assert!(matches!(
        h.state().editor.project.source(&src_id).unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::CafeWall,
            ..
        }
    ));

    click(&mut h, "Widgets");
    assert!(h.query_by_label("Now playing").is_some());
    click(&mut h, "Now playing");
    let src_id = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    assert!(matches!(
        h.state().editor.project.source(&src_id).unwrap().kind,
        SourceKind::NowPlaying(_)
    ));
}

#[test]
fn ambient_card_adds_now_playing_and_opens_its_settings() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    click(&mut h, "Room");
    click(&mut h, "Ambient content");
    click(&mut h, "Now playing, atelier");
    click(&mut h, "Add to ambient");
    assert_eq!(h.state().editor.project.ambient.pieces.len(), 1);
    let piece = h.state().editor.project.ambient.pieces[0].clone();
    assert!(matches!(
        h.state().editor.project.source(&piece.source).unwrap().kind,
        SourceKind::NowPlaying(_)
    ));
    click(&mut h, &format!("Settings {}", piece.id));
    assert_eq!(
        h.state().editor.selection,
        Selection::Source(piece.source.clone())
    );
}
