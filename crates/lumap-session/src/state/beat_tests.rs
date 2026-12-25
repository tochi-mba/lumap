//! The kept beat through the editor: a show made once is made again without listening, the
//! tempo is put right by hand, the made show says when it is out of date, and your own
//! surfaces can be kept lit.

use super::super::jukebox::Jukebox;
use super::super::showmaker::ShowMaker;
use super::*;
use lumap_core::autoshow;
use lumap_core::cues::start_times;
use lumap_core::project::demo_project;
use lumap_core::song_parts::{PartKind, SongPart};
use lumap_core::soundtrack::Track;
use lumap_sources::audio::listen::HeardDetail;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::{Ear, FakeEar, SongInfo};
use lumap_sources::SourceError;
use std::path::Path;
use std::time::Duration;

/// The demo with one minute-long song, a fake player and a fake ear (120 BPM, a bar every two
/// seconds).
fn editor() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    e.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    e.project.soundtrack.tracks = vec![Track {
        path: "one.flac".into(),
        title: String::new(),
        seconds: 60.0,
    }];
    e
}

fn settle(e: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(20);
    e.poll_maker();
    while e.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.poll_maker();
    }
    assert!(!e.maker.busy(), "the show maker never finished");
}

#[test]
fn what_was_heard_is_kept_and_the_show_is_made_again_without_listening() {
    let mut e = editor();
    assert!(e.song_beat(0).is_none() && !e.made_show_stale());
    e.make_show(60.0);
    assert!(e.maker.busy(), "the first time it listens");
    settle(&mut e);
    assert!(e.has_made_show());
    let beat = e.song_beat(0).unwrap().clone();
    assert_eq!(beat.bpm, 120.0);
    assert_eq!(beat.bars.len(), 30);
    assert!(e.project.beatmap.made_from.is_some());
    assert!(!e.made_show_stale());
    let made = e.project.cues.clone();
    // Again: at once, from what was kept, and the same show.
    e.make_show(60.0);
    assert!(!e.maker.busy());
    assert!(e.status.starts_with("The show is made"), "{}", e.status);
    assert_eq!(e.project.cues, made);
    // Asked to listen again, it does.
    e.listen_and_make(60.0);
    assert!(e.maker.busy());
    settle(&mut e);
    assert_eq!(e.project.cues, made);
    // Kept in the file: a reopened project makes it without listening too.
    let text = e.project.to_toml().unwrap();
    let mut reopened = editor();
    reopened.project = Project::from_toml(&text).unwrap();
    reopened.make_show(60.0);
    assert!(!reopened.maker.busy() && reopened.has_made_show());
}

#[test]
fn a_tempo_put_right_by_hand_makes_the_made_show_out_of_date() {
    let mut e = editor();
    assert!(!e.scale_bpm(0, 2.0), "nothing heard yet");
    e.make_show(60.0);
    settle(&mut e);
    // Doubled: twice the bars, and the show no longer matches.
    assert!(e.scale_bpm(0, 2.0));
    assert_eq!(e.song_beat(0).unwrap().bpm, 240.0);
    assert_eq!(e.song_beat(0).unwrap().bars.len(), 60);
    assert!(e.status.starts_with("240 BPM"), "{}", e.status);
    assert!(e.made_show_stale());
    assert!(!e.scale_bpm(0, 2.0), "480 is too fast");
    // One undo step: back in step.
    assert!(e.undo());
    assert_eq!(e.song_beat(0).unwrap().bpm, 120.0);
    assert!(!e.made_show_stale());
    // Halved, then tapped in.
    assert!(e.scale_bpm(0, 0.5));
    assert_eq!(e.song_beat(0).unwrap().bpm, 60.0);
    assert!(e.set_bpm(0, 96.0));
    assert_eq!(e.song_beat(0).unwrap().bpm, 96.0);
    assert!(!e.set_bpm(0, 1000.0) && !e.set_bpm(0, f64::NAN));
    assert!(!e.scale_bpm(5, 2.0), "no such song");
    assert!(e.made_show_stale());
    // Made again: in step, at the new tempo.
    e.make_show(60.0);
    assert!(!e.maker.busy() && !e.made_show_stale());
    // Taking the show out leaves nothing to be out of date.
    assert!(e.scale_bpm(0, 2.0));
    assert!(e.clear_show());
    assert!(e.project.beatmap.made_from.is_none() && !e.made_show_stale());
    // Locked while live.
    e.show_mode = true;
    assert!(!e.scale_bpm(0, 0.5) && !e.set_bpm(0, 120.0));
    assert!(!e.set_keep_surfaces(true));
}

