//! Content that cannot be shown, on the computer's own screen: the Library says which and why
//! and points it at the file again, the inspector and the status bars say it too, and a live
//! show tells its operator.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::canvas::{CanvasView, MIN_ZOOM};
use lumap_core::project::{Placement, Project, Source, SourceKind};

/// Puts a photo that is not there on `surface`.
fn lose_a_photo(project: &mut Project, surface: &str) {
    project.sources.push(Source {
        id: "poster".into(),
        kind: SourceKind::Image {
            path: "no-such-folder/poster.png".into(),
        },
    });
    project.surface_mut(surface).unwrap().source = "poster".into();
}

/// The demo with a photo that is not there on its logo.
fn with_a_lost_photo() -> Editor {
    let mut project = demo_project();
    lose_a_photo(&mut project, "logo");
    Editor::new(project, None)
}

#[test]
fn the_library_names_a_lost_file_and_its_button_brings_the_picture_back() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let found = dir.path().join("found.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255]))
        .save(&found)
        .unwrap();
    let mut h = harness(with_a_lost_photo());
    design_library(&mut h);
    assert!(h.query_by_label("poster: file missing").is_some());
    assert!(h.query_by_label("No picture: poster").is_some());
    assert!(
        h.state().editor.sources.frame("poster").is_none(),
        "the checker is only ever the editor's: the wall has nothing to draw"
    );

    let chosen = found.clone();
    fake(&mut h, move |d| d.media = vec![chosen]);
    click(&mut h, "Relink file of poster");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    // The words go first and the picture is read on its own thread: wait for both.
    while h.query_by_label("No picture: poster").is_some()
        || h.state().editor.sources.frame("poster").is_none()
    {
        assert!(std::time::Instant::now() < deadline, "it never came back");
        settle(&mut h);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(&mut h);
    let picture = h.state().editor.sources.frame("poster").cloned().unwrap();
    assert_eq!(picture.pixel(0, 0), [9, 9, 9, 255]);
    assert!(h.query_by_label("poster: file missing").is_none());
}

#[test]
fn the_inspector_says_why_a_picture_does_not_show() {
    let _settings = settings_guard();
    let mut h = harness(with_a_lost_photo());
    h.state_mut().editor.selection = Selection::Source("poster".into());
    design_library(&mut h);
    assert!(h
        .query_by_label_contains("the file poster.png is missing. The wall shows nothing")
        .is_some());
}

#[test]
fn a_live_show_says_it_in_its_status_line() {
    let _settings = settings_guard();
    let mut h = harness(with_a_lost_photo());
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label("No picture: poster").is_some());
}

/// What the mark on the demo's logo is called.
const LOGO_MARK: &str = "logo: no picture, the file poster.png is missing";

/// The surface that is selected, if one is.
fn chosen(h: &Harness<'static, LumapApp>) -> Option<String> {
    match &h.state().editor.selection {
        Selection::Surface { id, .. } => Some(id.clone()),
        _ => None,
    }
}

#[test]
fn the_canvas_mark_has_a_name_and_keeps_its_size_when_zoomed_out() {
    let _settings = settings_guard();
    let mut h = harness(with_a_lost_photo());
    design_surfaces(&mut h);
    h.state_mut().canvas.output = Some("right".into());
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    let near = h.get_by_label(LOGO_MARK).rect();
    h.state_mut().canvas.zoom = MIN_ZOOM;
    settle(&mut h);
    let far = h.get_by_label(LOGO_MARK).rect();
    assert!(
        far.width() >= 20.0 && far.height() >= 20.0,
        "{far:?}, was {near:?}"
    );
}

#[test]
fn the_stage_marks_a_lost_photo_in_the_dock_and_on_a_display() {
    let _settings = settings_guard();
    let mut h = harness(with_a_lost_photo());
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());
    // No projector is on a display yet: the mark is on the card in the dock.
    let card = h.get_by_label("Unplaced projector right").rect();
    let mark = h.get_by_label(LOGO_MARK).rect();
    assert!(card.contains(mark.center()), "{mark:?} in {card:?}");
    click_at(&mut h, mark.center());
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("right".into()),
        "a click on the card picks up its projector"
    );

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
    settle(&mut h);
    let picture = |h: &Harness<'static, LumapApp>| {
        let rects = &h.state().canvas.stage_rects;
        rects.iter().find(|(id, _)| id == "right").unwrap().1
    };
    let mark = h.get_by_label(LOGO_MARK).rect().center();
    assert!(picture(&h).contains(mark), "{mark:?}");
    click_at(&mut h, mark);
    assert_eq!(chosen(&h).as_deref(), Some("logo"));

    // Beside the mark the stage works as before, and the mark does not hold a drag back.
    let beside = Mapping { rect: picture(&h) }.to_screen(Vec2::new(0.2, 0.5));
    click_at(&mut h, beside);
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("right".into())
    );
    let mark = h.get_by_label(LOGO_MARK).rect().center();
    drag(&mut h, mark, mark + egui::vec2(0.0, 40.0));
    let placed = |h: &Harness<'static, LumapApp>| {
        let output = h.state().editor.project.output("right").unwrap();
        output.placement.as_ref().unwrap().y
    };
    assert!(placed(&h) > 0, "it was dragged down");

    // With its content back in order the mark goes.
    h.state_mut().editor.edit(|p| {
        p.surface_mut("logo").unwrap().source = "bars".into();
    });
    settle(&mut h);
    assert!(h.query_by_label(LOGO_MARK).is_none());
}

#[test]
fn the_whole_room_marks_a_lost_photo_and_a_click_on_the_mark_selects_its_surface() {
    let _settings = settings_guard();
    let (mut editor, _) = super::wall_sim_tests::scanned_unplugged_editor();
    editor.edit(|p| lose_a_photo(p, "wall-left"));
    // A click on the room goes through a locked surface, so only the mark can select this one.
    editor.set_locked("wall-left", true);
    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    assert_eq!(h.state().canvas.view, CanvasView::WholeRoom);
    let name = "wall-left: no picture, the file poster.png is missing";
    let mark = h.get_by_label(name).rect();
    let room = h.state().canvas.last_rect.unwrap();
    assert!(room.contains_rect(mark), "{mark:?} in {room:?}");

    let beside = mark.right_center() + egui::vec2(12.0, 0.0);
    click_at(&mut h, beside);
    assert_eq!(chosen(&h), None, "the surface itself is locked");
    click_at(&mut h, mark.center());
    assert_eq!(chosen(&h).as_deref(), Some("wall-left"));
}
