//! "Try your hands" through the real UI: its doors, what it says in each state, the signs it
//! ticks, the ways out, the switch that stops following hands, the button that brings wiped paint
//! back, and the ring on a projector's own window in a live show.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::try_hand::{
    HandNews, BRING_BACK, DONE, FOLLOW, RING_LIVE, SET_FOR_HANDS, TRY_HAND,
};
use lumap_core::cammap::Gesture;
use lumap_core::project::{Brush, PaintInput, SourceKind};
use lumap_session::hand_sight::HandSight;
use lumap_session::hand_watch::SignNow;
use lumap_session::vision::Seen;
use lumap_vision::fake_hand::{hand, Held};
use lumap_vision::gestures::{AlmostSign, GestureReading, Lacks};

fn news(sight: HandSight) -> HandNews {
    HandNews {
        sight,
        sign: None,
        wanted: true,
        seen: None,
        mirrored: false,
        frame: None,
    }
}

fn show(h: &mut Harness<'static, LumapApp>, news: HandNews) {
    h.state_mut().panels.try_hand.pretend = Some(news);
    settle(h);
}

/// Presses the one door on the screen, checks that the window opened, and closes it again.
fn through_the_door(h: &mut Harness<'static, LumapApp>) {
    h.get_by_role_and_label(Role::Button, TRY_HAND)
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::Button, TRY_HAND)
        .click_accesskit();
    settle(h);
    assert!(h.state().panels.try_hand.open);
    assert!(h.state().editor.hands.trying, "nothing in the show changes");
    assert!(h.query_by_label(FOLLOW).is_some(), "the window is there");
    h.state_mut().panels.try_hand.open = false;
    settle(h);
}

fn hand_paint(h: &mut Harness<'static, LumapApp>) -> String {
    h.state_mut().editor.add_source(SourceKind::Paint {
        projector: "left".into(),
        input: PaintInput::Hand,
        brush: Brush::default(),
        color: [1.0; 4],
        size: 8.0,
        fade_seconds: 0.0,
    })
}

#[test]
fn paint_corners_and_signs_each_have_the_door_and_its_mark() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.set_size(egui::vec2(1400.0, 1800.0));
    show(&mut h, news(HandSight::NoHand));

    // Paint drawn by hand.
    design_library(&mut h);
    let paint = hand_paint(&mut h);
    h.state_mut().editor.selection = Selection::Source(paint);
    settle(&mut h);
    assert!(h.query_by_label("No hand seen").is_some());
    through_the_door(&mut h);

    // Corners moved by hand: beside Hands, once it is on.
    h.state_mut().editor.selection = Selection::None;
    design_surfaces(&mut h);
    let scan = crate::editor::wall::tests::leaning_scan("left");
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    h.state_mut().editor.edit_on_wall = true;
    settle(&mut h);
    assert!(h.query_by_role_and_label(Role::Button, TRY_HAND).is_none());
    click(&mut h, "Hands");
    assert!(h.query_by_label("No hand seen").is_some());
    through_the_door(&mut h);
    h.state_mut().canvas.hands_map = false;

    // Signs tied to things.
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    assert!(h.query_by_label("No hand seen").is_some());
    through_the_door(&mut h);
}

#[test]
fn the_window_says_what_is_so_and_what_to_do() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    for sight in [
        HandSight::Off,
        HandSight::Missing("The hand tracking models are not installed.".into()),
        HandSight::NoCamera,
        HandSight::Busy,
        HandSight::Starting,
        HandSight::Stopped,
        HandSight::LensCovered,
        HandSight::Dark,
        HandSight::NoHand,
        HandSight::Far {
            palm: 11,
            needs: 16,
        },
        HandSight::NoMap,
        HandSight::Moved,
        HandSight::OffTheWall,
        HandSight::Late(15),
        HandSight::OnlySlow,
        HandSight::Slow,
        HandSight::Seen,
    ] {
        let words = sight.words();
        show(&mut h, news(sight));
        assert!(h.query_by_label(&words).is_some(), "{words}");
    }
}

