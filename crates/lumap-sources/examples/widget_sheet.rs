//! Every wall widget and clock on a wide wall, a door, a square and a strip, drawn through
//! the same [`SourceSet`] a show uses, to be judged by eye; and how long each takes a frame.
//!
//! ```text
//! cargo run --release -p lumap-sources --example widget_sheet -- <folder> [sheets|empty|time] [name]
//! ```
//!
//! `sheets` (the default) draws each widget with something to show, `empty` as it is when it is
//! first put up, and `time` measures. A `name` keeps to the widgets whose name holds it.
//! `LUMAP_CLOCK_TIME=10:08:32` holds the clocks still.

#![allow(clippy::print_stdout, clippy::print_stderr)]
use lumap_core::project::{
    demo_project, ClockFace, Project, Source, SourceKind, WidgetConfig, WidgetKind,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::Vec2;
use lumap_sources::widget::{habit, WidgetTime};
use lumap_sources::{AudioPulse, Frame, SourceSet};
use std::path::Path;
use std::time::Instant;

/// A place on the wall: its name, its size in projector pixels, and how the sheet is laid out.
struct Place {
    name: &'static str,
    size: (f64, f64),
    columns: u32,
    cell: (u32, u32),
}

const PLACES: [Place; 4] = [
    Place {
        name: "wall",
        size: (1760.0, 990.0),
        columns: 4,
        cell: (480, 270),
    },
    Place {
        name: "door",
        size: (430.0, 960.0),
        columns: 8,
        cell: (240, 536),
    },
    Place {
        name: "square",
        size: (800.0, 800.0),
        columns: 6,
        cell: (320, 320),
    },
    Place {
        name: "strip",
        size: (1800.0, 225.0),
        columns: 2,
        cell: (960, 120),
    },
];

/// Words that give `kind` something to show.
fn words(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::TimerPomodoro => "Stay with one calm step.",
        WidgetKind::Countdown => "New Year",
        WidgetKind::QuoteOfDay => "Make one thing beautiful today. -- A friend",
        WidgetKind::TodoList => "[x] Scan the wall\n[ ] Check the focus on every edge\n[ ] Go live",
        WidgetKind::MessageBoard => "Dinner at eight. Back soon!",
        WidgetKind::WeatherLocal => "14 C Clear sky\n11 12 14 15 13 10",
        WidgetKind::AudioScope => "Side A",
        WidgetKind::HabitGrid => "Twenty minutes of movement",
        WidgetKind::DayAgenda => {
            "07:30-08:00 Breakfast\n09:00-12:00 Studio session\n13:00-14:00 Lunch\n\
             18:30-20:00 Show\n21:00-22:00 Wind down"
        }
        WidgetKind::StatusTiles => {
            "Front door: Locked\nLiving room: 21 C\nWasher: Done\nGarage: Open\n\
             Plants: Water today\nNAS: Online"
        }
        WidgetKind::BreathPacer => "Breathe with the light",
        WidgetKind::KineticType => {
            "[00:00.00]Light finds the wall\n[00:04.00]Slow and bright\n[00:08.00]And on"
        }
        WidgetKind::MoonSun | WidgetKind::PhotoFrame | WidgetKind::SystemHud => "",
    }
}

fn clock(face: ClockFace) -> SourceKind {
    SourceKind::Clock {
        face,
        seconds: true,
        hours24: true,
        color: [1.0, 0.80, 0.42, 1.0],
        glow: 0.25,
        wide: matches!(face, ClockFace::SplitFlip | ClockFace::Bauhaus),
    }
}

/// The widgets (with words, or as they come) and the clocks, each with a name.
fn everything(empty: bool, only: &str) -> (Vec<(String, SourceKind)>, Vec<(String, SourceKind)>) {
    let mut widgets = Vec::new();
    for kind in WidgetKind::ALL {
        let modes: &[&str] = if kind == WidgetKind::AudioScope {
            kind.modes()
        } else {
            &[""]
        };
        for mode in modes {
            let mut cfg = WidgetConfig::preset(kind);
            if !mode.is_empty() {
                cfg.mode = (*mode).to_string();
            }
            if !empty {
                cfg.text = words(kind).to_string();
            }
            if !empty && kind == WidgetKind::HabitGrid {
                // Most of the last ten weeks, today and eleven days before it in a row.
                let today = habit::local_day(&WidgetTime::now(0.0, 0.0));
                cfg.checkins = (0..70)
                    .filter(|back| *back < 12 || back % 5 != 2)
                    .map(|back| habit::date_of(today - back))
                    .collect();
            }
            widgets.push((format!("{kind:?}{mode}"), SourceKind::Widget(cfg)));
        }
    }
    let clocks = [
        ClockFace::Analog,
        ClockFace::Digital,
        ClockFace::Orbit,
        ClockFace::Pulse,
        ClockFace::Word,
        ClockFace::SplitFlip,
        ClockFace::SolarHorizon,
        ClockFace::Bauhaus,
    ]
    .map(|f| (format!("Clock{f:?}"), clock(f)))
    .to_vec();
    let keep = |v: Vec<(String, SourceKind)>| {
        v.into_iter()
            .filter(|(n, _)| n.to_lowercase().contains(&only.to_lowercase()))
            .collect()
    };
    (keep(widgets), keep(clocks))
}

/// A show with each of `kinds` on a surface of its own, `size` projector pixels large.
fn show(kinds: &[(String, SourceKind)], size: (f64, f64)) -> Project {
    let mut p = demo_project();
    let mut surface = p.surfaces[0].clone();
    let output = p.output(&surface.output).map_or((1920.0, 1080.0), |o| {
        (f64::from(o.width), f64::from(o.height))
    });
    let (w, h) = (size.0 / output.0, size.1 / output.1);
    surface.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ],
    });
    surface.source_quad = None;
    p.surfaces.clear();
    p.sources.clear();
    for (name, kind) in kinds {
        let mut s = surface.clone();
        s.id = format!("on-{name}");
        s.source.clone_from(name);
        p.surfaces.push(s);
        p.sources.push(Source {
            id: name.clone(),
            kind: kind.clone(),
        });
    }
    p
}

