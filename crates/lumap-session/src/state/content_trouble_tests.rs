//! A show whose file cannot be shown, opened and polled the way the app does it.

use crate::state::open_later::Opening;
use crate::state::{Editor, Fix};
use lumap_core::project::{demo_project, Source, SourceKind};
use lumap_sources::live_input::camera;
use std::path::Path;
use std::time::{Duration, Instant};

/// The demo with a photo, `file`, on its first surface, saved in `dir` and opened as the app
/// opens a show.
fn show_with(dir: &Path, file: &str) -> Editor {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "pic".into(),
        kind: SourceKind::Image { path: file.into() },
    });
    p.surfaces[0].source = "pic".into();
    let path = dir.join("show.lumap.toml");
    p.save(&path).unwrap();
    Editor::open_in_as(
        &path,
        camera::backend(),
        Some(dir.join("this-computer")),
        Opening::Later(None, None),
    )
    .unwrap()
}

fn photo(path: &Path, v: u8) {
    image::RgbaImage::from_pixel(4, 2, image::Rgba([v, v, v, 255]))
        .save(path)
        .unwrap();
}

/// Polls like the frame loop, with the show's clock running fast, until `done`.
fn poll_until(e: &mut Editor, done: impl Fn(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(e) {
        assert!(
            Instant::now() < deadline,
            "never: {:?}",
            e.content_trouble()
        );
        let t = e.sources.time() + 0.5;
        e.sources.set_time(t);
        e.poll_sources(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn point_at(e: &mut Editor, file: &str) {
    let source = e.project.sources.iter_mut().find(|s| s.id == "pic");
    source.unwrap().kind = SourceKind::Image { path: file.into() };
    e.reload_sources();
}

#[test]
fn a_live_show_tells_its_operator_once_and_the_wall_keeps_its_picture() {
    let dir = tempfile::tempdir().unwrap();
    photo(&dir.path().join("good.png"), 80);
    let mut e = show_with(dir.path(), "good.png");
    poll_until(&mut e, |e| e.sources.frame("pic").is_some());
    assert!(e.content_trouble().is_empty());
    e.enter_show_mode();
    point_at(&mut e, "gone.png");
    poll_until(&mut e, |e| e.problem.is_some());
    let said = e.problem.take().unwrap();
    assert_eq!(
        said,
        "No picture for pic: the file gone.png is missing. The wall keeps its last picture. \
         lumap tries again by itself."
    );
    assert_eq!(e.sources.frame("pic").unwrap().pixel(0, 0)[0], 80);
    for _ in 0..20 {
        e.poll_sources(false);
    }
    assert!(e.problem.is_none(), "said once, not every frame");

    // The drive is back: the picture too, and the operator hears of it.
    photo(&dir.path().join("whole.png"), 160);
    std::fs::rename(dir.path().join("whole.png"), dir.path().join("gone.png")).unwrap();
    poll_until(&mut e, |e| e.status == "pic can be shown again.");
    assert_eq!(e.sources.frame("pic").unwrap().pixel(0, 0)[0], 160);
    assert!(e.problem.is_none());
}

#[test]
fn a_file_that_is_there_and_will_not_open_fails_the_check_before_going_live() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("junk.png"), b"not a picture").unwrap();
    let mut e = show_with(dir.path(), "junk.png");
    poll_until(&mut e, |e| !e.content_trouble().is_empty());
    let trouble = e.trouble_with("pic").unwrap();
    assert!(!trouble.keeps_last && trouble.tries_again);
    assert!(trouble
        .said()
        .contains("The wall shows nothing in its place."));
    assert!(
        !trouble.why.contains(&*dir.path().to_string_lossy()),
        "no folders: {}",
        trouble.why
    );
    assert!(e.sources.frame("pic").is_none());
    assert!(e.problem.is_none(), "editing, the panels say it");
    let check = e.preflight_files().unwrap();
    assert!(!check.ok);
    assert!(
        check.text.starts_with("Cannot be shown: junk.png (pic): "),
        "{}",
        check.text
    );
    assert_eq!(check.fix, Some(Fix::Content));
}

#[test]
fn content_no_surface_shows_is_not_said_in_a_show() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = show_with(dir.path(), "gone.png");
    e.project.surfaces[0].source = e.project.surfaces[1].source.clone();
    e.said_trouble = super::SaidTrouble::default();
    e.enter_show_mode();
    e.problem = None;
    for _ in 0..5 {
        e.poll_sources(true);
    }
    assert_eq!(e.content_trouble().len(), 1);
    assert!(e.problem.is_none());
}