#[test]
fn without_the_hand_files_it_offers_the_way_to_get_them_and_no_signs() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    show(&mut h, news(HandSight::Missing("They are gone.".into())));
    let get = "Get the lumap installer";
    assert!(h.query_by_role_and_label(Role::Button, get).is_some());
    assert!(h.query_by_label_contains("Fist: Not read yet.").is_none());
    show(&mut h, news(HandSight::NoHand));
    assert!(h.query_by_role_and_label(Role::Button, get).is_none());
    assert!(h.query_by_label_contains("Fist: Not read yet.").is_some());
}

#[test]
fn the_window_names_the_sign_and_says_when_it_has_to_be_held_longer() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    let mut seen = news(HandSight::Seen);
    seen.frame = Some(std::sync::Arc::new(lumap_sources::Frame::solid(
        64,
        36,
        [90, 90, 90, 255],
    )));
    seen.seen = Some(Seen {
        hands: vec![hand(Held::Fist, Vec2::new(32.0, 18.0), 8.0, 1)],
        gestures: vec![GestureReading {
            gesture: Gesture::Fist,
            value: 1.0,
        }],
        size: (64, 36),
        ..Seen::default()
    });
    let mut making = |hold| {
        seen.sign = Some(SignNow {
            gesture: Gesture::Fist,
            hold,
        });
        show(&mut h, seen.clone());
        let holds = h.query_by_label("Fist: hold it a moment longer.").is_some();
        (holds, h.query_by_label("Your sign: Fist.").is_some())
    };
    assert_eq!(making(0.5), (true, false));
    assert_eq!(making(1.0), (false, true));
    // What a shape lacks to be a sign is told until it is one.
    seen.sign = None;
    if let Some(report) = &mut seen.seen {
        report.almost = Some(AlmostSign {
            gesture: Gesture::Fist,
            lacks: Lacks::OpenFirst,
        });
    }
    show(&mut h, seen.clone());
    let told = "Fist: open your hand first, then make the sign.";
    assert!(h.query_by_label(told).is_some());
    show(&mut h, news(HandSight::Seen));
    assert!(h.query_by_label("It makes no sign now.").is_some());
}

#[test]
fn a_sign_that_was_read_is_ticked() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    show(&mut h, news(HandSight::Seen));
    assert!(h.query_by_label_contains("0 of 7 signs read").is_some());
    for g in Gesture::ALL {
        let tile = format!("{}: Not read yet.", g.label());
        assert!(h.query_by_label_contains(&tile).is_some(), "{tile}");
    }
    let made = [GestureReading {
        gesture: Gesture::ThumbsUp,
        value: 1.0,
    }];
    let now = std::time::Instant::now();
    let signs = &mut h.state_mut().panels.try_hand.signs;
    signs.take(&made, true, 1.0, now);
    settle(&mut h);
    assert!(h.query_by_label_contains("Thumbs up: Read.").is_some());
    assert!(h.query_by_label_contains("1 of 7 signs read").is_some());
}

#[test]
fn done_and_escape_leave_and_take_nothing_else_with_them() {
    let mut h = harness(Editor::new(demo_project(), None));
    let chosen = Selection::Output("left".into());
    h.state_mut().editor.selection = chosen.clone();
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    assert!(h.state().editor.hands.trying);
    click(&mut h, DONE);
    assert!(!h.state().panels.try_hand.open);
    assert!(!h.state().editor.hands.trying);
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.try_hand.open);
    assert_eq!(h.state().editor.selection, chosen, "one thing at a time");
}

#[test]
fn it_fits_a_small_window() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.set_size(egui::vec2(800.0, 500.0));
    h.state_mut().panels.try_hand.open = true;
    show(&mut h, news(HandSight::NoHand));
    let done = h.get_by_role_and_label(Role::Button, DONE).rect();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0));
    assert!(screen.contains_rect(done), "{done:?}");
    click(&mut h, DONE);
    assert!(!h.state().panels.try_hand.open);
}

