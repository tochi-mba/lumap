//! Perform, the music: songs dropped on the window, the song that sounds, the transport of the
//! music (pause, scrub), the Beat & Energy strip and what a made show leaves in the lists.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::LumapApp;
use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A file as the window system hands it over when it is dropped.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("not read in tests".into())
    }
}

/// The demo with a fake player and a fake ear (every song a minute long, 120 BPM).
fn with_fakes() -> (Harness<'static, LumapApp>, FakeOut) {
    let out = FakeOut::new(0.0);
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.jukebox = Jukebox::new(Arc::new(out.clone()));
    h.state_mut().editor.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    (h, out)
}

/// Runs frames until the show maker's background work has landed.
fn wait_for_maker(h: &mut Harness<'static, LumapApp>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    settle(h);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    assert!(
        !h.state().editor.maker.busy(),
        "the show maker never finished"
    );
    settle(h);
}

fn drop_files(h: &mut Harness<'static, LumapApp>, names: &[&str]) {
    for name in names {
        h.input_mut()
            .dropped_files
            .push(Arc::new(Dropped(PathBuf::from(name))));
    }
    h.step();
    wait_for_maker(h);
}

#[test]
fn dropped_audio_files_go_straight_to_the_music() {
    let (mut h, _out) = with_fakes();
    let sources = h.state().editor.project.sources.len();
    workspace(&mut h, "Design");
    drop_files(
        &mut h,
        &[
            "intro.mp3",
            "Main Set.WAV",
            "b-side.flac",
            "encore.m4a",
            "out.ogg",
        ],
    );
    let e = &h.state().editor;
    let labels: Vec<String> = e
        .project
        .soundtrack
        .tracks
        .iter()
        .map(lumap_core::soundtrack::Track::label)
        .collect();
    assert_eq!(labels, ["intro", "Main Set", "b-side", "encore", "out"]);
    assert_eq!(e.project.sources.len(), sources, "no song became content");
    assert!(!e.status.contains("unsupported"), "{}", e.status);
    // The Music card is where they landed, so lumap goes there.
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Perform
    );
    assert!(h.query_by_label("Music").is_some());
    assert!(h.query_by_label("intro").is_some());
}

#[test]
fn moving_a_surface_after_making_a_show_marks_it_out_of_date() {
    let (mut h, _out) = with_fakes();
    drop_files(&mut h, &["intro.flac"]);
    h.query_by_label("Make the show").unwrap().scroll_to_me();
    h.run_steps(6);
    click(&mut h, "Make the show");
    wait_for_maker(&mut h);
    assert!(h.state().editor.has_made_show());
    assert!(!h.state().editor.made_show_stale());

    let surface_id = {
        let e = &mut h.state_mut().editor;
        let surface = e
            .project
            .surfaces
            .iter_mut()
            .find(|s| !lumap_core::autoshow::is_made(&s.id))
            .unwrap();
        let id = surface.id.clone();
        surface.warp = surface.warp.map_points(|p| Vec2::new(p.x + 0.1, p.y));
        id
    };
    settle(&mut h);

    let msg =
        format!("The show was made before you moved {surface_id}. Make it again to follow it.");
    assert!(h.state().editor.made_show_stale());
    assert_eq!(
        h.state().editor.moved_surface_since_made().as_deref(),
        Some(surface_id.as_str())
    );
    assert!(h.query_all_by_label("Out of date").next().is_some());
    assert!(h.query_by_label(&msg).is_some());
    assert!(h.query_by_label("Make it again").is_some());

    h.query_by_label("Make it again").unwrap().scroll_to_me();
    h.run_steps(6);
    click(&mut h, "Make it again");
    wait_for_maker(&mut h);
    assert!(!h.state().editor.made_show_stale());
    assert!(h.state().editor.moved_surface_since_made().is_none());
    assert!(h.query_by_label(&msg).is_none());
}
