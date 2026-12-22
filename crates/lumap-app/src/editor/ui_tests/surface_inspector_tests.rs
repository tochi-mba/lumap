//! The Surface inspector through the real UI: Opacity and Level in percent, the one alignment
//! check, the Fit to scan menu, the curve grid beside Bend it, the Precise rows named by
//! corner, Reset crop, the Cut-out / Window switch, the Pins empty state and the short action
//! bar with its More menu.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::panels::steps::map_actions::{LOCKED, MORE_MENU, NO_PINS, NO_PINS_HINT};
use crate::editor::panels::steps::surface_masks::ADD_POINT_TIP;
use crate::editor::panels::steps::surface_shape::{FIT_ALL_MENU, FIT_MENU};
use crate::editor::panels::steps::surface_values::{percent_text, LEVEL_HINT, OPACITY_HINT};
use egui_kittest::kittest::NodeT;
use lumap_core::project::{Crop, Surface};
use lumap_core::warp::Quad;

fn on_map() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

/// The Transform tab of wall-left's inspector.
fn on_transform() -> Harness<'static, LumapApp> {
    let mut h = on_map();
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    h
}

/// Gives the first projector a scan, named by the show the way a real scan leaves it.
fn scan_left(h: &mut Harness<'static, LumapApp>) {
    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(h);
}

/// What the number field named `label` shows.
fn field(h: &Harness<'static, LumapApp>, label: &str) -> Option<String> {
    h.get_by_role_and_label(Role::SpinButton, label).value()
}

/// The number in the number field named `label`.
fn number(h: &Harness<'static, LumapApp>, label: &str) -> f64 {
    h.get_by_role_and_label(Role::SpinButton, label)
        .accesskit_node()
        .numeric_value()
        .unwrap()
}

fn undo_len(h: &Harness<'static, LumapApp>) -> usize {
    h.state().editor.history.undo_len()
}

#[test]
fn a_guessed_shape_says_so_until_a_corner_is_moved() {
    use lumap_core::project::{GuessedShape, ShapeGuess};
    let mut h = on_transform();
    let words = ShapeGuess::AsSeen.words();
    assert!(h.query_by_label(words).is_none());
    let surface = |h: &mut Harness<'static, LumapApp>, change: &dyn Fn(&mut Surface)| {
        let project = &mut h.state_mut().editor.project;
        let s = project.surfaces.iter_mut().find(|s| s.id == "wall-left");
        change(s.unwrap());
        settle(h);
    };
    surface(&mut h, &|s| {
        let corners = s.warp.outer_corners();
        let why = ShapeGuess::AsSeen;
        s.guessed = Some(GuessedShape { why, corners });
    });
    assert!(h.query_by_label(words).is_some());
    surface(&mut h, &|s| {
        s.warp = s.warp.map_points(|p| p + Vec2::new(0.01, 0.0));
    });
    assert!(h.query_by_label(words).is_none());
}

#[test]
fn opacity_and_level_read_as_percentages_while_the_show_keeps_fractions() {
    let mut h = on_transform();
    assert_eq!(field(&h, "Opacity").as_deref(), Some("100%"));
    assert_eq!(field(&h, "Level").as_deref(), Some("100%"));
    // Each says what it is: Level is the brightness trim that Even out bright and pale sets.
    for (label, hint) in [("Opacity", OPACITY_HINT), ("Level", LEVEL_HINT)] {
        let slider = h.get_by_role_and_label(Role::Slider, label);
        assert_eq!(
            slider.accesskit_node().description().as_deref(),
            Some(hint),
            "{label}"
        );
    }

    // The logo is stored at 0.8 and reads 80%: showing it changes nothing.
    click(&mut h, "right");
    h.state_mut().editor.select_surface("logo", false);
    settle(&mut h);
    assert_eq!(field(&h, "Opacity").as_deref(), Some("80%"));
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().opacity,
        0.8
    );

    // Dragging it stores a fraction, as one undo step, and the field follows in percent.
    let before_undo = undo_len(&h);
    h.get_by_role_and_label(Role::Slider, "Opacity")
        .scroll_to_me();
    settle(&mut h);
    let r = h.get_by_role_and_label(Role::Slider, "Opacity").rect();
    drag(
        &mut h,
        egui::pos2(r.right() - 8.0, r.center().y),
        egui::pos2(r.left() + 8.0, r.center().y),
    );
    let stored = h.state().editor.project.surface("logo").unwrap().opacity;
    assert!(
        (0.0..0.5).contains(&stored),
        "a fraction near the low end, got {stored}"
    );
    assert_eq!(undo_len(&h), before_undo + 1);
    assert_eq!(field(&h, "Opacity"), Some(percent_text(stored)));
    assert!(h.state_mut().editor.undo());
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().opacity,
        0.8
    );
}