#[test]
fn an_automation_that_waits_for_a_sign_has_the_door_too() {
    use crate::editor::panels::steps::{rules_ui, try_hand};
    use crate::editor::panels::{Actions, PanelState};
    let mut rule = lumap_core::rules::Rule::preset("notification_rumble").unwrap();
    rule.trigger = lumap_core::rules::RuleTrigger::HandGesture {
        gesture: "fist".into(),
    };
    let change = format!("Change: {}", rule.name);
    let mut editor = Editor::new(demo_project(), None);
    editor.add_rule(rule);
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 1600.0))
        .build_ui_state(
            |ui, (editor, state, actions): &mut (Editor, PanelState, Actions)| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| rules_ui::card(ui, editor, state, actions));
                try_hand::window(ui.ctx(), editor, state);
            },
            (editor, PanelState::default(), Actions::default()),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h.get_by_label(&change).click_accesskit();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, TRY_HAND)
        .click_accesskit();
    h.run_steps(3);
    assert!(h.state().1.try_hand.open);
}

/// How many rings the window of projector `left` draws.
fn rings_on_the_wall(editor: &mut Editor) -> usize {
    use std::cell::Cell;
    use std::rc::Rc;
    fn rings(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Circle(c) => {
                usize::from(c.stroke.width > 0.0 && c.stroke.color == crate::theme::SIGNAL)
            }
            egui::Shape::Vec(shapes) => shapes.iter().map(rings).sum(),
            _ => 0,
        }
    }
    let drawn = Rc::new(Cell::new(None));
    let count = Rc::clone(&drawn);
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
        let id = viewport.ids.this;
        let mut raw = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        let info = egui::ViewportInfo {
            parent: Some(viewport.ids.parent),
            native_pixels_per_point: Some(1.0),
            ..egui::ViewportInfo::default()
        };
        raw.viewports.insert(id, info);
        let mut out = ctx.run_ui(raw, |ui| (viewport.viewport_ui_cb)(ui));
        out.textures_delta.clear();
        count.set(Some(out.shapes.iter().map(|s| rings(&s.shape)).sum()));
    });
    editor.open_outputs = vec!["left".into()];
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::editor::outputs::show_output_windows(
            ui.ctx(),
            editor,
            &monitors(),
            wgpu::TextureFormat::Rgba8Unorm,
            &mut std::collections::HashMap::new(),
            false,
            0,
        );
    });
    out.textures_delta.clear();
    drawn.get().unwrap()
}

#[test]
fn a_projector_in_a_live_show_has_the_ring_only_when_it_was_asked_for() {
    let mut e = Editor::new(demo_project(), None);
    e.hand_cursor
        .insert("left".into(), (Vec2::new(0.5, 0.5), false));
    assert_eq!(rings_on_the_wall(&mut e), 1, "while the show is made");
    e.show_mode = true;
    assert_eq!(rings_on_the_wall(&mut e), 0, "in front of people");
    e.project.camera.hand_ring_live = true;
    assert_eq!(rings_on_the_wall(&mut e), 1, "asked for");
}

#[test]
fn the_switch_for_the_ring_is_kept_with_the_show_and_can_be_undone() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    click(&mut h, RING_LIVE);
    assert!(h.state().editor.project.camera.hand_ring_live);
    assert!(h.state_mut().editor.undo());
    assert!(!h.state().editor.project.camera.hand_ring_live);
}

#[test]
fn follow_hands_stops_and_starts_following_them() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    assert!(h.state().live.hands.wanted, "the open window looks for one");
    click(&mut h, FOLLOW);
    assert!(h.state().editor.hands.off);
    assert!(!h.state().live.hands.wanted);
    assert!(h.query_by_label(&HandSight::Off.words()).is_some());
    click(&mut h, FOLLOW);
    assert!(!h.state().editor.hands.off);
    assert!(h.state().live.hands.wanted);
}

