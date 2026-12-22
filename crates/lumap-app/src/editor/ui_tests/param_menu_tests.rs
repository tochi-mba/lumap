//! The right-click menu every parameter slider and toggle shares, and the top bar's own: reset
//! in one undo step, MIDI and camera learn, forgetting what was learned, copying the OSC
//! address; Blackout's and the output pill's shortcuts.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::panels::param_menu::{
    clear_camera_label, clear_midi_label, copied_status, hold_label, reset_label, CAMERA_LEARN,
    COPY_OSC, FADE_BACK, FADE_TO_BLACK, HELP_FOR_THIS, IDENTIFY_ALL, MASTER_TO_BLACK, MIDI_LEARN,
    STAGE_LAYOUT, STOP_MIDI_LEARN, TOGGLE_BLACKOUT,
};
use egui_kittest::kittest::NodeT;
use lumap_core::cammap::{CamKey, CamMapping};
use lumap_core::midimap::MidiMode;

/// Right-clicks the control with `role` named `label`, scrolled into view.
fn menu_on(h: &mut Harness<'static, LumapApp>, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).scroll_to_me();
    h.run_steps(22);
    h.get_by_role_and_label(role, label).scroll_to_me();
    h.run_steps(22);
    // Hover, press and release on frames of their own, the way the canvas menus are opened:
    // a press and release inside one frame does not open a context menu.
    let at = h.get_by_role_and_label(role, label).rect().center();
    right_click_at(h, at);
}

fn master(h: &Harness<'static, LumapApp>) -> f64 {
    h.state().editor.project.master
}

fn undo_len(h: &Harness<'static, LumapApp>) -> usize {
    h.state().editor.history.undo_len()
}

/// Perform's safety bus has the one Master fader at this width.
fn on_perform() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    h
}

#[test]
fn a_faders_menu_resets_it_in_one_undo_step_and_copies_its_address() {
    let _settings = settings_guard();
    let mut h = on_perform();
    h.state_mut().editor.project.master = 0.4;
    settle(&mut h);

    let before = undo_len(&h);
    menu_on(&mut h, Role::Slider, "Master");
    assert!(
        (master(&h) - 0.4).abs() < 1e-9,
        "the right-click opens the menu without moving the fader, got {}",
        master(&h)
    );
    assert_eq!(undo_len(&h), before);
    item(&mut h, &reset_label("1.00"));
    assert!((master(&h) - 1.0).abs() < 1e-9, "got {}", master(&h));
    assert_eq!(undo_len(&h), before + 1, "one undo step");
    assert!(h.state_mut().editor.undo());
    assert!((master(&h) - 0.4).abs() < 1e-9);

    // Master's own item: nothing at once.
    menu_on(&mut h, Role::Slider, "Master");
    item(&mut h, MASTER_TO_BLACK);
    assert!(master(&h).abs() < 1e-9);
    assert!(!h.state().editor.project.blackout, "Blackout is untouched");

    menu_on(&mut h, Role::Slider, "Master");
    item(&mut h, COPY_OSC);
    assert_eq!(h.state().editor.status, copied_status("/show/master"));
}

#[test]
fn a_faders_menu_arms_midi_learn_over_its_range_and_clears_what_was_learned() {
    let _settings = settings_guard();
    let mut h = on_perform();
    menu_on(&mut h, Role::Slider, "Music level");
    item(&mut h, MIDI_LEARN);
    assert_eq!(
        h.state().editor.midi_learn,
        Some(("/music/volume".to_string(), MidiMode::Fader))
    );
    assert_eq!(h.state().editor.midi_learn_range, Some((0.0, 1.0)));

    // Armed, the same item stops it.
    menu_on(&mut h, Role::Slider, "Music level");
    item(&mut h, STOP_MIDI_LEARN);
    assert_eq!(h.state().editor.midi_learn, None);

    // A control learned, then forgotten from the menu: undo brings it back.
    h.state_mut()
        .editor
        .arm_midi_learn("/music/volume", MidiMode::Fader);
    let event = lumap_core::midimap::parse(&[0xB0, 7, 64]).unwrap();
    h.state_mut().editor.handle_midi_event(event, 0.0);
    assert_eq!(h.state().editor.project.midi.mappings.len(), 1);
    settle(&mut h);
    menu_on(&mut h, Role::Slider, "Music level");
    item(&mut h, &clear_midi_label(1));
    assert!(h.state().editor.project.midi.mappings.is_empty());
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.midi.mappings.len(), 1);
}

