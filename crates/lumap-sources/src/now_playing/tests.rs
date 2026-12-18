#![allow(clippy::unwrap_used)]

use super::*;
use crate::live_input::now_playing::{AlbumArt, Direct, FakeMedia, MediaReading, Track, Volume};
use lumap_core::project::NowPlayingStyle;
use std::sync::Arc;

fn sample_reading(playing: bool, muted: bool) -> MediaReading {
    MediaReading {
        track: Some(Track {
            title: "Starlight Nocturne (Ambient Edit)".into(),
            artist: "Maison Lumiere".into(),
            app: "Spotify".into(),
            playing,
            position_s: 64.0,
            length_s: 210.0,
            art: Some(Arc::new(AlbumArt {
                width: 4,
                height: 4,
                rgba: [220, 175, 95, 255].repeat(16),
            })),
        }),
        volume: Some(Volume { percent: 72, muted }),
        peak: if playing { 0.45 } else { 0.0 },
        sampled_at: None,
    }
}

#[test]
fn peak_drives_visualizer_energy_even_without_track_metadata() {
    let fake = Arc::new(FakeMedia::new(MediaReading {
        track: None,
        volume: Some(Volume {
            percent: 80,
            muted: false,
        }),
        peak: 0.0,
        sampled_at: None,
    }));
    let mut src = NowPlayingSource::with_feed(
        NowPlaying {
            show_art: false,
            show_volume: false,
            show_progress: false,
            ..NowPlaying::default()
        },
        Box::new(Direct::new(fake.clone())),
    );
    let silent = src.frame(1.0).unwrap();
    fake.set(MediaReading {
        track: None,
        volume: Some(Volume {
            percent: 80,
            muted: false,
        }),
        peak: 0.85,
        sampled_at: None,
    });
    let loud = src.frame(1.5).unwrap();
    let sum = |f: &Frame| -> u64 { f.rgba.chunks_exact(4).map(|p| u64::from(p[3])).sum() };
    assert!(sum(&loud) > sum(&silent));
}

#[test]
fn all_styles_render_under_peak_cap_and_respond_to_configure() {
    let fake = Arc::new(FakeMedia::new(sample_reading(true, false)));
    let mut src =
        NowPlayingSource::with_feed(NowPlaying::default(), Box::new(Direct::new(fake.clone())));
    assert!(src.is_live() && src.rests());

    for style in NowPlayingStyle::ALL {
        src.configure(&SourceKind::NowPlaying(NowPlaying {
            style,
            peak: 0.55,
            color: Some([0.4, 0.8, 1.0, 1.0]),
            ..NowPlaying::default()
        }));
        let f = src.frame(1.25).unwrap();
        assert!(f.is_consistent());
        let max_alpha = f.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
        assert!(max_alpha <= (0.55_f32 * 255.0).ceil() as u8 + 1);
        assert!(f.rgba.chunks_exact(4).any(|p| p[3] > 60));
    }

    fake.set(sample_reading(false, true));
    let paused = src.frame(1.5).unwrap();
    fake.set(MediaReading::default());
    src.configure(&SourceKind::NowPlaying(NowPlaying {
        show_art: false,
        show_visualizer: false,
        show_progress: false,
        show_volume: false,
        ..NowPlaying::default()
    }));
    let bare = src.frame(1.75).unwrap();
    assert_ne!(paused.rgba, bare.rgba);
}

#[test]
fn extreme_aspect_ratios_and_nan_render_cleanly() {
    assert_eq!(size(f32::NAN, SHORT_SIDE), size(1.5, SHORT_SIDE));
    for wide in [0.4, 4.0] {
        let fake = Arc::new(FakeMedia::new(sample_reading(true, false)));
        let mut src = NowPlayingSource::with_feed(
            NowPlaying {
                wide,
                ..NowPlaying::default()
            },
            Box::new(Direct::new(fake)),
        );
        let f = src.frame(1.0).unwrap();
        assert!(f.is_consistent());
        assert_eq!((f.width, f.height), size(wide, SHORT_SIDE));
    }
}

fn with_art(rgba: [u8; 4]) -> MediaReading {
    let mut r = sample_reading(false, false);
    if let Some(tr) = r.track.as_mut() {
        tr.art = Some(Arc::new(AlbumArt {
            width: 4,
            height: 4,
            rgba: rgba.repeat(16),
        }));
    }
    r
}

#[test]
fn new_album_art_of_the_same_size_is_drawn_not_the_cached_one() {
    let fake = Arc::new(FakeMedia::new(with_art([230, 40, 40, 255])));
    let mut src =
        NowPlayingSource::with_feed(NowPlaying::default(), Box::new(Direct::new(fake.clone())));
    let red = src.frame(1.0).unwrap();
    // A different picture of the same size, and the old one dropped, so a new allocation may
    // land where the old one was.
    fake.set(with_art([40, 40, 230, 255]));
    let blue = src.frame(1.0).unwrap();
    assert_ne!(red.rgba, blue.rgba);
    let sum =
        |f: &Frame, ch: usize| -> u64 { f.rgba.chunks_exact(4).map(|p| u64::from(p[ch])).sum() };
    assert!(sum(&blue, 2) > sum(&red, 2));
}

#[test]
fn long_titles_render_at_every_shape() {
    for wide in [0.4, 1.0, 1.5, 2.5, 4.0] {
        let mut reading = sample_reading(true, false);
        if let Some(tr) = reading.track.as_mut() {
            tr.title = "An Extremely Long Track Title That Cannot Possibly Fit ".repeat(4);
            tr.app = "A Media Player With A Very Long Name".into();
        }
        let fake = Arc::new(FakeMedia::new(reading));
        let mut src = NowPlayingSource::with_feed(
            NowPlaying {
                wide,
                ..NowPlaying::default()
            },
            Box::new(Direct::new(fake)),
        );
        let f = src.frame(1.0).unwrap();
        assert!(f.is_consistent());
        assert!(f.rgba.chunks_exact(4).any(|p| p[3] > 60), "{wide}");
    }
}

