use super::*;

const WHITE: [f32; 4] = [1.0; 4];

fn render_day(day: f32, w: u32, h: u32, t: f64) -> Frame {
    let dial = GeneratorKind::TreeThatKnowsTheDate
        .dial()
        .map_or(0.0, |d| d.at(f64::from(day)));
    draw(
        t,
        Canvas::new(w, h),
        WHITE,
        AudioPulse::QUIET,
        Tuning {
            dial: Some(dial),
            hour: None,
        },
    )
}

fn mean_diff(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let sum: u64 = a
        .rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .map(|(p, q)| (0..3).map(|i| u64::from(p[i].abs_diff(q[i]))).sum::<u64>())
        .sum();
    sum as f64 / (f64::from(a.width * a.height) * 3.0)
}

fn black_share(f: &Frame) -> f64 {
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    black as f64 / f64::from(f.width * f.height)
}

fn brightest(f: &Frame) -> u8 {
    f.rgba
        .chunks_exact(4)
        .map(|p| p[0].max(p[1]).max(p[2]))
        .max()
        .unwrap_or(0)
}

#[test]
fn four_dates_look_distinct_and_stay_safe_on_black() {
    let jan = render_day(15.0, 128, 128, 8.0);
    let apr = render_day(110.0, 128, 128, 8.0);
    let jul = render_day(191.0, 128, 128, 8.0);
    let oct = render_day(298.0, 128, 128, 8.0);
    let dates = [("jan", &jan), ("apr", &apr), ("jul", &jul), ("oct", &oct)];
    for (name, f) in dates {
        assert!(brightest(f) > 80, "{name} should be visible");
        assert!(
            brightest(f) < 235,
            "{name} must never blow out to full white"
        );
        assert!(black_share(f) > 0.35, "{name} must keep dark background");
    }
    for i in 0..dates.len() {
        for j in (i + 1)..dates.len() {
            let d = mean_diff(dates[i].1, dates[j].1);
            assert!(
                d > 4.0,
                "{} and {} should differ clearly, got {d:.2}",
                dates[i].0,
                dates[j].0
            );
        }
    }
}

#[test]
fn dec_31_meets_jan_1_smoothly_and_southern_turns_half_year() {
    let dec31 = render_day(365.0, 128, 128, 12.0);
    let jan1 = render_day(1.0, 128, 128, 12.0);
    let diff = mean_diff(&dec31, &jan1);
    assert!(diff < 1.5, "Dec 31 -> Jan 1 jump too large: {diff:.2}");

    assert!((season_day(15.0, true) - 197.5).abs() < 1e-6);
    assert!((season_day(197.5, true) - 15.0).abs() < 1e-6);
}

#[test]
fn tall_door_and_wide_shelf_shapes_both_draw_cleanly() {
    let door = render_day(191.0, 96, 180, 10.0);
    let shelf = render_day(191.0, 180, 96, 10.0);
    assert!(brightest(&door) > 80 && black_share(&door) > 0.35);
    assert!(brightest(&shelf) > 80 && black_share(&shelf) > 0.35);
}

#[test]
fn small_preview_still_grows_leaves_and_animates() {
    let c = Canvas::new(32, 32);
    let tint = [1.0, 0.5, 0.25, 1.0];
    let a = draw(1.25, c, tint, AudioPulse::QUIET, Tuning::default());
    let b = draw(2.3, c, tint, AudioPulse::QUIET, Tuning::default());
    assert_ne!(a, b, "32x32 preview must still animate across time");
}
