//! Tests of the show maker.

use super::looks::*;
use super::*;
use crate::cues::{run_seconds, start_times, Cue, CueRunner};
use crate::params::ParamValue;
use crate::project::{demo_project, GeneratorKind};

/// A song with a quiet start, a middle, a loud stretch and a quiet end.
fn song(start: f64, bpm: f64, bars: usize) -> Song {
    let bar = 4.0 * 60.0 / bpm;
    let times: Vec<f64> = (0..bars).map(|i| start + 0.4 + i as f64 * bar).collect();
    let energy = (0..bars)
        .map(|i| match i * 4 / bars {
            0 => 0.2,
            1 => 0.6,
            2 => 1.0,
            _ => 0.3,
        })
        .collect();
    Song {
        start,
        end: start + 0.4 + bars as f64 * bar,
        bpm,
        bars: times,
        energy,
        per_bar: 0,
        ..Song::default()
    }
}

fn scanned_demo() -> Project {
    let mut p = demo_project();
    p.outputs[0].scan = Some("demo.scan/left".into());
    p
}

#[test]
fn a_show_is_layers_on_every_surface_and_a_list_that_runs_itself() {
    let mut p = scanned_demo();
    let before = p.clone();
    let made = build(&mut p, 120.0, None).unwrap();
    assert_eq!(made.seconds, 120.0);
    assert_eq!(made.cues, p.cues.len());
    assert!(made.scenes >= 6, "{made:?}");
    assert!(made.layers > 6);
    assert!(p.validate().iter().all(|i| !i.error), "{:?}", p.validate());
    // The list runs for exactly the length asked for, then stops in the dark.
    let total = run_seconds(&p.cues).unwrap();
    assert!((total - 120.0).abs() < 1e-6, "{total}");
    let dark = p.cues.last().unwrap();
    assert_eq!(dark.name, "Dark");
    assert_eq!(dark.follow_seconds, None);
    assert!(dark.values.iter().all(|(a, v)| match v {
        ParamValue::Number(n) => *n == 0.0 || a == "/show/master",
        ParamValue::Bool(b) => !*b,
        ParamValue::Text(_) => false,
    }));
    assert_eq!(p.cues[0].name, "First light");
    // Layers start dark and locked, above everything that was there, on their surface's
    // projector and in its shape.
    let top = before.surfaces.iter().map(|s| s.z).max().unwrap();
    for s in p.surfaces.iter().filter(|s| is_made(&s.id)) {
        assert_eq!(s.opacity, 0.0);
        assert!(s.locked && s.visible && s.z > top);
        assert!(p.source(&s.source).is_some(), "{} has content", s.id);
    }
    assert_eq!(
        p.surfaces.iter().filter(|s| !is_made(&s.id)).count(),
        before.surfaces.len(),
        "the surfaces that were there stay"
    );
    // Every scene turns the user's own surfaces off and names every layer.
    let scene = &p.cues[0];
    for s in &before.surfaces {
        assert_eq!(
            scene.values[&opacity(&s.id)],
            ParamValue::Number(0.0),
            "{}",
            s.id
        );
    }
    assert!(scene.values.values().any(|v| *v == ParamValue::Number(1.0)));
    // The scanned projector gets room effects over its whole picture; the other none.
    let rooms: Vec<&Surface> = p
        .surfaces
        .iter()
        .filter(|s| s.id.contains("-room-"))
        .collect();
    assert!(!rooms.is_empty());
    assert!(rooms.iter().all(|s| s.output == "left"));
    assert!(rooms
        .iter()
        .all(|s| s.warp == WarpKind::Quad(Quad::full_frame())));
}

