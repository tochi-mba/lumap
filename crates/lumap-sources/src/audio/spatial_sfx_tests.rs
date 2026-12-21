use super::*;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().copied().map(f32::abs).fold(0.0, f32::max)
}

fn channel_rms(samples: &[f32], ch: usize) -> f32 {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for f in samples.chunks_exact(CHANNELS) {
        sum += f64::from(f[ch]) * f64::from(f[ch]);
        count += 1;
    }
    if count == 0 {
        0.0
    } else {
        (sum / count as f64).sqrt() as f32
    }
}

#[test]
fn grab_sound_packs_and_horology_synthesize_cleanly() {
    for pack in [
        GrabSoundPack::SoftClick,
        GrabSoundPack::WoodTick,
        GrabSoundPack::GlassChime,
    ] {
        for ev in SpatialSoundEvent::ALL {
            let clip = synthesize_grab_sfx(pack, ev);
            assert!(clip.frames() > 0);
            assert!(peak(&clip.samples) > 0.01, "{pack:?} {ev:?}");
        }
    }
    assert_eq!(
        peak(&synthesize_grab_sfx(GrabSoundPack::Off, SpatialSoundEvent::Snap).samples),
        0.0
    );

    let tick = synthesize_clock_tick(ClockTickStyle::QuartzClick, false);
    let tock = synthesize_clock_tick(ClockTickStyle::QuartzClick, true);
    assert!(peak(&tick.samples) > 0.01);
    assert_ne!(tick.samples, tock.samples);

    for bell in [
        ChimeBellStyle::ChurchBell,
        ChimeBellStyle::Westminster,
        ChimeBellStyle::CathedralToll,
        ChimeBellStyle::GrandfatherChime,
        ChimeBellStyle::TempleBowl,
        ChimeBellStyle::MinimalTone,
    ] {
        let c = synthesize_chime_bell(bell, 1, 3);
        assert!(c.frames() > 10_000);
        assert!(peak(&c.samples) > 0.05, "{bell:?}");
    }
}

#[test]
fn gyro_audio_synth_tracks_velocity_pans_spatially_fades_within_250ms_and_detents() {
    let cfg = GyroAudioConfig {
        style: GyroAudioStyle::AirShimmer,
        volume: 0.8,
        sensitivity: 1.2,
        edge_detents: true,
        grab_shimmer: true,
        multi_pad_harmony: true,
        custom_loop_path: None,
    };
    let env = EffectiveAudioEnv::default();
    let mut synth = GyroAudioSynth::new();

    // Moving smoothly on the left wall: left channel louder than right.
    let mut left_block = Vec::new();
    for _ in 0..8 {
        left_block = synth.render_block(
            &cfg,
            &GyroAudioInput {
                aim_xy: [0.05, 0.5],
                angular_speed: 2.0,
                trigger_held: true,
                holding_grab: false,
                boundary_crossed: false,
                pad_index: 0,
            },
            &env,
        );
    }
    assert!(channel_rms(&left_block, 0) > channel_rms(&left_block, 1) * 1.4);

    // Moving on the right wall: right channel louder than left.
    let mut right_block = Vec::new();
    for _ in 0..6 {
        right_block = synth.render_block(
            &cfg,
            &GyroAudioInput {
                aim_xy: [0.95, 0.5],
                angular_speed: 2.0,
                trigger_held: true,
                holding_grab: false,
                boundary_crossed: true,
                pad_index: 1,
            },
            &env,
        );
    }
    assert!(channel_rms(&right_block, 1) > channel_rms(&right_block, 0) * 1.4);

    // Rest for 250 ms (24 blocks * 512 / 48000 = 0.256 s): envelope hits 0.0.
    let mut rest_block = Vec::new();
    for _ in 0..24 {
        rest_block = synth.render_block(
            &cfg,
            &GyroAudioInput {
                aim_xy: [0.95, 0.5],
                angular_speed: 0.0,
                trigger_held: false,
                holding_grab: false,
                boundary_crossed: false,
                pad_index: 0,
            },
            &env,
        );
    }
    assert_eq!(synth.current_envelope(), 0.0);
    assert!(peak(&rest_block) < 1e-4);

    // Test sweep builds cleanly L -> R.
    let sweep = synthesize_test_sweep(&cfg, &env);
    assert!(sweep.frames() > 40_000);
    let first_half = &sweep.samples[..sweep.samples.len() / 4];
    let last_half = &sweep.samples[sweep.samples.len() * 2 / 3..sweep.samples.len() * 4 / 5];
    assert!(channel_rms(first_half, 0) > channel_rms(first_half, 1));
    assert!(channel_rms(last_half, 1) > channel_rms(last_half, 0));
}