#[test]
fn one_check_alignment_button_replaces_the_two_checks() {
    let mut h = on_transform();
    // Before a scan there is nothing to look closer at, but the check is offered.
    assert!(h.query_by_label("Check alignment").is_some());
    assert!(h.query_by_label("Look closer").is_none());
    for gone in ["Check the outline", "Check this surface's alignment"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    click(&mut h, "Check alignment");
    assert_eq!(h.state().live.align.asked, vec!["wall-left".to_string()]);
    assert!(h.state().live.align.open);
    click(&mut h, "Close alignment check");
    assert!(!h.state().live.align.open);

    // With a scan: still one alignment check, beside Look closer.
    scan_left(&mut h);
    for there in ["Look closer", "Slowly, for daylight", "Check alignment"] {
        assert!(h.query_by_label(there).is_some(), "{there}");
    }
    for gone in ["Check the outline", "Check this surface's alignment"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
}

#[test]
fn fit_to_scan_is_one_menu_that_waits_for_a_scan() {
    let fits = ["Snap to edges", "Make level", "Square to the object"];
    let mut h = on_transform();
    // No scan: one greyed-out button where three used to be.
    assert!(h.get_by_label(FIT_MENU).accesskit_node().is_disabled());
    for item in fits {
        assert!(h.query_by_label(item).is_none(), "{item}");
    }

    // A plain rectangle, the shape the scan's own tests square up.
    h.state_mut().editor.set_warp(
        "wall-left",
        WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.3, 0.3),
                Vec2::new(0.7, 0.3),
                Vec2::new(0.7, 0.7),
                Vec2::new(0.3, 0.7),
            ],
        }),
    );
    h.state_mut().editor.commit();
    scan_left(&mut h);
    assert!(!h.get_by_label(FIT_MENU).accesskit_node().is_disabled());
    for item in fits {
        assert!(h.query_by_label(item).is_none(), "{item} waits in the menu");
    }
    click(&mut h, FIT_MENU);
    for item in fits {
        assert!(h.query_by_label(item).is_some(), "{item}");
    }

    let before = surface_warp(&h, "wall-left");
    click(&mut h, "Square to the object");
    assert_ne!(surface_warp(&h, "wall-left"), before);
    assert!(
        h.state().editor.status.starts_with("Squared to the object"),
        "{}",
        h.state().editor.status
    );
    assert!(
        h.query_by_label("Snap to edges").is_none(),
        "picking one closes the menu"
    );
    // One undo step, like the button it replaces.
    assert!(h.state_mut().editor.undo());
    assert_eq!(surface_warp(&h, "wall-left"), before);
}

