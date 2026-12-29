use super::*;

fn peak_row_lit(f: &Frame, x0: u32, x1: u32) -> usize {
    let mut count = 0usize;
    let mid_y = f.height / 2;
    for y in 1..mid_y {
        let any_lit = (x0..x1).any(|x| {
            let p = f.pixel(i64::from(x), i64::from(y));
            p[0].max(p[1]).max(p[2]) > 40
        });
        if any_lit {
            count += 1;
        }
    }
    count
}

#[test]
fn one_loud_band_lights_one_flame_tall_and_leaves_the_rest_low() {
    let mut bands = [0.0f32; BANDS];
    bands[3] = 1.0;
    let c = Canvas::new(256, 128);
    let f = draw(1.0, c, [1.0; 4], AudioPulse::QUIET, Some(bands), None);
    let slot = 256.0 * 0.88 / 16.0;
    let x_for = |i: usize| (256.0 * 0.06 + i as f64 * slot) as u32;
    let tall = peak_row_lit(&f, x_for(3), x_for(4));
    assert!(tall > 25, "loud band flame should rise tall, got {tall}");
    for i in 0..16 {
        if i == 2 || i == 3 || i == 4 {
            continue;
        }
        let other = peak_row_lit(&f, x_for(i), x_for(i + 1));
        assert_eq!(other, 0, "quiet flame {i} stayed low in pilot zone");
    }
}

#[test]
fn pilot_lights_are_never_all_black_and_never_full_white() {
    let c = Canvas::new(256, 96);
    for t in [0.0, 2.5, 6.0, 14.3] {
        let f = draw(t, c, [1.0; 4], AudioPulse::QUIET, None, None);
        let max_ch = f
            .rgba
            .chunks_exact(4)
            .map(|p| p[0].max(p[1]).max(p[2]))
            .max()
            .unwrap_or(0);
        let lit = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[0].max(p[1]).max(p[2]) > 20)
            .count();
        assert!(lit > 100, "pilot lights visible at t={t}");
        assert!(max_ch < 250, "never full white at t={t}: {max_ch}");
        // Bottom and top edges remain strictly true black.
        for x in 0..i64::from(f.width) {
            assert_eq!(f.pixel(x, 0), [0, 0, 0, 255]);
            assert_eq!(f.pixel(x, i64::from(f.height) - 1), [0, 0, 0, 255]);
        }
    }
}

#[test]
fn fall_is_held_to_at_least_a_fifth_of_a_second() {
    let mut organ = OrganState::default();
    let mut loud = [0.0f32; BANDS];
    loud[0] = 1.0;
    organ.set_bands(Some(loud));
    let up = organ.advance(0.0, AudioPulse::QUIET);
    assert!(up[0] > 0.99);

    organ.set_bands(Some([0.0; BANDS]));
    let after_100ms = organ.advance(0.10, AudioPulse::QUIET);
    assert!(
        after_100ms[0] > 0.50,
        "must not drop below half after 0.1s, got {}",
        after_100ms[0]
    );
    let after_300ms = organ.advance(0.30, AudioPulse::QUIET);
    assert_eq!(after_300ms[0], 0.0);
}

#[test]
fn tall_surface_defaults_to_five_big_flames() {
    assert_eq!(flame_count(&Canvas::new(128, 256), None), 5);
    assert_eq!(flame_count(&Canvas::new(256, 128), None), 16);
    assert_eq!(flame_count(&Canvas::new(256, 128), Some(0.0)), 5);
    assert_eq!(flame_count(&Canvas::new(256, 128), Some(1.0)), 24);
}

#[test]
fn level_only_audio_shows_a_travelling_wave() {
    let pulse = AudioPulse {
        env: 0.9,
        bass: 0.8,
        beat_phase: 0.25,
        beat_hit: 0.5,
    };
    let a = level_wave_bands(0.0, pulse);
    let b = level_wave_bands(0.7, pulse);
    assert!(a.iter().any(|&v| v > 0.4));
    assert_ne!(a, b, "wave travels across the row over time");
}