#[test]
fn custom_wav_loads_caps_duration_and_missing_path_falls_back_safely() {
    let fallback = synthesize_clock_tick(ClockTickStyle::QuartzClick, false);
    let missing = load_custom_sfx(
        None,
        Path::new("/no/such/file/missing_tick.wav"),
        MAX_TICK_CUSTOM_SECS,
        fallback.clone(),
    );
    assert_eq!(missing, fallback);

    // Write a 3-second mono 16-bit WAV -> capped smoothly to <= 1.5s.
    let dir = tempfile::tempdir().unwrap();
    let wav_path = dir.path().join("long.wav");
    let rate = 24_000u32;
    let frames = rate as usize * 3;
    let data_bytes = (frames * 2) as u32;
    let mut raw = Vec::with_capacity(44 + data_bytes as usize);
    raw.extend_from_slice(b"RIFF");
    raw.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    raw.extend_from_slice(b"WAVEfmt ");
    raw.extend_from_slice(&16u32.to_le_bytes());
    raw.extend_from_slice(&1u16.to_le_bytes());
    raw.extend_from_slice(&1u16.to_le_bytes());
    raw.extend_from_slice(&rate.to_le_bytes());
    raw.extend_from_slice(&(rate * 2).to_le_bytes());
    raw.extend_from_slice(&2u16.to_le_bytes());
    raw.extend_from_slice(&16u16.to_le_bytes());
    raw.extend_from_slice(b"data");
    raw.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..frames {
        let v = ((TAU * 440.0 * (i as f32 / rate as f32)).sin() * 12_000.0) as i16;
        raw.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(&wav_path, raw).unwrap();

    let loaded = load_custom_sfx(None, &wav_path, MAX_TICK_CUSTOM_SECS, fallback);
    assert!(loaded.frames() <= (1.51 * SAMPLE_RATE as f32) as usize);
    assert!(peak(&loaded.samples) > 0.1);
}

#[test]
fn a_custom_sound_named_as_a_network_share_is_never_opened() {
    let dir = tempfile::tempdir().unwrap();
    let wav_path = dir.path().join("tick.wav");
    let frames = 2_400u32;
    let mut raw = Vec::new();
    raw.extend_from_slice(b"RIFF");
    raw.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    raw.extend_from_slice(b"WAVEfmt ");
    raw.extend_from_slice(&16u32.to_le_bytes());
    raw.extend_from_slice(&1u16.to_le_bytes());
    raw.extend_from_slice(&1u16.to_le_bytes());
    raw.extend_from_slice(&24_000u32.to_le_bytes());
    raw.extend_from_slice(&48_000u32.to_le_bytes());
    raw.extend_from_slice(&2u16.to_le_bytes());
    raw.extend_from_slice(&16u16.to_le_bytes());
    raw.extend_from_slice(b"data");
    raw.extend_from_slice(&(frames * 2).to_le_bytes());
    for i in 0..frames {
        raw.extend_from_slice(&(((i % 40) as i16 - 20) * 500).to_le_bytes());
    }
    std::fs::write(&wav_path, raw).unwrap();
    assert!(try_load_custom_sfx(None, &wav_path, 1.0).is_ok());

    // The same file spelled as a share (`//` + the absolute path on Linux and macOS, which opens
    // it there) or a device path on Windows: refused before anything touches it.
    let abs = std::path::absolute(&wav_path)
        .unwrap()
        .display()
        .to_string();
    let share = if abs.starts_with('/') {
        format!("/{abs}")
    } else {
        format!("\\\\?\\GLOBALROOT\\??\\{abs}")
    };
    let err = try_load_custom_sfx(None, Path::new(&share), 1.0).unwrap_err();
    assert!(err.contains("not a file on this computer"), "{err}");
    let err = try_load_custom_sfx(None, Path::new("\\\\203.0.113.9\\x\\t.wav"), 1.0).unwrap_err();
    assert!(err.contains("not a file on this computer"), "{err}");
}

#[test]
fn env_gating_attenuates_wind_down_and_mutes_focus_asleep_and_show() {
    let clip = synthesize_chime_bell(ChimeBellStyle::MinimalTone, 1, 1);
    let full = spatialize_clip(&clip, 0.5, 0.0, false, &EffectiveAudioEnv::default());
    let wind = spatialize_clip(
        &clip,
        0.5,
        0.0,
        false,
        &EffectiveAudioEnv {
            wind_down_active: true,
            ..Default::default()
        },
    );
    let focus = spatialize_clip(
        &clip,
        0.5,
        0.0,
        false,
        &EffectiveAudioEnv {
            focus_active: true,
            ..Default::default()
        },
    );
    let show = spatialize_clip(
        &clip,
        0.5,
        0.0,
        false,
        &EffectiveAudioEnv {
            show_running: true,
            ..Default::default()
        },
    );
    assert!(peak(&wind.samples) > 0.0 && peak(&wind.samples) < peak(&full.samples) * 0.5);
    assert_eq!(peak(&focus.samples), 0.0);
    assert_eq!(peak(&show.samples), 0.0);
}