#[test]
fn several_chosen_surfaces_are_fitted_at_once_and_one_undo_takes_it_back() {
    let mut h = on_map();
    let plain = |from: f64| {
        let to = 1.0 - from;
        WarpKind::Quad(Quad {
            corners: [(from, from), (to, from), (to, to), (from, to)].map(|(x, y)| Vec2::new(x, y)),
        })
    };
    // Two plain rectangles on the scanned projector, and one on a projector without a scan.
    let editor = &mut h.state_mut().editor;
    editor.project.surface_mut("logo").unwrap().output = "left".into();
    editor.project.surface_mut("logo").unwrap().locked = false;
    editor.project.surface_mut("wall-left").unwrap().warp = plain(0.3);
    editor.project.surface_mut("logo").unwrap().warp = plain(0.35);
    editor.select_surface("wall-left", false);
    editor.select_surface("logo", true);
    editor.select_surface("wall-right", true);
    settle(&mut h);
    let greyed = |h: &Harness<'static, LumapApp>, label: &str| {
        h.get_by_label(label).accesskit_node().is_disabled()
    };
    assert!(greyed(&h, FIT_ALL_MENU), "nothing is scanned yet");
    scan_left(&mut h);
    assert!(!greyed(&h, FIT_ALL_MENU));

    let all = ["wall-left", "logo", "wall-right"];
    let before = all.map(|id| surface_warp(&h, id));
    let steps = undo_len(&h);
    click(&mut h, FIT_ALL_MENU);
    click(&mut h, "Square as I see it");
    let after = all.map(|id| surface_warp(&h, id));
    assert_ne!(after[0], before[0]);
    assert_ne!(after[1], before[1]);
    assert_eq!(after[2], before[2], "no scan to fit it to");
    assert_eq!(undo_len(&h), steps + 1);
    let said = "Moved 2 surfaces. Could not fit 1: wall-right (its projector has no scan). One \
                Undo takes all of it back.";
    assert_eq!(h.state().editor.status, said);
    // On the card too, where it stays when the status line moves on and its toast is gone.
    settle(&mut h);
    h.state_mut().panels.toasts.clear();
    h.state_mut().editor.status.clear();
    settle(&mut h);
    assert!(h.query_by_label(said).is_some(), "the card says it");

    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(all.map(|id| surface_warp(&h, id)), before);
    h.state_mut().editor.status.clear();
    settle(&mut h);
    assert!(h.query_by_label(said).is_none(), "old news after the undo");

    // The menu in Shape says how many it fits.
    click(&mut h, "Transform");
    assert!(h.query_by_label(&format!("{FIT_MENU} (3)")).is_some());
}

#[test]
fn the_curve_grid_is_set_beside_make_it_curved_and_not_under_precise() {
    let grid = ["Curve patches across", "Curve patches down"];
    let mut h = on_transform();
    // Precise is still folded away: the grid is in Shape, with the button that uses it,
    // above the next row.
    let make = h.get_by_label("Bend it").rect();
    let next_row = h.get_by_label(FIT_MENU).rect();
    for name in grid {
        let r = h.get_by_role_and_label(Role::SpinButton, name).rect();
        assert!(
            r.top() >= make.top() - 2.0 && r.bottom() <= next_row.top() + 2.0,
            "{name} sits with Bend it: {r:?}, {make:?}, {next_row:?}"
        );
    }

    // The button makes a curve of the size the steppers say.
    h.state_mut().panels.mesh_cols = 3;
    settle(&mut h);
    click(&mut h, "Bend it");
    let WarpKind::Bezier(b) = surface_warp(&h, "wall-left") else {
        panic!("curved")
    };
    assert_eq!((b.cols, b.rows), (3, 2));

    // Curved: the same steppers change the grid, and Apply waits until they differ.
    assert!(h
        .get_by_label("Apply patches")
        .accesskit_node()
        .is_disabled());
    h.state_mut().panels.mesh_rows = 4;
    settle(&mut h);
    click(&mut h, "Apply patches");
    let WarpKind::Bezier(b) = surface_warp(&h, "wall-left") else {
        panic!("still curved")
    };
    assert_eq!((b.cols, b.rows), (3, 4));

    // Opening Precise adds no second set of steppers.
    click(&mut h, "Precise");
    for name in grid {
        assert_eq!(
            h.get_all_by_role_and_label(Role::SpinButton, name).count(),
            1,
            "{name}"
        );
    }
}

