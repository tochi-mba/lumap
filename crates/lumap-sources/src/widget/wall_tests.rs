//! Widgets on a wall: drawn at the shape of their surface, painted again only where something
//! is different, moving while something changes and then at rest.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::timepiece::FixedClock;
use crate::{FrameSource, ShownPlace, SourceSet};
use lumap_core::project::{demo_project, Project, Source, SourceKind};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::Vec2;

fn held(cfg: WidgetConfig) -> WidgetSource {
    WidgetSource::with_clock(cfg, Box::new(FixedClock(36_000.0)))
}

/// A show with `kind` as its source `w`, on one surface `w` by `h` of its output.
fn show(kind: SourceKind, w: f64, h: f64) -> Project {
    let mut p = demo_project();
    let mut s = p.surfaces[0].clone();
    s.source = "w".into();
    p.sources = vec![Source {
        id: "w".into(),
        kind,
    }];
    s.crop = lumap_core::project::Crop::default();
    s.source_quad = None;
    p.surfaces = vec![s];
    resize(&mut p, w, h);
    p
}

fn resize(p: &mut Project, w: f64, h: f64) {
    p.surfaces[0].warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ],
    });
}

fn size_of(set: &mut SourceSet, p: &Project, t: f64) -> (f64, f64) {
    set.sync(p);
    set.set_time(t);
    set.poll_now();
    let f = set.frame("w").unwrap();
    (f64::from(f.width), f64::from(f.height))
}

#[test]
fn a_widget_and_a_clock_take_the_shape_of_their_surface_and_follow_a_corner() {
    let clock = SourceKind::Clock {
        face: lumap_core::project::ClockFace::Analog,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.2,
        wide: false,
    };
    let note = SourceKind::Widget(WidgetConfig::preset(WidgetKind::MessageBoard));
    for kind in [note, clock] {
        let mut p = show(kind, 0.8, 0.3);
        let out = p.output(&p.surfaces[0].output).unwrap();
        let (ow, oh) = (f64::from(out.width), f64::from(out.height));
        let (mut set, _) = SourceSet::open(&p, std::path::Path::new("."));
        // The clock may wait a moment for the time zone (slow PowerShell startup on Windows).
        for _ in 0..500 {
            set.poll_now();
            if set.frame("w").is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            set.frame("w").is_some(),
            "source frame did not become ready within 10 s"
        );
        let (w, h) = size_of(&mut set, &p, 0.5);
        let shape = 0.8 * ow / (0.3 * oh);
        assert!((w / h / shape - 1.0).abs() < 0.02, "{w} x {h} for {shape}");
        assert!(h >= 0.3 * oh - 1.0, "as sharp as its surface: {h}");
        // A corner is dragged: a door now.
        resize(&mut p, 0.2, 0.9);
        let (w, h) = size_of(&mut set, &p, 0.6);
        let shape = 0.2 * ow / (0.9 * oh);
        assert!((w / h / shape - 1.0).abs() < 0.02, "{w} x {h} for {shape}");
    }
}

#[test]
fn every_widget_fills_a_wall_a_door_a_square_and_a_strip_and_stays_inside() {
    let font = crate::banner::font();
    let live = WidgetLive::sample();
    for kind in WidgetKind::ALL {
        let cfg = samples::at_work(&WidgetConfig::preset(kind));
        for (w, h) in [(640, 360), (270, 600), (360, 360), (1600, 200)] {
            let f = render_widget_frame_live(
                &cfg,
                w,
                h,
                &WidgetTime::sample(),
                None,
                font.as_ref(),
                &live,
            );
            let mut lit = [w, h, 0, 0];
            for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                if p[3] > 24 {
                    let (x, y) = (i as u32 % w, i as u32 / w);
                    lit = [lit[0].min(x), lit[1].min(y), lit[2].max(x), lit[3].max(y)];
                }
            }
            let short = w.min(h);
            assert!(
                (lit[2] - lit[0]).min(lit[3] - lit[1]) * 10 >= short * 3,
                "{kind:?} on {w}x{h} lights {lit:?}"
            );
            assert!(
                lit[0] >= 4 && lit[1] >= 4 && lit[2] <= w - 4 && lit[3] <= h - 4,
                "{kind:?} on {w}x{h} runs to {lit:?}"
            );
        }
    }
}

