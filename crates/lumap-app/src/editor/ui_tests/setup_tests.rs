//! The projector inspector in Rig: one test pattern picker, a reset named for what it resets,
//! edge blending that folds away for a single projector, a blend graph that says what it
//! draws, and glare results in plain words.

use super::*;
use crate::editor::panels::steps::patterns::{Choice, CHOICES};
use egui_kittest::kittest::NodeT;
use lumap_core::blend::EdgeBlend;
use lumap_core::project::{Overlay, Project};
use lumap_vision::glare::{GlareKind, GlareReport, GlareSpot};

/// The demo project in Rig, with projector "left" in the inspector.
fn left_inspector() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    assert_eq!(h.state().editor.selection, Selection::Output("left".into()));
    h
}

/// The test pattern on a projector.
fn pattern_on(h: &Harness<'static, LumapApp>, id: &str) -> Option<Overlay> {
    h.state().editor.project.output(id).unwrap().overlay
}

/// What the test pattern picker shows as its choice.
fn picker_shows(h: &Harness<'static, LumapApp>) -> Option<String> {
    h.get_by_label("Test pattern").accesskit_node().value()
}

#[test]
fn one_picker_holds_every_test_pattern() {
    let mut h = left_inspector();
    // Closed, the picker is the one control named for test patterns, it shows that none is on,
    // and neither the old row of chips nor the old menu's items are beside it.
    assert_eq!(picker_shows(&h).as_deref(), Some("Off"));
    for gone in ["Off", "Is it sharp?", "Grid", "Black", "White"] {
        assert_eq!(
            h.query_all_by_label(gone).count(),
            0,
            "{gone} belongs inside the picker"
        );
    }

    // Open, it lists Off and the one list there is, each once, and none of what was dropped.
    click(&mut h, "Test pattern");
    for option in std::iter::once("Off").chain(CHOICES.map(Choice::label)) {
        assert_eq!(
            h.query_all_by_label(option).count(),
            1,
            "the picker lists {option}"
        );
    }
    for gone in ["White", "Crosshair", "Checker", "Colour bars"] {
        assert_eq!(h.query_all_by_label(gone).count(), 0, "{gone}");
    }

    // A card goes on this projector and into no show.
    tool_tests::windows_apart(&h.ctx);
    click(&mut h, "Is it sharp?");
    let up = h.state().editor.tool_up().cloned().unwrap();
    assert_eq!((up.projector.as_str(), up.surface), ("left", None));
    assert_eq!(pattern_on(&h, "left"), None);
    assert_eq!(picker_shows(&h).as_deref(), Some("Is it sharp?"));
    assert_eq!(
        h.query_all_by_label("Grey steps").count(),
        0,
        "choosing closes the list"
    );

    // A plain picture takes its place and is kept, on this projector and no other.
    click(&mut h, "Test pattern");
    click(&mut h, "Blend check (white)");
    assert!(!h.state().editor.tool_stage_active());
    assert_eq!(pattern_on(&h, "left"), Some(Overlay::BlendCheck));
    assert_eq!(pattern_on(&h, "right"), None);

    // One an older show holds is still named.
    h.state_mut()
        .editor
        .set_overlay("left", Some(Overlay::Crosshair));
    settle(&mut h);
    assert_eq!(picker_shows(&h).as_deref(), Some("Crosshair"));

    // Off takes the pattern away.
    click(&mut h, "Test pattern");
    click(&mut h, "Off");
    assert_eq!(pattern_on(&h, "left"), None);
    assert_eq!(picker_shows(&h).as_deref(), Some("Off"));
}

