use super::super::panels::steps::ambient_widgets::{
    add_widget_to_surface, check_widget_surface_spot,
};
use super::super::scan::ScanData;
use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::{correspondence::Correspondence, graycode::ScanStats, Gray, Rgba};

#[test]
fn ambient_widget_gallery_adds_widget_to_surface_and_refuses_blurry_or_tiny_spots() {
    let project = demo_project();
    let target_surface = project.surfaces[0].id.clone();

    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Ambient");
    settle(&mut h);

    // The Widget Gallery starts folded: open it, then click "Add Timer & Pomodoro".
    click(&mut h, "Widget gallery");
    settle(&mut h);
    click(&mut h, "Add Timer & Pomodoro");
    settle(&mut h);

    let has_widget = h.state().editor.project.ambient.pieces.iter().any(|p| {
        p.surface == target_surface
            && h.state()
                .editor
                .project
                .source(&p.source)
                .is_some_and(|s| matches!(s.kind, SourceKind::Widget(ref w) if w.kind == WidgetKind::TimerPomodoro))
    });
    assert!(
        has_widget,
        "clicking gallery Add button should place a TimerPomodoro widget piece"
    );

    // Tiny surface (< 48x32 projector px) must be refused.
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let mut tiny = editor.project.surfaces[0].clone();
    tiny.id = "tiny-spot".into();
    tiny.output = out_id.clone();
    tiny.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.11, 0.1),
            Vec2::new(0.11, 0.11),
            Vec2::new(0.1, 0.11),
        ],
    });
    editor.project.surfaces.push(tiny);
    let err = add_widget_to_surface(
        &mut editor,
        "tiny-spot",
        WidgetConfig::preset(WidgetKind::QuoteOfDay),
    )
    .unwrap_err();
    assert!(err.contains("too small"), "unexpected error: {err}");

    // Surface inside a severely blurry focus-map zone must also be refused.
    let mut surf_rect = editor.project.surfaces[0].clone();
    surf_rect.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.5, 0.1),
            Vec2::new(0.5, 0.5),
            Vec2::new(0.1, 0.5),
        ],
    });
    editor.project.surfaces[0] = surf_rect;
    let corr = Correspondence {
        cam_w: 16,
        cam_h: 16,
        proj_w: 1920,
        proj_h: 1080,
        proj: vec![[500.0, 400.0]; 256],
        confidence: vec![200; 256],
        band: vec![5; 256],
    };
    let scan = ScanData::build(
        &out_id,
        std::env::temp_dir().join("lumap-blurry-widget-test"),
        "cam",
        corr,
        Gray::from_fn(16, 16, |_, _| 200),
        Gray::from_fn(16, 16, |_, _| 20),
        &Rgba::new(16, 16),
        &ScanStats::default(),
    );
    editor.scans.put(scan);

    let blur_err = check_widget_surface_spot(&editor, &target_surface).unwrap_err();
    assert!(
        blur_err.contains("blurry"),
        "expected blurry spot refusal, got: {blur_err}"
    );
}

/// A widget's file is set by the owner at the computer: typed in the inspector, it is one undo
/// step and undoes. (A phone, OSC and the rest are refused: `lumap-session`'s `owner_only`.)
#[test]
fn the_owner_sets_a_widget_file_in_the_inspector_and_it_undoes() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Widget(WidgetConfig::preset(
            WidgetKind::TodoList,
        )));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    let path = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Widget(cfg) => cfg.path.clone(),
        _ => unreachable!("a widget"),
    };
    assert_eq!(path(&h), "");
    let before = h.state().editor.history.undo_len();
    h.get_by_role_and_label(Role::TextInput, "Local folder / file")
        .scroll_to_me();
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, "Local folder / file");
    field.focus();
    field.type_text("notes/todo.txt");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(path(&h), "notes/todo.txt");
    assert_eq!(h.state().editor.history.undo_len(), before + 1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(path(&h), "", "undo takes the file away again");
}

/// The timer's sound card holds only what changes something: a pin that is due rings whatever a
/// timer's settings say, so no box there claims to turn it off.
#[test]
fn a_timers_sound_card_has_no_box_for_the_memory_pins_chime() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut editor = Editor::new(project, None);
    editor
        .ambient_put(crate::editor::state::ambient::Put {
            id: "timer".into(),
            surface: "wall-left".into(),
            content: crate::editor::state::ambient::Content::Kind(SourceKind::Widget(
                WidgetConfig::preset(WidgetKind::TimerPomodoro),
            )),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    let mut h = harness(editor);
    workspace(&mut h, "Ambient");
    click(&mut h, "Room canvas");
    assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("timer"));

    click(&mut h, "Piece audio & chimes");
    click(&mut h, "Soft Quartz (timer)");
    assert!(h.query_by_label("Timer cues").is_some());
    assert!(h.query_by_label("Memory-pin countdown chime").is_none());

    // The box beside it does what it says, and stays.
    let rings = |h: &Harness<'static, LumapApp>| {
        let piece = h.state().editor.project.ambient.piece("timer").unwrap();
        piece.audio.timer_cues.completion_chime
    };
    assert!(rings(&h));
    click(&mut h, "Work / break completion chime");
    assert!(!rings(&h));
}
