//! Step 3, Content, through the real UI: the library's tiles, filters, drag-and-drop onto the
//! canvas, and the right-click menu of content already in the show.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::library_menu::{INSPECT, REMOVE};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::demo_project;

fn on_content() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    h
}

fn source_of(h: &Harness<'static, LumapApp>, surface: &str) -> String {
    h.state()
        .editor
        .project
        .surface(surface)
        .unwrap()
        .source
        .clone()
}

#[test]
fn a_tile_goes_on_the_selected_surface_or_on_the_whole_projector() {
    let mut h = on_content();
    assert!(h.query_by_label("Library").is_some());
    let right = source_of(&h, "wall-right");
    // Nothing selected: every surface on the current projector.
    click(&mut h, "Campfire");
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");
    assert_eq!(
        source_of(&h, "wall-right"),
        right,
        "the other projector is untouched"
    );
    // A selected surface takes the tile alone.
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Anniversary");
    assert_eq!(source_of(&h, "logo"), "look-anniversary");
    assert_eq!(source_of(&h, "wall-right"), right);
    click(&mut h, "White");
    assert!(
        source_of(&h, "logo").starts_with("solid")
            || source_of(&h, "logo").starts_with("light-white"),
        "{}",
        source_of(&h, "logo")
    );
    // A Set up card goes over the show: first click opens it without overwriting "logo",
    // second click closes it cleanly.
    tool_tests::windows_apart(&h.ctx);
    click(&mut h, "Is it sharp?");
    assert!(h.state().editor.tool_stage_active());
    assert!(
        source_of(&h, "logo").starts_with("solid")
            || source_of(&h, "logo").starts_with("light-white")
    );
    click(&mut h, "Is it sharp?");
    assert!(!h.state().editor.tool_stage_active());
    // One undo puts the look back before White.
    click(&mut h, "Undo");
    assert_eq!(source_of(&h, "logo"), "look-anniversary");
}

#[test]
fn the_second_press_of_a_tile_takes_it_off_on_one_surface_on_all_and_for_an_effect() {
    let mut h = on_content();
    let show = |h: &Harness<'static, LumapApp>| h.state().editor.project.clone();
    // On every surface of the projector, as nothing is selected.
    let before = show(&h);
    click(&mut h, "White");
    assert_ne!(show(&h), before);
    click(&mut h, "White");
    assert_eq!(show(&h), before);
    // On one.
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Campfire");
    assert_ne!(show(&h), before);
    click(&mut h, "Campfire");
    assert_eq!(show(&h), before);
    // An effect over the whole wall, which selects its own surface.
    click(&mut h, "Snow that settles");
    assert_ne!(show(&h), before);
    click(&mut h, "Snow that settles");
    assert_eq!(show(&h), before);
    assert!(matches!(&h.state().editor.selection, Selection::Surface { id, .. } if id == "logo"));
    // After another change it is put on again, and takes nothing else away.
    click(&mut h, "White");
    h.state_mut().editor.edit(|p| p.master = 0.5);
    settle(&mut h);
    click(&mut h, "White");
    assert!((show(&h).master - 0.5).abs() < 1e-9);
}

