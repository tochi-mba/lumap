use super::*;
use crate::live_input::now_playing::{Direct, FakeMedia, MediaReading, NoMedia, Track};
use crate::live_input::telemetry::FakeTelemetry;
use crate::widget::{
    compose, motion::Motion, render_widget_frame_live, widget_size, Around, WidgetLive,
    WidgetSource, WidgetTime,
};
use crate::FrameSource;
use lumap_core::project::{WidgetConfig, WidgetKind};
use std::sync::Arc;

fn track(title: &str, position: Option<f64>) -> TrackInfo {
    TrackInfo {
        title: title.into(),
        artist: String::new(),
        position,
        length: Some(200.0),
        playing: true,
        sampled: None,
    }
}

fn srgb_to_linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn pixel_luminance(px: &[u8]) -> f32 {
    let alpha = f32::from(px[3]) / 255.0;
    let luma = 0.2126 * srgb_to_linear(px[0])
        + 0.7152 * srgb_to_linear(px[1])
        + 0.0722 * srgb_to_linear(px[2]);
    luma * alpha
}

fn hue_spread_deg(frame: &crate::Frame) -> f32 {
    let mut hues = Vec::new();
    for px in frame.rgba.chunks_exact(4) {
        if px[3] < 40 {
            continue;
        }
        let rgb = [
            f32::from(px[0]) / 255.0,
            f32::from(px[1]) / 255.0,
            f32::from(px[2]) / 255.0,
        ];
        let (h, s, _) = rgb_to_hsl(rgb);
        if s > 0.3 {
            hues.push(h * 360.0);
        }
    }
    if hues.len() < 2 {
        return 0.0;
    }
    let mut best = 0.0_f32;
    for i in (0..hues.len()).step_by((hues.len() / 64).max(1)) {
        for j in (i + 1..hues.len()).step_by((hues.len() / 64).max(1)) {
            let d = (hues[i] - hues[j]).abs();
            let circ = d.min(360.0 - d);
            best = best.max(circ);
        }
    }
    best
}

#[test]
fn the_spectrum_is_read_between_bands() {
    let mut bands = [0.0; BANDS];
    bands[0] = 1.0;
    bands[BANDS - 1] = 0.5;
    assert!((band_at(&bands, 0.0) - 1.0).abs() < 1e-6);
    assert!((band_at(&bands, 1.0) - 0.5).abs() < 1e-6);
    assert!((band_at(&bands, 0.5 / 15.0) - 0.5).abs() < 1e-5);
    assert!(band_at(&bands, 0.5).abs() < 1e-6);
}

#[test]
fn the_scope_draws_the_bands_inside_its_margins_and_under_its_peak() {
    let time = WidgetTime::sample();
    let font = crate::banner::font();
    let plain = WidgetLive::sample();
    let mut low = [0.0; BANDS];
    low[..4].copy_from_slice(&[0.9, 0.8, 0.6, 0.3]);
    let mut high = [0.0; BANDS];
    high[11..].copy_from_slice(&[0.3, 0.6, 0.9, 0.7, 0.4]);
    for mode in ["radial", "oscilloscope"] {
        let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
        cfg.mode = mode.to_string();
        cfg.peak = 0.4;
        let (w, h) = widget_size(&cfg);
        let draw = |bands: Option<Bands>| {
            let live = WidgetLive {
                bands,
                ..plain.clone()
            };
            render_widget_frame_live(&cfg, w, h, &time, None, font.as_ref(), &live)
        };
        let (none, lows, highs) = (draw(None), draw(Some(low)), draw(Some(high)));
        assert_ne!(none.rgba, lows.rgba, "{mode}: the bands are drawn");
        assert_ne!(lows.rgba, highs.rgba, "{mode}: low and high music differ");
        for f in [&lows, &highs] {
            let brightest = f.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
            assert!(brightest <= 98, "{mode} lit to {brightest}");
            assert!(f.rgba.chunks_exact(4).filter(|p| p[3] > 0).count() > 50);
            for y in 0..h {
                for x in 0..w {
                    if x < 4 || x >= w - 4 || y < 4 || y >= h - 4 {
                        let a = f.rgba[((y * w + x) * 4 + 3) as usize];
                        assert!(a < 8, "{mode} lit ({x}, {y}): {a}");
                    }
                }
            }
        }
    }
}

