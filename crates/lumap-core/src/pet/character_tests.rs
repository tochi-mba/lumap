use super::character::{
    NightWindow, PetCharacter, PetContext, PetInteraction, PetLife, PetPeer, PetState,
};
use super::{PetConfig, PetPose};
use crate::params::ParamValue;

#[test]
fn all_sixteen_slider_corners_stay_single_state_bounded_and_dark_at_night() {
    for bits in 0..16u8 {
        let ch = PetCharacter {
            energy: f64::from(bits & 1),
            boldness: f64::from((bits >> 1) & 1),
            cheekiness: f64::from((bits >> 2) & 1),
            voice: f64::from((bits >> 3) & 1),
        };
        let mut life = PetLife::new(u64::from(bits) + 1, 0.5);
        let mut cur = life.state();
        let mut streak = 0.0f64;
        for step_i in 0..17_280 {
            let hour = (f64::from(step_i) * 5.0 / 3600.0) % 24.0;
            let ctx = PetContext {
                hour_of_day: hour,
                night: NightWindow::default(),
                music_energy: 0.6,
                lamp_near: Some(0.75),
                has_widget: true,
                ..PetContext::default()
            };
            let out = life.step(&ch, 5.0, &ctx);
            assert!((0.0..=1.0).contains(&out.position));
            assert_eq!(out.state, life.state());
            if ctx.night.is_night(hour) {
                assert_eq!(out.state, PetState::NightSleep);
                assert!(!out.lit, "pet must be dark at night (hour={hour})");
            } else {
                assert!(out.lit);
                if out.state == cur {
                    streak += 5.0;
                } else {
                    cur = out.state;
                    streak = 5.0;
                }
                assert!(
                    streak <= out.state.max_duration() + 10.0,
                    "bits={bits} stuck in {:?} for {streak}s",
                    out.state
                );
            }
        }
    }
}

#[test]
fn lazy_rests_at_least_twice_as_much_as_lively() {
    let resting_share = |energy: f64| {
        let ch = PetCharacter {
            energy,
            ..PetCharacter::default()
        };
        let mut rest = 0u64;
        let mut total = 0u64;
        for seed in 1..=8u64 {
            let mut life = PetLife::new(seed, 0.5);
            for i in 0..2880 {
                let ctx = PetContext {
                    hour_of_day: 9.0 + (f64::from(i) * 5.0 / 3600.0) % 12.0,
                    music_energy: 0.5,
                    lamp_near: Some(0.6),
                    has_widget: true,
                    ..PetContext::default()
                };
                let out = life.step(&ch, 5.0, &ctx);
                if out.state.is_resting() {
                    rest += 1;
                }
                total += 1;
            }
        }
        rest as f64 / total as f64
    };
    let lazy = resting_share(0.0);
    let lively = resting_share(1.0);
    assert!(
        lazy >= lively * 2.0,
        "expected lazy ({lazy:.3}) >= 2x lively ({lively:.3})"
    );
}

#[test]
fn week_long_absence_causes_no_sulk_or_penalty() {
    let ch = PetCharacter {
        energy: 0.8,
        boldness: 0.8,
        cheekiness: 0.1,
        voice: 0.5,
    };
    let mut life = PetLife::new(9, 0.4);
    let ctx = PetContext::default();
    let _ = life.step(&ch, 1.0, &ctx);
    // Seven full days away.
    let after = life.step(&ch, 7.0 * 86_400.0, &ctx);
    assert!(after.lit);
    assert!(!after.guilty);
    assert_ne!(after.state, PetState::NightSleep);
    // Still responds warmly immediately on return.
    life.interact(PetInteraction::Stroke, None, &ctx);
    let stroked = life.step(&ch, 1.0, &ctx);
    assert_eq!(stroked.state, PetState::Stroked);
    assert!(stroked.lit);
}

#[test]
fn cue_pose_wins_during_show_and_blackout_hides() {
    let ch = PetCharacter::default();
    let mut life = PetLife::new(3, 0.5);
    let show = PetContext {
        in_show: true,
        cue_pose: Some(PetPose::Greet),
        ..PetContext::default()
    };
    life.interact(PetInteraction::Feed, None, &show);
    let out = life.step(&ch, 1.0, &show);
    assert!(out.cue_controlled);
    assert_eq!(out.pose, PetPose::Greet);

    let black = PetContext {
        blackout: true,
        in_show: true,
        cue_pose: Some(PetPose::Greet),
        ..PetContext::default()
    };
    assert!(!life.step(&ch, 1.0, &black).lit);
}

#[test]
fn interactions_work_without_camera_and_peers_and_cheeky_behave() {
    let ch = PetCharacter {
        energy: 0.9,
        boldness: 0.9,
        cheekiness: 1.0,
        voice: 0.9,
    };
    let mut life = PetLife::new(11, 0.2);
    let ctx = PetContext::default();
    for (act, expected) in [
        (PetInteraction::Stroke, PetState::Stroked),
        (PetInteraction::ThrowBall, PetState::Fetch),
        (PetInteraction::Feed, PetState::Eat),
        (PetInteraction::CallByName, PetState::ComeWhenCalled),
    ] {
        life.interact(act, Some(0.8), &ctx);
        assert_eq!(life.step(&ch, 0.5, &ctx).state, expected);
    }
    // Two pets near each other eventually greet, chase, or heap sleep.
    let peers = [PetPeer {
        id: 2,
        position: 0.55,
        resting: true,
    }];
    let mut seen_social = false;
    let mut seen_guilty = false;
    for i in 0..400 {
        let out = life.step(
            &ch,
            10.0,
            &PetContext {
                hour_of_day: 12.0 + (f64::from(i) * 10.0 / 3600.0) % 8.0,
                has_widget: true,
                peers: &peers,
                ..PetContext::default()
            },
        );
        if matches!(
            out.state,
            PetState::GreetPeer | PetState::ChasePeer | PetState::HeapSleep
        ) {
            seen_social = true;
        }
        if out.guilty {
            seen_guilty = true;
        }
    }
    assert!(seen_social, "expected social interaction with peer");
    assert!(
        seen_guilty,
        "expected cheeky pet to look guilty after nudge"
    );
}

#[test]
fn character_params_and_old_show_toml_roundtrip() {
    let mut cfg = PetConfig::default();
    assert!(cfg.character.is_none());
    assert_eq!(
        cfg.apply(&["character", "energy"], &ParamValue::Number(0.85)),
        Some(true)
    );
    assert_eq!(
        cfg.param(&["character", "energy"]),
        Some(ParamValue::Number(0.85))
    );
    let ch = cfg.character.unwrap();
    assert_eq!(ch.summary(), "Lively, calm, gentle, soft");

    let old_toml = "pose = \"idle\"\nmood = \"calm\"\nposition = 0.5\nscale = 0.18\ncolor = [1.0, 0.72, 0.34, 1.0]\npatrol = 0.06\n";
    let loaded: PetConfig = toml::from_str(old_toml).unwrap();
    assert!(loaded.character.is_none());
}
