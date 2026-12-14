#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::ambient::zones::GAP;
use lumap_core::project::demo_project;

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
fn every_atmosphere_has_a_name_a_line_a_sound_and_a_lamp() {
    for preset in AmbientPreset::ALL {
        assert!(preset.label().is_ascii() && !preset.label().is_empty());
        assert!(preset.blurb().is_ascii() && !preset.blurb().is_empty());
        assert!(Soundscape::ALL.contains(&preset.soundscape()));
        assert!(StylePack::ALL.contains(&preset.style_pack()));
        assert_ne!(preset.lamp(), [0, 0, 0]);
        // The look it names is one lumap has, so its fallback colour is never what shows.
        assert!(
            lumap_core::looks::find(preset.recipe().look).is_some(),
            "{preset:?}"
        );
    }
    let sounds: std::collections::HashSet<_> =
        AmbientPreset::ALL.iter().map(|p| p.soundscape()).collect();
    assert_eq!(sounds.len(), AmbientPreset::ALL.len(), "each its own sound");
}

#[test]
fn on_one_surface_the_widgets_get_zones_that_never_overlap_over_a_backdrop() {
    for preset in AmbientPreset::ALL {
        let mut e = one_surface_room();
        let wall = e.project.surfaces[0].id.clone();
        let made = lay_atmosphere(&mut e.project, preset, &flat);
        let a = &e.project.ambient;
        assert_eq!(made, a.pieces.len(), "{preset:?}");
        assert_eq!(made, 1 + preset.recipe().widgets.len(), "{preset:?}");
        assert!(a.pieces.iter().all(|piece| piece.surface == wall));

        // The look is behind everything, the whole surface, a backdrop, with the sound.
        let look = &a.pieces[0];
        assert_eq!(look.id, PIECE_IDS[0]);
        assert!(look.backdrop && look.zone.is_none());
        let sound = look.sound.as_ref().unwrap();
        assert_eq!(Soundscape::of(&sound.path), Some(preset.soundscape()));

        // Each widget keeps to its own zone, inside the surface, clear of the others.
        let zones: Vec<_> = a.pieces[1..].iter().map(|p| p.zone.unwrap()).collect();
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
        assert_eq!(lamp.ambient_lamp, AmbientLampMode::Fixed);
        assert_eq!(lamp.ambient_rgb, preset.lamp());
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
    assert_eq!(pieces[0].surface, surfaces[0]);
    // Warm room has two widgets; with one other surface they share it, in zones.
    let others = &surfaces[1..];
    for (i, piece) in pieces[1..].iter().enumerate() {
        assert_eq!(piece.surface, others[i % others.len()]);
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
    let clock = e.project.ambient.piece(PIECE_IDS[1]).unwrap();
    let z = clock.zone.unwrap();
    // The orbit clock wants to sit at y 0.3; soft below the top quarter, it rises.
    let mut soft = one_surface_room();
    lay_atmosphere(&mut soft.project, AmbientPreset::CalmNight, &flat);
    let anywhere = soft
        .project
        .ambient
        .piece(PIECE_IDS[1])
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
fn nowhere_to_put_it_makes_nothing() {
    let mut p = Project::default();
    assert_eq!(lay_atmosphere(&mut p, AmbientPreset::WarmRoom, &flat), 0);
    assert!(p.ambient.pieces.is_empty() && !p.ambient.enabled);
}
