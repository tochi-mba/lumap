use super::*;
use crate::camera::fakes::eventually;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig};
use lumap_vision::sighting::AimArrow;
use std::sync::Mutex;

const CAM_W: u32 = 128;
const CAM_H: u32 = 72;
const DELAY_FRAMES: usize = 5;
type Shown = Arc<Mutex<Vec<Option<Arc<Frame>>>>>;

#[derive(Clone, Copy)]
struct MockScene {
    wall: Option<[Vec2; 4]>,
    pan_x: f64,
    thrown: f64,
    hidden: Option<[f64; 4]>,
}

fn quad(l: f64, t: f64, r: f64, b: f64) -> [Vec2; 4] {
    [
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ]
}

fn mock_camera(name: &str, shown: &Shown, scene: &Arc<Mutex<MockScene>>) -> FakeCamera {
    let (shown, scene) = (Arc::clone(shown), Arc::clone(scene));
    FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |n| {
            let on = {
                let frames = shown.lock().unwrap();
                (n as usize)
                    .checked_sub(DELAY_FRAMES)
                    .and_then(|i| frames.get(i).cloned().flatten())
            };
            let sc = *scene.lock().unwrap();
            let map = sc.wall.and_then(|w| Homography::unit_square_to(w).ok());
            let mut rgba = Vec::with_capacity((CAM_W * CAM_H * 4) as usize);
            for y in 0..CAM_H {
                for x in 0..CAM_W {
                    let (px, py) = (
                        (f64::from(x) + 0.5) / f64::from(CAM_W),
                        (f64::from(y) + 0.5) / f64::from(CAM_H),
                    );
                    let rx = px + sc.pan_x;
                    let mut v =
                        25.0 * (0.7 + 0.3 * (rx * 9.0).sin() * (py * 7.0).cos()) + sc.thrown * 0.5;
                    if let (Some(f), Some(p)) = (
                        on.as_ref(),
                        map.as_ref().and_then(|m| m.unmap(Vec2::new(px, py))),
                    ) {
                        let inside = (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y);
                        let hidden = sc
                            .hidden
                            .is_some_and(|h| p.x > h[0] && p.x < h[2] && p.y > h[1] && p.y < h[3]);
                        if inside && !hidden {
                            let fx = ((p.x * f64::from(f.width)) as u32).min(f.width - 1);
                            let fy = ((p.y * f64::from(f.height)) as u32).min(f.height - 1);
                            let i = ((fy * f.width + fx) * 4) as usize;
                            // Average RGB so colored overlay dots do not turn dark or clip.
                            let luma = (f64::from(f.rgba[i])
                                + f64::from(f.rgba[i + 1])
                                + f64::from(f.rgba[i + 2]))
                                / 3.0;
                            v += luma * 0.4;
                        }
                    }
                    let grain = f64::from((x * 31 + y * 17 + n as u32 * 13) % 5) - 2.0;
                    let byte = (v + grain).round().clamp(0.0, 255.0) as u8;
                    rgba.extend_from_slice(&[byte, byte, byte, 255]);
                }
            }
            Frame {
                width: CAM_W,
                height: CAM_H,
                rgba,
            }
        }),
    )
}

fn test_editor(root: &std::path::Path) -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.outputs.truncate(1);
    editor.sightings.sync(root);
    editor
}

fn step_one_camera(
    editor: &mut Editor,
    hub: &mut CameraHub,
    rig: &FakeRig,
    shown: &Shown,
    now: Instant,
) -> bool {
    let on = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
    shown.lock().unwrap().push(on);
    rig.camera(0).advance();
    let mut done = editor.tick_wall_aim(hub, now);
    let asked = Instant::now();
    while !done
        && editor
            .sightings
            .aim
            .as_ref()
            .is_some_and(AimSession::is_thinking)
    {
        assert!(asked.elapsed() < Duration::from_mins(1), "worker stalled");
        std::thread::sleep(Duration::from_millis(2));
        done = editor.tick_wall_aim(hub, now);
    }
    done
}

