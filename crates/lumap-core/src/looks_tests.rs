//! Tests of the looks list ([`super`]).

use super::*;
use crate::project::demo_project;

#[test]
fn looks_are_unique_named_and_cover_every_new_generator() {
    let mut names: Vec<_> = LOOKS.iter().map(|l| l.name.to_lowercase()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), LOOKS.len(), "names are unique");
    for kind in GeneratorKind::ALL {
        if kind.category() != GeneratorCategory::Classic {
            assert!(LOOKS.iter().any(|l| l.kind == kind), "{kind:?} has a look");
        }
    }
    for l in LOOKS {
        assert!(
            l.speed > 0.0 && !l.blurb.is_empty() && l.color.iter().all(|c| (0.0..=1.0).contains(c))
        );
    }
    for name in FEATURED {
        assert!(find(name).is_some(), "{name} is a look");
    }
    assert_eq!(find("  campFIRE ").unwrap().kind, GeneratorKind::Fire);
    assert!(find("nope").is_none());
    assert_eq!(
        find("Wire cube").unwrap().category(),
        GeneratorCategory::Facade
    );
}

#[test]
fn the_party_looks_place_generators_that_move_with_the_music() {
    let dancing: Vec<&str> = LOOKS
        .iter()
        .filter(|l| l.audio_reactive)
        .map(|l| l.name)
        .collect();
    assert_eq!(
        dancing,
        vec![
            "Under the wallpaper",
            "The sleeping door",
            "Edge chase",
            "Neon outline",
            "Scanner",
            "Somebody's in there",
            "Tetris",
            "Wire cube",
            "Bauhaus grid",
            "CRT phosphor",
            "Two birds on a wire",
            "Disco floor",
            "Kaleido",
            "Laser lissajous",
            "Mirror ball spots",
            "The door is a loudspeaker",
            "Sing to the door",
            "Flame organ",
            "Winter window",
            "Christmas tree",
            "Christmas fireside",
            "The tree that knows the date",
            "Theatre curtain",
            "Plasma"
        ]
    );
    // One with a pulse keeps the beat as well, and only then.
    for l in LOOKS {
        let SourceKind::Generator {
            beats_per_cycle, ..
        } = l.source_kind()
        else {
            panic!("{} is a generator", l.name);
        };
        let pulse = l.kind.cycle().map(|(_, beats)| beats);
        assert_eq!(
            beats_per_cycle,
            pulse.filter(|_| l.audio_reactive),
            "{}",
            l.name
        );
    }
    let mut p = demo_project();
    assert!(find("Plasma").unwrap().apply(&mut p, "wall-left"));
    assert!(find("Campfire").unwrap().apply(&mut p, "wall-right"));
    let reactive = |id: &str| match &p.source(id).unwrap().kind {
        SourceKind::Generator { audio_reactive, .. } => *audio_reactive,
        other => panic!("{other:?}"),
    };
    assert!(reactive("look-plasma"));
    assert!(!reactive("look-campfire"), "a still look stays still");
}

#[test]
fn applying_a_look_points_the_surface_at_it_and_is_idempotent() {
    let mut p = demo_project();
    let look = find("Campfire").unwrap();
    let before = p.sources.len();
    assert!(look.apply(&mut p, "wall-left"));
    let s = p.surface("wall-left").unwrap();
    assert_eq!(s.source, "look-campfire");
    assert_eq!(s.blend_mode, BlendMode::Add);
    assert_eq!(p.sources.len(), before + 1);
    let once = p.clone();
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p, once, "applying twice changes nothing");
    assert!(look.apply(&mut p, "wall-right"));
    assert_eq!(p.sources.len(), before + 1, "the source is shared");
    assert!(!look.apply(&mut p, "missing"));
    assert!(p
        .validate()
        .iter()
        .all(|i| !i.to_string().contains("look-campfire")));
}

/// Sets the look on `id` the way a person would: another colour and speed, music on.
fn restyle(p: &mut Project, id: &str) -> SourceKind {
    let source = p.sources.iter_mut().find(|s| s.id == id).unwrap();
    let SourceKind::Generator {
        speed,
        color,
        audio_reactive,
        ..
    } = &mut source.kind
    else {
        panic!("a generator");
    };
    (*speed, *color, *audio_reactive) = (0.4, [0.1, 0.2, 0.9, 1.0], true);
    source.kind.clone()
}