#[test]
fn making_the_show_again_replaces_it_and_keeps_what_was_yours() {
    let mut p = scanned_demo();
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "mine".into(),
        name: "Mine".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values: BTreeMap::new(),
    });
    let before = p.clone();
    build(&mut p, 90.0, None).unwrap();
    let once = p.clone();
    build(&mut p, 90.0, None).unwrap();
    assert_eq!(p, once, "the same show again");
    assert_eq!(
        p.cues.last().unwrap().id,
        "mine",
        "your cues stay, after the show"
    );
    let cleared = clear(&mut p);
    assert!(cleared > 10);
    assert_eq!(p, before, "clearing leaves the project as it was");
    assert_eq!(clear(&mut p), 0);
}

#[test]
fn with_music_scenes_land_on_bars_and_loud_stretches_get_hits() {
    let mut p = scanned_demo();
    let first = song(0.0, 100.0, 32);
    let second = song(first.end - 2.0, 120.0, 32);
    let score = Score {
        songs: vec![first.clone(), second.clone()],
    };
    let made = build(&mut p, 600.0, Some(&score)).unwrap();
    assert!(
        (made.seconds - second.end).abs() < 1e-9,
        "a show is never longer than its music"
    );
    let starts = start_times(&p.cues);
    assert_eq!(starts.len(), made.cues, "every cue is on the timeline");
    let bars: Vec<f64> = first.bars.iter().chain(&second.bars).copied().collect();
    let on_bar = |t: f64| bars.iter().any(|b| (b - t).abs() < 1e-6);
    let mut hits = 0;
    for (cue, at) in p.cues.iter().zip(&starts) {
        match cue.name.as_str() {
            "Hit" => {
                hits += 1;
                assert!(on_bar(*at), "a hit at {at} is on a bar");
                assert_eq!(cue.fade_seconds, 0.0);
                assert_eq!(cue.follow_seconds, Some(0.0));
                assert!(cue.values.keys().all(|a| a.contains("-flash/")));
            }
            "Fall" => assert!(cue.values.values().all(|v| *v == ParamValue::Number(0.0))),
            "Dark" => {}
            _ => assert!(
                on_bar(*at) || *at == 0.0 || (*at - second.start).abs() < 1e-6,
                "{} at {at} is on a bar or starts a song",
                cue.name
            ),
        }
    }
    assert!(hits >= 12, "{hits} hits");
    // Loud bars cut fast, quiet ones fade slowly.
    let fade_of = |name: &str| {
        p.cues
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.fade_seconds)
    };
    assert!(fade_of("Disco floor").unwrap() < 0.5);
    assert!(fade_of("Night sky").unwrap() > 2.0);
    // One content for both tempos: the song that is heard holds it on its beats.
    let disco: Vec<&Source> = p
        .sources
        .iter()
        .filter(|s| s.id.starts_with("show-disco"))
        .collect();
    assert_eq!(disco.len(), 1);
    let held = |id: &str| match &p.source(id).unwrap().kind {
        SourceKind::Generator {
            beats_per_cycle, ..
        } => *beats_per_cycle,
        other => panic!("{other:?}"),
    };
    assert_eq!(held("show-disco"), Some(1.0));
    assert_eq!(held("show-stars"), None, "no pulse to hold");
    assert!(p.validate().iter().all(|i| !i.error), "{:?}", p.validate());
}

#[test]
fn the_made_list_plays_through_the_runner_to_the_dark() {
    let mut p = scanned_demo();
    build(&mut p, 60.0, None).unwrap();
    let mut r = CueRunner::default();
    let mut now = 0.0;
    assert_eq!(r.go_next(&p, now), Some(0));
    let mut gone = 1;
    while now < 100.0 {
        for patch in r.tick(now) {
            p.apply_patch(&patch).unwrap();
        }
        while let Some(i) = r.follow_due(&p.cues, now) {
            let at = r.follow_at(&p.cues).unwrap();
            let cue = p.cues[i].clone();
            r.go(&p, &cue, i, at);
            for patch in r.tick(at) {
                p.apply_patch(&patch).unwrap();
            }
            gone += 1;
        }
        now += 0.05;
    }
    assert_eq!(gone, p.cues.len(), "every cue went");
    assert_eq!(r.current, Some(p.cues.len() - 1));
    assert!(
        p.surfaces.iter().all(|s| s.opacity == 0.0),
        "dark at the end"
    );
    assert!(!p.blackout);
}

