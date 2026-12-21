//! Opening a show returns before its GIFs are decoded; they arrive, or fail, later.
//!
//! The decode waits on its thread for a file the test writes (a [`Hold`]), so it is still
//! waiting when the open returns, whatever the machine's speed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::Opening;
use crate::state::Editor;
use lumap_core::project::{Playback, Project, Source, SourceKind};
use lumap_sources::Hold;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A saved show with one GIF source, `anim.gif`, written by `write`.
fn show_with_a_gif(dir: &Path, write: impl FnOnce(&Path)) -> PathBuf {
    write(&dir.join("anim.gif"));
    let mut p = Project::default();
    p.sources.push(Source {
        id: "gif".into(),
        kind: SourceKind::Sequence {
            path: "anim.gif".into(),
            fps: 25.0,
            playback: Playback::default(),
        },
    });
    let path = dir.join("show.lumap.toml");
    p.save(&path).unwrap();
    path
}

/// A two-frame 4x2 GIF.
fn good_gif(path: &Path) {
    let file = std::fs::File::create(path).unwrap();
    let mut enc = image::codecs::gif::GifEncoder::new(file);
    for v in [40u8, 220u8] {
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([v, v, v, 255]));
        let f = image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(100, 1));
        enc.encode_frame(f).unwrap();
    }
}

fn broken_gif(path: &Path) {
    std::fs::write(path, b"GIF89a junk").unwrap();
}

/// Opens the show the way the app does, each picture held until `release` is written.
fn open(dir: &Path, write: impl FnOnce(&Path), release: &Path) -> Editor {
    let release = release.to_path_buf();
    let hold = Hold::new(move |_| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !release.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    Editor::open_in_as(
        &show_with_a_gif(dir, write),
        lumap_sources::live_input::camera::backend(),
        Some(dir.join("this-computer")),
        Opening::Later(None, Some(hold)),
    )
    .unwrap()
}

/// Polls `e` like the frame loop does until `done` or twenty seconds pass.
fn poll_until(e: &mut Editor, done: impl Fn(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(e) && Instant::now() < deadline {
        e.poll_sources(true);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_show_opens_before_its_gif_is_decoded_and_the_gif_arrives_later() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let mut e = open(dir.path(), good_gif, &release);
    // The decode cannot have run: it waits for a file nobody has written yet.
    assert!(!release.exists());
    assert!(e.sources.contains("gif"), "the show is there at once");
    assert!(e.sources.is_buffering("gif"), "the GIF is on its way");
    assert!(e.sources.frame("gif").is_none(), "its surface waits empty");
    assert_eq!(e.arriving.ids(), ["gif".to_string()]);
    assert_eq!(e.status, "ready");
    e.poll_sources(true);
    assert!(
        e.sources.frame("gif").is_none(),
        "polling never waits for it"
    );

    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut e, |e| e.sources.frame("gif").is_some());
    let picture = e.sources.frame("gif").expect("the GIF arrives");
    assert_eq!((picture.width, picture.height), (4, 2));
    e.poll_sources(true);
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
    assert_eq!(e.status, "ready");
}

#[test]
fn a_broken_gif_is_said_when_it_fails_and_leaves_what_is_arriving() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let mut e = open(dir.path(), broken_gif, &release);
    assert_eq!(e.status, "ready", "nothing has failed yet");
    assert_eq!(e.arriving.ids(), ["gif".to_string()]);
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut e, |e| e.arriving.ids().is_empty());
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
    assert_eq!(e.status, "1 piece of content failed to open.");
}

#[test]
fn a_show_opened_ahead_is_ready_once_its_gif_has_its_first_picture() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let mut e = open(dir.path(), good_gif, &release);
    e.poll_arriving();
    assert_eq!(e.arriving.ids(), ["gif".to_string()], "still on its way");
    std::fs::write(&release, b"go").unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !e.arriving.ids().is_empty() && Instant::now() < deadline {
        e.poll_arriving();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
    assert!(
        e.sources.frame("gif").is_some(),
        "its first picture is there"
    );
}

#[test]
fn a_gif_that_is_not_there_is_said_at_once_and_never_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let mut e = open(dir.path(), |_| {}, &release);
    assert!(
        e.status.starts_with("1 piece of content failed to open"),
        "{}",
        e.status
    );
    // Never released: the missing picture is there without any decode.
    let deadline = Instant::now() + Duration::from_secs(20);
    while !e.arriving.ids().is_empty() && Instant::now() < deadline {
        e.poll_arriving();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
}
