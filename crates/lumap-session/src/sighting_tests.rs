#![allow(clippy::unwrap_used)]

use super::*;
use crate::camera::fakes::eventually;
use crate::displays::MonitorInfo;
use lumap_core::project::{demo_project, Placement};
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
    let both = [away.to_string(), sees.to_string()];
    assert_eq!(editor.widest_camera(&both).as_deref(), Some(sees));
    assert_eq!(editor.widest_camera(&both[1..]), None, "nothing to compare");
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

/// Puts the editor's projector on the display called `monitor` that starts at `x`.
fn place(editor: &mut Editor, monitor: &str, x: i32) {
    editor.project.outputs[0].placement = Some(Placement {
        monitor: monitor.into(),
        x,
        y: 0,
    });
}

#[test]
fn a_display_that_only_changed_its_name_keeps_what_the_camera_saw() {
    let dir = tempfile::tempdir().unwrap();
    let mut before = editor(dir.path());
    place(&mut before, r"\\.\DISPLAY2", 1920);
    let (sees, away) = ("sees (renamed display)", "away (renamed display)");
    let pictures = checked(&mut before, [sees, away]);
    assert_eq!(before.sees_wall(sees), Sees::All);

    // The computer starts again, and the same display is number 3 now.
    let mut later = editor(dir.path());
    place(&mut later, r"\\.\DISPLAY2", 1920);
    let display = |name: &str, x| MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    };
    let t = Instant::now();
    later.screens.displays.heard(Vec::new());
    later.settle_displays(
        &[display(r"\\.\DISPLAY1", 0), display(r"\\.\DISPLAY3", 1920)],
        t,
    );
    let placed = later.project.outputs[0].placement.clone().unwrap();
    assert_eq!(placed.monitor, r"\\.\DISPLAY3", "it goes by its new name");
    later.sightings.compare(sees, &pictures[0], t);
    later.sightings.compare(sees, &pictures[0], t + SURE_AFTER);
    assert_eq!(later.sees_wall(sees), Sees::All);

    // Another place is another display, and a window on no display is another picture.
    place(&mut later, r"\\.\DISPLAY3", 3840);
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
    place(&mut later, "", 1920);
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
    later.project.outputs[0].placement = None;
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
    // So is another size.
    place(&mut later, r"\\.\DISPLAY3", 1920);
    assert_eq!(later.sees_wall(sees), Sees::All);
    later.project.outputs[0].width = 1280;
    assert_eq!(later.sees_wall(sees), Sees::NotChecked);
}

/// The file as lumap 0.16 wrote it.
#[test]
fn answers_kept_by_an_older_lumap_still_count_under_the_displays_new_name() {
    const OLD: &str = r#"[{"camera":"desk","projector":"left","said":"all","when":1,
        "view":{"turn":0,"mirror":false},"size":[128,72],
        "shown_on":"1920x1080 Some(Placement { monitor: \"\\\\\\\\.\\\\DISPLAY2\", x: 1920, y: 0 })",
        "still":[]}]"#;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(FILE), OLD).unwrap();
    let mut editor = editor(dir.path());
    // The camera stands where it stood.
    editor.sightings.standing.insert(
        "desk".into(),
        Standing {
            same: true,
            other_since: None,
        },
    );
    for name in [r"\\.\DISPLAY2", r"\\.\DISPLAY3"] {
        place(&mut editor, name, 1920);
        assert_eq!(editor.sees("desk", "left"), Sees::All, "{name}");
    }
    place(&mut editor, r"\\.\DISPLAY3", 3840);
    assert_eq!(editor.sees("desk", "left"), Sees::NotChecked);
}

#[test]
fn the_camera_whose_light_fills_the_most_pixels_is_the_widest() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let output = editor.project.outputs[0].clone();
    let seen = |x0: f64, y0: f64, x1: f64, y1: f64| {
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        Sighting {
            answer: Answer::All,
            corners: Some(corners.map(|(x, y)| lumap_core::geom::Vec2::new(x, y))),
            ..NOTHING
        }
    };
    // Half of a 640 by 480 picture is fewer pixels than a tenth of a 1920 by 1080 one.
    let small = light_px(&seen(0.0, 0.0, 0.5, 1.0), (640, 480));
    let large = light_px(&seen(0.4, 0.4, 0.9, 0.6), (1920, 1080));
    assert_eq!(small.map(f64::round), Some(153_600.0));
    assert_eq!(large.map(f64::round), Some(207_360.0));
    assert_eq!(light_px(&NOTHING, (640, 480)), None);

    for (camera, size, light) in [
        ("laptop", (640, 480), small),
        ("phone", (1920, 1080), large),
    ] {
        editor.sightings.keep(Kept {
            camera: camera.into(),
            projector: output.id.clone(),
            said: Said::All,
            advice: None,
            delay: None,
            when: 1,
            view: CameraView::default(),
            size,
            shown_on: shown_on(&output),
            still: Vec::new(),
            light,
        });
    }
    let both = ["laptop".to_string(), "phone".to_string()];
    assert_eq!(editor.widest_camera(&both).as_deref(), Some("phone"));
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

