//! A widget on a pillar, a door, a square and a shelf: it has the shape of its surface, keeps
//! inside it, cuts no words, and draws the part that does not move once.
#![allow(clippy::unwrap_used)]

use super::layout::cuts;
use super::*;
use crate::live_input::localtime::wait_ready;
use crate::live_input::now_playing::{Direct, NoMedia};
use crate::live_input::telemetry::{FakeTelemetry, Reading};
use crate::timepiece::WallClock;
use crate::{AudioPulse, FrameSource, SourceSet};
use lumap_core::project::{demo_project, Crop, Project, Source, SourceKind};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::Vec2;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};

/// A pillar, a door, a square and a long shelf, in the pixels of a 1920 by 1080 projector.
const PLACES: [(&str, f64, f64); 4] = [
    ("pillar", 250.0, 1000.0),
    ("door", 450.0, 900.0),
    ("square", 900.0, 900.0),
    ("shelf", 1600.0, 400.0),
];
const DOOR: Option<f64> = Some(0.5);
const LONG_WAIT: Duration = Duration::from_secs(20);

/// A clock the test moves on, in a time zone at UTC.
#[derive(Clone)]
struct Moved(Arc<AtomicI64>);

impl Moved {
    fn new() -> Self {
        Self(Arc::new(AtomicI64::new(WidgetTime::sample().unix)))
    }

    fn on(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::Relaxed);
    }

    fn unix(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

impl WallClock for Moved {
    fn seconds_of_day(&mut self) -> f64 {
        self.unix().rem_euclid(86_400) as f64
    }
    fn utc_offset(&mut self) -> i32 {
        0
    }
    fn unix_secs(&mut self) -> i64 {
        self.unix()
    }
}

/// A widget that reads nothing of the computer the test runs on: its time is `clock`'s, no
/// player plays, and the readings are these.
fn on_a_wall(cfg: WidgetConfig, clock: &Moved) -> WidgetSource {
    let readings = Reading {
        cpu: Some(100.0),
        memory: Some(58.0),
        ..Reading::default()
    };
    WidgetSource::with_feeds(
        cfg,
        Box::new(Direct::new(Arc::new(NoMedia))),
        Box::new(FakeTelemetry::new(readings)),
    )
    .on_clock(Box::new(clock.clone()))
}

/// Every kind in every look it has.
fn every_look() -> Vec<WidgetConfig> {
    let mut all = Vec::new();
    for kind in WidgetKind::ALL {
        let preset = WidgetConfig::preset(kind);
        if kind.modes().is_empty() {
            all.push(preset);
            continue;
        }
        for mode in kind.modes() {
            all.push(WidgetConfig {
                mode: (*mode).to_string(),
                ..preset.clone()
            });
        }
    }
    all
}

/// A show with each of `widgets` on a surface of its own, `wide` by `tall` projector pixels.
fn a_wall_of(widgets: &[WidgetConfig], wide: f64, tall: f64) -> Project {
    let mut p = demo_project();
    let mut place = p.surfaces[0].clone();
    let (w, h) = (wide / 1920.0, tall / 1080.0);
    place.crop = Crop::default();
    place.source_quad = None;
    place.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ],
    });
    p.sources.clear();
    p.surfaces.clear();
    for (i, cfg) in widgets.iter().enumerate() {
        let id = format!("w{i}");
        let mut surface = place.clone();
        surface.id = format!("place{i}");
        surface.source.clone_from(&id);
        p.surfaces.push(surface);
        p.sources.push(Source {
            id,
            kind: SourceKind::Widget(cfg.clone()),
        });
    }
    p
}

fn alpha(f: &Frame, x: u32, y: u32) -> u8 {
    f.rgba[((y * f.width + x) * 4 + 3) as usize]
}

