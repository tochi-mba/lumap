//! Content that cannot be shown, on the computer's own screen: the Library says which and why
//! and points it at the file again, the inspector and the status bars say it too, and a live
//! show tells its operator.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{Source, SourceKind};

/// The demo with a photo that is not there on its logo.
fn with_a_lost_photo() -> Editor {
    let mut project = demo_project();
    project.sources.push(Source {
        id: "poster".into(),
        kind: SourceKind::Image {
            path: "no-such-folder/poster.png".into(),
        },
    });
    project.surface_mut("logo").unwrap().source = "poster".into();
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