#[test]
fn the_switch_for_the_camera_is_on_at_first_and_kept_on_this_computer() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    assert!(h.state().settings.set_camera_for_hands);
    assert!(h.state().panels.try_hand.camera.on);
    click(&mut h, SET_FOR_HANDS);
    assert!(!h.state().settings.set_camera_for_hands);
    let kept = crate::settings::Settings::load();
    assert!(!kept.set_camera_for_hands, "it is on the disk");
    assert!(!h.state().editor.dirty, "the show is as it was");
    click(&mut h, SET_FOR_HANDS);
    assert!(h.state().settings.set_camera_for_hands);
    assert!(h.state().panels.try_hand.camera.on);
}

#[test]
fn a_live_show_closes_the_window() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(!h.state().panels.try_hand.open);
}

/// Wipes hand paint `id` as if somebody had drawn on it: the thread that draws it counts what
/// is there, and it may not have started yet.
fn wiped(h: &mut Harness<'static, LumapApp>, id: &str) {
    crate::editor::room::bring_paint_back(id);
    crate::editor::room::note_strokes(id, 2);
    assert!(h.state_mut().editor.wipe_hand_paint());
    settle(h);
    assert!(h.state().editor.can_bring_paint_back());
}

#[test]
fn wiped_paint_comes_back_with_the_button_in_the_window() {
    let mut h = harness(Editor::new(demo_project(), None));
    let paint = hand_paint(&mut h);
    h.state_mut().panels.try_hand.open = true;
    settle(&mut h);
    assert!(h.query_by_label(BRING_BACK).is_none(), "nothing was wiped");
    wiped(&mut h, &paint);
    click(&mut h, BRING_BACK);
    assert!(!h.state().editor.can_bring_paint_back());
    assert_eq!(h.state().editor.status, "The paint is back.");
}

#[test]
fn in_a_live_show_the_bar_and_ctrl_z_bring_wiped_paint_back() {
    let mut h = harness(Editor::new(demo_project(), None));
    let paint = hand_paint(&mut h);
    let sources = h.state().editor.project.sources.len();
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label(BRING_BACK).is_none(), "nothing was wiped");
    wiped(&mut h, &paint);
    click(&mut h, BRING_BACK);
    assert!(!h.state().editor.can_bring_paint_back());
    wiped(&mut h, &paint);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert!(!h.state().editor.can_bring_paint_back());
    // And it undoes no edit.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(h.state().editor.project.sources.len(), sources);
}

#[test]
fn the_live_hands_switch_says_when_hands_are_slow() {
    let slow_words = "Hands are slow: signs may come late";
    let hands_on = "Hands on (press H to turn off)";
    let hands_on_slow = "Hands on, hands are slow: signs may come late (press H to turn off)";
    let hands_off = "Hands off (press H to turn on)";
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label(hands_on).is_some());
    assert!(h.query_by_label(slow_words).is_none());

    // When slow-hands state is set, the switch states it in words (not colour alone).
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::NULL.with("lumap-hands-slow"), true));
    settle(&mut h);
    assert!(h.query_by_label(hands_on_slow).is_some());
    assert!(h.query_by_label(slow_words).is_some());

    // Turning hands off hides the slow warning; turning back on shows it again until cleared.
    click(&mut h, hands_on_slow);
    assert!(h.query_by_label(hands_off).is_some());
    assert!(h.query_by_label(slow_words).is_none());
    click(&mut h, hands_off);
    assert!(h.query_by_label(slow_words).is_some());

    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::NULL.with("lumap-hands-slow"), false));
    settle(&mut h);
    assert!(h.query_by_label(hands_on).is_some());
    assert!(h.query_by_label(slow_words).is_none());
}