#[test]
fn a_locked_surfaces_card_says_so_and_greys_out_what_changes_its_shape() {
    const CARD: &str = "Locked. Its shape, its place and its cut-outs stay as they are.";
    let greyed = |h: &Harness<'static, LumapApp>, label: &str| {
        h.get_by_label(label).accesskit_node().is_disabled()
    };
    let shape = ["Fill the whole picture", "Bend it", "Delete wall-left"];
    let mut h = on_transform();
    click(&mut h, "Precise");
    assert!(h.query_by_label(CARD).is_none());
    for label in shape {
        assert!(!greyed(&h, label), "{label}");
    }
    let before = surface_warp(&h, "wall-left");
    h.state_mut().editor.set_locked("wall-left", true);
    settle(&mut h);
    assert!(h.query_by_label(CARD).is_some());
    for label in shape {
        assert!(greyed(&h, label), "{label}");
        click(&mut h, label);
    }
    let field = h.get_by_role_and_label(Role::SpinButton, "Top left X");
    assert!(field.accesskit_node().is_disabled());
    assert_eq!(surface_warp(&h, "wall-left"), before);
    assert!(!h
        .get_by_role_and_label(Role::Slider, "Opacity")
        .accesskit_node()
        .is_disabled());

    // The reason comes up under the pointer.
    h.get_by_label("Bend it").scroll_to_me();
    h.run_steps(26);
    h.get_by_label("Bend it").hover();
    h.run_steps(6);
    assert!(h.query_all_by_label(LOCKED).count() >= 1);

    click(&mut h, "Align");
    for item in ["Flip horizontal", "Flip vertical", "Centre"] {
        assert!(greyed(&h, item), "{item}");
    }
    click(&mut h, "Align");

    click(&mut h, "Unlock this surface, to change its shape");
    assert!(!h.state().editor.is_locked("wall-left"));
    assert!(h.query_by_label(CARD).is_none());
    click(&mut h, "Fill the whole picture");
    assert_eq!(surface_warp(&h, "wall-left"), WarpKind::default());
}

#[test]
fn the_precise_rows_are_named_by_corner_and_axis() {
    let mut h = on_transform();
    click(&mut h, "Precise");
    for corner in ["Top left", "Top right", "Bottom right", "Bottom left"] {
        assert!(h.query_by_label(corner).is_some(), "{corner}");
        for axis in ["X", "Y"] {
            let name = format!("{corner} {axis}");
            assert!(
                h.query_by_role_and_label(Role::SpinButton, &name).is_some(),
                "{name}"
            );
        }
    }
    assert!(h.query_by_label("Corner 1").is_none());
    for old in ["Corner 1 across", "Corner 1 down"] {
        assert!(
            h.query_by_role_and_label(Role::SpinButton, old).is_none(),
            "{old}"
        );
    }

    // Each field is that corner, in projector pixels: wall-left's corners on a 1920 x 1080
    // projector.
    let (w, tall) = {
        let out = h.state().editor.project.output("left").unwrap();
        (f64::from(out.width), f64::from(out.height))
    };
    for (name, expected) in [
        ("Top left X", 0.05 * w),
        ("Top left Y", 0.08 * tall),
        ("Top right X", 0.98 * w),
        ("Top right Y", 0.04 * tall),
        ("Bottom right X", 0.96 * w),
        ("Bottom right Y", 0.95 * tall),
        ("Bottom left X", 0.03 * w),
        ("Bottom left Y", 0.9 * tall),
    ] {
        let shown = number(&h, name);
        assert!(
            (shown - expected).abs() < 1e-6,
            "{name}: {shown} is not {expected}"
        );
    }
    assert!(h.query_by_label("MIDI learn opacity").is_some());

    // A curved surface's rows have the same names.
    click(&mut h, "Bend it");
    for name in ["Top left X", "Bottom right Y"] {
        assert!(
            h.query_by_role_and_label(Role::SpinButton, name).is_some(),
            "{name} on a curve"
        );
    }
    assert!((number(&h, "Top left X") - 0.05 * w).abs() < 1e-3);
    assert!((number(&h, "Bottom right Y") - 0.95 * tall).abs() < 1e-3);
}