#[test]
fn the_os_peak_reaches_the_beat_bus_only_while_the_panel_is_drawn() {
    let fake = Arc::new(FakeMedia::new(sample_reading(true, false)));
    let mut src =
        NowPlayingSource::with_feed(NowPlaying::default(), Box::new(Direct::new(fake.clone())));
    assert_eq!(
        src.outside_peak(),
        None,
        "nothing read before the first frame"
    );
    src.frame(1.0).unwrap();
    let peak = src.outside_peak().unwrap();
    assert!((peak - 0.45).abs() < 1e-6, "{peak}");
    src.rest(2.0);
    assert_eq!(
        src.outside_peak(),
        None,
        "a resting panel's reading goes stale"
    );
    fake.set(sample_reading(true, true));
    src.frame(3.0).unwrap();
    assert_eq!(src.outside_peak(), None, "a muted speaker plays nothing");
}

#[test]
fn the_outside_meter_reads_only_while_open_and_says_nothing_when_muted() {
    let mut meter = OutsideMeter::default();
    assert!(!meter.is_open());
    assert_eq!(meter.read(), None, "closed: nothing is read");
    let reader = Arc::new(FakeMedia::new(MediaReading {
        peak: 0.6,
        ..MediaReading::default()
    }));
    meter.open_with(Box::new(Direct::new(reader.clone())));
    assert!(meter.is_open());
    // Opening again keeps the feed it has.
    meter.set_open(true);
    assert!((meter.read().unwrap() - 0.6).abs() < 1e-6);
    reader.set(MediaReading {
        peak: f32::NAN,
        ..MediaReading::default()
    });
    assert_eq!(meter.read(), Some(0.0), "a broken reading is silence");
    reader.set(sample_reading(true, true));
    assert_eq!(meter.read(), None, "a muted speaker plays nothing");
    meter.set_open(false);
    assert!(!meter.is_open());
    assert_eq!(meter.read(), None);
    assert_eq!(
        outside_level(&MediaReading {
            peak: 3.0,
            ..MediaReading::default()
        }),
        Some(1.0)
    );
}

#[test]
fn outside_meter_reads_live_bands_and_flags_protected_streams() {
    use crate::live_input::system_sound::{FakeSystemSound, SoundState};
    use std::f64::consts::TAU;
    use std::time::{Duration, Instant};

    let fake_sound = FakeSystemSound::new(48_000);
    let fake_media = Arc::new(FakeMedia::new(MediaReading {
        peak: 0.0,
        sampled_at: Some(Instant::now()),
        ..MediaReading::default()
    }));
    let mut meter = OutsideMeter::default();
    meter.open_sound_with_feed(
        Box::new(fake_sound.clone()),
        Box::new(Direct::new(fake_media.clone())),
    );

    // Feed a low kick tone and verify low bands light while high bands stay quiet.
    let kick: Vec<f32> = (0..2048)
        .map(|i| (0.7 * (TAU * 70.0 * f64::from(i) / 48_000.0).sin()) as f32)
        .collect();
    fake_sound.push(&kick, SoundState::Playing);
    let detail = meter.read_detail();
    let bands = detail
        .bands
        .unwrap_or_else(|| panic!("live bands from system sound"));
    assert!(bands[0..4].iter().copied().fold(0.0, f32::max) > 0.6);
    assert!(bands[11..16].iter().copied().fold(0.0, f32::max) < 0.05);
    assert_eq!(meter.notice(), None);

    // Refused stream surfaces the protected-stream notice and falls back to the old meter.
    fake_media.set(MediaReading {
        peak: 0.55,
        sampled_at: Some(Instant::now()),
        ..MediaReading::default()
    });
    fake_sound.set_state(SoundState::Refused);
    let refused = meter.read_detail();
    assert_eq!(refused.notice(), Some(PROTECTED_STREAM_NOTICE));
    assert!((refused.level.unwrap() - 0.55).abs() < 1e-6);

    // ProtectedDetector also triggers after >= 0.5 s of silent samples while the old meter moves.
    let mut detector = ProtectedDetector::default();
    let t0 = Instant::now();
    assert!(!detector.update(SoundState::Silent, Some(0.4), false, t0));
    assert!(detector.update(
        SoundState::Silent,
        Some(0.4),
        false,
        t0 + Duration::from_millis(550)
    ));
    assert!(!detector.update(
        SoundState::Silent,
        Some(0.4),
        true,
        t0 + Duration::from_millis(600)
    ));
}

#[test]
fn now_playing_visualizer_separates_low_and_high_bands() {
    let fake = Arc::new(FakeMedia::new(MediaReading::default()));
    let mut src = NowPlayingSource::with_feed(
        NowPlaying {
            show_art: false,
            show_volume: false,
            show_progress: false,
            show_visualizer: true,
            ..NowPlaying::default()
        },
        Box::new(Direct::new(fake)),
    );
    let mut low = [0.0; crate::bands::BANDS];
    low[0] = 0.95;
    low[1] = 0.85;
    src.set_audio_bands(Some(low));
    let low_frame = src.frame(1.0).unwrap();

    let mut high = [0.0; crate::bands::BANDS];
    high[14] = 0.95;
    high[15] = 0.85;
    src.set_audio_bands(Some(high));
    let high_frame = src.frame(2.0).unwrap();
    assert_ne!(low_frame.rgba, high_frame.rgba);
}
