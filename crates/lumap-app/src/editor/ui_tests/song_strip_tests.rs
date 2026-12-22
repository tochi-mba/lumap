//! Perform: a song is listened to as soon as it is there, and its strip is a picture that can be
//! read, played and put right, with a pointer and without.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::LumapApp;
use super::*;
use crate::editor::panels::steps::beat_strip::listening::TRY_AGAIN;
use crate::editor::panels::steps::beat_strip::parts::{BACK, HEIGHT, LATER};
use crate::editor::panels::steps::beat_strip::tempo::{NOT_SURE, ONE};
use crate::editor::panels::steps::beat_strip::STRIP_LABEL;
use crate::editor::Editor;
use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_core::song_parts::{PartKind, SongPart};
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::listen::HeardDetail;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::{Ear, FakeEar, SongInfo};
use lumap_sources::SourceError;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

/// A minute at 120 BPM in four parts, of which it is not sure where the bars begin. A file
/// called "broken" is a song that cannot be decoded.
struct PartsEar;

impl Ear for PartsEar {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        FakeEar::default().probe(path)
    }

    fn hear_detail(&self, path: &Path) -> Result<HeardDetail, SourceError> {
        if path.to_string_lossy().contains("broken") {
            return FakeEar::default().hear_detail(Path::new("broken.txt"));
        }
        let part = |from: f64, to: f64, group: u16, kind: PartKind| SongPart {
            from,
            to,
            group,
            kind,
            sure: 1.0,
        };
        Ok(HeardDetail {
            sure: 0.3,
            parts: vec![
                part(0.0, 16.0, 0, PartKind::Start),
                part(16.0, 32.0, 1, PartKind::Big),
                part(32.0, 40.0, 2, PartKind::Break),
                part(40.0, 60.0, 1, PartKind::Big),
            ],
            ..FakeEar::default().hear_detail(path)?
        })
    }
}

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

/// Perform, with these songs dropped on the window and nothing else done.
fn with_dropped(names: &[&str]) -> Ui {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    h.state_mut().editor.maker = ShowMaker::new(Arc::new(PartsEar));
    cue_list(&mut h);
    for name in names {
        let file = Arc::new(Dropped(PathBuf::from(name)));
        h.input_mut().dropped_files.push(file);
    }
    settle(&mut h);
    wait(&mut h);
    h
}

fn wait(h: &mut Ui) {
    let deadline = Instant::now() + Duration::from_secs(20);
    settle(h);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    assert!(!h.state().editor.maker.busy(), "it never finished");
    settle(h);
}

fn bars(h: &Ui) -> Vec<f64> {
    h.state().editor.song_beat(0).unwrap().bars.clone()
}

/// Music that stands still at `at` seconds, so the test's own pace does not matter.
fn paused_at(h: &mut Ui, at: f64) {
    let e = &mut h.state_mut().editor;
    let now = e.sources.time();
    assert!(e.play_music_from(at, now));
    assert!(e.jukebox.pause(now));
    settle(h);
}

#[test]
fn a_dropped_song_shows_its_strip_and_its_parts_without_another_click() {
    let h = with_dropped(&["sunrise.flac"]);
    assert!(h.query_by_label("1 of 1 heard").is_some());
    assert!(h.query_by_label("Beat and energy: 0:00 of 1:00").is_some());
    assert!(h.query_by_label("Parts of sunrise").is_some());
    for part in [
        "1 Start 0:00 to 0:16, part 1 of 4",
        "2 Big 0:16 to 0:32, part 2 of 4",
        "3 Break 0:32 to 0:40, part 3 of 4",
        "4 Big 0:40 to 1:00, part 4 of 4, sounds like part 2",
    ] {
        assert!(h.query_by_label(part).is_some(), "{part}");
    }
    assert!(h.query_by_label(NOT_SURE).is_some());
}

#[test]
fn this_is_one_moves_every_bar_by_whole_beats_and_one_undo_takes_it_back() {
    let mut h = with_dropped(&["sunrise.flac"]);
    let heard = bars(&h);
    let why = h.get_by_label(ONE);
    assert!(why.accesskit_node().is_disabled(), "nothing plays");
    paused_at(&mut h, 10.5);
    click(&mut h, ONE);
    let moved = bars(&h);
    assert_eq!(moved[0], 0.5);
    let beats = &h.state().editor.song_beat(0).unwrap().beats;
    assert!(moved.iter().all(|b| beats.contains(b)), "on heard beats");
    assert!(moved.windows(2).all(|w| w[1] - w[0] == 2.0));
    assert!(h.query_by_label(NOT_SURE).is_none(), "put right by hand");
    assert!(h.state_mut().editor.undo());
    assert_eq!(bars(&h), heard, "a press is counted once");
}

