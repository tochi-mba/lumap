//! Putting a lamp in its place by hand through the real UI: pointing the controller and pulling
//! its trigger, dragging the ring for one that cannot point, and what each card, menu and
//! effect says about it. The controllers are fakes.

use super::context_menu_tests::{item, right_click_at};
use super::pad_cards_tests::{place, sony, xbox};
use super::*;
use crate::editor::panels::steps::locate_ui::{PLACE, PLACE_ALL, PLACE_LAMP};
use crate::editor::panels::steps::pad_card::{
    clear_label, lamp_label, more_label, place_label, CLEAR_PLACE, NOT_PLACED, PLACE_IT,
};
use crate::editor::panels::steps::pads_ui::{RECENTRE, STOP_PLACING};
use egui_kittest::kittest::NodeT;
use lumap_core::arcade::player_rgb;
use lumap_core::haptics::ControllerRole;
use lumap_core::project::{RoomEffect, RoomTuning, Source, SourceKind};
use lumap_session::state::lamp_placing::{Stands, OFF_IN_A_SHOW};
use lumap_sources::live_input::gamepad::ControllerDevice;
use std::time::{Duration, Instant};

type App = Harness<'static, LumapApp>;

/// The `PlayStation` controller number `n` with its gyro, lying level.
fn gyro(n: u8) -> ControllerDevice {
    let mut pad = sony(n);
    pad.state.motion = true;
    pad.state.accel = [0.0, 1.0, 0.0];
    pad
}

/// The app on its Interactive page with fake controllers that are read on a clock of their own.
struct Table {
    h: App,
    pads: Vec<ControllerDevice>,
    now: Instant,
}

impl Table {
    fn with(pads: Vec<ControllerDevice>, lamps: &[usize]) -> Self {
        let mut h = harness(Editor::new(demo_project(), None));
        workspace(&mut h, "Interactive");
        let now = Instant::now();
        let mut table = Self { h, pads, now };
        table.read(0.02);
        for n in lamps {
            let id = table.pads[*n].id();
            let editor = &mut table.h.state_mut().editor;
            assert!(editor.bind_pad_role(&id, ControllerRole::RoomLamp));
        }
        table.read(0.02);
        table
    }

    /// Reads the controllers for `secs` seconds, then draws.
    fn read(&mut self, secs: f64) {
        for _ in 0..(secs * 100.0).round() as u32 {
            self.now += Duration::from_millis(10);
            let editor = &mut self.h.state_mut().editor;
            editor.set_pads_at(&self.pads, self.now);
        }
        settle(&mut self.h);
    }

    /// Turns the controller `n` right by `across` of the picture's width.
    fn turn(&mut self, n: usize, across: f32) {
        self.pads[n].state.gyro = [0.0, -30.0 * across / 0.25, 0.0];
        self.read(0.25);
        self.pads[n].state.gyro = [0.0; 3];
    }

    fn pull(&mut self, n: usize) {
        self.pads[n].state.rt = 255;
        self.read(0.05);
        self.pads[n].state.rt = 0;
        self.read(0.05);
    }

    fn editor(&mut self) -> &mut Editor {
        &mut self.h.state_mut().editor
    }

    /// Where the lamp `n` was put: `(across, down, by hand)`.
    fn placed(&self, n: usize) -> Option<(f64, f64, bool)> {
        let game = &self.h.state().editor.project.game;
        let place = game.place_of(&self.pads[n].id())?;
        let [x, y] = place.projector_pos?;
        Some((x, y, place.by_hand))
    }

    fn says(&self, words: &str) -> bool {
        says(&self.h, words)
    }
}

fn says(h: &App, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

/// How many circles are drawn in the line colour `rgb`: the rings on the canvas and on the
/// walls whose windows are open.
fn rings(h: &App, rgb: [u8; 3]) -> usize {
    fn count(shape: &egui::Shape, colour: egui::Color32) -> usize {
        match shape {
            egui::Shape::Circle(c) => usize::from(c.stroke.color == colour),
            egui::Shape::Vec(all) => all.iter().map(|s| count(s, colour)).sum(),
            _ => 0,
        }
    }
    let [r, g, b] = rgb;
    let colour = egui::Color32::from_rgb(r, g, b);
    let shapes = &h.output().shapes;
    shapes.iter().map(|s| count(&s.shape, colour)).sum()
}

#[test]
fn place_it_on_the_card_then_point_and_pull_the_trigger() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    assert!(t.says(NOT_PLACED));
    t.h.state_mut().canvas.view = crate::editor::canvas::CanvasView::Stage;
    assert_eq!(rings(&t.h, player_rgb(1)), 0);
    click(&mut t.h, &place_label("Pad 2"));
    t.read(0.05);
    // What to do is said, and the ring is on the canvas, whatever view was open.
    assert!(t.says("Point Pad 2 at the spot"));
    assert_eq!(rings(&t.h, player_rgb(1)), 1);
    assert!(t.says(Stands::Following.words()));
    // Off the mark: point at the middle and press Recentre.
    t.turn(1, 0.3);
    click(&mut t.h, RECENTRE);
    t.turn(1, 0.2);
    t.pull(1);
    let (x, y, by_hand) = t.placed(1).unwrap();
    assert!((x - 0.7).abs() < 0.03 && (y - 0.5).abs() < 0.03, "{x} {y}");
    assert!(by_hand);
    assert!(t.says(Stands::ByHand.words()) && !t.says(Stands::Found.words()));
    assert!(t.h.query_by_label(STOP_PLACING).is_none());
    t.editor().undo();
    settle(&mut t.h);
    assert!(t.says(NOT_PLACED));
}

