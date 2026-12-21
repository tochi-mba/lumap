#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::sun::sun_times;

fn two_ledge_scan() -> LastLightScan {
    LastLightScan {
        ledges: vec![
            LedgeSpan {
                a: [0.2, 0.70],
                b: [0.8, 0.70],
                score: 0.9,
            },
            LedgeSpan {
                a: [0.2, 0.22],
                b: [0.8, 0.22],
                score: 0.95,
            },
        ],
        relief: None,
    }
}

fn is_lit_px(rgba: &[u8], w: u32, x: u32, y: u32) -> bool {
    let i = ((y as usize) * (w as usize) + (x as usize)) * 4;
    rgba[i] > 0 || rgba[i + 1] > 0 || rgba[i + 2] > 0
}

#[test]
fn two_ledges_lit_area_only_shrinks_upper_outlasts_wall_and_ends_black_except_night_glow() {
    let scan = two_ledge_scan();
    let (w, h) = (80, 60);
    let mut prev_lit: Option<Vec<bool>> = None;
    let mut prev_count = usize::MAX;

    for step in 0..=20 {
        let p = step as f32 / 20.0;
        let moment = LastLightMoment {
            phase: if step == 20 {
                LastLightPhase::NightGlow
            } else {
                LastLightPhase::EveningSunset { progress: p }
            },
            progress: p,
            wash_rgb: sunset_palette(p),
            night_glow_level: 0.05,
            night_glow_pos: [0.5, 0.90],
        };
        let rgba = &scan.render_rgba(&moment, w, h);
        // Ignore the low night-glow circle when checking monotonic sunset shrink.
        let lit: Vec<bool> = (0..h)
            .flat_map(|y| {
                (0..w).map(move |x| {
                    let nx = (x as f32 + 0.5) / w as f32;
                    let ny = (y as f32 + 0.5) / h as f32;
                    let in_glow = (nx - 0.5).hypot(ny - 0.90) < NIGHT_GLOW_RADIUS;
                    !in_glow && is_lit_px(rgba, w, x, y)
                })
            })
            .collect();
        let count = lit.iter().filter(|&&b| b).count();
        assert!(
            count <= prev_count,
            "lit area grew at step {step}: {count} > {prev_count}"
        );
        if let Some(prev) = &prev_lit {
            for (idx, (&was, &now)) in prev.iter().zip(&lit).enumerate() {
                assert!(
                    was || !now,
                    "pixel {idx} turned back on at sunset step {step}"
                );
            }
        }
        prev_count = count;
        prev_lit = Some(lit);
    }

    // Late sunset (progress = 0.80): surrounding wall around upper ledge is black,
    // lower ledge is dark, and upper ledge is still brightly lit!
    let late = LastLightMoment {
        phase: LastLightPhase::EveningSunset { progress: 0.80 },
        progress: 0.80,
        wash_rgb: sunset_palette(0.80),
        night_glow_level: 0.05,
        night_glow_pos: [0.5, 0.90],
    };
    let late_rgba = scan.render_rgba(&late, w, h);
    let upper_y = (0.22 * h as f32) as u32;
    let wall_near_upper_y = (0.10 * h as f32) as u32;
    let lower_y = (0.70 * h as f32) as u32;
    let mid_x = w / 2;
    assert!(is_lit_px(&late_rgba, w, mid_x, upper_y), "upper ledge lit");
    assert!(
        !is_lit_px(&late_rgba, w, mid_x, wall_near_upper_y),
        "wall above upper ledge is dark"
    );
    assert!(
        !is_lit_px(&late_rgba, w, mid_x, lower_y),
        "lower ledge already went dark"
    );

    // At the end (NightGlow): every pixel outside night glow is pure black; night glow is warm low amber.
    let end = LastLightMoment {
        phase: LastLightPhase::NightGlow,
        progress: 1.0,
        wash_rgb: [0.0, 0.0, 0.0],
        night_glow_level: 0.05,
        night_glow_pos: [0.5, 0.90],
    };
    let end_rgba = scan.render_rgba(&end, w, h);
    assert!(!is_lit_px(&end_rgba, w, mid_x, upper_y));
    assert!(!is_lit_px(&end_rgba, w, mid_x, lower_y));
    let glow_y = (0.90 * h as f32) as u32;
    let gi = ((glow_y as usize) * (w as usize) + (mid_x as usize)) * 4;
    assert!(end_rgba[gi] > 0 && end_rgba[gi] <= 16);
    assert_eq!(end_rgba[gi + 2], 0, "zero blue in night glow");
}

