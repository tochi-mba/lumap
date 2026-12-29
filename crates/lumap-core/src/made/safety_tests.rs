//! Unit tests for shared made-thing output safety guards.

use super::*;

#[test]
fn fifteen_hz_strobe_is_limited_to_at_most_three_flashes_per_second() {
    let mut limiter = FlashLimiter::new();
    let fps = 120usize;
    let total_frames = fps * 3;
    let mut rising_times = Vec::new();
    let mut prev_high = false;
    let mut softened_count = 0usize;

    for i in 0..total_frames {
        let t = i as f64 / fps as f64;
        // 15 Hz square wave: high for first half of every 1/15 s cycle.
        let requested = if (t * 15.0).rem_euclid(1.0) < 0.5 {
            1.0
        } else {
            0.0
        };
        let reading = limiter.limit_brightness(t, requested);
        if reading.softened {
            softened_count += 1;
            assert_eq!(reading.label, Some(SOFTENED_FLASH_LABEL));
        }
        let high = reading.luma > 0.5;
        if high && !prev_high {
            rising_times.push(t);
        }
        prev_high = high;
    }

    assert!(softened_count > 0, "15 Hz strobe must be softened");
    for (idx, &start) in rising_times.iter().enumerate() {
        let in_window = rising_times[idx..]
            .iter()
            .take_while(|&&end| end - start < 1.0 - 1e-9)
            .count();
        assert!(
            in_window <= MAX_FLASHES_PER_SECOND,
            "saw {in_window} flashes in 1 s window starting at {start:.3} s"
        );
    }
}

#[test]
fn made_or_shared_things_can_never_lift_limits() {
    let relaxed = SafetyPolicy {
        lift_white_cap: true,
        allow_fast_strobe: true,
        eye_patches_locked: true,
    };
    assert!(relaxed.eye_patches_on());
    let enforced = relaxed.effective_for_made_thing();
    assert!(!enforced.lift_white_cap);
    assert!(!enforced.allow_fast_strobe);
    assert!(enforced.eye_patches_on());
}

#[test]
fn white_cap_softens_only_large_bright_areas_unless_owner_lifts_it() {
    let strict = SafetyPolicy::strict();
    // Small bright highlight (10%): untouched.
    let mut small = vec![0.1; 100];
    for p in small.iter_mut().take(10) {
        *p = 1.0;
    }
    let res = check_white_cap(&small, &strict);
    assert!(!res.softened);
    assert!((res.scale - 1.0).abs() < 1e-12);

    // Large white wall (40%): capped to MAX_WHITE_LUMA with plain mark.
    let mut large = vec![0.1; 100];
    for p in large.iter_mut().take(40) {
        *p = 1.0;
    }
    let capped = check_white_cap(&large, &strict);
    assert!(capped.softened);
    assert_eq!(capped.label, Some(SOFTENED_WHITE_LABEL));
    assert!((capped.scale - MAX_WHITE_LUMA).abs() < 1e-12);

    let owner_venue = SafetyPolicy {
        lift_white_cap: true,
        allow_fast_strobe: false,
        eye_patches_locked: true,
    };
    assert!(!check_white_cap(&large, &owner_venue).softened);
    assert!(check_white_cap(&large, &owner_venue.effective_for_made_thing()).softened);
}

#[test]
fn slow_shader_steps_down_resolution_then_rate_and_says_so() {
    let mut guard = FrameRateGuard::default();
    assert_eq!(guard.level(), StepLevel::Full);
    assert_eq!(guard.level().notice(), None);

    for _ in 0..SLOW_FRAME_TRIGGER {
        guard.record(14.0);
    }
    assert_eq!(guard.level(), StepLevel::HalfRes);
    assert!((guard.level().resolution_scale() - 0.5).abs() < 1e-12);
    assert_eq!(guard.level().rate_divisor(), 1);
    assert!(guard.level().notice().is_some());

    for _ in 0..SLOW_FRAME_TRIGGER {
        guard.record(14.0);
    }
    assert_eq!(guard.level(), StepLevel::HalfResHalfRate);
    assert_eq!(guard.level().rate_divisor(), 2);
    assert!(guard.level().notice().is_some());

    guard.reset();
    assert_eq!(guard.level(), StepLevel::Full);
}

