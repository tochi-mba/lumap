use super::*;

fn cand(id: &str, rect: [f64; 4]) -> SnapCandidate {
    SnapCandidate {
        surface_id: id.into(),
        rect,
        safe_score: 0.9,
    }
}

fn walls() -> [SnapCandidate; 2] {
    [
        cand("wall-left", [0.0, 0.1, 0.48, 0.8]),
        cand("wall-right", [0.52, 0.1, 0.48, 0.8]),
    ]
}

fn targets() -> [GrabTargetEntry; 2] {
    let f = GrabTargetEntry {
        target: GrabTarget::Follower("primary".into()),
        label: "Main".into(),
        surface_id: "wall-left".into(),
        bounds: None,
    };
    let p = GrabTargetEntry {
        target: GrabTarget::AmbientPiece("clock".into()),
        label: "Clock".into(),
        surface_id: "wall-right".into(),
        bounds: None,
    };
    [f, p]
}

fn enabled() -> GrabConfig {
    GrabConfig {
        enabled: true,
        ..Default::default()
    }
}

#[test]
fn disabled_by_default_and_never_grabs_when_off() {
    let (cfg, mut rt) = (GrabConfig::default(), GrabRuntime::new());
    assert!(!cfg.enabled && cfg.is_empty());
    let pad = PadGrabInput {
        next_item: true,
        ..Default::default()
    };
    let f = GrabFrameInput {
        dt_ms: 500,
        hand: Some(([0.2, 0.5], true)),
        gyro: Some(([0.2, 0.5], true)),
        pad,
        ..Default::default()
    };
    assert!(rt.step(&f, &cfg, &walls(), &targets()).is_empty() && rt.phase == GrabPhase::Idle);
}

#[test]
fn hand_pinch_requires_180ms_hold_before_locking() {
    let (cfg, mut rt, w, t) = (enabled(), GrabRuntime::new(), walls(), targets());
    let hand = |rt: &mut GrabRuntime, pt, down, dt_ms| {
        rt.step(
            &GrabFrameInput {
                dt_ms,
                hand: Some((pt, down)),
                ..Default::default()
            },
            &cfg,
            &w,
            &t,
        )
    };
    assert!(hand(&mut rt, [0.22, 0.5], true, 100).is_empty());
    assert!(matches!(
        rt.phase,
        GrabPhase::Acquiring(AcquireProgress {
            elapsed_ms: 100,
            required_ms: 180,
            ..
        })
    ));
    assert!(hand(&mut rt, [0.22, 0.5], true, 80)
        .iter()
        .any(|e| matches!(
            e,
            GrabEvent::Locked {
                mode: GrabInputMode::HandPinch,
                ..
            }
        )));
    assert!(hand(&mut rt, [0.78, 0.5], true, 16)
        .iter()
        .any(|e| matches!(e, GrabEvent::SnapChanged { to: Some(s), .. } if s == "wall-right")));
    assert!(hand(&mut rt, [0.78, 0.5], false, 16)
        .iter()
        .any(|e| matches!(e, GrabEvent::Dropped { to_surface, .. } if to_surface == "wall-right")));
    assert_eq!(rt.phase, GrabPhase::Idle);
}

#[test]
fn magnetic_snap_hysteresis_prevents_boundary_jitter_and_respects_safemap() {
    let touching = [
        cand("wall-a", [0.0, 0.0, 0.5, 1.0]),
        cand("wall-b", [0.5, 0.0, 0.5, 1.0]),
    ];
    assert_eq!(
        solve_magnetic_snap([0.51, 0.5], &touching, Some("wall-a"), 0.12).as_deref(),
        Some("wall-a")
    );
    assert_eq!(
        solve_magnetic_snap([0.62, 0.5], &touching, Some("wall-a"), 0.12).as_deref(),
        Some("wall-b")
    );
    assert_eq!(
        solve_magnetic_snap(
            [0.9, 0.9],
            &[cand("poster", [0.05, 0.05, 0.25, 0.3])],
            None,
            0.12
        ),
        None
    );
}

#[test]
fn controller_buttons_cycle_hop_confirm_and_cancel() {
    let (cfg, mut rt, w, t) = (enabled(), GrabRuntime::new(), walls(), targets());
    let mut step = |pad| {
        rt.step(
            &GrabFrameInput {
                pad,
                ..Default::default()
            },
            &cfg,
            &w,
            &t,
        )
    };
    assert!(step(PadGrabInput {
        next_item: true,
        ..Default::default()
    })
    .iter()
    .any(|e| matches!(
        e,
        GrabEvent::Locked {
            mode: GrabInputMode::ControllerButtons,
            ..
        }
    )));
    assert!(step(PadGrabInput {
        hop_dir: Some([1.0, 0.0]),
        ..Default::default()
    })
    .iter()
    .any(|e| matches!(e, GrabEvent::SnapChanged { to: Some(s), .. } if s == "wall-right")));
    assert!(step(PadGrabInput {
        cancel: true,
        ..Default::default()
    })
    .iter()
    .any(|e| matches!(
        e,
        GrabEvent::Cancelled {
            reason: CancelReason::UserCancelled,
            ..
        }
    )));
    let _ = step(PadGrabInput {
        next_item: true,
        ..Default::default()
    });
    let _ = step(PadGrabInput {
        hop_dir: Some([-1.0, 0.0]),
        ..Default::default()
    });
    assert!(step(PadGrabInput {
        confirm_drop: true,
        ..Default::default()
    })
    .iter()
    .any(|e| matches!(e, GrabEvent::Dropped { to_surface, .. } if to_surface == "wall-left")));
}

#[test]
fn show_or_game_guard_cancels_in_flight_grab_and_pauses() {
    let (cfg, mut rt, w, t) = (enabled(), GrabRuntime::new(), walls(), targets());
    let f1 = GrabFrameInput {
        dt_ms: 16,
        gyro: Some(([0.2, 0.5], true)),
        ..Default::default()
    };
    assert!(rt.step(&f1, &cfg, &w, &t).iter().any(|e| matches!(
        e,
        GrabEvent::Locked {
            mode: GrabInputMode::ControllerGyro,
            ..
        }
    )));
    let f2 = GrabFrameInput {
        dt_ms: 16,
        blocked_by_show_or_game: true,
        gyro: Some(([0.8, 0.5], true)),
        ..Default::default()
    };
    assert!(rt.step(&f2, &cfg, &w, &t).iter().any(|e| matches!(
        e,
        GrabEvent::Cancelled {
            reason: CancelReason::ShowOrGameActive,
            ..
        }
    )));
    assert_eq!(rt.phase, GrabPhase::PausedForShow);
}
