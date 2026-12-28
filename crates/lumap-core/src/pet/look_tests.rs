//! The new pets: their parts, their addresses, surprises and the life they lead.

use super::look::*;
use super::*;

fn text(s: &str) -> ParamValue {
    ParamValue::Text(s.into())
}

#[test]
fn an_old_show_has_the_first_mote_and_is_written_back_the_same() {
    let old = "pose = \"walk\"\nmood = \"calm\"\nposition = 0.5\nscale = 0.18\n\
               color = [1.0, 0.72, 0.34, 1.0]\npatrol = 0.06\n";
    let cfg: PetConfig = toml::from_str(old).unwrap();
    assert!(cfg.look.is_none());
    assert!(cfg.build().is_none());
    assert_eq!(cfg.param(&["kind"]), Some(text(CLASSIC)));
    let back: toml::Table = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
    assert!(
        !back.contains_key("look"),
        "nothing new is written: {back:?}"
    );
    let empty: PetConfig = toml::from_str("").unwrap();
    assert_eq!(empty, PetConfig::default());
    assert_eq!((empty.pose, empty.scale), (PetPose::Idle, 0.18));
}

#[test]
fn every_choice_is_found_by_its_own_name_and_survives_a_file() {
    for kind in PetKind::ALL.iter().copied() {
        assert_eq!(PetKind::parse(kind.label()), Some(kind));
        let mut cfg = PetConfig::of_kind(kind);
        cfg.surprise(77);
        let back: PetConfig = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(back, cfg);
        assert!(kind
            .ears()
            .contains(&PetLook::of(kind).build([1.0; 4]).ears));
        assert!(kind
            .tails()
            .contains(&PetLook::of(kind).build([1.0; 4]).tail));
        assert!(kind.necks().contains(&PetNeck::None));
    }
    assert_eq!(PetHat::parse("top-hat"), Some(PetHat::Top));
    assert_eq!(PetMade::parse("NEON_LINE"), Some(PetMade::Neon));
    assert_eq!(PetEars::parse("wheels"), None);
    let only_kind: PetConfig = toml::from_str("[look]\nkind = \"owl\"\n").unwrap();
    assert_eq!(only_kind.look, Some(PetLook::of(PetKind::Owl)));
}

#[test]
fn a_part_that_does_not_fit_is_kept_but_not_used() {
    let mut cfg = PetConfig::of_kind(PetKind::Cat);
    assert_eq!(cfg.apply(&["ears"], &text("long")), Some(true));
    assert_eq!(cfg.apply(&["neck"], &text("scarf")), Some(true));
    assert_eq!(cfg.build().unwrap().ears, PetEars::Long);
    cfg.set_kind(PetKind::Octopus);
    let build = cfg.build().unwrap();
    assert_eq!(build.ears, PetEars::None, "no rabbit's ears on an octopus");
    assert_eq!(build.neck, PetNeck::None, "it has no neck");
    assert_eq!(build.tail, PetTail::None);
    cfg.set_kind(PetKind::Cat);
    assert_eq!(cfg.build().unwrap().ears, PetEars::Long, "and back again");
    assert_eq!(cfg.build().unwrap().neck, PetNeck::Scarf);
}

#[test]
fn a_kind_brings_its_own_colour_until_one_is_picked() {
    let rgb = |c: &PetConfig| [c.color[0], c.color[1], c.color[2]];
    let mut cfg = PetConfig::default();
    cfg.set_kind(PetKind::Dragon);
    assert_eq!(rgb(&cfg), PetKind::Dragon.colour());
    cfg.set_kind(PetKind::Ghost);
    assert_eq!(rgb(&cfg), PetKind::Ghost.colour());
    cfg.color = [0.1, 0.9, 0.8, 0.7];
    cfg.set_kind(PetKind::Cat);
    assert_eq!(cfg.color, [0.1, 0.9, 0.8, 0.7]);
}