#[test]
fn wake_me_runs_backwards_from_highest_edge_downward() {
    let cfg = LastLightConfig {
        bedtime: Bedtime::Clock(ClockTime::new(23, 0)),
        takes_minutes: 30,
        wake_me: Some(ClockTime::new(7, 0)),
        night_glow_pct: 5.0,
        ..Default::default()
    };
    let early_wake = cfg.evaluate_at(6.55, None, 0);
    let mid_wake = cfg.evaluate_at(6.75, None, 0);
    let late_wake = cfg.evaluate_at(6.95, None, 0);
    assert!(matches!(
        early_wake.phase,
        LastLightPhase::MorningWake { .. }
    ));
    assert!(early_wake.progress > mid_wake.progress && mid_wake.progress > late_wake.progress);
}

#[test]
fn presence_empty_30_min_starts_sunset_early() {
    let cfg = LastLightConfig::default();
    // 22:20 is normally daylight when bedtime is 23:00 (takes 30m -> starts 22:30).
    let occupied = cfg.evaluate_at(22.33, None, 0);
    assert!(matches!(occupied.phase, LastLightPhase::Daylight));
    // With 30 minutes empty, sunset starts early!
    let empty = cfg.evaluate_at(22.33, None, 30);
    assert!(matches!(empty.phase, LastLightPhase::EveningSunset { .. }));
}

#[test]
fn real_sunset_and_daylight_palette_follow_sun_rs() {
    let sun = sun_times(51.5, 0.0, 2026, 6, 21, 1.0).unwrap();
    let cfg = LastLightConfig {
        bedtime: Bedtime::RealSunset,
        ..Default::default()
    };
    assert!((cfg.resolve_bedtime_hour(Some(sun)) - sun.sunset).abs() < 1e-6);
    let noon = cfg.evaluate_at(13.0, Some(sun), 0);
    let late = cfg.evaluate_at(18.0, Some(sun), 0);
    assert!(noon.wash_rgb[2] > late.wash_rgb[2], "noon is cooler");
}

#[test]
fn config_roundtrips_in_project_extra() {
    let mut project = Project::default();
    let cfg = LastLightConfig {
        bedtime: Bedtime::RealSunset,
        takes_minutes: 45,
        wake_me: Some(ClockTime::new(7, 15)),
        night_glow_pct: 8.0,
        ..Default::default()
    };
    cfg.save_to_project_extra(&mut project);
    let back = LastLightConfig::from_project_extra(&project);
    assert_eq!(back, cfg);
}

#[test]
fn the_night_ends_at_one_time_for_the_schedule_and_the_picture() {
    let cfg = LastLightConfig::default();
    let night = cfg.active_hours(None);
    // Bedtime 23:00: the picture's night and the schedule's both end at 06:30.
    assert!((night.until - 6.5).abs() < 1e-9, "until {}", night.until);
    let just_before = cfg.evaluate_at(night.until - 0.05, None, 0);
    assert!(matches!(just_before.phase, LastLightPhase::NightGlow));
    let just_after = cfg.evaluate_at(night.until + 0.05, None, 0);
    assert!(matches!(just_after.phase, LastLightPhase::Daylight));
    let waking = LastLightConfig {
        wake_me: Some(ClockTime::new(7, 15)),
        ..Default::default()
    };
    assert!((waking.active_hours(None).until - 7.25).abs() < 1e-9);
}