#[test]
fn one_surface_carries_the_accents_too_and_unscanned_projectors_get_no_room() {
    let mut p = demo_project();
    p.surfaces.retain(|s| s.id == "wall-left");
    build(&mut p, 120.0, None).unwrap();
    assert!(!p.surfaces.iter().any(|s| s.id.contains("-room-")));
    assert!(
        p.surfaces.iter().all(|s| s.output == "left"),
        "a projector without surfaces gets nothing"
    );
    // The opening lights the outline on the only surface.
    let lit: Vec<(&String, &ParamValue)> = p.cues[0]
        .values
        .iter()
        .filter(|(_, v)| matches!(v, ParamValue::Number(n) if *n > 0.0))
        .filter(|(a, _)| a.starts_with("/surface/"))
        .collect();
    assert_eq!(lit.len(), 1, "{lit:?}");
    assert!(lit[0].0.contains("outline-soft"));
}

#[test]
fn a_show_needs_a_surface_and_a_sensible_length() {
    let mut empty = Project::default();
    let before = empty.clone();
    let err = build(&mut empty, 600.0, None).unwrap_err();
    assert!(err.contains("Straight screen"), "{err}");
    assert_eq!(empty, before, "nothing changed");
    let mut hidden = demo_project();
    for s in &mut hidden.surfaces {
        s.visible = false;
    }
    assert!(build(&mut hidden, 600.0, None).is_err());
    let mut p = demo_project();
    assert_eq!(build(&mut p, 1.0, None).unwrap().seconds, MIN_SECONDS);
    assert_eq!(build(&mut p, 1e9, None).unwrap().seconds, MAX_SECONDS);
    assert_eq!(build(&mut p, f64::NAN, None).unwrap().seconds, MIN_SECONDS);
    let none = Score::default();
    assert_eq!(
        build(&mut p, 45.0, Some(&none)).unwrap().seconds,
        MIN_SECONDS
    );
}

#[test]
fn songs_without_bars_or_with_odd_numbers_still_make_a_show() {
    let mut p = demo_project();
    let score = Score {
        songs: vec![
            Song {
                start: 0.0,
                end: 50.0,
                bpm: f64::NAN,
                bars: Vec::new(),
                energy: Vec::new(),
                per_bar: 0,
                ..Song::default()
            },
            Song {
                start: 50.0,
                end: 120.0,
                bpm: 0.0,
                bars: (0..24).map(|i| 50.5 + f64::from(i) * 2.4).collect(),
                energy: vec![f64::NAN; 3],
                per_bar: 0,
                ..Song::default()
            },
        ],
    };
    let made = build(&mut p, 120.0, Some(&score)).unwrap();
    assert!(made.scenes >= 3);
    assert!((run_seconds(&p.cues).unwrap() - 120.0).abs() < 1e-6);
    assert!(p.validate().iter().all(|i| !i.error), "{:?}", p.validate());
    // A song that starts late leaves no hole at the top of the show.
    let late = Score {
        songs: vec![song(20.0, 100.0, 16)],
    };
    build(&mut p, 55.0, Some(&late)).unwrap();
    assert_eq!(start_times(&p.cues)[0], 0.0);
    assert_eq!(p.cues[0].name, "First light");
}

#[test]
fn an_evenly_loud_song_is_all_middle_and_islands_are_smoothed() {
    let flat = Song {
        start: 0.0,
        end: 80.0,
        bpm: 100.0,
        bars: (0..32).map(|i| f64::from(i) * 2.4).collect(),
        energy: vec![0.9; 32],
        per_bar: 0,
        ..Song::default()
    };
    assert!(tiers(&flat).iter().all(|t| *t == Tier::Mid));
    let mut wavering = flat.clone();
    wavering.energy = (0..32)
        .map(|i| match i / 4 {
            0 | 1 | 3 | 4 => 0.2,
            _ => 1.0,
        })
        .collect();
    let t = tiers(&wavering);
    assert_eq!(
        t[2],
        Tier::Calm,
        "one loud group between quiet ones is noise"
    );
    assert_eq!(t[7], Tier::High);
    assert!(tiers(&Song::default()).is_empty());
}