#[test]
fn a_picture_painted_in_parts_is_the_one_painted_whole() {
    let font = crate::banner::font();
    let place = ShownPlace {
        aspect: 1.5,
        short: 360.0,
    };
    for kind in WidgetKind::ALL {
        let cfg = samples::at_work(&WidgetConfig::preset(kind));
        if matches!(kind, WidgetKind::AudioScope | WidgetKind::SystemHud) {
            continue; // They read the world, which a fresh picture knows nothing of.
        }
        let mut src = held(cfg.clone());
        src.set_shown_place(Some(place));
        // Three seconds, some of it in the middle of a change; then at rest.
        for t in [0.0, 1.0, 1.1, 1.2, 2.0, 2.02, 2.1, 3.0, 3.1] {
            src.frame(t).unwrap();
        }
        let t = 3.9;
        let shown = src.frame(t).unwrap();
        let time = WidgetTime {
            elapsed: t,
            timer: src.timer(),
            unix: crate::timepiece::FIXED_DATE_UNIX,
            utc_offset: 0,
            place: None,
        };
        let (w, h) = place.picture();
        let whole = render_widget_frame(&cfg, w, h, &time, None, font.as_ref());
        assert_eq!(shown.rgba, whole.rgba, "{kind:?}");
    }
}

#[test]
fn a_new_note_gives_way_smoothly_and_then_the_wall_rests() {
    let mut cfg = WidgetConfig::preset(WidgetKind::MessageBoard);
    cfg.text = "Back at six".into();
    let mut src = held(cfg.clone());
    let first = src.frame(1.0).unwrap();
    assert!(
        Arc::ptr_eq(&first, &src.frame(2.5).unwrap()),
        "nothing is painted at rest"
    );
    cfg.text = "Dinner is ready".into();
    src.configure(&SourceKind::Widget(cfg));
    let mut seen = vec![first];
    for i in 0..60 {
        let f = src.frame(3.0 + f64::from(i) / 60.0).unwrap();
        if !Arc::ptr_eq(seen.last().unwrap(), &f) {
            seen.push(f);
        }
    }
    let moved = seen.len() - 1;
    assert!(
        (8..=16).contains(&moved),
        "about 0.4 s at 30 a second: {moved}"
    );
    let last = seen.last().unwrap();
    assert!(Arc::ptr_eq(last, &src.frame(9.0).unwrap()));
}

#[test]
fn a_timer_that_ends_blooms_and_one_started_again_does_not() {
    let mut cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    cfg.minutes = 1;
    let mut src = held(cfg.clone());
    // Just into the break, and a second later when the bloom is under way.
    for t in 0..60 {
        src.frame(f64::from(t)).unwrap();
    }
    let light = |f: &Frame| f.rgba.chunks_exact(4).map(|p| u64::from(p[3])).sum::<u64>();
    src.frame(60.0).unwrap();
    let blooming = light(&src.frame(60.6).unwrap());
    let after = light(&src.frame(62.6).unwrap());
    assert!(blooming > after + after / 50, "{blooming} then {after}");
    cfg.reset += 1;
    src.configure(&SourceKind::Widget(cfg));
    src.frame(63.0).unwrap();
    let again = light(&src.frame(63.5).unwrap());
    let still = light(&src.frame(65.5).unwrap());
    assert!(again.abs_diff(still) < still / 50, "{again} then {still}");
}

#[test]
fn a_new_widget_says_nothing_it_was_not_told() {
    let font = crate::banner::font();
    for kind in [
        WidgetKind::PhotoFrame,
        WidgetKind::TodoList,
        WidgetKind::MessageBoard,
        WidgetKind::WeatherLocal,
        WidgetKind::DayAgenda,
        WidgetKind::StatusTiles,
        WidgetKind::KineticType,
        WidgetKind::HabitGrid,
    ] {
        let cfg = WidgetConfig::preset(kind);
        let time = WidgetTime::sample();
        let with = render_widget_frame(&cfg, 448, 288, &time, None, font.as_ref());
        let without = render_widget_frame(&cfg, 448, 288, &time, None, None);
        assert_eq!(with, without, "{kind:?} writes a word");
        assert!(with.rgba.chunks_exact(4).any(|p| p[3] > 40), "{kind:?}");
    }
    // A show saved with the words that used to stand in for photos does not show them either.
    let mut old = WidgetConfig::preset(WidgetKind::PhotoFrame);
    old.text = "Choose a folder of photos in the inspector".into();
    let time = WidgetTime::sample();
    assert_eq!(
        render_widget_frame(&old, 448, 288, &time, None, font.as_ref()),
        render_widget_frame(&old, 448, 288, &time, None, None)
    );
}

