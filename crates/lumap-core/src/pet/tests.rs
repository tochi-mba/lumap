use super::*;

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

#[test]
fn pet_path_interpolation_params_and_toml_round_trip() {
    let mut cfg = PetConfig {
        pose: PetPose::Walk,
        mood: PetMood::Playful,
        position: 0.25,
        scale: 0.22,
        color: [1.0, 0.8, 0.4, 1.0],
        path: vec![[0.1, 0.8], [0.5, 0.4], [0.9, 0.8]],
        patrol: 0.1,
        gaps: Vec::new(),
        look: None,
        character: None,
    };
    let mid = cfg.point_along_path();
    assert!((mid[0] - 0.3).abs() < 1e-9 && (mid[1] - 0.6).abs() < 1e-9);

    assert_eq!(
        cfg.apply(&["pose"], &ParamValue::Text("greet".into())),
        Some(true)
    );
    assert_eq!(cfg.pose, PetPose::Greet);
    assert_eq!(
        cfg.apply(&["position"], &ParamValue::Number(0.75)),
        Some(true)
    );
    assert_eq!(cfg.param(&["position"]), Some(ParamValue::Number(0.75)));

    let toml = toml::to_string(&cfg).unwrap();
    let back: PetConfig = toml::from_str(&toml).unwrap();
    assert_eq!(back, cfg);
}

#[test]
fn every_param_reads_writes_and_refuses_the_wrong_type() {
    let mut cfg = PetConfig::default();
    assert_eq!(cfg.apply(&["scale"], &ParamValue::Number(9.0)), Some(true));
    assert_eq!(cfg.param(&["scale"]), Some(ParamValue::Number(0.5)));
    assert_eq!(cfg.apply(&["patrol"], &ParamValue::Number(2.0)), Some(true));
    assert_eq!(cfg.param(&["patrol"]), Some(ParamValue::Number(MAX_PATROL)));
    assert_eq!(
        cfg.apply(&["patrol"], &ParamValue::Text("fast".into())),
        Some(false)
    );
    assert_eq!(
        cfg.apply(&["mood"], &ParamValue::Text("sleepy".into())),
        Some(true)
    );
    assert_eq!(
        cfg.param(&["mood"]),
        Some(ParamValue::Text("sleepy".into()))
    );
    assert_eq!(cfg.apply(&["mood"], &ParamValue::Number(1.0)), Some(false));
    assert_eq!(cfg.apply(&["pose"], &ParamValue::Bool(true)), Some(false));
    assert_eq!(
        cfg.apply(&["pose"], &ParamValue::Text("moonwalk".into())),
        Some(false)
    );
    assert_eq!(cfg.param(&["pose"]), Some(ParamValue::Text("idle".into())));
    assert_eq!(cfg.apply(&["nope"], &ParamValue::Number(1.0)), None);
    assert_eq!(cfg.param(&["nope"]), None);
    for p in PetPose::ALL {
        assert_eq!(PetPose::parse(p.label()), Some(p));
    }
    assert_eq!(PetPose::parse("jump"), Some(PetPose::Leap));
    assert_eq!(PetPose::parse("wave"), Some(PetPose::Greet));
    for m in PetMood::ALL {
        assert_eq!(PetMood::parse(m.label()), Some(m));
        assert!(m.pace() > 0.0);
    }
    assert_eq!(PetMood::parse("grumpy"), None);
}

#[test]
fn a_file_without_a_patrol_speed_gets_the_default_one() {
    let cfg: PetConfig = toml::from_str("pose = \"walk\"\nposition = 0.2\n").unwrap();
    assert_eq!(cfg.pose, PetPose::Walk);
    assert_eq!(cfg.patrol, PetConfig::default().patrol);
    assert!(cfg.patrol_speed() > 0.0);
}

