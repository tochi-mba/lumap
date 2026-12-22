#![allow(clippy::unwrap_used)]

use super::*;
use crate::physics::rng::Rng;
use crate::sighting::{render_aim, state, Square, COLS, ROWS, SQUARES};
use lumap_core::geom::Homography;

const W: u32 = 128;
const H: u32 = 72;

fn quad(l: f64, t: f64, r: f64, b: f64) -> [Vec2; 4] {
    [
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ]
}

#[derive(Clone)]
struct SimScene {
    wall: Option<[Vec2; 4]>,
    pan_x: f64,
    light: f64,
    base: f64,
    thrown: f64,
    noise: f64,
    delay: f64,
    exposure_drift: f64,
    television: bool,
    lamp: bool,
    hidden: Option<[f64; 4]>,
    stall: Option<(f64, f64)>,
}

impl Default for SimScene {
    fn default() -> Self {
        Self {
            wall: Some(quad(0.15, 0.15, 0.85, 0.85)),
            pan_x: 0.0,
            light: 90.0,
            base: 25.0,
            thrown: 0.0,
            noise: 2.5,
            delay: 0.35,
            exposure_drift: 0.0,
            television: false,
            lamp: false,
            hidden: None,
            stall: None,
        }
    }
}

fn render_cam_frame(scene: &SimScene, patchwork: &Patchwork, at: f64, rng: &mut Rng) -> Vec<u8> {
    let map = scene.wall.map(|w| Homography::unit_square_to(w).unwrap());
    let mut lit = [0.0; SQUARES];
    let shown = at >= scene.delay;
    for (i, l) in lit.iter_mut().enumerate() {
        let s = state(at - scene.delay) * patchwork.sign(i);
        *l = if shown { f64::midpoint(1.0, s) } else { 0.0 };
    }
    let gain = 1.0 + scene.exposure_drift * (at * 0.7).sin();
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let px = (f64::from(x) + 0.5) / f64::from(W);
            let py = (f64::from(y) + 0.5) / f64::from(H);
            let rx = px + scene.pan_x;
            let mut v = scene.base * (0.7 + 0.3 * (rx * 9.0).sin() * (py * 7.0).cos());
            if scene.thrown > 0.0 {
                v += scene.thrown * 0.5;
            }
            if let Some(p) = map.as_ref().and_then(|m| m.unmap(Vec2::new(px, py))) {
                let inside = (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y);
                let hidden = scene
                    .hidden
                    .is_some_and(|h| p.x > h[0] && p.x < h[2] && p.y > h[1] && p.y < h[3]);
                if inside && !hidden {
                    let sq = (p.y * ROWS as f64) as usize * COLS + (p.x * COLS as f64) as usize;
                    v += scene.light * lit[sq] * (0.8 + 0.2 * (rx * 23.0).sin());
                }
            }
            if scene.television && (0.05..0.3).contains(&px) && (0.5..0.8).contains(&py) {
                let cut = (at * 0.7).floor() + (px * 20.0).floor() * 3.0;
                v += 60.0 + 55.0 * (cut * 12.9898).sin();
            }
            if scene.lamp && (px - 0.8).hypot(py - 0.2) < 0.08 {
                v += 120.0;
            }
            let grain = rng.range(-1.0, 1.0) * scene.noise;
            let val = (v * gain + grain).round().clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[val, val, val, 255]);
        }
    }
    rgba
}