#[test]
fn the_crop_reads_in_percent_and_reset_crop_goes_back_to_the_whole_picture() {
    let mut h = on_transform();
    click(&mut h, "Crop");
    // wall-left shows the left 60% of its content.
    assert!(h
        .query_by_label("Left 0%, top 0%, width 60%, height 100%")
        .is_some());
    assert!(!h.get_by_label("Reset crop").accesskit_node().is_disabled());

    let before_undo = undo_len(&h);
    click(&mut h, "Reset crop");
    assert_eq!(
        h.state().editor.project.surface("wall-left").unwrap().crop,
        Crop::default()
    );
    assert_eq!(undo_len(&h), before_undo + 1);
    assert!(h
        .query_by_label("The whole picture is used (100%).")
        .is_some());
    assert!(
        h.get_by_label("Reset crop").accesskit_node().is_disabled(),
        "nothing left to reset"
    );

    // One undo brings the crop back, and with it something to reset.
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .crop
            .w,
        0.6
    );
    assert!(h
        .query_by_label("Left 0%, top 0%, width 60%, height 100%")
        .is_some());
    assert!(!h.get_by_label("Reset crop").accesskit_node().is_disabled());
}

#[test]
fn a_shape_is_a_cut_out_or_a_window_and_its_feather_reads_in_percent() {
    let subtract = |h: &Harness<'static, LumapApp>| {
        h.state().editor.project.surface("wall-left").unwrap().masks[0].subtract
    };
    let mut h = on_map();
    click(&mut h, "wall-left");
    click(&mut h, "Masks & Pins");
    click(&mut h, "+ cut-out");
    // A new shape is a cut-out. The checkbox is gone: two named halves say what it is.
    assert!(subtract(&h));
    assert!(h
        .query_by_label("Hide what is inside (off: show only inside)")
        .is_none());
    assert!(h.query_by_label("Cut-out 1 \u{b7} 4 points").is_some());
    assert!(h.query_by_label(ADD_POINT_TIP).is_some());
    // Stored as 0.02 of the surface, shown as 2%.
    assert_eq!(field(&h, "Feather").as_deref(), Some("2%"));

    let before_undo = undo_len(&h);
    click(&mut h, "Window");
    assert!(!subtract(&h));
    assert_eq!(undo_len(&h), before_undo + 1);
    assert!(h.query_by_label("Window 1 \u{b7} 4 points").is_some());
    // Picking the kind it already is changes nothing.
    click(&mut h, "Window");
    assert!(!subtract(&h));
    assert_eq!(undo_len(&h), before_undo + 1);
    click(&mut h, "Cut-out");
    assert!(subtract(&h));
    assert_eq!(undo_len(&h), before_undo + 2);
    assert_eq!(
        h.state().editor.project.surface("wall-left").unwrap().masks[0].feather,
        0.02,
        "the feather is still a fraction of the surface"
    );
}

#[test]
fn a_surface_without_pins_says_what_a_pin_is_and_lists_them_once_it_has_some() {
    let mut h = on_map();
    click(&mut h, "wall-left");
    click(&mut h, "Masks & Pins");
    // The section is there before the first pin, and says where pins come from.
    assert!(h.query_by_label("Pins").is_some());
    assert!(h.query_by_label(NO_PINS).is_some());
    assert!(h.query_by_label(NO_PINS_HINT).is_some());

    crate::editor::square::pins::pin(
        &mut h.state_mut().editor,
        "wall-left",
        "keyhole",
        Vec2::new(0.5, 0.5),
    )
    .unwrap();
    settle(&mut h);
    assert!(h.query_by_label(NO_PINS).is_none());
    assert!(h.query_by_label("Pins").is_some());
    click(&mut h, "Remove keyhole");
    assert!(h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .pins
        .is_empty());
    assert!(h.query_by_label(NO_PINS).is_some());
}

#[test]
fn the_action_bar_has_three_buttons_and_nothing_is_on_the_screen_twice() {
    let more = ["Flip", "Rotate", "Fill the whole picture", "Front", "Back"];
    let order = |h: &Harness<'static, LumapApp>| -> Vec<String> {
        h.state()
            .editor
            .project
            .surfaces_for_output("right")
            .iter()
            .map(|s| s.id.clone())
            .collect()
    };
    let mut h = on_map();
    click(&mut h, "right");
    click(&mut h, "logo");
    for label in ["Lock", "Duplicate", MORE_MENU, "Delete logo"] {
        assert!(h.query_by_label(label).is_some(), "{label} is there, once");
    }
    for label in more {
        assert!(h.query_by_label(label).is_none(), "{label} waits in More");
    }

    assert_eq!(order(&h), ["wall-right", "logo"]);
    click(&mut h, MORE_MENU);
    for label in more {
        assert!(h.query_by_label(label).is_some(), "{label} is in More");
    }
    click(&mut h, "Back");
    assert_eq!(order(&h), ["logo", "wall-right"]);
    assert!(
        h.query_by_label("Back").is_none(),
        "picking one closes the menu"
    );
    menu(&mut h, MORE_MENU, "Front");
    assert_eq!(order(&h), ["wall-right", "logo"]);
}