#[test]
fn a_faders_menu_arms_camera_learn_and_clears_its_zones() {
    let _settings = settings_guard();
    let mut h = on_perform();
    menu_on(&mut h, Role::Slider, "Master");
    item(&mut h, CAMERA_LEARN);
    assert_eq!(
        h.state()
            .editor
            .cam_learn
            .as_ref()
            .map(|l| (l.address.as_str(), l.mode)),
        Some(("/show/master", MidiMode::Fader))
    );
    h.state_mut().editor.cam_learn = None;

    h.state_mut()
        .editor
        .project
        .camera
        .map
        .mappings
        .push(CamMapping {
            key: CamKey::Zone {
                zone: "door".into(),
            },
            address: "/show/master".into(),
            mode: MidiMode::Fader,
            min: 0.0,
            max: 1.0,
        });
    settle(&mut h);
    menu_on(&mut h, Role::Slider, "Master");
    item(&mut h, &clear_camera_label(1));
    assert!(h.state().editor.project.camera.map.mappings.is_empty());
}

#[test]
fn a_toggle_and_a_percent_slider_reset_from_their_menus() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    {
        let s = h
            .state_mut()
            .editor
            .project
            .surface_mut("wall-left")
            .unwrap();
        s.visible = false;
        s.opacity = 0.5;
    }
    settle(&mut h);

    menu_on(&mut h, Role::CheckBox, "Visible");
    item(&mut h, &reset_label("On"));
    assert!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .visible
    );

    // Switches learn as switches.
    menu_on(&mut h, Role::CheckBox, "Visible");
    item(&mut h, MIDI_LEARN);
    assert_eq!(
        h.state().editor.midi_learn,
        Some(("/surface/wall-left/visible".to_string(), MidiMode::Switch))
    );
    h.state_mut().editor.cancel_midi_learn();

    // Opacity shows its default the way it shows itself, in percent.
    menu_on(&mut h, Role::Slider, "Opacity");
    item(&mut h, &reset_label("100%"));
    let opacity = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .opacity;
    assert!((opacity - 1.0).abs() < 1e-9, "got {opacity}");
}

#[test]
fn reset_is_greyed_out_with_a_reason_at_the_default() {
    let _settings = settings_guard();
    let mut h = on_perform();
    menu_on(&mut h, Role::Slider, "Master");
    let label = reset_label("1.00");
    let reset = h.get_all_by_label(&label).last().unwrap();
    assert!(
        reset.accesskit_node().is_disabled(),
        "Master starts at its default"
    );
}

#[test]
fn the_top_bars_blackout_and_output_pill_have_menus() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));

    menu_on(&mut h, Role::Button, "Blackout");
    item(&mut h, TOGGLE_BLACKOUT);
    assert!(h.state().editor.project.blackout);

    menu_on(&mut h, Role::Button, "End blackout");
    item(&mut h, hold_label(false));
    assert!(h.state().editor.stage.wall_held);

    // The output pill reads BLACKOUT while the wall is black; lift it first.
    h.state_mut().editor.project.blackout = false;
    settle(&mut h);
    h.get_by_label("Output: Off").click_secondary();
    settle(&mut h);
    item(&mut h, IDENTIFY_ALL);
    assert!(h
        .state_mut()
        .editor
        .identify_active(std::time::Instant::now()));

    h.get_by_label("Output: Off").click_secondary();
    settle(&mut h);
    item(&mut h, STAGE_LAYOUT);
    assert_eq!(h.state().panels.workspace.label(), "Rig");
}

