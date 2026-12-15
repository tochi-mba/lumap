#![allow(clippy::unwrap_used)]

use super::*;
use crate::camera::fakes::eventually;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig};
use std::sync::Mutex;

/// What the projector showed, one picture after another.
type Shown = Arc<Mutex<Vec<Option<Arc<Frame>>>>>;

const WIDTH: u32 = 128;
const HEIGHT: u32 = 72;

/// The room behind the projector's light: the same in every picture.
fn room(x: u32, y: u32) -> f64 {
    60.0 + 30.0 * (f64::from(x) / 9.0).sin() * (f64::from(y) / 7.0).cos()
}

/// A camera six pictures behind that sees the wall in the middle of its picture, or only the
/// room.
fn camera(name: &str, shown: &Shown, wall: bool) -> FakeCamera {
    let shown = Arc::clone(shown);
    FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |n| {
            let on = {
                let shown = shown.lock().unwrap();
                let at = (n as usize).checked_sub(6);
                at.and_then(|i| shown.get(i).cloned().flatten())
            };
            let mut rgba = Vec::new();
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    // A little grain, as every camera has.
                    let grain = f64::from((x * 31 + y * 17 + n as u32 * 13) % 5) - 2.0;
                    let mut v = room(x, y) + grain;
                    let on_wall = (32..96).contains(&x) && (18..54).contains(&y);
                    if let Some(f) = on.as_ref().filter(|_| wall && on_wall) {
                        let (px, py) = ((x - 32) * f.width / 64, (y - 18) * f.height / 36);
                        v += f64::from(f.rgba[((py * f.width + px) * 4) as usize]) * 0.5;
                    }
                    let v = v.clamp(0.0, 255.0) as u8;
                    rgba.extend_from_slice(&[v, v, v, 255]);
                }
            }
            Frame {
                width: WIDTH,
                height: HEIGHT,
                rgba,
            }
        }),
    )
}

/// An editor with one projector, its answers kept in `root`.
fn editor(root: &Path) -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.outputs.truncate(1);
    editor.sightings.sync(root);
    editor
}

/// Runs a check with two cameras, "sees" and "away", and gives back what they showed last.
fn checked(editor: &mut Editor, names: [&str; 2]) -> [Arc<Frame>; 2] {
    let shown = Shown::default();
    let rig = Arc::new(FakeRig::new(vec![
        camera(names[0], &shown, true),
        camera(names[1], &shown, false),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    for name in names {
        assert!(eventually(|| hub.ensure(name, start).is_some()));
    }
    let projector = editor.project.outputs[0].id.clone();
    let mut check = Check::start(editor, names.map(String::from).to_vec(), &[projector]);
    let mut now = start;
    let mut over = false;
    for _ in 0..600 {
        let on = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
        shown.lock().unwrap().push(on);
        rig.camera(0).advance();
        rig.camera(1).advance();
        over = check.tick(editor, &mut hub, now);
        if over {
            break;
        }
        // The answers are worked out on threads of their own, in real time: the check's clock
        // stands still until they are in, however slow the machine is.
        let asked = Instant::now();
        while !over && check.watching.iter().any(|c| c.thinking.is_some()) {
            assert!(asked.elapsed() < Duration::from_mins(1), "an answer");
            std::thread::sleep(Duration::from_millis(2));
            over = check.tick(editor, &mut hub, now);
        }
        if over {
            break;
        }
        now += Duration::from_millis(66);
    }
    assert!(over, "the check ends");
    assert_eq!(check.found().len(), 2);
    names.map(|n| hub.stream(n).unwrap().latest().unwrap())
}

#[test]
fn every_camera_is_asked_at_once_and_the_answers_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let projector = editor.project.outputs[0].id.clone();
    let (sees, away) = ("sees (sighting test)", "away (sighting test)");
    assert_eq!(editor.sees_wall(sees), Sees::NotChecked);
    let pictures = checked(&mut editor, [sees, away]);

    assert_eq!(editor.sees(sees, &projector), Sees::All);
    assert_eq!(editor.sees_wall(sees), Sees::All);
    assert!(editor.sees_words(sees).is_empty(), "nothing to do");
    let delay = editor.seen_delay(sees).unwrap().as_secs_f64();
    assert!((0.2..0.7).contains(&delay), "{delay}");
    assert_eq!(editor.sees_wall(away), Sees::No);
    assert!(editor.sees_words(away)[0].contains("Turn the camera"));
    assert!(editor.sees_checked(away).is_some());
    assert!(editor.scan_pattern.is_none(), "the wall is free again");
    assert!(editor.open_outputs.is_empty(), "and its window closed");

    // The projector goes to another size: nobody has checked that.
    let width = editor.project.outputs[0].width;
    editor.project.outputs[0].width = width / 2;
    assert_eq!(editor.sees_wall(sees), Sees::NotChecked);
    editor.project.outputs[0].width = width;
    // So does a turned picture.
    editor.project.camera.view.turn = 90;
    assert_eq!(editor.sees_wall(sees), Sees::NotChecked);
    editor.project.camera.view.turn = 0;
    assert_eq!(editor.sees_wall(sees), Sees::All);

    a_moved_camera_is_not_believed(&mut editor, sees, &pictures[0]);

    // Another run of lumap believes it once it has seen the same picture for a while.
    let mut later = self::editor(dir.path());
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
    let t = Instant::now();
    later.sightings.compare(sees, &pictures[0], t);
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
    later.sightings.compare(sees, &pictures[0], t + SURE_AFTER);
    assert_eq!(later.sees_wall(sees), Sees::All);
}

fn a_moved_camera_is_not_believed(editor: &mut Editor, key: &str, picture: &Frame) {
    let t = Instant::now();
    let mut turned = picture.clone();
    let row = WIDTH as usize * 4;
    for line in turned.rgba.chunks_mut(row) {
        line.rotate_left(28 * 4);
    }
    editor.sightings.compare(key, &turned, t);
    assert_eq!(editor.sees_wall(key), Sees::All, "somebody walks by");
    editor.sightings.compare(key, &turned, t + SURE_AFTER);
    assert_eq!(editor.sees_wall(key), Sees::NotChecked);
    // It was put back.
    editor.sightings.compare(key, picture, t + SURE_AFTER);
    let much_later = t + SURE_AFTER * 2;
    editor.sightings.compare(key, picture, much_later);
    assert_eq!(editor.sees_wall(key), Sees::All);
}

#[test]
fn a_show_that_starts_ends_the_check_and_keeps_the_windows() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let projector = editor.project.outputs[0].id.clone();
    let mut hub = CameraHub::new(Arc::new(FakeRig::new(Vec::new())));
    let mut check = Check::start(&editor, Vec::new(), std::slice::from_ref(&projector));
    let now = Instant::now();
    assert!(!check.tick(&mut editor, &mut hub, now));
    assert_eq!(check.projector(), Some((projector.as_str(), 0)));
    assert!(editor.scan_pattern.is_some());
    editor.show_mode = true;
    assert!(check.tick(&mut editor, &mut hub, now));
    assert!(editor.scan_pattern.is_none());
    assert_eq!(editor.open_outputs, [projector]);
    assert!(check.found().is_empty());
}
