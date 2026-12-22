//! Camera learn through the real card: choosing a sign or a zone, doing it three times, and the
//! question before anything is tied to it.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::camera_learn::{
    no_it_was, yes, ASKS, A_SIGN, A_ZONE, CANCEL, DO_IT_AGAIN, NO_RECORDING,
};
use crate::editor::panels::steps::try_hand::HandNews;
use egui_kittest::kittest::NodeT;
use lumap_core::cammap::{CamKey, CamMapping, Gesture};
use lumap_core::midimap::MidiMode;
use lumap_core::project::Zone;
use lumap_session::hand_sight::HandSight;
use lumap_session::vision::Seen;
use lumap_vision::gestures::GestureReading;

const LEARN: &str = "Learn as button";

/// The Camera card of a show with one cue and a zone `film`, set to GO the next cue. Its camera
/// is held off, so that only what a test tells is heard, and signs can be read here.
fn card() -> Harness<'static, LumapApp> {
    let mut e = Editor::new(demo_project(), None);
    e.store_cue("Intro", 1.0);
    let film = Zone::rect("film", Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.5));
    e.project.camera.zones.push(film);
    let mut h = harness(e);
    h.state_mut().set_camera_busy(None, true);
    h.state_mut().panels.cam_address = "/cue/go".into();
    h.state_mut().panels.try_hand.pretend = Some(HandNews {
        sight: HandSight::NoHand,
        wanted: true,
        seen: None,
        mirrored: false,
        frame: None,
        sign: None,
    });
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    h
}

/// What the camera tells of its picture at `picture`: how much moves in the zone, and which sign
/// a hand makes.
fn tell(h: &mut Harness<'static, LumapApp>, picture: f64, film: f64, sign: Option<Gesture>) {
    let seen = Seen {
        zones: vec![("film".into(), film)],
        gestures: Gesture::ALL
            .into_iter()
            .map(|gesture| GestureReading {
                gesture,
                value: if sign == Some(gesture) { 1.0 } else { 0.0 },
            })
            .collect(),
        taken_secs: Some(picture),
        ..Seen::default()
    };
    h.state_mut().camera_events(&seen);
}

/// The camera's pictures while somebody gets ready, up to the time `from` + 3 s.
fn get_ready(h: &mut Harness<'static, LumapApp>, from: f64) -> f64 {
    for i in 0..=12 {
        tell(h, from + f64::from(i) * 0.25, 0.0, None);
    }
    settle(h);
    from + 3.0
}

fn tied(h: &Harness<'static, LumapApp>) -> Vec<(CamKey, String)> {
    let map = &h.state().editor.project.camera.map;
    map.mappings
        .iter()
        .map(|m: &CamMapping| (m.key.clone(), m.address.clone()))
        .collect()
}

fn sign(gesture: Gesture) -> CamKey {
    CamKey::Gesture { gesture }
}

#[test]
fn a_sign_is_learned_after_a_yes_and_never_the_zone_that_moves_by_itself() {
    let _settings = settings_guard();
    let mut h = card();
    click(&mut h, LEARN);
    click(&mut h, A_SIGN);
    let mut t = get_ready(&mut h, 10.0);
    assert!(h
        .query_by_label("Do it now, three times. Seen 0 of 3.")
        .is_some());
    // The film in the zone comes and goes, twice for every sign.
    for _ in 0..3 {
        for (film, sign) in [
            (1.0, None),
            (0.0, Some(Gesture::OpenPalm)),
            (1.0, Some(Gesture::OpenPalm)),
            (0.0, None),
        ] {
            t += 0.25;
            tell(&mut h, t, film, sign);
        }
    }
    assert_eq!(h.state().editor.status, ASKS);
    settle(&mut h);
    assert!(tied(&h).is_empty(), "nothing before a yes");
    let film = CamKey::Zone {
        zone: "film".into(),
    };
    assert!(h.query_by_label(&no_it_was(&film)).is_none());

    // The sign is made again as the yes is pressed: that one was not meant for the show.
    tell(&mut h, t + 0.25, 0.0, Some(Gesture::OpenPalm));
    click(&mut h, &yes(&sign(Gesture::OpenPalm)));
    assert_eq!(
        tied(&h),
        vec![(sign(Gesture::OpenPalm), "/cue/go".to_string())]
    );
    assert!(h.query_by_label(CANCEL).is_none(), "it is over");
    tell(&mut h, t + 0.5, 0.0, Some(Gesture::OpenPalm));
    assert_eq!(h.state().editor.cues.current, None);
    tell(&mut h, t + 0.75, 0.0, None);
    tell(&mut h, t + 1.0, 0.0, Some(Gesture::OpenPalm));
    assert_eq!(h.state().editor.cues.current, Some(0));
}

#[test]
fn it_can_be_the_other_one_or_done_again_or_cancelled() {
    let _settings = settings_guard();
    let mut h = card();
    click(&mut h, LEARN);
    click(&mut h, A_SIGN);
    // A fist on the way to every thumbs-up.
    let thrice = |h: &mut Harness<'static, LumapApp>, from: f64| {
        let mut t = get_ready(h, from);
        for made in [Gesture::Fist, Gesture::ThumbsUp].repeat(3) {
            t += 0.5;
            tell(h, t, 0.0, Some(made));
        }
        settle(h);
    };
    thrice(&mut h, 10.0);
    assert!(h.query_by_label(&yes(&sign(Gesture::Fist))).is_some());
    click(&mut h, DO_IT_AGAIN);
    assert!(h.query_by_label(&yes(&sign(Gesture::Fist))).is_none());
    thrice(&mut h, 30.0);
    click(&mut h, &no_it_was(&sign(Gesture::ThumbsUp)));
    assert_eq!(
        tied(&h),
        vec![(sign(Gesture::ThumbsUp), "/cue/go".to_string())]
    );
    assert!(h.state_mut().editor.undo());
    assert!(tied(&h).is_empty(), "one undo step");

    click(&mut h, LEARN);
    click(&mut h, CANCEL);
    assert!(h.state().editor.cam_learn.is_none());
    assert!(tied(&h).is_empty());
}

