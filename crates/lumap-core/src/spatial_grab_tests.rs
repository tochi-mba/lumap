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

#[test]
fn spatial_sound_events_and_gyro_audio_config_round_trip_with_serde_default() {
    // Legacy empty TOML deserialises cleanly to default.
    let legacy: GrabConfig = toml::from_str("").unwrap();
    assert_eq!(legacy, GrabConfig::default());
    assert!(legacy.is_empty());

    let mut cfg = GrabConfig {
        enabled: true,
        sound_pack: GrabSoundPack::Custom,
        sound_volume: 1.4,
        gyro_audio: GyroAudioConfig {
            style: GyroAudioStyle::AirShimmer,
            volume: -0.2,
            sensitivity: 4.5,
            edge_detents: false,
            grab_shimmer: true,
            multi_pad_harmony: false,
            custom_loop_path: Some("  audio/beam.ogg  ".into()),
        },
        ..Default::default()
    };
    for ev in SpatialSoundEvent::ALL {
        let custom = format!("  sfx/{}.wav ", ev.label());
        cfg.set_custom_sound_path(ev, Some(custom.as_str()));
    }
    let clean = cfg.sanitised();
    assert_eq!(clean.sound_volume, 1.0);
    assert_eq!(clean.gyro_audio.volume, 0.0);
    assert_eq!(clean.gyro_audio.sensitivity, 3.0);
    assert_eq!(
        clean.gyro_audio.custom_loop_path.as_deref(),
        Some("audio/beam.ogg")
    );
    for ev in SpatialSoundEvent::ALL {
        assert!(clean.custom_sound_path(ev).is_some(), "{ev:?}");
    }

    let raw = toml::to_string(&clean).unwrap();
    let reparsed: GrabConfig = toml::from_str(&raw).unwrap();
    assert_eq!(reparsed, clean);
}

#[test]
fn a_custom_loop_an_older_lumap_saved_still_opens_and_is_written_back_whole() {
    let old = "[gyro_audio]\nstyle = \"custom_loop\"\ncustom_loop_path = \"audio/beam.ogg\"\n";
    let cfg: GrabConfig = toml::from_str(old).unwrap();
    assert_eq!(cfg.gyro_audio.style, GyroAudioStyle::CustomLoop);
    let written = toml::to_string(&cfg.sanitised()).unwrap();
    assert!(written.ends_with(old), "{written}");
    // It is not offered again, and is called what it plays.
    assert!(!GyroAudioStyle::ALL.contains(&cfg.gyro_audio.style));
    assert_eq!(cfg.gyro_audio.style.label(), "Plain tone");
}
