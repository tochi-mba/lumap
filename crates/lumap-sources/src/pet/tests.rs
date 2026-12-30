use super::*;

/// Rows and columns of the pixels more than `over` opaque: `(top, bottom, left, right)`.
fn extent(f: &Frame, over: u8) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (i, px) in f.rgba.chunks_exact(4).enumerate() {
        if px[3] > over {
            let (x, y) = (i as u32 % f.width, i as u32 / f.width);
            found = Some(found.map_or((y, y, x, x), |(t, b, l, r)| {
                (t.min(y), b.max(y), l.min(x), r.max(x))
            }));
        }
    }
    found
}

#[test]
fn pet_draws_luminous_silhouette_and_moves_with_position() {
    let left_cfg = PetConfig {
        position: 0.15,
        pose: PetPose::Idle,
        ..Default::default()
    };
    let right_cfg = PetConfig {
        position: 0.85,
        pose: PetPose::Greet,
        ..Default::default()
    };
    let mut src = PetSource::new(left_cfg);
    let f_left = src.frame(0.5).unwrap();
    assert_eq!((f_left.width, f_left.height), (PET_W, PET_H));
    assert!(f_left.width >= 720 && f_left.height >= 405);
    assert!(f_left.is_consistent());
    let left_mass = f_left
        .rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, px)| (*i as u32 % f_left.width) < f_left.width / 2 && px[3] > 200)
        .count();
    assert!(left_mass > 400, "{left_mass}");

    src.configure(&SourceKind::Pet(right_cfg));
    let f_right = src.frame(1.0).unwrap();
    let right_mass = f_right
        .rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, px)| (*i as u32 % f_right.width) > f_right.width / 2 && px[3] > 200)
        .count();
    assert!(right_mass > 400, "{right_mass}");
    assert_ne!(f_left.rgba, f_right.rgba);
    // A picture this size is mostly clear: only Mote is lit.
    let lit = f_right.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert!(lit < (PET_W * PET_H / 4) as usize, "{lit}");
}

#[test]
fn the_same_24th_of_a_second_hands_back_the_same_picture() {
    let mut src = PetSource::new(PetConfig {
        pose: PetPose::Walk,
        ..Default::default()
    });
    // 60 pictures a second are asked for: three clocks inside the first 24th.
    let a = src.frame(0.001).unwrap();
    let b = src.frame(0.017).unwrap();
    let c = src.frame(0.034).unwrap();
    assert!(Arc::ptr_eq(&a, &b) && Arc::ptr_eq(&b, &c), "cache missed");
    // The next 24th is a new picture, and Mote has moved in it.
    let d = src.frame(0.05).unwrap();
    assert!(!Arc::ptr_eq(&a, &d));
    let later = src.frame(2.0).unwrap();
    assert_ne!(a.rgba, later.rgba);
    // Going back to a slot draws the very same picture again: it depends on the slot only.
    let again = src.frame(0.03).unwrap();
    assert!(!Arc::ptr_eq(&a, &again));
    assert_eq!(a.rgba, again.rgba);
    // A clock that is not a number is the start, not a panic.
    assert_eq!(src.frame(f64::NAN).unwrap().rgba, a.rgba);
    assert!(src.is_live() && src.rests());
}

#[test]
fn a_new_colour_or_path_is_a_new_picture_even_inside_one_slot() {
    let base = PetConfig::default();
    let mut src = PetSource::new(base.clone());
    let a = src.frame(0.01).unwrap();
    // The same settings again change nothing.
    src.configure(&SourceKind::Pet(base.clone()));
    assert!(Arc::ptr_eq(&a, &src.frame(0.02).unwrap()));
    // Another kind of source is not for it.
    src.configure(&SourceKind::Solid {
        color: [0.0, 0.0, 0.0, 1.0],
    });
    assert!(Arc::ptr_eq(&a, &src.frame(0.02).unwrap()));

    src.configure(&SourceKind::Pet(PetConfig {
        color: [0.2, 0.4, 1.0, 1.0],
        ..base.clone()
    }));
    let blue = src.frame(0.02).unwrap();
    assert!(!Arc::ptr_eq(&a, &blue));
    assert_ne!(a.rgba, blue.rgba);

    src.configure(&SourceKind::Pet(PetConfig {
        path: vec![[0.1, 0.3], [0.9, 0.3]],
        ..base.clone()
    }));
    let high = src.frame(0.02).unwrap();
    assert_ne!(a.rgba, high.rgba);
    let (_, low_bottom, ..) = extent(&a, 200).unwrap();
    let (_, high_bottom, ..) = extent(&high, 200).unwrap();
    assert!(high_bottom < low_bottom, "the path moved up, so did Mote");

    let every = [
        PetConfig {
            patrol: 0.2,
            ..base.clone()
        },
        PetConfig {
            scale: 0.3,
            ..base.clone()
        },
        PetConfig {
            position: 0.1,
            ..base.clone()
        },
        PetConfig {
            mood: PetMood::Sleepy,
            ..base.clone()
        },
    ];
    for other in every {
        assert_ne!(fingerprint(&other), fingerprint(&base), "{other:?}");
    }
}

