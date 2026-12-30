//! A Set up tool on the wall, through the real UI: the ways to take it off, and what takes it
//! off by itself. Projector windows are drawn on a screen of their own, as on a real computer,
//! so what is written on the wall can be read and a key can be pressed there.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::Actions;
use crate::editor::scan::Kind;
use crate::editor::Editor;
use egui_kittest::kittest::{NodeT, Queryable};
use lumap_core::project::demo_project;
use lumap_session::state::tool_stage::ToolKind;
use lumap_sources::cards::Card;
use lumap_sources::live_input::camera::FakeCamera;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SHARP: ToolKind = ToolKind::Card(Card::Sharp);

/// The projector windows of a test.
#[derive(Clone, Default)]
pub(super) struct Wall {
    /// Every word a projector window drew on its last pass.
    words: Rc<RefCell<Vec<String>>>,
    /// Escape is pressed in the next window drawn.
    escape: Rc<Cell<bool>>,
}

fn words_of(shape: &egui::Shape, into: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(text) => into.push(text.galley.text().to_string()),
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| words_of(s, into)),
        _ => {}
    }
}

/// Gives projector windows a screen of their own from now on.
pub(super) fn windows_apart(ctx: &egui::Context) -> Wall {
    let wall = Wall::default();
    let inner = wall.clone();
    ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
        let id = viewport.ids.this;
        let mut raw = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        let info = egui::ViewportInfo {
            parent: Some(viewport.ids.parent),
            native_pixels_per_point: Some(1.0),
            ..egui::ViewportInfo::default()
        };
        raw.viewports.insert(id, info);
        if inner.escape.take() {
            raw.events.push(egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        let mut drawn = ctx.run_ui(raw, |ui| (viewport.viewport_ui_cb)(ui));
        drawn.textures_delta.clear();
        let mut words = Vec::new();
        for clipped in &drawn.shapes {
            words_of(&clipped.shape, &mut words);
        }
        *inner.words.borrow_mut() = words;
    });
    wall
}

fn demo() -> (Harness<'static, LumapApp>, Wall) {
    let h = harness(Editor::new(demo_project(), None));
    let wall = windows_apart(&h.ctx);
    (h, wall)
}

fn up(h: &Harness<'static, LumapApp>) -> bool {
    h.state().editor.tool_stage_active()
}

#[test]
fn a_scan_takes_a_tool_off_first_and_nothing_of_it_is_on_the_wall() {
    let _settings = settings_guard();
    let name = "Camera for a scan with a tool left up (ui test)";
    let (mut h, wall) = demo();
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    let camera = Arc::new(FakeCamera::solid(name, 64, 36, [40, 40, 40, 255]));
    h.state_mut().camera = listed(CameraHub::new(camera as Arc<_>));
    h.state_mut().editor.project.camera.device = name.into();
    design_library(&mut h);
    click(&mut h, "Is it sharp?");
    assert!(up(&h));
    assert_eq!(h.state().editor.open_outputs, ["left"]);
    let (_, card) = h.state().editor.scan_pattern.clone().unwrap();

    let actions = Actions {
        scan: Some((Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    assert!(!up(&h));
    // The scan's first picture is up, in the window it opened for itself.
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().editor.scan_pattern.is_some()
    }));
    h.run_steps(2);
    let (_, picture) = h.state().editor.scan_pattern.clone().unwrap();
    assert!(!Arc::ptr_eq(&picture, &card));
    assert!(!up(&h));
    let words = wall.words.borrow().clone();
    assert!(words.is_empty(), "words over the stripes: {words:?}");
    // Nothing of the tool is left to take the scan's picture away.
    assert!(!h.state_mut().editor.exit_tool_stage());
    assert!(h.state().editor.scan_pattern.is_some());
}

#[test]
fn a_controller_search_the_reveal_and_the_labs_picture_take_a_tool_off() {
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    let put_up = |h: &mut Harness<'static, LumapApp>| {
        assert!(h.state_mut().editor.enter_tool_stage("left", SHARP));
    };
    put_up(&mut h);
    let actions = Actions {
        locate_lamp: Some("pad".into()),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    assert!(!up(&h));
    assert!(
        h.state().live.beacon.is_some(),
        "it did not wait for the tool"
    );
    h.state_mut().live.beacon = None;

    put_up(&mut h);
    let actions = Actions {
        scan_reveal: true,
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    assert!(!up(&h) && h.state().editor.scan_pattern.is_none());

    put_up(&mut h);
    let clear = lumap_control::lab::Action::ShowPattern {
        projector: "left".into(),
        pattern: lumap_control::lab::Pattern::Clear,
    };
    let ctx = h.ctx.clone();
    let done = crate::editor::lab::act::run(h.state_mut(), &ctx, &clear, Instant::now());
    assert_eq!(done["ok"], true, "{done}");
    assert!(!up(&h) && h.state().editor.scan_pattern.is_none());
}

#[test]
fn escape_takes_a_tool_off_from_the_app_and_from_the_projectors_window() {
    let _settings = settings_guard();
    let (mut h, wall) = demo();
    let logo = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    design_library(&mut h);
    h.state_mut().editor.selection = logo.clone();
    click(&mut h, "Is it sharp?");
    assert!(up(&h));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!up(&h));
    assert!(h.state().editor.open_outputs.is_empty());
    assert_eq!(h.state().editor.selection, logo, "one thing at a time");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().editor.selection, Selection::None);

    h.state_mut().editor.selection = logo.clone();
    click(&mut h, "Is it sharp?");
    assert!(up(&h));
    wall.escape.set(true);
    settle(&mut h);
    assert!(!wall.escape.get(), "the window saw the key");
    assert!(!up(&h));
    assert_eq!(h.state().editor.selection, logo);
}

