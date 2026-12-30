//! Tests extracted from `editor_ops.rs` plus live-sync and ambient layer polling regressions.

use super::*;

/// Hears 241 frames at 60 a second of music played outside lumap, a beat on its meter
/// every half second, from `t0` on, and counts the beats the looks are told.
fn outside_beats(
    e: &mut Editor,
    reader: &lumap_sources::live_input::now_playing::FakeMedia,
    t0: std::time::Instant,
) -> usize {
    use lumap_sources::live_input::now_playing::MediaReading;
    let mut hits = 0;
    let mut was = 0.0;
    for k in 0..241u32 {
        let peak = if k > 0 && k % 30 == 0 { 0.8 } else { 0.1 };
        reader.set(MediaReading {
            peak,
            ..MediaReading::default()
        });
        e.hear_music(t0 + std::time::Duration::from_secs_f64(f64::from(k) / 60.0));
        let hit = e.sources.audio_pulse().beat_hit;
        if hit > was + 0.5 {
            hits += 1;
        }
        was = hit;
    }
    hits
}

#[test]
fn music_from_other_apps_moves_the_looks_with_no_widget_only_while_the_switch_is_on() {
    use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};
    use std::sync::Arc;
    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let reader = Arc::new(FakeMedia::new(MediaReading::default()));
    let t0 = std::time::Instant::now();
    let later = |s: u64| t0 + std::time::Duration::from_secs(s);
    // Off (the default): a meter left open is closed, and the looks hear nothing.
    e.sources
        .listen_outside_with(Box::new(Direct::new(reader.clone())));
    assert_eq!(outside_beats(&mut e, &reader, later(1)), 0);
    assert!(!e.sources.listens_outside(), "the reader closes while off");
    assert_eq!(e.sources.audio_pulse(), lumap_sources::AudioPulse::QUIET);

    // On, with no Now Playing widget anywhere: the meter alone beats the looks.
    // (The fake goes in first, so the switch keeps it rather than opening the system's.)
    e.sources
        .listen_outside_with(Box::new(Direct::new(reader.clone())));
    assert!(e.set_outside_music(true));
    assert!(!e.set_outside_music(true), "already on");
    let hits = outside_beats(&mut e, &reader, later(10));
    // A beat every half second for four seconds (and perhaps one as the music starts).
    assert!((7..=9).contains(&hits), "a beat every half second: {hits}");
    assert!(e.sources.listens_outside());

    // Off again: the reader closes on the next frame.
    assert!(e.set_outside_music(false));
    e.hear_music(later(20));
    assert!(!e.sources.listens_outside());
    assert!(e.undo(), "the switch is one undo step");
    assert!(e.project.outside_music);
}

#[test]
fn outside_system_sound_populates_real_bands_and_protected_notice() {
    use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
    use std::f64::consts::TAU;

    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let sound = FakeSystemSound::new(48_000);
    assert!(e.set_outside_music(true));
    e.sources.listen_outside_sound(Box::new(sound.clone()));

    let kick: Vec<f32> = (0..2048)
        .map(|i| (0.7 * (TAU * 70.0 * f64::from(i) / 48_000.0).sin()) as f32)
        .collect();
    sound.push(&kick, SoundState::Playing);
    let now = std::time::Instant::now();
    e.hear_music(now);
    assert!(e.last_outside.bands.is_some());
    assert_eq!(e.outside_music_notice(), None);

    sound.set_state(SoundState::Refused);
    e.hear_music(now + std::time::Duration::from_millis(20));
    assert_eq!(
        e.outside_music_notice(),
        Some(lumap_sources::now_playing::PROTECTED_STREAM_NOTICE)
    );
}

