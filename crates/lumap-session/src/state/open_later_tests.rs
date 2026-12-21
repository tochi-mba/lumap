//! Opening a show returns before its films are probed; they arrive, or fail, later.
//!
//! The stand-in `ffprobe` is a shell script that waits for a file the test writes, so the
//! probe is still running when the open returns, whatever the machine's speed.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(unix)]

use super::Opening;
use crate::state::Editor;
use lumap_core::project::{Playback, Project, Source, SourceKind};
use lumap_sources::video::Tools;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// A stand-in `ffprobe` that runs `probe` (shell) and an `ffmpeg` that writes 4x2 pictures.
fn tools(dir: &Path, probe: &str) -> Tools {
    let ffprobe = dir.join("ffprobe");
    std::fs::write(&ffprobe, format!("#!/bin/sh\n{probe}\n")).unwrap();
    let ffmpeg = dir.join("ffmpeg");
    std::fs::write(
        &ffmpeg,
        "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then echo fake; exit 0; fi\ni=0\nwhile [ $i -lt 50 ]; do\n  printf \"\\\\$(printf '%03o' $i)\\\\000\\\\000\\\\377\" > /tmp/px.$$\n  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done\n  i=$((i+1))\ndone\nrm -f /tmp/px.$$\n",
    )
    .unwrap();
    for p in [&ffprobe, &ffmpeg] {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    Tools { ffmpeg, ffprobe }
}

/// A saved show with one film, `film.mp4`, beside it.
fn show_with_a_film(dir: &Path) -> std::path::PathBuf {
    std::fs::write(dir.join("film.mp4"), b"not really a film").unwrap();
    let mut p = Project::default();
    p.sources.push(Source {
        id: "film".into(),
        kind: SourceKind::Video {
            path: "film.mp4".into(),
            playback: Playback::default(),
        },
    });
    let path = dir.join("show.lumap.toml");
    p.save(&path).unwrap();
    path
}

fn open(dir: &Path, tools: Tools) -> Editor {
    Editor::open_in_as(
        &show_with_a_film(dir),
        lumap_sources::live_input::camera::backend(),
        Some(dir.join("this-computer")),
        Opening::Later(Some(tools), None),
    )
    .unwrap()
}

/// Polls `e` like the frame loop does until `done` or ten seconds pass.
fn poll_until(e: &mut Editor, done: impl Fn(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(e) && Instant::now() < deadline {
        e.poll_sources(true);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_show_opens_before_its_film_is_probed_and_the_film_arrives_later() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let probe = format!(
        "while [ ! -f '{}' ]; do sleep 0.02; done\necho '4,2,10/1'\necho '0.3'",
        release.display()
    );
    let mut e = open(dir.path(), tools(dir.path(), &probe));
    // The probe cannot have ended: it waits for a file nobody has written yet.
    assert!(!release.exists());
    assert_eq!(e.project.sources.len(), 1, "the show is there at once");
    assert!(e.sources.contains("film"));
    assert!(
        e.sources.is_buffering("film"),
        "the film is still on its way"
    );
    assert!(e.sources.frame("film").is_none(), "its surface waits empty");
    assert_eq!(e.arriving.ids(), ["film".to_string()]);
    assert_eq!(e.status, "ready");
    e.poll_sources(true);
    assert!(
        e.sources.frame("film").is_none(),
        "polling never waits for it"
    );

    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut e, |e| e.sources.frame("film").is_some());
    let picture = e.sources.frame("film").expect("the film arrives");
    assert_eq!((picture.width, picture.height), (4, 2));
    e.poll_sources(true);
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
    assert_eq!(e.status, "ready");
}

#[test]
fn a_film_that_fails_its_probe_after_opening_is_said_when_it_fails() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let probe = format!(
        "while [ ! -f '{}' ]; do sleep 0.02; done\necho 'not a film' >&2\nexit 1",
        release.display()
    );
    let mut e = open(dir.path(), tools(dir.path(), &probe));
    assert_eq!(e.status, "ready", "nothing has failed yet");
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut e, |e| e.arriving.ids().is_empty());
    assert!(e.arriving.ids().is_empty());
    assert_eq!(e.status, "1 piece of content failed to open.");
}

#[test]
fn a_late_failure_is_said_after_what_the_status_line_already_says() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let probe = format!(
        "while [ ! -f '{}' ]; do sleep 0.02; done\necho 'not a film' >&2\nexit 1",
        release.display()
    );
    let mut e = open(dir.path(), tools(dir.path(), &probe));
    e.status = "Playlist: playing Show B".into();
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut e, |e| e.arriving.ids().is_empty());
    assert_eq!(
        e.status,
        "Playlist: playing Show B. 1 piece of content failed to open."
    );
}

#[test]
fn a_show_opened_ahead_is_ready_once_its_film_has_its_first_picture() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let probe = format!(
        "while [ ! -f '{}' ]; do sleep 0.02; done\necho '4,2,10/1'\necho '0.3'",
        release.display()
    );
    let mut e = open(dir.path(), tools(dir.path(), &probe));
    e.poll_arriving();
    assert_eq!(e.arriving.ids(), ["film".to_string()], "still on its way");
    std::fs::write(&release, b"go").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !e.arriving.ids().is_empty() && Instant::now() < deadline {
        e.poll_arriving();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(e.arriving.ids().is_empty(), "{:?}", e.arriving.ids());
    assert!(
        e.sources.frame("film").is_some(),
        "its first picture is there"
    );
    assert_eq!(e.status, "ready");
}

#[test]
fn a_show_made_in_code_still_opens_everything_before_it_exists() {
    let dir = tempfile::tempdir().unwrap();
    let path = show_with_a_film(dir.path());
    let (project, _) = Project::load_repaired(&path).unwrap();
    let e = Editor::new(project, Some(path));
    assert!(e.arriving.ids().is_empty(), "nothing is left to arrive");
}