fn step_aim(
    editor: &mut Editor,
    hub: &mut CameraHub,
    rig: &FakeRig,
    shown: &Shown,
    now: Instant,
) -> bool {
    let on = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
    shown.lock().unwrap().push(on);
    for i in 0..2 {
        rig.camera(i).advance();
    }
    let done = editor.tick_wall_aim(hub, now);
    let asked = Instant::now();
    while !done
        && editor
            .sightings
            .aim
            .as_ref()
            .is_some_and(AimSession::is_thinking)
    {
        assert!(asked.elapsed() < Duration::from_mins(1));
        std::thread::sleep(Duration::from_millis(2));
        if editor.tick_wall_aim(hub, now) {
            return true;
        }
    }
    done
}

#[test]
fn aiming_starts_gentle_auto_exits_after_got_it_and_reports_overlapping_projectors() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = Editor::new(demo_project(), None);
    editor.project.outputs.truncate(2);
    editor.sightings.sync(dir.path());
    let left_id = editor.project.outputs[0].id.clone();
    let right_id = editor.project.outputs[1].id.clone();
    let shown = Shown::default();
    let (sees_cam, away_cam) = ("aim-sees", "aim-away");
    let rig = Arc::new(FakeRig::new(vec![
        camera(sees_cam, &shown, true),
        camera(away_cam, &shown, false),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    for k in [sees_cam, away_cam] {
        assert!(eventually(|| hub.ensure(k, start).is_some()));
    }
    editor.start_wall_aim(
        vec![sees_cam.into(), away_cam.into()],
        std::slice::from_ref(&left_id),
        Vec::new(),
        start,
    );
    assert_eq!(
        editor.sightings.aim_status().unwrap().level,
        sighting::GENTLE_LEVEL
    );
    let mut now = start;
    let mut saw_got_it = false;
    let mut finished = false;
    for _ in 0..320 {
        if step_aim(&mut editor, &mut hub, &rig, &shown, now) {
            finished = true;
            break;
        }
        if let Some(st) = editor.sightings.aim_status() {
            if st.primary.kind == sighting::AimKind::GotIt {
                saw_got_it = true;
                assert!(st.primary.border_signal);
                assert_eq!(st.primary.words, "Got it");
                assert_eq!(st.cameras.len(), 2);
            }
        }
        now += Duration::from_millis(66);
    }
    assert!(saw_got_it, "aiming reached Got it");
    assert!(finished, "aiming auto-exited 3s after Got it");
    assert!(editor.scan_pattern.is_none());
    assert!(editor.open_outputs.is_empty());
    assert_eq!(editor.sees(sees_cam, &left_id), Sees::All);

    // Simulate overlapping projector pair: sees left, not right.
    let kept_left = editor.sightings.of(sees_cam, &left_id).unwrap().clone();
    editor.sightings.keep(Kept {
        projector: right_id,
        said: Said::No,
        advice: Some("Does not see it.".into()),
        ..kept_left
    });
    assert_eq!(
        editor.sees_pair_summary(sees_cam).as_deref(),
        Some("Sees Left, not Right")
    );
}

#[test]
fn aiming_ends_on_three_minute_timeout_and_show_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let mut hub = CameraHub::new(Arc::new(FakeRig::new(Vec::new())));
    let t0 = Instant::now();
    editor.start_wall_aim(Vec::new(), std::slice::from_ref(&proj), Vec::new(), t0);
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    assert!(editor.tick_wall_aim(&mut hub, t0 + AIM_TIMEOUT));
    assert!(!editor.sightings.is_aiming());
    assert!(editor.scan_pattern.is_none());

    editor.start_wall_aim(Vec::new(), std::slice::from_ref(&proj), Vec::new(), t0);
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    editor.show_mode = true;
    assert!(editor.tick_wall_aim(&mut hub, t0 + Duration::from_secs(1)));
    assert!(!editor.sightings.is_aiming());
}
