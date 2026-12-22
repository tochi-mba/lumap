//! A camera that burns the white wall: one that lowers its exposure slowly is waited for, one
//! that cannot has the projector's light turned down, and only then is the person asked. A
//! camera that is far off is told, and never stopped.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::tests::{editor_with, session, CH, CW, PH, PW};
use super::super::*;
use super::*;
use crate::camera::fakes::eventually;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FrameFn};
use lumap_vision::framing::check;
use lumap_vision::studio::{self, CameraModel, Room};
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

/// A photo at 10, with `level` over the box from the middle that is `w` by `h`.
fn lit(level: u8, w: u32, h: u32) -> Gray {
    Gray::from_fn(CW, CH, |x, y| {
        let inside = x.abs_diff(CW / 2) < w / 2 && y.abs_diff(CH / 2) < h / 2;
        if inside {
            level
        } else {
            10
        }
    })
}

/// Hands the session its white and black photos. True when the scan does not go on to stripes.
fn look(s: &mut ScanSession, editor: &mut Editor, white: &Gray) -> bool {
    let now = Instant::now();
    s.read(editor, "p", PatternFrame::White, white.clone(), now);
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    s.read(editor, "p", PatternFrame::Black, black, now)
}

/// Scans a wall through a camera whose exposure is `exposure(n)`, `n` pictures after the first
/// white. Gives the scan and how bright each picture the projector showed was.
fn scan_exposed(name: &str, exposure: fn(u64) -> f64) -> (ScanSession, BTreeSet<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let up: Arc<Mutex<Option<Arc<Frame>>>> = Arc::default();
    let showing = Arc::clone(&up);
    let room = Room::flat_wall(PW, PH, CW, CH);
    let first_white: Mutex<Option<u64>> = Mutex::default();
    // One photo of each pattern at each exposure: the same twice photographs the same.
    let photos: Mutex<HashMap<(Vec<u8>, u64), Frame>> = Mutex::default();
    let frames: FrameFn = Arc::new(move |n| {
        let shown = showing.lock().unwrap().clone();
        let light = shown.as_ref().map_or_else(
            || Gray::new(PW, PH),
            |f| Gray {
                width: f.width,
                height: f.height,
                data: f.rgba.iter().step_by(4).copied().collect(),
            },
        );
        let mut first = first_white.lock().unwrap();
        if first.is_none() && light.data.iter().all(|&v| v > 0) {
            *first = Some(n);
        }
        let hundredths = (exposure(first.map_or(0, |f| n - f)) * 100.0).round() as u64;
        let cam = CameraModel {
            width: CW,
            height: CH,
            gain: hundredths as f64 / 100.0,
            ..CameraModel::default()
        };
        let mut photos = photos.lock().unwrap();
        let photo = photos
            .entry((light.data.clone(), hundredths))
            .or_insert_with(|| {
                let photo = studio::photograph(&room, &light, &cam);
                Frame {
                    width: photo.width,
                    height: photo.height,
                    rgba: photo.data,
                }
            });
        photo.clone()
    });
    let fake = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        frames,
    ));
    let mut hub = CameraHub::new(Arc::clone(&fake) as Arc<_>);
    let mut editor = editor_with("p");
    editor.path = Some(dir.path().join("show.lumap.toml"));
    let mut now = Instant::now();
    assert!(eventually(|| hub.ensure(name, now).is_some()));
    let root = editor.scan_root();
    let mut s = ScanSession::start(Kind::Full, &editor, &["p".into()], name, root, now);
    let mut levels = BTreeSet::new();
    for _ in 0..40_000 {
        let shown = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
        if let Some(f) = &shown {
            levels.insert(f.rgba.iter().step_by(4).copied().max().unwrap());
        }
        *up.lock().unwrap() = shown;
        fake.advance();
        s.tick(&mut editor, &mut hub, now);
        now += Duration::from_millis(33);
        if s.finished() {
            break;
        }
        if s.phase() == &Phase::Decoding {
            // The decoder is on a thread of its own: up to a minute on a slow machine.
            let mut done = || {
                s.tick(&mut editor, &mut hub, now);
                s.finished()
            };
            assert!((0..30).any(|_| eventually(&mut done)));
            break;
        }
    }
    assert_eq!(s.phase(), &Phase::Done, "{:?}", s.problems());
    // The colour photo that was kept, read back while its folder is there.
    let kept = image::open(s.scanned()[0].folder.join("camera.png"))
        .unwrap()
        .to_rgba8();
    let lit = kept.pixels().filter(|p| p.0[1] >= 100).count();
    let burnt = kept.pixels().filter(|p| p.0[1] >= 250).count();
    assert!(lit > 3000, "{lit} places lit");
    let share = burnt as f64 / lit as f64;
    assert!(share < BURNT_SHARE, "{burnt} of {lit} places burnt");
    (s, levels)
}

#[test]
fn a_camera_that_lowers_its_exposure_slowly_is_waited_for() {
    // Three times too bright when white comes on, right after about two seconds. Until then
    // the wall is the same pure white in every picture.
    let (_, levels) = scan_exposed("slow exposure (scan test)", |n| {
        1.0 + 2.0 * 0.95_f64.powi(n.min(400) as i32)
    });
    assert_eq!(levels, BTreeSet::from([0, 255]), "at full light throughout");
}