#[test]
fn a_pattern_with_no_window_offers_to_show_it_on_the_wall() {
    let mut h = left_inspector();
    assert!(h.state().editor.open_outputs.is_empty());
    assert!(
        h.query_by_label("Open its window").is_none(),
        "there is no pattern to show yet"
    );

    h.state_mut()
        .editor
        .set_overlay("left", Some(Overlay::Grid));
    settle(&mut h);
    assert!(h
        .query_by_label_contains("so the pattern is not on the wall yet")
        .is_some());
    click(&mut h, "Open its window");
    assert_eq!(h.state().editor.open_outputs, ["left"]);
    assert!(
        h.query_by_label("Open its window").is_none(),
        "the window is open, so there is nothing left to offer"
    );
    // The projector's window is a separate OS window in the app; the harness draws it over the
    // panels, so close it again.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
}

#[test]
fn a_projector_is_switched_to_mix_in_linear_light_and_back() {
    let mut h = left_inspector();
    settle(&mut h);
    if h.query_by_label("Mix in linear light").is_none() {
        click(&mut h, "Colour & white balance");
    }
    let on = |h: &Harness<'_, LumapApp>| {
        let project = &h.state().editor.project;
        project.output("left").unwrap().color.linear_light
    };
    assert!(!on(&h), "off until asked for");
    click(&mut h, "Mix in linear light");
    assert!(on(&h));
    assert!(h.state_mut().editor.undo());
    assert!(!on(&h));
}

#[test]
fn reset_white_balance_resets_the_gains_and_nothing_else() {
    let mut h = left_inspector();
    h.state_mut().editor.edit(|p| {
        let colour = &mut p.output_mut("left").unwrap().color;
        colour.gain = [1.2, 0.9, 1.1];
        colour.brightness = 1.3;
    });
    settle(&mut h);
    // The section is folded until asked for, outside studio mode.
    if h.query_by_label("Reset white balance").is_none() {
        click(&mut h, "Colour & white balance");
    }
    assert!(
        h.query_by_label("Reset colour").is_none(),
        "the old name promised more than the button does"
    );

    click(&mut h, "Reset white balance");
    let colour = h.state().editor.project.output("left").unwrap().color;
    assert!(
        colour.gain.iter().all(|gain| (gain - 1.0).abs() < 1e-9),
        "{:?}",
        colour.gain
    );
    assert!(
        (colour.brightness - 1.3).abs() < 1e-9,
        "brightness is not white balance, so it stays"
    );
    assert!(
        h.query_by_label("Reset white balance").is_none(),
        "with the gains at 1 there is nothing to reset"
    );
}

#[test]
fn edge_blending_folds_away_and_suggests_nothing_for_one_projector() {
    let mut h = harness(Editor::new(Project::default(), None));
    click(&mut h, "Add a projector");
    let only = h.state().editor.project.outputs[0].id.clone();
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(h.state().editor.selection, Selection::Output(only.clone()));

    // Edge blending is there, folded, and nothing offers to suggest blends with no neighbour.
    assert!(h.query_by_label("Edge blending").is_some());
    assert!(h.query_by_label("Not used").is_some());
    assert_eq!(h.query_all_by_label("Suggest blends").count(), 0);
    assert_eq!(h.query_all_by_label("Blend gamma").count(), 0);
    assert!(h.query_by_label("This projector, fading out").is_none());

    // Unfolded by hand it still has its widths, and says why there is nothing to suggest.
    click(&mut h, "Edge blending");
    assert!(h.query_all_by_label("Blend gamma").count() >= 1);
    assert_eq!(h.query_all_by_label("Suggest blends").count(), 0);
    assert!(h
        .query_by_label_contains("With one projector, a width here only softens")
        .is_some());

    // A second projector is a neighbour to blend into: the offer comes back.
    h.state_mut().editor.add_output();
    h.state_mut().editor.selection = Selection::Output(only);
    settle(&mut h);
    assert_eq!(h.state().editor.project.outputs.len(), 2);
    assert_eq!(h.query_all_by_label("Suggest blends").count(), 1);
    assert!(h
        .query_by_label_contains("With one projector, a width here only softens")
        .is_none());
}

