use super::*;
use crate::project::ambient_sound::hearing;

fn six_ring() -> Layout {
    Layout::custom(
        (0..6)
            .map(|i| Speaker::new(format!("S{i}"), f64::from(i) * 60.0 - 150.0))
            .collect(),
    )
}

#[test]
fn carrying_sound_360_degrees_is_smooth_and_constant_power_away_from_gaps() {
    let layouts = [Layout::stereo(), Layout::quad(), six_ring()];
    let steps = 360;
    for layout in &layouts {
        let mut prev: Option<Vec<f64>> = None;
        for step in 0..=steps {
            let deg = -180.0 + 360.0 * (f64::from(step) / f64::from(steps));
            let g = shares(Place::at(deg, 0.0), layout);
            assert_eq!(g.len(), layout.channels());
            let power: f64 = g.iter().map(|v| v * v).sum();
            if let Some(p) = &prev {
                let max_jump = p
                    .iter()
                    .zip(&g)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f64, f64::max);
                assert!(
                    max_jump <= 0.05,
                    "layout {} ch jumped by {max_jump} at {deg} deg",
                    layout.channels()
                );
            }
            // Away from wide back gaps (stereo rear arc > 150 deg), power stays within 1 dB.
            let in_stereo_back = layout.channels() == 2 && deg.abs() > STEREO_ANGLE_DEG;
            if in_stereo_back {
                assert!(power > 0.4 && power <= 1.0001);
            } else {
                let db = 10.0 * power.log10();
                assert!(
                    db.abs() <= 1.0,
                    "layout {} ch power {db:.3} dB at {deg} deg",
                    layout.channels()
                );
            }
            prev = Some(g);
        }
    }
}

#[test]
fn spread_blends_smoothly_to_equal_energy_across_all_speakers() {
    for layout in [
        Layout::stereo(),
        Layout::quad(),
        Layout::surround_5_1(),
        Layout::surround_7_1(),
    ] {
        let n = layout.channels();
        let point = shares(Place::new(-24.0, 0.0, 0.0), &layout);
        let half = shares(Place::new(-24.0, 0.0, 0.5), &layout);
        let full = shares(Place::new(-24.0, 0.0, 1.0), &layout);
        let expected_equal = 1.0 / (n as f64).sqrt();
        for g in &full {
            assert!((g - expected_equal).abs() < 1e-9);
        }
        let p_half: f64 = half.iter().map(|v| v * v).sum();
        assert!((p_half - 1.0).abs() < 1e-9);
        assert!(half.iter().all(|&v| v > 0.0));
        assert!(point.iter().filter(|&&v| v > 1e-9).count() <= 2);
    }
}

#[test]
fn place_on_wall_matches_hearing_within_one_db_on_stereo() {
    let stereo = Layout::stereo();
    for &x in &[0.0, 0.25, 0.5, 0.75, 1.0] {
        for &depth in &[0.0, 0.35, 0.7, 1.0] {
            for hidden in [false, true] {
                let h = hearing(x, depth, hidden);
                let (place, gain, lowpass_hz) = place_on_wall(x, depth, hidden);
                let diff_db = 20.0 * (gain / h.gain).log10().abs();
                assert!(diff_db <= 1.0, "gain diff {diff_db} dB");
                assert!((lowpass_hz - h.lowpass_hz).abs() < 1e-6);

                let g = shares(place, &stereo);
                if x < 0.49 {
                    assert!(g[0] > g[1], "x={x} should favour left speaker: {g:?}");
                } else if x > 0.51 {
                    assert!(g[1] > g[0], "x={x} should favour right speaker: {g:?}");
                } else {
                    assert!((g[0] - g[1]).abs() < 1e-9);
                }
            }
        }
    }
}

#[test]
fn speaker_topology_honesty_masks_and_pcm_order() {
    for (ch, mask, topo) in [
        (1, 0x0004, SpeakerTopology::Mono),
        (2, 0x0003, SpeakerTopology::Stereo),
        (4, 0x0033, SpeakerTopology::Surround40),
        (6, 0x003F, SpeakerTopology::Surround51),
        (8, 0x063F, SpeakerTopology::Surround71),
    ] {
        assert_eq!(SpeakerTopology::from_channels_and_mask(ch, mask), topo);
        assert_eq!(topo.channel_mask(), mask);
        assert_eq!(topo.is_extensible_wav(), ch > 2);
    }
    assert_eq!(SpeakerTopology::Mono.honesty_notice(), HONESTY_MONO);
    assert_eq!(SpeakerTopology::Stereo.honesty_notice(), HONESTY_STEREO);
    assert_eq!(
        SpeakerTopology::Surround51.honesty_notice(),
        HONESTY_SURROUND
    );
    assert_eq!(
        SpeakerTopology::Surround71.pcm_slot_roles()[4],
        PcmSlotRole::BackLeft
    );
    assert_eq!(
        SpeakerTopology::Surround71.pcm_slot_roles()[6],
        PcmSlotRole::SideLeft
    );
}

#[test]
fn vbap_gains_flip_rotate_and_keep_lfe_silent() {
    let mut setup = SpeakerSetup::from_topology(SpeakerTopology::Surround51);
    let front_left = setup.vbap_pcm_gains(Place::at(-30.0, 0.0));
    assert_eq!(front_left.len(), 6);
    assert!(front_left[0] > 0.9 && front_left[3] == 0.0);
    setup.flip_lr = true;
    let flipped = setup.vbap_pcm_gains(Place::at(-30.0, 0.0));
    assert!(flipped[1] > 0.9 && flipped[0] < 1e-6);
    setup.flip_lr = false;
    setup.wall_anchor = RoomWall::RightWall;
    assert!(setup.vbap_pcm_gains(Place::at(90.0, 0.0))[2] > 0.9);
}

#[test]
fn downmix_and_clock_places_are_safe() {
    let frame = [0.4_f32, 0.2, 0.4, 1.0, 0.2, 0.0];
    let st = downmix_frame_to_stereo(&frame, SpeakerTopology::Surround51);
    let w = std::f32::consts::FRAC_1_SQRT_2;
    assert!((st[0] - (0.4 + w * 0.4 + w * 0.2)).abs() < 1e-5);
    assert!((st[1] - (0.2 + w * 0.4)).abs() < 1e-5);
    assert_eq!(downmix_stereo_to_mono_safe(1.0, 1.0), 1.0);
    assert_eq!(
        downmix_frame_to_mono(&[0.8, 0.8], SpeakerTopology::Stereo),
        0.8
    );
    assert_eq!(CLOCK_PLACES.len(), 12);
    assert_eq!(nearest_clock_place(178.0).0, "Behind");
}