#[test]
fn looks_keep_time_and_every_room_effect_has_a_name() {
    assert!((DISCO.speed_at(120.0) - 1.0).abs() < 1e-6);
    assert!((CHASE.speed_at(100.0) - (LAP / 2.4) as f32).abs() < 1e-5);
    assert_eq!(DISCO.speed_at(f64::NAN), 1.0);
    assert_eq!(DISCO.speed_at(1e6), 5.0, "never absurdly fast");
    assert_eq!(STARS.speed_at(140.0), 1.0, "no pulse, no tempo");
    assert_eq!(DISCO.source_id(), "show-disco");
    // How long a cycle is, is the pattern's own business.
    for ink in [&CHASE, &OUTLINE, &SCANNER, &TETRIS, &DISCO, &RADAR] {
        let Draw::Pattern(kind) = ink.draw else {
            panic!("{}", ink.slug)
        };
        assert_eq!(ink.cycle, kind.cycle(), "{}", ink.slug);
    }
    assert!(matches!(
        LASER.source(120.0).kind,
        SourceKind::Generator {
            audio_reactive: true,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: crate::project::LookTuning::default(),
            ..
        }
    ));
    assert!(matches!(FLASH.source(0.0).kind, SourceKind::Solid { .. }));
    let mut slugs: Vec<&str> = RoomEffect::ALL.into_iter().map(room_slug).collect();
    slugs.sort_unstable();
    slugs.dedup();
    assert_eq!(slugs.len(), RoomEffect::ALL.len());
    assert!(is_made("show-wall-stars") && !is_made("wall"));
    let silent = Score::silent(100.0);
    assert_eq!(silent.seconds(), 100.0);
    assert_eq!(silent.songs[0].bars.len(), silent.songs[0].energy.len());
    assert!(silent.songs[0]
        .energy
        .iter()
        .all(|e| (0.0..=1.0).contains(e)));
    assert_eq!(Score::default().seconds(), 0.0);
}

#[test]
fn a_soft_surface_gets_broad_looks_and_no_thin_lines() {
    let mut sharp = scanned_demo();
    build(&mut sharp, 120.0, None).unwrap();
    let soft_id = sharp.surfaces[0].id.clone();
    let thin = |p: &Project, on: &str| {
        p.surfaces
            .iter()
            .filter(|s| is_made(&s.id) && s.id.starts_with(&format!("{PREFIX}{on}-")))
            .filter(|s| {
                p.sources.iter().any(|src| {
                    src.id == s.source
                        && matches!(
                            src.kind,
                            SourceKind::Generator {
                                pattern: GeneratorKind::EdgeChase
                                    | GeneratorKind::Outline
                                    | GeneratorKind::Scan
                                    | GeneratorKind::Wireframe
                                    | GeneratorKind::Windows
                                    | GeneratorKind::Bricks
                                    | GeneratorKind::Stars
                                    | GeneratorKind::Radar,
                                ..
                            }
                        )
                })
            })
            .count()
    };
    assert!(thin(&sharp, &soft_id) > 0, "a sharp surface gets lines");
    let mut soft = scanned_demo();
    let made = build_with(&mut soft, 120.0, None, std::slice::from_ref(&soft_id)).unwrap();
    assert_eq!(thin(&soft, &soft_id), 0);
    assert!(made.layers > 0);
    assert!(soft.validate().iter().all(|i| !i.error));
    // The others are as they were.
    let other = soft.surfaces[1].id.clone();
    assert_eq!(thin(&soft, &other), thin(&sharp, &other));
}

