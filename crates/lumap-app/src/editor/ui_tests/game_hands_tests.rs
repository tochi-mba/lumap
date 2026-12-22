//! A game of one's own hears where hands are with Game Mode alone, through the app's own
//! frames, and the card says whether they are followed.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::camera_pill::TURN_ON;
use crate::editor::panels::steps::game::{DEV_SECTION, SPOUT_TOGGLE, STREAM_VISION};
use crate::editor::panels::steps::try_hand::FOLLOW;
use lumap_session::vision::Seen;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::fake_hand::{hand, Held};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The editor on Interactive with the camera `name`, Game Mode switched on by a click, and
/// where its game listens.
fn game_mode(name: &str) -> (Harness<'static, LumapApp>, UdpSocket) {
    let heard = UdpSocket::bind("127.0.0.1:0").unwrap();
    heard.set_nonblocking(true).unwrap();
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.device = name.into();
    editor.project.game.osc_port = heard.local_addr().unwrap().port();
    let mut h = harness(editor);
    // It sends no picture of its own, so the worker says only what the test has it say.
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|_| Frame::solid(64, 36, [90, 90, 90, 255])),
    );
    h.state_mut().camera = listed(CameraHub::new(Arc::new(fake)));
    // As if the hand models were installed.
    h.state_mut().panels.try_hand.pretend_models();
    workspace(&mut h, "Interactive");
    if h.query_by_label(SPOUT_TOGGLE).is_none() {
        click(&mut h, DEV_SECTION);
    }
    click(&mut h, SPOUT_TOGGLE);
    assert!(h.state().editor.project.game.enabled);
    (h, heard)
}

/// One frame of the app. Its worker finds an open hand, when it is asked to look for hands.
fn frame(h: &mut Harness<'static, LumapApp>) {
    if let Some(worker) = &h.state().vision {
        let shared = worker.shared();
        let asked = shared.wants.lock().unwrap().hands;
        let now = Instant::now();
        let found = asked.then(|| hand(Held::Open, Vec2::new(80.0, 45.0), 10.0, 1));
        *shared.seen.lock().unwrap() = Seen {
            camera: worker.camera().into(),
            hands: found.into_iter().collect(),
            size: (160, 90),
            at: Some(now),
            changed: Some(now),
            ..Seen::default()
        };
    }
    h.run_steps(1);
}

/// Whether the game was sent a hand since it was last asked.
fn hears_a_hand(heard: &UdpSocket) -> bool {
    let mut buf = [0u8; 2048];
    let mut found = false;
    while let Ok(n) = heard.recv(&mut buf) {
        found |= buf[..n].starts_with(b"/lumap/hand/0\0");
    }
    found
}

/// Runs frames until `done`.
fn until(
    h: &mut Harness<'static, LumapApp>,
    what: &str,
    done: impl Fn(&Harness<'static, LumapApp>) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(h) {
        assert!(Instant::now() < deadline, "{what}");
        frame(h);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn game_mode_alone_sends_the_game_a_hand_until_its_box_is_unticked() {
    let _settings = settings_guard();
    let (mut h, heard) = game_mode("Camera for a game's hands (game hands test)");
    until(&mut h, "the game never heard of the hand", |_| {
        hears_a_hand(&heard)
    });
    until(&mut h, "the card never said so", |h| {
        h.query_by_label_contains("Following hands.").is_some()
    });

    click(&mut h, STREAM_VISION);
    assert!(!h.state().editor.project.game.stream_vision);
    hears_a_hand(&heard);
    for _ in 0..20 {
        frame(&mut h);
    }
    assert!(!hears_a_hand(&heard));
    assert!(!h.state().live.hands.wanted, "the camera's work ends");
    assert!(h.query_by_label_contains("Following hands.").is_none());
}

#[test]
fn the_game_card_says_why_no_hand_is_followed_and_mends_it() {
    let _settings = settings_guard();
    let (mut h, _heard) = game_mode("Camera for the card's line (game hands test)");
    h.state_mut().live.camera_busy = true;
    settle(&mut h);
    assert!(h.query_by_label_contains("The camera is off").is_some());
    click(&mut h, TURN_ON);
    assert!(!h.state().live.camera_busy);

    h.state_mut().editor.hands.off = true;
    settle(&mut h);
    assert!(!h.state().live.hands.wanted);
    click(&mut h, FOLLOW);
    assert!(!h.state().editor.hands.off);
    settle(&mut h);
    assert!(h.state().live.hands.wanted);
}