#[test]
fn every_look_address_reads_what_was_written_and_refuses_nonsense() {
    let mut cfg = PetConfig::default();
    assert_eq!(
        cfg.apply(&["hat"], &text("crown")),
        Some(false),
        "kind first"
    );
    assert_eq!(cfg.apply(&["nothing"], &text("crown")), None);
    assert_eq!(cfg.apply(&["kind"], &text("fish")), Some(false));
    assert_eq!(cfg.apply(&["kind"], &ParamValue::Number(1.0)), Some(false));
    assert_eq!(cfg.apply(&["kind"], &text("Dragon")), Some(true));
    for (at, value) in [
        ("name", "Ember"),
        ("ears", "pointed"),
        ("tail", "bushy"),
        ("eyes", "sparkle"),
        ("pattern", "stars"),
        ("made_of", "light"),
        ("hat", "wizard hat"),
        ("neck", "bow tie"),
    ] {
        assert_eq!(cfg.apply(&[at], &text(value)), Some(true), "{at}");
        assert_eq!(cfg.param(&[at]), Some(text(value)), "{at}");
        if at != "name" {
            assert_eq!(cfg.apply(&[at], &text("wheels")), Some(false), "{at}");
            assert_eq!(cfg.apply(&[at], &ParamValue::Number(2.0)), Some(false));
        }
    }
    assert_eq!(cfg.apply(&["name"], &ParamValue::Number(1.0)), Some(false));
    assert_eq!(cfg.called(), "Ember");
    assert_eq!(cfg.apply(&["ears"], &text("own")), Some(true));
    assert_eq!(cfg.param(&["ears"]), Some(text("own")));
    assert_eq!(cfg.build().unwrap().ears, PetEars::Horns);
    assert_eq!(
        cfg.apply(&["glasses"], &ParamValue::Number(1.0)),
        Some(true)
    );
    assert_eq!(cfg.param(&["glasses"]), Some(ParamValue::Bool(true)));
    assert_eq!(cfg.apply(&["body"], &ParamValue::Number(7.0)), Some(true));
    assert_eq!(cfg.param(&["body"]), Some(ParamValue::Number(1.0)));
    for part in ["second", "glow"] {
        assert_eq!(
            cfg.apply(&[part, "g"], &ParamValue::Number(0.5)),
            Some(true)
        );
        assert_eq!(cfg.param(&[part, "g"]), Some(ParamValue::Number(0.5)));
        assert_eq!(cfg.apply(&[part, "g"], &text("x")), Some(false));
        assert_eq!(cfg.apply(&[part, "q"], &ParamValue::Number(0.5)), None);
    }
    assert_eq!(
        cfg.apply(&["surprise"], &ParamValue::Number(4.0)),
        Some(true)
    );
    assert_eq!(cfg.apply(&["surprise"], &text("x")), Some(false));
    assert_eq!(cfg.apply(&["kind"], &text(CLASSIC)), Some(true));
    assert!(cfg.look.is_none(), "the first Mote again");
}

#[test]
fn a_name_is_one_short_line() {
    let long = PetLook::clean_name("Sir\nBiscuit the very very long named one");
    assert_eq!(long.chars().count(), NAME_MAX);
    assert!(!long.contains('\n'));
    let mut cfg = PetConfig::of_kind(PetKind::Cat);
    assert_eq!(cfg.called(), "Cat");
    cfg.look.as_mut().unwrap().name = "  ".into();
    assert_eq!(cfg.called(), "Cat");
    assert_eq!(PetConfig::default().called(), "Mote");
}