#[test]
fn position_runs_along_the_path_by_distance_not_by_waypoint_count() {
    // A long first leg (0.6) and a short second one (0.2): halfway by distance is 0.4
    // along the first leg, not the corner between them.
    let cfg = PetConfig {
        path: vec![[0.1, 0.5], [0.7, 0.5], [0.7, 0.3]],
        ..PetConfig::default()
    };
    assert!((cfg.path_length() - 0.8).abs() < 1e-9);
    assert!(near(cfg.point_at(0.5), [0.5, 0.5]));
    assert!(near(cfg.point_at(0.75), [0.7, 0.5]));
    assert!(near(cfg.point_at(1.0), [0.7, 0.3]));
    assert!(near(cfg.point_at(0.0), [0.1, 0.5]));
    assert!(near(cfg.tangent_at(0.25), [1.0, 0.0]));
    assert!(near(cfg.tangent_at(0.9), [0.0, -1.0]));
    // Equal steps of progress are equal steps on the wall.
    let step = |a: f64, b: f64| seg_len(cfg.point_at(a), cfg.point_at(b));
    assert!((step(0.1, 0.2) - step(0.5, 0.6)).abs() < 1e-9);
}

#[test]
fn a_broken_path_falls_back_and_a_doubled_waypoint_is_stepped_over() {
    let empty = PetConfig::default();
    assert!(near(empty.point_at(0.0), [0.12, 0.78]));
    assert!(near(empty.point_at(1.0), [0.88, 0.78]));
    let nan = PetConfig {
        path: vec![[f64::NAN, 0.2], [0.4, 0.4]],
        position: f64::NAN,
        ..PetConfig::default()
    };
    // One usable waypoint is no path: the default ledge, at its middle.
    assert!(near(nan.point_along_path(), [0.5, 0.78]));
    let doubled = PetConfig {
        path: vec![[0.2, 0.6], [0.2, 0.6], [0.6, 0.6], [1.4, 0.6]],
        ..PetConfig::default()
    };
    // The last waypoint is kept inside the frame (x 1.0), so the path is 0.8 long.
    assert!((doubled.path_length() - 0.8).abs() < 1e-9);
    assert!(near(doubled.point_at(0.5), [0.6, 0.6]));
    let dot = PetConfig {
        path: vec![[0.3, 0.3], [0.3, 0.3]],
        pose: PetPose::Walk,
        ..PetConfig::default()
    };
    assert!(near(dot.point_at(0.7), [0.3, 0.3]));
    assert!(near(dot.tangent_at(0.7), [1.0, 0.0]));
    // Nowhere to walk: it stays put.
    assert!(!dot.placement(3.0).moving);
}

#[test]
fn mote_walks_the_ledges_and_leaps_the_gap_between_them() {
    // Two ledges: 0.1..0.4 low, then a gap up to 0.6..0.9 higher. Each stretch is 0.3 long
    // (the gap from (0.4, 0.8) to (0.6, 0.5) is sqrt(0.13), about 0.36).
    let at = |position: f64| {
        PetConfig {
            position,
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
            gaps: vec![1],
            ..PetConfig::default()
        }
        .placement(0.0)
    };
    let total = 0.3 + 0.13_f64.sqrt() + 0.3;
    // On the first ledge and on the second: walking, feet on the ledge.
    let first = at(0.15 / total);
    assert!(first.leap.is_none() && (first.feet[1] - 0.8).abs() < 1e-9);
    let second = at((total - 0.15) / total);
    assert!(second.leap.is_none() && (second.feet[1] - 0.5).abs() < 1e-9);
    // Take-off and landing are on the ledges.
    assert!(at(0.3 / total).leap.is_none());
    assert!(at((total - 0.3) / total).leap.is_none());
    // Halfway across the gap: in the air, as high as the arc goes.
    let mid = at((0.3 + 0.13_f64.sqrt() * 0.5) / total);
    let h = mid.leap.unwrap();
    assert!((h - 0.5 * 0.13_f64.sqrt()).abs() < 1e-6, "{h}");
    assert!((mid.feet[0] - 0.5).abs() < 1e-6 && (mid.feet[1] - 0.65).abs() < 1e-6);
    // A quarter of the way across it is lower than halfway.
    let early = at((0.3 + 0.13_f64.sqrt() * 0.25) / total).leap.unwrap();
    assert!(early > 0.0 && early < h);
    // Without the join the same path is walked all the way.
    let walked = PetConfig {
        position: 0.5,
        path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
        ..PetConfig::default()
    };
    assert!(walked.placement(0.0).leap.is_none());
    // A patrol carries it over the gap in the air too.
    let patrol = PetConfig {
        pose: PetPose::Walk,
        mood: PetMood::Calm,
        position: 0.0,
        patrol: 0.1,
        path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
        gaps: vec![1],
        ..PetConfig::default()
    };
    let travel = total / patrol.patrol_speed();
    let over = patrol.placement(travel * (0.3 + 0.13_f64.sqrt() * 0.5) / total);
    assert!(over.moving && over.leap.is_some_and(|h| h > 0.1));
}

