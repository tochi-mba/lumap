#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::ambient::zones::GAP;
use lumap_core::game::{AmbientLampMode, LampEffect};
use lumap_core::haptics::breath::BreathPace;
use lumap_core::project::{demo_project, ClockFace, WidgetKind};
use lumap_core::style_pack::StylePack;
use lumap_core::sun::{SunSchedule, SunTimes};
use lumap_sources::soundscape::Soundscape;

/// The demo show with only its first surface: a room mapped as one wall.
fn one_surface_room() -> Editor {
    let mut p = demo_project();
    p.surfaces.truncate(1);
    p.ambient.pieces.clear();
    Editor::new(p, None)
}

fn flat(_: &str) -> Sharpness {
    Sharpness::flat()
}

#[test]
fn every_atmosphere_has_a_name_a_line_a_lamp_and_looks_lumap_has() {
    let seasons = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];
    for preset in AmbientPreset::ALL {
        assert!(preset.label().is_ascii() && !preset.label().is_empty());
        assert!(preset.blurb().is_ascii() && !preset.blurb().is_empty());
        assert!(StylePack::ALL.contains(&preset.style_pack()));
        assert_ne!(preset.lamp(), [0, 0, 0]);
        // Every look it names, in every season, is one lumap has, so its fallback colour is
        // never what shows.
        for season in seasons {
            for look in preset.recipe().backdrop.looks(season) {
                assert!(lumap_core::looks::find(look).is_some(), "{preset:?} {look}");
            }
        }
        // Its widgets each have their own piece id, apart from the looks'.
        let mut ids: Vec<&str> = PIECE_IDS[..preset.recipe().backdrop.pieces()].to_vec();
        ids.extend(preset.recipe().widgets.iter().map(|w| w.0.id()));
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{preset:?}");
    }
    let labels: std::collections::HashSet<_> =
        AmbientPreset::ALL.iter().map(|p| p.label()).collect();
    assert_eq!(labels.len(), AmbientPreset::ALL.len());
    // Every built-in sound is some atmosphere's; the listening room keeps quiet for the music.
    for scape in Soundscape::ALL {
        assert!(
            AmbientPreset::ALL
                .iter()
                .any(|p| p.soundscape() == Some(scape)),
            "{scape:?}"
        );
    }
    assert_eq!(AmbientPreset::ListeningLounge.soundscape(), None);
}

#[test]
fn the_seasons_follow_the_calendar_and_turn_round_in_the_south() {
    assert_eq!(month_of_day(0), 1, "1 January 1970");
    assert_eq!(month_of_day(20_801), 12, "14 December 2026");
    assert_eq!(month_of_day(19_782), 2, "29 February 2024");
    assert_eq!(month_of_day(19_783), 3, "1 March 2024");
    assert_eq!(month_of_day(-1), 12, "31 December 1969");
    assert_eq!(Season::of_month(4, false), Season::Spring);
    assert_eq!(Season::of_month(7, false), Season::Summer);
    assert_eq!(Season::of_month(10, false), Season::Autumn);
    assert_eq!(Season::of_month(1, false), Season::Winter);
    assert_eq!(Season::of_month(12, false), Season::Winter);
    assert_eq!(Season::of_month(1, true), Season::Summer);
    assert_eq!(Season::of_month(4, true), Season::Autumn);
    assert_eq!(Season::of_month(7, true), Season::Winter);
    assert_eq!(Season::of_month(10, true), Season::Spring);
    assert_eq!(Season::Winter.look(), "Frost crystal");
    assert_eq!(Season::Spring.look(), "Cherry blossoms");
}

