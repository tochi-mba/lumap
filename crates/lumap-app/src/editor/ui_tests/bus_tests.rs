//! The safety bus across the top of Perform, through the real UI: the GO guard, Back, the end
//! of the list, and the health strip that opens the controllers.

#![allow(clippy::unwrap_used)]

use super::super::LumapApp;
use super::*;
use crate::editor::panels::steps::controllers::ShowTab;
use crate::editor::Editor;
use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

/// Stamps the last GO at the show's clock now and draws a frame: the guard counts from here,
/// so a slow test machine cannot outrun it.
fn hold(h: &mut Harness<'static, LumapApp>) {
    let now = h.state().editor.sources.time();
    h.state_mut().editor.last_go = Some(now);
    h.run_steps(1);
}

#[test]
fn the_go_guard_holds_a_doubled_go_and_back_returns_one_cue() {
    let mut h = harness(Editor::new(demo_project(), None));
    {
        let e = &mut h.state_mut().editor;
        e.project.cues.clear();
        e.store_cue("one", 0.0);
        e.store_cue("two", 0.0);
        e.store_cue("three", 0.0);
        e.project.go_guard = 5.0;
    }
    workspace(&mut h, "Perform");
    assert!(!h.get_by_label("GO").accesskit_node().is_disabled());
    assert!(
        h.get_by_label("Back").accesskit_node().is_disabled(),
        "no cue has gone yet"
    );
    assert!(h.query_by_label("Next: 1 · one").is_some());
    click(&mut h, "GO");
    assert_eq!(h.state().editor.cues.current, Some(0));

    // Right after a GO the button is held, and Space is a doubled press: no cue is skipped.
    hold(&mut h);
    assert!(
        h.get_by_label("GO").accesskit_node().is_disabled(),
        "held by the GO guard"
    );
    hold(&mut h);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(
        h.state().editor.cues.current,
        Some(0),
        "a doubled GO does not skip a cue"
    );
    assert!(
        h.state().editor.status.starts_with("GO ignored"),
        "{}",
        h.state().editor.status
    );

    // A cue's own GO is a deliberate jump, and Back is not a GO: neither is held.
    hold(&mut h);
    click(&mut h, "GO three");
    assert_eq!(h.state().editor.cues.current, Some(2));
    assert!(h
        .query_by_label("End of the list: GO a cue below to go back")
        .is_some());
    hold(&mut h);
    click(&mut h, "Back");
    assert_eq!(h.state().editor.cues.current, Some(1));

    // A guard of 0 is off: GO goes at once, and at the end of the list there is nothing to GO.
    h.state_mut().editor.project.go_guard = 0.0;
    settle(&mut h);
    click(&mut h, "GO");
    assert_eq!(h.state().editor.cues.current, Some(2));
    assert!(h.get_by_label("GO").accesskit_node().is_disabled());
}

#[test]
fn a_health_pill_opens_the_controllers() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    assert_eq!(h.state().panels.show_tab, ShowTab::Show);
    for label in ["MIDI: off", "OSC: off", "Remote: off"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(
        h.query_by_label_contains("Sound:").is_none(),
        "no songs, no player to speak of"
    );
    click(&mut h, "MIDI: off");
    assert_eq!(h.state().panels.show_tab, ShowTab::Control);
}

#[test]
fn a_wide_perform_window_has_one_master_fader() {
    let _settings = settings_guard();
    // From 1520 px the top bar has room for a Master of its own.
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1920.0, 900.0))
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    let masters = |h: &Harness<'static, LumapApp>| {
        h.query_all_by_role_and_label(Role::Slider, "Master")
            .count()
    };

    workspace(&mut h, "Design");
    assert_eq!(masters(&h), 1, "the wide top bar has Master");
    // On Perform the safety bus has it, right under the bar: the bar leaves its own out.
    workspace(&mut h, "Perform");
    assert_eq!(masters(&h), 1, "one fader, not the bar's and the bus's");
}

#[test]
fn the_top_bars_controls_never_cover_the_workspace_tabs() {
    let _settings = settings_guard();
    // Every width at which another group of controls joins the bar, and the ones between.
    for width in [
        900.0, 1040.0, 1120.0, 1180.0, 1220.0, 1340.0, 1420.0, 1520.0, 1600.0,
    ] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(width, 900.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        workspace(&mut h, "Design");
        let bar = crate::theme::TOKENS.top_bar_height;
        let tabs_end = h.get_by_label("Perform").rect().right();
        for label in [
            "Master",
            "Ambient sound",
            "Ctrl+K",
            "Undo",
            "Redo",
            "Identify",
            "Blackout",
            "Co-Pilot",
        ] {
            for node in h.query_all_by_label(label) {
                let rect = node.rect();
                if rect.center().y < bar {
                    assert!(
                        rect.left() >= tabs_end - 0.5,
                        "{label} starts at {} over the tabs, which end at {tabs_end}, in a {width} px window",
                        rect.left()
                    );
                }
            }
        }
    }
}
