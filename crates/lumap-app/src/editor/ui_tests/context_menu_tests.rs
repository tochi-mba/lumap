//! Right-click menus on the canvas and the stage: a surface, a corner, empty canvas, a
//! projector and empty stage each open their own menu, and its items make real, undoable edits.

use super::*;
use crate::editor::canvas_menu::{ADD_HERE, BEND, COPY, PASTE_HERE};
use crate::editor::stage::menu::{ADD, IDENTIFY, SHOW_MODE};
use egui_kittest::kittest::NodeT;
use lumap_core::project::Placement;

fn on_map() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

/// A secondary click at a screen position (press, release, settle).
pub(super) fn right_click_at(h: &mut Harness<'static, LumapApp>, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(pos);
    settle(h);
    h.event(button(true));
    settle(h);
    h.event(button(false));
    settle(h);
}

/// Clicks a menu item: the open menu is drawn over everything else, so the last match.
pub(super) fn item(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap().click();
    settle(h);
}

/// Where normalised point `p` of the projector picture is on screen now.
fn on_canvas(h: &Harness<'static, LumapApp>, p: Vec2) -> egui::Pos2 {
    Mapping {
        rect: h.state().canvas.last_rect.unwrap(),
    }
    .to_screen(p)
}

fn selected(h: &Harness<'static, LumapApp>) -> Option<String> {
    match &h.state().editor.selection {
        Selection::Surface { id, .. } => Some(id.clone()),
        _ => None,
    }
}

#[test]
fn a_right_click_on_a_canvas_surface_selects_it_and_its_menu_bends_and_resets_it() {
    let _settings = settings_guard();
    let mut h = on_map();
    assert_eq!(selected(&h), None);
    let before = surface_warp(&h, "wall-left");

    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    assert_eq!(
        selected(&h).as_deref(),
        Some("wall-left"),
        "the click selects"
    );
    let undo = h.state().editor.history.undo_len();
    item(&mut h, BEND);
    assert!(matches!(surface_warp(&h, "wall-left"), WarpKind::Bezier(_)));
    assert_eq!(h.state().editor.history.undo_len(), undo + 1, "one step");

    // The Layers list's own items are there too. Off the middle: a curve has a point there,
    // and a right-click on a point opens the point's menu.
    let inside = on_canvas(&h, Vec2::new(0.25, 0.42));
    right_click_at(&mut h, inside);
    item(&mut h, "Fill the whole picture");
    assert_eq!(surface_warp(&h, "wall-left"), WarpKind::default());

    // Both edits undo, one step each.
    h.state_mut().editor.undo();
    assert!(matches!(surface_warp(&h, "wall-left"), WarpKind::Bezier(_)));
    h.state_mut().editor.undo();
    assert_eq!(surface_warp(&h, "wall-left"), before);
}

#[test]
fn a_right_click_on_a_corner_resets_and_pins_that_corner() {
    let _settings = settings_guard();
    let mut h = on_map();
    click(&mut h, "wall-left");
    let WarpKind::Quad(q) = surface_warp(&h, "wall-left") else {
        panic!("the demo's wall is four corners")
    };
    let corner = on_canvas(&h, q.corners[2]);
    right_click_at(&mut h, corner);
    item(&mut h, "Reset this corner");
    let WarpKind::Quad(reset) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert_eq!(reset.corners[2], Vec2::new(1.0, 1.0));
    assert_eq!(reset.corners[0], q.corners[0], "only that corner moved");

    let corner = on_canvas(&h, reset.corners[2]);
    right_click_at(&mut h, corner);
    item(&mut h, "Pin this corner");
    let pins = &h.state().editor.project.surface("wall-left").unwrap().pins;
    assert_eq!(pins.len(), 1);
    assert!(
        pins[0].at.distance(Vec2::new(1.0, 1.0)) < 1e-6,
        "{:?}",
        pins[0].at
    );

    h.state_mut().editor.undo();
    assert!(h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .pins
        .is_empty());
    h.state_mut().editor.undo();
    assert_eq!(surface_warp(&h, "wall-left"), WarpKind::Quad(q));
}