#[test]
fn on_one_surface_the_widgets_get_zones_that_never_overlap_over_a_backdrop() {
    for preset in AmbientPreset::ALL {
        let mut e = one_surface_room();
        let wall = e.project.surfaces[0].id.clone();
        let made = lay_atmosphere(&mut e.project, preset, &flat);
        let a = &e.project.ambient;
        let looks = preset.recipe().backdrop.pieces();
        assert_eq!(made, a.pieces.len(), "{preset:?}");
        assert_eq!(made, looks + preset.recipe().widgets.len(), "{preset:?}");
        assert!(a.pieces.iter().all(|piece| piece.surface == wall));

        // The looks are behind everything, the whole surface, backdrops, with the sound.
        for (i, look) in a.pieces[..looks].iter().enumerate() {
            assert_eq!(look.id, PIECE_IDS[i]);
            assert!(look.backdrop && look.zone.is_none());
            let sound = look.sound.as_ref().map(|s| Soundscape::of(&s.path));
            assert_eq!(sound, preset.soundscape().map(Some), "{preset:?}");
        }

        // Each widget keeps to its own zone, inside the surface, clear of the others.
        let zones: Vec<_> = a.pieces[looks..].iter().map(|p| p.zone.unwrap()).collect();
        for (i, z) in zones.iter().enumerate() {
            assert!(z.x >= GAP - 1e-9 && z.right() <= 1.0 - GAP + 1e-9, "{z:?}");
            assert!(z.y >= GAP - 1e-9 && z.bottom() <= 1.0 - GAP + 1e-9, "{z:?}");
            for other in &zones[i + 1..] {
                assert!(
                    !z.overlaps(*other, GAP - 1e-9),
                    "{preset:?}: {z:?} {other:?}"
                );
            }
        }
        // Every piece shows a source made for it, and the project is whole.
        for piece in &a.pieces {
            assert!(piece.source.starts_with(OWN_SOURCE));
            assert!(e.project.source(&piece.source).is_some());
        }
        assert!(
            e.project.validate().iter().all(|i| !i.error),
            "{:?}",
            e.project.validate()
        );

        // The scene comes between shows, in the atmosphere's style, with its lamp.
        assert!(a.enabled);
        assert_eq!(a.style_pack, Some(preset.style_pack()));
        let lamp = e.project.game.lightbar;
        assert_eq!(lamp.ambient_lamp, preset.lamp_mode());
        assert_eq!(lamp.ambient_rgb, preset.lamp());
        assert_eq!(lamp.effect, preset.lamp_effect());
        assert_eq!(
            lamp.rgb,
            demo_project().game.lightbar.rgb,
            "the show's own colour stays"
        );
    }
}

#[test]
fn with_more_surfaces_each_widget_has_one_of_its_own() {
    let mut p = demo_project();
    p.ambient.pieces.clear();
    let surfaces: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
    assert!(surfaces.len() >= 2);
    lay_atmosphere(&mut p, AmbientPreset::WarmRoom, &flat);
    let pieces = &p.ambient.pieces;
    assert_eq!(
        pieces.len(),
        1 + AmbientPreset::WarmRoom.recipe().widgets.len()
    );
    let backdrop = pieces[0].surface.as_str();
    assert_eq!(backdrop, "wall-right");
    // Warm room puts widgets on non-backdrop surfaces; alone on a surface keeps no zone,
    // sharing one assigns non-overlapping zones.
    for piece in &pieces[1..] {
        assert!(surfaces.contains(&piece.surface));
        assert_ne!(piece.surface.as_str(), backdrop);
        let alone = pieces[1..]
            .iter()
            .filter(|q| q.surface == piece.surface)
            .count()
            == 1;
        assert_eq!(piece.zone.is_none(), alone, "{piece:?}");
    }
}

#[test]
fn a_zone_goes_where_the_projector_is_sharp() {
    let mut e = one_surface_room();
    // Only the top quarter of the surface is sharp.
    let top = |_: &str| {
        let mut cells = vec![0.0; 16];
        cells[..4].fill(1.0);
        Sharpness::new(4, 4, cells)
    };
    lay_atmosphere(&mut e.project, AmbientPreset::CalmNight, &top);
    // The clock's piece: the first two ids are the day and the night look.
    let clock = e.project.ambient.piece(PIECE_IDS[2]).unwrap();
    let z = clock.zone.unwrap();
    // The orbit clock wants to sit at y 0.3; soft below the top quarter, it rises.
    let mut soft = one_surface_room();
    lay_atmosphere(&mut soft.project, AmbientPreset::CalmNight, &flat);
    let anywhere = soft
        .project
        .ambient
        .piece(PIECE_IDS[2])
        .unwrap()
        .zone
        .unwrap();
    assert!(z.centre().y < anywhere.centre().y, "{z:?} {anywhere:?}");
}