/// What does not fit the scanned wall is said in the inspector of a surface on that projector,
/// worked out on a thread while the interface goes on drawing.
#[test]
fn the_inspector_says_what_does_not_fit_the_wall() {
    const SPILL: &str = "light spills into a blend's soft edge";
    let mut h = on_transform();
    assert!(h.query_by_label_contains(SPILL).is_none(), "no scan");
    let left = h.state().editor.project.outputs[0].id.clone();
    h.state_mut().editor.edit(|p| {
        p.outputs[0].blend.left.width = 0.2;
        p.sources.push(lumap_core::project::Source {
            id: "white".into(),
            kind: lumap_core::project::SourceKind::Solid { color: [1.0; 4] },
        });
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.source = "white".into();
        s.warp = WarpKind::Quad(Quad::full_frame());
        s.crop = Crop::default();
        s.masks.clear();
    });
    h.state_mut().editor.reload_sources();
    scan_left(&mut h);
    let line = format!("On {left}, {SPILL}.");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while h.query_by_label(&line).is_none() {
        assert!(std::time::Instant::now() < until, "never said");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.get_by_label(&line).scroll_to_me();
    h.run_steps(20);
    picture_tests::picture(&mut h, "map inspector what does not fit the wall", &[]);
}

/// A wall widget placed by hand has words to read too: its settings offer the places in the room
/// a clock's do, one click puts its surface there and one Undo puts it back.
#[test]
fn a_widgets_settings_offer_the_places_its_text_reads_well() {
    use lumap_core::project::{Source, SourceKind, WidgetConfig, WidgetKind};
    let mut h = on_transform();
    let left = h.state().editor.project.outputs[0].id.clone();
    h.state_mut().editor.edit(|p| {
        p.sources.push(Source {
            id: "quote".into(),
            kind: SourceKind::Widget(WidgetConfig::preset(WidgetKind::QuoteOfDay)),
        });
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.source = "quote".into();
    });
    h.state_mut().editor.reload_sources();
    h.state_mut().editor.selection = Selection::Source("quote".into());
    settle(&mut h);
    // Before a scan it says what a scan would give.
    assert!(h
        .query_all_by_label_contains("Scan the room, and lumap offers the places")
        .next()
        .is_some());
    scan_left(&mut h);
    let band = format!("(projector {left})");
    let before = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .cloned()
        .unwrap();
    let button = h.query_all_by_label_contains(&band).next().unwrap();
    button.scroll_to_me();
    h.run_steps(20);
    picture_tests::picture(&mut h, "widget settings places for its text", &[]);
    h.query_all_by_label_contains(&band).next().unwrap().click();
    settle(&mut h);
    let after = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .cloned()
        .unwrap();
    assert_eq!(after.output, left);
    assert_ne!(after.warp, before.warp, "it moved to the place");
    let status = h.state().editor.status.clone();
    assert!(status.contains("is now here: On the "), "{status}");
    assert!(h.state_mut().editor.undo());
    let back = h.state().editor.project.surface("wall-left").cloned();
    assert_eq!(back, Some(before));
}

/// Picks a size with the two steppers.
fn set_grid(h: &mut Harness<'static, LumapApp>, cols: u32, rows: u32) {
    h.state_mut().panels.mesh_cols = cols;
    h.state_mut().panels.mesh_rows = rows;
    settle(h);
}

#[test]
fn apply_patches_twice_leaves_a_bent_picture_where_it_is() {
    let mut h = on_transform();
    // What the left projector shows.
    let wall = |h: &mut Harness<'static, LumapApp>| {
        settle(h);
        let scene = crate::editor::scene_for(&mut h.state_mut().editor, "left").unwrap();
        lumap_render::software::render_at(&scene, 480, 270)
    };
    let square = [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)];
    let quad = WarpKind::Quad(Quad {
        corners: square.map(|(x, y)| Vec2::new(x, y)),
    });
    let flat = quad.to_bezier(2, 2).unwrap();
    // The middle, with its bend handles, and one more bend handle pulled away.
    let mut bent = flat.clone();
    for j in 2..=4 {
        for i in 2..=4 {
            let p = bent.point(i, j).unwrap();
            bent.set_point(i, j, p + Vec2::new(0.08, 0.06));
        }
    }
    bent.set_point(1, 3, Vec2::new(0.22, 0.6));

    // Bars: wide blocks, so a picture that moves shows by how much.
    let editor = &mut h.state_mut().editor;
    editor.project.surface_mut("wall-left").unwrap().source = "bars".into();
    editor.set_warp("wall-left", WarpKind::Bezier(flat));
    editor.commit();
    let unbent = wall(&mut h);
    let editor = &mut h.state_mut().editor;
    editor.set_warp("wall-left", WarpKind::Bezier(bent));
    editor.commit();
    let before = wall(&mut h);
    let was = surface_warp(&h, "wall-left");

    let steps = undo_len(&h);
    for (press, size) in [(1, 4), (2, 8)] {
        set_grid(&mut h, size, size);
        click(&mut h, "Apply patches");
        let is = surface_warp(&h, "wall-left");
        let WarpKind::Bezier(b) = &is else {
            panic!("still curved")
        };
        assert_eq!((b.cols, b.rows), (size, size));
        for k in 0..200 {
            let uv = Vec2::new(f64::from(k % 20) / 19.0, f64::from(k / 20) / 9.0);
            let by = is.uv_to_output(uv) - was.uv_to_output(uv);
            let pixels = (by.x * 1920.0).hypot(by.y * 1080.0);
            assert!(pixels < 1.0, "press {press} moved {uv:?} by {pixels}");
        }
        assert_eq!(undo_len(&h), steps + press, "one undo step a press");
    }
    let after = wall(&mut h);
    let mean = |a, b| lumap_render::compare::diff(a, b, 8).unwrap().mean;
    let (moved, bend) = (mean(&before, &after), mean(&before, &unbent));
    assert!(bend > 0.0, "the bend shows on the wall");
    // The surface is the same, but it is drawn in four times as many triangles each way, which
    // moves edges by a part of a pixel: 0.8 % of the bend, worked out with the renderer's own
    // steps. Taking places on the curve for its control points, as before, gives 10 %.
    assert!(
        moved < 0.03 * bend,
        "the picture moved: {moved}, against {bend} for the bend itself"
    );
}