#[test]
fn slow_fifteen_hz_ramp_cannot_bypass_flash_limiter() {
    let mut limiter = FlashLimiter::new();
    // 240 fps triangle wave at 15 Hz: per-frame step is 0.125 (< MIN_FLASH_STEP = 0.15).
    let fps = 240usize;
    let total_frames = fps * 3;
    let mut rising_times = Vec::new();
    let mut prev_high = false;
    let mut softened_count = 0usize;

    for i in 0..total_frames {
        let t = i as f64 / fps as f64;
        let phase = (t * 15.0).rem_euclid(1.0);
        let requested = if phase < 0.5 {
            phase * 2.0
        } else {
            (1.0 - phase) * 2.0
        };
        let reading = limiter.limit_brightness(t, requested);
        if reading.softened {
            softened_count += 1;
            assert_eq!(reading.why(), Some(SOFTENED_FLASH_WHY));
        }
        let high = reading.luma > 0.5;
        if high && !prev_high {
            rising_times.push(t);
        }
        prev_high = high;
    }

    assert!(softened_count > 0, "15 Hz triangle wave must be softened");
    for (idx, &start) in rising_times.iter().enumerate() {
        let in_window = rising_times[idx..]
            .iter()
            .take_while(|&&end| end - start < 1.0 - 1e-9)
            .count();
        assert!(
            in_window <= MAX_FLASHES_PER_SECOND,
            "saw {in_window} ramp flashes in 1 s window starting at {start:.3} s"
        );
    }
}

#[test]
fn slow_smooth_fade_counts_as_one_rise_and_is_not_softened() {
    let mut limiter = FlashLimiter::new();
    for i in 0..120usize {
        let t = i as f64 / 60.0;
        let req = i as f64 / 119.0;
        let reading = limiter.limit_brightness(t, req);
        assert!(!reading.softened, "gentle fade must not be softened at {t}");
        assert!((reading.luma - req).abs() < 1e-12);
    }
}

#[test]
fn owner_fast_strobe_switch_is_off_in_new_shows_and_never_applies_to_made_things() {
    let new_show = SafetyPolicy::new_show();
    assert!(!new_show.allow_fast_strobe);
    assert!(!new_show.lift_white_cap);
    assert!(new_show.eye_patches_on());
    assert_eq!(new_show.strobe_warning(), None);

    let owner_strobe = new_show.with_owner_fast_strobe(true);
    assert!(owner_strobe.eye_patches_on());
    assert_eq!(owner_strobe.strobe_warning(), Some(STROBE_RISK_WARNING));

    let mut builtin_limiter = FlashLimiter::new();
    let mut made_limiter = FlashLimiter::new();
    let mut made_softened = false;
    for i in 0..120usize {
        let t = i as f64 / 60.0;
        let req = if i % 4 < 2 { 1.0 } else { 0.0 };
        let b = builtin_limiter.limit_brightness_with_policy(
            t,
            req,
            &owner_strobe,
            OutputOrigin::BuiltIn,
        );
        assert!(!b.softened, "owner-enabled built-in strobe passes");
        assert!((b.luma - req).abs() < 1e-12);

        let m = made_limiter.limit_brightness_with_policy(
            t,
            req,
            &owner_strobe,
            OutputOrigin::MadeOrShared,
        );
        if m.softened {
            made_softened = true;
            assert_eq!(m.label, Some(SOFTENED_FLASH_LABEL));
        }
    }
    assert!(
        made_softened,
        "made/shared thing must never lift the 3 Hz flash limit"
    );
}

