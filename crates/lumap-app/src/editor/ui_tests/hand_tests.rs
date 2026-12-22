//! "Try your hand" through the real UI: its three doors, what it says in each state, the switch
//! that stops following hands, and the button that brings wiped paint back.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::try_hand::{HandNews, BRING_BACK, FOLLOW, TRY_HAND};
use lumap_core::cammap::Gesture;
use lumap_core::project::{Brush, PaintInput, SourceKind};
use lumap_session::hand_sight::HandSight;
use lumap_session::vision::Seen;
use lumap_vision::fake_hand::{hand, Held};
use lumap_vision::gestures::GestureReading;

fn news(sight: HandSight) -> HandNews {
    HandNews {
        sight,
        late: None,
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
        HandSight::Dark,
        HandSight::NoHand,
        HandSight::Far,
        HandSight::Seen,
    ] {
        let words = sight.words();
        show(&mut h, news(sight));
        assert!(h.query_by_label(&words).is_some(), "{words}");
    }
    let mut late = news(HandSight::Seen);
    late.late = Some(1.5);
    show(&mut h, late);
    assert!(h
        .query_by_label_contains("The camera is 1.5 seconds late")
        .is_some());
}

#[test]
fn the_window_names_the_sign_and_says_when_a_fist_is_about_to_wipe() {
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
    show(&mut h, seen);
    let sign = format!("Your sign: {}.", Gesture::Fist.label());
    assert!(h.query_by_label(&sign).is_some());
    show(&mut h, news(HandSight::Seen));
    assert!(h.query_by_label("It makes no sign now.").is_some());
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
