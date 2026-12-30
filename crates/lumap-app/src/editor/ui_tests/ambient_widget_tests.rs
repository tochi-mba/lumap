#![allow(clippy::expect_used, reason = "test assertions")]

use super::super::panels::steps::ambient_widget_inspector::{
    APPLY_DATE_LABEL, AUTO_NEXT_LABEL, CELEBRATE_LABEL, INCLUDE_TIME_LABEL, INVALID_DATE_MSG,
    NEXT_MONTH_LABEL, PICK_DATE_LABEL, PREV_MONTH_LABEL, SHARE_WIDGET_LABEL, UNDO_FILE_TICK_LABEL,
};
use super::super::panels::steps::ambient_widgets::{
    add_widget_to_surface, allow_widget_drop, check_widget_surface_spot,
};
use super::super::panels::steps::content::{apply_tile, Tile, WidgetPreset};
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
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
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

/// What a new widget needs is said in the inspector (the wall shows a quiet picture), and so is a
/// letter the font does not have.
#[test]
fn the_inspector_says_what_the_wall_does_not() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut board = WidgetConfig::preset(WidgetKind::MessageBoard);
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Widget(board.clone()));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    h.get_by_label("Type a note, or send one from the phone remote.");
    board.text = "Hi \u{4f60}".into();
    h.state_mut()
        .editor
        .edit_source_live(&id, true, |k| *k = SourceKind::Widget(board));
    settle(&mut h);
    assert!(h
        .query_by_label("Type a note, or send one from the phone remote.")
        .is_none());
    h.get_by_label_contains(
        "The wall cannot draw these letters: U+4F60. They are left out. Pick another font or change the words.",
    );
}

#[test]
fn weather_and_todo_inspector_show_honest_empty_and_count_lines() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut wx = WidgetConfig::preset(WidgetKind::WeatherLocal);
    wx.allow_internet = false;
    let wx_id = h.state_mut().editor.add_source(SourceKind::Widget(wx));
    h.state_mut().editor.selection = Selection::Source(wx_id);
    settle(&mut h);
    h.get_by_label("No weather yet. Tick Allow internet fetch, or type today's weather below.");

    let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
    todo.text = (1..=6)
        .map(|i| format!("[x] Done {i}"))
        .chain((1..=34).map(|i| format!("[ ] Open {i}")))
        .collect::<Vec<_>>()
        .join("\n");
    let todo_id = h.state_mut().editor.add_source(SourceKind::Widget(todo));
    h.state_mut().editor.selection = Selection::Source(todo_id);
    settle(&mut h);
    h.get_by_label("Showing 6 of 40: 34 still to do.");
}

#[test]
fn countdown_validates_dates_picks_presets_and_draws_no_instructions_on_wall() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let cd = WidgetConfig::preset(WidgetKind::Countdown);
    let id = h.state_mut().editor.add_source(SourceKind::Widget(cd));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let target_date = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Widget(cfg) => cfg.target_date.clone(),
        _ => unreachable!("countdown widget"),
    };
    let field = h.get_by_role_and_label(Role::TextInput, "Target date");
    field.focus();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    field.type_text("not-a-date");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(target_date(&h), "not-a-date");
    h.get_by_label(INVALID_DATE_MSG);

    // Quick picker clears the invalid date warning.
    click(&mut h, "Pick a date");
    settle(&mut h);
    click(&mut h, "New Year");
    settle(&mut h);
    assert_eq!(target_date(&h), "New Year");
    assert!(h.query_by_label(INVALID_DATE_MSG).is_none());

    // Wall render never draws instructions: an invalid date draws the exact same quiet icon as
    // an empty date, with no words added.
    let font = lumap_sources::banner::font();
    let time = lumap_sources::widget::WidgetTime::sample();
    let mut invalid = WidgetConfig::preset(WidgetKind::Countdown);
    invalid.target_date = "not-a-date".into();
    let mut empty = WidgetConfig::preset(WidgetKind::Countdown);
    empty.target_date.clear();
    let f_invalid =
        lumap_sources::widget::render_widget_frame(&invalid, 448, 288, &time, None, font.as_ref());
    let f_empty =
        lumap_sources::widget::render_widget_frame(&empty, 448, 288, &time, None, font.as_ref());
    assert_eq!(f_invalid.rgba, f_empty.rgba);
}