#[test]
fn keeping_your_surfaces_lit_is_kept_and_followed_by_the_next_make() {
    let mut e = editor();
    e.make_show(60.0);
    settle(&mut e);
    let own: Vec<String> = e
        .project
        .surfaces
        .iter()
        .filter(|s| !autoshow::is_made(&s.id))
        .map(|s| format!("/surface/{}/opacity", s.id))
        .collect();
    let sets_own = |e: &Editor| {
        e.project
            .cues
            .iter()
            .any(|c| own.iter().any(|a| c.values.contains_key(a)))
    };
    assert!(sets_own(&e), "by default the scenes turn your surfaces off");
    assert!(e.set_keep_surfaces(true));
    assert!(!e.set_keep_surfaces(true), "already");
    assert!(e.made_show_stale());
    e.make_show(60.0);
    assert!(!e.made_show_stale());
    assert!(!sets_own(&e), "kept: no cue touches them");
    assert!(e.undo() && e.undo());
    assert!(!e.project.beatmap.keep_surfaces);
}

#[test]
fn the_playhead_plays_the_music_from_where_it_is_put() {
    let mut e = editor();
    assert!(!e.play_music_from(f64::NAN, 0.0));
    assert!(e.play_music_from(12.0, 5.0));
    assert!(e.jukebox.playing());
    assert_eq!(e.jukebox.position(5.0), Some(12.0));
    // Music that plays is moved there.
    assert!(e.play_music_from(20.0, 6.0));
    assert_eq!(e.jukebox.position(6.0), Some(20.0));
    // Past the end is the end.
    e.jukebox.stop();
    assert!(e.play_music_from(500.0, 7.0));
    assert_eq!(e.jukebox.position(7.0), Some(60.0));
    e.project.soundtrack.tracks.clear();
    assert!(!e.play_music_from(3.0, 8.0), "no songs");
}

/// Three twenty-second moments on the show's timeline, each with a look of its own.
fn three_moments(e: &mut Editor) {
    e.project.cues = ["one", "two", "three"]
        .into_iter()
        .map(|id| lumap_core::cues::Cue {
            id: id.into(),
            name: id.into(),
            fade_seconds: 0.0,
            follow_seconds: Some(20.0),
            wait_for_go: false,
            role: None,
            values: std::collections::BTreeMap::new(),
        })
        .collect();
}

#[test]
fn the_storyboard_strip_starts_the_show_at_the_moment_it_is_put() {
    let mut e = editor();
    three_moments(&mut e);
    assert!(!e.play_show_from(f64::NAN, 0.0));
    // Stopped: the moment the place falls in goes, and the music plays from the place.
    assert!(e.play_show_from(25.0, 5.0));
    assert_eq!(e.cues.current, Some(1));
    assert_eq!(e.selected_cue, Some(1));
    assert_eq!(e.jukebox.position(5.0), Some(25.0));
    // Running: the cues and the music are moved together.
    assert!(e.play_show_from(45.0, 6.0));
    assert_eq!(e.cues.current, Some(2));
    assert_eq!(e.jukebox.position(6.0), Some(45.0));
    // Music played by itself does not hold the cues back: they start where it is put.
    e.cue_stop();
    assert!(e.play_music_from(3.0, 7.0));
    assert!(!e.cues.is_running(&e.project.cues));
    assert!(e.play_show_from(5.0, 8.0));
    assert_eq!(e.cues.current, Some(0));
    assert_eq!(e.jukebox.position(8.0), Some(5.0));
    // A list with no timeline only plays the music.
    e.cue_stop();
    e.project.cues[0].follow_seconds = None;
    assert!(e.play_show_from(30.0, 9.0));
    assert!(!e.cues.is_running(&e.project.cues), "no cue went");
    assert_eq!(e.jukebox.position(9.0), Some(30.0));
    e.project.soundtrack.tracks.clear();
    assert!(!e.play_show_from(3.0, 10.0), "no songs");
}