#[test]
fn every_light_tile_turns_on_shows_on_and_keeps_settings_when_pressed_again() {
    use crate::editor::panels::steps::content::ON_HINT;
    use lumap_core::lamps::{light_of, LightShape};
    use lumap_core::params::ParamValue;

    let mut h = on_content();
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Light");

    let prior = source_of(&h, "logo");
    for shape in LightShape::OFFERED {
        let label = shape.label();
        click(&mut h, label);
        let id = source_of(&h, "logo");
        assert_eq!(
            light_of(&h.state().editor.project, &id).map(|l| l.shape),
            Some(shape),
            "{label} should apply {shape:?}"
        );
        h.get_by_label(label).scroll_to_me();
        settle(&mut h);
        h.get_by_label(label).hover();
        h.run_steps(6);
        assert!(
            h.query_all_by_label_contains(ON_HINT).count() >= 1,
            "{label} tile should show {ON_HINT} when active"
        );
        let e = &mut h.state_mut().editor;
        assert!(e.set_param(
            &format!("/source/{id}/brightness"),
            ParamValue::Number(0.42)
        ));
        assert!(e.set_param(&format!("/source/{id}/warmth"), ParamValue::Number(2150.0)));
        assert!(e.set_param(&format!("/source/{id}/softness"), ParamValue::Number(0.75)));
        e.commit();
        settle(&mut h);

        click(&mut h, label);
        assert_eq!(
            source_of(&h, "logo"),
            prior,
            "second click on {label} should take it off"
        );

        click(&mut h, label);
        assert_eq!(
            source_of(&h, "logo"),
            id,
            "third click on {label} should reuse the same light"
        );
        let kept = light_of(&h.state().editor.project, &id).unwrap();
        assert!((kept.brightness - 0.42).abs() < 1e-4, "{label} brightness");
        assert!((kept.warmth_k - 2150.0).abs() < 0.5, "{label} warmth");
        assert!((kept.softness() - 0.75).abs() < 1e-4, "{label} softness");

        click(&mut h, label);
        assert_eq!(source_of(&h, "logo"), prior, "cleanup click on {label}");
    }
}

#[test]
fn filters_narrow_the_library() {
    let mut h = on_content();
    assert!(h.query_by_label("Anniversary").is_some());
    // Hearts, the candle and Written in the steam.
    assert!(h.query_by_label("Romance (3)").is_some());
    click(&mut h, "Looks");
    assert!(h.query_by_label("Anniversary").is_some());
    assert!(h.query_by_label("Is it sharp?").is_none());
    assert!(
        h.query_by_label("Set up").is_some(),
        "the chip is still there"
    );
    click(&mut h, "Set up");
    assert!(h.query_by_label("Is it sharp?").is_some());
    assert!(h.query_by_label("Anniversary").is_none());
    click(&mut h, "Light");
    assert!(h.query_by_label("White").is_some());
    assert!(h.query_by_label("Is it sharp?").is_none());
    click(&mut h, "Project Media");
    assert!(h.query_by_label("In this show").is_some());
    assert!(h.query_by_label("Is it sharp?").is_none());
    click(&mut h, "All");
    assert!(h.query_by_label("Is it sharp?").is_some());
}

#[test]
fn dragging_a_tile_onto_a_surface_on_the_canvas_puts_it_there() {
    let mut h = on_content();
    let canvas = h.state().canvas.last_rect.unwrap();
    // The demo's wall-left covers most of the left projector.
    let target = canvas.center();
    h.get_by_label("Northern lights").scroll_to_me();
    settle(&mut h);
    let tile = h.get_by_label("Northern lights").rect().center();
    drag(&mut h, tile, target);
    assert_eq!(source_of(&h, "wall-left"), "look-northern-lights");
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None
        },
        "the surface that took it is selected"
    );
}

#[test]
fn a_card_dragged_onto_a_surface_is_shown_there_and_the_surface_keeps_its_content() {
    let _settings = settings_guard();
    let mut h = on_content();
    tool_tests::windows_apart(&h.ctx);
    let show = h.state().editor.project.clone();
    let target = h.state().canvas.last_rect.unwrap().center();
    h.get_by_label("Is it sharp?").scroll_to_me();
    settle(&mut h);
    let tile = h.get_by_label("Is it sharp?").rect().center();
    drag(&mut h, tile, target);
    let up = h.state().editor.tool_up().cloned().unwrap();
    assert_eq!(up.surface.as_deref(), Some("wall-left"));
    assert_eq!(h.state().editor.project, show);
}