#[test]
fn a_surprise_is_always_a_whole_bright_pet_that_fits_together() {
    let mut kinds = std::collections::HashSet::new();
    for seed in 0..600 {
        let mut cfg = PetConfig::default();
        cfg.surprise(seed);
        let mut again = PetConfig::default();
        again.surprise(seed);
        assert_eq!(cfg, again, "the same number is the same pet");
        let look = cfg.look.clone().unwrap();
        let build = cfg.build().unwrap();
        kinds.insert(look.kind);
        assert!(!look.name.is_empty());
        assert_eq!(look.ears.unwrap_or(build.ears), build.ears, "its ears fit");
        assert_eq!(look.tail.unwrap_or(build.tail), build.tail, "its tail fits");
        assert_eq!(look.neck, build.neck);
        assert!((0.0..=1.0).contains(&look.body));
        for c in [build.main, build.second, build.glow] {
            let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            assert!(light > 0.3, "too dark for a wall: {c:?} from {seed}");
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        let far = (0..3).fold(0.0_f32, |m, i| m.max((build.main[i] - build.glow[i]).abs()));
        assert!(far > 0.25, "its light stands out from its coat: {seed}");
        let worn = usize::from(look.hat != PetHat::None)
            + usize::from(look.neck != PetNeck::None)
            + usize::from(look.glasses);
        assert!(worn <= 2);
        assert_eq!(cfg.pose, PetPose::Roam);
    }
    assert_eq!(kinds.len(), PetKind::ALL.len(), "every kind turns up");
}

#[test]
fn a_life_runs_on_without_a_jump_in_place_or_facing() {
    let mut cfg = PetConfig::of_kind(PetKind::Cat);
    cfg.path = vec![[0.05, 0.8], [0.4, 0.8], [0.55, 0.6], [0.95, 0.6]];
    cfg.gaps = vec![1];
    for mood in PetMood::ALL {
        cfg.mood = mood;
        let mut acts = std::collections::HashSet::new();
        let step = 1.0 / 30.0;
        let mut before = cfg.moment(0.0, 16.0 / 9.0);
        for i in 1..(4.0 * CHAPTER / step) as usize {
            let t = i as f64 * step;
            let m = cfg.moment(t, 16.0 / 9.0);
            assert_eq!(m, cfg.moment(t, 16.0 / 9.0));
            let far = (m.at[0] - before.at[0]).hypot(m.at[1] - before.at[1]);
            assert!(far < 0.035, "{mood:?} jumps {far} at {t}: {before:?} {m:?}");
            assert!(
                (m.facing - before.facing).abs() < 0.4,
                "{mood:?} snaps round at {t}: {before:?} {m:?}"
            );
            assert!(m.height >= 0.0 && m.height < 0.35);
            acts.insert(m.act);
            before = m;
        }
        for act in [
            PetAct::Walk,
            PetAct::Look,
            PetAct::Sit,
            PetAct::Air,
            PetAct::Trick,
        ] {
            assert!(acts.contains(&act), "{mood:?} never does {act:?}");
        }
    }
}

#[test]
fn a_leap_takes_the_time_of_a_leap() {
    let mut cfg = PetConfig::of_kind(PetKind::Cat);
    cfg.pose = PetPose::Walk;
    cfg.position = 0.0;
    cfg.path = vec![[0.1, 0.8], [0.3, 0.8], [0.66, 0.8], [0.9, 0.8]];
    cfg.gaps = vec![1];
    let air = (0..3000)
        .map(|i| cfg.moment(f64::from(i) * 0.01, 16.0 / 9.0))
        .take_while(|m| m.facing > 0.0)
        .filter(|m| m.act == PetAct::Air)
        .count();
    assert!((40..110).contains(&air), "{air} hundredths of a second");
}

#[test]
fn it_goes_as_fast_for_its_size_on_a_door_as_on_a_wall() {
    let cfg = PetConfig {
        pose: PetPose::Walk,
        position: 0.0,
        ..PetConfig::of_kind(PetKind::Dog)
    };
    // How far it goes in a second, in the picture's shorter side, once it is under way.
    let pace = |aspect: f64| {
        let (a, b) = (cfg.moment(1.0, aspect), cfg.moment(1.4, aspect));
        (b.at[0] - a.at[0]) * aspect.max(1.0) / 0.4
    };
    assert!((pace(16.0 / 9.0) - cfg.stroll()).abs() < 1e-6);
    assert!((pace(0.45) - cfg.stroll()).abs() < 1e-6);
    assert!((pace(5.0) - cfg.stroll()).abs() < 1e-6);
}

#[test]
fn odd_numbers_never_make_an_odd_moment() {
    let mut cfg = PetConfig::of_kind(PetKind::Slime);
    (cfg.position, cfg.patrol) = (f64::NAN, f64::NAN);
    for pose in PetPose::ALL {
        cfg.pose = pose;
        for t in [f64::NAN, -5.0, 0.0, 1e9] {
            for aspect in [0.0, f64::NAN, 0.2, 9.0] {
                let m = cfg.moment(t, aspect);
                assert!(
                    m.at.iter().all(|v| (0.0..=1.0).contains(v)),
                    "{pose:?} {m:?}"
                );
                assert!(m.facing.is_finite() && m.slope.is_finite() && m.since.is_finite());
            }
        }
    }
    cfg.pose = PetPose::Roam;
    cfg.path = vec![[0.5, 0.5], [0.5, 0.5]];
    assert_eq!(cfg.moment(50.0, 1.0).at, [0.5, 0.5]);
}
