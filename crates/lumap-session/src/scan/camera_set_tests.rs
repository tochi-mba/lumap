//! A whole scan through a camera that can be set: what it is set to, and that it has its own
//! settings back whichever way the scan ends.

#![allow(clippy::unwrap_used)]

use super::super::tests::{editor_with, CH, CW, PH, PW};
use super::*;
use crate::camera::fakes::eventually;
use crate::camera::keep::Returned;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeControls, FrameFn};
use lumap_vision::studio::{self, CameraModel, Room};
use std::collections::HashMap;
use std::sync::Mutex;

/// How the drawn camera sees.
#[derive(Clone, Copy)]
struct Sees {
    /// Its brightness while it chooses its exposure itself.
    itself: f64,
    /// Its brightness at 1/64 s and no gain. A white wall is right at about 1 and burnt from 1.13.
    light: f64,
    /// Where its lens is sharp. Autofocus has it at 60.
    sharp_at: i32,
    /// How many pixels softer it is with its lens held, wherever that is.
    soft: usize,
    /// How bright the projector "q" is, for "p" being 1.
    second: f64,
}

/// White burns with the camera's own exposure and is right at 1/64 s, where autofocus is off.
const USUAL: Sees = Sees {
    itself: 1.3,
    light: 1.03,
    sharp_at: 180,
    soft: 0,
    second: 1.0,
};

/// A scan of a flat wall, a frame at a time.
struct Rig {
    fake: Arc<FakeCamera>,
    controls: Arc<FakeControls>,
    hub: CameraHub,
    editor: Editor,
    scan: Option<ScanSession>,
    up: Arc<Mutex<OnTheWall>>,
    now: Instant,
    dir: tempfile::TempDir,
    /// The camera's answers are waited for: this clock runs faster than its thread.
    waits: bool,
}

/// The projector that shows something, and what.
type OnTheWall = Option<(String, Arc<Frame>)>;

/// The wall as the camera sees it at `gain`, with every row smeared `smear` pixels each way.
fn photo(light: &Gray, gain: f64, smear: usize) -> Frame {
    let cam = CameraModel {
        width: CW,
        height: CH,
        gain,
        ..CameraModel::default()
    };
    let sharp = studio::photograph(&Room::flat_wall(PW, PH, CW, CH), light, &cam);
    let row = CW as usize;
    let gray: Vec<u32> = sharp
        .data
        .iter()
        .step_by(4)
        .map(|v| u32::from(*v))
        .collect();
    let rgba = (0..gray.len())
        .flat_map(|i| {
            let start = i - i % row;
            let (from, to) = (
                (i % row).saturating_sub(smear),
                (i % row + smear).min(row - 1),
            );
            let part = &gray[start + from..=start + to];
            let v = (part.iter().sum::<u32>() / part.len() as u32) as u8;
            [v, v, v, 255]
        })
        .collect();
    Frame {
        width: CW,
        height: CH,
        rgba,
    }
}

impl Rig {
    fn new(name: &str, sees: Sees) -> Self {
        Self::with(name, sees, FakeControls::webcam(), &["p"])
    }