#[test]
fn content_in_the_show_opens_its_settings_or_is_removed_when_unused() {
    let mut h = on_content();
    // A new generator is in the show but on no surface: its menu removes it.
    click(&mut h, "+ Add");
    click(&mut h, "Generator");
    h.get_all_by_label("Classic").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Generator: Plasma");
    assert!(h.state().editor.project.source("generator").is_some());
    h.get_by_label("generator").scroll_to_me();
    settle(&mut h);
    h.get_by_label("generator").click_secondary();
    settle(&mut h);
    click(&mut h, REMOVE);
    assert!(h.state().editor.project.source("generator").is_none());
    // Content a surface shows cannot be removed; its menu opens its settings.
    click(&mut h, "+ Add");
    click(&mut h, "Clock");
    assert!(h.state().editor.project.source("clock").is_some());
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "clock");
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    h.get_by_label("clock").scroll_to_me();
    settle(&mut h);
    h.get_by_label("clock").click_secondary();
    settle(&mut h);
    click(&mut h, REMOVE);
    assert!(
        h.state().editor.project.source("clock").is_some(),
        "Remove is disabled while a surface shows it"
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    h.get_by_label("clock").scroll_to_me();
    settle(&mut h);
    h.get_by_label("clock").click_secondary();
    settle(&mut h);
    click(&mut h, INSPECT);
    assert_eq!(
        h.state().editor.selection,
        Selection::Source("clock".into())
    );
    assert!(h.query_by_label("Content clock").is_some());
    assert!(h.state().editor.project.source("clock").is_some());
}

#[test]
fn search_empty_state_clears_and_filters_own_sources_out() {
    let mut h = on_content();
    h.state_mut()
        .editor
        .project
        .sources
        .push(lumap_core::project::Source {
            id: format!("{}internal-piece", lumap_core::project::OWN_SOURCE),
            kind: lumap_core::project::SourceKind::Solid { color: [1.0; 4] },
        });
    settle(&mut h);
    assert!(h
        .query_by_label(&format!(
            "{}internal-piece",
            lumap_core::project::OWN_SOURCE
        ))
        .is_none());
    h.state_mut().panels.library.search = "zzznomatchzz".into();
    settle(&mut h);
    assert!(h.query_by_label("No matches").is_some());
    click(&mut h, "Clear search");
    assert!(h.state().panels.library.search.is_empty());
    assert!(h.query_by_label("Anniversary").is_some());
}

#[test]
fn an_occasion_finds_looks_and_a_search_with_no_match_offers_words_that_work() {
    let mut h = on_content();
    h.state_mut().panels.library.search = "halloween".into();
    settle(&mut h);
    assert!(h.query_by_label("Somebody's in there").is_some());
    assert!(
        h.query_by_label("Shadow monsters").is_some(),
        "a room effect"
    );
    assert!(h.query_by_label("Campfire").is_none());
    assert!(h.query_by_label("No matches").is_none());
    h.state_mut().panels.library.search = "dentist".into();
    settle(&mut h);
    assert!(h.query_by_label("No matches").is_some());
    click(&mut h, "party");
    assert_eq!(h.state().panels.library.search, "party");
    assert!(h.query_by_label("Disco floor").is_some());
    assert!(h.query_by_label("No matches").is_none());
}

#[test]
fn search_finds_an_edge_of_the_room_by_its_name() {
    let mut h = on_content();
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    scan.features
        .push(lumap_vision::room_features::RoomFeature {
            normal: [0.0, -1.0],
            score: 0.9,
            name: "Bookshelf ledge, upper left".into(),
            sure: true,
            ..lumap_vision::room_features::RoomFeature::from_outline(
                "bookshelf-lip",
                lumap_vision::room_features::FeatureKind::Ledge,
                vec![
                    Vec2::new(0.1, 0.2),
                    Vec2::new(0.5, 0.2),
                    Vec2::new(0.5, 0.25),
                    Vec2::new(0.1, 0.25),
                ],
            )
        });
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    h.state_mut().panels.library.search = "bookshelf".into();
    settle(&mut h);
    assert!(h
        .query_by_label("Light on Bookshelf ledge, upper left")
        .is_some());
}

#[test]
fn multi_surface_tile_apply_undoes_in_one_step() {
    let mut h = on_content();
    let orig_wall = source_of(&h, "wall-left");
    let orig_logo = source_of(&h, "logo");
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    h.state_mut().editor.extra_selected = vec!["logo".into()];
    settle(&mut h);
    click(&mut h, "White");
    assert_ne!(source_of(&h, "wall-left"), orig_wall);
    assert_ne!(source_of(&h, "logo"), orig_logo);
    click(&mut h, "Undo");
    assert_eq!(source_of(&h, "wall-left"), orig_wall);
    assert_eq!(source_of(&h, "logo"), orig_logo);
}