#[test]
fn candlelight_is_the_looks_own_candle_on_the_small_surfaces_and_a_hearth_on_the_wall() {
    let scene = CALM.iter().find(|s| s.name == "Candlelight").unwrap();
    let look = crate::looks::find("Candlelight").unwrap();
    // The smaller surfaces carry the very candle the library look draws.
    assert_eq!(scene.accent.len(), 1);
    let candle = scene.accent[0].0;
    assert_eq!(candle.draw, Draw::Pattern(look.kind));
    assert_eq!(candle.draw, Draw::Pattern(GeneratorKind::Candle));
    assert_eq!(candle.color, look.color);
    assert!((candle.speed - look.speed).abs() < f32::EPSILON);
    assert_eq!(candle.blend, look.blend);
    // The biggest surface is a low bed of flame in the same colour: one candle is lost there.
    let hearth = scene.main[0].0;
    assert_eq!(hearth.draw, Draw::Pattern(GeneratorKind::Fire));
    assert_eq!(hearth.color, look.color);
    assert!(hearth.speed < candle.speed);
    assert_ne!(hearth.slug, candle.slug, "two looks, two ids");
}

#[test]
fn the_addresses_of_made_things_are_told_apart() {
    assert!(is_made_address("/surface/show-left-flash/opacity"));
    assert!(is_made_address("/source/show-disco-120/speed"));
    assert!(!is_made_address("/surface/logo/opacity"));
    assert!(
        !is_made_address("/cue/show-001-first-light/go"),
        "a cue is GO'd, not a fader"
    );
    assert!(!is_made_address("/show/master"));
    assert!(!is_made_address(""));
}

#[test]
fn keeping_your_surfaces_leaves_their_levels_out_of_every_cue() {
    let mut p = scanned_demo();
    let before = p.clone();
    let parts = cast_surfaces(&surface_cards(&p));
    let made = build_keeping(&mut p, 60.0, None, &[], &parts, true).unwrap();
    assert_eq!(made.cues, p.cues.len());
    for cue in &p.cues {
        for s in &before.surfaces {
            assert!(
                !cue.values.contains_key(&opacity(&s.id)),
                "{} sets {}",
                cue.name,
                s.id
            );
        }
    }
    // The made layers still come and go, and the show ends dark on them.
    assert!(p.cues[0]
        .values
        .values()
        .any(|v| *v == ParamValue::Number(1.0)));
    let dark = p.cues.last().unwrap();
    assert_eq!(dark.name, "Dark");
    assert!(!dark.values.is_empty());
    // Not keeping them is what build does.
    let mut q = scanned_demo();
    let q_parts = cast_surfaces(&surface_cards(&q));
    build_keeping(&mut q, 60.0, None, &[], &q_parts, false).unwrap();
    let mut r = scanned_demo();
    build(&mut r, 60.0, None).unwrap();
    assert_eq!(q, r);
}

#[test]
fn the_standout_new_looks_are_the_librarys_own_and_each_has_a_scene() {
    let standouts: [(&Ink, &str); 5] = [
        (&TOPO, "Topo contours"),
        (&BAUHAUS, "Bauhaus grid"),
        (&CRT, "CRT phosphor"),
        (&LASER, "Laser lissajous"),
        (&NEBULA, "Solar nebula"),
    ];
    let scenes: Vec<&Scene> = CALM.iter().chain(&MID).chain(&HIGH).collect();
    for (ink, name) in standouts {
        let look = crate::looks::find(name).unwrap();
        assert_eq!(ink.draw, Draw::Pattern(look.kind), "{name}");
        assert_eq!(ink.color, look.color, "{name}");
        assert!(
            scenes.iter().any(|s| s
                .main
                .iter()
                .chain(s.accent)
                .any(|(i, _)| i.slug == ink.slug)),
            "{name} is in a scene"
        );
    }
    // Their fine lines blur away on a soft surface, like the other thin looks.
    assert!(TOPO.thin() && CRT.thin() && LASER.thin());
    assert!(!BAUHAUS.thin() && !NEBULA.thin());
    let mut names: Vec<&str> = scenes.iter().map(|s| s.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), scenes.len(), "scene names are unique");
}

