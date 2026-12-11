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