#[test]
#[allow(clippy::too_many_lines)]
fn sofa_to_wall_emits_each_message_once_in_order_and_ends_got_it() {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Phase {
        Sofa,
        PanToPart,
        HoldPart,
        PanToWall,
        HoldWall,
        HoldGotIt,
    }

    let dir = tempfile::tempdir().unwrap();
    let mut editor = test_editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let cam_name = "aim-sofa-to-wall";
    let shown = Shown::default();
    let scene = Arc::new(Mutex::new(MockScene {
        wall: None,
        pan_x: 0.0,
        thrown: 20.0,
        hidden: None,
    }));
    let rig = Arc::new(FakeRig::new(vec![mock_camera(cam_name, &shown, &scene)]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    assert!(eventually(|| hub.ensure(cam_name, start).is_some()));

    editor.start_wall_aim(
        vec![cam_name.into()],
        std::slice::from_ref(&proj),
        Vec::new(),
        start,
    );
    let (mut phase, mut phase_at, mut now) = (Phase::Sofa, start, start);
    let (mut last_seq, mut transitions, mut finished) = (0, Vec::new(), false);

    for _ in 0..900 {
        let t = now.saturating_duration_since(phase_at).as_secs_f64();
        let f = (t / 1.0).min(1.0);
        *scene.lock().unwrap() = match phase {
            Phase::Sofa => MockScene {
                wall: None,
                pan_x: 0.0,
                thrown: 20.0,
                hidden: None,
            },
            Phase::PanToPart => MockScene {
                wall: Some(quad(-0.35, 0.15, 0.50, 0.85)),
                pan_x: f * 2.0,
                thrown: 0.0,
                hidden: None,
            },
            Phase::HoldPart => MockScene {
                wall: Some(quad(-0.35, 0.15, 0.50, 0.85)),
                pan_x: 2.0,
                thrown: 0.0,
                hidden: None,
            },
            Phase::PanToWall => MockScene {
                wall: Some(quad(-0.35 + 0.50 * f, 0.15, 0.50 + 0.35 * f, 0.85)),
                pan_x: 2.0 + f * 2.0,
                thrown: 0.0,
                hidden: None,
            },
            Phase::HoldWall | Phase::HoldGotIt => MockScene {
                wall: Some(quad(0.15, 0.15, 0.85, 0.85)),
                pan_x: 4.0,
                thrown: 0.0,
                hidden: None,
            },
        };
        if step_one_camera(&mut editor, &mut hub, &rig, &shown, now) {
            finished = true;
            break;
        }
        if let Some(st) = editor.sightings.aim_status() {
            if st.change_seq != last_seq {
                assert_eq!(st.change_seq, last_seq + 1, "each change increments once");
                last_seq = st.change_seq;
                transitions.push(st.primary.words.clone());
            }
            match (phase, st.primary.kind) {
                (Phase::Sofa, AimKind::NoSignal) => (phase, phase_at) = (Phase::PanToPart, now),
                (Phase::PanToPart, AimKind::Moving) if t >= 0.9 => {
                    (phase, phase_at) = (Phase::HoldPart, now);
                }
                (Phase::PanToPart, _) if t >= 1.0 => (phase, phase_at) = (Phase::HoldPart, now),
                (Phase::HoldPart, AimKind::Guided) => {
                    assert_eq!(st.primary.arrow, AimArrow::Left);
                    (phase, phase_at) = (Phase::PanToWall, now);
                }
                (Phase::PanToWall, AimKind::Moving) if t >= 0.9 => {
                    (phase, phase_at) = (Phase::HoldWall, now);
                }
                (Phase::PanToWall, _) if t >= 1.0 => (phase, phase_at) = (Phase::HoldWall, now),
                (Phase::HoldWall, AimKind::GotIt) => {
                    assert!(st.primary.border_signal);
                    (phase, phase_at) = (Phase::HoldGotIt, now);
                }
                _ => {}
            }
        }
        now += Duration::from_millis(66);
    }

    let words: Vec<&str> = transitions.iter().map(String::as_str).collect();
    let expected = [
        "Can you read this? Then turn the camera towards it.",
        "Hold it still",
        "Turn it left",
        "Hold it still",
        "Got it",
    ];
    let mut cursor = 0;
    for msg in expected {
        let found = words[cursor..]
            .iter()
            .position(|w| *w == msg)
            .unwrap_or_else(|| panic!("missing '{msg}' in {words:?}"));
        cursor += found + 1;
    }
    assert_eq!(words.last().copied(), Some("Got it"), "{words:?}");
    assert!(finished, "aiming auto-exited 3 s after Got it");
    assert!(editor.scan_pattern.is_none());
    assert!(editor.open_outputs.is_empty());
    assert_eq!(editor.sees(cam_name, &proj), Sees::All);
}

#[test]
fn covered_corner_says_something_is_in_the_light_not_turn_the_camera() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = test_editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let cam_name = "aim-covered-corner";
    let shown = Shown::default();
    let scene = Arc::new(Mutex::new(MockScene {
        wall: Some(quad(0.15, 0.15, 0.85, 0.85)),
        pan_x: 0.0,
        thrown: 0.0,
        hidden: Some([0.66, 0.5, 1.0, 1.0]),
    }));
    let rig = Arc::new(FakeRig::new(vec![mock_camera(cam_name, &shown, &scene)]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    assert!(eventually(|| hub.ensure(cam_name, start).is_some()));

    editor.start_wall_aim(
        vec![cam_name.into()],
        std::slice::from_ref(&proj),
        Vec::new(),
        start,
    );
    let mut now = start;
    let mut saw_guided = None;
    for _ in 0..200 {
        assert!(!step_one_camera(&mut editor, &mut hub, &rig, &shown, now));
        if let Some(st) = editor
            .sightings
            .aim_status()
            .filter(|s| s.primary.kind == AimKind::Guided)
        {
            saw_guided = Some(st.clone());
            break;
        }
        now += Duration::from_millis(66);
    }
    let Some(st) = saw_guided else {
        panic!("expected a guided answer for the covered corner");
    };
    assert_eq!(st.change_seq, 1);
    assert_eq!(st.primary.arrow, AimArrow::None);
    assert_eq!(st.primary.words, "Something in the light");
    assert!(
        st.announcement.starts_with("Something is in the light"),
        "{}",
        st.announcement
    );
    assert!(
        !st.announcement.to_ascii_lowercase().contains("turn"),
        "{}",
        st.announcement
    );
    assert!(
        st.primary.detail.contains("lower right"),
        "{}",
        st.primary.detail
    );
    assert!(st
        .primary
        .squares
        .is_some_and(|sq| sq.contains(&sighting::Square::Dark)));
    editor.stop_wall_aim();
}

#[test]
fn frozen_camera_stops_immediately_on_esc_timeout_and_show_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = test_editor(dir.path());
    let proj = editor.project.outputs[0].id.clone();
    let cam_name = "aim-frozen-cam";
    let rig = Arc::new(FakeRig::new(vec![FakeCamera::solid(
        cam_name,
        CAM_W,
        CAM_H,
        [42, 42, 42, 255],
    )]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let t0 = Instant::now();
    assert!(eventually(|| hub.ensure(cam_name, t0).is_some()));

    editor.start_wall_aim(
        vec![cam_name.into()],
        std::slice::from_ref(&proj),
        Vec::new(),
        t0,
    );
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    assert!(!editor.tick_wall_aim(&mut hub, t0 + Duration::from_secs(3)));
    let esc_at = Instant::now();
    editor.stop_wall_aim();
    assert!(esc_at.elapsed() < Duration::from_millis(250));
    assert!(
        !editor.sightings.is_aiming()
            && editor.scan_pattern.is_none()
            && editor.open_outputs.is_empty()
    );

    editor.start_wall_aim(
        vec![cam_name.into()],
        std::slice::from_ref(&proj),
        Vec::new(),
        t0,
    );
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    let timeout_at = Instant::now();
    assert!(editor.tick_wall_aim(&mut hub, t0 + AIM_TIMEOUT));
    assert!(timeout_at.elapsed() < Duration::from_millis(250));
    assert!(
        !editor.sightings.is_aiming()
            && editor.scan_pattern.is_none()
            && editor.open_outputs.is_empty()
    );

    editor.start_wall_aim(
        vec![cam_name.into()],
        std::slice::from_ref(&proj),
        Vec::new(),
        t0,
    );
    assert!(!editor.tick_wall_aim(&mut hub, t0));
    editor.show_mode = true;
    let show_at = Instant::now();
    assert!(editor.tick_wall_aim(&mut hub, t0 + Duration::from_secs(1)));
    assert!(show_at.elapsed() < Duration::from_millis(250));
    assert!(!editor.sightings.is_aiming() && editor.scan_pattern.is_none());
    assert_eq!(editor.open_outputs, vec![proj]);
}