#[test]
fn a_banners_sliders_have_the_parameter_menu_and_reset_to_a_fresh_banner() {
    use lumap_core::project::{BannerLook, PictureFrame, SourceKind};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Content");
    let id = h.state_mut().editor.add_source(SourceKind::Notifications {
        speed: 6.0,
        color: [1.0; 4],
        passes: 5,
        wide: 4.0,
        images: true,
        image_peak: 0.6,
        picture: PictureFrame::default(),
        banner: BannerLook::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    let banner = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Notifications { speed, passes, .. } => (f64::from(*speed), *passes),
        _ => unreachable!(),
    };

    let before = undo_len(&h);
    menu_on(&mut h, Role::Slider, "Scroll speed");
    assert!(
        (banner(&h).0 - 6.0).abs() < 1e-6,
        "the right-click opens the menu without moving the slider, got {:?}",
        banner(&h)
    );
    item(&mut h, &reset_label("2.50"));
    assert!((banner(&h).0 - 2.5).abs() < 1e-6, "got {:?}", banner(&h));
    assert_eq!(undo_len(&h), before + 1, "one undo step");

    menu_on(&mut h, Role::Slider, "Passes");
    assert_eq!(banner(&h).1, 5, "the right-click leaves the passes be");
    item(&mut h, COPY_OSC);
    assert_eq!(
        h.state().editor.status,
        copied_status(&format!("/source/{id}/passes"))
    );
}

/// Where a running Master fade is headed, if one runs.
fn fading_to(h: &Harness<'static, LumapApp>) -> Option<f64> {
    h.state().editor.master_fade.fade.map(|f| f.to)
}

#[test]
fn masters_and_blackouts_menus_start_a_timed_fade_to_black_and_back() {
    let _settings = settings_guard();
    let mut h = on_perform();
    h.state_mut().editor.project.master = 0.8;
    settle(&mut h);

    menu_on(&mut h, Role::Slider, "Master");
    item(&mut h, FADE_TO_BLACK);
    // The show clock keeps running between frames, so the fade may be part way or over.
    assert!(
        fading_to(&h).is_some_and(|to| to.abs() < 1e-9) || master(&h).abs() < 1e-9,
        "a fade to black runs, got {:?} at {}",
        fading_to(&h),
        master(&h)
    );
    assert!(
        (h.state().editor.master_fade.restore.unwrap() - 0.8).abs() < 1e-9,
        "it remembers where Master was"
    );
    // Run it to its end on the show clock.
    h.state_mut().editor.tick_master_fade(1e12);
    assert!(master(&h).abs() < 1e-9, "got {}", master(&h));
    assert!(!h.state().editor.project.blackout, "Blackout is untouched");
    settle(&mut h);

    // Blackout's menu brings it back to where it was.
    menu_on(&mut h, Role::Button, "Blackout");
    item(&mut h, FADE_BACK);
    assert!(
        fading_to(&h).is_some_and(|to| (to - 0.8).abs() < 1e-9) || (master(&h) - 0.8).abs() < 1e-9,
        "a fade back runs, got {:?} at {}",
        fading_to(&h),
        master(&h)
    );
    h.state_mut().editor.tick_master_fade(1e12);
    assert!((master(&h) - 0.8).abs() < 1e-9, "got {}", master(&h));
}

/// The source inspector of a new source of `kind`, in the Library.
fn inspect(h: &mut Harness<'static, LumapApp>, kind: lumap_core::project::SourceKind) -> String {
    let id = h.state_mut().editor.add_source(kind);
    h.state_mut().editor.selection = Selection::Source(id.clone());
    design_library(h);
    // The preview is inserted above the controls when the first frame arrives.
    // On Windows the clock first waits for the background time-zone lookup.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while h.state().editor.sources.frame(&id).is_none() {
        assert!(std::time::Instant::now() < deadline, "no preview for {id}");
        std::thread::sleep(std::time::Duration::from_millis(16));
        h.step();
    }
    settle(h);
    id
}

fn widget(h: &Harness<'static, LumapApp>, id: &str) -> lumap_core::project::WidgetConfig {
    match &h.state().editor.project.source(id).unwrap().kind {
        lumap_core::project::SourceKind::Widget(w) => w.clone(),
        other => panic!("not a widget: {other:?}"),
    }
}

#[test]
fn the_widget_inspectors_sliders_have_the_parameter_menu_and_its_newer_controls_work() {
    use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = inspect(
        &mut h,
        SourceKind::Widget(WidgetConfig {
            peak: 0.4,
            ..WidgetConfig::preset(WidgetKind::AudioScope)
        }),
    );

    // The brightness cap: the right-click opens the menu and leaves the cap be; Reset goes to
    // a fresh widget's cap, as one undo step.
    let before = undo_len(&h);
    menu_on(&mut h, Role::Slider, "Widget brightness cap");
    assert!(
        (widget(&h, &id).peak - 0.4).abs() < 1e-6,
        "got {}",
        widget(&h, &id).peak
    );
    item(&mut h, &reset_label("1.00"));
    assert!(
        (widget(&h, &id).peak - 1.0).abs() < 1e-6,
        "got {}",
        widget(&h, &id).peak
    );
    assert_eq!(undo_len(&h), before + 1, "one undo step");
    menu_on(&mut h, Role::Slider, "Widget brightness cap");
    item(&mut h, COPY_OSC);
    assert_eq!(
        h.state().editor.status,
        copied_status(&format!("/source/{id}/peak"))
    );

    // The Audio scope's look.
    assert_eq!(widget(&h, &id).mode_name(), "vinyl");
    click(&mut h, "Widget mode");
    click(&mut h, "Radial spectrum");
    assert_eq!(widget(&h, &id).mode, "radial");

    // A timer's minutes have the menu too.
    h.state_mut().editor.edit_source(&id, |k| {
        *k = SourceKind::Widget(WidgetConfig {
            minutes: 40,
            ..WidgetConfig::preset(WidgetKind::TimerPomodoro)
        });
    });
    settle(&mut h);
    menu_on(&mut h, Role::Slider, "Minutes");
    assert_eq!(
        widget(&h, &id).minutes,
        40,
        "the right-click leaves the minutes be"
    );
    item(&mut h, MIDI_LEARN);
    assert_eq!(
        h.state().editor.midi_learn,
        Some((format!("/source/{id}/minutes"), MidiMode::Fader))
    );
    h.state_mut().editor.cancel_midi_learn();

    // A Habit grid checks today in, and takes it back.
    h.state_mut().editor.edit_source(&id, |k| {
        *k = SourceKind::Widget(WidgetConfig::preset(WidgetKind::HabitGrid));
    });
    settle(&mut h);
    click(&mut h, "Check in today");
    assert_eq!(widget(&h, &id).checkins.len(), 1);
    click(&mut h, "Undo today's check-in");
    assert!(widget(&h, &id).checkins.is_empty());
}