#[test]
fn a_show_draws_every_widget_at_the_shape_of_its_surface_and_inside_it() {
    assert!(wait_ready(LONG_WAIT), "the dated widgets wait for the zone");
    let widgets = every_look();
    for (place, wide, tall) in PLACES {
        let p = a_wall_of(&widgets, wide, tall);
        let (mut set, errors) = SourceSet::open(&p, Path::new("."));
        assert!(errors.is_empty(), "{errors:?}");
        set.poll_at(0.5);
        for (i, cfg) in widgets.iter().enumerate() {
            let what = format!("{:?} {} on a {place}", cfg.kind, cfg.mode);
            let f = set.frame(&format!("w{i}")).unwrap();
            let (w, h) = (f.width, f.height);
            let shape = f64::from(w) / f64::from(h) / (wide / tall);
            assert!((0.985..1.015).contains(&shape), "{what}: {w}x{h}");
            let brightest = f.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
            // Something is drawn, and never at full light: the usual peak is 0.88.
            assert!((20..=225).contains(&brightest), "{what}: {brightest}");
            for y in 0..h {
                for x in 0..w {
                    if x < 4 || y < 4 || x >= w - 4 || y >= h - 4 {
                        let a = alpha(f, x, y);
                        assert!(a < 8, "{what} lit ({x}, {y}): {a}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_graphic_on_a_door_is_as_wide_as_the_door_lets_it_be() {
    // Without a font only the shapes are drawn. Laid out as on a panel, side by side, none of
    // them would reach across half of the door.
    let time = WidgetTime::sample();
    let live = WidgetLive::sample();
    for kind in [
        WidgetKind::TimerPomodoro,
        WidgetKind::MoonSun,
        WidgetKind::AudioScope,
        WidgetKind::HabitGrid,
        WidgetKind::SystemHud,
        WidgetKind::BreathPacer,
    ] {
        let mut cfg = WidgetConfig::preset(kind);
        cfg.style = WidgetStyle::Minimal;
        let (w, h) = shaped_size(&cfg, DOOR);
        let f = render_widget_frame_live(&cfg, w, h, &time, None, None, &live);
        let columns: Vec<u32> = (0..w)
            .filter(|x| (0..h / 2).any(|y| alpha(&f, *x, y) > 8))
            .collect();
        let (first, last) = (*columns.first().unwrap(), *columns.last().unwrap());
        assert!(
            (last - first) * 2 >= w,
            "{kind:?}: {first} to {last} of {w}"
        );
    }
}

#[test]
fn no_widget_cuts_its_own_words_short_at_any_shape() {
    assert!(crate::banner::font().is_some());
    for (place, wide, tall) in PLACES {
        for cfg in every_look() {
            let what = format!("{:?} {} on a {place}", cfg.kind, cfg.mode);
            let mut src = on_a_wall(cfg, &Moved::new());
            assert!(src.set_shown_aspect(Some(wide / tall)), "{what}");
            let _ = cuts::take();
            assert!(src.frame(3.5).is_some(), "{what}");
            assert_eq!(cuts::take(), Vec::<String>::new(), "{what}");
        }
    }
    // Words that cannot fit are cut, and the list says so.
    let mut cfg = WidgetConfig::preset(WidgetKind::MessageBoard);
    cfg.text = "more words than any door has room for ".repeat(200);
    let mut src = on_a_wall(cfg, &Moved::new());
    src.set_shown_aspect(DOOR);
    src.frame(3.5).unwrap();
    assert_eq!(cuts::take().len(), 1);
}

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
fn light(p: &[u8]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0 * f64::from(p[3]) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

#[test]
fn a_beat_lifts_the_records_label_by_too_little_to_flash() {
    // A flash is a rise of a tenth of full light. Under that at every place, no song and no
    // broken beat (one at every picture) can make one, however large the label is.
    let time = WidgetTime::sample();
    let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
    cfg.color = [1.0; 4];
    for shape in [DOOR, Some(1.0), None] {
        let (w, h) = shaped_size(&cfg, shape);
        let at = |hit: f32| {
            let mut live = WidgetLive::sample();
            live.pulse.beat_hit = hit;
            render_widget_frame_live(&cfg, w, h, &time, None, None, &live)
        };
        let (between, on) = (at(0.0), at(1.0));
        let rise = between
            .rgba
            .chunks_exact(4)
            .zip(on.rgba.chunks_exact(4))
            .map(|(a, b)| light(b) - light(a))
            .fold(0.0, f64::max);
        assert!((0.02..0.1).contains(&rise), "{shape:?}: {rise}");
    }
}

#[test]
fn a_widget_nothing_shows_keeps_its_panel_and_a_wide_one_its_finer_picture() {
    let mut cfg = WidgetConfig::preset(WidgetKind::QuoteOfDay);
    for none in [
        None,
        Some(0.0),
        Some(-1.0),
        Some(f64::NAN),
        Some(f64::INFINITY),
    ] {
        assert_eq!(shaped_size(&cfg, none), WIDGET_SIZE, "{none:?}");
    }
    let pixels = |(w, h): (u32, u32)| f64::from(w * h);
    let plain = pixels(shaped_size(&cfg, Some(2.5)));
    cfg.wide = true;
    assert_eq!(shaped_size(&cfg, None), WIDE_WIDGET_SIZE);
    let wide = pixels(shaped_size(&cfg, Some(2.5)));
    assert!(wide > plain * 1.5, "{wide} and {plain}");
    // It goes back to its panel when it is taken off its surface.
    let mut src = on_a_wall(cfg, &Moved::new());
    assert!(src.set_shown_aspect(DOOR));
    let door = src.frame(0.5).unwrap();
    assert!(door.height > door.width);
    assert!(!src.set_shown_aspect(DOOR), "the same place");
    assert!(src.set_shown_aspect(None));
    let panel = src.frame(0.6).unwrap();
    assert_eq!((panel.width, panel.height), WIDE_WIDGET_SIZE);
}

#[test]
fn a_moving_widget_draws_its_still_part_once() {
    let moving = every_look().into_iter().filter(|cfg| {
        matches!(
            cfg.kind,
            WidgetKind::TimerPomodoro
                | WidgetKind::AudioScope
                | WidgetKind::BreathPacer
                | WidgetKind::KineticType
        )
    });
    for cfg in moving {
        let what = format!("{:?} {}", cfg.kind, cfg.mode);
        let mut src = on_a_wall(cfg.clone(), &Moved::new());
        src.set_audio_pulse(AudioPulse {
            env: 0.6,
            ..AudioPulse::QUIET
        });
        src.set_shown_aspect(DOOR);
        let first = src.frame(0.0).unwrap();
        let mut last = Arc::clone(&first);
        for i in 1..=30 {
            last = src.frame(f64::from(i) / 10.0).unwrap();
        }
        assert_ne!(first.rgba, last.rgba, "{what} moves");
        assert_eq!(src.still_drawn(), 1, "{what}");

        // It is drawn again when what it shows, its shape or the room's light changes, and
        // not when the same is said twice.
        let titled = WidgetConfig {
            title: "Another".into(),
            ..cfg
        };
        for _ in 0..2 {
            src.configure(&SourceKind::Widget(titled.clone()));
            src.frame(3.0).unwrap();
            assert_eq!(src.still_drawn(), 2, "{what}");
        }
        for _ in 0..2 {
            src.set_shown_aspect(Some(4.0));
            src.frame(3.0).unwrap();
            assert_eq!(src.still_drawn(), 3, "{what}");
        }
        src.set_room_light(Some(LightAdaptation::for_luma(0.9)));
        src.frame(3.0).unwrap();
        assert_eq!(src.still_drawn(), 4, "{what}");
    }
}

#[test]
fn a_picture_over_a_kept_layer_is_the_one_drawn_whole() {
    let font = crate::banner::font();
    for cfg in every_look() {
        let what = format!("{:?} {}", cfg.kind, cfg.mode);
        let clock = Moved::new();
        let mut src = on_a_wall(cfg.clone(), &clock);
        src.set_shown_aspect(DOOR);
        let (w, h) = shaped_size(&cfg, DOOR);
        // Now, a minute and a second on, and the day after: what a kept layer must notice.
        for (i, on) in [0, 61, 86_400].into_iter().enumerate() {
            clock.on(on);
            let t = i as f64 + 0.5;
            let kept = src.frame(t).unwrap();
            let time = WidgetTime {
                elapsed: t,
                timer: src.timer(),
                unix: clock.unix(),
                utc_offset: 0,
                place: None,
            };
            let whole =
                render_widget_frame_live(&cfg, w, h, &time, None, font.as_ref(), src.live());
            assert!(*kept == whole, "{what} {on} seconds on");
        }
    }
}

#[test]
fn a_widget_with_nothing_new_to_show_gives_the_same_picture() {
    for (kind, seconds) in [
        (WidgetKind::QuoteOfDay, 86_400),
        (WidgetKind::HabitGrid, 86_400),
        (WidgetKind::MoonSun, 60),
        (WidgetKind::DayAgenda, 60),
        (WidgetKind::MessageBoard, 0),
        (WidgetKind::TodoList, 0),
        (WidgetKind::WeatherLocal, 0),
        (WidgetKind::StatusTiles, 0),
    ] {
        let clock = Moved::new();
        let cfg = WidgetConfig::preset(kind);
        let mut src = on_a_wall(cfg, &clock);
        let first = src.frame(0.5).unwrap();
        for i in 1..=5 {
            clock.on(1);
            let next = src.frame(f64::from(i) + 0.5).unwrap();
            assert!(Arc::ptr_eq(&first, &next), "{kind:?} {i} seconds on");
        }
        assert_eq!(src.still_drawn(), 1, "{kind:?}");
        // The next minute or day is drawn; for a widget that shows neither, nothing is.
        clock.on(seconds);
        src.frame(7.5).unwrap();
        let drawn = if seconds > 0 { 2 } else { 1 };
        assert_eq!(src.still_drawn(), drawn, "{kind:?}");
    }
}

#[test]
fn a_list_read_from_a_file_replaces_the_layer_drawn_before_it_came() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("list.txt");
    std::fs::write(&file, "[ ] Water the plants\n[x] Feed the cat").unwrap();
    let mut cfg = WidgetConfig::preset(WidgetKind::TodoList);
    let typed = {
        let mut src = on_a_wall(cfg.clone(), &Moved::new());
        src.frame(0.5).unwrap()
    };
    cfg.path = file.to_string_lossy().to_string();
    let mut src = on_a_wall(cfg, &Moved::new());
    src.frame(0.5).unwrap();
    assert!(wait_for_files(LONG_WAIT));
    let read = src.frame(0.6).unwrap();
    assert_eq!(src.still_drawn(), 2);
    assert_ne!(
        typed.rgba, read.rgba,
        "the file's words, not the typed ones"
    );
}