#[test]
fn one_song_is_listened_to_again_and_the_others_kept() {
    let mut e = editor();
    e.project.soundtrack.tracks.push(Track {
        path: "two.flac".into(),
        title: String::new(),
        seconds: 60.0,
    });
    assert!(!e.listen_to_song(5, 60.0), "no such song");
    e.make_show(120.0);
    settle(&mut e);
    // The first song's tempo put right by hand stays when only the second is heard again.
    assert!(e.scale_bpm(0, 2.0));
    assert!(e.listen_to_song(1, 120.0));
    assert!(e.maker.busy());
    settle(&mut e);
    assert_eq!(
        e.song_beat(0).unwrap().bpm,
        240.0,
        "the kept song was not heard again"
    );
    assert_eq!(e.song_beat(1).unwrap().bpm, 120.0);
    assert!(e.has_made_show());
    e.show_mode = true;
    assert!(!e.listen_to_song(0, 120.0), "locked live");
}

/// The fake ear's song, whose big part (from 16 s) comes back after a break.
struct PartsEar;

impl Ear for PartsEar {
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
                part(16.0, 32.0, 1, PartKind::Big),
                part(32.0, 40.0, 2, PartKind::Break),
                part(40.0, 60.0, 1, PartKind::Big),
            ],
            ..FakeEar::default().hear_detail(path)?
        })
    }
}

#[test]
fn a_song_with_parts_changes_the_wall_where_they_do_and_brings_the_big_scene_back() {
    let mut e = editor();
    e.maker = ShowMaker::new(Arc::new(PartsEar));
    e.make_show(60.0);
    settle(&mut e);
    let scenes = |e: &Editor| -> Vec<(f64, String)> {
        e.project
            .cues
            .iter()
            .zip(start_times(&e.project.cues))
            .filter(|(c, _)| !c.is_hit() && c.name != "Dark")
            .map(|(c, t)| (t.round(), c.name.clone()))
            .collect()
    };
    let made = scenes(&e);
    let at: Vec<f64> = made.iter().map(|s| s.0).collect();
    assert_eq!(at, vec![0.0, 16.0, 32.0, 40.0], "{made:?}");
    assert_eq!(made[1].1, made[3].1, "the big part looks as it did");
    assert_ne!(made[1].1, made[2].1);
    // Kept with the show: made again without listening, and a tempo put right leaves them.
    assert_eq!(e.song_beat(0).unwrap().parts.len(), 4);
    e.make_show(60.0);
    assert!(!e.maker.busy());
    assert_eq!(scenes(&e), made);
    assert!(e.scale_bpm(0, 0.5));
    assert_eq!(e.song_beat(0).unwrap().parts.len(), 4);
    // Listening to another song again keeps what is known of this one.
    let mut second = e.project.soundtrack.tracks[0].clone();
    second.path = "two.flac".into();
    e.project.soundtrack.tracks.push(second);
    assert!(e.listen_to_song(1, 120.0));
    settle(&mut e);
    assert_eq!(e.song_beat(0).unwrap().parts.len(), 4);
    assert_eq!(e.song_beat(1).unwrap().parts.len(), 4);
}
