//! A look's dial, its Start again, and what knows the hour.

use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::{
    demo_project, Dial, GeneratorKind, Project, ProjectError, Source, SourceKind,
};

/// The demo show with a look of `pattern` called `look`.
fn with_look(pattern: &str) -> Project {
    let mut p = demo_project();
    let look: Source = toml::from_str(&format!(
        "id = \"look\"\nkind = \"generator\"\npattern = \"{pattern}\"\n"
    ))
    .unwrap();
    p.sources.push(look);
    p
}

fn get(p: &Project, at: &str) -> Option<ParamValue> {
    p.get_param(&ParamAddress::parse(at).unwrap())
}

fn set(p: &mut Project, at: &str, value: ParamValue) -> Result<(), ProjectError> {
    p.apply_patch(&ParamPatch {
        address: ParamAddress::parse(at).unwrap(),
        value,
    })
}

fn kind(p: &Project) -> &SourceKind {
    &p.source("look").unwrap().kind
}

#[test]
fn the_stars_dial_counts_stars_and_starts_where_the_sky_always_was() {
    let dial = GeneratorKind::Stars.dial().unwrap();
    assert_eq!(dial.label, "How many stars");
    assert!(!dial.label.to_lowercase().contains("dial"));
    // The default is the hundred and twenty stars the sky always had.
    assert_eq!(dial.value(None), 120.0);
    assert_eq!(dial.value(Some(0.5)), 120.0);
    assert_eq!(dial.value(Some(0.0)), 0.0);
    assert_eq!(dial.value(Some(1.0)), 240.0);
    // Past either end is the end; a count is a whole number.
    assert_eq!(dial.value(Some(7.0)), 240.0);
    assert_eq!(dial.value(Some(-1.0)), 0.0);
    assert_eq!(dial.value(Some(0.501)), 120.0);
    // And back: where the dial sits for a count.
    assert_eq!(dial.at(60.0), 0.25);
    assert_eq!(dial.at(999.0), 1.0);
    assert_eq!(dial.at(-5.0), 0.0);
}

#[test]
fn the_flame_organ_dial_defaults_to_sixteen_flames() {
    let dial = GeneratorKind::FlameOrgan.dial().unwrap();
    assert_eq!(dial.label, "Flames (5 to 24)");
    assert_eq!(dial.value(None), 16.0);
    assert_eq!(dial.value(Some(0.0)), 5.0);
    assert_eq!(dial.value(Some(1.0)), 24.0);
    assert_eq!(dial.at(16.0), 11.0 / 19.0);
}

#[test]
fn a_dial_that_is_not_whole_keeps_its_fraction_and_one_with_no_span_stays_put() {
    let seconds = Dial {
        label: "Seconds to burn",
        range: (10.0, 20.0),
        default: 0.25,
        whole: false,
    };
    assert_eq!(seconds.value(None), 12.5);
    assert_eq!(seconds.value(Some(0.75)), 17.5);
    let flat = Dial {
        range: (3.0, 3.0),
        ..seconds
    };
    assert_eq!(flat.at(3.0), 0.25, "no span: the default");
}

#[test]
fn only_some_looks_have_a_dial_a_beginning_or_the_hour() {
    let dials: Vec<_> = GeneratorKind::ALL
        .into_iter()
        .filter(|k| k.dial().is_some())
        .collect();
    assert_eq!(
        dials,
        [
            GeneratorKind::ColoursYouMadeUp,
            GeneratorKind::UnderTheWallpaper,
            GeneratorKind::Unzipped,
            GeneratorKind::SomebodysInThere,
            GeneratorKind::Stars,
            GeneratorKind::WrittenInTheSteam,
            GeneratorKind::WindowLight,
            GeneratorKind::TheSleepingDoor,
            GeneratorKind::HandInTheDoor,
            GeneratorKind::TheatreCurtain,
            GeneratorKind::TwoBirds,
            GeneratorKind::LoudspeakerDoor,
            GeneratorKind::FlameOrgan,
            GeneratorKind::MirrorBallSpots,
            GeneratorKind::WinterWindow,
            GeneratorKind::ChristmasTree,
            GeneratorKind::ChristmasFireside,
            GeneratorKind::TreeThatKnowsTheDate
        ]
    );
    for kind in dials {
        let d = kind.dial().unwrap();
        assert!((0.0..=1.0).contains(&d.default), "{kind:?}");
        assert!(d.label.is_ascii(), "{kind:?}");
    }
    assert!(GeneratorKind::Blocks.has_beginning());
    assert!(GeneratorKind::TreeThatKnowsTheDate.has_beginning());
    assert!(!GeneratorKind::Plasma.has_beginning());
    assert!(GeneratorKind::SunShafts.knows_the_hour());
    assert!(GeneratorKind::WindowLight.knows_the_hour());
    assert!(GeneratorKind::TreeThatKnowsTheDate.knows_the_hour());
    assert!(!GeneratorKind::Stars.knows_the_hour());
}