#[test]
fn placing_same_widget_on_two_surfaces_makes_two_sources_unless_shared_explicitly() {
    let _settings = settings_guard();
    let mut project = demo_project();
    let s1 = project.surfaces[0].id.clone();
    let mut second = project.surfaces[0].clone();
    second.id = "door".into();
    project.surfaces.push(second);
    let s2 = "door".to_string();

    let mut editor = Editor::new(project, None);
    let tile = Tile::Widget(WidgetPreset::Widget(WidgetKind::TimerPomodoro));
    apply_tile(&mut editor, &tile, &s1);
    apply_tile(&mut editor, &tile, &s2);

    let src1 = editor.project.surface(&s1).unwrap().source.clone();
    let src2 = editor.project.surface(&s2).unwrap().source.clone();
    assert_ne!(src1, src2, "each surface must get its own widget source");

    editor.edit_source_live(&src1, true, |k| {
        if let SourceKind::Widget(w) = k {
            w.minutes = 45;
        }
    });
    let mins_of = |e: &Editor, sid: &str| match &e.project.source(sid).unwrap().kind {
        SourceKind::Widget(w) => w.minutes,
        _ => unreachable!("widget"),
    };
    assert_eq!(mins_of(&editor, &src1), 45);
    assert_ne!(mins_of(&editor, &src2), 45);

    // Explicit sharing via "Show this one here too" puts src1 on door in one undo step.
    let mut h = harness(editor);
    h.state_mut().editor.selection = Selection::Source(src1.clone());
    settle(&mut h);
    let before = h.state().editor.history.undo_len();
    click(&mut h, SHARE_WIDGET_LABEL);
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, &s2).click();
    settle(&mut h);
    assert_eq!(h.state().editor.project.surface(&s2).unwrap().source, src1);
    assert_eq!(h.state().editor.history.undo_len(), before + 1);
}

#[test]
fn todo_checkbox_toggles_item_in_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
    todo.text = "[ ] Buy milk\n[x] Feed cat".into();
    let id = h.state_mut().editor.add_source(SourceKind::Widget(todo));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let text_of = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Widget(w) => w.text.clone(),
        _ => unreachable!("todo widget"),
    };
    let before = h.state().editor.history.undo_len();
    h.get_by_role_and_label(Role::CheckBox, "Buy milk")
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::CheckBox, "Buy milk").click();
    settle(&mut h);
    assert_eq!(text_of(&h), "[x] Buy milk\n[x] Feed cat");
    assert_eq!(h.state().editor.history.undo_len(), before + 1);

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(text_of(&h), "[ ] Buy milk\n[x] Feed cat");
}

#[test]
fn timer_and_countdown_inspector_toggles_ending_flags_in_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let timer = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    let id = h.state_mut().editor.add_source(SourceKind::Widget(timer));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let cfg_of = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Widget(w) => w.clone(),
        _ => unreachable!("timer widget"),
    };
    assert!(lumap_sources::widget::endings::celebrate_enabled(&cfg_of(
        &h
    )));
    assert!(lumap_sources::widget::endings::auto_next_enabled(&cfg_of(
        &h
    )));

    let before = h.state().editor.history.undo_len();
    h.get_by_role_and_label(Role::CheckBox, CELEBRATE_LABEL)
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::CheckBox, CELEBRATE_LABEL)
        .click();
    settle(&mut h);
    assert!(!lumap_sources::widget::endings::celebrate_enabled(&cfg_of(
        &h
    )));
    assert_eq!(h.state().editor.history.undo_len(), before + 1);

    h.get_by_role_and_label(Role::CheckBox, AUTO_NEXT_LABEL)
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::CheckBox, AUTO_NEXT_LABEL)
        .click();
    settle(&mut h);
    assert!(!lumap_sources::widget::endings::auto_next_enabled(&cfg_of(
        &h
    )));
    assert_eq!(h.state().editor.history.undo_len(), before + 2);

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert!(lumap_sources::widget::endings::auto_next_enabled(&cfg_of(
        &h
    )));
}