#[test]
fn a_heading_and_a_frame_are_drawn_only_when_asked_for() {
    let time = WidgetTime::sample();
    let font = crate::banner::font();
    let draw = |cfg: &WidgetConfig| render_widget_frame(cfg, 448, 288, &time, None, font.as_ref());
    let bare = WidgetConfig::preset(WidgetKind::MoonSun);
    let mut titled = bare.clone();
    titled.title = "Tonight".into();
    let mut framed = bare.clone();
    framed.style = WidgetStyle::Card;
    assert_ne!(draw(&bare), draw(&titled));
    assert_ne!(draw(&bare), draw(&framed));
    // The brackets stand at the corners, where a bare widget is dark.
    let corner = |f: &Frame| f.rgba[((10 * 448 + 20) * 4 + 3) as usize];
    assert!(corner(&draw(&framed)) > 60 && corner(&draw(&bare)) == 0);
}

#[test]
fn still_layer_paints_once_and_reuses_cache_when_unchanged() {
    let font = crate::banner::font();
    let cfg = samples::at_work(&WidgetConfig::preset(WidgetKind::QuoteOfDay));
    let time = WidgetTime::sample();
    let live = WidgetLive::default();
    let around = Around {
        time: &time,
        light: None,
        font: font.as_ref(),
        live: &live,
    };
    let size = (448, 288);
    let mut stage = Stage::default();
    let mut motion = Motion::default();
    let s1 = compose(&cfg, size, &around, &mut motion);
    let f1 = stage.paint(s1, size, font.as_ref(), peak_of(&cfg), (0, 0));
    assert!(stage.painted() > 0, "first paint renders the still layer");

    let s2 = compose(&cfg, size, &around, &mut motion);
    let f2 = stage.paint(s2, size, font.as_ref(), peak_of(&cfg), (0, 0));
    assert_eq!(stage.painted(), 0, "unchanged scene repaints zero tiles");
    assert!(Arc::ptr_eq(&f1, &f2), "unchanged frame reuses cached Arc");

    // Drifting shifts the cached layer without repainting scene tiles.
    let s3 = compose(&cfg, size, &around, &mut motion);
    let f3 = stage.paint(s3, size, font.as_ref(), peak_of(&cfg), (2, 1));
    assert_eq!(stage.painted(), 0, "drift alone does not repaint tiles");
    assert!(
        !Arc::ptr_eq(&f2, &f3),
        "shifted output produces a new frame"
    );
}

#[test]
fn color_limiter_preserves_hue_across_peaks_and_overdraw() {
    let draw_over = |peak: f32| {
        let mut scene = Scene::new(64, 64);
        let ink = Ink::new([1.0, 0.5, 0.1], 1.0);
        for _ in 0..4 {
            scene.disc(144.0, 144.0, 40.0, ink);
        }
        Stage::default().paint(scene, (64, 64), None, peak, (0, 0))
    };
    let full = draw_over(1.0);
    let dim = draw_over(0.4);
    let idx = (32 * 64 + 32) * 4;
    let (p_full, p_dim) = (&full.rgba[idx..idx + 4], &dim.rgba[idx..idx + 4]);
    assert_eq!(&p_full[..3], &[255, 128, 26]);
    assert_eq!(&p_dim[..3], &p_full[..3], "peak cap keeps exact hue RGB");
    assert!(p_dim[3] <= (0.4_f32 * 255.0).ceil() as u8);
    assert!(p_dim[3] < p_full[3], "lower peak strictly lowers alpha");

    let mut cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    cfg.color = [1.0, 0.5, 0.1, 1.0];
    let time = WidgetTime::sample();
    let f_full = render_widget_frame(&cfg, 448, 288, &time, None, None);
    cfg.peak = 0.4;
    let f_dim = render_widget_frame(&cfg, 448, 288, &time, None, None);
    let (best_i, _) = f_full
        .rgba
        .chunks_exact(4)
        .enumerate()
        .max_by_key(|(_, p)| u16::from(p[3]) * 4 + u16::from(p[0]))
        .unwrap();
    let a = &f_full.rgba[best_i * 4..best_i * 4 + 4];
    let b = &f_dim.rgba[best_i * 4..best_i * 4 + 4];
    assert!(a[3] > b[3] && b[3] <= 98, "{a:?} vs {b:?}");
    for c in 0..3 {
        assert!(
            a[c].abs_diff(b[c]) <= 1,
            "channel {c} drifted: {a:?} vs {b:?}"
        );
    }
}

#[test]
fn missing_glyphs_draw_no_box_and_report_inspector_notice() {
    let font = crate::banner::font();
    let time = WidgetTime::sample();
    let mut plain = WidgetConfig::preset(WidgetKind::MessageBoard);
    plain.text = "Hello!".into();
    let mut with_missing = plain.clone();
    with_missing.text = "Hello\u{4f60}!".into();
    let a = render_widget_frame(&plain, 448, 288, &time, None, font.as_ref());
    let b = render_widget_frame(&with_missing, 448, 288, &time, None, font.as_ref());
    assert_eq!(a.rgba, b.rgba, "missing glyph draws no box and no gap");
    let notice = layout::missing_letters_notice(&letters_left_out(&with_missing));
    assert_eq!(
        notice.as_deref(),
        Some(
            "The wall cannot draw these letters: U+4F60. They are left out. Pick another font \
             or change the words."
        )
    );
    assert_eq!(
        layout::missing_letters_notice(&letters_left_out(&plain)),
        None
    );
}