#[test]
fn the_birds_evening_lasts_from_2_to_120_minutes_and_30_unset() {
    let d = GeneratorKind::TwoBirds.dial().unwrap();
    assert_eq!(d.label, "How long it takes (2 to 120 minutes)");
    assert_eq!(d.value(None), 30.0);
    assert_eq!(d.value(Some(0.0)), 2.0);
    assert_eq!(d.value(Some(1.0)), 120.0);
    assert!(GeneratorKind::TwoBirds.has_beginning());
    // Moved while it runs it starts again; a count of stars does not.
    assert!(GeneratorKind::TwoBirds.dial_sets_its_length());
    assert!(!GeneratorKind::Stars.dial_sets_its_length());
}

#[test]
fn the_window_light_holds_an_hour_or_follows_the_clock() {
    let d = GeneratorKind::WindowLight.dial().unwrap();
    assert_eq!(d.label, "Time of day, 0 follows the clock");
    // Unset, it follows the clock; held, it stands for an hour of the day.
    assert_eq!(d.value(None), 0.0);
    assert_eq!(d.value(Some(0.5)), 12.0);
    assert_eq!(d.value(Some(1.0)), 24.0);
    assert_eq!(d.at(18.0), 0.75);
    assert!(!d.whole);
    assert_eq!(
        GeneratorKind::WindowLight.category(),
        crate::project::GeneratorCategory::Facade
    );
    assert_eq!(GeneratorKind::WindowLight.label(), "Window light");
    // A file names it in snake case, as every look, and its dial is a live number.
    let mut p = with_look("window_light");
    assert!(matches!(
        kind(&p),
        SourceKind::Generator {
            pattern: GeneratorKind::WindowLight,
            dial: None,
            ..
        }
    ));
    assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(0.0)));
    set(&mut p, "/source/look/dial", ParamValue::Number(0.75)).unwrap();
    assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(0.75)));
}

#[test]
fn the_light_behind_a_door_spills_from_2_to_25_percent_of_its_width() {
    let d = GeneratorKind::SomebodysInThere.dial().unwrap();
    assert_eq!(
        d.label,
        "How far the light spills, in % of the door's width"
    );
    // Unset it spills a tenth of the door's width, and it runs from 2 to 25.
    assert_eq!(d.value(None), 10.0);
    assert_eq!(d.value(Some(0.0)), 2.0);
    assert_eq!(d.value(Some(1.0)), 25.0);
    assert!(d.whole);
    assert_eq!(
        GeneratorKind::SomebodysInThere.category(),
        crate::project::GeneratorCategory::Edges
    );
    assert_eq!(
        GeneratorKind::SomebodysInThere.label(),
        "Somebody's in there"
    );
    assert!(!GeneratorKind::SomebodysInThere.knows_the_hour());
    // A file names it in snake case, and its dial is a live number.
    let mut p = with_look("somebodys_in_there");
    assert!(matches!(
        kind(&p),
        SourceKind::Generator {
            pattern: GeneratorKind::SomebodysInThere,
            dial: None,
            ..
        }
    ));
    let at = get(&p, "/source/look/dial");
    assert!(
        matches!(at, Some(ParamValue::Number(v)) if (v - 8.0 / 23.0).abs() < 1e-6),
        "{at:?}"
    );
    set(&mut p, "/source/look/dial", ParamValue::Number(1.0)).unwrap();
    assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(1.0)));
}

