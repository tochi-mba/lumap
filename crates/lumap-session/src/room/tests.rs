#![allow(clippy::unwrap_used)]

use super::*;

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
    let mut mask = Gray::new(60, 60);
    for y in 10..50 {
        for x in 15..45 {
            mask.set(x, y, 255);
        }
    }
    let mut out = Rgba::new(60, 60);
    fill_shadow(&mut out, &mask, [1.0, 0.5, 0.0, 1.0], 0.3);
    assert_eq!(out.get(0, 0)[3], 0);
    assert_eq!(out.get(30, 30)[3], 255);
    monsters(&mut out, &mask, [1.0, 1.0, 1.0, 1.0], 0.3);
    assert!(out.data.chunks_exact(4).any(|p| p == [255, 255, 255, 255]));
    assert_eq!(out.get(0, 0)[3], 0);
}

#[test]
fn a_room_source_renders_without_a_scan_and_stops_on_drop() {
    let kind = SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Snow,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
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
fn hand_paint_with_own_draw_device_maps_through_drawing_camera_directly() {
    let mut seen = crate::vision::Seen {
        size: (200, 100),
        ..Default::default()
    };
    seen.gestures.push(lumap_vision::gestures::GestureReading {
        gesture: lumap_core::cammap::Gesture::Pinch,
        value: 1.0,
    });
    let mut lm = [Vec2::new(0.0, 0.0); 21];
    lm[4] = Vec2::new(100.0, 50.0);
    lm[8] = Vec2::new(100.0, 50.0);
    seen.hands.push(lumap_vision::gestures::HandPose {
        landmarks: lm,
        handedness: 1.0,
        score: 0.99,
    });
    let shared = Arc::new(VisionShared::default());
    *shared.seen.lock().unwrap() = seen;
    let inputs = Inputs {
        scan: None,
        vision: Some(shared),
        own_camera: true,
        sim_pointer: None,
    };
    let pt = pen_position(&inputs, PaintInput::Hand, (600, 300)).unwrap();
    assert!(
        (pt.x - 300.0).abs() < 2.0 && (pt.y - 150.0).abs() < 2.0,
        "{pt:?}"
    );
}

fn room_kind(effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: "left".into(),
        effect,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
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
        assert_eq!(
            mask.get(60, 40) > 0,
            effect != RoomEffect::Trace,
            "{effect:?}"
        );
    }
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
    for effect in [RoomEffect::Snow, RoomEffect::Bounce, RoomEffect::MarbleRun] {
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
        let (_, world) = state.world.as_ref().unwrap();
        assert!(!world.is_empty(), "{effect:?}");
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
    assert!((one.clock - 1.0).abs() < 1e-9, "{}", one.clock);
    assert!(
        (three.clock - 3.0).abs() < 1e-9,
        "three times the pace, not nine: {}",
        three.clock
    );
    // The scan's one line, a third of the size.
    let line = one.trace.as_ref().unwrap();
    assert_eq!(line.chains(), 1);
    let length = line.length(0).unwrap();
    assert!((length - 86.0).abs() < 1.0, "{length}");
    // Turning the speed up changes the pace from here on, never where the light is.
    let mut state = run(1.0);
    let frame = render(&trace(4.0), &inputs, &mut state, 0.05, 99.0, 0);
    assert!((state.clock - 1.2).abs() < 1e-9, "{}", state.clock);
    assert_eq!((frame.width, frame.height), (106, 60));
    let lit = |x: usize| frame.rgba[(30 * 106 + x) * 4 + 3];
    assert!(lit(50) > 0 && lit(102) == 0, "{} {}", lit(50), lit(102));
    // A speed that is not a number stops the clock instead of poisoning it.
    render(&trace(f32::NAN), &inputs, &mut state, 0.05, 100.0, 0);
    assert!((state.clock - 1.2).abs() < 1e-9);
    // No scan: nothing to run along, and a clear frame.
    let mut bare = State::default();
    let empty = render(&trace(1.0), &Inputs::default(), &mut bare, 0.05, 0.0, 0);
    assert_eq!(bare.trace.as_ref().unwrap().chains(), 0);
    assert!(empty.rgba.iter().all(|&v| v == 0));
}

#[test]
fn letters_land_on_the_room_s_ledges_and_on_a_shadow() {
    let rain = SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Letters,
        color: [1.0; 4],
        speed: 1.0,
        text: "RAIN".into(),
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
    let (state, frame) = seconds(&inputs, 3);
    // The frame is 106 by 60 and the ledge its row 40: letters 5 by 7 stand on it at row 33.
    let letters = state.letters.as_ref().unwrap();
    assert_eq!(letters.letter_size(), (5, 7));
    let resting: Vec<_> = letters.letters().filter(|l| l.resting).collect();
    assert!(resting.len() >= 3, "{resting:?}");
    assert!(
        resting.iter().all(|l| (l.y - 33.0).abs() < 1e-9),
        "{resting:?}"
    );
    assert!(frame.rgba.chunks_exact(4).any(|p| p[3] > 0));
    // No scan, and a shadow in the middle of a 640 by 360 frame: the letters over it stand on
    // its top, the rest fall past.
    let inputs = Inputs {
        sim_pointer: Some(([0.5, 0.5], false)),
        ..Inputs::default()
    };
    let (state, _) = seconds(&inputs, 10);
    let letters = state.letters.as_ref().unwrap();
    assert_eq!(letters.letter_size(), (15, 21));
    let resting: Vec<_> = letters.letters().filter(|l| l.resting).collect();
    assert!(resting.len() >= 3, "{resting:?}");
    for l in &resting {
        assert!((120.0..=160.0).contains(&l.y), "{l:?}");
        assert!((270.0..=350.0).contains(&l.x), "{l:?}");
    }
    assert!(letters.letters().any(|l| !l.resting && l.y > 200.0));
}