#[test]
fn a_camera_that_cannot_lower_its_exposure_has_the_light_turned_down() {
    let (s, levels) = scan_exposed("fixed exposure (scan test)", |_| 2.2);
    // White at 255 burnt all of it; at 80 the wall reads 171.
    assert_eq!(levels, BTreeSet::from([0, 80, 255]));
    let scan = &s.scanned()[0];
    assert_eq!(check(&scan.white, &scan.black).burnt(), None);
}

#[test]
fn a_burnt_white_makes_way_for_the_one_taken_again() {
    let mut editor = editor_with("p");
    let mut s = session(Instant::now());
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    let burnt = lit(255, 80, 48);
    let retake = |s: &mut ScanSession, editor: &mut Editor, white: &Gray| {
        s.story.verify.retaking_wb = Some(6);
        s.story.verify.retake_black = Some(black.clone());
        s.retaken_white(editor, &Rgba::from_gray(white), white.clone(), 6);
    };
    s.framing = Some(check(&burnt, &black));
    s.white_color = Some(Rgba::from_gray(&burnt));
    s.white_gray = Some(burnt.clone());
    s.black_gray = Some(black.clone());
    let good = lit(180, 80, 48);
    retake(&mut s, &mut editor, &good);
    assert_eq!(
        s.white_color.as_ref().unwrap().data,
        Rgba::from_gray(&good).data
    );
    assert_eq!(s.white_gray.as_ref().unwrap().data, good.data);
    assert_eq!((s.frame, s.story.verify.retaking_wb), (6, None));
    assert!(!s.dimmed());
    // One that burns itself is not kept either: the light goes down and white starts again.
    retake(&mut s, &mut editor, &burnt);
    assert!(s.white_color.is_none() && s.white_gray.is_none());
    assert_eq!(s.frame, 0);
    assert!(s.dimmed());
}

#[test]
fn the_person_is_asked_only_after_the_light_was_turned_down_three_times() {
    let mut editor = editor_with("p");
    let mut s = session(Instant::now());
    let burnt = lit(255, 80, 48);
    // Nothing helps this camera: three lower levels, then the first again.
    for level in [80, 40, 20, 255] {
        assert!(look(&mut s, &mut editor, &burnt));
        assert_eq!(s.phase(), &Phase::Showing);
        assert_eq!(s.dimming.level(), level);
    }
    assert!(look(&mut s, &mut editor, &burnt));
    let Phase::Adjust(advice) = s.phase().clone() else {
        panic!("{:?}", s.phase());
    };
    assert_eq!(advice.len(), 1, "{advice:?}");
    assert!(advice[0].contains("The projector's light"), "{advice:?}");
    assert!(s.dimming_failed() && !s.dimmed());
    // The person did something about it: lumap may try again.
    s.retry();
    assert!(!look(&mut s, &mut editor, &lit(180, 80, 48)));
    assert_eq!(s.phase(), &Phase::Showing);
    assert!(!s.dimming_failed());
}

#[test]
fn a_light_turned_down_too_far_comes_back_up_once() {
    let mut light = Dimming::default();
    assert!(!light.judge(None, true), "full light is never turned up");
    assert!(light.judge(Some(0.5), false));
    assert_eq!(light.level(), 110);
    assert!(light.judge(None, true));
    assert_eq!(light.level(), 220);
    assert!(!light.judge(Some(0.5), false) && !light.judge(None, true));
    // A white the camera never showed goes back to a level it did show.
    let mut light = Dimming::default();
    assert!(!light.unseen());
    assert!(light.judge(Some(0.5), false));
    assert!(light.unseen());
    assert_eq!(light.level(), 255);
    // Stripes are as bright as white is.
    let mut light = Dimming::default();
    assert!(light.judge(Some(0.9), false));
    let mut stripes = Gray::from_fn(4, 1, |x, _| if x % 2 == 0 { 255 } else { 0 });
    light.dim(&mut stripes);
    assert_eq!(stripes.data, [80, 0, 80, 0]);
}

#[test]
fn a_far_camera_scans_on_and_is_told_with_the_result() {
    let mut editor = editor_with("p");
    let mut s = session(Instant::now());
    assert!(!look(&mut s, &mut editor, &lit(180, 40, 24)));
    assert_eq!(s.phase(), &Phase::Showing);
    s.note_far("p");
    assert_eq!(s.notes().len(), 1);
    assert!(s.notes()[0].starts_with("Come closer"), "{:?}", s.notes());
    // A well-framed camera is told nothing.
    let mut s = session(Instant::now());
    assert!(!look(&mut s, &mut editor, &lit(180, 100, 56)));
    s.note_far("p");
    assert!(s.notes().is_empty(), "{:?}", s.notes());
}

#[test]
fn a_quick_check_neither_turns_the_light_down_nor_gives_advice_about_it() {
    let mut editor = editor_with("p");
    let mut s = session(Instant::now());
    s.kind = Kind::Drift;
    assert!(!look(&mut s, &mut editor, &lit(255, 40, 24)));
    assert!(!s.dimmed());
    assert_eq!(s.phase(), &Phase::Showing);
    s.note_far("p");
    assert!(s.notes().is_empty());
}
