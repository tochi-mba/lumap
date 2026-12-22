#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::motion::LOOP;
use super::*;
use crate::live_input::device_status::{Direct, FakeStatus, Power, Wifi};
use lumap_core::project::{StatusLayout, STATUS_PEAK};

/// Small frames: the tests draw many.
const SMALL: u32 = 96;

fn font() -> FontRef<'static> {
    crate::banner::font().unwrap()
}

fn look(style: StatusStyle) -> DeviceStatus {
    DeviceStatus {
        style,
        ..DeviceStatus::default()
    }
}

/// The light at each pixel, 0 to 255 (the colour times its alpha).
fn light(f: &Frame) -> Vec<f32> {
    f.rgba
        .chunks_exact(4)
        .map(|p| f32::from(p[0].max(p[1]).max(p[2])) * f32::from(p[3]) / 255.0)
        .collect()
}

fn total(f: &Frame) -> f32 {
    light(f).iter().sum()
}

/// The mean difference between two frames' light, per pixel.
fn differ(a: &Frame, b: &Frame) -> f32 {
    let (a, b) = (light(a), light(b));
    a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
}

/// The states each item can be in.
fn states(thing: Thing) -> Vec<State> {
    let battery = [
        State::Charging,
        State::Full,
        State::Normal,
        State::Low,
        State::Critical,
        State::Unplugged,
        State::Unknown,
    ];
    match thing {
        Thing::Laptop => battery.to_vec(),
        Thing::Phone => [battery.as_slice(), &[State::NotLinked]].concat(),
        Thing::Wifi => vec![
            State::Strong,
            State::Fine,
            State::Weak,
            State::Offline,
            State::Unknown,
        ],
    }
}

fn percent(state: State) -> Option<u8> {
    match state {
        State::Low => Some(14),
        State::Critical => Some(5),
        State::Full => Some(100),
        State::Weak => Some(25),
        State::Strong => Some(92),
        State::Unknown | State::NotLinked | State::Offline => None,
        _ => Some(63),
    }
}

#[test]
fn every_style_draws_every_state_lit_under_its_cap_with_small_bright_parts() {
    let f = font();
    for style in StatusStyle::ALL {
        for thing in [Thing::Laptop, Thing::Wifi, Thing::Phone] {
            for state in states(thing) {
                let item = Item::steady(thing, state, percent(state));
                let frame = draw(&look(style), &[item], 1.3, Some(&f), SMALL);
                assert!(frame.is_consistent());
                let l = light(&frame);
                let what = format!("{style:?} {thing:?} {state:?}");
                assert!(l.iter().any(|&v| v > 8.0), "{what} draws nothing");
                let cap = STATUS_PEAK * 255.0 + 1.0;
                let top = l.iter().copied().fold(0.0, f32::max);
                assert!(top <= cap, "{what} reaches {top}, over {cap}");
                // The glare rule: what is bright is small.
                let bright = l.iter().filter(|&&v| v > 0.6 * STATUS_PEAK * 255.0).count();
                let share = bright as f32 / l.len() as f32;
                assert!(share < 0.1, "{what}: {share} of it is bright");
            }
        }
    }
}

#[test]
fn a_lower_cap_holds_and_a_colour_of_its_own_changes_the_hue() {
    let f = font();
    let item = [Item::steady(Thing::Laptop, State::Normal, Some(70))];
    let dim = DeviceStatus {
        peak: 0.3,
        ..look(StatusStyle::Minimal)
    };
    let frame = draw(&dim, &item, 0.0, Some(&f), SMALL);
    assert!(light(&frame).iter().all(|&v| v <= 0.3 * 255.0 + 1.0));
    let green = DeviceStatus {
        color: Some([0.0, 1.0, 0.0, 1.0]),
        ..look(StatusStyle::Minimal)
    };
    let frame = draw(&green, &item, 0.0, Some(&f), SMALL);
    let (r, g): (u64, u64) = frame.rgba.chunks_exact(4).fold((0, 0), |(r, g), p| {
        (
            r + u64::from(p[0]) * u64::from(p[3]),
            g + u64::from(p[1]) * u64::from(p[3]),
        )
    });
    assert!(g > r * 2, "green outweighs red: {g} {r}");
}

