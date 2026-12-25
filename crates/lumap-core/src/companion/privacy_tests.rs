use super::*;

#[test]
fn each_tier_applies_and_is_recognised_and_mixed_settings_are_custom() {
    for tier in PrivacyTier::ALL {
        let mut cfg = CompanionConfig::default();
        tier.apply(&mut cfg);
        assert_eq!(PrivacyTier::of(&cfg), Some(tier), "{tier:?}");
        assert!(!tier.label().is_empty() && tier.says().is_ascii());
    }
    // Push to talk never keeps a camera view mode.
    let mut cfg = CompanionConfig::default();
    cfg.vision.mode = CompanionViewMode::LiveCamera;
    PrivacyTier::AskFirst.apply(&mut cfg);
    assert_eq!(cfg.vision.mode, CompanionViewMode::SimulatedWall);
    assert!(!cfg.allow_camera_view && cfg.mic.push_to_talk);
    // Private turns camera following off as well.
    cfg.follow_camera = FollowCameraMode::BesideUser;
    PrivacyTier::Private.apply(&mut cfg);
    assert_eq!(cfg.follow_camera, FollowCameraMode::Off);
    // The default: mic off, camera off, but the AI sees the wall: none of the three.
    assert_eq!(PrivacyTier::of(&CompanionConfig::default()), None);
    // Open with push to talk on is custom too.
    let mut open = CompanionConfig::default();
    PrivacyTier::Open.apply(&mut open);
    open.mic.push_to_talk = true;
    assert_eq!(PrivacyTier::of(&open), None);
}

#[test]
fn strictness_spans_relaxed_to_strict_and_reads_back() {
    let (b0, l0) = strictness_thresholds(0.0);
    let (b1, l1) = strictness_thresholds(1.0);
    assert!((b0 - 24.0).abs() < 1e-4 && (l0 - 0.15).abs() < 1e-4);
    assert!((b1 - 6.0).abs() < 1e-4 && (l1 - 0.6).abs() < 1e-4);
    let (bm, lm) = strictness_thresholds(f32::NAN);
    assert!((bm - 15.0).abs() < 1e-3 && (lm - 0.375).abs() < 1e-3);
    assert_eq!(strictness_thresholds(5.0), strictness_thresholds(1.0));
    for s in [0.0_f32, 0.25, 0.5, 0.8, 1.0] {
        let (b, l) = strictness_thresholds(s);
        assert!((strictness_of(b, l) - s).abs() < 1e-4, "{s}");
    }
    // Out of range values clamp; nonsense sits in the middle.
    assert!((strictness_of(100.0, 0.0) - 0.0).abs() < 1e-6);
    assert!((strictness_of(f32::NAN, f32::INFINITY) - 0.5).abs() < 1e-6);
}

#[test]
fn ears_gate_blocks_private_off_muted_and_show_and_deafens_self_speech() {
    assert!(
        !PrivacyTier::Private.allows_mic()
            && PrivacyTier::AskFirst.allows_mic()
            && PrivacyTier::Open.allows_mic()
    );
    assert!(
        !PrivacyTier::Private.allows_wake_word()
            && !PrivacyTier::AskFirst.allows_wake_word()
            && PrivacyTier::Open.allows_wake_word()
    );

    let mut cfg = CompanionConfig::default();
    assert_eq!(
        evaluate_ears_gate(&cfg, false, false),
        EarsGate::CompanionOff
    );
    assert!(!EarsGate::CompanionOff.allows_helper_process());

    cfg.enabled = true;
    PrivacyTier::Private.apply(&mut cfg);
    let priv_g = evaluate_ears_gate(&cfg, false, false);
    assert_eq!(priv_g, EarsGate::PrivateTier);
    assert!(!priv_g.allows_helper_process() && !priv_g.allows_capture());

    PrivacyTier::AskFirst.apply(&mut cfg);
    assert_eq!(evaluate_ears_gate(&cfg, false, false), EarsGate::Allowed);
    assert!(evaluate_ears_gate(&cfg, false, false).allows_helper_process());

    cfg.mic.muted = true;
    assert_eq!(evaluate_ears_gate(&cfg, false, false), EarsGate::Muted);
    assert!(!EarsGate::Muted.allows_helper_process());

    cfg.mic.muted = false;
    assert_eq!(evaluate_ears_gate(&cfg, true, false), EarsGate::ShowPaused);
    assert!(!EarsGate::ShowPaused.allows_helper_process());

    let deaf = evaluate_ears_gate(&cfg, false, true);
    assert_eq!(deaf, EarsGate::SelfSpeechDeaf);
    assert!(deaf.allows_helper_process() && !deaf.allows_capture());
}

#[test]
fn effective_wake_word_follows_companion_name() {
    let mut cfg = CompanionConfig {
        name: "Lumen".into(),
        ..Default::default()
    };
    cfg.mic.wake_word = "nova".into();
    assert_eq!(effective_wake_word(&cfg), "Lumen");
    cfg.name = "   ".into();
    assert_eq!(effective_wake_word(&cfg), "nova");
    cfg.mic.wake_word = "  ".into();
    assert_eq!(effective_wake_word(&cfg), "Companion");
}

#[test]
fn sound_interval_tracker_and_wake_word_first_three_words_work() {
    use WakeMatch::*;
    let mut ptt = SoundIntervalTracker::new(0.3, 0.5);
    ptt.set_active(true, 10.0);
    ptt.set_active(false, 12.0);
    assert!(ptt.overlaps_sound(9.8, 10.2) && ptt.overlaps_sound(12.4, 12.8));
    assert!(!ptt.overlaps_sound(12.6, 13.5));
    assert_eq!(
        match_wake_word("Hey Nova, dim the room", "Nova"),
        Command("dim the room".into())
    );
    assert_eq!(
        match_wake_word("Okay hey Nova dimmer", "Nova"),
        Command("dimmer".into())
    );
    assert_eq!(
        match_wake_word("Could you please Nova dimmer", "Nova"),
        Ignored
    );
    assert_eq!(match_wake_word("Hey Nova!", "Nova"), WakeOnly);
}