#[test]
fn camera_turning_from_sofa_to_wall_emits_messages_in_order_and_ends_got_it() {
    let patchwork = Patchwork::for_output(0);
    let mut judge = AimJudge::new(patchwork);
    let mut rng = Rng::new(77);
    let mut seen_kinds = Vec::new();
    let mut seen_words = Vec::new();
    let mut asked = -1.0;

    // 0..10.2 s: pointed at the sofa -> NoSignal ("Can you read this? Then turn the camera towards it.")
    // 10.2..11.2 s: panning from sofa to partial wall -> Moving ("Hold it still")
    // 11.2..16.2 s: stopped with left side cut off -> Guided ("Turn it left", Left arrow)
    // 16.2..17.2 s: panning to center -> Moving ("Hold it still")
    // 17.2..22.0 s: centered on wall -> GotIt ("Got it")
    for step in 0..330 {
        let at = f64::from(step) / 15.0;
        let scene = if at < 10.2 {
            SimScene {
                wall: None,
                thrown: 20.0,
                ..SimScene::default()
            }
        } else if at < 11.2 {
            let frac = (at - 10.2) / 1.0;
            SimScene {
                wall: Some(quad(-0.35, 0.15, 0.50, 0.85)),
                pan_x: frac * 0.9,
                ..SimScene::default()
            }
        } else if at < 16.2 {
            SimScene {
                wall: Some(quad(-0.35, 0.15, 0.50, 0.85)),
                pan_x: 0.9,
                ..SimScene::default()
            }
        } else if at < 17.2 {
            let frac = (at - 16.2) / 1.0;
            SimScene {
                wall: Some(quad(-0.35 + 0.50 * frac, 0.15, 0.50 + 0.35 * frac, 0.85)),
                pan_x: 0.9 + frac * 0.7,
                ..SimScene::default()
            }
        } else {
            SimScene {
                wall: Some(quad(0.15, 0.15, 0.85, 0.85)),
                pan_x: 1.6,
                ..SimScene::default()
            }
        };
        let rgba = render_cam_frame(&scene, &patchwork, at, &mut rng);
        judge.push((W, H), &rgba, at);
        if at - asked >= 0.5 {
            asked = at;
            if let Some(guide) = judge.verdict() {
                if seen_words.last() != Some(&guide.words) {
                    seen_kinds.push(guide.kind);
                    seen_words.push(guide.words.clone());
                }
            }
        }
    }

    assert!(
        seen_words
            .iter()
            .any(|w| w == "Can you read this? Then turn the camera towards it."),
        "{seen_words:?}"
    );
    assert!(
        seen_words.iter().any(|w| w == "Hold it still"),
        "{seen_words:?}"
    );
    assert!(
        seen_words.iter().any(|w| w == "Turn it left"),
        "{seen_words:?}"
    );
    assert_eq!(
        seen_words.last().map(String::as_str),
        Some("Got it"),
        "{seen_words:?}"
    );
    assert_eq!(seen_kinds.last().copied(), Some(AimKind::GotIt));
}

#[test]
fn one_corner_covered_says_what_is_in_the_light_not_turn_the_camera() {
    let patchwork = Patchwork::for_output(0);
    let mut judge = AimJudge::new(patchwork);
    let mut rng = Rng::new(19);
    let scene = SimScene {
        hidden: Some([0.66, 0.5, 1.0, 1.0]),
        ..SimScene::default()
    };
    let mut answer = None;
    let mut asked = -1.0;
    for step in 0..100 {
        let at = f64::from(step) / 15.0;
        let rgba = render_cam_frame(&scene, &patchwork, at, &mut rng);
        judge.push((W, H), &rgba, at);
        if at - asked >= 0.5 {
            asked = at;
            if let Some(g) = judge.verdict() {
                answer = Some(g);
                break;
            }
        }
    }
    let guide = answer.unwrap();
    assert_eq!(guide.kind, AimKind::Guided);
    assert_eq!(guide.arrow, AimArrow::None);
    assert!(!guide.words.to_ascii_lowercase().contains("turn"));
    assert!(!guide.detail.to_ascii_lowercase().contains("turn"));
    assert!(guide.detail.contains("lower right"), "{}", guide.detail);
    let sq = guide.squares.unwrap();
    assert!(sq.contains(&Square::Dark));
}

#[test]
fn fast_initial_answer_arrives_near_three_point_two_seconds_plus_delay() {
    let patchwork = Patchwork::for_output(1);
    let mut judge = AimJudge::new(patchwork);
    let mut rng = Rng::new(5);
    let scene = SimScene {
        delay: 0.4,
        ..SimScene::default()
    };
    let mut first_at = None;
    let mut asked = -1.0;
    for step in 0..120 {
        let at = f64::from(step) / 15.0;
        let rgba = render_cam_frame(&scene, &patchwork, at, &mut rng);
        judge.push((W, H), &rgba, at);
        if at - asked >= 0.5 {
            asked = at;
            if let Some(g) = judge.verdict() {
                first_at = Some((g, at));
                break;
            }
        }
    }
    let (guide, at) = first_at.unwrap();
    assert_eq!(guide.kind, AimKind::GotIt);
    assert!((3.2..=5.6).contains(&at), "answered at {at}s");
}