#[test]
fn beatless_songs_change_scenes_by_loudness_and_drops_and_waltz_stay_aligned() {
    let mut p = scanned_demo();
    let beatless = Song {
        start: 0.0,
        end: 60.0,
        bpm: 0.0,
        bars: (0..24).map(|i| f64::from(i) * 2.5).collect(),
        energy: (0..24)
            .map(|i| match i / 4 {
                0 | 1 => 0.2,
                2 | 3 => 0.9,
                _ => 0.5,
            })
            .collect(),
        per_bar: 0,
        ..Song::default()
    };
    let made = build(
        &mut p,
        60.0,
        Some(&Score {
            songs: vec![beatless],
        }),
    )
    .unwrap();
    assert!(made.scenes >= 3, "changes scenes on loudness: {made:?}");
    assert!(
        p.cues.iter().all(|c| !c.is_hit()),
        "no beat means no strobe hits"
    );

    // 3/4 waltz + mid-phrase drop + tempo drift.
    let waltz = Song {
        start: 0.0,
        end: 60.0,
        bpm: 120.0,
        bars: (0..32).map(|i| f64::from(i) * 1.5).collect(),
        energy: (0..32)
            .map(|i| {
                if i == 10 || (16..24).contains(&i) {
                    0.9
                } else {
                    0.2
                }
            })
            .collect(),
        per_bar: 0,
        ..Song::default()
    };
    assert_eq!(waltz.beats_per_bar(), 3.0);
    assert!((waltz.local_bpm(4) - 120.0).abs() < 1e-6);
    let mut q = scanned_demo();
    build(&mut q, 60.0, Some(&Score { songs: vec![waltz] })).unwrap();
    let starts = start_times(&q.cues);
    assert!(
        starts.iter().any(|t| (*t - 15.0).abs() < 1e-6),
        "mid-phrase drop at bar 10 (15.0s) triggers a scene"
    );
}

#[test]
fn a_kept_metre_counts_the_bar_and_a_waltz_comes_in_over_three_beats() {
    // Bars two seconds apart at 120 are four beats, unless the bar was heard in three.
    let spaced_in_four = Song {
        start: 0.0,
        end: 10.0,
        bpm: 120.0,
        bars: vec![0.0, 2.0, 4.0],
        energy: vec![0.5; 3],
        per_bar: 3,
        ..Song::default()
    };
    assert_eq!(spaced_in_four.beats_per_bar(), 3.0, "the metre heard wins");
    let odd = Song {
        per_bar: 7,
        ..spaced_in_four.clone()
    };
    assert_eq!(odd.beats_per_bar(), 4.0, "not a metre lumap hears");
    let beatless = Song {
        bpm: 0.0,
        ..spaced_in_four.clone()
    };
    assert_eq!(beatless.beats_per_bar(), 4.0);
    let one_bar = Song {
        bars: vec![0.0],
        per_bar: 0,
        ..spaced_in_four
    };
    assert_eq!(one_bar.beats_per_bar(), 4.0);
    // A waltz after a song in four fades in over one of its bars: three beats, 1.5 s at 120.
    let waltz = Song {
        start: 24.4,
        end: 48.9,
        bpm: 120.0,
        bars: (0..16).map(|i| 24.9 + f64::from(i) * 1.5).collect(),
        energy: vec![0.5; 16],
        per_bar: 3,
        ..Song::default()
    };
    let score = Score {
        songs: vec![song(0.0, 120.0, 12), waltz],
    };
    let all = moments(&score, 60.0);
    let comes_in = all.iter().find(|m| (m.at - 24.4).abs() < 1e-9).unwrap();
    assert_eq!(comes_in.what, What::Scene(Tier::Mid), "{comes_in:?}");
    assert!((comes_in.fade - 1.5).abs() < 1e-9, "{comes_in:?}");
}