#[test]
fn an_atmosphere_is_one_undo_step_and_undo_brings_back_scene_and_lamp() {
    let mut e = one_surface_room();
    let wall = e.project.surfaces[0].id.clone();
    let before_scene = e.project.ambient.clone();
    let before_lamp = e.project.game.lightbar;
    let steps = e.history.undo_len();
    assert!(e.apply_ambient_preset(AmbientPreset::DeskFocus));
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.history.undo_label(), Some("Apply Desk focus atmosphere"));
    assert_eq!(e.project.ambient.pieces.len(), 4);
    assert!(e.project.ambient.pieces.iter().all(|p| p.surface == wall));
    assert!(e.ambient.asked_for(), "shown at once before going live");
    assert!(e.undo());
    assert_eq!(e.project.ambient, before_scene);
    assert_eq!(e.project.game.lightbar, before_lamp);
    assert!(e
        .project
        .sources
        .iter()
        .all(|s| !s.id.starts_with(OWN_SOURCE)));
    // A second atmosphere replaces the first, leaving none of its sources behind.
    e.apply_ambient_preset(AmbientPreset::DeskFocus);
    e.apply_ambient_preset(AmbientPreset::CalmNight);
    assert_eq!(e.project.ambient.pieces.len(), 2);
    let own = e
        .project
        .sources
        .iter()
        .filter(|s| s.id.starts_with(OWN_SOURCE))
        .count();
    assert_eq!(own, 2);
}

#[test]
fn an_atmosphere_works_live_and_waits_while_a_show_runs() {
    let mut e = one_surface_room();
    e.enter_show_mode();
    assert!(e.show_mode);
    let surfaces = e.project.surfaces.clone();
    assert!(e.apply_ambient_preset(AmbientPreset::RainyDay));
    assert_eq!(e.project.ambient.pieces.len(), 3);
    assert_eq!(e.project.surfaces, surfaces, "a live show's surfaces stay");
    assert_eq!(
        e.project.game.lightbar.ambient_rgb,
        AmbientPreset::RainyDay.lamp()
    );
    // Nothing runs: the room is the ambient scene's, and it shows at once.
    assert!(e.ambient.asked_for());

    // A live show with no surface has nowhere to put one, and says so.
    let mut empty = Editor::new(Project::default(), None);
    empty.show_mode = true;
    assert!(!empty.apply_ambient_preset(AmbientPreset::WarmRoom));
    assert!(empty.project.surfaces.is_empty());
    assert!(
        empty.status.contains("Map a surface first"),
        "{}",
        empty.status
    );
}

#[test]
fn an_atmosphere_put_up_live_is_kept_in_the_show_file_with_its_lamp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room.lumap.toml");
    let mut p = demo_project();
    p.ambient.pieces.clear();
    p.save(&path).unwrap();
    let mut e = Editor::open(&path).unwrap();
    e.enter_show_mode();
    assert!(e.apply_ambient_preset(AmbientPreset::CalmNight));
    assert!(e.write_kept(f64::INFINITY));
    let kept = Project::load(&path).unwrap();
    assert_eq!(kept.ambient, e.project.ambient);
    assert_eq!(kept.game.lightbar.ambient_lamp, AmbientLampMode::Fixed);
    assert_eq!(
        kept.game.lightbar.ambient_rgb,
        AmbientPreset::CalmNight.lamp()
    );
}

#[test]
fn an_empty_show_gets_a_projector_and_a_surface_in_the_same_step() {
    let mut e = Editor::new(Project::default(), None);
    let steps = e.history.undo_len();
    assert!(e.apply_ambient_preset(AmbientPreset::WarmRoom));
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.project.outputs.len(), 1);
    assert_eq!(e.project.surfaces.len(), 1);
    assert_eq!(e.project.ambient.pieces.len(), 3);
    assert!(e.undo());
    assert!(e.project.outputs.is_empty() && e.project.surfaces.is_empty());
    assert!(e.project.ambient.pieces.is_empty());
}

#[test]
fn every_atmosphere_goes_up_in_one_undo_step_and_the_show_stays_whole() {
    for preset in AmbientPreset::ALL {
        let mut e = one_surface_room();
        let before_lamp = e.project.game.lightbar;
        let steps = e.history.undo_len();
        assert!(e.apply_ambient_preset(preset), "{preset:?}");
        assert_eq!(e.history.undo_len(), steps + 1, "{preset:?}");
        let label = format!("Apply {} atmosphere", preset.label());
        assert_eq!(e.history.undo_label(), Some(label.as_str()));
        assert!(
            e.project.validate().iter().all(|i| !i.error),
            "{preset:?}: {:?}",
            e.project.validate()
        );
        // Every piece and layer shows a source that is there.
        for piece in &e.project.ambient.pieces {
            assert!(e.project.source(&piece.source).is_some(), "{piece:?}");
            for layer in &piece.layers {
                assert!(e.project.source(&layer.source).is_some(), "{layer:?}");
            }
        }
        assert!(e.undo());
        assert!(e.project.ambient.pieces.is_empty(), "{preset:?}");
        assert_eq!(e.project.game.lightbar, before_lamp, "{preset:?}");
    }
}

