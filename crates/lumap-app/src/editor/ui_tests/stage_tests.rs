//! The Stage view: displays that say which projector a click puts on them, overlaps labelled
//! with their size, and the dock of projectors that are not on a display yet.

use super::*;
use lumap_core::project::Placement;

/// The display a projector is placed on, by name.
fn placed_display(h: &Harness<'static, LumapApp>, id: &str) -> Option<String> {
    h.state()
        .editor
        .project
        .output(id)
        .unwrap()
        .placement
        .as_ref()
        .map(|p| p.monitor.clone())
}

#[test]
fn stage_displays_name_the_projector_a_click_puts_there() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());

    // Nothing is placed and nothing is selected: a click on either display places "left", the
    // first projector without a display, and both displays say so.
    assert_eq!(
        h.query_all_by_label_contains("Click to put projector \"left\" here")
            .count(),
        2
    );

    let display_2 = h.state().canvas.stage_monitor_rects[1].1;
    click_at(&mut h, display_2.center());
    assert_eq!(placed_display(&h, "left").as_deref(), Some("DISPLAY2"));
    // That display now says what it shows. "left" is still selected, so a click on the free
    // display would move it there, and the display says that instead.
    assert_eq!(
        h.query_all_by_label_contains("Shows projector \"left\"")
            .count(),
        1
    );
    assert_eq!(
        h.query_all_by_label_contains("Click to move projector \"left\" here")
            .count(),
        1
    );

    // With nothing selected the next click places the next projector without a display.
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label_contains("Click to put projector \"right\" here")
            .count(),
        1
    );
}

#[test]
fn stage_labels_an_overlap_with_its_size_in_pixels() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    // Two 1920x1080 projectors, the second starting 384 pixels before the first one ends.
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
        p.outputs[1].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1536,
            y: 0,
        });
    });
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());
    assert!(h.query_by_label("Overlap 384x1080 px").is_some());

    // Side by side nothing overlaps, and the label goes.
    h.state_mut().editor.edit(|p| {
        p.outputs[1].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    settle(&mut h);
    assert!(h.query_by_label("Overlap 384x1080 px").is_none());
    assert_eq!(h.query_all_by_label_contains("Overlap ").count(), 0);
}

#[test]
fn stage_dock_lists_every_unplaced_projector_and_scrolls_to_the_last() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    // Fourteen projectors, none on a display: far more cards than the dock is wide.
    for _ in 0..12 {
        h.state_mut().editor.add_output();
    }
    h.state_mut().editor.selection = Selection::None;
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());

    let ids: Vec<String> = h
        .state()
        .editor
        .project
        .outputs
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids.len(), 14);
    for id in &ids {
        assert!(
            h.query_by_label(&format!("Unplaced projector {id}"))
                .is_some(),
            "projector {id} has a card in the dock"
        );
    }
    assert!(h
        .query_by_label_contains("14 projectors are not on a display yet")
        .is_some());

    // The last card starts out of sight to the right; the dock scrolls to it and it works.
    let last = ids.last().unwrap().clone();
    click(&mut h, &format!("Unplaced projector {last}"));
    assert_eq!(h.state().editor.selection, Selection::Output(last.clone()));
    assert_eq!(h.state().canvas.output.as_deref(), Some(last.as_str()));
    assert!(
        placed_display(&h, &last).is_none(),
        "a click selects, it does not place"
    );
}

#[test]
fn a_dock_card_dragged_onto_a_display_puts_its_projector_there() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());

    // Select it first: selecting swaps the inspector, which can resize the stage, and the
    // positions are measured after that.
    click(&mut h, "Unplaced projector right");
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("right".into())
    );
    assert!(placed_display(&h, "right").is_none());

    let from = h.get_by_label("Unplaced projector right").rect().center();
    let to = h.state().canvas.stage_monitor_rects[1].1.center();
    drag(&mut h, from, to);
    assert_eq!(placed_display(&h, "right").as_deref(), Some("DISPLAY2"));
    assert!(h.query_by_label("Unplaced projector right").is_none());
    assert!(h.query_by_label("Unplaced projector left").is_some());

    // Let go anywhere that is not a display and the projector stays in the dock; the status
    // line says why.
    let from = h.get_by_label("Unplaced projector left").rect().center();
    drag(&mut h, from, from + egui::vec2(160.0, 6.0));
    assert!(placed_display(&h, "left").is_none());
    assert!(h.query_by_label("Unplaced projector left").is_some());
    assert!(
        h.state().editor.status.contains("still not on a display"),
        "{}",
        h.state().editor.status
    );
}

#[test]
fn a_dock_card_picked_up_by_its_lower_edge_is_placed_while_the_row_scrolls() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    // Fourteen projectors: the row overflows, so its scroll bar is there under the cards.
    for _ in 0..12 {
        h.state_mut().editor.add_output();
    }
    h.state_mut().editor.selection = Selection::None;
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());

    // Select it first: selecting swaps the inspector, which can resize the stage.
    click(&mut h, "Unplaced projector left");
    assert_eq!(h.state().editor.selection, Selection::Output("left".into()));

    // A floating bar sensed presses over the row's bottom 10 px, above the cards' lower edge;
    // the theme's bar sits below the cards, so the card takes this press.
    let card = h.get_by_label("Unplaced projector left").rect();
    let from = egui::pos2(card.center().x, card.bottom() - 2.0);
    let to = h.state().canvas.stage_monitor_rects[1].1.center();
    drag(&mut h, from, to);
    assert_eq!(placed_display(&h, "left").as_deref(), Some("DISPLAY2"));
    assert!(h.query_by_label("Unplaced projector left").is_none());
}