#[test]
fn the_critical_pulse_stays_under_three_a_second() {
    let f = font();
    for style in StatusStyle::ALL {
        let item = [Item::steady(Thing::Laptop, State::Critical, Some(5))];
        let rate = 40.0;
        let sums: Vec<f32> = (0..(3.0 * rate) as usize)
            .map(|i| total(&draw(&look(style), &item, i as f64 / rate, Some(&f), SMALL)))
            .collect();
        let (lo, hi) = sums
            .iter()
            .fold((f32::MAX, 0.0_f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(hi > lo * 1.1, "{style:?} pulses");
        assert!(lo > 0.0, "{style:?} never goes dark");
        // A pulse is a rise past two thirds of the way up after a fall under one third.
        let (mut pulses, mut low) = (0, false);
        for v in sums {
            let k = (v - lo) / (hi - lo);
            if k < 0.33 {
                low = true;
            } else if k > 0.67 && low {
                pulses += 1;
                low = false;
            }
        }
        assert!(pulses >= 2, "{style:?}: {pulses} pulses in 3 s");
        assert!(
            f64::from(pulses) / 3.0 < 3.0,
            "{style:?}: {pulses} pulses in 3 s"
        );
    }
}

#[test]
fn every_animation_loops_without_a_seam() {
    let f = font();
    let busy = [
        [
            Item::steady(Thing::Laptop, State::Charging, Some(40)),
            Item::steady(Thing::Wifi, State::Weak, Some(30)),
            Item::steady(Thing::Phone, State::Charging, Some(70)),
        ],
        [
            Item::steady(Thing::Laptop, State::Low, Some(15)),
            Item::steady(Thing::Wifi, State::Strong, Some(90)),
            Item::steady(Thing::Phone, State::NotLinked, None),
        ],
        [
            Item::steady(Thing::Laptop, State::Full, Some(100)),
            Item::steady(Thing::Wifi, State::Offline, None),
            Item::steady(Thing::Phone, State::Critical, Some(4)),
        ],
    ];
    let dt = 1.0 / 240.0;
    for style in StatusStyle::ALL {
        for items in &busy {
            let at = |t: f64| draw(&look(style), items, t, Some(&f), SMALL);
            // The same a whole loop later...
            for t in [0.5, 3.25, 7.75] {
                assert_eq!(at(t), at(t + LOOP), "{style:?} at {t}");
            }
            // ...and no bigger a jump from the loop's end to its start than anywhere else.
            let jump = |t: f64| differ(&at(t - dt), &at(t));
            let wrap = differ(&at(LOOP - dt), &at(0.0));
            let elsewhere = [1.5, 3.0, 6.0, 9.0]
                .map(jump)
                .into_iter()
                .fold(0.0, f32::max);
            assert!(
                wrap <= elsewhere * 1.5 + 0.05,
                "{style:?} {items:?}: {wrap} at the seam, {elsewhere} elsewhere"
            );
        }
    }
}

#[test]
fn a_change_is_animated_then_settles() {
    let f = font();
    for style in StatusStyle::ALL {
        let steady = Item::steady(Thing::Laptop, State::Charging, Some(50));
        let plugged = Item {
            from: Some(State::Normal),
            since: 10.0,
            ..steady.clone()
        };
        let at = |item: &Item, t: f64| {
            draw(&look(style), std::slice::from_ref(item), t, Some(&f), SMALL)
        };
        assert_ne!(
            at(&plugged, 10.3),
            at(&steady, 10.3),
            "{style:?}: the spark"
        );
        assert_eq!(at(&plugged, 12.0), at(&steady, 12.0), "{style:?}: settled");
    }
}

#[test]
fn layout_follows_the_shape_and_hidden_items_are_left_out() {
    assert_eq!(size(2.0, 100), (200, 100));
    assert_eq!(size(0.5, 100), (100, 200));
    assert_eq!(size(50.0, 100), (500, 100));
    let row = places(3, 300.0, 100.0, true, true);
    assert!(row[0].icon.0 < row[1].icon.0 && row[1].icon.0 < row[2].icon.0);
    assert!(row.iter().all(|p| (p.icon.1 - row[0].icon.1).abs() < 1e-3));
    let stack = places(3, 100.0, 300.0, false, true);
    assert!(stack[0].icon.1 < stack[1].icon.1);
    assert!(stack
        .iter()
        .all(|p| p.number.0 > p.icon.0 && p.align == 0.0));
    for p in row.iter().chain(&stack) {
        assert!(p.icon.2 > 0.0 && p.number_size > 0.0 && p.label_size > 0.0);
    }

    // A long network name is shrunk and then cut short to its item's room, at every shape.
    if let Some(font) = crate::banner::font() {
        let measure = layout::measure_with(&font, 0.14);
        let long = "WI-FI  \u{b7}  THE NEIGHBOURS' EXTREMELY LONG NETWORK NAME 5G";
        for (w, h, row) in [
            (1440.0, 288.0, true),
            (288.0, 288.0, true),
            (288.0, 1440.0, false),
            (1440.0, 288.0, false),
        ] {
            for p in places(3, w, h, row, true) {
                assert!(p.room > 0.0 && p.room <= w);
                let (size, line) =
                    layout::fit_line(&measure, long, p.room, p.label_size, p.label_size.min(6.0));
                assert!(measure(&line, size) <= p.room + 0.5, "{w}x{h}: {line}");
            }
        }
    }

    let reading = Reading {
        laptop: Some(Power {
            percent: 80,
            plugged: false,
        }),
        wifi: Some(Wifi {
            connected: true,
            signal: Some(75),
            mbps: Some(866.7),
            ssid: Some("Home Net".into()),
        }),
        phone: Phone::NotLinked,
        energy_saver: false,
    };
    let mut tracker = Tracker::default();
    tracker.update(&reading, 0.0);
    let mut l = DeviceStatus::default();
    let all = items(&l, &tracker, &reading);
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].number(), "80%");
    assert_eq!(
        all[1].label(),
        "WI-FI  \u{b7}  867 MBPS",
        "no name unless asked"
    );
    assert_eq!(all[2].label(), "PHONE  \u{b7}  NOT LINKED");
    assert_eq!(all[2].number(), "--");
    l.show_ssid = true;
    assert_eq!(
        items(&l, &tracker, &reading)[1].label(),
        "WI-FI  \u{b7}  Home Net"
    );
    l.show_laptop = false;
    l.show_phone = false;
    assert_eq!(items(&l, &tracker, &reading).len(), 1);
    l.show_wifi = false;
    let none = items(&l, &tracker, &reading);
    assert!(none.is_empty());
    let frame = draw(&l, &none, 0.0, Some(&font()), SMALL);
    assert!(frame.rgba.iter().all(|&v| v == 0), "nothing shown is clear");

    // Without the font the numbers are LCD digits and there are no labels.
    let bare = draw(&DeviceStatus::default(), &all, 0.0, None, SMALL);
    assert!(total(&bare) > 0.0);
    let stacked = DeviceStatus {
        layout: StatusLayout::Stack,
        ..DeviceStatus::default()
    };
    let tall = draw(&stacked, &all, 0.0, Some(&font()), SMALL);
    assert_eq!((tall.width, tall.height), size(stacked.shape(), SMALL));
}