fn run_scene(
    patchwork: Patchwork,
    scene: &SimScene,
    steps: u32,
    seed: u64,
    stop_on_first: bool,
) -> Option<AimGuide> {
    let mut judge = AimJudge::new(patchwork);
    let mut rng = Rng::new(seed);
    let mut asked = -1.0;
    let mut last = None;
    for step in 0..steps {
        let at = f64::from(step) / 15.0;
        if scene.stall.is_some_and(|(s, e)| at > s && at < e) {
            continue;
        }
        let rgba = render_cam_frame(scene, &patchwork, at, &mut rng);
        judge.push((W, H), &rgba, at);
        if at - asked >= 0.5 {
            asked = at;
            if let Some(g) = judge.verdict() {
                last = Some(g);
                if stop_on_first {
                    break;
                }
            }
        }
    }
    last
}

#[test]
fn daylight_faint_light_succeeds_over_full_round() {
    let patchwork = Patchwork::for_output(0);
    let daylight = SimScene {
        light: 4.5,
        base: 170.0,
        ..SimScene::default()
    };
    assert_eq!(
        run_scene(patchwork, &daylight, 160, 101, false)
            .unwrap()
            .kind,
        AimKind::GotIt
    );
}

#[test]
fn exposure_drift_and_tv_rejection_work_in_aiming_mode() {
    let patchwork = Patchwork::for_output(0);
    let drift = SimScene {
        exposure_drift: 0.25,
        ..SimScene::default()
    };
    assert_eq!(
        run_scene(patchwork, &drift, 120, 102, true).unwrap().kind,
        AimKind::GotIt
    );

    let tv_sofa = SimScene {
        wall: None,
        thrown: 15.0,
        television: true,
        lamp: true,
        ..SimScene::default()
    };
    assert_eq!(
        run_scene(patchwork, &tv_sofa, 160, 103, true).unwrap().kind,
        AimKind::NoSignal
    );
}

#[test]
fn turned_camera_and_too_close_give_camera_perspective_arrows() {
    let patchwork = Patchwork::for_output(0);
    let [a, b, c, d] = quad(-0.25, 0.15, 0.60, 0.85);
    let upside_down = SimScene {
        wall: Some([c, d, a, b]),
        ..SimScene::default()
    };
    let guided = run_scene(patchwork, &upside_down, 120, 104, true).unwrap();
    assert_eq!(guided.kind, AimKind::Guided);
    assert_eq!(guided.arrow, AimArrow::Left);
    assert_eq!(guided.words, "Turn it left");

    let close = SimScene {
        wall: Some(quad(-0.2, -0.2, 1.2, 1.2)),
        ..SimScene::default()
    };
    let back = run_scene(patchwork, &close, 120, 105, true).unwrap();
    assert_eq!(back.arrow, AimArrow::Back);
    assert_eq!(back.words, "Move it back");
}

#[test]
fn uneven_late_phone_gives_cannot_tell_with_wifi_hint() {
    let patchwork = Patchwork::for_output(0);
    let stalled = SimScene {
        stall: Some((2.5, 7.5)),
        ..SimScene::default()
    };
    let late = run_scene(patchwork, &stalled, 160, 106, false).unwrap();
    assert_eq!(late.kind, AimKind::Unsure);
    assert_eq!(late.words, "Cannot tell");
    assert!(late.detail.contains("Wi-Fi"), "{}", late.detail);
}

