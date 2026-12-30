#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::RoomTuning;

#[test]
fn a_room_source_nobody_asks_for_rests_until_it_is_asked_again() {
    let fresh = Asked::new();
    assert!(!fresh.resting(), "new: it draws its first pictures unasked");
    let Some(born) = Instant::now().checked_sub(REST_AFTER * 4) else {
        return;
    };
    let old = Asked {
        born,
        at_ms: Arc::new(AtomicU64::new(0)),
    };
    assert!(old.resting(), "nobody asked for a long time");
    old.now();
    assert!(!old.resting(), "asked: it draws again");
}

#[test]
fn edges_shrink_and_clearing_reaches_running_paint() {
    let mut e = Gray::new(9, 9);
    e.set(4, 4, 255);
    let small = solids::shrink_edges(&e, (3, 3));
    assert_eq!(small.get(1, 1), 255);
    assert_eq!(small.data.iter().filter(|&&v| v > 0).count(), 1);
    assert!(!clear_paint("nobody"));
    let c = counter("paint-a");
    assert!(clear_paint("paint-a"));
    assert_eq!(c.load(Ordering::Relaxed), 1);
}

#[test]
fn shadows_fill_and_monsters_draw_inside_the_shadow_only() {
    // The simulated shadow: a disc 61 px across in the middle of a 640 by 360 frame.
    let pointer = Inputs {
        sim_pointer: Some(([0.5, 0.5], false)),
        ..Inputs::default()
    };
    let pixel = |frame: &Frame, x: usize, y: usize| {
        let i = (y * frame.width as usize + x) * 4;
        [
            frame.rgba[i],
            frame.rgba[i + 1],
            frame.rgba[i + 2],
            frame.rgba[i + 3],
        ]
    };
    let second = |effect: RoomEffect, color: [f32; 4], inputs: &Inputs| {
        let kind = SourceKind::Room {
            projector: "left".into(),
            effect,
            color,
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let mut state = State::default();
        let mut frame = render(&kind, inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        for i in 1..30 {
            frame = render(
                &kind,
                inputs,
                &mut state,
                1.0 / 30.0,
                f64::from(i) / 30.0,
                0,
            );
        }
        frame
    };
    // The fill: under D1 safety, the dilated shadow margin stays dark when no backdrop is set,
    // and the far corner stays dark.
    let fill = second(RoomEffect::ShadowFill, [1.0, 0.5, 0.0, 0.5], &pointer);
    let inside = pixel(&fill, 320, 180);
    assert_eq!(inside, [0; 4], "no trick light inside shadow margin");
    assert_eq!(pixel(&fill, 10, 10), [0; 4]);
    // Monsters: under D1 safety, no bright white eyes or teeth draw inside the shadow margin,
    // and nothing draws far outside it.
    let eyes = second(RoomEffect::ShadowMonsters, [0.2, 1.0, 0.3, 1.0], &pointer);
    let mut white = 0;
    for y in 0..360 {
        for x in 0..640 {
            let px = pixel(&eyes, x, y);
            let far = (x as f64 + 0.5 - 320.0).hypot(y as f64 + 0.5 - 180.0);
            if px.iter().all(|v| *v > 225) {
                white += 1;
            }
            assert!(far < 160.0 || px[3] == 0, "light at ({x}, {y})");
        }
    }
    assert_eq!(white, 0, "no white eyes or teeth inside shadow margin");
    // With a camera watching, the backlight comes up on a dark backdrop, under the fill. It
    // is a pool: whole beside the shadow, and pure black at every edge of the frame, so no
    // lit rectangle shows round the picture on a dark wall. Inside the shadow, light is
    // clamped to that same steady backlight pool.
    let watched = Inputs {
        backdrop: Some(Arc::new(Gray::new(16, 9))),
        ..pointer.clone()
    };
    let lit = second(RoomEffect::ShadowFill, [1.0, 0.5, 0.0, 1.0], &watched);
    let wall = pixel(&lit, 200, 180);
    let reads =
        0.2126 * f64::from(wall[0]) + 0.7152 * f64::from(wall[1]) + 0.0722 * f64::from(wall[2]);
    let reads = reads * f64::from(wall[3]) / 255.0;
    assert!((74.0..100.0).contains(&reads), "{wall:?} reads {reads}");
    let center = pixel(&lit, 320, 180);
    assert!((76..=77).contains(&center[3]), "{center:?}");
    assert_eq!(pixel(&lit, 10, 10), [0; 4], "the corner is left dark");
    for x in 0..640 {
        for y in [0, 359] {
            assert_eq!(pixel(&lit, x, y), [0; 4], "light at the edge ({x}, {y})");
        }
    }
    for y in 0..360 {
        for x in [0, 639] {
            assert_eq!(pixel(&lit, x, y), [0; 4], "light at the edge ({x}, {y})");
        }
    }
    let eyes = second(RoomEffect::ShadowMonsters, [1.0; 4], &watched);
    assert!((76..=77).contains(&pixel(&eyes, 200, 180)[3]));
    assert_eq!(
        pixel(&eyes, 10, 10),
        [0; 4],
        "the monsters' corner is dark too"
    );
    // Snow has no use for a backdrop.
    let snow = second(RoomEffect::Snow, [1.0; 4], &watched);
    assert_eq!((snow.width, snow.height), (640, 360));
}

#[test]
fn a_room_source_renders_without_a_scan_and_stops_on_drop() {
    let kind = SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Snow,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    };
    let mut src = RoomSource::start(
        "snow",
        kind.clone(),
        Arc::new(Mutex::new(Inputs::default())),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut frame = src.frame(0.0);
    while frame.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        frame = src.frame(0.0);
    }
    let frame = frame.unwrap();
    assert_eq!((frame.width, frame.height), (640, 360));
    assert!(src.is_live());
    src.configure(&kind);
    drop(src);
}

#[test]
fn a_drawing_camera_s_picture_is_mirrored_onto_the_wall() {
    let mut seen = Seen {
        size: (200, 100),
        ..Default::default()
    };
    seen.gestures.push(lumap_vision::gestures::GestureReading {
        gesture: lumap_core::cammap::Gesture::Pinch,
        value: 1.0,
    });
    let mut lm = [Vec2::new(0.0, 0.0); 21];
    lm[4] = Vec2::new(50.0, 25.0);
    lm[8] = Vec2::new(50.0, 25.0);
    seen.hands.push(lumap_vision::gestures::HandPose {
        landmarks: lm,
        handedness: 1.0,
        score: 0.99,
        track: 1,
        carried: false,
    });
    let shared = Arc::new(VisionShared::default());
    *shared.seen.lock().unwrap() = seen.clone();
    let inputs = Inputs {
        vision: Some(shared),
        own_camera: true,
        ..Inputs::default()
    };
    // The camera faces the person drawing: a hand a quarter of the way across its picture is
    // three quarters of the way across the wall, and as far down as it looks.
    let pt = pen_position(&inputs, PaintInput::Hand, (600, 300)).unwrap();
    assert!(
        (pt.x - 450.0).abs() < 1e-6 && (pt.y - 75.0).abs() < 1e-6,
        "{pt:?}"
    );
    // A camera that sent nothing new for too long lifts the brush.
    let shared = inputs.vision.as_ref().unwrap();
    let long_ago = Instant::now().checked_sub(Duration::from_secs(2));
    shared.seen.lock().unwrap().changed = long_ago;
    assert!(pen_position(&inputs, PaintInput::Hand, (600, 300)).is_none());
    // The hand cursor on the wall goes the same way, and stays on the wall.
    let mut scan = crate::scan::leaning_scan("left");
    scan.stats.camera = "wall".into();
    let tip = Vec2::new(50.0, 25.0);
    seen.camera = "desk".into();
    let n = map_hand_to_projector(&scan, &seen, tip, true).unwrap();
    // Nobody said that camera is for drawing: it knows nothing of the wall.
    assert!(map_hand_to_projector(&scan, &seen, tip, false).is_none());
    assert!(
        (n.x - 0.75).abs() < 1e-9 && (n.y - 0.25).abs() < 1e-9,
        "{n:?}"
    );
    let off = Vec2::new(-20.0, 400.0);
    let n = map_hand_to_projector(&scan, &seen, off, true).unwrap();
    assert!(
        (n.x - 1.0).abs() < 1e-9 && (n.y - 1.0).abs() < 1e-9,
        "{n:?}"
    );
    // The wall's own camera sees the wall, not the person: it goes through the scan.
    let through = scan
        .corr
        .sample(tip)
        .map(|p| p.x / f64::from(scan.corr.proj_w));
    seen.camera = "wall".into();
    seen.size = (160, 90);
    let wall = map_hand_to_projector(&scan, &seen, tip, true).map(|n| n.x);
    assert_eq!(wall.is_some(), through.is_some());
    if let (Some(a), Some(b)) = (wall, through) {
        assert!((a - b).abs() < 1e-9);
    }
    assert!(mirrored(tip, (0, 100)).is_none());
}

fn rgba_at(frame: &Frame, x: usize, y: usize) -> [u8; 4] {
    let i = (y * frame.width as usize + x) * 4;
    [
        frame.rgba[i],
        frame.rgba[i + 1],
        frame.rgba[i + 2],
        frame.rgba[i + 3],
    ]
}

fn paint_kind(color: [f32; 4], size: f32) -> SourceKind {
    SourceKind::Paint {
        projector: "left".into(),
        input: PaintInput::Light,
        brush: Brush::Ink,
        color,
        size,
        fade_seconds: 0.0,
    }
}

#[test]
fn a_change_of_colour_or_width_leaves_what_is_already_painted_alone() {
    // A simulated light draws a line across a 640 by 360 picture, a quarter or three
    // quarters of the way down, then lifts.
    let draw = |kind: &SourceKind, state: &mut State, v: f32| {
        for i in 0..=20u8 {
            let at = Inputs {
                sim_pointer: Some(([0.2 + 0.02 * f32::from(i), v], true)),
                ..Inputs::default()
            };
            render(kind, &at, state, 1.0 / 30.0, f64::from(i) / 30.0, 0);
        }
        render(kind, &Inputs::default(), state, 1.0 / 30.0, 1.0, 0)
    };
    let mut state = State::default();
    // Thin and red first (12 projector pixels are 4 here)...
    let red = paint_kind([1.0, 0.0, 0.0, 1.0], 12.0);
    let first = draw(&red, &mut state, 0.25);
    assert_eq!(rgba_at(&first, 256, 90), [255, 0, 0, 255]);
    // ...then the source is set to thick and blue, and a second line goes under it.
    let blue = paint_kind([0.0, 0.0, 1.0, 1.0], 36.0);
    let both = draw(&blue, &mut state, 0.75);
    assert_eq!(rgba_at(&both, 256, 270), [0, 0, 255, 255]);
    assert_eq!(rgba_at(&both, 256, 274), [0, 0, 255, 255]);
    // The first line is still red, and still thin.
    assert_eq!(rgba_at(&both, 256, 90), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&both, 256, 94)[3], 0);
}