#[test]
fn a_right_click_on_empty_canvas_adds_pastes_and_switches_the_view() {
    let _settings = settings_guard();
    let mut h = on_map();
    // Clear the left projector so the whole picture is empty canvas.
    h.state_mut()
        .editor
        .edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
    settle(&mut h);
    let count = h.state().editor.project.surfaces.len();

    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    assert_eq!(selected(&h), None, "empty canvas selects nothing");
    item(&mut h, ADD_HERE);
    assert_eq!(h.state().editor.project.surfaces.len(), count + 1);
    let new = selected(&h).unwrap();
    let s = h.state().editor.project.surface(&new).unwrap();
    assert_eq!(s.output, "left");
    assert!(s.warp.centre().distance(Vec2::new(0.5, 0.5)) < 1e-6);

    // Copy it, paste it in a free corner.
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    item(&mut h, COPY);
    let corner = on_canvas(&h, Vec2::new(0.12, 0.85));
    right_click_at(&mut h, corner);
    item(&mut h, PASTE_HERE);
    assert_eq!(h.state().editor.project.surfaces.len(), count + 2);
    let pasted = selected(&h).unwrap();
    assert_ne!(pasted, new);
    let p = h.state().editor.project.surface(&pasted).unwrap();
    assert!(p.warp.centre().distance(Vec2::new(0.12, 0.85)) < 1e-6);
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.surface(&pasted).is_none());
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.surface(&new).is_none());

    // The view switch is there too.
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    item(&mut h, "See the stage");
    assert!(h.state().canvas.is_stage());
}

/// The four corners of a pale rectangle painted on the left projector's scanned wall, `inside`
/// camera pixels in from its edges.
fn scan_with_rectangle(h: &mut Harness<'static, LumapApp>, inside: u32) -> WarpKind {
    let mut scan = crate::editor::wall::tests::leaning_scan("left");
    scan.white = lumap_vision::Gray::from_fn(scan.white.width, scan.white.height, |x, y| {
        if (40..120).contains(&x) && (22..67).contains(&y) {
            230
        } else {
            20
        }
    });
    let (w, d) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    let (x0, y0, x1, y1) = (40 + inside, 22 + inside, 120 - inside, 67 - inside);
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| {
        let p = scan.corr.get(x, y).unwrap();
        Vec2::new(p.x / w, p.y / d)
    });
    h.state_mut().editor.scans.put(scan);
    WarpKind::Quad(lumap_core::warp::Quad { corners })
}

#[test]
fn a_surface_is_snapped_to_edges_from_its_menu_which_waits_for_a_scan() {
    const SNAP: &str = "Snap to edges";
    let _settings = settings_guard();
    let mut h = on_map();
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    let greyed = h.get_all_by_label(SNAP).last().unwrap();
    assert!(greyed.accesskit_node().is_disabled(), "nothing is scanned");
    h.key_press(Key::Escape);
    settle(&mut h);

    let rough = scan_with_rectangle(&mut h, 3);
    h.state_mut().editor.set_warp("wall-left", rough.clone());
    h.state_mut().editor.commit();
    settle(&mut h);
    let steps = h.state().editor.history.undo_len();
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    // Once there is a scan the item says what it would do.
    item(&mut h, "Snap to edges: all 4 sides will move");
    assert_eq!(
        h.state().editor.status,
        "wall-left: Moved all 4 sides. Undo puts it back."
    );
    assert_ne!(surface_warp(&h, "wall-left"), rough);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);

    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    item(&mut h, "Snap to edges: already on the edges");
    assert_eq!(h.state().editor.status, "wall-left: Already on the edges.");
    h.state_mut().editor.undo();
    assert_eq!(surface_warp(&h, "wall-left"), rough);
}

/// How many outlines and sides the canvas has drawn ahead of a press.
fn drawn(h: &Harness<'static, LumapApp>) -> usize {
    h.state().canvas.ghost.drawn
}