#[test]
fn waypoint_edits_keep_the_joins_on_the_right_stretches() {
    let mut cfg = PetConfig {
        path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
        gaps: vec![1],
        ..PetConfig::default()
    };
    // A point added on the first ledge pushes the join along with the ledge after it.
    cfg.insert_waypoint(1, [0.25, 0.8]);
    assert_eq!(cfg.gaps, vec![2]);
    assert_eq!(cfg.waypoint_gaps(), vec![2]);
    // Moving one keeps the joins.
    cfg.move_waypoint(3, [0.65, 0.45]);
    assert_eq!(cfg.path[3], [0.65, 0.45]);
    assert_eq!(cfg.gaps, vec![2]);
    // Taking out a point before the gap pulls the join back.
    cfg.remove_waypoint(0);
    assert_eq!(cfg.gaps, vec![1]);
    // Taking out the take-off point removes the leap; one past the end changes nothing.
    cfg.remove_waypoint(1);
    assert!(cfg.gaps.is_empty());
    cfg.remove_waypoint(9);
    assert_eq!(cfg.path.len(), 3);
    // Clearing the path takes its joins with it.
    let mut cleared = PetConfig {
        path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5]],
        gaps: vec![1],
        ..PetConfig::default()
    };
    cleared.clear_path();
    assert!(cleared.path.is_empty() && cleared.gaps.is_empty());
    // An unusable point in front shifts the waypoints, not the leap.
    let odd = PetConfig {
        path: vec![
            [f64::NAN, 0.1],
            [0.1, 0.8],
            [0.4, 0.8],
            [0.6, 0.5],
            [0.9, 0.5],
        ],
        gaps: vec![2],
        ..PetConfig::default()
    };
    assert_eq!(odd.waypoint_gaps(), vec![1]);
    let mut dragged = odd.clone();
    dragged.move_waypoint(0, [0.12, 0.8]);
    assert_eq!(dragged.path.len(), 4);
    assert_eq!(dragged.gaps, vec![1]);
    // The default ledge has no gaps, whatever stale joins are kept.
    let stale = PetConfig {
        gaps: vec![0],
        ..PetConfig::default()
    };
    assert!(stale.waypoint_gaps().is_empty() && stale.placement(0.0).leap.is_none());
}

#[test]
fn walk_patrols_the_path_end_to_end_and_turns_round() {
    let cfg = PetConfig {
        pose: PetPose::Walk,
        mood: PetMood::Curious,
        position: 0.0,
        patrol: 0.1,
        path: vec![[0.1, 0.7], [0.9, 0.7]],
        ..PetConfig::default()
    };
    // 0.8 long at 0.1 a second: eight seconds a crossing.
    assert!((cfg.patrol_speed() - 0.1).abs() < 1e-12);
    let start = cfg.placement(0.0);
    assert!(start.moving && start.facing > 0.0);
    assert!(near(start.feet, [0.1, 0.7]));
    let mid = cfg.placement(4.0);
    assert!(mid.moving && (mid.progress - 0.5).abs() < 1e-9);
    assert!(near(mid.feet, [0.5, 0.7]));
    // Resting at the far end: still looking ahead, then turned round.
    let rest = cfg.placement(8.0 + PATROL_DWELL * 0.25);
    assert!(!rest.moving && rest.facing > 0.0 && near(rest.feet, [0.9, 0.7]));
    let turned = cfg.placement(8.0 + PATROL_DWELL * 0.75);
    assert!(!turned.moving && turned.facing < 0.0);
    // Walking back.
    let back = cfg.placement(8.0 + PATROL_DWELL + 2.0);
    assert!(back.moving && back.facing < 0.0);
    assert!((back.progress - 0.75).abs() < 1e-9);
    // Resting at the near end, then turned to set out again.
    let home = cfg.placement(16.0 + PATROL_DWELL * 1.25);
    assert!(!home.moving && home.facing < 0.0 && near(home.feet, [0.1, 0.7]));
    let again = cfg.placement(16.0 + PATROL_DWELL * 1.75);
    assert!(!again.moving && again.facing > 0.0);
    // The round repeats, and a clock that is not a number is the start.
    let cycle = 2.0 * (8.0 + PATROL_DWELL);
    assert!((cfg.placement(4.0 + cycle).progress - 0.5).abs() < 1e-9);
    assert_eq!(cfg.placement(f64::NAN), start);
    // It sets out from where `position` puts it.
    let from_half = PetConfig {
        position: 0.5,
        ..cfg.clone()
    };
    assert!((from_half.placement(0.0).progress - 0.5).abs() < 1e-9);
}