#[test]
fn mirror_ball_spots_dial_runs_from_40_to_200_with_default_110() {
    let d = GeneratorKind::MirrorBallSpots.dial().unwrap();
    assert_eq!(d.label, "Spots (40 to 200)");
    assert_eq!(d.value(None), 110.0);
    assert_eq!(d.value(Some(0.0)), 40.0);
    assert_eq!(d.value(Some(1.0)), 200.0);
    assert!(d.whole);
    assert!(!GeneratorKind::MirrorBallSpots.dial_sets_its_length());

    let mut p = with_look("mirror_ball_spots");
    let at = get(&p, "/source/look/dial");
    assert!(
        matches!(at, Some(ParamValue::Number(v)) if (v - 70.0 / 160.0).abs() < 1e-6),
        "{at:?}"
    );
    set(&mut p, "/source/look/dial", ParamValue::Number(1.0)).unwrap();
    assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(1.0)));
}

#[test]
fn the_dial_is_a_live_number_from_0_to_1_and_unchanged_files_do_not_change() {
    let mut p = with_look("stars");
    // Old files load: no dial is the look's default.
    assert!(matches!(kind(&p), SourceKind::Generator { dial: None, .. }));
    assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(0.5)));
    let text = toml::to_string(p.source("look").unwrap()).unwrap();
    assert!(!text.contains("dial"), "{text}");
    assert!(!text.contains("restart"), "{text}");
    for (asked, kept) in [(0.75, 0.75), (9.0, 1.0), (-2.0, 0.0)] {
        set(&mut p, "/source/look/dial", ParamValue::Number(asked)).unwrap();
        assert_eq!(get(&p, "/source/look/dial"), Some(ParamValue::Number(kept)));
    }
    assert!(set(&mut p, "/source/look/dial", ParamValue::Number(f64::NAN)).is_err());
    // A dial that was set is written, and read back.
    set(&mut p, "/source/look/dial", ParamValue::Number(0.25)).unwrap();
    let text = toml::to_string(p.source("look").unwrap()).unwrap();
    assert!(text.contains("dial = 0.25"), "{text}");
    let back: Source = toml::from_str(&text).unwrap();
    assert_eq!(back, *p.source("look").unwrap());
}

#[test]
fn a_look_without_a_dial_has_no_dial_address() {
    let mut p = with_look("plasma");
    assert_eq!(get(&p, "/source/look/dial"), None);
    assert!(set(&mut p, "/source/look/dial", ParamValue::Number(0.5)).is_err());
    assert!(matches!(kind(&p), SourceKind::Generator { dial: None, .. }));
    // A source that is not a look has none either.
    assert_eq!(get(&p, "/source/grid/dial"), None);
}

#[test]
fn start_again_is_a_momentary_address_that_is_never_saved() {
    let mut p = with_look("blocks");
    assert_eq!(
        get(&p, "/source/look/restart"),
        Some(ParamValue::Bool(false))
    );
    set(&mut p, "/source/look/restart", ParamValue::Bool(true)).unwrap();
    set(&mut p, "/source/look/restart", ParamValue::Number(1.0)).unwrap();
    assert!(matches!(
        kind(&p),
        SourceKind::Generator {
            restart_token: 2,
            ..
        }
    ));
    // It reads as a button that is not held, and the press is not written to the file.
    assert_eq!(
        get(&p, "/source/look/restart"),
        Some(ParamValue::Bool(false))
    );
    let text = toml::to_string(p.source("look").unwrap()).unwrap();
    assert!(!text.contains("restart"), "{text}");
    let back: Source = toml::from_str(&text).unwrap();
    assert!(matches!(
        back.kind,
        SourceKind::Generator {
            restart_token: 0,
            ..
        }
    ));
}