#[test]
fn every_widget_respects_text_size_floor_on_wide_tall_and_square() {
    let font = crate::banner::font();
    let live = WidgetLive::sample();
    let time = WidgetTime::sample();
    let around = Around {
        time: &time,
        light: None,
        font: font.as_ref(),
        live: &live,
    };
    for kind in WidgetKind::ALL {
        let cfg = samples::at_work(&WidgetConfig::preset(kind));
        for (w, h) in [(640, 360), (270, 600), (360, 360)] {
            let mut motion = Motion::default();
            let scene = compose(&cfg, (w, h), &around, &mut motion);
            // Current codebase floor is ctx::LEAST (17.3 / 288.0 ~= 0.06, ~1/16.6)
            // documented in docs/design/widgets.md rather than 1/12 (0.0833).
            let floor = w.min(h) as f32 * 0.06 - 0.05;
            for (text, size) in scene.text_sizes() {
                assert!(
                    size >= floor,
                    "{kind:?} on {w}x{h} drew {text:?} at {size:.2}px < floor {floor:.2}px"
                );
            }
        }
    }
}

#[test]
fn no_widget_draws_instructions_on_the_wall() {
    let font = crate::banner::font();
    let live = WidgetLive::default();
    let time = WidgetTime::sample();
    let around = Around {
        time: &time,
        light: None,
        font: font.as_ref(),
        live: &live,
    };
    let forbidden = [
        "set a date",
        "yyyy-mm-dd",
        "choose a ",
        "type a ",
        "type the ",
        "type what ",
        "in the inspector",
        "pick one",
    ];
    for kind in WidgetKind::ALL {
        let preset = WidgetConfig::preset(kind);
        let mut empty = preset.clone();
        empty.text.clear();
        empty.path.clear();
        empty.allow_internet = false;
        if kind == WidgetKind::Countdown {
            empty.target_date = "not-a-date".into();
        }
        for (label, cfg) in [("preset", &preset), ("empty", &empty)] {
            let mut motion = Motion::default();
            let scene = compose(cfg, (448, 288), &around, &mut motion);
            for (text, _) in scene.text_sizes() {
                let lower = text.to_ascii_lowercase();
                for needle in forbidden {
                    assert!(
                        !lower.contains(needle),
                        "{kind:?} ({label}) drew instruction text {text:?} on the wall"
                    );
                }
            }
        }
    }
    let mut bad_date = WidgetConfig::preset(WidgetKind::Countdown);
    bad_date.target_date = "not-a-date".into();
    assert_eq!(
        render_widget_frame(&bad_date, 448, 288, &time, None, font.as_ref()).rgba,
        render_widget_frame(&bad_date, 448, 288, &time, None, None).rgba,
        "invalid countdown date must draw only the quiet icon with no words on the wall"
    );
}

#[test]
#[ignore = "1080p frame-time benchmark (run with --release --ignored --nocapture)"]
#[allow(
    clippy::print_stdout,
    reason = "The opt-in timing test reports its measurements."
)]
fn frame_time_at_1080p_stays_under_8ms_for_every_widget() {
    let font = crate::banner::font();
    let live = WidgetLive::sample();
    let size = (1920, 1080);
    let frames = 200u32;
    for kind in WidgetKind::ALL {
        let cfg = samples::at_work(&WidgetConfig::preset(kind));
        let mut stage = Stage::default();
        let mut motion = Motion::default();
        let start = std::time::Instant::now();
        for i in 0..frames {
            let time = WidgetTime {
                elapsed: f64::from(i) / 30.0,
                timer: 240.0 + f64::from(i) / 30.0,
                unix: 1_781_038_800 + i64::from(i / 30),
                utc_offset: 0,
                place: None,
            };
            let around = Around {
                time: &time,
                light: None,
                font: font.as_ref(),
                live: &live,
            };
            let scene = compose(&cfg, size, &around, &mut motion);
            let shift = motion::drift(time.elapsed, f64::from(size.1));
            let _ = stage.paint(scene, size, font.as_ref(), peak_of(&cfg), shift);
        }
        let avg_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
        println!("{kind:?}: {avg_ms:.2} ms/frame over {frames} frames at 1920x1080");
        assert!(
            avg_ms <= 8.0,
            "{kind:?} averaged {avg_ms:.2} ms/frame (> 8.0 ms target)"
        );
    }
}