#[test]
fn paint_and_snow_keep_running_when_something_else_in_the_show_changes() {
    use lumap_core::project::Source;
    let mut editor = show_with(&[("snow", RoomEffect::Snow)]);
    assert!(editor.edit(|p| {
        p.sources.push(Source {
            id: "paint".into(),
            kind: paint_kind([1.0; 4], 12.0),
        });
    }));
    let mut runtime = Runtime::default();
    runtime.sync(&mut editor, None);
    let running = |runtime: &Runtime, id: &str| Arc::downgrade(&runtime.attached[id].1);
    let (snow, paint) = (running(&runtime, "snow"), running(&runtime, "paint"));
    // Something else joins the show, and every source is gone through again.
    let epoch = editor.sources_epoch;
    assert!(editor.edit(|p| {
        p.sources.push(Source {
            id: "glow".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
    }));
    assert!(editor.sources_epoch > epoch);
    runtime.sync(&mut editor, None);
    for (id, was) in [("snow", &snow), ("paint", &paint)] {
        let same = was
            .upgrade()
            .is_some_and(|w| Arc::ptr_eq(&w, &runtime.attached[id].1));
        assert!(same, "{id} was started again");
        // Held by the runtime and by the thread that is still drawing.
        assert_eq!(Arc::strong_count(&runtime.attached[id].1), 2, "{id}");
    }
    // An edit that changes the snow itself opens it again; the paint is still left alone.
    assert!(editor.edit(|p| {
        for s in &mut p.sources {
            if s.id == "snow" {
                s.kind = room_kind(RoomEffect::Bounce);
            }
        }
    }));
    runtime.sync(&mut editor, None);
    assert!(snow.upgrade().is_none(), "the old snow went on running");
    assert!(runtime.attached.contains_key("snow"));
    assert!(paint
        .upgrade()
        .is_some_and(|w| Arc::ptr_eq(&w, &runtime.attached["paint"].1)));
}

fn room_kind(effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: "left".into(),
        effect,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    }
}

#[test]
fn a_room_effect_draws_with_nothing_plugged_in_unless_the_library_says_what_it_needs() {
    let inputs = Inputs::default();
    for effect in RoomEffect::ALL {
        let mut state = State::default();
        // Two seconds: letters and snow come in one by one from the top.
        let drew = (0..60).any(|i| {
            let t = f64::from(i) / 30.0;
            let frame = render(&room_kind(effect), &inputs, &mut state, 1.0 / 30.0, t, 0);
            frame.rgba.chunks_exact(4).any(|p| p[3] > 0)
        });
        let needs = lumap_core::library::Item::RoomEffect(effect).needs();
        assert_eq!(drew, needs.is_empty(), "{effect:?} needs {needs:?}");
    }
}

#[test]
fn snow_and_marbles_watch_for_shadows_like_the_shadow_effects_do() {
    let inputs = Inputs {
        sim_pointer: Some(([0.5, 0.5], false)),
        ..Inputs::default()
    };
    for effect in RoomEffect::ALL {
        let mask = shadow_mask(&inputs, &room_kind(effect), (120, 80));
        // Every effect that needs the camera; the ones it only adds to wait to be asked.
        assert_eq!(mask.get(60, 40) > 0, effect.needs_camera(), "{effect:?}");
    }
    assert!(!RoomEffect::Trace.needs_camera() && RoomEffect::Snow.needs_camera());
}

#[test]
fn physics_effects_run_on_the_scan_s_solids_and_feel_a_shadow() {
    let mut scan = crate::scan::leaning_scan("left");
    let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
    for x in 30..290 {
        edges.set(x, 120, 255);
    }
    scan.edges = edges;
    // Nothing named and no steps: the long line stands in for the room.
    scan.features.clear();
    scan.steps = lumap_vision::depth::Steps {
        spacing: 6,
        size: (0, 0),
        jump: Vec::new(),
    };
    let inputs = Inputs {
        scan: Some(Arc::new(scan)),
        sim_pointer: Some(([0.5, 0.3], false)),
        ..Inputs::default()
    };
    for effect in [RoomEffect::Bounce, RoomEffect::MarbleRun] {
        let mut state = State::default();
        let mut frame = render(&room_kind(effect), &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        for i in 1..30 {
            let t = f64::from(i) / 30.0;
            frame = render(&room_kind(effect), &inputs, &mut state, 1.0 / 30.0, t, 0);
        }
        // A third of the 320 by 180 projector.
        assert_eq!((frame.width, frame.height), (106, 60), "{effect:?}");
        let solid = state.solids.as_ref().unwrap();
        assert!(solid.get(50, 40) > 0, "{effect:?}: the scan's long line");
        assert!(state.play.is_some(), "{effect:?}");
        assert!(frame.rgba.chunks_exact(4).any(|p| p[3] > 0), "{effect:?}");
    }
}

#[test]
fn trace_runs_as_fast_as_asked_and_a_change_of_speed_never_jumps() {
    let mut scan = crate::scan::leaning_scan("left");
    let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
    for x in 30..290 {
        edges.set(x, 90, 255);
    }
    scan.edges = edges;
    let inputs = Inputs {
        scan: Some(Arc::new(scan)),
        ..Inputs::default()
    };
    let trace = |speed: f32| SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Trace,
        color: [1.0; 4],
        speed,
        text: String::new(),
        tuning: RoomTuning::default(),
    };
    // Twenty frames of a twentieth of a second: one second of the room's time.
    let run = |speed: f32| {
        let mut state = State::default();
        for i in 0..20 {
            render(&trace(speed), &inputs, &mut state, 0.05, f64::from(i), 0);
        }
        state
    };
    let (one, three) = (run(1.0), run(3.0));
    assert!((one.light.clock - 1.0).abs() < 1e-9, "{}", one.light.clock);
    assert!(
        (three.light.clock - 3.0).abs() < 1e-9,
        "three times the pace, not nine: {}",
        three.light.clock
    );
    // The scan's one line, a third of the size.
    let line = one.light.trace.as_ref().unwrap();
    assert_eq!(line.chains(), 1);
    let length = line.length(0).unwrap();
    assert!((length - 86.0).abs() < 1.0, "{length}");
    // Turning the speed up changes the pace from here on, never where the light is.
    let mut state = run(1.0);
    let frame = render(&trace(4.0), &inputs, &mut state, 0.05, 99.0, 0);
    assert!(
        (state.light.clock - 1.2).abs() < 1e-9,
        "{}",
        state.light.clock
    );
    assert_eq!((frame.width, frame.height), (106, 60));
    // The light is on the line; away from it, only at most the faint edge of its bloom.
    let lit = |x: usize, y: usize| frame.rgba[(y * 106 + x) * 4 + 3];
    assert!((20..90).any(|x| lit(x, 30) > 60));
    assert!(state
        .light
        .trace
        .as_ref()
        .unwrap()
        .heads()
        .all(|(p, _)| (p[1] - 30.0).abs() < 2.0));
    assert!((0..106).all(|x| lit(x, 5) < 20));
    assert!((30..75).all(|x| lit(x, 55) < 20));
    // A speed that is not a number stops the clock instead of poisoning it.
    render(&trace(f32::NAN), &inputs, &mut state, 0.05, 100.0, 0);
    assert!((state.light.clock - 1.2).abs() < 1e-9);
    // No scan: falls back to its own circuit tracks so a bare wall still traces lines.
    let mut bare = State::default();
    let fallback_frame = render(&trace(1.0), &Inputs::default(), &mut bare, 0.05, 0.0, 0);
    let fallback = bare.light.trace.as_ref().unwrap();
    assert!(fallback.on_its_own());
    assert!(fallback.chains() > 0);
    assert_eq!((fallback_frame.width, fallback_frame.height), (640, 360));
}

#[test]
fn letters_land_on_the_room_s_ledges_and_on_a_shadow() {
    let rain = SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Letters,
        color: [1.0; 4],
        speed: 1.0,
        text: "RAIN".into(),
        tuning: RoomTuning::default(),
    };
    let seconds = |inputs: &Inputs, seconds: u32| {
        let mut state = State::default();
        let mut frame = render(&rain, inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        for i in 1..seconds * 30 {
            frame = render(
                &rain,
                inputs,
                &mut state,
                1.0 / 30.0,
                f64::from(i) / 30.0,
                0,
            );
        }
        (state, frame)
    };
    // A scan with one long ledge across the room, a third of the way up from the floor.
    let mut scan = crate::scan::leaning_scan("left");
    let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
    for x in 0..320 {
        edges.set(x, 120, 255);
    }
    scan.edges = edges;
    scan.features.clear();
    scan.steps = lumap_vision::depth::Steps {
        spacing: 6,
        size: (0, 0),
        jump: Vec::new(),
    };
    let inputs = Inputs {
        scan: Some(Arc::new(scan)),
        ..Inputs::default()
    };
    let (_state, frame) = seconds(&inputs, 3);
    assert!(frame.rgba.chunks_exact(4).any(|p| p[3] > 0));
}

/// The demo show with a room effect source for each `(id, effect)`, on its left projector.
fn show_with(effects: &[(&str, RoomEffect)]) -> crate::Editor {
    let mut editor = crate::Editor::new(lumap_core::project::demo_project(), None);
    assert!(editor.edit(|p| {
        for (id, effect) in effects {
            p.sources.push(lumap_core::project::Source {
                id: (*id).into(),
                kind: room_kind(*effect),
            });
        }
    }));
    editor
}

/// What the running source `id` was last handed.
fn handed(runtime: &Runtime, id: &str) -> Inputs {
    runtime.attached[id].1.lock().unwrap().clone()
}

#[test]
fn kept_shadows_are_expected_by_the_camera_and_a_torch_may_write_on_their_wall() {
    let mut editor = show_with(&[("keep", RoomEffect::KeepShadow), ("snow", RoomEffect::Snow)]);
    let mut runtime = Runtime::default();
    runtime.sync(&mut editor, None);
    // It reads the shadows, and nothing it draws is left out of what the camera should see.
    assert_eq!(runtime.shadow_projectors(), vec!["left".to_string()]);
    assert_eq!(
        runtime.shadow_watchers("left"),
        vec![("snow".to_string(), false)]
    );
    assert_eq!(runtime.needs_camera(), (true, false, true));
    assert_eq!(runtime.spot_projectors(), vec!["left".to_string()]);
}

#[test]
fn the_runtime_names_the_shadow_watchers_and_hands_the_backlit_ones_a_backdrop() {
    let mut editor = show_with(&[
        ("fill", RoomEffect::ShadowFill),
        ("snow", RoomEffect::Snow),
        ("trace", RoomEffect::Trace),
    ]);
    let mut runtime = Runtime::default();
    runtime.sync(&mut editor, None);
    assert_eq!(
        runtime.shadow_watchers("left"),
        vec![("fill".to_string(), true), ("snow".to_string(), false)]
    );
    assert!(runtime.shadow_watchers("right").is_empty());
    assert_eq!(runtime.needs_camera(), (false, false, true));
    assert_eq!(runtime.shadow_projectors(), vec!["left".to_string()]);
    assert!(handed(&runtime, "fill").backdrop.is_none());
    // The app says what is behind the effects: the backlit one is told, snow is not.
    let backdrop = Arc::new(Gray::new(16, 9));
    runtime.set_backdrop("left", Arc::clone(&backdrop), Instant::now());
    runtime.sync(&mut editor, None);
    assert!(handed(&runtime, "fill")
        .backdrop
        .is_some_and(|b| Arc::ptr_eq(&b, &backdrop)));
    assert!(handed(&runtime, "snow").backdrop.is_none());
    assert!(handed(&runtime, "trace").backdrop.is_none());
    // A backdrop given long ago is forgotten: the camera has stopped watching.
    let Some(long_ago) = Instant::now().checked_sub(BACKDROP_KEEPS * 3) else {
        return;
    };
    runtime.set_backdrop("left", backdrop, long_ago);
    runtime.sync(&mut editor, None);
    assert!(handed(&runtime, "fill").backdrop.is_none());
}

#[test]
#[allow(clippy::float_cmp)]
fn every_room_source_is_handed_the_room_s_live_signals() {
    let mut editor = show_with(&[("snow", RoomEffect::Snow)]);
    editor.project.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([0.25, 0.75]),
        stage_pos: [0.1, 0.4],
        surface_id: None,
        confidence: 0.9,
        by_hand: false,
    });
    editor.game.active_lightbar = [255, 0, 51];
    let mut runtime = Runtime::default();
    runtime.set_sim_pointer(Some(("left".into(), [0.5, 0.5], true)));
    runtime.sync(&mut editor, None);
    let signals = handed(&runtime, "snow").signals;
    assert_eq!(signals.lamps.len(), 1);
    assert_eq!(signals.lamps[0].pos, [0.25, 0.75]);
    assert_eq!(signals.lamps[0].rgb, [1.0, 0.0, 0.2]);
    assert_eq!(signals.room_rgb, [1.0, 0.0, 0.2]);
    assert_eq!(signals.sim_pointer, Some(([0.5, 0.5], true)));
    // No controller connected and no beat heard yet: no pulses.
    assert_eq!(signals.trigger_pulse, 0.0);
    assert_eq!(signals.beat_pulse, 0.0);
    assert_eq!(signals.bpm, None);
    // Located on the other projector, it is not on this one's picture.
    if let Some(l) = editor.project.game.controller_location.as_mut() {
        l.projector = Some("right".into());
    }
    runtime.set_sim_pointer(None);
    runtime.sync(&mut editor, None);
    let signals = handed(&runtime, "snow").signals;
    assert!(signals.lamps.is_empty());
    assert_eq!(signals.sim_pointer, None);
    // Several lamps: each in its own place and colour, on the projector it stands in.
    let place = editor.project.game.controller_location.take();
    for (id, on, rgb) in [
        ("mac:a", "left", None),
        ("mac:b", "right", None),
        ("mac:c", "left", Some([0, 255, 0])),
    ] {
        let role = lumap_core::haptics::ControllerRole::RoomLamp;
        editor.project.game.set_pad_role(id, role, None);
        let lamp = editor.project.game.lamp_mut(id);
        lamp.rgb = rgb;
        lamp.location.clone_from(&place);
        if let Some(l) = lamp.location.as_mut() {
            l.projector = Some(on.into());
        }
    }
    runtime.sync(&mut editor, None);
    let lamps = handed(&runtime, "snow").signals.lamps;
    let seen: Vec<(u8, [f32; 3])> = lamps.iter().map(|l| (l.number, l.rgb)).collect();
    assert_eq!(seen, [(0, [1.0, 0.0, 0.2]), (2, [0.0, 1.0, 0.0])]);
}