#[test]
fn the_steppers_open_at_the_size_of_the_chosen_curve() {
    let mut h = on_transform();
    let sizes = |h: &Harness<'static, LumapApp>| {
        (
            number(h, "Curve patches across"),
            number(h, "Curve patches down"),
        )
    };
    let greyed = |h: &Harness<'static, LumapApp>| {
        h.get_by_label("Apply patches")
            .accesskit_node()
            .is_disabled()
    };
    assert_eq!(sizes(&h), (2.0, 2.0));
    let curve = surface_warp(&h, "wall-left").to_bezier(5, 3).unwrap();
    let editor = &mut h.state_mut().editor;
    editor.set_warp("wall-left", WarpKind::Bezier(curve));
    editor.commit();
    settle(&mut h);
    assert_eq!(sizes(&h), (5.0, 3.0));
    assert!(greyed(&h), "already this size");

    // What a person sets stays until it is applied, and Undo brings the old size back.
    set_grid(&mut h, 6, 3);
    assert_eq!(sizes(&h), (6.0, 3.0));
    assert!(!greyed(&h));
    click(&mut h, "Apply patches");
    assert!(greyed(&h));
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(sizes(&h), (5.0, 3.0));

    // Four corners start from 2 by 2 again.
    click(&mut h, "Back to four corners");
    assert_eq!(sizes(&h), (2.0, 2.0));
}