#[test]
fn the_loft_shows_sun_shafts_by_day_and_a_nebula_by_night_on_each_days_sun() {
    let mut e = one_surface_room();
    lay_atmosphere(&mut e.project, AmbientPreset::LivingLoft, &flat);
    let p = &e.project;
    assert_eq!(
        p.ambient.sun_schedule,
        SunSchedule::Solar,
        "kept by the sun"
    );
    let (day, night) = (&p.ambient.pieces[0], &p.ambient.pieces[1]);
    let shows = |hour: f64, sun: Option<SunTimes>| -> Vec<String> {
        p.ambient_pieces_at_with_sun(Some(hour), sun)
            .iter()
            .filter(|(q, _)| q.backdrop)
            .map(|(q, _)| q.id.clone())
            .collect()
    };
    let june = Some(SunTimes {
        sunrise: 4.75,
        sunset: 21.3,
    });
    let december = Some(SunTimes {
        sunrise: 8.1,
        sunset: 15.9,
    });
    // One backdrop at every hour of either day, never none and never both.
    for sun in [june, december, None] {
        for k in 0..96 {
            let hour = f64::from(k) / 4.0;
            assert_eq!(shows(hour, sun).len(), 1, "{hour} {sun:?}");
        }
    }
    let (d, n) = (vec![day.id.clone()], vec![night.id.clone()]);
    assert_eq!(shows(12.0, december), d);
    assert_eq!(shows(23.0, december), n);
    // The same hours fall either side of the day as the sun moves through the year.
    assert_eq!(shows(17.0, june), d);
    assert_eq!(shows(17.0, december), n);
    assert_eq!(shows(6.5, june), d);
    assert_eq!(shows(6.5, december), n);
    // With no sun to go by, the named parts keep their usual hours.
    assert_eq!(shows(12.0, None), d);
    assert_eq!(shows(19.0, None), n);

    let drawn = |id: &str| p.source(id).map(|s| s.kind.clone());
    let sun = lumap_core::looks::find("Sun shafts").unwrap().source_kind();
    let nebula = lumap_core::looks::find("Solar nebula")
        .unwrap()
        .source_kind();
    assert_eq!(drawn(&day.source), Some(sun));
    assert_eq!(drawn(&night.source), Some(nebula));
    assert_eq!(p.game.lightbar.ambient_lamp, AmbientLampMode::DayCycle);
    // The day's agenda is on the wall beside a sun horizon clock.
    assert!(p.ambient.piece(PIECE_IDS[8]).is_some());
    let clock = p.ambient.piece(PIECE_IDS[2]).unwrap();
    assert!(matches!(
        drawn(&clock.source),
        Some(SourceKind::Clock {
            face: ClockFace::SolarHorizon,
            ..
        })
    ));
}