#[test]
fn music_from_other_apps_never_beats_the_looks_faster_than_three_a_second() {
    use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
    use std::f64::consts::TAU;

    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let sound = FakeSystemSound::new(48_000);
    assert!(e.set_outside_music(true));
    e.sources.listen_outside_sound(Box::new(sound.clone()));

    let t0 = std::time::Instant::now();
    let mut since_kick = 0.0_f64;
    let mut was = 0.0;
    let mut hits = Vec::new();
    for k in 0..1200u32 {
        let period = 60.0 / if k < 600 { 179.0 } else { 128.0 };
        let chunk: Vec<f32> = (0..800)
            .map(|_| {
                let kick = 0.8 * (TAU * 60.0 * since_kick).sin() * (-since_kick / 0.06).exp();
                let hum = 0.02 * (TAU * 220.0 * since_kick).sin();
                since_kick += 1.0 / 48_000.0;
                if since_kick >= period {
                    since_kick -= period;
                }
                (kick + hum) as f32
            })
            .collect();
        sound.push(&chunk, SoundState::Playing);
        let secs = f64::from(k) / 60.0;
        e.hear_music(t0 + std::time::Duration::from_secs_f64(secs));
        let hit = e.sources.audio_pulse().beat_hit;
        if hit > was + 1e-4 {
            hits.push(secs);
        }
        was = hit;
    }
    assert!(hits.len() >= 15, "the ear found the beat: {hits:?}");
    for pair in hits.windows(2) {
        assert!(
            pair[1] - pair[0] >= crate::pulse::BEAT_GAP_LEAST - 1e-5,
            "{hits:?}"
        );
    }
}

#[test]
fn white_balance_subtracts_ambient_black_and_masks_to_lit_footprint() {
    let dir = tempfile::tempdir().unwrap();
    let (w, h) = (24u32, 24u32);
    let mut corr = lumap_vision::correspondence::Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: vec![[f32::NAN; 2]; (w * h) as usize],
        confidence: vec![255; (w * h) as usize],
        band: Vec::new(),
    };
    for y in 0..h {
        for x in 0..w {
            corr.proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
    }
    let black = lumap_vision::Gray::from_fn(w, h, |_, _| 80);
    let white = lumap_vision::Gray::from_fn(w, h, |x, _| if x >= w / 2 { 210 } else { 80 });
    let photo = lumap_vision::Rgba::from_fn(w, h, |x, _| {
        if x >= w / 2 {
            [140, 210, 140, 255]
        } else {
            [240, 40, 40, 255]
        }
    });
    let scan = crate::scan::ScanData::build(
        "left",
        dir.path().to_path_buf(),
        "",
        corr,
        white,
        black,
        &photo,
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 0.7,
            bits_x: 5,
            bits_y: 5,
        },
    );
    let gain_from_scan = measure_white_balance_gain_from_scan(&scan).unwrap();
    assert!((gain_from_scan[0] - 1.0).abs() < 1e-9);
    assert!((gain_from_scan[2] - 1.0).abs() < 1e-9);
    let right_only = lumap_vision::Rgba::from_fn(12, 12, |_, _| [140, 210, 140, 255]);
    let gain_unsubtracted = measure_white_balance_gain(&right_only).unwrap();
    assert!(
        gain_from_scan[1] < gain_unsubtracted[1],
        "expected ambient subtraction to lower green gain ({} < {})",
        gain_from_scan[1],
        gain_unsubtracted[1]
    );
}