#[test]
fn every_widget_mote_pet_and_3d_illusions_are_creatable_from_gui() {
    use crate::editor::panels::steps::content::WidgetPreset;
    use lumap_core::project::{SourceKind, WidgetKind};

    // Twelve clocks, music, device and notification widgets, then every room widget kind.
    assert_eq!(WidgetPreset::ALL.len(), 12 + WidgetKind::ALL.len());
    let mut h = on_content();
    click(&mut h, "Widgets");
    for preset in WidgetPreset::ALL {
        assert!(
            h.query_by_label(preset.label()).is_some(),
            "missing widget tile `{}`",
            preset.label()
        );
    }
    for kind in WidgetKind::ALL {
        assert!(
            h.query_by_label(kind.label()).is_some(),
            "no Library tile for the room widget `{}`",
            kind.label()
        );
    }
    click(&mut h, "Day agenda");
    let agenda = source_of(&h, "wall-left");
    assert!(matches!(
        h.state().editor.project.source(&agenda).map(|s| &s.kind),
        Some(SourceKind::Widget(w)) if w.kind == WidgetKind::DayAgenda
    ));
    click(&mut h, "Timer & Pomodoro");
    let src_id = source_of(&h, "wall-left");
    assert!(matches!(
        h.state().editor.project.source(&src_id).map(|s| &s.kind),
        Some(SourceKind::Widget(_))
    ));

    click(&mut h, "Creatures & 3D");
    click(&mut h, "Mote Pet");
    let pet_src = source_of(&h, "wall-left");
    assert!(matches!(
        h.state().editor.project.source(&pet_src).map(|s| &s.kind),
        Some(SourceKind::Pet(_))
    ));

    click(&mut h, "3D Globe");
    let ill_src = source_of(&h, "wall-left");
    assert!(matches!(
        h.state().editor.project.source(&ill_src).map(|s| &s.kind),
        Some(SourceKind::Illusion(_))
    ));
}

#[test]
fn widget_groups_are_unique_keyboard_foldable_and_search_matches_aliases() {
    use crate::editor::panels::steps::content::{WidgetGroup, WidgetPreset};
    use egui_kittest::kittest::NodeT as _;

    let mut h = on_content();
    click(&mut h, "Widgets");

    // Every group header is present with its accessible name and starts expanded,
    // and every preset appears in exactly one group and once in the UI.
    let mut total_grouped = 0usize;
    for group in WidgetGroup::ALL {
        let count = WidgetPreset::ALL
            .into_iter()
            .filter(|p| p.group() == group)
            .count();
        assert!(count > 0, "empty group {}", group.label());
        total_grouped += count;
        let header_label = format!("{} ({count})", group.label());
        let header = h.get_by_label(&header_label);
        assert_eq!(
            header.accesskit_node().data().is_expanded(),
            Some(true),
            "{header_label} should start expanded"
        );
    }
    assert_eq!(total_grouped, WidgetPreset::ALL.len());
    for preset in WidgetPreset::ALL {
        assert_eq!(
            h.query_all_by_label(preset.label()).count(),
            1,
            "`{}` must appear in exactly one group",
            preset.label()
        );
    }

    // Group headers can be reached and folded by keyboard (Space).
    h.get_by_label("Clocks (8)").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Clocks (8)").focus();
    settle(&mut h);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(
        h.get_by_label("Clocks (8)")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
    assert!(h.query_by_label("Pulse clock").is_none());
    assert!(h.query_by_label("Timer & Pomodoro").is_some());

    // Pressing Space again opens the group back up.
    h.get_by_label("Clocks (8)").focus();
    settle(&mut h);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(
        h.get_by_label("Clocks (8)")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert!(h.query_by_label("Pulse clock").is_some());

    // Searching the old alias "Device status" finds the renamed "Battery & Wi-Fi" preset.
    h.state_mut().panels.library.search = "Device status".into();
    settle(&mut h);
    assert!(h.query_by_label("This computer (1)").is_some());
    assert!(h.query_by_label("Battery & Wi-Fi").is_some());
    assert!(h.query_by_label("Clocks (8)").is_none());

    // Searching "tiles" still finds "Split flap clock" after removing jargon from its blurb.
    h.state_mut().panels.library.search = "tiles".into();
    settle(&mut h);
    assert!(h.query_by_label("Split flap clock").is_some());
}

#[test]
fn dragging_snow_onto_canvas_creates_full_frame_room_fx_layer() {
    use lumap_core::project::{RoomEffect, SourceKind};
    use lumap_core::warp::{Quad, WarpKind};

    let mut h = on_content();
    let non_full = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.6, 0.1),
            Vec2::new(0.6, 0.6),
            Vec2::new(0.1, 0.6),
        ],
    });
    h.state_mut().editor.set_warp("wall-left", non_full);
    h.state_mut().editor.commit();
    let orig_wall = source_of(&h, "wall-left");
    settle(&mut h);

    h.get_by_label("Snow that settles").scroll_to_me();
    settle(&mut h);
    let tile = h.get_by_label("Snow that settles").rect().center();
    let target = h.state().canvas.last_rect.unwrap().center();
    drag(&mut h, tile, target);

    assert_eq!(
        source_of(&h, "wall-left"),
        orig_wall,
        "Room FX drop must not hijack a non-full-frame surface quad"
    );
    let room_surf = h
        .state()
        .editor
        .project
        .surfaces_for_output("left")
        .into_iter()
        .find(|s| {
            s.warp == WarpKind::Quad(Quad::full_frame())
                && h.state()
                    .editor
                    .project
                    .source(&s.source)
                    .is_some_and(|src| {
                        matches!(
                            src.kind,
                            SourceKind::Room {
                                effect: RoomEffect::Snow,
                                ..
                            }
                        )
                    })
        });
    assert!(
        room_surf.is_some(),
        "dropping Snow onto canvas must create a full-frame Room FX surface"
    );
}