#[test]
fn the_ring_is_on_the_wall_too_and_never_in_a_show() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    click(&mut t.h, &place_label("Pad 2"));
    // Opened after the click: a window here lies over the panels.
    t.editor().open_outputs = vec!["left".into()];
    t.read(0.05);
    assert_eq!(t.h.state().canvas.output.as_deref(), Some("left"));
    assert_eq!(rings(&t.h, player_rgb(1)), 2, "the canvas and the wall");
    // The show starts in the middle of it.
    t.editor().enter_show_mode();
    settle(&mut t.h);
    assert_eq!(rings(&t.h, player_rgb(1)), 0);
    assert!(t.h.query_by_label(STOP_PLACING).is_none());
    t.pull(1);
    assert_eq!(t.placed(1), None);
}

#[test]
fn placing_is_off_in_a_show_and_the_button_says_why() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    t.editor().show_mode = true;
    settle(&mut t.h);
    assert!(!t.editor().start_placing_all());
    assert_eq!(t.h.state().editor.status, OFF_IN_A_SHOW);

    let mut card_editor = Editor::new(demo_project(), None);
    let lamp_id = t.pads[1].id();
    card_editor.set_pads_at(&t.pads, t.now);
    assert!(card_editor.bind_pad_role(&lamp_id, ControllerRole::RoomLamp));
    card_editor.set_pads_at(&t.pads, t.now + Duration::from_millis(10));
    card_editor.show_mode = true;
    let pad = card_editor
        .game
        .pads
        .pads
        .iter()
        .find(|p| p.id == lamp_id)
        .cloned()
        .unwrap();
    let label = place_label(&pad.label);
    let actions = crate::editor::panels::Actions::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 220.0))
        .build_ui_state(
            move |ui, (ed, act): &mut (Editor, crate::editor::panels::Actions)| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                crate::editor::panels::steps::pad_card::card(ui, ed, act, &pad, false);
            },
            (card_editor, actions),
        );
    h.run_steps(2);
    let btn = h.get_by_label(&label);
    assert!(btn.accesskit_node().is_disabled());
    btn.hover();
    h.run_steps(6);
    assert!(h
        .query_all_by_label_contains(OFF_IN_A_SHOW)
        .next()
        .is_some());
}

#[test]
fn one_with_no_gyro_is_dragged_to_its_place() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), xbox(1)], &[1]);
    click(&mut t.h, &place_label("Pad 2"));
    assert!(t.says("sends no motion, so it cannot point"));
    assert!(
        t.h.query_by_label(RECENTRE).is_none(),
        "nothing to recentre"
    );
    let wall = t.h.state().canvas.last_rect.unwrap();
    let at = |x: f32, y: f32| wall.lerp_inside(egui::vec2(x, y));
    drag(&mut t.h, at(0.5, 0.5), at(0.3, 0.6));
    let (x, y, by_hand) = t.placed(1).unwrap();
    assert!((x - 0.3).abs() < 0.02 && (y - 0.6).abs() < 0.02, "{x} {y}");
    assert!(by_hand);
    assert!(t.h.query_by_label(STOP_PLACING).is_none());
}

#[test]
fn several_lamps_are_placed_one_after_another() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1), gyro(2)], &[1, 2]);
    click(&mut t.h, PLACE_ALL);
    t.read(0.05);
    assert!(t.says("Lamp 1 of 2. Point Pad 2"));
    assert_eq!(rings(&t.h, player_rgb(1)), 1);
    t.turn(1, -0.2);
    t.pull(1);
    assert!(t.says("Lamp 2 of 2. Point Pad 3"));
    t.turn(2, 0.2);
    t.pull(2);
    assert!(t.placed(1).unwrap().0 < 0.35 && t.placed(2).unwrap().0 > 0.65);
    assert!(t.says("Both lamps placed"));
    // Stopped after the first of a second round, the other keeps what it had.
    click(&mut t.h, PLACE_ALL);
    t.read(0.05);
    let before = t.placed(2);
    t.pull(1);
    click(&mut t.h, STOP_PLACING);
    assert_eq!(t.placed(2), before);
    assert!((t.placed(1).unwrap().0 - 0.5).abs() < 0.02);
}