#[test]
fn rendered_wall_with_steady_dots_rings_and_banner_is_still_read_cleanly() {
    let patchwork = Patchwork::for_output(0);
    let mut judge = AimJudge::new(patchwork);
    judge.set_overlay_active(true);
    let mut rng = Rng::new(33);

    let guide = AimGuide {
        kind: AimKind::GotIt,
        words: "Got it".into(),
        detail: "Sees all of it.".into(),
        arrow: AimArrow::None,
        border_signal: true,
        squares: Some([Square::Seen; SQUARES]),
        corners: Some(quad(0.15, 0.15, 0.85, 0.85)),
        turn: Some(Turn::default()),
        delay: Some(0.3),
        floor: 1.0,
        doubt: None,
    };

    // Render real wall image at 60% gentle grey with steady dots + border + "Got it" banner,
    // verify pixels, and feed it into a simulated camera viewing that wall.
    let sample_wall = render_aim(&patchwork, 1.0, GENTLE_LEVEL, Some(&guide), 320, 180);
    assert_eq!(
        sample_wall.get(2, 2),
        SIGNAL_RGBA,
        "signal border on Got it"
    );

    for step in 0..120 {
        let at = f64::from(step) / 15.0;
        let wall = render_aim(
            &patchwork,
            state((at - 0.3).max(0.0)),
            GENTLE_LEVEL,
            Some(&guide),
            W,
            H,
        );
        let mut cam = vec![0u8; (W * H * 4) as usize];
        for y in 0..H {
            for x in 0..W {
                let px = (f64::from(x) + 0.5) / f64::from(W);
                let py = (f64::from(y) + 0.5) / f64::from(H);
                let mut v = 22.0;
                if (0.15..0.85).contains(&px) && (0.15..0.85).contains(&py) {
                    let wx = (((px - 0.15) / 0.7) * f64::from(W)) as u32;
                    let wy = (((py - 0.15) / 0.7) * f64::from(H)) as u32;
                    let p = wall.get(wx.min(W - 1), wy.min(H - 1));
                    let lum = 0.2126 * f64::from(p[0])
                        + 0.7152 * f64::from(p[1])
                        + 0.0722 * f64::from(p[2]);
                    v += lum * 0.6;
                }
                let val = (v + rng.range(-1.5, 1.5)).round().clamp(0.0, 255.0) as u8;
                let idx = (y * W + x) as usize * 4;
                cam[idx..idx + 4].copy_from_slice(&[val, val, val, 255]);
            }
        }
        judge.push((W, H), &cam, at);
    }
    let out = judge.verdict().unwrap();
    assert_eq!(out.kind, AimKind::GotIt);
    assert_eq!(out.squares.unwrap(), [Square::Seen; SQUARES]);

    // Verify NoSignal and ring rendering don't panic and draw expected ring pixels.
    let mut partial = [Square::Seen; SQUARES];
    partial[0] = Square::OutOfView;
    let part_guide = AimGuide {
        kind: AimKind::Guided,
        words: "Turn it left".into(),
        arrow: AimArrow::Left,
        border_signal: false,
        squares: Some(partial),
        ..guide
    };
    let part_wall = render_aim(&patchwork, 1.0, GENTLE_LEVEL, Some(&part_guide), 240, 160);
    // Square 0 center (20, 20) is an empty ring (center stays background, ring radius ~6px is white).
    assert_ne!(part_wall.get(20, 20), SIGNAL_RGBA);
    let no_sig = render_aim(
        &patchwork,
        1.0,
        GENTLE_LEVEL,
        Some(&AimGuide::from_sighting(
            &Sighting::only(Answer::No, 1.0),
            None,
        )),
        320,
        180,
    );
    assert_eq!(no_sig.width, 320);
}

#[test]
fn a_judge_learns_what_its_copy_worked_out_and_keeps_its_own_pictures() {
    let patchwork = Patchwork::for_output(1);
    let mut judge = AimJudge::new(patchwork);
    let mut rng = Rng::new(5);
    let scene = SimScene {
        delay: 0.4,
        ..SimScene::default()
    };
    let mut asked = -1.0;
    let mut first = None;
    for step in 0..120 {
        let at = f64::from(step) / 15.0;
        let rgba = render_cam_frame(&scene, &patchwork, at, &mut rng);
        // As the app does it: a copy works the answer out while more pictures come in here.
        let copy = (at - asked >= 0.5).then(|| {
            asked = at;
            judge.clone()
        });
        judge.push((W, H), &rgba, at);
        let Some(mut copy) = copy else { continue };
        let said = copy.verdict();
        judge.learn(copy);
        assert_eq!(judge.judge.looks.back().map(|l| l.at), Some(at));
        if said.is_some() {
            first = said;
            break;
        }
    }
    assert_eq!(first.unwrap().kind, AimKind::GotIt);
    // The delay is known from here on, so the next look is a quick one.
    assert!(judge.first_settled);
    assert!((judge.known_delay.unwrap() - 0.4).abs() < 0.2);
    assert_eq!(judge.last_guide.kind, AimKind::GotIt);
}