#[test]
fn slow_source_leaves_other_sources_on_time_and_poll_sources_under_1ms() {
    use lumap_sources::{Frame, FrameSource};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct Sleepy(Arc<AtomicU32>, std::sync::mpsc::Receiver<()>);
    impl FrameSource for Sleepy {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            std::thread::sleep(Duration::from_millis(300));
            let _ = self.1.recv_timeout(Duration::from_secs(5));
            let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
            Some(Arc::new(Frame::solid(2, 2, [(n & 0xff) as u8, 0, 0, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    struct Fast(Arc<AtomicU32>);
    impl FrameSource for Fast {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
            Some(Arc::new(Frame::solid(2, 2, [0, (n & 0xff) as u8, 0, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let (release, wait) = std::sync::mpsc::channel();
    let sleepy_calls = Arc::new(AtomicU32::new(0));
    let fast_calls = Arc::new(AtomicU32::new(0));
    let s0 = e.project.surfaces[0].id.clone();
    let s1 = e.project.surfaces[1].id.clone();
    e.project.surface_mut(&s0).unwrap().source = "sleepy".into();
    e.project.surface_mut(&s1).unwrap().source = "fast".into();
    e.sources
        .insert("fast".into(), Box::new(Fast(Arc::clone(&fast_calls))));
    e.enable_content_thread();

    e.sources.set_time(0.0);
    e.poll_sources_now(false);
    fast_calls.store(0, Ordering::Relaxed);
    e.sources.insert(
        "sleepy".into(),
        Box::new(Sleepy(Arc::clone(&sleepy_calls), wait)),
    );

    let mut max_poll = Duration::ZERO;
    for i in 1..=6u32 {
        e.sources.set_time(f64::from(i) * 0.016);
        let started = Instant::now();
        e.poll_sources(false);
        max_poll = max_poll.max(started.elapsed());
        std::thread::sleep(Duration::from_millis(16));
    }
    assert!(
        max_poll < Duration::from_millis(1),
        "poll_sources(false) must stay under 1 ms, took {max_poll:?}"
    );
    e.poll_sources(false);
    assert!(
        fast_calls.load(Ordering::Relaxed) >= 4,
        "fast source must stay on time while sleepy sleeps 300ms: {}",
        fast_calls.load(Ordering::Relaxed)
    );
    assert!(e.sources.frame("fast").is_some());
    assert!(
        e.sources.frame("sleepy").is_none(),
        "sleepy source must not publish a frame before release"
    );
    assert!(release.send(()).is_ok(), "sleepy source still connected");
}

#[test]
fn set_param_syncs_live_sources_immediately() {
    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let src_id = "solid-live".to_string();
    e.project.sources.push(lumap_core::project::Source {
        id: src_id.clone(),
        kind: SourceKind::Solid {
            color: [1.0, 0.0, 0.0, 1.0],
        },
    });
    e.project.surfaces[0].source = src_id.clone();
    e.reload_sources();
    e.poll_sources_now(false);
    let before = e.sources.frame(&src_id).unwrap().clone();
    assert!(e.set_param(
        &format!("/source/{src_id}/color/g"),
        ParamValue::Number(1.0)
    ));
    e.poll_sources_now(false);
    let after = e.sources.frame(&src_id).unwrap().clone();
    assert_ne!(before.rgba, after.rgba);
}

#[test]
fn ambient_piece_layers_are_polled_when_visible() {
    use lumap_sources::{Frame, FrameSource};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    struct Counter(Arc<AtomicU32>);
    impl FrameSource for Counter {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Some(Arc::new(Frame::solid(2, 2, [10, 20, 30, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
        fn rests(&self) -> bool {
            true
        }
    }

    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let surf_id = e.project.surfaces[0].id.clone();
    let base_source_id = e.project.sources[0].id.clone();
    let layer_calls = Arc::new(AtomicU32::new(0));
    let hidden_calls = Arc::new(AtomicU32::new(0));
    e.sources.insert(
        "layer-live".into(),
        Box::new(Counter(Arc::clone(&layer_calls))),
    );
    e.sources.insert(
        "layer-hidden".into(),
        Box::new(Counter(Arc::clone(&hidden_calls))),
    );
    e.project.ambient.pieces.push(lumap_core::project::Piece {
        id: "layered".into(),
        surface: surf_id,
        source: base_source_id,
        opacity: 1.0,
        blend_mode: lumap_core::project::BlendMode::Normal,
        visible: true,
        hours: None,
        sound: None,
        backdrop: false,
        style_pack: None,
        layers: vec![
            lumap_core::project::PieceLayer {
                id: "l1".into(),
                source: "layer-live".into(),
                opacity: 1.0,
                blend_mode: lumap_core::project::BlendMode::Add,
                visible: true,
            },
            lumap_core::project::PieceLayer {
                id: "l2".into(),
                source: "layer-hidden".into(),
                opacity: 0.0,
                blend_mode: lumap_core::project::BlendMode::Add,
                visible: true,
            },
        ],
        zone: None,
        fit: lumap_core::project::Fit::default(),
        more_hours: Vec::new(),
        audio: lumap_core::piece_audio::PieceAudioConfig::default(),
        people_policy: None,
    });
    e.preview_hour = Some(12.0);
    // First poll draws every uncached source once; second poll rests hidden layers.
    e.poll_sources(false);
    let live_after_first = layer_calls.load(Ordering::Relaxed);
    let hidden_after_first = hidden_calls.load(Ordering::Relaxed);
    e.poll_sources(false);
    assert!(
        layer_calls.load(Ordering::Relaxed) > live_after_first,
        "visible ambient piece layer must keep polling"
    );
    assert_eq!(
        hidden_calls.load(Ordering::Relaxed),
        hidden_after_first,
        "hidden ambient piece layer must rest"
    );
}
