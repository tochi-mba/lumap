//! "This is one" and moved cuts through the editor: undo, listening again, and live.

use super::super::super::Editor;
use super::TapGo;
use crate::jukebox::Jukebox;
use crate::showmaker::ShowMaker;
use lumap_core::cues::start_times;
use lumap_core::project::demo_project;
use lumap_core::song_parts::{PartKind, SongPart};
use lumap_core::soundtrack::Track;
use lumap_sources::audio::listen::HeardDetail;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::{Ear, FakeEar, SongInfo};
use lumap_sources::SourceError;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The fake ear's song (120 BPM, a bar every two seconds) with a start, a big part and an end.
struct ThreeParts;

impl Ear for ThreeParts {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        FakeEar::default().probe(path)
    }

    fn hear_detail(&self, path: &Path) -> Result<HeardDetail, SourceError> {
        let part = |from: f64, to: f64, group: u16, kind: PartKind| SongPart {
            from,
            to,
            group,
            kind,
            sure: 1.0,
        };
        Ok(HeardDetail {
            parts: vec![
                part(0.0, 16.0, 0, PartKind::Start),
                part(16.0, 40.0, 1, PartKind::Big),
                part(40.0, 60.0, 0, PartKind::End),
            ],
            ..FakeEar::default().hear_detail(path)?
        })
    }
}

fn settle(e: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(20);
    e.poll_maker();
    while e.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.poll_maker();
    }
    assert!(!e.maker.busy(), "the listening never finished");
}

/// The demo with one song, listened to.
fn editor() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    e.maker = ShowMaker::new(Arc::new(ThreeParts));
    e.project.soundtrack.tracks = vec![Track {
        path: "one.flac".into(),
        title: String::new(),
        seconds: 60.0,
    }];
    settle(&mut e);
    assert!(e.song_beat(0).is_some());
    e
}

fn bar(e: &Editor) -> f64 {
    e.song_beat(0).unwrap().bars[0]
}

#[test]
fn a_press_moves_the_bars_by_whole_beats_and_one_undo_takes_a_whole_go_back() {
    let mut e = editor();
    let heard = e.song_beat(0).unwrap().clone();
    let steps = e.history.undo_len();
    let mut go = TapGo::default();
    // The first tap is on the wrong beat; tapping along puts it right.
    assert!(e.this_is_one(0, 10.76, &mut go));
    assert_eq!(bar(&e), 1.0);
    for into in [11.02, 11.55, 12.04, 12.53] {
        assert!(e.this_is_one(0, into, &mut go));
    }
    assert_eq!(go.presses(), 5);
    assert_eq!(bar(&e), 0.5, "the bar begins at 10.5");
    assert_eq!(e.song_beat(0).unwrap().beats, heard.beats);
    assert_eq!(e.history.undo_len(), steps + 1, "one step for them all");
    assert!(e.undo());
    assert_eq!(*e.song_beat(0).unwrap(), heard);
    assert!(e.redo());
    assert_eq!(bar(&e), 0.5);
    // Later, elsewhere in the song: another go, another step.
    assert!(e.this_is_one(0, 31.0, &mut go));
    assert_eq!((go.presses(), bar(&e)), (1, 1.0));
    assert_eq!(e.history.undo_len(), steps + 2);
    // Undone in the middle of a go, the next press starts afresh.
    assert!(e.undo());
    assert!(e.this_is_one(0, 31.5, &mut go));
    assert_eq!((go.presses(), bar(&e)), (1, 1.5));
    e.show_mode = true;
    assert!(!e.this_is_one(0, 32.0, &mut go), "locked live");
    assert!(!e.move_cut(0, 1, 20.0) && !e.put_cut_back(0, 1));
}

#[test]
fn a_moved_cut_survives_listening_again_and_the_show_is_made_to_it() {
    let mut e = editor();
    e.make_show(60.0);
    settle(&mut e);
    assert!(e.move_cut(0, 1, 23.6));
    assert!(e.status.starts_with("Big begins at 0:24"), "{}", e.status);
    assert!(e.made_show_stale());
    assert!(!e.move_cut(0, 1, 24.2), "it is there already");
    e.listen_and_make(60.0);
    settle(&mut e);
    assert_eq!(e.song_beat(0).unwrap().parts[1].from, 24.0);
    assert!(
        e.status
            .ends_with("1 part you moved stayed where you put it."),
        "{}",
        e.status
    );
    assert!(!e.made_show_stale());
    let changes = |e: &Editor| -> Vec<f64> {
        let cues = &e.project.cues;
        let times = start_times(cues);
        let scenes = cues.iter().zip(times).filter(|(c, _)| !c.is_hit());
        scenes.map(|(_, t)| t.round()).collect()
    };
    let at = changes(&e);
    assert!(at.contains(&24.0) && !at.contains(&16.0), "{at:?}");
    // Put back, it is where it was heard, in one step each way.
    assert!(e.put_cut_back(0, 1));
    assert_eq!(e.song_beat(0).unwrap().parts[1].from, 16.0);
    assert!(!e.put_cut_back(0, 1));
    assert!(e.undo());
    assert_eq!(e.song_beat(0).unwrap().parts[1].from, 24.0);
}