#[test]
fn magic_wand_pick_surface_creates_surface_from_synthetic_scan_and_trims() {
    let mut h = harness(Editor::new(demo_project(), None));
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    let (w, hh) = (scan.photo.width, scan.photo.height);
    let photo = lumap_vision::Rgba::from_fn(w, hh, |x, y| {
        if x >= w / 4 && x <= (3 * w) / 4 && y >= hh / 4 && y <= (3 * hh) / 4 {
            [210, 210, 210, 255]
        } else {
            [12, 12, 12, 255]
        }
    });
    scan.photo = photo;
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    design_surfaces(&mut h);

    menu(&mut h, "Tools", "Pick a thing in the photo");
    assert!(h
        .query_by_role_and_label(Role::Slider, "Tolerance")
        .is_some());
    assert!(h
        .query_by_role_and_label(Role::Slider, "Edge trim")
        .is_some());
    h.state_mut().canvas.wand_trim_px = -2.0;

    let before = h.state().editor.project.surfaces_for_output(&left).len();
    let center = h.state().canvas.last_rect.unwrap().center();
    h.event(egui::Event::PointerMoved(center));
    h.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    assert!(
        h.state().canvas.picked.is_some(),
        "clicking bright region with Pick Surface must grow an outline"
    );
    click(&mut h, "Make a surface");
    assert_eq!(
        h.state().editor.project.surfaces_for_output(&left).len(),
        before + 1
    );
}

#[test]
fn looks_layout_order_never_jumps_when_scan_completes() {
    let mut h = on_content();
    h.get_by_label("Northern lights").scroll_to_me();
    h.run_steps(24);
    let y_before = h.get_by_label("Northern lights").rect().top();

    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);

    // Even when scan warnings appear in the header, Looks must stay above Room FX and never
    // reorder below Room FX when a scan arrives.
    let y_after = h.get_by_label("Northern lights").rect().top();
    assert!(
        (y_after - y_before).abs() <= 40.0,
        "Looks section reordered unexpectedly when scan arrived: {y_before} -> {y_after}"
    );
    // Room FX ignore the Apply to target: the section says they cover the full wall.
    assert!(h
        .query_by_label(crate::editor::panels::steps::room::FULL_WALL)
        .is_some());
}