#[test]
fn lyrics_follow_their_track_and_else_go_round_by_themselves() {
    let named = lyrics::parse_lrc("[ti:Glass Rooms]\n[00:01]One\n[00:05]Two");
    let ours = track("Glass Rooms", Some(42.0));
    assert!((lyric_clock(&named, Some(&ours), 3.0) - 42.0).abs() < 1e-9);
    // Another song plays: the words keep their own time, round and round (9 s long).
    let other = track("Something Else", Some(42.0));
    assert!((lyric_clock(&named, Some(&other), 12.0) - 3.0).abs() < 1e-9);
    // Unnamed words go with whatever plays.
    let plain = lyrics::parse_lrc("[00:01]One");
    assert!((lyric_clock(&plain, Some(&other), 3.0) - 42.0).abs() < 1e-9);
    assert!((lyric_clock(&plain, Some(&track("x", None)), 3.0) - 3.0).abs() < 1e-9);
    assert!(lyric_clock(&Lyrics::default(), None, 5.0).abs() < 1e-9);
    assert_eq!(lyric_file("", None), None);
    assert_eq!(lyric_file("no/such/song.lrc", None), None);
    // A share is not even looked at: finding that nothing answers would take seconds.
    let asked = std::time::Instant::now();
    assert_eq!(lyric_file(r"\\host.example.invalid\share", None), None);
    assert!(asked.elapsed() < std::time::Duration::from_millis(500));
}

#[test]
fn record_player_shows_song_from_media_session_and_nothing_playing_when_idle() {
    let font = crate::banner::font();
    let reading = MediaReading {
        track: Some(Track {
            title: "Midnight Echoes".into(),
            artist: "The Lights".into(),
            app: "Spotify".into(),
            playing: true,
            position_s: 45.0,
            length_s: 210.0,
            art: None,
        }),
        ..MediaReading::default()
    };
    let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
    cfg.mode = "vinyl".into();
    let mut src = WidgetSource::with_feeds(
        cfg.clone(),
        Box::new(Direct::new(Arc::new(FakeMedia::new(reading)))),
        Box::new(FakeTelemetry::default()),
    );
    let _ = src.frame(1.0);
    let time = WidgetTime::sample();
    let around = Around {
        time: &time,
        light: None,
        font: font.as_ref(),
        live: src.live(),
    };
    let scene = compose(&cfg, (448, 288), &around, &mut Motion::default());
    let labels: Vec<String> = scene.text_sizes().into_iter().map(|(s, _)| s).collect();
    assert!(
        labels.iter().any(|s| s == "Midnight Echoes"),
        "expected song title in {labels:?}"
    );
    assert!(
        labels.iter().all(|s| s != "Side A" && s != NOTHING_PLAYING),
        "unexpected placeholder label in {labels:?}"
    );

    let mut idle_src = WidgetSource::with_feeds(
        cfg.clone(),
        Box::new(Direct::new(Arc::new(NoMedia))),
        Box::new(FakeTelemetry::default()),
    );
    let f1 = idle_src.frame(1.0);
    let f2 = idle_src.frame(2.5);
    assert_eq!(f1, f2, "idle record must stand still");
    let idle_around = Around {
        time: &time,
        light: None,
        font: font.as_ref(),
        live: idle_src.live(),
    };
    let idle_scene = compose(&cfg, (448, 288), &idle_around, &mut Motion::default());
    let idle_labels: Vec<String> = idle_scene
        .text_sizes()
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    assert!(
        idle_labels.iter().any(|s| s == NOTHING_PLAYING),
        "expected Nothing playing in {idle_labels:?}"
    );
}