#[test]
fn blackout_forces_zero_immediately_and_blocks_rapid_toggle_strobe() {
    let mut state = OutputSafetyState::new(
        SafetyPolicy::new_show().with_owner_fast_strobe(false),
        DEFAULT_BUDGET_MS,
    );
    let white = vec![1.0; 100];
    let mut rising_times = Vec::new();
    let mut prev_lit = false;

    for i in 0..120usize {
        let t = i as f64 / 60.0;
        let blackout = i % 4 >= 2;
        let report = state.evaluate_frame(t, &white, 4.0, blackout, OutputOrigin::MadeOrShared);
        assert!(report.eye_patches_on);
        if blackout {
            assert!(report.blacked_out);
            assert!(report.brightness_scale.abs() < 1e-12);
            assert!(report.marks.is_empty());
        } else {
            assert!(!report.blacked_out);
            // Large white frame stays capped even when unsoftened by flash limiter.
            assert!(report.brightness_scale <= MAX_WHITE_LUMA + 1e-12);
        }
        let lit = report.brightness_scale > 0.2;
        if lit && !prev_lit {
            rising_times.push(t);
        }
        prev_lit = lit;
    }

    for (idx, &start) in rising_times.iter().enumerate() {
        let in_window = rising_times[idx..]
            .iter()
            .take_while(|&&end| end - start < 1.0 - 1e-9)
            .count();
        assert!(
            in_window <= MAX_FLASHES_PER_SECOND,
            "blackout toggling produced {in_window} flashes in 1 s"
        );
    }
}

#[test]
fn frame_guard_shares_slow_looks_budget_and_dimensions() {
    let mut guard = FrameRateGuard::from_output_hz(&[60.0, 120.0]);
    assert!((guard.budget_ms() - (1_000.0 / 120.0)).abs() < 1e-6);
    assert_eq!(guard.eased_dimensions(960, 540), (960, 540));
    assert!(guard.should_render(1));

    for _ in 0..SLOW_FRAME_TRIGGER {
        guard.record(10.0);
    }
    assert_eq!(guard.level(), StepLevel::HalfRes);
    assert_eq!(guard.level().ease_stage(), EaseStage::HalfResHalfRate);
    assert_eq!(guard.eased_dimensions(960, 540), (480, 270));
    assert!(guard.should_render(1));

    for _ in 0..SLOW_FRAME_TRIGGER {
        guard.record(10.0);
    }
    assert_eq!(guard.level(), StepLevel::HalfResHalfRate);
    assert!(guard.should_render(0));
    assert!(!guard.should_render(1));
}

#[test]
fn eye_patch_zone_and_rgb_luma_sanitize_inputs() {
    let zone = EyePatchZone {
        cx: 0.5,
        cy: 0.4,
        rx: 0.1,
        ry: 0.05,
    };
    assert!(zone.contains(0.5, 0.4));
    assert!(!zone.contains(0.9, 0.9));
    assert!(!zone.contains(f64::NAN, 0.4));
    assert!((rgb_luma(1.0, 1.0, 1.0) - 1.0).abs() < 1e-12);
    assert!(rgb_luma(f64::NAN, -1.0, 0.0).abs() < 1e-12);
}

#[test]
fn safety_labels_avoid_em_dashes() {
    for text in [
        SOFTENED_FLASH_LABEL,
        SOFTENED_FLASH_WHY,
        SOFTENED_WHITE_LABEL,
        SOFTENED_WHITE_WHY,
        SOFTENED_EYE_PATCH_WHY,
        SOFTENED_BLACKOUT_WHY,
        STROBE_RISK_WARNING,
        StepLevel::HalfRes.notice().unwrap_or(""),
        StepLevel::HalfResHalfRate.notice().unwrap_or(""),
    ] {
        assert!(!text.contains('\u{2014}'), "em dash in {text:?}");
    }
}

#[test]
fn max_flashes_matches_project_photosafe_constant() {
    assert!(
        (f64::from(crate::project::PHOTOSAFE_FLASHES_PER_SECOND) - MAX_FLASHES_PER_SECOND as f64)
            .abs()
            < 1e-9
    );
}