#[test]
fn a_colour_buttons_menu_resets_all_four_parts_in_one_step_and_copies_their_paths() {
    use crate::editor::panels::param_menu::colour::{
        copied_colour_status, COPY_COLOUR_OSC, RESET_COLOUR,
    };
    use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
    let _settings = settings_guard();
    // egui's own colour picker draws its copy button with a clipboard emoji that no font of
    // ours holds: the theme draws it (theme::clipboard_rasterizer), so the test's
    // panic-on-missing-glyph policy stays on while the picker is open.
    let mut h = harness(Editor::new(demo_project(), None));
    let id = inspect(
        &mut h,
        SourceKind::Widget(WidgetConfig {
            color: [0.1, 0.2, 0.3, 0.4],
            ..WidgetConfig::preset(WidgetKind::QuoteOfDay)
        }),
    );
    let fresh = WidgetConfig::preset(WidgetKind::QuoteOfDay).color;
    let before = undo_len(&h);
    menu_on(&mut h, Role::ColorWell, "Accent colour");
    item(&mut h, RESET_COLOUR);
    let now = widget(&h, &id).color;
    assert!(
        now.iter()
            .zip(fresh.iter())
            .all(|(a, b)| (a - b).abs() < 1e-6),
        "got {now:?}"
    );
    // Opening the inspector leaves a live edit open that lands with the next step, so the
    // count can rise by two; what matters is that one undo gives the old colour back whole.
    assert!(undo_len(&h) > before, "the reset is undoable");
    assert!(h.state_mut().editor.undo());
    let back = widget(&h, &id).color;
    assert!(
        (back[0] - 0.1).abs() < 1e-6 && (back[3] - 0.4).abs() < 1e-6,
        "got {back:?}"
    );
    settle(&mut h);

    menu_on(&mut h, Role::ColorWell, "Accent colour");
    item(&mut h, COPY_COLOUR_OSC);
    assert_eq!(h.state().editor.status, copied_colour_status(&id));
}

#[test]
fn a_clocks_glow_slider_has_the_parameter_menu() {
    use lumap_core::project::SourceKind;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = inspect(
        &mut h,
        SourceKind::Clock {
            face: lumap_core::project::ClockFace::default(),
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.6,
            wide: false,
        },
    );
    let glow = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Clock { glow, .. } => *glow,
        _ => unreachable!(),
    };
    menu_on(&mut h, Role::Slider, "Clock glow");
    assert!(
        (glow(&h) - 0.6).abs() < 1e-6,
        "the right-click leaves the glow be"
    );
    item(&mut h, &reset_label("0.00"));
    assert!(glow(&h).abs() < 1e-6, "got {}", glow(&h));
}

#[test]
fn help_for_this_uses_terms_json_and_obeys_projector_safety_rules() {
    use crate::editor::panels::dialogs::help_topics::{close_sheet, is_sheet_open};
    let _settings = settings_guard();
    let mut h = on_perform();
    // With a projector window open, clicking "Help for this" opens the QR sheet instead of a browser.
    h.state_mut().live.placed_checked_for_show = true;
    // Open the menu before the test harness embeds the projector over the controls.
    menu_on(&mut h, Role::Slider, "Master");
    h.state_mut().editor.open_outputs.push("left".into());
    item(&mut h, HELP_FOR_THIS);
    assert!(is_sheet_open(&h.ctx));
    assert!(h.query_by_label("master").is_some());
    close_sheet(&h.ctx);
    settle(&mut h);

    // In show mode, "Help for this" is disabled and never opens a browser or sheet.
    h.state_mut().editor.enter_show_mode();
    // In headless mode the projector windows would cover the live console.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    menu_on(&mut h, Role::Slider, "Master");
    let help_btn = h.get_all_by_label(HELP_FOR_THIS).last().unwrap();
    assert!(help_btn.accesskit_node().is_disabled());
}
