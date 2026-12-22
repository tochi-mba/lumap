use crate::editor::ui_tests::{click, harness, settle};
use crate::editor::{Editor, MonitorInfo};
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, DisplayIdentity, Placement};
use lumap_sources::live_input::display_id::{Kind, Seen};

fn display(name: &str, x: i32, (width, height): (u32, u32)) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width,
        height,
        scale: 1.0,
    }
}

fn seen(name: &str, model: &str, kind: Kind) -> Seen {
    Seen {
        name: name.into(),
        identity: DisplayIdentity::new(model, model),
        kind,
    }
}

const LAPTOP: &str = "00000000000000aa";
const PROJECTOR: &str = "00000000000000bb";
const DESK: &str = "00000000000000cc";

/// `left` on the projector DISPLAY2 beside the laptop DISPLAY1, open, and known.
fn on_the_projector() -> Editor {
    let mut p = demo_project();
    let left = p.output_mut("left").unwrap();
    left.placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    (left.width, left.height) = (1920, 1080);
    let mut e = Editor::new(p, None);
    e.open_outputs = vec!["left".into()];
    e.screens.displays.heard(vec![
        seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
        seen("DISPLAY2", PROJECTOR, Kind::Plain),
    ]);
    e
}

#[test]
fn a_projector_that_is_gone_is_asked_about_and_one_press_lights_another_display() {
    let mut h = harness(on_the_projector());
    let hd = (1920, 1080);
    {
        let app = h.state_mut();
        app.editor_monitor = Some("DISPLAY1".into());
        app.take_displays(vec![
            display("DISPLAY1", 0, hd),
            display("DISPLAY2", 1920, hd),
        ]);
        app.editor.screens.displays.heard(vec![
            seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
            seen("DISPLAY2", PROJECTOR, Kind::Plain),
        ]);
    }
    settle(&mut h);
    assert!(h.state().wall.contains_key("left"));

    // The projector goes off, a desk monitor is plugged in, and the laptop takes its name.
    {
        let app = h.state_mut();
        app.editor_monitor = Some("DISPLAY2".into());
        app.take_displays(vec![
            display("DISPLAY2", 0, hd),
            display("DISPLAY3", 1920, (2560, 1440)),
        ]);
    }
    settle(&mut h);
    assert!(
        !h.state().wall.contains_key("left"),
        "no window opens on the laptop while lumap is looking"
    );
    h.state_mut().editor.screens.displays.heard(vec![
        seen("DISPLAY2", LAPTOP, Kind::BuiltIn),
        seen("DISPLAY3", DESK, Kind::Plain),
    ]);
    settle(&mut h);
    assert!(!h.state().wall.contains_key("left"), "nor once it knows");
    assert!(h
        .query_by_label_contains("The display of left is not here")
        .is_some());
    click(&mut h, "Put left on Display 3");
    assert_eq!(h.state().editor.status, "left is on Display 3 now.");
    assert!(h.state().wall.contains_key("left"), "its window is open");
    assert!(h
        .query_by_label_contains("The display of left is not here")
        .is_none());
}

#[test]
fn a_question_about_a_projector_can_be_put_away() {
    let mut h = harness(on_the_projector());
    let hd = (1920, 1080);
    let app = h.state_mut();
    app.editor_monitor = Some("DISPLAY1".into());
    app.take_displays(vec![
        display("DISPLAY1", 0, hd),
        display("DISPLAY2", 1920, hd),
    ]);
    app.editor.screens.displays.heard(vec![
        seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
        seen("DISPLAY2", PROJECTOR, Kind::Plain),
    ]);
    settle(&mut h);
    // Another monitor on the same cable.
    h.state_mut().editor.screens.displays.heard(vec![
        seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
        seen("DISPLAY2", DESK, Kind::Plain),
    ]);
    settle(&mut h);
    assert!(h
        .query_by_label_contains("which is not the projector of last time")
        .is_some());
    click(&mut h, "It is right: left");
    assert!(h
        .query_by_label_contains("which is not the projector of last time")
        .is_none());
    assert!(h.state().wall.contains_key("left"));
}

#[test]
fn during_a_show_another_monitor_waits_for_a_press_on_the_live_bar() {
    let mut h = harness(on_the_projector());
    let hd = (1920, 1080);
    let laptop = display("DISPLAY1", 0, hd);
    let both = vec![laptop.clone(), display("DISPLAY2", 1920, hd)];
    {
        let app = h.state_mut();
        app.editor_monitor = Some("DISPLAY1".into());
        app.take_displays(both.clone());
        app.editor.screens.displays.heard(vec![
            seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
            seen("DISPLAY2", PROJECTOR, Kind::Plain),
        ]);
    }
    settle(&mut h);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(
        h.state().wall.contains_key("left"),
        "going live moves nothing"
    );

    // The projector goes, and another monitor of its size comes on the same socket.
    h.state_mut().take_displays(vec![laptop]);
    settle(&mut h);
    h.state_mut().take_displays(both);
    settle(&mut h);
    assert!(
        !h.state().wall.contains_key("left"),
        "no window opens while lumap is looking"
    );
    h.state_mut().editor.screens.displays.heard(vec![
        seen("DISPLAY1", LAPTOP, Kind::BuiltIn),
        seen("DISPLAY2", DESK, Kind::Plain),
    ]);
    settle(&mut h);
    assert!(!h.state().wall.contains_key("left"), "nor once it knows");
    assert!(h
        .query_by_label_contains("The display of left is not here")
        .is_some());
    click(&mut h, "Put left on Display 2");
    assert_eq!(h.state().editor.status, "left is on Display 2 now.");
    assert!(h.state().wall.contains_key("left"), "its window is open");
}