#[test]
fn the_suites_put_up_the_art_clocks_the_room_widgets_and_the_style_packs() {
    type Wants = &'static [(WidgetKind, &'static str)];
    let cases: [(AmbientPreset, ClockFace, Wants, StylePack); 5] = [
        (
            AmbientPreset::LivingLoft,
            ClockFace::SolarHorizon,
            &[(WidgetKind::DayAgenda, "")],
            StylePack::Gallery,
        ),
        (
            AmbientPreset::ListeningLounge,
            ClockFace::Analog,
            &[
                (WidgetKind::AudioScope, "vinyl"),
                (WidgetKind::KineticType, ""),
            ],
            StylePack::Horology,
        ),
        (
            AmbientPreset::Sanctuary,
            ClockFace::Word,
            &[(WidgetKind::BreathPacer, "coherent")],
            StylePack::Organic,
        ),
        (
            AmbientPreset::CommandStudio,
            ClockFace::Bauhaus,
            &[(WidgetKind::SystemHud, ""), (WidgetKind::StatusTiles, "")],
            StylePack::Synthwave,
        ),
        (
            AmbientPreset::SeasonalHearth,
            ClockFace::SplitFlip,
            &[(WidgetKind::HabitGrid, "")],
            StylePack::Cinema,
        ),
    ];
    for (preset, face, widgets, pack) in cases {
        let mut e = one_surface_room();
        lay_atmosphere(&mut e.project, preset, &flat);
        let p = &e.project;
        assert_eq!(p.ambient.style_pack, Some(pack), "{preset:?}");
        let kinds: Vec<SourceKind> = p
            .ambient
            .pieces
            .iter()
            .filter_map(|q| p.source(&q.source))
            .map(|s| s.kind.clone())
            .collect();
        let faces: Vec<ClockFace> = kinds
            .iter()
            .filter_map(|k| match k {
                SourceKind::Clock { face, .. } => Some(*face),
                _ => None,
            })
            .collect();
        assert_eq!(faces, vec![face], "{preset:?}");
        for (kind, mode) in widgets {
            let cfg = kinds
                .iter()
                .find_map(|k| match k {
                    SourceKind::Widget(c) if c.kind == *kind => Some(c),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{preset:?} has no {kind:?}"));
            if !mode.is_empty() {
                assert_eq!(cfg.mode_name(), *mode, "{preset:?}");
            }
        }
    }
    // The stand-ins are gone: no now-playing bar in the vinyl room, no device line, timer or
    // pulse clock in the studio, no quote under the breath.
    for (preset, gone) in [
        (AmbientPreset::ListeningLounge, PIECE_IDS[3]),
        (AmbientPreset::CommandStudio, PIECE_IDS[4]),
        (AmbientPreset::CommandStudio, PIECE_IDS[7]),
        (AmbientPreset::Sanctuary, PIECE_IDS[6]),
        (AmbientPreset::LivingLoft, PIECE_IDS[5]),
    ] {
        let mut e = one_surface_room();
        lay_atmosphere(&mut e.project, preset, &flat);
        assert!(e.project.ambient.piece(gone).is_none(), "{preset:?} {gone}");
    }
}

#[test]
fn the_studio_lamp_flashes_when_a_status_tile_needs_eyes() {
    let mut e = one_surface_room();
    assert!(e.apply_ambient_preset(AmbientPreset::CommandStudio));
    e.eval_lamp(0.0);
    assert_eq!(
        e.rules.notice_lightbar, None,
        "the tiles as they were put up"
    );
    let tiles = format!("{OWN_SOURCE}{}", PIECE_IDS[13]);
    let source = e.project.sources.iter_mut().find(|s| s.id == tiles);
    let Some(SourceKind::Widget(cfg)) = source.map(|s| &mut s.kind) else {
        panic!("the studio has status tiles");
    };
    cfg.text = "Front door: Open\nWasher: Done".into();
    e.eval_lamp(0.1);
    assert!(e.rules.notice_lightbar.is_some(), "the desk lamp flashed");
}

#[test]
fn the_hearth_carries_the_season_as_a_layer() {
    for (season, look) in [
        (Season::Spring, "Cherry blossoms"),
        (Season::Autumn, "Sky lanterns"),
        (Season::Winter, "Frost crystal"),
    ] {
        let mut e = one_surface_room();
        let when = When { season };
        let made = lay_atmosphere_when(&mut e.project, AmbientPreset::SeasonalHearth, &flat, when);
        assert_eq!(made, 4, "embers, a clock, a habit grid and what is playing");
        let hearth = &e.project.ambient.pieces[0];
        assert_eq!(hearth.layers.len(), 1);
        let layer = &hearth.layers[0];
        let drawn = e.project.source(&layer.source).unwrap().kind.clone();
        assert_eq!(
            drawn,
            lumap_core::looks::find(look).unwrap().source_kind(),
            "{season:?}"
        );
        assert!(layer.visible && layer.opacity > 0.0 && layer.opacity < 1.0);
        assert_eq!(e.project.game.lightbar.effect, LampEffect::Candle);
    }
    // A second hearth replaces the first season's layer source rather than adding one.
    let mut e = one_surface_room();
    let winter = When {
        season: Season::Winter,
    };
    lay_atmosphere_when(&mut e.project, AmbientPreset::SeasonalHearth, &flat, winter);
    let count = e.project.sources.len();
    lay_atmosphere_when(&mut e.project, AmbientPreset::SeasonalHearth, &flat, winter);
    assert_eq!(e.project.sources.len(), count);
}

#[test]
fn the_sanctuary_breathes_and_the_listening_room_glows_with_the_music() {
    let mut e = one_surface_room();
    assert!(e.apply_ambient_preset(AmbientPreset::Sanctuary));
    let lamp = e.project.game.lightbar;
    assert_eq!(lamp.effect, LampEffect::BreathSync);
    assert!(lamp.breath_rumble, "the controller can feel each breath");
    // The lamp and the rumble breathe with the coherent pacer on the wall.
    assert_eq!(e.wall_breath_pace(), Some(BreathPace::Coherent));
    let sound = e.project.ambient.pieces[0].sound.as_ref().unwrap();
    assert_eq!(Soundscape::of(&sound.path), Some(Soundscape::Tanpura));

    // The next atmosphere sets the lamp its own way, the breath rumble with it.
    assert!(e.apply_ambient_preset(AmbientPreset::ListeningLounge));
    let lamp = e.project.game.lightbar;
    assert_eq!(lamp.effect, LampEffect::AudioPulse);
    assert!(!lamp.breath_rumble);
    assert!(e.project.ambient.pieces.iter().all(|p| p.sound.is_none()));
}

#[test]
fn nowhere_to_put_it_makes_nothing() {
    let mut p = Project::default();
    assert_eq!(lay_atmosphere(&mut p, AmbientPreset::WarmRoom, &flat), 0);
    assert!(p.ambient.pieces.is_empty() && !p.ambient.enabled);
}

#[test]
fn warm_room_places_by_part_skipping_switch_and_hidden() {
    use lumap_core::autoshow::SurfacePart;
    use std::collections::BTreeMap;

    let mut p = demo_project();
    let mut switch = p.surfaces[0].clone();
    switch.id = "light_switch".into();
    switch.warp = lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.05, 0.0),
            Vec2::new(0.05, 0.05),
            Vec2::new(0.0, 0.05),
        ],
    });
    let mut hidden = p.surfaces[0].clone();
    hidden.id = "hidden_wall".into();
    hidden.visible = false;
    let wall_id = p.surfaces[0].id.clone();
    let read_id = p.surfaces[1].id.clone();
    p.surfaces.insert(0, hidden);
    p.surfaces.insert(0, switch);

    let parts = BTreeMap::from([
        ("light_switch".into(), SurfacePart::Spark),
        ("hidden_wall".into(), SurfacePart::Stage),
        (wall_id.clone(), SurfacePart::Stage),
        (read_id.clone(), SurfacePart::ReadingPlace),
    ]);
    let made = lay_atmosphere_with_parts(
        &mut p,
        AmbientPreset::WarmRoom,
        &flat,
        When::default(),
        &parts,
    );
    assert!(made >= 2);
    assert_eq!(p.ambient.pieces[0].surface, wall_id);
    assert!(p
        .ambient
        .pieces
        .iter()
        .all(|q| q.surface != "light_switch" && q.surface != "hidden_wall"));
}