#[test]
fn snap_to_edges_is_drawn_before_the_press_and_the_card_says_what_it_did() {
    const AHEAD: &str = "Snap to edges: all 4 sides will move";
    const DONE: &str = "Moved all 4 sides. Undo puts it back.";
    let _settings = settings_guard();
    let mut h = on_map();
    let rough = scan_with_rectangle(&mut h, 3);
    h.state_mut().editor.set_warp("wall-left", rough.clone());
    h.state_mut().editor.commit();
    settle(&mut h);
    let steps = h.state().editor.history.undo_len();
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    assert_eq!(drawn(&h), 0, "nothing is pointed at yet");

    h.get_all_by_label(AHEAD).last().unwrap().hover();
    settle(&mut h);
    assert_eq!(drawn(&h), 4, "every side at its new place");
    // Another item takes it off again, and the keyboard's focus brings it back.
    h.get_all_by_label(COPY).last().unwrap().hover();
    settle(&mut h);
    assert_eq!(drawn(&h), 0);
    h.get_all_by_label(AHEAD).last().unwrap().focus();
    settle(&mut h);
    assert_eq!(drawn(&h), 4);
    assert_eq!(
        surface_warp(&h, "wall-left"),
        rough,
        "looking moves nothing"
    );
    assert_eq!(h.state().editor.history.undo_len(), steps);

    item(&mut h, AHEAD);
    assert_eq!(drawn(&h), 0);
    assert_ne!(surface_warp(&h, "wall-left"), rough);
    click(&mut h, "Transform");
    assert!(h.query_by_label(DONE).is_some(), "the card says it");
    h.state_mut().editor.undo();
    settle(&mut h);
    assert_eq!(surface_warp(&h, "wall-left"), rough);
    assert!(h.query_by_label(DONE).is_none(), "it is no longer so");
}

#[test]
fn snap_to_edges_is_greyed_out_with_the_reason_when_no_edge_is_near() {
    let _settings = settings_guard();
    let mut h = on_map();
    let warp = scan_with_rectangle(&mut h, 3);
    h.state_mut().editor.set_warp("wall-left", warp);
    h.state_mut().editor.commit();
    // The same wall, plain grey.
    let plain = crate::editor::wall::tests::leaning_scan("left");
    h.state_mut().editor.scans.put(plain);
    settle(&mut h);
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    let greyed = h
        .get_all_by_label("Snap to edges: nothing to snap to")
        .last()
        .unwrap();
    assert!(greyed.accesskit_node().is_disabled());
    assert_eq!(
        greyed.accesskit_node().description().as_deref(),
        Some("All 4 sides stay: no clear edge there.")
    );
}

/// The demo with "left" on the first display, in Rig's stage.
fn on_stage() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
    });
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());
    h
}

fn left_on_stage(h: &Harness<'static, LumapApp>) -> egui::Pos2 {
    let rects = &h.state().canvas.stage_rects;
    let (_, r) = rects.iter().find(|(id, _)| id == "left").unwrap();
    r.center()
}

#[test]
fn a_right_click_on_a_stage_projector_identifies_it_and_switches_it_off_for_the_show() {
    let _settings = settings_guard();
    let mut h = on_stage();
    let at = left_on_stage(&h);
    right_click_at(&mut h, at);
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("left".into()),
        "the click selects the projector"
    );
    item(&mut h, IDENTIFY);
    assert!(h
        .state_mut()
        .editor
        .identify_active(std::time::Instant::now()));

    let at = left_on_stage(&h);
    right_click_at(&mut h, at);
    item(&mut h, SHOW_MODE);
    assert!(!h.state().editor.project.output("left").unwrap().enabled);
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.output("left").unwrap().enabled);
}

#[test]
fn a_right_click_on_empty_stage_adds_a_projector() {
    let _settings = settings_guard();
    let mut h = on_stage();
    // Above the displays, which are fitted in the middle of the stage.
    let stage = h.state().canvas.last_rect.unwrap();
    let empty = egui::pos2(stage.center().x, stage.top() + 8.0);
    assert!(h
        .state()
        .canvas
        .stage_monitor_rects
        .iter()
        .all(|(_, r)| !r.contains(empty)));
    right_click_at(&mut h, empty);
    item(&mut h, ADD);
    assert_eq!(h.state().editor.project.outputs.len(), 3);
    h.state_mut().editor.undo();
    assert_eq!(h.state().editor.project.outputs.len(), 2);
}
