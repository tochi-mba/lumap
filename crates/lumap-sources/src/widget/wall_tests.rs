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
        // The clock may wait a moment for the time zone.
        for _ in 0..200 {
            set.poll_now();
            if set.frame("w").is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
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
                    lit = [
                        lit[0].min(x),
                        lit[1].min(y),
                        lit[2].max(x),
                        lit[3].max(y),
                    ];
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
        std::sync::Arc::ptr_eq(&first, &src.frame(2.5).unwrap()),
        "nothing is painted at rest"
    );
    cfg.text = "Dinner is ready".into();
    src.configure(&SourceKind::Widget(cfg));
    let mut seen = vec![first];
    for i in 0..60 {
        let f = src.frame(3.0 + f64::from(i) / 60.0).unwrap();
        if !std::sync::Arc::ptr_eq(seen.last().unwrap(), &f) {
            seen.push(f);
        }
    }
    let moved = seen.len() - 1;
    assert!((8..=16).contains(&moved), "about 0.4 s at 30 a second: {moved}");
    let last = seen.last().unwrap();
    assert!(std::sync::Arc::ptr_eq(last, &src.frame(9.0).unwrap()));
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
    let again = light(&src.frame(63.8).unwrap());
    let still = light(&src.frame(65.8).unwrap());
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
    let draw =
        |cfg: &WidgetConfig| render_widget_frame(cfg, 448, 288, &time, None, font.as_ref());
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