#[test]
fn the_blend_graph_has_a_legend_and_a_caption_in_plain_words() {
    let mut h = left_inspector();
    // Two projectors: edge blending starts open and offers to suggest the widths.
    assert_eq!(h.query_all_by_label("Suggest blends").count(), 1);
    // The demo's left projector blends its right edge into its neighbour.
    assert!(h.query_by_label("In use").is_some());
    assert!(h.query_by_label("This projector, fading out").is_some());
    assert!(h.query_by_label("Its neighbour, fading in").is_some());
    assert!(h
        .query_by_label_contains("Across the overlap on the right edge this projector fades out")
        .is_some());
    assert!(h
        .query_by_label_contains("Curve: Smooth. Blend gamma: 2.20.")
        .is_some());
    assert!(
        h.query_by_label_contains("Seam curve").is_none(),
        "the old shorthand is gone"
    );

    // With no edge blended the graph says so, and says what a width would do.
    h.state_mut()
        .editor
        .edit(|p| p.output_mut("left").unwrap().blend = EdgeBlend::none());
    settle(&mut h);
    assert!(h.query_by_label("Not used").is_some());
    assert!(h
        .query_by_label_contains("No edge is blended yet.")
        .is_some());
}

#[test]
fn glare_results_read_in_plain_words() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().live.glare_reports.insert(
        "left".into(),
        GlareReport {
            projector: "left".into(),
            spots: vec![GlareSpot {
                kind: GlareKind::GlareHotspot,
                camera_rect: [20, 20, 100, 100],
                projector_rect: Some([384, 216, 768, 432]),
                projector_norm_rect: Some([0.2, 0.2, 0.4, 0.4]),
                mean_luma: 0.45,
                peak_luma: 0.85,
                surface_id: Some("wall-left".into()),
            }],
            max_window_luma: 0.45,
            stray_fraction: 0.0,
        },
    );
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    assert!(h
        .query_by_label(
            "Glare on wall-left: a shiny patch throws the light straight back (85% of full \
             brightness)."
        )
        .is_some());
    assert!(
        h.query_by_label_contains("glare_hotspot").is_none(),
        "the detector's own name for it stays off the screen"
    );
    assert!(h.query_by_label("Dim wall-left a little").is_some());
    assert!(h.query_by_label("Cut this spot out of wall-left").is_some());

    // A check that found nothing says so, and offers no fixes.
    h.state_mut()
        .live
        .glare_reports
        .get_mut("left")
        .unwrap()
        .spots
        .clear();
    settle(&mut h);
    assert!(h
        .query_by_label(
            "No glare found. The brightest patch reached 45% of full brightness, and 0.0% of \
             what the camera sees is lit outside your surfaces."
        )
        .is_some());
    assert!(h.query_by_label("Dim wall-left a little").is_none());
    assert!(h.query_by_label("Cut this spot out of wall-left").is_none());
}

#[test]
fn close_window_closes_a_projector_window_on_one_click() {
    // The laptop at 125 % with the projector at 100 %, and both at 100 %.
    for scale in [1.25, 1.0] {
        let mut h = harness(Editor::new(demo_project(), None));
        h.state_mut().monitors[0].scale = scale;
        let projector = h.state().monitors[1].clone();
        h.state_mut().editor.place_output("left", Some(&projector));
        workspace(&mut h, "Rig");
        click(&mut h, "left");
        click(&mut h, "Turn this projector on");
        assert_eq!(h.state().editor.open_outputs, ["left"]);
        // Long enough for the window to have settled into full screen.
        h.run_steps(20);
        // The harness draws the projector's window over the panel, where the app has it on the
        // projector: the button is pressed by name, not through the window.
        h.get_by_label("Turn this projector off").click_accesskit();
        settle(&mut h);
        assert!(h.state().editor.open_outputs.is_empty(), "at {scale}");
        h.run_steps(10);
        assert!(
            h.state().editor.open_outputs.is_empty() && h.state().wall.is_empty(),
            "nothing opens it again"
        );
        assert!(h.query_by_label("Turn this projector on").is_some());
    }
}