#[test]
fn timer_done_and_countdown_past_render_distinct_ending_frames() {
    let font = lumap_sources::banner::font();
    let mut timer = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    timer.minutes = 1;
    timer.break_minutes = 5;
    let running_time = lumap_sources::widget::WidgetTime {
        elapsed: 1.0,
        timer: 30.0,
        unix: 1_781_038_800,
        utc_offset: 0,
        place: None,
    };
    let done_time = lumap_sources::widget::WidgetTime {
        timer: 61.0,
        ..running_time
    };
    let f_run = lumap_sources::widget::render_widget_frame(
        &timer,
        448,
        288,
        &running_time,
        None,
        font.as_ref(),
    );
    let f_done = lumap_sources::widget::render_widget_frame(
        &timer,
        448,
        288,
        &done_time,
        None,
        font.as_ref(),
    );
    assert_ne!(f_run.rgba, f_done.rgba);

    let mut moon = WidgetConfig::preset(WidgetKind::MoonSun);
    moon.title.clear();
    let new_moon = lumap_sources::widget::WidgetTime {
        unix: 947_182_440,
        ..running_time
    };
    let full_moon = lumap_sources::widget::WidgetTime {
        unix: 947_182_440 + 1_275_721,
        ..running_time
    };
    let fm1 =
        lumap_sources::widget::render_widget_frame(&moon, 448, 288, &new_moon, None, font.as_ref());
    let fm2 = lumap_sources::widget::render_widget_frame(
        &moon,
        448,
        288,
        &full_moon,
        None,
        font.as_ref(),
    );
    assert_ne!(fm1.rgba, fm2.rgba);
}

#[test]
fn ambient_piece_steps_aside_switch_greys_without_camera_and_turns_off_with_one() {
    use egui_kittest::kittest::NodeT;
    use lumap_core::project::PeoplePolicy;
    use lumap_session::state::step_aside::NEEDS_CAMERA_MSG;

    let _settings = settings_guard();
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let surf_id = editor.project.surfaces[0].id.clone();
    let piece_id = add_widget_to_surface(
        &mut editor,
        &surf_id,
        WidgetConfig::preset(WidgetKind::TimerPomodoro),
    )
    .expect("widget piece added");
    let src_id = editor
        .project
        .ambient
        .piece(&piece_id)
        .expect("piece exists")
        .source
        .clone();
    editor.selection = Selection::Source(src_id.clone());

    // Without camera/scan, switch is visible but greyed with the reason and Open Rig button.
    let mut h = harness(editor);
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    settle(&mut h);
    assert!(h
        .get_by_role_and_label(Role::CheckBox, PeoplePolicy::StepAside.label())
        .accesskit_node()
        .is_disabled());
    assert!(h.query_by_label(NEEDS_CAMERA_MSG).is_some());
    assert!(h.query_by_label("Open Rig").is_some());

    // Add a scan + camera name so the switch enables, then toggle it off.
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
        std::env::temp_dir().join("lumap-step-aside-ui-test"),
        "cam",
        corr,
        Gray::from_fn(16, 16, |_, _| 200),
        Gray::from_fn(16, 16, |_, _| 20),
        &Rgba::new(16, 16),
        &ScanStats::default(),
    );
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.display().to_string());
    h.state_mut().editor.scans.put(scan);
    h.state_mut()
        .editor
        .project
        .camera
        .choose_main_camera("cam-1".into());
    settle(&mut h);
    assert!(h.state().editor.camera_sees_wall_for_source(&src_id));
    assert!(h.query_by_label(NEEDS_CAMERA_MSG).is_none());
    assert!(!h
        .get_by_role_and_label(Role::CheckBox, PeoplePolicy::StepAside.label())
        .accesskit_node()
        .is_disabled());
    h.get_by_role_and_label(Role::CheckBox, PeoplePolicy::StepAside.label())
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::CheckBox, PeoplePolicy::StepAside.label())
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    let piece = h
        .state()
        .editor
        .project
        .ambient
        .pieces
        .iter()
        .find(|p| p.source == src_id)
        .expect("piece exists");
    assert_eq!(piece.people_policy, Some(PeoplePolicy::Stay));
}