#[test]
fn project_media_excludes_internal_looks_and_patterns_and_includes_camera() {
    let mut h = on_content();
    click(&mut h, "Campfire");
    assert!(h.state().editor.project.source("look-campfire").is_some());

    click(&mut h, "Project Media");
    assert!(
        h.query_by_label("look-campfire").is_none(),
        "internal look-* sources must stay out of Project Media"
    );
    assert!(
        h.query_by_label("grid").is_none(),
        "built-in test patterns must stay out of Project Media"
    );
    assert!(
        h.query_by_label("Camera").is_some(),
        "Camera live input belongs in Project Media"
    );
}

#[test]
fn source_settings_show_the_file_name_keep_addresses_in_tooltips_and_open_settings_for_ffmpeg() {
    use lumap_core::project::{Playback, Source, SourceKind};
    let mut h = on_content();
    // Starter mode: a generator's speed has no MIDI chip and no raw address on show.
    h.state_mut().editor.project.sources.push(Source {
        id: "plasma".into(),
        kind: SourceKind::Generator {
            pattern: lumap_core::project::GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    });
    h.state_mut().editor.selection = Selection::Source("plasma".into());
    settle(&mut h);
    assert!(h.query_all_by_label("Animation speed").next().is_some());
    assert!(h
        .query_by_label("MIDI learn /source/plasma/speed")
        .is_none());

    // A video: its file's name, not the whole path, and a way to Settings without ffmpeg.
    h.state_mut().panels.ffmpeg_ok = false;
    h.state_mut().editor.project.sources.push(Source {
        id: "clip".into(),
        kind: SourceKind::Video {
            path: "C:/shows/clips/intro.mp4".into(),
            playback: Playback::default(),
        },
    });
    h.state_mut().editor.selection = Selection::Source("clip".into());
    settle(&mut h);
    assert!(h.query_by_label("File: intro.mp4").is_some());
    assert!(h.query_by_label("Path: C:/shows/clips/intro.mp4").is_none());
    assert!(h
        .query_by_label("OSC: /source/clip/play|loop|speed|restart")
        .is_none());
    assert!(h
        .query_by_label("ffmpeg was not found, so this video cannot play.")
        .is_some());
    click(&mut h, "Open Settings");
    assert!(h.state().panels.settings_open);
}

#[test]
fn a_look_that_moves_with_the_music_says_so_on_its_tile_and_a_still_one_does_not() {
    use crate::editor::panels::steps::content::MOVES_WITH_MUSIC;
    let mut h = on_content();
    h.state_mut().panels.library.search = "disco floor".into();
    settle(&mut h);
    assert_eq!(h.query_all_by_label_contains(MOVES_WITH_MUSIC).count(), 0);
    h.get_by_label("Disco floor").hover();
    // Half a second of a still pointer brings a tooltip up; a step is a quarter of one.
    h.run_steps(6);
    assert!(
        h.query_all_by_label_contains(MOVES_WITH_MUSIC).count() >= 1,
        "the Disco floor tile says it moves with the music"
    );
    h.state_mut().panels.library.search = "campfire".into();
    settle(&mut h);
    h.get_by_label("Campfire").hover();
    h.run_steps(6);
    let campfire_blurb = lumap_core::looks::find("Campfire").unwrap().blurb;
    assert!(
        h.query_all_by_label_contains(campfire_blurb).count() >= 1,
        "the Campfire tile's hover text is up"
    );
    assert_eq!(
        h.query_all_by_label_contains(MOVES_WITH_MUSIC).count(),
        0,
        "a still look's tile does not say it moves with the music"
    );
}

#[test]
fn the_all_view_opens_on_the_best_looks_and_unfolds_the_rest() {
    use crate::editor::panels::steps::content::{FEWER_LOOKS, MORE_LOOKS};
    let mut h = harness(Editor::new(demo_project(), None));
    // Not `design_library`: that helper unfolds every category.
    click(&mut h, "Design");
    click(&mut h, "Library");
    // The best of every sort, each tile once; the rest waits behind the button.
    assert!(h.query_by_label("Best looks (12)").is_some());
    for name in lumap_core::looks::BEST {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
    assert!(h.query_by_label("Campfire").is_none());
    click(&mut h, MORE_LOOKS);
    assert!(h.query_by_label("Best looks (12)").is_none());
    assert!(h.query_by_label("Campfire").is_some());
    assert!(
        h.query_by_label("Kintsugi moon").is_some(),
        "one tile of it"
    );
    click(&mut h, FEWER_LOOKS);
    assert!(h.query_by_label("Campfire").is_none());
    // A search shows every match, folded or not.
    h.state_mut().panels.library.search = "campfire".into();
    settle(&mut h);
    assert!(h.query_by_label("Campfire").is_some());
    assert!(h.query_by_label(MORE_LOOKS).is_none(), "nothing to unfold");
    // The Looks filter shows every category.
    h.state_mut().panels.library.search.clear();
    click(&mut h, "Looks");
    assert!(h.query_by_label("Campfire").is_some());
}

#[test]
fn what_add_makes_goes_on_the_selected_surface_or_the_status_says_where_to_put_it() {
    use crate::editor::panels::steps::content::ADVANCED;
    use lumap_core::project::SourceKind;
    let mut h = on_content();
    // Off the All view, so the "Mote Pet" tile does not share the menu item's name.
    click(&mut h, "Light");
    let shown = |h: &Harness<'static, LumapApp>| -> Vec<String> {
        let p = &h.state().editor.project;
        p.surfaces.iter().map(|s| s.source.clone()).collect()
    };
    let before = shown(&h);
    let left = source_of(&h, "wall-left");
    // Nothing selected: the pet joins the show on no surface, and the status says so.
    click(&mut h, "+ Add");
    click(&mut h, "Mote Pet");
    let pet = h.state().editor.project.sources.last().unwrap().clone();
    assert!(matches!(pet.kind, SourceKind::Pet(_)));
    assert_eq!(shown(&h), before, "no surface changed");
    assert!(
        h.state().editor.status.contains("drag it onto a surface"),
        "{}",
        h.state().editor.status
    );
    // A selected surface, the Apply to target, takes what + Add makes.
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "+ Add");
    click(&mut h, "3D Illusion");
    let globe = source_of(&h, "logo");
    assert!(matches!(
        h.state().editor.project.source(&globe).map(|s| &s.kind),
        Some(SourceKind::Illusion(_))
    ));
    assert_eq!(source_of(&h, "wall-left"), left, "only the selection");
    // The rarely needed inputs wait under Advanced.
    click(&mut h, "+ Add");
    assert!(h.query_by_label("Spout receiver").is_none());
    click(&mut h, ADVANCED);
    click(&mut h, "Spout receiver");
    let spout = source_of(&h, "logo");
    assert!(matches!(
        h.state().editor.project.source(&spout).map(|s| &s.kind),
        Some(SourceKind::Spout { .. })
    ));
}