#[test]
fn scan_measured_surface_cards_drive_assignment_and_never_force_light_adapt() {
    use lumap_core::autoshow::SurfacePart;
    use std::collections::BTreeMap;

    let mut p = demo_project();
    p.ambient.adapt_to_room_light = false;
    let first = p.surfaces[0].id.clone();
    let second = p.surfaces[1].id.clone();
    let mut cards = lumap_core::autoshow::surface_cards(&p);
    for c in &mut cards {
        if c.id == first {
            c.flat = Some(0.15);
            c.gives_back = Some(0.2);
            c.sharp = Some(0.4);
        } else if c.id == second {
            c.flat = Some(0.98);
            c.gives_back = Some(0.92);
            c.sharp = Some(0.9);
        }
    }
    let parts = BTreeMap::from([
        (first.clone(), SurfacePart::ReadingPlace),
        (second.clone(), SurfacePart::ReadingPlace),
    ]);
    let made = lay_atmosphere_with_cards_and_parts(
        &mut p,
        AmbientPreset::CalmNight,
        &flat,
        When::default(),
        &cards,
        &parts,
    );
    assert!(made >= 2);
    assert_eq!(p.ambient.pieces[0].surface, second);
    assert!(!p.ambient.adapt_to_room_light);
    assert_eq!(p.ambient.level, 0.72);
}