#[test]
fn long_track_title_truncates_with_ellipsis_and_scrolls_slowly() {
    let mono = |text: &str, size: f32| text.chars().count() as f32 * size * 0.5;
    let short = scroll_line(&mono, "Short Song", 120.0, 20.0, 10.0, 0.0);
    assert_eq!(short.1, "Short Song");

    let long = "An Extraordinarily Long Track Title That Scrolls Slowly";
    let (size, start) = scroll_line(&mono, long, 80.0, 20.0, 10.0, 0.0);
    assert!((size - 10.0).abs() < 1e-4);
    assert!(start.ends_with("..."), "{start:?}");
    assert!(mono(&start, size) <= 80.0 + 1e-3);

    let (_, mid) = scroll_line(&mono, long, 80.0, 20.0, 10.0, SCROLL_PAUSE_S + 3.0);
    assert_ne!(start, mid, "title should scroll as elapsed advances");
    assert!(mid.starts_with("..."), "{mid:?}");
    assert!(mono(&mid, size) <= 80.0 + 1e-3);
}

#[test]
fn scopes_are_flat_line_when_quiet_and_thick_multi_hue_when_playing() {
    let time = WidgetTime::sample();
    let font = crate::banner::font();
    let (w, h) = (1920_u32, 1080_u32);
    let scale = h.min(w) as f32 / 288.0;
    assert!(
        SCOPE_MIN_STROKE_UNITS * scale >= 14.0,
        "minimum 1080p line thickness should be >= 14 px"
    );
    let mut bands = [0.0; BANDS];
    for (i, b) in bands.iter_mut().enumerate() {
        *b = 0.25 + 0.65 * (i as f32 / (BANDS - 1) as f32).sin().abs();
    }
    let playing = WidgetLive {
        bands: Some(bands),
        ..WidgetLive::sample()
    };
    for mode in ["radial", "oscilloscope"] {
        let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
        cfg.mode = mode.to_string();
        let quiet = render_widget_frame_live(
            &cfg,
            448,
            288,
            &time,
            None,
            font.as_ref(),
            &WidgetLive::default(),
        );
        let mut min_y = 288_u32;
        let mut max_y = 0_u32;
        let mut lit = 0_usize;
        for (idx, px) in quiet.rgba.chunks_exact(4).enumerate() {
            if px[3] > 20 {
                let y = idx as u32 / 448;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                lit += 1;
            }
        }
        assert!(lit > 100, "{mode}: quiet state must draw a flat line");
        assert!(
            max_y.saturating_sub(min_y) <= 20,
            "{mode}: quiet state must stay flat (y span {min_y}..={max_y})"
        );

        let loud = render_widget_frame_live(&cfg, 640, 360, &time, None, font.as_ref(), &playing);
        assert!(
            hue_spread_deg(&loud) >= 60.0,
            "{mode}: expected multiple distinct hues, got {:.1} deg",
            hue_spread_deg(&loud)
        );
        let has_full_white = loud
            .rgba
            .chunks_exact(4)
            .any(|p| p[3] > 200 && p[0] >= 250 && p[1] >= 250 && p[2] >= 250);
        assert!(!has_full_white, "{mode}: no bar may render full white");
    }
}