/// Presses the button `label` with the keyboard alone.
fn press(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_by_label(label).focus();
    settle(h);
    h.key_press(Key::Enter);
    settle(h);
}

#[test]
fn a_zone_is_taught_with_the_keyboard_alone() {
    let _settings = settings_guard();
    let mut h = card();
    press(&mut h, LEARN);
    press(&mut h, A_ZONE);
    let mut t = get_ready(&mut h, 10.0);
    for _ in 0..3 {
        for film in [1.0, 0.0] {
            t += 0.25;
            tell(&mut h, t, film, Some(Gesture::Point));
        }
    }
    settle(&mut h);
    let film = CamKey::Zone {
        zone: "film".into(),
    };
    press(&mut h, &yes(&film));
    assert_eq!(tied(&h), vec![(film, "/cue/go".to_string())]);
}

#[test]
fn the_camera_is_not_taught_to_start_a_recording() {
    let _settings = settings_guard();
    let mut h = card();
    assert!(!h.get_by_label(LEARN).accesskit_node().is_disabled());
    h.state_mut().panels.cam_address = "/record/toggle".into();
    settle(&mut h);
    assert!(h.get_by_label(LEARN).accesskit_node().is_disabled());
    assert!(h.query_by_label(NO_RECORDING).is_some());
}

/// The card of a show in which an open hand holds the Blackout.
fn blackout_by_hand() -> Harness<'static, LumapApp> {
    let mut h = card();
    let map = &mut h.state_mut().editor.project.camera.map;
    map.learn(sign(Gesture::OpenPalm), "/show/blackout", MidiMode::Switch);
    settle(&mut h);
    h
}

fn black(h: &Harness<'static, LumapApp>) -> bool {
    h.state().editor.project.blackout
}

const PALM: Option<Gesture> = Some(Gesture::OpenPalm);

#[test]
fn a_blackout_held_by_a_sign_ends_when_it_is_let_go_while_teaching() {
    let _settings = settings_guard();
    let mut h = blackout_by_hand();
    // The same hand holds the brightness up, which no teaching may turn down.
    let map = &mut h.state_mut().editor.project.camera.map;
    map.learn(sign(Gesture::OpenPalm), "/show/master", MidiMode::Fader);
    tell(&mut h, 10.0, 0.0, PALM);
    assert!(black(&h));
    click(&mut h, LEARN);
    tell(&mut h, 10.25, 0.0, PALM);
    assert!(black(&h), "it is still held");
    click(&mut h, A_SIGN);
    tell(&mut h, 10.5, 0.0, PALM);
    assert!(black(&h), "it is still held");
    tell(&mut h, 10.75, 0.0, None);
    assert!(h.state().editor.cam_learn.is_some(), "still teaching");
    assert!(!black(&h), "let go, and the wall stayed dark");
    assert!(h.state().editor.project.master > 0.99);

    // Made again while it is taught, and still made when that ends: never on by itself.
    tell(&mut h, 11.0, 0.0, PALM);
    assert!(!black(&h));
    click(&mut h, CANCEL);
    tell(&mut h, 11.25, 0.0, PALM);
    assert!(!black(&h));
    // Let go and made anew, it holds the Blackout as before.
    tell(&mut h, 11.5, 0.0, None);
    tell(&mut h, 11.75, 0.0, PALM);
    assert!(black(&h));
    tell(&mut h, 12.0, 0.0, None);
    assert!(!black(&h));
}

#[test]
fn a_sign_made_only_while_teaching_never_ends_a_blackout_somebody_pressed() {
    let _settings = settings_guard();
    let mut h = blackout_by_hand();
    click(&mut h, LEARN);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(black(&h));
    tell(&mut h, 10.0, 0.0, PALM);
    tell(&mut h, 10.25, 0.0, None);
    assert!(black(&h), "let go while it is taught");

    // Let go only after the teaching has ended.
    tell(&mut h, 10.5, 0.0, PALM);
    click(&mut h, CANCEL);
    tell(&mut h, 10.75, 0.0, PALM);
    tell(&mut h, 11.0, 0.0, None);
    assert!(black(&h), "let go after it was taught");

    // The camera stops while the sign is made.
    click(&mut h, LEARN);
    tell(&mut h, 11.25, 0.0, PALM);
    h.state_mut().let_go(&mut Seen::default());
    assert!(black(&h), "the camera stopped");

    h.key_press(Key::B);
    settle(&mut h);
    assert!(!black(&h));
}

#[test]
fn b_ends_a_blackout_a_sign_still_holds_while_teaching() {
    let _settings = settings_guard();
    let mut h = blackout_by_hand();
    tell(&mut h, 10.0, 0.0, PALM);
    assert!(black(&h));
    click(&mut h, LEARN);
    tell(&mut h, 10.25, 0.0, PALM);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!black(&h));
    // The hand is still there, while it is taught and after: the wall stays lit.
    tell(&mut h, 10.5, 0.0, PALM);
    assert!(!black(&h));
    click(&mut h, CANCEL);
    tell(&mut h, 10.75, 0.0, PALM);
    assert!(!black(&h));
    tell(&mut h, 11.0, 0.0, None);
    assert!(!black(&h));
}
