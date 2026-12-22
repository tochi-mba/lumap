//! A Library tile does what a person expects: a double-click leaves it on, let go on empty canvas
//! it gets a surface there, and Ctrl+K finds it by its name. Each is one undo.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::canvas::CanvasView;
use crate::editor::panels::steps::library_list::everything;
use lumap_core::looks::{Look, LOOKS};
use lumap_core::project::{GeneratorKind, Placement, Project, Source, SourceKind, Surface};
use lumap_core::warp::Quad;

type Ui = Harness<'static, LumapApp>;

fn on_library() -> Ui {
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    h
}

fn show(h: &Ui) -> Project {
    h.state().editor.project.clone()
}

fn source_of(h: &Ui, surface: &str) -> String {
    show(h).surface(surface).unwrap().source.clone()
}

fn steps(h: &Ui) -> usize {
    h.state().editor.history.undo_len()
}

/// The middle of the tile called `label`, once it has come to rest in view.
fn tile_at(h: &mut Ui, label: &str) -> egui::Pos2 {
    for frames in [20, 6] {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(frames);
    }
    h.get_by_label(label).rect().center()
}

/// The primary button going down or up at `pos`.
fn primary(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Hands `events` over in one frame and draws one more, so what a press moved has come to rest
/// before the next: a fifth of a second in all.
fn quickly(h: &mut Ui, events: &[egui::Event]) {
    let now = h.ctx.input(|i| i.time);
    h.input_mut().events.extend_from_slice(events);
    for later in [0.1, 0.2] {
        h.input_mut().time = Some(now + later);
        h.step();
    }
    h.input_mut().time = None;
}

/// Two clicks at `at`, a fifth of a second apart.
fn double_click(h: &mut Ui, at: egui::Pos2) {
    h.hover_at(at);
    settle(h);
    for _ in 0..2 {
        quickly(h, &[primary(at, true), primary(at, false)]);
    }
    settle(h);
}

/// `wall-left` in the top left corner of its projector, so most of the picture is empty.
fn with_room_to_spare(h: &mut Ui) {
    let small = [(0.05, 0.05), (0.3, 0.05), (0.3, 0.3), (0.05, 0.3)];
    let corners = small.map(|(x, y)| Vec2::new(x, y));
    let editor = &mut h.state_mut().editor;
    editor.set_warp("wall-left", WarpKind::Quad(Quad { corners }));
    editor.commit();
    settle(h);
}

/// The one surface `after` has and `before` does not.
fn new_surface(before: &Project, after: &Project) -> Surface {
    let new: Vec<&Surface> = (after.surfaces.iter())
        .filter(|s| before.surface(&s.id).is_none())
        .collect();
    assert_eq!(new.len(), 1, "{new:?}");
    new[0].clone()
}

/// Opens the palette, types `query` and presses Enter on the first line.
fn find(h: &mut Ui, query: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(h);
    assert!(h.state().panels.palette.open);
    h.event(egui::Event::Text(query.into()));
    settle(h);
    assert_eq!(h.state().panels.palette.query, query);
    h.key_press(Key::Enter);
    settle(h);
    assert!(!h.state().panels.palette.open);
}

#[test]
fn a_double_click_leaves_the_tile_on_and_a_later_click_takes_it_off() {
    let mut h = on_library();
    let (before, undo) = (show(&h), steps(&h));
    let at = tile_at(&mut h, "Campfire");
    double_click(&mut h, at);
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");
    assert_eq!(steps(&h), undo + 1, "one undo");
    click(&mut h, "Campfire");
    assert_eq!(show(&h), before, "a click on its own takes it off");
    let at = tile_at(&mut h, "Campfire");
    double_click(&mut h, at);
    assert!(h.state_mut().editor.undo());
    assert_eq!(show(&h), before);
}

#[test]
fn a_press_without_the_pointer_is_never_the_rest_of_a_double_click() {
    let mut h = on_library();
    let before = show(&h);
    tile_at(&mut h, "Campfire");
    // What a screen reader sends; Enter and Space on a tile are the same to egui.
    h.get_by_label("Campfire").click_accesskit();
    quickly(&mut h, &[]);
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");
    h.get_by_label("Campfire").click_accesskit();
    quickly(&mut h, &[]);
    assert_eq!(
        show(&h),
        before,
        "a fifth of a second later it is taken off"
    );
}

#[test]
fn quick_clicks_on_two_tiles_are_two_presses() {
    let mut h = on_library();
    // Two looks side by side, so both are in view.
    let tiles: Vec<(&Look, egui::Pos2)> = (LOOKS.iter())
        .filter(|look| look.kind != GeneratorKind::SomebodysInThere)
        .filter_map(|look| {
            let mut all = h.query_all_by_label(look.name);
            let at = all.next()?.rect().center();
            all.next().is_none().then_some((look, at))
        })
        .collect();
    let (first, second) = (tiles.iter())
        .find_map(|(a, p)| {
            let beside =
                |(b, q): &&(&Look, egui::Pos2)| a.name != b.name && (p.y - q.y).abs() < 1.0;
            tiles.iter().find(beside).map(|(b, _)| (*a, *b))
        })
        .unwrap();
    tile_at(&mut h, first.name);
    for look in [first, second] {
        let at = h.get_by_label(look.name).rect().center();
        let moved = egui::Event::PointerMoved(at);
        quickly(&mut h, &[moved, primary(at, true), primary(at, false)]);
        assert_eq!(source_of(&h, "wall-left"), look.source_id());
    }
}

#[test]
fn a_tile_let_go_on_empty_canvas_gets_a_surface_there_and_one_undo_takes_both_away() {
    let mut h = on_library();
    with_room_to_spare(&mut h);
    for (label, shows) in [
        ("Northern lights", "look-northern-lights"),
        ("Warm amber", "Warmamber"),
    ] {
        let (before, undo) = (show(&h), steps(&h));
        let from = tile_at(&mut h, label);
        let rect = h.state().canvas.last_rect.unwrap();
        let there = Vec2::new(0.7, 0.65);
        drag(&mut h, from, Mapping { rect }.to_screen(there));
        let after = show(&h);
        let made = new_surface(&before, &after);
        assert_eq!(
            (made.output.as_str(), made.source.as_str()),
            ("left", shows)
        );
        let centre = made.warp.centre();
        assert!(centre.distance(there) < 0.02, "{centre:?}");
        assert_eq!(source_of(&h, "wall-left"), "grid", "nothing else changed");
        assert_eq!(
            h.state().editor.selection,
            Selection::Surface {
                id: made.id,
                mask: None
            }
        );
        assert_eq!(steps(&h), undo + 1, "{label}: one undo");
        assert!(h.state_mut().editor.undo());
        assert_eq!(show(&h), before);
        settle(&mut h);
    }
}

#[test]
fn in_the_stage_view_a_tile_goes_on_a_surface_or_makes_one() {
    let mut h = on_library();
    with_room_to_spare(&mut h);
    h.state_mut().editor.edit(|p| {
        for (output, (monitor, x)) in p
            .outputs
            .iter_mut()
            .zip([("DISPLAY1", 0), ("DISPLAY2", 1920)])
        {
            output.placement = Some(Placement {
                monitor: monitor.into(),
                x,
                y: 0,
            });
        }
    });
    h.state_mut().canvas.view = CanvasView::Stage;
    settle(&mut h);
    let picture = |h: &Ui| {
        let rects = &h.state().canvas.stage_rects;
        let (_, rect) = rects.iter().find(|(id, _)| id == "left").unwrap();
        Mapping { rect: *rect }
    };

    let from = tile_at(&mut h, "Campfire");
    let on_it = picture(&h).to_screen(surface_warp(&h, "wall-left").centre());
    drag(&mut h, from, on_it);
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");

    let before = show(&h);
    let from = tile_at(&mut h, "Northern lights");
    let beside_it = picture(&h).to_screen(Vec2::new(0.7, 0.65));
    drag(&mut h, from, beside_it);
    let made = new_surface(&before, &show(&h));
    assert_eq!(made.output, "left");
    assert_eq!(made.source, "look-northern-lights");
}

#[test]
fn a_tile_that_cannot_go_where_it_was_let_go_says_what_to_do() {
    let mut h = on_library();
    with_room_to_spare(&mut h);
    let before = show(&h);
    // Beside the picture, on the canvas.
    let from = tile_at(&mut h, "Campfire");
    let area = h.state().canvas.area.unwrap();
    drag(&mut h, from, area.left_center() + egui::vec2(10.0, 0.0));
    let said = h.state().editor.status.clone();
    assert!(
        said.contains("Let go on a surface, or on a projector"),
        "{said}"
    );
    // A light that goes behind a thing, where there is no thing.
    let from = tile_at(&mut h, "Hidden Strip Lights");
    let rect = h.state().canvas.last_rect.unwrap();
    let empty = Mapping { rect }.to_screen(Vec2::new(0.7, 0.65));
    drag(&mut h, from, empty);
    let said = h.state().editor.status.clone();
    assert!(said.contains("goes behind something you mapped"), "{said}");
    assert_eq!(show(&h), before);
}

#[test]
fn ctrl_k_puts_on_a_look_a_light_and_a_file_by_name_and_leaves_on_what_is_on() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.sources.push(Source {
        id: "poster".into(),
        kind: SourceKind::Image {
            path: "poster.png".into(),
        },
    });
    let mut h = harness(Editor::new(project, None));
    let before = show(&h);
    let undo = steps(&h);
    find(&mut h, "campfire");
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");
    assert_eq!(steps(&h), undo + 1, "one undo");
    // Looking for it again does not take it off.
    find(&mut h, "campfire");
    assert_eq!(source_of(&h, "wall-left"), "look-campfire");
    assert_eq!(h.state().editor.status, "Campfire is on already.");
    assert!(h.state_mut().editor.undo());
    assert_eq!(show(&h), before);

    find(&mut h, "warm amber");
    assert_eq!(source_of(&h, "wall-left"), "Warmamber");
    find(&mut h, "poster");
    assert_eq!(source_of(&h, "wall-left"), "poster");
    find(&mut h, "word clock");
    let clock = source_of(&h, "wall-left");
    assert!(matches!(
        show(&h).source(&clock).unwrap().kind,
        SourceKind::Clock { .. }
    ));
}

#[test]
fn everything_ctrl_k_offers_from_the_library_has_a_tile_of_that_name_there() {
    let h = on_library();
    let listed = everything(&h.state().editor, false, "");
    assert!(listed.len() > LOOKS.len());
    for found in listed {
        assert!(
            h.query_all_by_label(&found.name).next().is_some(),
            "no tile called `{}`",
            found.name
        );
    }
}