#[test]
fn scopes_pass_flash_safety_test_with_fast_beat() {
    let font = crate::banner::font();
    let (w, h) = (160_u32, 90_u32);
    let total_px = (w * h) as f32;
    for mode in ["radial", "oscilloscope", "vinyl"] {
        let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
        cfg.mode = mode.to_string();
        let mut lumas: Vec<Vec<f32>> = Vec::with_capacity(60);
        for i in 0..60 {
            // Simulate an aggressive 6 Hz alternating beat pulse.
            let hit = if (i / 2) % 2 == 0 { 1.0 } else { 0.0 };
            let mut bands = [0.0; BANDS];
            bands.fill(0.15 + 0.75 * hit);
            let live = WidgetLive {
                pulse: crate::AudioPulse {
                    env: 0.15 + 0.85 * hit,
                    bass: 0.10 + 0.90 * hit,
                    beat_phase: (i as f32 * 0.2).fract(),
                    beat_hit: hit,
                },
                bands: Some(bands),
                ..WidgetLive::sample()
            };
            let time = WidgetTime {
                elapsed: f64::from(i) / 30.0,
                ..WidgetTime::sample()
            };
            let frame = render_widget_frame_live(&cfg, w, h, &time, None, font.as_ref(), &live);
            lumas.push(frame.rgba.chunks_exact(4).map(pixel_luminance).collect());
        }
        // Count general flash transitions (>0.10 luma swing across >=25% of widget area).
        let mut transition_times: Vec<usize> = Vec::new();
        let mut prev_dir: i8 = 0;
        for i in 1..lumas.len() {
            let mut ups = 0_usize;
            let mut downs = 0_usize;
            for (a, b) in lumas[i - 1].iter().zip(&lumas[i]) {
                let diff = b - a;
                let darker = a.min(*b);
                if diff.abs() >= 0.10 && darker < 0.80 {
                    if diff > 0.0 {
                        ups += 1;
                    } else {
                        downs += 1;
                    }
                }
            }
            let dir = if ups as f32 / total_px >= 0.25 {
                1
            } else if downs as f32 / total_px >= 0.25 {
                -1
            } else {
                0
            };
            if dir != 0 && dir != prev_dir {
                prev_dir = dir;
                transition_times.push(i);
            }
        }
        for win_start in 0..30 {
            let in_sec = transition_times
                .iter()
                .filter(|&&t| t >= win_start && t < win_start + 30)
                .count();
            let flashes = in_sec / 2;
            assert!(
                flashes <= 3,
                "{mode}: {flashes} general flashes in 1 s window exceeds WCAG 3/s limit"
            );
        }
    }
}

#[test]
fn kinetic_lyrics_travel_and_highlight_active_line() {
    let font = crate::banner::font();
    let mut cfg = WidgetConfig::preset(WidgetKind::KineticType);
    cfg.text = "[00:00.00]First line\n[00:04.00]Second active line\n[00:08.00]Third line".into();
    let live = WidgetLive::default();
    let scene_at = |elapsed: f64| {
        let time = WidgetTime {
            elapsed,
            ..WidgetTime::sample()
        };
        let around = Around {
            time: &time,
            light: None,
            font: font.as_ref(),
            live: &live,
        };
        compose(&cfg, (640, 360), &around, &mut Motion::default())
    };
    let early = scene_at(4.02).text_sizes();
    let settled = scene_at(4.60).text_sizes();
    let size_of = |items: &[(String, f32)], needle: &str| {
        items
            .iter()
            .find(|(s, _)| s.contains(needle))
            .map(|(_, sz)| *sz)
    };
    let active_sz = size_of(&settled, "Second").unwrap_or(0.0);
    let prev_sz = size_of(&settled, "First").unwrap_or(0.0);
    let next_sz = size_of(&settled, "Third").unwrap_or(0.0);
    assert!(
        active_sz > prev_sz && active_sz > next_sz,
        "active line should stand out larger: active={active_sz}, prev={prev_sz}, next={next_sz}"
    );
    let frame_early = render_widget_frame_live(
        &cfg,
        640,
        360,
        &WidgetTime {
            elapsed: 4.02,
            ..WidgetTime::sample()
        },
        None,
        font.as_ref(),
        &live,
    );
    let frame_settled = render_widget_frame_live(
        &cfg,
        640,
        360,
        &WidgetTime {
            elapsed: 4.60,
            ..WidgetTime::sample()
        },
        None,
        font.as_ref(),
        &live,
    );
    assert_ne!(frame_early.rgba, frame_settled.rgba);
    assert!(size_of(&early, "Second").is_some());
}