#[test]
fn widgets_dodge_unreached_tvs_keep_dark_clutter_and_ledges() {
    use lumap_core::warp::{Quad, WarpKind};
    use lumap_vision::room_features::{FeatureKind, RoomFeature};
    use lumap_vision::Gray;

    let mut e = one_surface_room();
    let proj_id = e.project.surfaces[0].output.clone();
    let mut scan = crate::scan::leaning_scan(&proj_id);
    e.project.surfaces[0].warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ],
    });
    // Mark right half of the unreached mask (TV) dark, plus a keep-dark feature and sure ledge.
    let (mw, mh) = (scan.map.cam_w.max(8), scan.map.cam_h.max(8));
    scan.unreached.mask = Gray::from_fn(mw, mh, |x, _| if x > mw / 2 { 255 } else { 0 });
    scan.features.push(RoomFeature::from_outline(
        "clutter-1",
        FeatureKind::Clutter,
        vec![
            Vec2::new(0.55, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 0.6),
            Vec2::new(0.55, 0.6),
        ],
    ));
    if let Some(f) = scan.features.last_mut() {
        f.keep_dark = true;
    }
    scan.features.push(RoomFeature::from_outline(
        "ledge-1",
        FeatureKind::Ledge,
        vec![
            Vec2::new(0.4, 0.45),
            Vec2::new(1.0, 0.45),
            Vec2::new(1.0, 0.55),
            Vec2::new(0.4, 0.55),
        ],
    ));
    e.scans.put(scan);
    let sharp = e.surface_sharpness();
    let wall_id = e.project.surfaces[0].id.clone();
    let grid = sharp.get(&wall_id).unwrap();
    // Obstacle cell inside the clutter box must be hard-blocked at 0.0, not SOFT.
    assert_eq!(grid.at(Vec2::new(0.8, 0.3)), 0.0);
    assert_eq!(grid.at(Vec2::new(0.7, 0.5)), 0.0);
    let want = lumap_core::ambient::zones::Want {
        w: 0.2,
        h: 0.2,
        anchor: Vec2::new(0.8, 0.3),
    };
    let placed = lumap_core::ambient::zones::place(want, &[], grid).unwrap();
    assert!(placed.centre().x < 0.55, "dodged blocked zone: {placed:?}");
}

#[test]
fn scanned_rooms_attach_aligned_room_fx_layers_while_unscanned_fallback_cleanly() {
    let mut p = one_surface_room().project;
    let proj_id = p.surfaces[0].output.clone();
    p.surfaces[0].warp = lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.9, 0.15),
            Vec2::new(0.85, 0.9),
            Vec2::new(0.12, 0.88),
        ],
    });
    lay_atmosphere(&mut p, AmbientPreset::WarmRoom, &flat);
    attach_room_fx_layers(
        &mut p,
        AmbientPreset::WarmRoom,
        When::default(),
        &HashSet::new(),
    );
    assert!(p.ambient.pieces[0]
        .layers
        .iter()
        .all(|l| l.id != ROOM_FX_LAYER));

    let ready = HashSet::from([proj_id.clone()]);
    attach_room_fx_layers(&mut p, AmbientPreset::WarmRoom, When::default(), &ready);
    let fx_layer = p.ambient.pieces[0]
        .layers
        .iter()
        .find(|l| l.id == ROOM_FX_LAYER)
        .unwrap();
    assert_eq!(fx_layer.blend_mode, BlendMode::Screen);
    let fx_src = p.source(&fx_layer.source).unwrap();
    assert!(matches!(
        &fx_src.kind,
        SourceKind::Room {
            projector,
            effect: lumap_core::project::RoomEffect::Lanterns,
            tuning,
            ..
        } if projector == &proj_id && tuning.respect_clutter
    ));
    let built = p.with_ambient(1.0);
    let built_fx = built
        .surfaces
        .iter()
        .find(|s| s.id.ends_with(&format!("-layer-{ROOM_FX_LAYER}")))
        .unwrap();
    assert_eq!(
        built_fx.source_quad,
        Some(p.surfaces[0].warp.outer_corners())
    );
}

#[test]
fn pale_walls_keep_widget_primary_bright() {
    let pale = lumap_core::style_pack::RoomColour::from_rgb([0.9, 0.88, 0.82]);
    let resolved = lumap_core::style_pack::PackStyle::resolve(StylePack::Minimal, Some(pale));
    let l = lumap_core::style_pack::srgb_to_oklab([
        resolved.primary[0],
        resolved.primary[1],
        resolved.primary[2],
    ])[0];
    assert!(l >= 0.80, "pale wall darkened primary to {l}");
}