#[test]
fn wall_apps_filter_shows_four_apps_and_maps_every_tile_to_one_kind() {
    use crate::editor::panels::steps::content::wall_apps_ui::{kind_of_tile, NO_APP_MATCH};
    use crate::editor::panels::steps::content::{Tile, WidgetPreset};
    use lumap_core::illusion::IllusionShape;
    use lumap_core::lamps::LightShape;
    use lumap_core::library::{self, Kind};
    use lumap_core::project::{PaintInput, RoomEffect, TestPattern};

    let mut h = on_content();
    click(&mut h, Kind::WallApp.label());
    settle(&mut h);

    // Every Wall app from the shared shelf list appears under the Wall apps pill.
    let expected: Vec<&str> = library::of(Kind::WallApp)
        .map(library::Item::name)
        .collect();
    assert_eq!(expected.len(), 4);
    for name in &expected {
        assert!(
            h.query_by_label_contains(name).is_some(),
            "expected wall app tile `{name}`"
        );
    }
    // No look or room effect leaks into the Wall apps filter.
    assert!(h.query_by_label("Campfire").is_none());
    assert!(h.query_by_label("Snow that settles").is_none());

    // Search miss says there is no app by that name.
    h.state_mut().panels.library.search = "zzz-no-such-app".into();
    settle(&mut h);
    assert!(h.query_by_label(NO_APP_MATCH).is_some());

    // Every Tile variant resolves to exactly one Kind.
    assert_eq!(kind_of_tile(&Tile::Look(0)), Kind::Look);
    assert_eq!(
        kind_of_tile(&Tile::Widget(WidgetPreset::NowPlaying)),
        Kind::Widget
    );
    assert_eq!(
        kind_of_tile(&Tile::Room(RoomEffect::Snow)),
        Kind::RoomEffect
    );
    assert_eq!(kind_of_tile(&Tile::Paint(PaintInput::Hand)), Kind::WallApp);
    assert_eq!(kind_of_tile(&Tile::BorrowColour), Kind::WallApp);
    assert_eq!(kind_of_tile(&Tile::Pet), Kind::Creature);
    assert_eq!(kind_of_tile(&Tile::SnowDome), Kind::Creature);
    assert_eq!(
        kind_of_tile(&Tile::Illusion(IllusionShape::Globe)),
        Kind::Creature
    );
    assert_eq!(kind_of_tile(&Tile::Source("x".into())), Kind::Media);
    assert_eq!(kind_of_tile(&Tile::Camera), Kind::Media);
    assert_eq!(kind_of_tile(&Tile::Screen), Kind::Media);
    assert_eq!(
        kind_of_tile(&Tile::Light(LightShape::Lamplight)),
        Kind::Light
    );
    assert_eq!(kind_of_tile(&Tile::LastLight), Kind::Light);
    assert_eq!(kind_of_tile(&Tile::HiddenStrip), Kind::Light);
    assert_eq!(kind_of_tile(&Tile::Pattern(TestPattern::Grid)), Kind::SetUp);
    assert_eq!(kind_of_tile(&Tile::FineGridFromScan), Kind::SetUp);
}