#[test]
fn a_pet_that_stays_put_looks_along_the_longer_part_of_its_path() {
    let left = PetConfig {
        position: 0.2,
        ..PetConfig::default()
    };
    let p = left.placement(12.0);
    assert!(!p.moving && p.facing > 0.0 && (p.progress - 0.2).abs() < 1e-12);
    let right = PetConfig {
        position: 0.8,
        ..PetConfig::default()
    };
    assert!(right.placement(12.0).facing < 0.0);
    // No patrol speed: the Walk pose walks on the spot.
    let spot = PetConfig {
        pose: PetPose::Walk,
        patrol: 0.0,
        position: 0.3,
        ..PetConfig::default()
    };
    assert_eq!(spot.patrol_speed(), 0.0);
    assert_eq!(spot.placement(5.0), spot.placement(50.0));
    let unset = PetConfig {
        pose: PetPose::Walk,
        patrol: f64::NAN,
        ..PetConfig::default()
    };
    assert_eq!(unset.patrol_speed(), 0.0);
    // On a path that climbs straight up, it looks the way it is heading.
    let up = PetConfig {
        pose: PetPose::Walk,
        position: 0.0,
        path: vec![[0.5, 0.9], [0.5, 0.1]],
        ..PetConfig::default()
    };
    assert!(up.placement(0.1).facing > 0.0);
}

#[test]
fn a_scanned_ledge_becomes_a_left_to_right_path_in_the_picture() {
    // The surface shows the picture over x 0.2..0.8, y 0.1..0.9 of the projector.
    let to_source = |p: [f64; 2]| Some([(p[0] - 0.2) / 0.6, (p[1] - 0.1) / 0.8]);
    // Given right to left: the path still runs left to right.
    let ledge = [[0.65, 0.5], [0.35, 0.5], [0.35, 0.55], [0.65, 0.55]];
    let path = path_along_ledge(&ledge, to_source).unwrap();
    assert_eq!(path.len(), 2, "a straight ledge needs two waypoints");
    assert!(near(path[0], [0.25, 0.5]) && near(path[1], [0.75, 0.5]));

    // A ledge that runs off the picture is cut to the part inside it.
    let wide = [[0.0, 0.5], [1.0, 0.5], [1.0, 0.55], [0.0, 0.55]];
    let cut = path_along_ledge(&wide, to_source).unwrap();
    assert!(cut[0][0] >= 0.0 && cut[cut.len() - 1][0] <= 1.0);
    assert!(cut[cut.len() - 1][0] - cut[0][0] > 0.8);

    // A bent surface keeps the waypoints the bend needs.
    let bent = |p: [f64; 2]| Some([p[0], 0.3 + (p[0] - 0.5).powi(2)]);
    let curve = path_along_ledge(&wide, bent).unwrap();
    assert!(curve.len() > 2);

    // An outline that is not a quad is walked along the top of its bounding box.
    let blob = [[0.3, 0.6], [0.5, 0.4], [0.7, 0.6]];
    let top = path_along_ledge(&blob, to_source).unwrap();
    assert!(near(top[0], [(0.3 - 0.2) / 0.6, 0.375]));
    assert!(near(top[1], [(0.7 - 0.2) / 0.6, 0.375]));

    // Not under the surface, too short, or no outline at all: nothing to walk.
    assert_eq!(path_along_ledge(&ledge, |_| None), None);
    let off = [[0.0, 0.5], [0.15, 0.5], [0.15, 0.55], [0.0, 0.55]];
    assert_eq!(path_along_ledge(&off, to_source), None);
    let stub = [[0.4, 0.5], [0.41, 0.5], [0.41, 0.55], [0.4, 0.55]];
    assert_eq!(path_along_ledge(&stub, to_source), None);
    assert_eq!(path_along_ledge(&[[0.5, 0.5]], to_source), None);
    assert_eq!(path_along_ledge(&[], to_source), None);
}
