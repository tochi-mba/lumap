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
fn safety_labels_avoid_em_dashes() {
    for text in [
        SOFTENED_FLASH_LABEL,
        SOFTENED_WHITE_LABEL,
        STROBE_RISK_WARNING,
        StepLevel::HalfRes.notice().unwrap_or(""),
        StepLevel::HalfResHalfRate.notice().unwrap_or(""),
    ] {
        assert!(!text.contains('\u{2014}'), "em dash in {text:?}");
    }
}
