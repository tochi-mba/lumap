//! A camera's own values come back: when lumap is done, after a crash, and never over what
//! somebody changed meanwhile.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::camera::fakes::eventually;
use lumap_sources::live_input::camera::FakeControls;

const CAM: &str = "Webcam (keep test)";

fn now(camera: &FakeControls, kind: ControlKind) -> (i32, bool) {
    let c = camera.real(kind).unwrap();
    (c.value, c.auto)
}

/// Sets two controls through a keeper, waiting for each answer.
fn set_two(camera: &Arc<FakeControls>, path: &Path) -> Keeper {
    let controls: Arc<dyn CameraControls> = Arc::clone(camera) as Arc<_>;
    let mut keeper = Keeper::start(controls, CAM, path.to_path_buf());
    keeper.wait();
    assert_eq!(keeper.poll().unwrap().unwrap().len(), 4);
    for (kind, value) in [(ControlKind::Exposure, -6), (ControlKind::Gain, 10)] {
        keeper.set(kind, value, false);
        keeper.wait();
        assert_eq!(keeper.poll().unwrap().unwrap()[0].value, value);
    }
    keeper
}

fn finding(camera: &Arc<FakeControls>) -> ControlsOf {
    let camera = Arc::clone(camera);
    Box::new(move |device: &str| {
        let controls: Arc<dyn CameraControls> = Arc::clone(&camera) as Arc<_>;
        (device == CAM).then_some(controls)
    })
}

#[test]
fn a_cameras_own_values_are_on_disk_before_the_first_change_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    let mut keeper = set_two(&camera, &path);
    assert_eq!(now(&camera, ControlKind::Exposure), (-6, false));
    let text = std::fs::read_to_string(&path).unwrap();
    let kept: Kept = toml::from_str(&text).unwrap();
    let exposure = &kept.cameras[0].controls[0];
    assert_eq!((exposure.value, exposure.auto), (-4, true));
    assert_eq!(exposure.tried, [-6]);

    keeper.give_back();
    assert!(eventually(|| keeper.returned().is_some()));
    assert_eq!(keeper.returned(), Some(Returned::Back(Vec::new())));
    assert_eq!(now(&camera, ControlKind::Exposure), (-4, true));
    assert_eq!(now(&camera, ControlKind::Gain), (64, false));
    assert!(!path.exists(), "nothing is left to put back");
}

#[test]
fn a_dropped_keeper_gives_back_too() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    drop(set_two(&camera, &path));
    assert!(eventually(|| !path.exists()));
    assert_eq!(now(&camera, ControlKind::Exposure), (-4, true));
    assert_eq!(now(&camera, ControlKind::Gain), (64, false));
}

/// The file a lumap that crashed while the camera stood at exposure -6 and gain 10 left.
fn crash_file(path: &Path) {
    let text = format!(
        "[[cameras]]\ndevice = \"{CAM}\"\n\n\
         [[cameras.controls]]\nwhat = \"exposure\"\nvalue = -4\nauto = true\nstep = 1\n\
         tried = [-5, -6]\n\n\
         [[cameras.controls]]\nwhat = \"gain\"\nvalue = 64\nauto = false\nstep = 1\n\
         tried = [10]\n"
    );
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_crash_file_is_put_back_at_the_next_start_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    crash_file(&path);
    let camera = Arc::new(FakeControls::webcam());
    camera.set_elsewhere(ControlKind::Exposure, -6, false);
    camera.set_elsewhere(ControlKind::Gain, 10, false);
    put_leftovers_back(finding(&camera), path.clone());
    assert!(eventually(|| !path.exists()));
    assert_eq!(now(&camera, ControlKind::Exposure), (-4, true));
    assert_eq!(now(&camera, ControlKind::Gain), (64, false));
}

#[test]
fn a_value_the_owner_changed_meanwhile_stays_theirs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    let mut keeper = set_two(&camera, &path);
    camera.set_elsewhere(ControlKind::Gain, 99, false);
    keeper.give_back();
    assert!(eventually(|| keeper.returned().is_some()));
    assert_eq!(
        keeper.returned(),
        Some(Returned::Back(vec![ControlKind::Gain]))
    );
    assert_eq!(now(&camera, ControlKind::Gain), (99, false));
    assert_eq!(now(&camera, ControlKind::Exposure), (-4, true));
    assert!(!path.exists());
}

#[test]
fn a_camera_that_is_away_is_put_back_when_it_is_there_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    let mut keeper = set_two(&camera, &path);
    camera.refuse(Some("the camera is not connected"));
    keeper.give_back();
    // One more try after a second, and then it is left for later.
    assert!(eventually(|| keeper.returned().is_some()));
    assert_eq!(keeper.returned(), Some(Returned::Later));
    assert!(path.is_file(), "what was there before is not lost");

    camera.refuse(None);
    // The next use of the camera puts the old values back first, and keeps those.
    let mut keeper = set_two(&camera, &path);
    let text = std::fs::read_to_string(&path).unwrap();
    let kept: Kept = toml::from_str(&text).unwrap();
    assert_eq!(kept.cameras[0].controls[0].value, -4);
    assert!(kept.cameras[0].controls[0].auto);
    keeper.give_back();
    assert!(eventually(|| !path.exists()));
    assert_eq!(now(&camera, ControlKind::Exposure), (-4, true));
}

#[test]
fn a_camera_another_lumap_sets_is_left_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    crash_file(&path);
    let other = hold_lock(&path.with_extension("lock")).unwrap();
    let camera = Arc::new(FakeControls::webcam());
    camera.set_elsewhere(ControlKind::Gain, 10, false);
    put_leftovers_back(finding(&camera), path.clone());
    std::thread::sleep(Duration::from_millis(200));
    assert!(path.is_file());
    assert!(camera.sets().is_empty());
    // The same once the other has let go does put it back.
    drop(other);
    put_leftovers_back(finding(&camera), path.clone());
    assert!(eventually(|| !path.exists()));
    assert_eq!(now(&camera, ControlKind::Gain), (64, false));
}

#[test]
fn a_camera_that_says_yes_and_stays_held_keeps_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    let mut keeper = set_two(&camera, &path);
    camera.stay_held();
    keeper.give_back();
    assert!(eventually(|| keeper.returned().is_some()));
    assert_eq!(keeper.returned(), Some(Returned::Later));
    assert_eq!(now(&camera, ControlKind::Exposure), (-6, false));
    let kept: Kept = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let exposure = &kept.cameras[0].controls[0];
    assert_eq!((exposure.value, exposure.auto), (-4, true));
}

#[test]
fn a_camera_set_anew_starts_from_its_own_values_and_what_somebody_changed_is_told_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let camera = Arc::new(FakeControls::webcam());
    let mut keeper = set_two(&camera, &path);
    camera.set_elsewhere(ControlKind::Gain, 99, false);
    keeper.afresh();
    keeper.wait();
    let has = keeper.poll().unwrap().unwrap();
    let is = |kind: ControlKind| {
        has.iter()
            .find(|c| c.kind == kind)
            .map(|c| (c.value, c.auto))
    };
    assert_eq!(is(ControlKind::Exposure), Some((-4, true)));
    assert_eq!(is(ControlKind::Gain), Some((99, false)));
    assert!(!path.exists() && keeper.serves());
    keeper.give_back();
    assert!(!keeper.serves());
    assert!(eventually(|| keeper.returned().is_some()));
    let theirs = Returned::Back(vec![ControlKind::Gain]);
    assert_eq!(keeper.returned(), Some(theirs));
}