#[test]
fn a_lamp_the_camera_finds_later_is_no_longer_placed_by_you() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    click(&mut t.h, PLACE_LAMP);
    t.read(0.05);
    t.pull(1);
    assert!(t.says(Stands::ByHand.words()));
    // What the camera's look ends with.
    let id = t.pads[1].id();
    t.editor().place_lamp(&id, place(0.4));
    settle(&mut t.h);
    assert!(t.says(Stands::Found.words()) && !t.says(Stands::ByHand.words()));
    // Its own trigger does not take it from there.
    t.pads[1].state.rt = 255;
    t.turn(1, 0.2);
    assert!(t.says(Stands::Found.words()));
    assert_eq!(t.placed(1), Some((0.4, 0.5, false)));
}

#[test]
fn a_lamp_that_sleeps_keeps_its_place_and_one_without_is_placed_from_its_card() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    let lamp = t.pads.pop().unwrap();
    t.read(0.05);
    // Not here, and never placed: its card still offers it, with a drag.
    click(&mut t.h, &place_label("Pad 2"));
    assert!(t.says("Pad 2 is not connected."));
    let wall = t.h.state().canvas.last_rect.unwrap();
    click_at(&mut t.h, wall.lerp_inside(egui::vec2(0.25, 0.5)));
    t.pads.push(lamp);
    let (x, _, by_hand) = t.placed(1).unwrap();
    assert!((x - 0.25).abs() < 0.02 && by_hand);
    // Awake again, lying where it was: nothing to do.
    t.read(6.0);
    assert!(t.says(Stands::ByHand.words()) && !t.says(Stands::Moved.words()));
    let lamp = t.pads.pop().unwrap();
    t.read(1.0);
    t.pads.push(lamp);
    t.read(6.0);
    assert!(t.says(Stands::ByHand.words()) && !t.says(Stands::Moved.words()));
}

#[test]
fn clear_place_is_on_the_cards_menu_and_behind_more_and_undo_brings_it_back() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0), gyro(1)], &[1]);
    let id = t.pads[1].id();
    t.editor().place_lamp(&id, place(0.4));
    settle(&mut t.h);
    let open = |h: &mut App| {
        h.get_by_label("Pad 2").scroll_to_me();
        h.run_steps(20);
        let at = h.get_by_label("Pad 2").rect().center();
        right_click_at(h, at);
    };
    open(&mut t.h);
    assert!(t.h.query_by_label(PLACE_IT).is_some());
    item(&mut t.h, CLEAR_PLACE);
    assert_eq!(t.placed(1), None);
    assert!(t.h.state().editor.status.contains("Undo brings it back"));
    t.editor().undo();
    settle(&mut t.h);
    assert_eq!(t.placed(1), Some((0.4, 0.5, false)));
    // The same, behind More; and placing it again starts from the menu.
    click(&mut t.h, &more_label("Pad 2", false));
    click(&mut t.h, &clear_label("Pad 2"));
    assert_eq!(t.placed(1), None);
    click(&mut t.h, &more_label("Pad 2", true));
    open(&mut t.h);
    item(&mut t.h, PLACE_IT);
    assert!(t.h.query_by_label(STOP_PLACING).is_some());
}

#[test]
fn one_controller_that_does_everything_is_placed_without_a_camera() {
    let _settings = settings_guard();
    let mut t = Table::with(vec![gyro(0)], &[]);
    assert!(t.h.query_by_label(&lamp_label("Pad 1")).is_none());
    click(&mut t.h, PLACE);
    t.read(0.05);
    assert!(t.says("Point Pad 1 at the spot"));
    assert!(t.h.query_by_label(STOP_PLACING).is_some());
    t.turn(0, 0.2);
    t.pull(0);
    assert!((t.placed(0).unwrap().0 - 0.7).abs() < 0.03);
    assert!(t.says(Stands::ByHand.words()));
}

#[test]
fn an_effect_that_plays_round_controllers_offers_to_place_one() {
    let _settings = settings_guard();
    let mut t = Table::with(Vec::new(), &[]);
    let kind = SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Fireflies,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    };
    assert!(t.editor().edit(|p| {
        p.sources.push(Source {
            id: "flies".into(),
            kind,
        });
    }));
    design_library(&mut t.h);
    t.editor().selection = Selection::Source("flies".into());
    settle(&mut t.h);
    assert!(t.says("none has a place yet"));
    // With none connected it can still be given its place on the canvas.
    t.h.get_by_label("Place a controller").click_accesskit();
    settle(&mut t.h);
    assert!(t.says("No controller is connected."));
    let wall = t.h.state().canvas.last_rect.unwrap();
    click_at(&mut t.h, wall.lerp_inside(egui::vec2(0.6, 0.5)));
    let game = &t.h.state().editor.project.game;
    let place = game.controller_location.clone().unwrap();
    assert!(place.by_hand && (place.projector_pos.unwrap()[0] - 0.6).abs() < 0.02);
    assert!(t.says("Plays round the controllers standing in the room."));
    assert!(t.h.query_by_label("Place a controller").is_none());
}