#[test]
fn mote_stands_on_the_path_and_never_in_it() {
    for (path_y, scale) in [(0.78, 0.18), (0.5, 0.4), (0.3, 0.06)] {
        let ledge = f64::from(PET_H) * path_y;
        for pose in PetPose::ALL {
            for mood in PetMood::ALL {
                let cfg = PetConfig {
                    pose,
                    mood,
                    scale,
                    path: vec![[0.2, path_y], [0.8, path_y]],
                    ..Default::default()
                };
                for t in [0.31, 1.07] {
                    let f = render_pet(&cfg, t);
                    let (top, bottom, ..) =
                        extent(&f, 0).unwrap_or_else(|| panic!("{pose:?} {mood:?} is blank"));
                    assert!(
                        f64::from(bottom) < ledge,
                        "{pose:?} {mood:?} at {t}: row {bottom} is in the ledge at {ledge}"
                    );
                    assert!(f64::from(top) < ledge - 4.0, "{pose:?} has no height");
                    if pose != PetPose::Leap {
                        // Its feet (or its belly, asleep) rest right on the path.
                        let (_, solid, ..) = extent(&f, 200).unwrap();
                        assert!(
                            ledge - f64::from(solid) <= 3.0,
                            "{pose:?} {mood:?} at {t} floats {} px over the path",
                            ledge - f64::from(solid)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_walk_bobs_up_and_a_leap_leaves_the_path() {
    let top_of = |pose: PetPose, t: f64| {
        let cfg = PetConfig {
            pose,
            patrol: 0.0,
            ..Default::default()
        };
        extent(&render_pet(&cfg, t), 200).unwrap()
    };
    let (idle_top, ..) = top_of(PetPose::Idle, 0.0);
    // Walking on the spot: over a step the head is never lower than standing, and at
    // some moment it is higher. Up the wall is a smaller row.
    let tops: Vec<u32> = (0..12)
        .map(|i| top_of(PetPose::Walk, f64::from(i) * 0.07).0)
        .collect();
    assert!(
        tops.iter().all(|&t| t <= idle_top + 1),
        "{tops:?} {idle_top}"
    );
    assert!(tops.iter().any(|&t| t < idle_top), "{tops:?} {idle_top}");
    // A leap is clear of the path altogether.
    let ledge = f64::from(PET_H) * 0.78;
    let (_, leap_bottom, ..) = top_of(PetPose::Leap, 0.3);
    assert!(ledge - f64::from(leap_bottom) > 4.0);
}

#[test]
fn across_a_gap_between_ledges_mote_leaps_in_an_arc() {
    // Two ledges, the second higher; halfway across the gap the straight line between them
    // is at (0.5, 0.65), and the arc is half the gap's length (about 0.18 of the frame) up.
    let walked = PetConfig {
        position: 0.5,
        path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
        ..Default::default()
    };
    let total = walked.path_length();
    let mid = (0.3 + 0.13_f64.sqrt() * 0.5) / total;
    let walked = PetConfig {
        position: mid,
        ..walked
    };
    let leapt = PetConfig {
        gaps: vec![1],
        ..walked.clone()
    };
    assert_ne!(fingerprint(&walked), fingerprint(&leapt));
    let height = leapt.placement(0.0).leap.unwrap();
    let (_, walk_bottom, ..) = extent(&render_pet(&walked, 0.5), 200).unwrap();
    let (_, leap_bottom, ..) = extent(&render_pet(&leapt, 0.5), 200).unwrap();
    // Walking, it stands on the line; leaping, it is well up in the air above it.
    let line = f64::from(PET_H) * 0.65;
    assert!(
        line - f64::from(walk_bottom) <= 6.0,
        "{walk_bottom} vs {line}"
    );
    assert!(
        f64::from(walk_bottom) - f64::from(leap_bottom) > 0.5 * height * f64::from(PET_H),
        "{leap_bottom} not above {walk_bottom}"
    );
}

/// Mean column of the brightest eye pixels (white-hot centres).
fn eyes_x(f: &Frame) -> f64 {
    let xs: Vec<f64> = f
        .rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(_, p)| p[3] > 200 && p[0] > 215 && p[1] > 235 && p[2] > 235)
        .map(|(i, _)| f64::from(i as u32 % f.width))
        .collect();
    assert!(xs.len() >= 4, "no glowing eyes found ({})", xs.len());
    xs.iter().sum::<f64>() / xs.len() as f64
}

#[test]
fn mote_looks_the_way_it_walks_and_patrols_by_itself() {
    let cfg = PetConfig {
        pose: PetPose::Walk,
        mood: PetMood::Playful,
        position: 0.0,
        patrol: 0.2,
        scale: 0.3,
        path: vec![[0.2, 0.7], [0.8, 0.7]],
        ..Default::default()
    };
    // 0.6 long at 0.2 x 1.6 a second: 1.875 s a crossing.
    let travel = 0.6 / (0.2 * PetMood::Playful.pace());
    let out = render_pet(&cfg, travel * 0.5);
    let feet_out = cfg.placement(travel * 0.5).feet[0] * f64::from(PET_W);
    assert!((feet_out - 0.5 * f64::from(PET_W)).abs() < 2.0);
    assert!(eyes_x(&out) > feet_out + 4.0, "walking right, eyes ahead");

    let back_at = travel + lumap_core::pet::PATROL_DWELL + travel * 0.5;
    let back = render_pet(&cfg, back_at);
    let feet_back = cfg.placement(back_at).feet[0] * f64::from(PET_W);
    assert!((feet_back - feet_out).abs() < 2.0, "same spot, other way");
    assert!(eyes_x(&back) < feet_back - 4.0, "walking left, eyes ahead");

    // The whole silhouette moved along the path between two moments of the walk.
    let (.., l0, r0) = extent(&render_pet(&cfg, travel * 0.2), 200).unwrap();
    let (.., l1, r1) = extent(&render_pet(&cfg, travel * 0.8), 200).unwrap();
    assert!(l1 > l0 + 100 && r1 > r0 + 100, "{l0}..{r0} then {l1}..{r1}");
}

#[test]
fn eyes_glow_blink_and_tilt_with_mood() {
    // Warm fur gets cyan eyes, cool fur gold ones.
    assert_eq!(eye_colour([1.0, 0.7, 0.3]), [0.35, 0.95, 1.0]);
    assert_eq!(eye_colour([0.2, 0.4, 1.0]), [1.0, 0.82, 0.3]);
    // Wide open between blinks, shut in the middle of one, never more than half open
    // when sleepy.
    assert!((eye_openness(2.0, PetMood::Calm) - 1.0).abs() < 1e-6);
    assert!(eye_openness(0.08, PetMood::Calm) < 0.05);
    assert!(eye_openness(2.0, PetMood::Sleepy) <= 0.45 + 1e-6);
    for m in PetMood::ALL {
        assert!(cadence(m) > 0.0);
        assert!((0.0..=1.0).contains(&eye_openness(1.234, m)));
    }

    let count_glow = |cfg: &PetConfig, t: f64| {
        render_pet(cfg, t)
            .rgba
            .chunks_exact(4)
            .filter(|p| p[3] > 200 && p[2] > 225 && p[1] > 225)
            .count()
    };
    let calm = PetConfig {
        scale: 0.4,
        ..Default::default()
    };
    let open = count_glow(&calm, 2.0);
    assert!(open > 30, "{open} glowing eye pixels");
    // Mid-blink and asleep the eyes are shut: no glow.
    assert!(count_glow(&calm, 0.08) < open / 4);
    let asleep = PetConfig {
        pose: PetPose::Sleep,
        ..calm.clone()
    };
    assert_eq!(count_glow(&asleep, 2.0), 0);

    // A curious Mote tilts its head: the picture differs from a calm one's.
    let curious = PetConfig {
        mood: PetMood::Curious,
        ..calm.clone()
    };
    let calm_rig = pose_rig(&calm, 1.0, 40.0, None);
    let curious_rig = pose_rig(&curious, 1.0, 40.0, None);
    assert!(calm_rig.tilt.0.abs() < 1e-6);
    assert!(curious_rig.tilt.0 > 0.2);
    assert_ne!(render_pet(&calm, 1.0).rgba, render_pet(&curious, 1.0).rgba);
}

#[test]
fn shapes_melt_together_smoothly() {
    // Far apart, the smaller distance wins untouched; close, the crease is rounded inwards.
    assert!((smooth_min(1.0, 9.0, 2.0) - 1.0).abs() < 1e-6);
    assert!(smooth_min(1.0, 1.0, 2.0) < 1.0);
    // Ellipse and capsule distances are negative inside, zero on the edge, positive out.
    assert!(sd_ellipse(0.0, 0.0, 4.0, 2.0) < 0.0);
    assert!(sd_ellipse(4.0, 0.0, 4.0, 2.0).abs() < 1e-4);
    assert!(sd_ellipse(9.0, 0.0, 4.0, 2.0) > 0.0);
    assert!((sd_capsule(0.0, 3.0, [-2.0, 0.0], [2.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
    assert!((sd_capsule(5.0, 0.0, [-2.0, 0.0], [2.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
    // A capsule with no length is a circle.
    assert!((sd_capsule(3.0, 0.0, [0.0, 0.0], [0.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
    // The outline is smooth: plenty of part-covered pixels along the edge.
    let f = render_pet(&PetConfig::default(), 0.4);
    let soft = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[3] > 70 && p[3] < 250)
        .count();
    assert!(soft > 60, "{soft} edge pixels");
}
