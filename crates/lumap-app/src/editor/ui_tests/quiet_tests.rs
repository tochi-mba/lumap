//! Quiet hours, as somebody finds them: the line under the room's switch that says so and lifts
//! it, and the switch, the times and the one thing let through under Evening wind-down.

use super::*;
use crate::editor::state::quiet::QuietState;
use egui_kittest::kittest::NodeT;
use lumap_core::last_light::ClockTime;
use lumap_core::project::Piece;
use lumap_core::quiet::QuietHours;
use lumap_core::rules::{Notification, Rule, RuleAction, RuleTrigger};

/// The Ambient workspace at `hour`, with a rule that lights a wall for a doorbell.
fn ambient_at(hour: f64) -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    p.ambient.pieces = vec![Piece::new("evening", &surface, &source)];
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(hour * 3600.0);
    e.add_rule(Rule {
        id: "bell".into(),
        name: "Someone at the door".into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: "doorbell".into(),
        },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::FlashSurface {
            surface,
            rgb: [255; 3],
            duration_ms: 400,
        }],
        cooldown_seconds: 0.0,
    });
    let mut h = harness(e);
    workspace(&mut h, "Ambient");
    h
}

fn says(h: &Harness<'static, LumapApp>, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

#[test]
fn the_quiet_line_says_until_when_what_was_held_and_lifts_it() {
    let _settings = settings_guard();
    let mut h = ambient_at(3.0);
    assert!(says(&h, "Quiet until 7:00"));
    let e = &mut h.state_mut().editor;
    let now = e.sources.time();
    e.dispatch_notification(Notification::new("doorbell", "Front door", "Visitor"), now);
    settle(&mut h);
    assert!(says(&h, "Held once: Someone at the door at 3:00."));

    click(&mut h, "Lift it for tonight");
    assert!(says(&h, "Quiet hours lifted until 7:00"));
    assert!(!says(&h, "Quiet until 7:00") && !says(&h, "Lift it for tonight"));
    assert!(!h.state().editor.is_quiet());
    click(&mut h, "Quiet again");
    assert!(says(&h, "Quiet until 7:00"));
    assert!(h.state().editor.is_quiet());
}

#[test]
fn by_day_there_is_no_line_but_the_two_times_are_there() {
    let _settings = settings_guard();
    let mut h = ambient_at(15.0);
    assert_eq!(h.state().editor.quiet_state(), QuietState::Open);
    for words in ["Quiet until 7:00", "Lift it for tonight", "Quiet again"] {
        assert!(!says(&h, words), "{words}");
    }
    for (label, value) in [
        ("Quiet from", 23.0),
        ("Quiet from, minute", 0.0),
        ("Quiet to", 7.0),
        ("Quiet to, minute", 0.0),
    ] {
        let field = h.get_by_role_and_label(Role::SpinButton, label);
        let shown = field.accesskit_node().numeric_value();
        assert_eq!(shown, Some(value), "{label}");
    }
    click(&mut h, "Quiet hours");
    assert!(!h.state().editor.quiet_hours().on);
    assert!(!says(&h, "Quiet from") && !says(&h, "Let through"));
    assert!(h.state_mut().editor.undo(), "one step back");
    assert_eq!(h.state().editor.quiet_hours(), &QuietHours::default());
}

#[test]
fn the_one_thing_let_through_is_picked_from_what_the_room_hears() {
    let _settings = settings_guard();
    let mut h = ambient_at(3.0);
    click(&mut h, "Let through");
    // Focus also lists known safety sources as checkboxes; pick the Let through menu item.
    h.query_all_by_label("doorbell")
        .find(|n| n.accesskit_node().role() != Role::CheckBox)
        .unwrap()
        .click();
    settle(&mut h);
    assert_eq!(h.state().editor.quiet_hours().let_through, "doorbell");
    let e = &mut h.state_mut().editor;
    let now = e.sources.time();
    e.dispatch_notification(Notification::new("doorbell", "Front door", "Visitor"), now);
    settle(&mut h);
    assert_eq!(h.state().editor.quiet_held_line(), None, "it came");
}

#[test]
fn a_time_is_dragged_as_one_step_and_two_that_are_the_same_say_so() {
    let _settings = settings_guard();
    let mut h = ambient_at(15.0);
    let same = "Both times are the same, so there are no quiet hours yet.";
    assert!(!says(&h, same));
    h.state_mut()
        .editor
        .edit_quiet_hours(|q| q.from = ClockTime::new(7, 0));
    settle(&mut h);
    assert!(says(&h, same));
    let field = |h: &Harness<'static, LumapApp>| {
        let field = h.get_by_role_and_label(Role::SpinButton, "Quiet to");
        field.scroll_to_me();
        field.rect()
    };
    field(&h);
    h.run_steps(26);
    let at = field(&h).center();
    drag(&mut h, at, at + egui::vec2(30.0, 0.0));
    settle(&mut h);
    let to = h.state().editor.quiet_hours().to;
    assert!(to.hour > 7 && to.minute == 0, "{to:?}");
    assert!(!says(&h, same));
    assert!(h.state_mut().editor.undo(), "a drag is one step");
    assert_eq!(h.state().editor.quiet_hours().to, ClockTime::new(7, 0));
}

#[test]
fn a_toast_in_the_quiet_hours_is_drawn_dim_on_a_black_pill() {
    let painted = |light: f32| {
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let input = egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            crate::editor::outputs_paint::draw_wall_toast(
                ui.painter(),
                rect,
                "Someone is at the door",
                [255, 220, 120],
                1.0,
                light,
            );
        });
        // The font atlas goes to no renderer here: only the colours are read.
        out.textures_delta.clear();
        let mut most = 0;
        for primitive in ctx.tessellate(out.shapes, 1.0) {
            if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                for v in &mesh.vertices {
                    most = most.max(v.color.r()).max(v.color.g()).max(v.color.b());
                }
            }
        }
        most
    };
    assert!(painted(1.0) > 200);
    let held = painted(lumap_core::quiet::QUIET_FLOOR);
    assert!((1..=33).contains(&held), "{held}");
}