#[test]
fn countdown_calendar_picker_sets_date_and_time_by_keyboard() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut cd = WidgetConfig::preset(WidgetKind::Countdown);
    cd.target_date = "2027-06-10".into();
    let id = h.state_mut().editor.add_source(SourceKind::Widget(cd));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let target_date = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Widget(cfg) => cfg.target_date.clone(),
        _ => unreachable!("countdown widget"),
    };

    // Open calendar picker by keyboard, step forward a month, and pick a day.
    h.get_by_role_and_label(Role::Button, PICK_DATE_LABEL)
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, PICK_DATE_LABEL)
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(h.query_by_label("June 2027").is_some());
    assert!(h
        .query_by_role_and_label(Role::Button, PREV_MONTH_LABEL)
        .is_some());

    h.get_by_role_and_label(Role::Button, NEXT_MONTH_LABEL)
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(h.query_by_label("July 2027").is_some());

    h.get_by_role_and_label(Role::Button, "2027-07-15").focus();
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(target_date(&h), "2027-07-15");
    assert!(h.query_by_label(INVALID_DATE_MSG).is_none());

    // Open again by keyboard, enable time beside the calendar, and apply.
    h.get_by_role_and_label(Role::Button, PICK_DATE_LABEL)
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    h.get_by_role_and_label(Role::CheckBox, INCLUDE_TIME_LABEL)
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, APPLY_DATE_LABEL)
        .focus();
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(target_date(&h), "2027-07-15 18:00");

    // Undo restores the date-only pick in one step.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(target_date(&h), "2027-07-15");
}

#[test]
fn todo_checkbox_writes_x_to_local_file_and_can_undo() {
    let _settings = settings_guard();
    let dir = std::env::temp_dir().join(format!("lumap-todo-ui-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("wall-todo.txt");
    let initial = "[ ] Water plants\n[x] Stretch\n";
    std::fs::write(&file, initial).expect("write temp todo file");

    let mut h = harness(Editor::new(demo_project(), None));
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
    todo.text.clear();
    todo.path = file.to_string_lossy().into_owned();
    let id = h.state_mut().editor.add_source(SourceKind::Widget(todo));
    h.state_mut().editor.selection = Selection::Source(id);
    settle(&mut h);

    h.get_by_role_and_label(Role::CheckBox, "Water plants")
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::CheckBox, "Water plants")
        .click();
    settle(&mut h);
    assert_eq!(
        std::fs::read_to_string(&file).expect("read ticked todo file"),
        "[x] Water plants\n[x] Stretch\n"
    );

    h.get_by_role_and_label(Role::Button, UNDO_FILE_TICK_LABEL)
        .click();
    settle(&mut h);
    assert_eq!(
        std::fs::read_to_string(&file).expect("read undone todo file"),
        initial
    );

    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn widget_drop_refuses_tiny_surface_with_reason() {
    let mut editor = Editor::new(demo_project(), None);
    let normal = editor.project.surfaces[0].id.clone();
    assert!(allow_widget_drop(&mut editor, &normal));

    let mut tiny = editor.project.surfaces[0].clone();
    tiny.id = "tiny-spot".into();
    tiny.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.11, 0.1),
            Vec2::new(0.11, 0.11),
            Vec2::new(0.1, 0.11),
        ],
    });
    editor.project.surfaces.push(tiny);
    assert!(!allow_widget_drop(&mut editor, "tiny-spot"));
    assert!(
        editor.status.contains("too small"),
        "expected refusal reason in status, got: {}",
        editor.status
    );
}
