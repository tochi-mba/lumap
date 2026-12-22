//! Songs are listened to as soon as they are there, and only while nothing is live.

use super::super::super::Editor;
use crate::jukebox::Jukebox;
use crate::showmaker::ShowMaker;
use lumap_core::project::demo_project;
use lumap_core::soundtrack::Track;
use lumap_sources::audio::listen::HeardDetail;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::{Ear, FakeEar, SongInfo};
use lumap_sources::SourceError;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The fake ear, held up while the test holds `gate`, counting the songs it listens to.
#[derive(Default)]
struct Gated {
    gate: Mutex<()>,
    times: AtomicUsize,
}

impl Ear for Gated {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        FakeEar::default().probe(path)
    }

    fn hear_detail(&self, path: &Path) -> Result<HeardDetail, SourceError> {
        let _held = self.gate.lock().unwrap();
        self.times.fetch_add(1, Ordering::SeqCst);
        FakeEar::default().hear_detail(path)
    }
}

fn editor() -> (Editor, Arc<Gated>) {
    let ear = Arc::new(Gated::default());
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    e.maker = ShowMaker::new(Arc::clone(&ear) as Arc<dyn Ear>);
    (e, ear)
}

fn wait(e: &mut Editor, until: impl Fn(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    e.poll_maker();
    while !until(e) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.poll_maker();
    }
    assert!(until(e), "it never came to that");
}

fn track(path: &str) -> Track {
    Track {
        path: path.into(),
        title: String::new(),
        seconds: 60.0,
    }
}

fn heard(e: &Editor) -> usize {
    e.project.beatmap.songs.len()
}

#[test]
fn songs_are_heard_one_after_another_without_being_asked_and_stay_usable() {
    let (mut e, ear) = editor();
    let held = ear.gate.lock().unwrap();
    let names = ["one.flac", "two.flac", "three.flac"].map(PathBuf::from);
    e.add_songs(&names);
    wait(&mut e, |e| e.project.soundtrack.tracks.len() == 3);
    let now = e.listening().unwrap();
    assert_eq!((now.song.as_deref(), now.nth, now.of), (Some("one"), 1, 3));
    assert_eq!(now.waits, None);
    assert!(!e.maker.making(), "a show can be made meanwhile");
    // The songs play and move while it listens.
    assert!(e.move_song(2, -1));
    assert!(e.play_music_from(3.0, 1.0));
    let steps = e.history.undo_len();
    drop(held);
    wait(&mut e, |e| e.listening().is_none());
    assert_eq!(heard(&e), 3);
    assert_eq!(ear.times.load(Ordering::SeqCst), 3);
    assert_eq!(e.history.undo_len(), steps, "nothing to undo");
    // Taken off and brought back, no song is listened to again.
    assert!(e.remove_song(0));
    assert_eq!(heard(&e), 2);
    assert!(e.undo());
    e.poll_maker();
    assert_eq!(heard(&e), 3);
    assert_eq!(ear.times.load(Ordering::SeqCst), 3);
}

#[test]
fn an_older_show_is_listened_to_when_it_is_open_and_is_not_called_changed() {
    let (mut e, _ear) = editor();
    e.project.soundtrack.tracks = vec![track("one.flac"), track("one.flac")];
    e.dirty = false;
    wait(&mut e, |e| e.listening().is_none());
    assert_eq!(heard(&e), 1);
    assert!(!e.dirty);
}

#[test]
fn a_song_that_cannot_be_heard_is_named_and_the_others_go_on() {
    let (mut e, ear) = editor();
    e.project.soundtrack.tracks = vec![track("notes.txt"), track("two.flac")];
    wait(&mut e, |e| e.listening().is_none());
    assert_eq!(heard(&e), 1);
    let unheard = e.unheard_songs();
    assert_eq!(unheard.len(), 1);
    assert_eq!((unheard[0].track, unheard[0].song.as_str()), (0, "notes"));
    assert!(unheard[0].why.contains("could not decode"));
    // It is not tried on every frame.
    e.poll_maker();
    assert!(!e.maker.busy());
    e.try_unheard_again();
    assert!(e.maker.busy() && e.unheard_songs().is_empty());
    wait(&mut e, |e| !e.maker.busy());
    assert_eq!(ear.times.load(Ordering::SeqCst), 3);
}

#[test]
fn nothing_is_listened_to_or_kept_while_a_show_is_live() {
    let (mut e, ear) = editor();
    let held = ear.gate.lock().unwrap();
    e.project.soundtrack.tracks = vec![track("one.flac"), track("two.flac")];
    e.poll_maker();
    assert!(e.maker.busy());
    // Live before the first song is heard: what is heard of it waits, and the rest does too.
    e.show_mode = true;
    drop(held);
    wait(&mut e, |e| !e.maker.busy());
    assert_eq!(heard(&e), 0);
    let waits = e.listening().unwrap().waits.unwrap();
    assert!(waits.contains("until you unlock"), "{waits}");
    assert!(!e.show_busy(), "waiting costs no frames");
    e.show_mode = false;
    wait(&mut e, |e| e.listening().is_none());
    assert_eq!(heard(&e), 2);
    assert_eq!(ear.times.load(Ordering::SeqCst), 2, "none twice");
}