#[test]
fn every_part_of_the_app_says_which_tool_is_up_and_takes_it_off() {
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    for ws in [
        "Rig",
        "Design",
        "Ambient",
        "Interactive",
        "Perform",
        "Start",
    ] {
        assert!(h.state_mut().editor.enter_tool_stage("left", SHARP));
        if ws == "Start" {
            h.state_mut().panels.home = true;
            settle(&mut h);
        } else {
            workspace(&mut h, ws);
        }
        assert!(
            h.query_by_label("On the wall: Is it sharp?, on projector left.")
                .is_some(),
            "in {ws}"
        );
        click(&mut h, "Take it off");
        assert!(!up(&h), "in {ws}");
        assert!(h.query_by_label("Take it off").is_none(), "in {ws}");
    }
}

#[test]
fn a_card_goes_on_one_surface_and_on_through_the_questions_and_never_into_the_show() {
    use crate::editor::panels::steps::library_menu::{ADD_AMBIENT, CARD_SURFACE, INSPECT};
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    design_library(&mut h);
    let show = h.state().editor.project.clone();
    let undo = h.state().editor.history.undo_len();
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    h.get_by_label("Is it straight?").scroll_to_me();
    h.run_steps(20);
    h.get_by_label("Is it straight?").click_secondary();
    settle(&mut h);
    for gone in [ADD_AMBIENT, INSPECT] {
        assert!(h.query_by_label(gone).is_none(), "{gone} is for content");
    }
    h.get_by_label(CARD_SURFACE).click();
    settle(&mut h);
    let surface = |h: &Harness<'static, LumapApp>| {
        let up = h.state().editor.tool_up().cloned();
        up.map(|up| (up.kind, up.surface))
    };
    let on =
        |card, surface: Option<&str>| Some((ToolKind::Card(card), surface.map(str::to_string)));
    assert_eq!(surface(&h), on(Card::Straight, Some("wall-left")));
    click(&mut h, "Next card");
    assert_eq!(surface(&h), on(Card::Sharp, Some("wall-left")));
    click(&mut h, "On the whole projector");
    assert_eq!(surface(&h), on(Card::Sharp, None));
    click(&mut h, "Only on wall-left");
    assert_eq!(surface(&h), on(Card::Sharp, Some("wall-left")));
    // The card that is up is off with one press of its tile.
    click(&mut h, "Is it sharp?");
    assert!(!up(&h));
    assert_eq!(h.state().editor.project, show);
    assert_eq!(h.state().editor.history.undo_len(), undo);
}

#[test]
fn a_card_is_drawn_for_the_window_it_is_in() {
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    h.state_mut()
        .editor
        .edit(|p| p.output_mut("left").unwrap().width = 1024);
    assert!(h.state_mut().editor.enter_tool_stage("left", SHARP));
    assert!(eventually(|| {
        h.run_steps(1);
        let (_, frame) = h.state().editor.scan_pattern.clone().unwrap();
        (frame.width, frame.height) == (1280, 720)
    }));
    assert!(up(&h));
}

#[test]
fn a_tool_left_alone_comes_off_and_whoever_comes_back_is_told() {
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    let undo = h.state().editor.history.undo_len();
    let show = h.state().editor.project.clone();
    assert!(h.state_mut().editor.enter_tool_stage("left", SHARP));
    settle(&mut h);
    let (ctx, now) = (h.ctx.clone(), Instant::now());
    let later = |m: u64| now + Duration::from_mins(m);
    h.state_mut().tick_tool(&ctx, later(19));
    assert!(up(&h));
    h.state_mut().tick_tool(&ctx, later(21));
    assert!(!up(&h));
    let said = h.state().editor.status.clone();
    assert!(said.contains("by itself"), "{said}");
    assert_eq!(h.state().editor.project, show);
    assert_eq!(h.state().editor.history.undo_len(), undo);
    h.hover_at(egui::pos2(700.0, 450.0));
    settle(&mut h);
    assert!(h.state().panels.toasts.iter().any(|t| t.text == said));
    assert_eq!(h.state_mut().editor.take_tool_note(), None, "said once");
}

#[test]
fn fine_grid_from_the_scan_opens_by_name_and_takes_off_cleanly() {
    let _settings = settings_guard();
    let (mut h, _wall) = demo();
    design_library(&mut h);
    let tile = "Fine grid from the scan";
    assert!(h.query_by_label(tile).is_some());
    // Without a scan, the card is held (disabled) and clicking does not open it.
    assert!(h.get_by_label(tile).accesskit_node().is_disabled());
    assert!(!up(&h));

    let scan = lumap_session::scan::leaning_scan("left");
    assert!(scan.wall.is_some());
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);
    assert!(!h.get_by_label(tile).accesskit_node().is_disabled());
    click(&mut h, tile);
    assert_eq!(
        h.state().editor.tool_up().map(|u| u.kind),
        Some(ToolKind::FineGridFromScan)
    );
    assert!(h
        .query_by_label("On the wall: Fine grid from the scan, on projector left.")
        .is_some());
    click(&mut h, "Take it off");
    assert!(!up(&h));
}