/// Lays `frame`, stretched over the place as the projector does, into the cell at `(x0, y0)`.
fn lay(sheet: &mut image::RgbImage, frame: &Frame, (x0, y0): (u32, u32), (w, h): (u32, u32)) {
    const FINE: u32 = 4;
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0; 3];
            for k in 0..FINE * FINE {
                let u =
                    (f64::from(x) + (f64::from(k % FINE) + 0.5) / f64::from(FINE)) / f64::from(w);
                let v =
                    (f64::from(y) + (f64::from(k / FINE) + 0.5) / f64::from(FINE)) / f64::from(h);
                let p = frame.sample_bilinear(u, v);
                for (s, c) in sum.iter_mut().zip(&p[..3]) {
                    *s += c * p[3] / f64::from(FINE * FINE);
                }
            }
            sheet.put_pixel(
                x0 + x,
                y0 + y,
                image::Rgb(sum.map(|v| (v * 255.0).round() as u8)),
            );
        }
    }
}

fn sheets(folder: &Path, empty: bool, only: &str) {
    let (widgets, clocks) = everything(empty, only);
    for (what, kinds) in [("widgets", widgets), ("clocks", clocks)] {
        if kinds.is_empty() || (empty && what == "clocks") {
            continue;
        }
        for place in &PLACES {
            let project = show(&kinds, place.size);
            let (mut set, _) = SourceSet::open(&project, Path::new("."));
            set.sync(&project);
            let loud = AudioPulse {
                env: 0.62,
                bass: 0.55,
                beat_phase: 0.1,
                beat_hit: 0.6,
            };
            for k in 0..=80 {
                set.set_audio_pulse(if empty { AudioPulse::QUIET } else { loud });
                set.set_time(f64::from(k) * 0.05);
                set.poll_now();
            }
            let (columns, cell) = if kinds.len() == 1 {
                (1, (place.size.0 as u32, place.size.1 as u32))
            } else {
                (place.columns, place.cell)
            };
            let rows = (kinds.len() as u32).div_ceil(columns);
            let gap = 8;
            let mut sheet = image::RgbImage::from_pixel(
                columns * (cell.0 + gap) + gap,
                rows * (cell.1 + gap) + gap,
                image::Rgb([40, 40, 48]),
            );
            for (i, (name, _)) in kinds.iter().enumerate() {
                let (col, row) = (i as u32 % columns, i as u32 / columns);
                let at = (gap + col * (cell.0 + gap), gap + row * (cell.1 + gap));
                if let Some(frame) = set.frame(name) {
                    if col == 0 && row == 0 {
                        println!(
                            "{what} on the {}: {}x{}",
                            place.name, frame.width, frame.height
                        );
                    }
                    lay(&mut sheet, frame, at, cell);
                }
            }
            let state = if empty { "-empty" } else { "" };
            let named = if only.is_empty() {
                String::new()
            } else {
                format!("-{only}")
            };
            let file = folder.join(format!("{what}{state}-{}{named}.png", place.name));
            if let Err(e) = sheet.save(&file) {
                println!("{}: {e}", file.display());
            }
        }
    }
}

/// Milliseconds a frame on a wall of 1920 by 1080, asked for sixty times a second for six
/// seconds: the frames that brought a new picture, and those that did not.
fn time(only: &str) {
    let (widgets, clocks) = everything(false, only);
    println!(
        "{:<26} {:>11} {:>7} {:>7} {:>7} {:>6} {:>8}",
        "", "size", "first", "mean", "worst", "new/s", "rest"
    );
    for one in widgets.into_iter().chain(clocks) {
        let project = show(std::slice::from_ref(&one), (1920.0, 1080.0));
        let (mut set, _) = SourceSet::open(&project, Path::new("."));
        set.sync(&project);
        let (mut new, mut same) = (Vec::new(), Vec::new());
        let (mut first, mut last) = (0.0, None);
        for k in 0..360 {
            let t = f64::from(k) / 60.0;
            set.set_audio_pulse(AudioPulse {
                env: 0.5 + 0.4 * (t * 9.0).sin() as f32,
                bass: 0.5,
                beat_phase: (t * 2.0).fract() as f32,
                beat_hit: (1.0 - (t * 2.0).fract() as f32).powi(3),
            });
            set.set_time(t);
            let started = Instant::now();
            set.poll_now();
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            let shown = set.frame(&one.0).cloned();
            let fresh = match (&last, &shown) {
                (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
                _ => true,
            };
            if k == 0 {
                first = ms;
            } else if fresh {
                new.push(ms);
            } else {
                same.push(ms);
            }
            last = shown;
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "{:<26} {:>11} {:>7.1} {:>7.1} {:>7.1} {:>6.1} {:>8.3}",
            one.0,
            last.map_or(String::new(), |f| format!("{}x{}", f.width, f.height)),
            first,
            mean(&new),
            new.iter().copied().fold(0.0, f64::max),
            new.len() as f64 / 6.0,
            mean(&same),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().map_or(".", String::as_str);
    let only = args.get(2).map_or("", String::as_str);
    if let Err(e) = std::fs::create_dir_all(folder) {
        println!("{folder}: {e}");
        return;
    }
    match args.get(1).map_or("sheets", String::as_str) {
        "time" => time(only),
        "empty" => sheets(Path::new(folder), true, only),
        _ => sheets(Path::new(folder), false, only),
    }
}