#[test]
fn wall_app_starts_from_tile_says_needs_and_ends_with_escape_keeping_drawing() {
    use crate::editor::panels::steps::content::wall_apps_ui::{DRAWING_KEPT, NEEDS_CAMERA_FIX};
    use egui_kittest::kittest::NodeT as _;
    use lumap_core::library::Kind;
    use lumap_core::project::{PaintInput, SourceKind};

    let mut h = on_content();
    click(&mut h, Kind::WallApp.label());
    settle(&mut h);

    // Without a camera, Paint with your hand announces its kind and need via AccessKit
    // and shows the plain-English fix on hover before the user clicks.
    let desc = h
        .get_by_label("Paint with your hand")
        .accesskit_node()
        .description()
        .unwrap_or_default();
    assert!(desc.contains("wall app"), "{desc}");
    assert!(desc.contains("needs a camera"), "{desc}");
    h.get_by_label("Paint with your hand").hover();
    h.run_steps(6);
    assert!(
        h.query_all_by_label_contains(NEEDS_CAMERA_FIX).count() >= 1,
        "expected camera fix copy on hover"
    );

    // Starting a wall app puts its Paint source on the wall and marks the tile active.
    click(&mut h, "Paint with your hand");
    settle(&mut h);
    let paint_src = h
        .state()
        .editor
        .project
        .sources
        .iter()
        .find(|s| {
            matches!(
                s.kind,
                SourceKind::Paint {
                    input: PaintInput::Hand,
                    ..
                }
            )
        })
        .map(|s| s.id.clone());
    assert!(paint_src.is_some(), "expected Paint hand source to exist");
    let paint_id = paint_src.unwrap();

    // Pressing Escape ends the wall app, keeps the drawing source in the show, and says so.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().editor.status, DRAWING_KEPT);
    assert!(
        h.state().editor.project.source(&paint_id).is_some(),
        "drawing source must stay saved in the show after Escape"
    );
    assert!(
        h.state()
            .editor
            .selected_surfaces()
            .iter()
            .all(|sid| source_of(&h, sid) != paint_id),
        "selected surface should no longer display the stopped wall app"
    );
}
