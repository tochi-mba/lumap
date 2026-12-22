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

#[test]
fn going_live_takes_the_aiming_squares_off_with_nobody_ticking_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let mut hub = CameraHub::new(Arc::new(FakeRig::new(Vec::new())));
    let t0 = Instant::now();
    editor.start_wall_aim(Vec::new(), std::slice::from_ref(&proj), Vec::new(), t0);
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    assert!(editor.scan_pattern.is_some());
    editor.enter_show_mode();
    assert!(!editor.sightings.is_aiming());
    assert!(editor.scan_pattern.is_none(), "the show has the projector");
    assert_eq!(editor.open_outputs, [proj]);
}

/// A camera six pictures behind whose view lies `pan` pixels left of the wall it should see.
/// A `cushion` stands in the light at the lower right of the wall.
fn turning_camera(
    name: &str,
    shown: &Shown,
    pan: &Arc<Mutex<i32>>,
    cushion: &Arc<Mutex<bool>>,
) -> FakeCamera {
    let (shown, pan) = (Arc::clone(shown), Arc::clone(pan));
    let cushion = Arc::clone(cushion);
    FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |n| {
            let pan = *pan.lock().unwrap();
            let cushion = *cushion.lock().unwrap();
            let on = {
                let shown = shown.lock().unwrap();
                let at = (n as usize).checked_sub(6);
                at.and_then(|i| shown.get(i).cloned().flatten())
            };
            let mut rgba = Vec::new();
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let grain = f64::from((x * 31 + y * 17 + n as u32 * 13) % 5) - 2.0;
                    // The place in the room this pixel sees; the wall is at 32..96 of it.
                    let there = (x as i32 - pan + 1000) as u32;
                    let mut v = room(there, y) + grain;
                    let on_wall = (1032..1096).contains(&there)
                        && (18..54).contains(&y)
                        && !(cushion && there >= 1074 && y >= 36);
                    if let Some(f) = on.as_ref().filter(|_| on_wall) {
                        let (px, py) = ((there - 1032) * f.width / 64, (y - 18) * f.height / 36);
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

/// The whole of it through the editor: the wall shows the guide it draws itself, the camera
/// photographs that, and somebody does what the wall says.
#[test]
fn doing_what_the_wall_says_leads_from_the_sofa_to_got_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let shown = Shown::default();
    let (pan, name) = (Arc::new(Mutex::new(200)), "aim-turning");
    let rig = Arc::new(FakeRig::new(vec![
        turning_camera(name, &shown, &pan, &Arc::default()),
        camera("aim-idle", &shown, false),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    assert!(eventually(|| hub.ensure(name, start).is_some()));
    editor.start_wall_aim(vec![name.into()], &[proj], Vec::new(), start);

    // Where the camera is turned to next, and the words that make somebody turn it.
    let mut turns = vec![(0, "Turn it right"), (52, "Can you read this?")];
    let mut target = 200;
    let (mut said, mut heard) = (Vec::<String>::new(), 0);
    let (mut stopped, mut waits) = (None, Vec::new());
    let mut now = start;
    let mut finished = false;
    for _ in 0..900 {
        if step_aim(&mut editor, &mut hub, &rig, &shown, now) {
            finished = true;
            break;
        }
        let st = editor.sightings.aim_status().unwrap().clone();
        if st.change_seq != heard {
            heard = st.change_seq;
            if said.last() != Some(&st.primary.words) {
                said.push(st.primary.words.clone());
            }
            let answered = !matches!(
                st.primary.kind,
                sighting::AimKind::Moving | sighting::AimKind::Searching
            );
            if let Some(at) = stopped.filter(|_| answered) {
                waits.push(now.duration_since(at).as_secs_f64());
                stopped = None;
            }
        }
        if turns
            .last()
            .is_some_and(|(_, on)| st.primary.words.starts_with(on))
        {
            target = turns.pop().unwrap().0;
        }
        let mut at = pan.lock().unwrap();
        if *at != target {
            // About a second and a half from the sofa to the wall.
            *at = (*at - 6).max(target);
            stopped = Some(now);
        }
        now += Duration::from_millis(66);
    }
    assert!(finished, "it ends by itself: {said:?}");
    assert_eq!(
        said,
        [
            "Can you read this? Then turn the camera towards it.",
            "Hold it still",
            "Turn it right",
            "Hold it still",
            "Got it"
        ]
    );
    // The delay is known by the second stop: two seconds of holding still are enough there.
    assert_eq!(waits.len(), 2, "{waits:?}");
    assert!(waits[1] < 4.0, "{waits:?}");
    assert_eq!(editor.sees_wall(name), Sees::All);
}

#[test]
fn a_cushion_in_the_light_is_named_for_as_long_as_it_stands_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let shown = Shown::default();
    let (cushion, name) = (Arc::new(Mutex::new(true)), "aim-cushion");
    let rig = Arc::new(FakeRig::new(vec![
        turning_camera(name, &shown, &Arc::default(), &cushion),
        camera("aim-idle-too", &shown, false),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    assert!(eventually(|| hub.ensure(name, start).is_some()));
    editor.start_wall_aim(vec![name.into()], &[proj], Vec::new(), start);

    let (mut now, mut finished, mut named) = (start, false, 0);
    for step in 0..500 {
        if step_aim(&mut editor, &mut hub, &rig, &shown, now) {
            finished = true;
            break;
        }
        let guide = &editor.sightings.aim_status().unwrap().primary;
        // Twenty seconds: through many looks at the wall with its own marks on it.
        if step < 300 {
            if guide.kind != sighting::AimKind::Searching {
                assert_eq!(guide.words, "Something in the light", "{guide:?}");
                assert!(guide.detail.contains("lower right"), "{}", guide.detail);
                named += 1;
            }
        } else {
            *cushion.lock().unwrap() = false;
        }
        now += Duration::from_millis(66);
    }
    assert!(named > 150, "{named}");
    assert!(finished, "taken away, it is Got it and over");
    assert_eq!(editor.sees_wall(name), Sees::All);
}