    fn with(name: &str, sees: Sees, controls: FakeControls, projectors: &[&str]) -> Self {
        let up: Arc<Mutex<OnTheWall>> = Arc::default();
        let controls = Arc::new(controls);
        let (showing, set) = (Arc::clone(&up), Arc::clone(&controls));
        // The same picture with the same settings photographs the same.
        let photos: Mutex<HashMap<(Vec<u8>, u64, usize), Frame>> = Mutex::default();
        let frames: FrameFn = Arc::new(move |_| {
            let wall = showing.lock().unwrap().clone();
            let second = wall.as_ref().is_some_and(|(id, _)| id == "q");
            let light = wall.map_or_else(
                || Gray::new(PW, PH),
                |(_, f)| Gray {
                    width: f.width,
                    height: f.height,
                    data: f.rgba.iter().step_by(4).copied().collect(),
                },
            );
            let value = |kind| set.real(kind).unwrap();
            let exposure = value(ControlKind::Exposure);
            let brighter = if exposure.auto {
                sees.itself
            } else {
                let gain = f64::from(value(ControlKind::Gain).value);
                sees.light * 2f64.powi(exposure.value + 6) * (1.0 + gain / 64.0)
            };
            let brighter = brighter * if second { sees.second } else { 1.0 };
            let lens = value(ControlKind::Focus);
            let off = lens.value.abs_diff(sees.sharp_at) as usize / 4;
            let smear = (off + if lens.auto { 0 } else { sees.soft }).min(14);
            let key = (light.data.clone(), brighter.to_bits(), smear);
            let mut photos = photos.lock().unwrap();
            photos
                .entry(key)
                .or_insert_with(|| photo(&light, brighter, smear))
                .clone()
        });
        let fake = Arc::new(
            FakeCamera::stepped(vec![CameraInfo::new(name, name)], frames)
                .with_controls(Arc::clone(&controls)),
        );
        let mut hub = CameraHub::new(Arc::clone(&fake) as Arc<_>);
        let dir = tempfile::tempdir().unwrap();
        let mut editor = editor_with("p");
        for id in &projectors[1..] {
            let mut more = editor.project.outputs[0].clone();
            more.id = (*id).into();
            editor.project.outputs.push(more);
        }
        editor.path = Some(dir.path().join("show.lumap.toml"));
        let now = Instant::now();
        assert!(eventually(|| hub.ensure(name, now).is_some()));
        let root = editor.scan_root();
        let ids: Vec<String> = projectors.iter().map(|id| (*id).to_string()).collect();
        let scan = ScanSession::start(Kind::Full, &editor, &ids, name, root, now)
            .set_the_camera(Some(dir.path().join("own.toml")));
        Self {
            fake,
            controls,
            hub,
            editor,
            scan: Some(scan),
            up,
            now,
            dir,
            waits: true,
        }
    }

    fn scan(&self) -> &ScanSession {
        self.scan.as_ref().unwrap()
    }

    /// One frame of lumap and of the camera.
    fn step(&mut self) {
        self.up
            .lock()
            .unwrap()
            .clone_from(&self.editor.scan_pattern);
        self.fake.advance();
        let scan = self.scan.as_mut().unwrap();
        scan.tick(&mut self.editor, &mut self.hub, self.now);
        self.now += Duration::from_millis(33);
        let set = &mut scan.camera_set;
        if self.waits && set.run.as_ref().is_some_and(|run| run.asked.is_some()) {
            if let Some(keeper) = &mut set.keeper {
                keeper.wait();
            }
        }
    }