/// The fireflies come to a lamp nobody placed, where its controller points while its trigger is
/// held, and to its place once it has one.
#[test]
fn an_effect_that_plays_round_lamps_follows_one_with_no_place_where_it_points() {
    use lumap_sources::live_input::gamepad::{ControllerDevice, ControllerKey, GamepadState};
    let mut editor = show_with(&[("flies", RoomEffect::Fireflies)]);
    let mut pad = ControllerDevice {
        key: ControllerKey::Mac([1, 0, 0, 0, 0, 1]),
        slot: 0,
        rumble_slot: None,
        light: None,
        state: GamepadState {
            connected: true,
            motion: true,
            accel: [0.0, 1.0, 0.0],
            ..GamepadState::default()
        },
    };
    let role = lumap_core::haptics::ControllerRole::RoomLamp;
    editor.project.game.set_pad_role(&pad.id(), role, None);
    let mut runtime = Runtime::default();
    let start = Instant::now();
    let mut lamps = |editor: &mut crate::Editor, pad: ControllerDevice, from: u64| {
        for ms in (from..from + 250).step_by(10) {
            editor.set_pads_at(&[pad], start + Duration::from_millis(ms));
        }
        runtime.sync(editor, None);
        handed(&runtime, "flies").signals.lamps
    };
    assert!(lamps(&mut editor, pad, 0).is_empty(), "it has no place");
    pad.state.rt = 255;
    pad.state.gyro = [0.0, -24.0, 0.0];
    let following = lamps(&mut editor, pad, 250);
    assert_eq!(following.len(), 1);
    assert!((following[0].pos[0] - 0.7).abs() < 0.03);
    // A place wins, however hard the trigger is pulled.
    let mut place = editor.place_on("left", Vec2::new(0.2, 0.5));
    place.by_hand = false;
    assert!(editor.place_lamp(&pad.id(), place));
    let placed = lamps(&mut editor, pad, 500);
    assert!((placed[0].pos[0] - 0.2).abs() < 1e-6);
}