#[test]
fn the_source_follows_its_readings_and_its_settings() {
    let fake = Arc::new(FakeStatus::new(Reading {
        laptop: Some(Power {
            percent: 55,
            plugged: false,
        }),
        wifi: None,
        phone: Phone::Unknown,
        energy_saver: false,
    }));
    let mut src =
        DeviceStatusSource::with_feed(look(StatusStyle::Orb), Box::new(Direct::new(fake.clone())));
    assert!(src.is_live() && src.rests());
    let a = src.frame(0.0).unwrap();
    assert_eq!(
        (a.width, a.height),
        size(DeviceStatus::default().shape(), SHORT_SIDE)
    );
    assert!(total(&a) > 0.0);
    assert!(
        Arc::ptr_eq(&a, &src.frame(0.001).unwrap()),
        "drawn once a tick"
    );
    assert_eq!(src.tracker.laptop.state, State::Normal);

    fake.set(Reading {
        laptop: Some(Power {
            percent: 56,
            plugged: true,
        }),
        wifi: None,
        phone: Phone::Unknown,
        energy_saver: false,
    });
    src.frame(20.0);
    assert_eq!(src.tracker.laptop.state, State::Charging);
    assert_eq!(src.tracker.laptop.from, Some(State::Normal));

    let before = src.frame(21.0).unwrap();
    src.configure(&SourceKind::DeviceStatus(look(StatusStyle::Retro)));
    let after = src.frame(21.0).unwrap();
    assert_ne!(before, after, "a new style is drawn at once");
    src.configure(&SourceKind::Solid { color: [1.0; 4] });
    assert!(Arc::ptr_eq(&after, &src.frame(21.0).unwrap()));
}

#[test]
fn extreme_aspect_ratios_and_nan_size_safely() {
    assert_eq!(size(f32::NAN, SHORT_SIDE), (SHORT_SIDE, SHORT_SIDE));
    let all = vec![
        Item::steady(Thing::Laptop, State::Normal, Some(80)),
        Item::steady(Thing::Wifi, State::Normal, Some(90)),
        Item::steady(Thing::Phone, State::Normal, Some(50)),
    ];
    for wide in [0.2, 5.0] {
        let look = DeviceStatus {
            wide,
            ..DeviceStatus::default()
        };
        let f = draw(&look, &all, 0.0, Some(&font()), SHORT_SIDE);
        assert!(f.is_consistent());
        assert_eq!((f.width, f.height), size(look.shape(), SHORT_SIDE));
    }
}

#[test]
fn all_four_status_styles_render_distinctly() {
    let fake = Arc::new(FakeStatus::new(Reading {
        laptop: Some(Power {
            percent: 78,
            plugged: true,
        }),
        wifi: Some(Wifi {
            connected: true,
            signal: Some(85),
            mbps: Some(300.0),
            ssid: Some("Studio".into()),
        }),
        phone: Phone::Battery(Power {
            percent: 64,
            plugged: false,
        }),
        energy_saver: false,
    }));
    let mut rendered = Vec::new();
    for style in StatusStyle::ALL {
        let mut src =
            DeviceStatusSource::with_feed(look(style), Box::new(Direct::new(fake.clone())));
        let frame = src.frame(0.5).unwrap();
        assert!(frame.is_consistent());
        assert!(
            frame.rgba.chunks_exact(4).any(|p| p[3] > 20),
            "{style:?} blank"
        );
        rendered.push(frame.rgba.clone());
    }
    for i in 0..rendered.len() {
        for j in (i + 1)..rendered.len() {
            assert_ne!(
                rendered[i], rendered[j],
                "status styles {i} and {j} identical"
            );
        }
    }
}