#[test]
fn choosing_a_look_again_or_on_a_second_surface_keeps_what_was_set() {
    let mut p = demo_project();
    let look = find("Campfire").unwrap();
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(
        p.source("look-campfire").unwrap().kind,
        look.source_kind(),
        "a first choice is the look as it comes"
    );
    let mine = restyle(&mut p, "look-campfire");
    p.surface_mut("wall-left").unwrap().blend_mode = BlendMode::Screen;
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p.source("look-campfire").unwrap().kind, mine);
    assert_eq!(
        p.surface("wall-left").unwrap().blend_mode,
        BlendMode::Screen,
        "how it lies on the surface is a choice too"
    );
    assert!(look.apply(&mut p, "wall-right"));
    assert_eq!(p.source("look-campfire").unwrap().kind, mine);
    assert_eq!(p.surface("wall-right").unwrap().blend_mode, look.blend);
    // Another look in between forgets nothing.
    assert!(find("Plasma").unwrap().apply(&mut p, "wall-left"));
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p.source("look-campfire").unwrap().kind, mine);
    // A source of that id that draws something else is not the look.
    p.sources
        .iter_mut()
        .find(|s| s.id == "look-campfire")
        .unwrap()
        .kind = SourceKind::Solid { color: WHITE };
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p.source("look-campfire").unwrap().kind, look.source_kind());
}

#[test]
fn reset_gives_a_look_its_own_settings_back_and_nothing_else_has_one() {
    let mut p = demo_project();
    let look = find("Disco floor").unwrap();
    assert!(look.apply(&mut p, "wall-left"));
    let mut mine = restyle(&mut p, "look-disco-floor");
    if let SourceKind::Generator {
        beats_per_cycle,
        restart_token,
        ..
    } = &mut mine
    {
        (*beats_per_cycle, *restart_token) = (None, 3);
    }
    let mut own = look.source_kind();
    if let SourceKind::Generator { restart_token, .. } = &mut own {
        *restart_token = 3;
    }
    assert_eq!(reset(&mine), Some(own.clone()), "it does not start again");
    assert_eq!(reset(&own), Some(own.clone()), "nothing left to reset");
    assert_eq!(reset(&SourceKind::Solid { color: WHITE }), None);
    assert_eq!(reset(&defaults_for(GeneratorKind::Noise)), None);
}

#[test]
fn another_pattern_comes_in_its_own_colours_until_somebody_sets_some() {
    let fire = find("Campfire").unwrap().source_kind();
    let floor = find("Disco floor").unwrap().source_kind();
    assert_eq!(with_pattern(&fire, GeneratorKind::Disco), floor);
    let mut mine = floor.clone();
    if let SourceKind::Generator { color, .. } = &mut mine {
        *color = [0.0, 0.0, 1.0, 1.0];
    }
    let SourceKind::Generator {
        pattern,
        color,
        beats_per_cycle,
        ..
    } = with_pattern(&mine, GeneratorKind::Scan)
    else {
        panic!("a generator");
    };
    assert_eq!(pattern, GeneratorKind::Scan);
    assert!(
        color[2] > 0.9 && color[0] < 0.1 && color[1] < 0.1,
        "the colour somebody set"
    );
    assert_eq!(beats_per_cycle, Some(8.0), "a scan is slower than a beat");
    let solid = SourceKind::Solid { color: WHITE };
    assert_eq!(with_pattern(&solid, GeneratorKind::Scan), solid);
}

#[test]
fn a_generator_goes_by_the_name_of_its_look_and_comes_in_its_colours() {
    let mut plain = Vec::new();
    for kind in GeneratorKind::ALL {
        if let Some(look) = for_kind(kind) {
            assert_eq!(kind.label(), look.name);
            assert_eq!(defaults_for(kind), look.source_kind());
        } else {
            plain.push(kind);
        }
    }
    assert_eq!(
        plain,
        [
            GeneratorKind::Noise,
            GeneratorKind::ColorCycle,
            GeneratorKind::Strobe,
            GeneratorKind::GridPulse
        ]
    );
}

#[test]
fn the_best_twelve_are_a_mix() {
    let looks: Vec<&Look> = BEST.iter().map(|n| find(n).unwrap()).collect();
    for category in GeneratorCategory::ALL {
        let n = looks.iter().filter(|l| l.category() == category).count();
        assert!(n <= 3, "{n} of the best are {category:?}");
        assert!(
            n >= 1 || category == GeneratorCategory::Classic,
            "none of the best is {category:?}"
        );
    }
    let names: std::collections::HashSet<_> = BEST.iter().collect();
    assert_eq!(names.len(), BEST.len(), "each once");
}

#[test]
fn a_source_id_is_letters_digits_and_dashes() {
    for l in LOOKS {
        let id = l.source_id();
        assert!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{id}"
        );
    }
    assert_eq!(
        find("Somebody's in there").unwrap().source_id(),
        "look-somebodys-in-there"
    );
    assert_eq!(find("Campfire").unwrap().source_id(), "look-campfire");
}