#[test]
fn a_light_painted_canvas_is_handed_to_the_spot_tracker_through_the_scan() {
    use lumap_core::project::Source;
    let mut editor = crate::Editor::new(lumap_core::project::demo_project(), None);
    assert!(editor.edit(|p| {
        p.sources.push(Source {
            id: "paint".into(),
            kind: paint_kind([1.0; 4], 12.0),
        });
        p.sources.push(Source {
            id: "hand".into(),
            kind: SourceKind::Paint {
                projector: "left".into(),
                input: PaintInput::Hand,
                brush: Brush::Ink,
                color: [1.0; 4],
                size: 12.0,
                fade_seconds: 0.0,
            },
        });
    }));
    // Made first: the paint rests when nobody looks at it for a moment.
    let scan = crate::scan::leaning_scan("left");
    let mut runtime = Runtime::default();
    runtime.sync(&mut editor, None);
    // No scan yet: nothing to say where the canvas lands in the camera.
    assert!(runtime.paint_floors("left").is_empty());
    editor.scans.put(scan);
    runtime.sync(&mut editor, None);
    let floors = runtime.paint_floors("left");
    // The light paint only: a hand is never taken for a torch.
    assert_eq!(floors.len(), 1);
    let (id, floor) = &floors[0];
    assert_eq!(id, "paint");
    let scan = editor.scans.get("left").unwrap();
    assert_eq!(floor.canvas, source_size(Some(&scan)));
    assert_eq!(floor.canvas, (106, 60));
    let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
    assert_eq!(floor.canvas_px.len(), (cw * ch) as usize);
    // A camera pixel off the wall sees no canvas; one in the middle sees the canvas pixel
    // the scan says it does.
    assert_eq!(floor.canvas_px[0], OFF_CANVAS);
    let p = scan.corr.get(80, 45).unwrap();
    let (u, v) = (
        (p.x * 106.0 / 320.0).floor() as u32,
        (p.y * 60.0 / 180.0).floor() as u32,
    );
    assert_eq!(floor.canvas_px[(45 * cw + 80) as usize], v * 106 + u);
    // Worked out once per scan.
    let again = runtime.paint_floors("left");
    assert!(Arc::ptr_eq(&again[0].1.canvas_px, &floor.canvas_px));
    assert!(runtime.paint_floors("right").is_empty());
    // The canvas the tracker reads is the one the paint draws into, at the scan's size.
    let deadline = Instant::now() + Duration::from_secs(5);
    let size = || {
        floor
            .frame
            .lock()
            .unwrap()
            .as_ref()
            .map(|f| (f.width, f.height))
    };
    while size() != Some((106, 60)) {
        assert!(
            Instant::now() < deadline,
            "the paint never drew: {:?}",
            size()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn calm_propagates_through_runtime_and_slows_room_effects() {
    let mut editor = show_with(&[("fx", RoomEffect::Fireflies)]);
    let mut runtime = Runtime::default();
    runtime.sync(&mut editor, None);
    assert!(!handed(&runtime, "fx").calm, "off by default");

    runtime.set_calm(true);
    runtime.sync(&mut editor, None);
    assert!(handed(&runtime, "fx").calm, "reaches live source on sync");

    let mean_diff = |a: &Frame, b: &Frame| -> f64 {
        let sum: u64 = a
            .rgba
            .iter()
            .zip(&b.rgba)
            .map(|(&x, &y)| u64::from(x.abs_diff(y)))
            .sum();
        sum as f64 / a.rgba.len().max(1) as f64
    };
    let step_pair = |effect: RoomEffect, calm: bool| -> f64 {
        let kind = room_kind(effect);
        let inputs = Inputs {
            calm,
            ..Inputs::default()
        };
        let mut state = State::default();
        let dt = 1.0 / 30.0;
        let warm_dt = if calm { 0.1 / CALM_TIME_SCALE } else { 0.1 };
        let mut t = 0.0;
        // Warm both runs to the same 3.0 s effect clock (past the 2 s fade-in).
        for _ in 0..30 {
            let _ = render(&kind, &inputs, &mut state, warm_dt, t, 0);
            t += 0.1;
        }
        let first = render(&kind, &inputs, &mut state, dt, t, 0);
        for _ in 0..30 {
            t += dt;
            let _ = render(&kind, &inputs, &mut state, dt, t, 0);
        }
        let second = render(&kind, &inputs, &mut state, dt, t, 0);
        mean_diff(&first, &second)
    };
    let mut slowed = 0usize;
    for effect in [
        RoomEffect::Fireflies,
        RoomEffect::Waterfall,
        RoomEffect::LaserSweep,
        RoomEffect::Lanterns,
        RoomEffect::Tide,
    ] {
        let normal = step_pair(effect, false);
        let calm = step_pair(effect, true);
        assert!(
            calm <= normal + 1e-6,
            "{effect:?}: calm diff {calm} exceeded normal {normal}"
        );
        if normal > 0.01 && calm < normal {
            slowed += 1;
        }
    }
    assert!(slowed > 0, "expected calm mode to slow moving room effects");
}