    /// Steps until `done`.
    fn until(&mut self, done: impl Fn(&ScanSession) -> bool) {
        for _ in 0..20_000 {
            if done(self.scan()) {
                return;
            }
            self.step();
            if *self.scan().phase() == Phase::Decoding {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        panic!(
            "still {:?}: {:?}",
            self.scan().phase(),
            self.scan().problems()
        );
    }

    /// A scan whose camera has just been set.
    fn set(name: &str) -> Self {
        let mut rig = Self::new(name, USUAL);
        rig.until(|s| s.camera_set.over);
        assert!(rig.held(ControlKind::Exposure), "{name}");
        rig
    }

    fn held(&self, kind: ControlKind) -> bool {
        !self.controls.real(kind).unwrap().auto
    }

    fn is(&self, kind: ControlKind) -> (i32, bool) {
        let c = self.controls.real(kind).unwrap();
        (c.value, c.auto)
    }

    /// What the scan says about the camera once it is over.
    fn told(&mut self) -> String {
        let scan = self.scan.as_mut().unwrap();
        scan.set_done_for_test();
        scan.camera_told().unwrap()
    }

    /// Every control is as it was before the scan, and nothing is left to put back.
    fn back(&self) -> bool {
        self.is(ControlKind::Focus) == (60, true)
            && self.is(ControlKind::Exposure) == (-4, true)
            && self.is(ControlKind::Gain) == (64, false)
            && self.is(ControlKind::WhiteBalance) == (4600, true)
            && !self.dir.path().join("own.toml").exists()
    }
}

#[test]
fn a_scan_sets_the_camera_and_hands_it_back_when_it_is_done() {
    let mut rig = Rig::new("camera to set (scan test)", USUAL);
    let mut said = Vec::new();
    for _ in 0..5_000 {
        if rig.scan().camera_set.over {
            break;
        }
        rig.step();
        if let Some(now) = rig.scan().camera_setting() {
            if said.last() != Some(&now) {
                said.push(now);
            }
        }
    }
    assert!(rig.scan().camera_set.over, "it ends");
    assert_eq!(
        said,
        [
            "Setting the camera",
            "Setting the camera: exposure",
            "Setting the camera: focus"
        ]
    );
    let is = |kind| rig.controls.real(kind).unwrap();
    // A stop longer burns, and no gain is needed.
    assert_eq!(is(ControlKind::Exposure).value, -6);
    assert_eq!(is(ControlKind::Gain).value, 0);
    let focus = is(ControlKind::Focus);
    assert!(!focus.auto && focus.value.abs_diff(180) <= 30, "{focus:?}");
    assert!(rig.held(ControlKind::WhiteBalance));
    assert_eq!(rig.scan().camera_told(), None, "nothing to tell yet");

    rig.until(ScanSession::finished);
    assert_eq!(
        rig.scan().phase(),
        &Phase::Done,
        "{:?}",
        rig.scan().problems()
    );
    assert!(!rig.scan().dimmed(), "the light stayed on full");
    assert!(eventually(|| rig.scan().camera_returned().is_some()));
    assert!(rig.back());
    assert_eq!(
        rig.scan().camera_told().unwrap(),
        "lumap set the focus, exposure, gain and white balance for this scan and has put the \
         camera's own settings back."
    );
}

#[test]
fn autofocus_that_was_right_is_held_where_it_was() {
    let sees = Sees {
        sharp_at: 60,
        ..USUAL
    };
    let mut rig = Rig::new("camera in focus (scan test)", sees);
    rig.until(|s| s.camera_set.over);
    let focus = rig.controls.real(ControlKind::Focus).unwrap();
    assert_eq!((focus.value, focus.auto), (60, false));
}

#[test]
fn a_camera_that_does_not_do_what_it_says_is_noticed_and_left_as_it_was() {
    let mut rig = Rig::new("deaf camera (scan test)", USUAL);
    rig.controls.go_deaf();
    rig.until(|s| s.camera_set.over);
    assert_eq!(rig.scan().camera_set.unset, Some(Unset::Unheeded));
    assert_eq!(rig.scan().phase(), &Phase::Showing, "the scan goes on");
    assert!(eventually(|| rig.back()));
    let last = rig.controls.sets().last().copied().unwrap();
    assert!(last.2 || last.0 == ControlKind::Gain, "{last:?}");
    let told = rig.told();
    assert!(told.starts_with("The camera did not follow"), "{told}");
}

#[test]
fn a_camera_that_cannot_be_set_is_scanned_as_before_and_the_result_says_so() {
    let mut rig = Rig::new("camera without settings (scan test)", USUAL);
    rig.controls.refuse(Some("no such interface"));
    rig.until(|s| s.camera_set.over);
    assert!(rig.controls.sets().is_empty());
    let told = rig.told();
    assert!(told.starts_with("lumap cannot set this camera"), "{told}");
}

#[test]
fn a_cancelled_scan_hands_the_camera_back() {
    let mut rig = Rig::set("cancelled (scan test)");
    rig.scan.as_mut().unwrap().cancel(&mut rig.editor);
    assert!(eventually(|| rig.back()));
}

#[test]
fn a_scan_cancelled_while_the_camera_is_being_set_hands_it_back() {
    let mut rig = Rig::new("cancelled early (scan test)", USUAL);
    rig.until(|s| s.camera_setting() == Some("Setting the camera: focus"));
    assert!(!rig.back());
    rig.scan.as_mut().unwrap().cancel(&mut rig.editor);
    assert!(eventually(|| rig.back()));
}

#[test]
fn blackout_hands_the_camera_back() {
    let mut rig = Rig::set("blackout (scan test)");
    rig.editor.project.blackout = true;
    rig.step();
    assert!(rig.scan().finished());
    assert!(eventually(|| rig.back()));
}

#[test]
fn a_show_that_starts_hands_the_camera_back() {
    let mut rig = Rig::set("show starts (scan test)");
    rig.editor.show_mode = true;
    rig.step();
    assert!(rig.scan().finished());
    assert!(eventually(|| rig.back()));
}

#[test]
fn a_camera_lent_to_another_app_goes_as_it_was() {
    let mut rig = Rig::set("lent (scan test)");
    rig.hub.lend(camera::Lent {
        all: true,
        ..Default::default()
    });
    rig.step();
    assert!(eventually(|| rig.back()));
}

#[test]
fn a_scan_put_away_hands_the_camera_back() {
    // What closing lumap does.
    let mut rig = Rig::set("put away (scan test)");
    rig.scan = None;
    assert!(eventually(|| rig.back()));
}

#[test]
fn an_unplugged_camera_is_put_back_when_it_is_there_again() {
    let mut rig = Rig::set("unplugged (scan test)");
    rig.controls.refuse(Some("the camera is not connected"));
    rig.fake.fail_for_good("unplugged");
    rig.until(ScanSession::finished);
    let done = || rig.scan().camera_returned() == Some(Returned::Later);
    assert!(eventually(done));
    let own = rig.dir.path().join("own.toml");
    assert!(own.is_file(), "what it was set to is not lost");

    rig.controls.refuse(None);
    camera::keep::put_leftovers_back(rig.hub.controls(), own);
    assert!(eventually(|| rig.back()));
}

#[test]
fn a_show_that_starts_while_the_camera_is_being_set_ends_that_there_and_then() {
    for doing in [
        "Setting the camera",
        "Setting the camera: exposure",
        "Setting the camera: focus",
    ] {
        let name = format!("{} and a show (scan test)", doing.replace(':', ""));
        let mut rig = Rig::new(&name, USUAL);
        rig.until(|s| s.camera_setting() == Some(doing));
        rig.editor.show_mode = true;
        let before = rig.controls.sets().len();
        rig.step();
        assert!(rig.scan().finished(), "{doing}");
        assert!(eventually(|| rig.scan().camera_returned().is_some()));
        assert!(rig.back(), "{doing}");
        for _ in 0..50 {
            rig.step();
        }
        // Whatever was still set is one of the camera's own values.
        for (kind, value, auto) in rig.controls.sets().split_off(before) {
            assert!(auto || (kind, value) == (ControlKind::Gain, 64), "{kind:?}");
        }
    }
}

#[test]
fn a_scan_sets_the_camera_and_a_drift_check_does_not() {
    for (kind, sets) in [(Kind::Full, true), (Kind::Drift, false)] {
        let mut rig = Rig::new(&format!("{kind:?} (scan test)"), USUAL);
        rig.scan.as_mut().unwrap().kind = kind;
        // Past white and black, at the stripes: the camera would be set long before.
        rig.until(|s| s.frame > 2);
        assert_eq!(!rig.controls.sets().is_empty(), sets, "{kind:?}");
    }
}

#[test]
fn a_scan_never_holds_an_exposure_worse_than_the_cameras_own() {
    // White is right with the camera's own exposure. At 1/64 s it is burnt, or it is dim at
    // 1/16 s with all the gain.
    for (name, light) in [("burnt", 5.0), ("dim", 0.01)] {
        let sees = Sees {
            itself: 1.0,
            light,
            ..USUAL
        };
        let mut rig = Rig::new(&format!("{name} (scan test)"), sees);
        rig.until(|s| s.camera_set.over);
        assert_eq!(rig.scan().camera_set.unset, None, "{name}");
        let tried = rig.controls.sets();
        assert!(tried.iter().any(|s| s.0 == ControlKind::Exposure && !s.2));
        assert!(!rig.held(ControlKind::Exposure), "{name}");
        assert_eq!(rig.is(ControlKind::Gain), (64, false), "{name}");
        let (lens, auto) = rig.is(ControlKind::Focus);
        assert!(!auto && lens.abs_diff(180) <= 30, "{name}: {lens}");
        let told = rig.told();
        let left = "lumap did not change the exposure and gain in the end, because the camera's \
                    own picture was as good or better.";
        assert!(told.contains(left), "{told}");
        assert!(told.starts_with("lumap set the focus and white balance"));
    }
}

#[test]
fn a_lens_that_is_softer_held_still_is_left_to_autofocus() {
    let sees = Sees {
        sharp_at: 60,
        soft: 10,
        ..USUAL
    };
    let mut rig = Rig::new("soft when held (scan test)", sees);
    rig.until(|s| s.camera_set.over);
    let tried = rig.controls.sets();
    assert!(tried.iter().any(|s| s.0 == ControlKind::Focus && !s.2));
    assert_eq!(rig.is(ControlKind::Focus), (60, true));
    assert!(rig.held(ControlKind::Exposure));
    assert!(rig
        .told()
        .contains("lumap did not change the focus in the end"));
}

#[test]
fn a_camera_whose_exposures_are_all_too_short_keeps_its_own() {
    let has = FakeControls::webcam();
    let list = ControlKind::ALL.iter().filter_map(|k| has.real(*k));
    let mut list: Vec<Control> = list.collect();
    for c in list.iter_mut().filter(|c| c.kind == ControlKind::Exposure) {
        (c.min, c.max, c.value) = (-13, -8, -10);
    }
    let fast = FakeControls::new(list);
    let mut rig = Rig::with("fast camera (scan test)", USUAL, fast, &["p"]);
    rig.until(|s| s.camera_set.over);
    let sets = rig.controls.sets();
    let light = [ControlKind::Exposure, ControlKind::Gain];
    assert!(!sets.iter().any(|s| light.contains(&s.0)), "{sets:?}");
    assert!(rig.held(ControlKind::Focus) && rig.held(ControlKind::WhiteBalance));
}

#[test]
fn white_balance_is_held_where_the_camera_settled() {
    let mut rig = Rig::new("white balance settles (scan test)", USUAL);
    rig.until(|s| s.camera_setting().is_some());
    rig.controls
        .set_elsewhere(ControlKind::WhiteBalance, 5200, true);
    rig.until(|s| s.camera_set.over);
    assert_eq!(rig.is(ControlKind::WhiteBalance), (5200, false));
}

#[test]
fn a_camera_that_does_not_follow_is_noticed_when_its_first_picture_is_right_too() {
    let sees = Sees {
        itself: 1.0,
        ..USUAL
    };
    let mut rig = Rig::new("deaf and right (scan test)", sees);
    rig.controls.go_deaf();
    rig.until(|s| s.camera_set.over);
    assert_eq!(rig.scan().camera_set.unset, Some(Unset::Unheeded));
}

#[test]
fn a_camera_that_does_not_answer_is_told_as_that() {
    let mut rig = Rig::new("silent camera (scan test)", USUAL);
    rig.controls.keep_silent(true);
    rig.waits = false;
    rig.until(|s| s.camera_set.over);
    assert_eq!(rig.scan().phase(), &Phase::Showing, "the scan goes on");
    rig.controls.keep_silent(false);
    let told = rig.told();
    assert!(
        told.starts_with("The camera did not answer in time"),
        "{told}"
    );
    assert!(eventually(|| rig.scan().camera_returned().is_some()));
    assert!(rig.back());
}

#[test]
fn a_camera_that_keeps_what_lumap_set_is_not_said_to_be_back() {
    let mut rig = Rig::set("stays held (scan test)");
    rig.controls.stay_held();
    rig.scan.as_mut().unwrap().cancel(&mut rig.editor);
    assert!(eventually(|| rig.scan().camera_returned().is_some()));
    assert_eq!(rig.scan().camera_returned(), Some(Returned::Later));
    assert!(rig.dir.path().join("own.toml").is_file());
    assert_eq!(
        rig.scan().camera_told().unwrap(),
        "lumap set the focus, exposure, gain and white balance for this scan. The camera has \
         not taken all of its own settings back yet. lumap tries again when it next starts."
    );
}

#[test]
fn a_camera_set_for_other_mains_is_told_and_left_so() {
    let has = FakeControls::webcam();
    let mut list: Vec<Control> = ControlKind::ALL
        .iter()
        .filter_map(|k| has.real(*k))
        .collect();
    list.push(Control {
        kind: ControlKind::PowerLine,
        min: 0,
        max: 2,
        step: 1,
        value: 2,
        auto: false,
        can_auto: false,
        can_manual: true,
    });
    let controls = FakeControls::new(list);
    controls.plug_into(1);
    let mut rig = Rig::with("other mains (scan test)", USUAL, controls, &["p"]);
    rig.until(|s| s.camera_set.over);
    let told = rig.told();
    assert!(told.contains("set for 60 Hz mains"), "{told}");
    assert!(told.contains("a country with 50 Hz"), "{told}");
    let sets = rig.controls.sets();
    assert!(!sets.iter().any(|s| s.0 == ControlKind::PowerLine));
}

#[test]
fn each_projector_has_the_camera_set_for_its_own_wall() {
    // The second is four times dimmer, so it takes two stops more.
    let sees = Sees {
        second: 0.25,
        ..USUAL
    };
    let two = ["p", "q"];
    let mut rig = Rig::with("two (scan test)", sees, FakeControls::webcam(), &two);
    rig.until(|s| s.camera_set.over);
    assert_eq!(rig.is(ControlKind::Exposure), (-6, false));
    let first = rig.controls.sets().len();
    rig.until(|s| s.camera_set.projector == 1 && s.camera_set.over);
    assert_eq!(rig.is(ControlKind::Exposure), (-4, false));
    let next = rig.controls.sets().split_off(first);
    let own = next
        .iter()
        .position(|s| *s == (ControlKind::Exposure, -4, true));
    let held = next
        .iter()
        .position(|s| s.0 == ControlKind::Exposure && !s.2);
    assert!(
        own.unwrap() < held.unwrap(),
        "from its own values: {next:?}"
    );
    rig.scan.as_mut().unwrap().cancel(&mut rig.editor);
    assert!(eventually(|| rig.scan().camera_returned().is_some()));
    assert!(rig.back());
    let told = rig.scan().camera_told().unwrap();
    assert!(
        told.ends_with("has put the camera's own settings back."),
        "{told}"
    );
}

#[test]
fn a_camera_that_was_moved_is_set_once_more_from_its_own_settings() {
    let mut rig = Rig::set("moved (scan test)");
    for more in [true, false] {
        let scan = rig.scan.as_mut().unwrap();
        scan.set_adjust_for_test(vec!["Turn the camera.".into()]);
        scan.retry();
        assert_eq!(scan.camera_set.over, !more);
        rig.until(|s| s.camera_set.over);
        assert!(rig.held(ControlKind::Exposure));
    }
    rig.scan = None;
    assert!(eventually(|| rig.back()));
}

#[test]
fn the_guide_says_the_longest_that_setting_the_camera_takes() {
    let longest = super::super::how_long::words(longest_to_set_camera());
    assert_eq!(longest, "about a minute");
    let row = format!("| Setting the camera first | Up to {longest} with each projector |");
    let guide = include_str!("../../../../docs/rig/scan.md");
    assert!(guide.contains(&row), "docs/rig/scan.md does not say: {row}");
}