#[test]
fn a_held_metre_button_stays_that_button_when_the_not_sure_line_goes() {
    let mut h = with_dropped(&["sunrise.flac"]);
    let three = "3/4 metre";
    h.get_by_label(three).scroll_to_me();
    h.run_steps(20);
    let at = h.get_by_label(three).rect().center();
    h.hover_at(at);
    settle(&mut h);
    h.drag_at(at);
    h.run_steps(1);
    // What tapped beats that settle meanwhile do: the song is put right by hand.
    let mut beat = h.state().editor.song_beat(0).unwrap().clone();
    beat.sure = None;
    h.state_mut().editor.project.beatmap.set(beat);
    h.run_steps(1);
    assert!(h.query_by_label(NOT_SURE).is_none(), "the line is gone");
    h.drop_at(at);
    settle(&mut h);
    let beat = h.state().editor.song_beat(0).unwrap();
    assert_eq!((beat.bpm, beat.beats_per_bar()), (120.0, 3), "not x0.5");
}

#[test]
fn arrows_move_between_parts_and_enter_plays() {
    let mut h = with_dropped(&["sunrise.flac"]);
    h.get_by_label("1 Start 0:00 to 0:16, part 1 of 4").focus();
    settle(&mut h);
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let second = h.get_by_label("2 Big 0:16 to 0:32, part 2 of 4");
    assert!(second.accesskit_node().is_focused());
    assert!(!h.state().editor.jukebox.playing(), "looking is silent");
    h.key_press(Key::Enter);
    settle(&mut h);
    let e = &h.state().editor;
    assert!(e.jukebox.playing());
    let at = e.jukebox.position(e.sources.time()).unwrap();
    assert!((16.0..20.0).contains(&at), "plays from {at}");
}

#[test]
fn a_dragged_edge_lands_on_a_bar_and_can_be_moved_on_and_put_back() {
    let mut h = with_dropped(&["sunrise.flac"]);
    let strip = |h: &Ui| {
        h.query_all_by_label_contains(STRIP_LABEL)
            .next()
            .unwrap()
            .rect()
    };
    h.query_all_by_label_contains(STRIP_LABEL)
        .next()
        .unwrap()
        .scroll_to_me();
    h.run_steps(20);
    let rect = strip(&h);
    let x = |at: f32| {
        egui::pos2(
            rect.left() + rect.width() * at / 60.0,
            rect.top() + HEIGHT / 2.0,
        )
    };
    let begins = |h: &Ui| h.state().editor.song_beat(0).unwrap().parts[1].from;
    drag(&mut h, x(16.0), x(20.4));
    assert_eq!(begins(&h), 20.0);
    assert!(!h.state().editor.jukebox.playing(), "it moved, not played");
    let moved = "2 Big 0:20 to 0:32, part 2 of 4, moved by hand";
    assert!(h.query_by_label(moved).is_some());
    click(&mut h, LATER);
    assert_eq!(begins(&h), 22.0);
    click(&mut h, BACK);
    assert_eq!(begins(&h), 16.0);
    assert!(h.query_by_label(BACK).is_none());
}

#[test]
fn a_song_that_cannot_be_heard_says_why_and_a_live_show_changes_nothing() {
    let mut h = with_dropped(&["broken.flac", "sunrise.flac"]);
    assert!(h.query_by_label("1 of 2 heard").is_some());
    let said = "lumap could not listen to broken";
    assert!(h.query_by_label_contains(said).is_some());
    click(&mut h, TRY_AGAIN);
    wait(&mut h);
    assert!(h.query_by_label_contains(said).is_some(), "still broken");
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    // The live console has no song strip at all: there is nothing to press, and asking for it
    // another way starts nothing.
    assert!(h.query_by_label(TRY_AGAIN).is_none(), "not on the console");
    let before = h.state().editor.project.clone();
    h.state_mut().editor.try_unheard_again();
    settle(&mut h);
    assert!(!h.state().editor.maker.busy(), "nothing is listened to");
    // The retry forgot why, and only listening would have said it again.
    let unheard = h.state().editor.unheard_songs();
    assert!(unheard.is_empty(), "nothing was listened to");
    assert_eq!(h.state().editor.project, before);
    h.state_mut().editor.show_mode = false;
    wait(&mut h);
    assert!(h.query_by_label_contains(said).is_some());
    assert!(!h.get_by_label(TRY_AGAIN).accesskit_node().is_disabled());
}

#[test]
fn a_made_moments_pill_says_when_it_starts_and_the_part_of_the_song() {
    let mut h = with_dropped(&["sunrise.flac"]);
    click(&mut h, "Make the show");
    wait(&mut h);
    click(&mut h, "Storyboard");
    let pills: Vec<String> = h
        .query_all_by_label_contains("Timing for ")
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    let pill = |says: &str| pills.iter().find(|p| p.ends_with(&format!(": {says}")));
    for says in [
        "At 0:00 - Start",
        "At 0:16 - Big",
        "At 0:32 - Break",
        "At 0:40 - Big",
    ] {
        assert!(pill(says).is_some(), "{says} is not in {pills:?}");
    }
    // Pointed at, it gives the time to a tenth.
    let big = pill("At 0:16 - Big").unwrap();
    h.get_by_label(big).scroll_to_me();
    h.run_steps(20);
    h.get_by_label(big).hover();
    // Half a second of a still pointer brings a tooltip up; a step is a quarter of one.
    h.run_steps(6);
    assert!(
        h.query_all_by_label_contains("Starts at 0:16.0").count() >= 1,
        "the hover text has the exact time"
    );
}
