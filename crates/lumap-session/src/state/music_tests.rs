//! The show that runs itself and its music, driven through the editor with a fake player and a
//! fake ear.

use super::super::jukebox::Jukebox;
use super::super::showmaker::ShowMaker;
use super::dropped::{Handed, LIVE};
use super::*;
use lumap_core::cues::Cue;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use lumap_core::soundtrack::{Soundtrack, Track};
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use std::collections::BTreeMap;
use std::time::Duration;

fn track(path: &str, seconds: f64) -> Track {
    Track {
        path: path.into(),
        title: String::new(),
        seconds,
    }
}

fn cue(id: &str, fade: f64, follow: Option<f64>, logo: f64) -> Cue {
    let mut values = BTreeMap::new();
    values.insert(
        "/surface/logo/opacity".to_string(),
        ParamValue::Number(logo),
    );
    Cue {
        role: None,
        wait_for_go: false,
        id: id.into(),
        name: id.into(),
        fade_seconds: fade,
        follow_seconds: follow,
        values,
    }
}

/// The demo with a fake player (heard `latency` seconds after it is asked) and a fake ear.
fn editor(latency: f64) -> (Editor, FakeOut) {
    let out = FakeOut::new(latency);
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    (e, out)
}

fn tick(e: &mut Editor, out: &FakeOut, now: f64) -> usize {
    out.set_now(now);
    e.tick_cues(now)
}

/// Waits for the show maker's background work and picks it up.
fn settle(e: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(20);
    e.poll_maker();
    while e.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.poll_maker();
    }
    assert!(!e.maker.busy(), "the show maker never finished");
}

fn logo(e: &Editor) -> f64 {
    e.project.surface("logo").unwrap().opacity
}

#[test]
fn go_starts_the_music_and_the_list_runs_itself_in_step_with_it() {
    let (mut e, out) = editor(0.25);
    e.project.soundtrack = Soundtrack {
        crossfade: 2.0,
        length: None,
        tracks: vec![track("a.flac", 10.0), track("b.flac", 8.0)],
    };
    e.project.cues = vec![
        cue("open", 1.0, Some(4.0), 0.0),
        cue("hit", 0.0, Some(0.0), 1.0),
        cue("fall", 2.0, Some(3.0), 0.5),
        cue("end", 1.0, None, 0.0),
    ];
    assert_eq!(e.transport(100.0), None);
    assert!(!e.show_running() && !e.show_busy());
    assert_eq!(e.cue_go_next(100.0), Some(0));
    assert!(e.jukebox.playing() && e.show_running() && e.show_busy());
    tick(&mut e, &out, 100.0);
    assert_eq!(out.started().len(), 1);
    assert!(out.started()[0].path.ends_with("a.flac"));
    // The song is heard a quarter of a second late: the cues wait for it, once.
    tick(&mut e, &out, 100.5);
    assert_eq!(e.cues.since, Some(100.25));
    let t = e.transport(101.25).unwrap();
    assert!((t.elapsed - 1.0).abs() < 1e-9, "{t:?}");
    assert_eq!(t.total, Some(16.0), "the music outlasts the list");
    assert_eq!(t.song.as_deref(), Some("a"));
    assert!((t.next_in.unwrap() - 3.0).abs() < 1e-9);
    // Nothing follows early; then the hit and the fall both go at the time the hit was due,
    // however late the frame that noticed.
    tick(&mut e, &out, 104.2);
    assert_eq!(e.cues.current, Some(0));
    assert_eq!(logo(&e), 0.0);
    tick(&mut e, &out, 104.45);
    assert_eq!(e.cues.current, Some(2));
    assert_eq!(e.cues.since, Some(104.25), "no drift");
    assert!(
        (logo(&e) - 0.95).abs() < 1e-9,
        "hit to 1, then 0.2 s of the fall"
    );
    assert_eq!(
        e.selected_cue,
        Some(0),
        "following on leaves the selection alone"
    );
    tick(&mut e, &out, 107.3);
    assert_eq!(e.cues.current, Some(3));
    assert!(
        !e.cues.is_running(&e.project.cues),
        "the last cue waits for GO"
    );
    assert!(e.show_running(), "the music plays on");
    assert_eq!(e.transport(107.3).unwrap().next_in, None);
    // Stop is everything: fade, follow-ons, music.
    e.cue_stop();
    assert!(!e.show_running() && !e.cues.is_fading());
    assert_eq!(out.stopped(), out.started().len());
    assert_eq!(e.transport(108.0), None);
    // /cue/stop does the same from a controller.
    e.cue_go(0, 200.0);
    tick(&mut e, &out, 200.0);
    let stop = ParamPatch {
        address: ParamAddress::parse("/cue/stop").unwrap(),
        value: ParamValue::Number(1.0),
    };
    assert!(e.handle_control(&stop, 200.5));
    assert!(!e.jukebox.playing());
}

#[test]
fn the_music_follows_cues_on_the_timeline_and_ignores_the_others() {
    let (mut e, out) = editor(0.0);
    e.project.soundtrack.tracks = vec![track("a.flac", 30.0)];
    e.project.cues = vec![
        cue("one", 0.0, Some(5.0), 0.2),
        cue("two", 0.0, None, 0.4),
        cue("three", 0.0, None, 0.6),
    ];
    // A cue in the middle of the timeline moves the music to its place.
    assert!(e.cue_go_id("two", 50.0));
    tick(&mut e, &out, 50.0);
    assert_eq!(out.started()[0].play.from, 5.0);
    // A cue the list does not run itself up to leaves the music playing as it is.
    assert!(e.cue_go(2, 51.0));
    tick(&mut e, &out, 51.0);
    assert_eq!(out.started().len(), 1);
    assert!((e.jukebox.position(51.0).unwrap() - 6.0).abs() < 1e-9);
    assert!(!e.cue_go_id("nope", 52.0));
    assert!(!e.cue_go(9, 52.0));
    assert_eq!(e.cue_go_next(52.0), None, "after the last cue");
    // A list that waits for every GO still starts the music with its first cue.
    e.project.cues[0].follow_seconds = None;
    e.cue_go(0, 60.0);
    tick(&mut e, &out, 60.0);
    assert_eq!(out.started().len(), 2);
    assert_eq!(out.started()[1].play.from, 0.0);
    let t = e.transport(61.0).unwrap();
    assert_eq!(t.total, Some(30.0));
    assert!((t.elapsed - 1.0).abs() < 1e-9);
    // A cue past the end of the music stops it.
    e.project.cues[0].follow_seconds = Some(40.0);
    e.cue_go(1, 70.0);
    assert!(!e.jukebox.playing());
    // Without songs GO plays nothing, and the transport runs on the cues alone.
    e.project.soundtrack.tracks.clear();
    e.cue_go(0, 80.0);
    assert!(!e.jukebox.playing());
    let t = e.transport(82.0).unwrap();
    assert_eq!((t.elapsed, t.total, t.song), (2.0, Some(40.0), None));
    assert!(!e.toggle_music(83.0), "no songs, nothing to hear");
}

#[test]
fn a_list_that_loops_starts_its_music_again_and_a_zero_loop_never_hangs() {
    let (mut e, out) = editor(0.0);
    e.project.soundtrack.tracks = vec![track("a.flac", 4.0)];
    e.project.cues = vec![cue("a", 0.0, Some(3.0), 0.1), cue("b", 0.0, Some(3.0), 0.9)];
    e.cue_go(0, 0.0);
    tick(&mut e, &out, 0.0);
    tick(&mut e, &out, 3.1);
    assert_eq!(e.cues.current, Some(1));
    tick(&mut e, &out, 4.1);
    assert!(!e.jukebox.playing(), "the song played out");
    tick(&mut e, &out, 6.2);
    assert_eq!(e.cues.current, Some(0), "round again");
    assert_eq!(
        e.transport(6.2).unwrap().total,
        Some(4.0),
        "a loop has no end but its music's"
    );
    tick(&mut e, &out, 6.3);
    assert_eq!(out.started().len(), 2, "and so is the music");
    assert!((e.jukebox.position(6.3).unwrap() - 0.3).abs() < 1e-9);
    // Every cue following at once would loop for ever: one frame gives up after a while.
    for c in &mut e.project.cues {
        c.follow_seconds = Some(0.0);
    }
    e.cue_go(0, 10.0);
    tick(&mut e, &out, 10.0);
    assert!(e.cues.is_running(&e.project.cues));
}

#[test]
fn the_player_failing_is_said_once_and_hearing_the_music_alone_works() {
    let out = FakeOut::broken("The music cannot play: no ffplay.");
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.project.soundtrack.tracks = vec![track("a.flac", 5.0)];
    assert!(e.toggle_music(0.0));
    e.tick_cues(0.0);
    assert_eq!(e.status, "The music cannot play: no ffplay.");
    e.status.clear();
    e.tick_cues(1.0);
    assert_eq!(e.status, "", "said once");
    assert!(!e.toggle_music(2.0), "the second press stops it");
    assert_eq!(e.transport(2.0), None);
}

#[test]
fn songs_are_read_in_the_background_then_reordered_and_removed() {
    let (mut e, out) = editor(0.0);
    assert_eq!(e.add_songs(&[]), 0);
    let picked = ["one.flac", "notes.txt", "two.mp3"].map(PathBuf::from);
    assert_eq!(e.add_songs(&picked), 3);
    assert!(e.maker.busy() && e.show_busy());
    settle(&mut e);
    let music = &e.project.soundtrack;
    assert_eq!(music.tracks.len(), 2);
    assert_eq!(music.tracks[0].label(), "one");
    assert_eq!(music.tracks[1].seconds, 60.0);
    assert_eq!(music.crossfade, CROSSFADE, "a new soundtrack crossfades");
    assert!(e.status.contains("notes.txt"), "{}", e.status);
    assert!(e.dirty);
    e.add_songs(&[PathBuf::from("three.wav")]);
    settle(&mut e);
    assert_eq!(e.status, "Added 1 song to the music.");
    e.add_songs(&[PathBuf::from("four.wav"), PathBuf::from("five.wav")]);
    settle(&mut e);
    assert_eq!(e.status, "Added 2 songs to the music.");
    assert_eq!(e.project.soundtrack.tracks.len(), 5);
    // Editing the songs keeps the music playing and forgets where an earlier show cut it.
    e.project.soundtrack.length = Some(30.0);
    assert!(e.toggle_music(0.0));
    tick(&mut e, &out, 0.0);
    assert!(e.move_song(0, 1));
    assert!(e.jukebox.playing());
    assert_eq!(e.project.soundtrack.length, None);
    assert_eq!(e.project.soundtrack.tracks[1].label(), "one");
    assert!(!e.move_song(0, -1) && !e.move_song(4, 1) && !e.move_song(9, -1));
    assert!(!e.move_song(1, 0));
    assert!(e.remove_song(1));
    assert!(!e.remove_song(9));
    assert_eq!(e.project.soundtrack.tracks.len(), 4);
    assert!(e.set_crossfade(99.0));
    assert_eq!(e.project.soundtrack.crossfade, 30.0);
    assert!(!e.set_crossfade(f64::NAN));
    assert!(e.undo() && e.undo());
    assert_eq!(
        e.project.soundtrack.tracks.len(),
        5,
        "every change is an undo step"
    );
    // The show is locked while it is live.
    e.show_mode = true;
    assert_eq!(e.add_songs(&picked), 0);
    assert!(!e.remove_song(0) && !e.move_song(0, 1) && !e.set_crossfade(1.0));
    e.make_show(60.0);
    assert!(!e.maker.busy() && !e.has_made_show());
    assert!(!e.clear_show());
}

#[test]
fn dropped_songs_join_the_music_and_the_rest_becomes_content() {
    let (mut e, _out) = editor(0.0);
    let sources = e.project.sources.len();
    let dropped = ["One.MP3", "two.wav", "three.flac", "four.m4a", "five.ogg"].map(PathBuf::from);
    let handed = Handed::sort(&dropped);
    assert_eq!(handed.songs, dropped, "every one is a song");
    assert!(handed.media.is_empty() && handed.refused.is_empty());
    assert_eq!(e.add_songs(&handed.songs), 5);
    assert_eq!(e.project.sources.len(), sources, "none became content");
    settle(&mut e);
    let labels: Vec<String> = e
        .project
        .soundtrack
        .tracks
        .iter()
        .map(Track::label)
        .collect();
    assert_eq!(labels, ["One", "two", "three", "four", "five"]);
    assert_eq!(e.status, "Added 5 songs to the music.");
    // Mixed with pictures: each goes where it belongs, and nothing is called unsupported.
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("photo.png");
    image::RgbaImage::new(2, 2).save(&photo).unwrap();
    let mixed = Handed::sort(&[photo.clone(), PathBuf::from("six.mp3")]);
    assert_eq!(mixed.media, [photo]);
    assert_eq!(mixed.songs, [PathBuf::from("six.mp3")]);
    assert_eq!(mixed.left_out(), None);
    assert_eq!(e.add_songs(&mixed.songs), 1);
    settle(&mut e);
    assert_eq!(e.project.soundtrack.tracks.len(), 6);
    // A live show is locked: the songs stay out, and it says why.
    e.show_mode = true;
    assert!(!e.may_take_files());
    assert_eq!(e.add_songs(&[PathBuf::from("late.mp3")]), 0);
    assert_eq!(e.problem.as_deref(), Some(LIVE));
    assert_eq!(e.project.soundtrack.tracks.len(), 6);
}

#[test]
fn making_a_show_listens_to_the_music_first_and_is_one_undo_step() {
    let (mut e, out) = editor(0.0);
    e.add_songs(&["one.flac", "two.flac"].map(PathBuf::from));
    settle(&mut e);
    // As in a show saved before anybody listened to its songs.
    e.project.beatmap = lumap_core::beatmap::Beatmap::default();
    let before = e.project.clone();
    assert!(!e.has_made_show());
    // Two one-minute songs crossfading over four seconds: a 90-second show cuts the music.
    e.toggle_music(0.0);
    e.make_show(90.0);
    assert!(e.maker.busy());
    assert_eq!(
        e.project, before,
        "nothing changes until the music is heard"
    );
    settle(&mut e);
    assert!(e.has_made_show());
    assert!(!e.jukebox.playing(), "a new show starts from silence");
    assert!(
        e.status.starts_with("The show is made: 1:30 long"),
        "{}",
        e.status
    );
    assert_eq!(e.selected_cue, None, "nothing is stored into second place");
    assert_eq!(e.project.soundtrack.length, Some(90.0));
    assert!((lumap_core::cues::run_seconds(&e.project.cues).unwrap() - 90.0).abs() < 1e-6);
    assert!(
        e.project.cues.iter().any(|c| c.name == "Hit"),
        "the loud bars get hits"
    );
    assert!(e.sources.contains("show-flash"), "its looks are open");
    // It plays: GO starts the music and the list follows on by itself.
    e.cue_go_next(10.0);
    tick(&mut e, &out, 10.0);
    assert!(e.jukebox.playing());
    let second = lumap_core::cues::start_times(&e.project.cues)[1];
    tick(&mut e, &out, 10.0 + second + 0.01);
    assert!(e.cues.current.unwrap() >= 1);
    // As long as the music: no cut. Making it again replaces it once what runs is stopped:
    // what was heard is kept with the project, so nothing is listened to again.
    assert_eq!(e.project.beatmap.songs.len(), 2);
    e.make_show(116.0);
    assert!(!e.maker.busy(), "no listening the second time");
    assert!(e.show_running(), "the one that runs is left alone");
    assert_eq!(e.project.soundtrack.length, Some(90.0));
    e.cue_stop();
    e.poll_maker();
    assert_eq!(e.project.soundtrack.length, None);
    assert_eq!(e.cues.current, None);
    assert!(!e.show_running());
    // One undo step each, and the made show can be taken out again. What was heard stays.
    assert!(e.undo() && e.undo());
    let mut heard = before.clone();
    heard.beatmap.songs = e.project.beatmap.songs.clone();
    assert_eq!(e.project, heard);
    assert!(e.redo());
    assert!(e.clear_show());
    assert!(!e.has_made_show());
    assert_eq!(e.project.surfaces, before.surfaces);
    assert!(e.status.contains("gone"));
    assert!(!e.clear_show(), "nothing left to take out");
}

#[test]
fn undoing_a_made_show_that_ran_gives_the_surfaces_back_beside_a_cue_of_ones_own() {
    let (mut e, out) = editor(0.0);
    let dir = tempfile::tempdir().unwrap();
    // A cue a person stores holds every surface's brightness, so it names what the made ones do.
    e.store_cue("Mine", 0.0);
    e.commit();
    let levels = |p: &Project| -> Vec<(String, f64, bool)> {
        let each = p.surfaces.iter();
        each.map(|s| (s.id.clone(), s.opacity, s.visible)).collect()
    };
    let mine = levels(&e.project);
    e.make_show(60.0);
    assert!(e.has_made_show());
    let made = |c: &Cue| c.id.starts_with("show-");
    let first = e.project.cues.iter().position(made).unwrap();
    assert!(e.project.cues.iter().any(|c| c.name == "Mine"));
    assert!(e.cue_go(first, 10.0));
    tick(&mut e, &out, 40.0);
    let ran = levels(&e.project);
    assert!(
        mine.iter().any(|m| !ran.contains(m)),
        "it moved the surfaces"
    );
    assert!(e.undo());
    assert!(!e.has_made_show());
    assert_eq!(levels(&e.project), mine);
    let path = dir.path().join("mine.lumap.toml");
    e.project.save(&path).unwrap();
    assert_eq!(levels(&Project::load(&path).unwrap()), mine);
}

#[test]
fn a_show_without_music_is_made_at_once_and_one_without_surfaces_says_what_to_do() {
    let (mut e, _out) = editor(0.0);
    e.make_show(60.0);
    assert!(!e.maker.busy());
    assert!(e.has_made_show());
    assert_eq!(e.project.soundtrack.length, None);
    let mut empty = Editor::new(Project::default(), None);
    empty.make_show(60.0);
    assert!(empty.status.contains("Straight screen"), "{}", empty.status);
    assert!(!empty.has_made_show());
    // A song nobody could hear still gets a show, and the status says which.
    let (mut e, _out) = editor(0.0);
    e.project.soundtrack.tracks = vec![track("one.flac", 60.0), track("notes.txt", 40.0)];
    e.make_show(100.0);
    settle(&mut e);
    assert!(e.has_made_show());
    assert!(
        e.status.contains("But") && e.status.contains("notes.txt"),
        "{}",
        e.status
    );
}

#[test]
fn only_the_looks_that_are_lit_are_drawn_again() {
    let (mut e, _out) = editor(0.0);
    e.make_show(60.0);
    let dark = e
        .project
        .surfaces
        .iter()
        .find(|s| s.opacity == 0.0 && s.source.starts_with("show-stars"))
        .map(|s| s.source.clone())
        .unwrap();
    // Light one of the show's other looks, as a cue would.
    let (layer, lit) = e
        .project
        .surfaces
        .iter()
        .find(|s| s.source.starts_with("show-outline-soft"))
        .map(|s| (s.id.clone(), s.source.clone()))
        .unwrap();
    e.project.surface_mut(&layer).unwrap().opacity = 0.5;
    e.sources.poll_at(1.0);
    let frame = |e: &Editor, id: &str| Arc::as_ptr(e.sources.frame(id).unwrap()) as usize;
    let (dark_before, lit_before) = (frame(&e, &dark), frame(&e, &lit));
    e.sources.set_time(2.0);
    e.poll_sources(false);
    assert_eq!(frame(&e, &dark), dark_before, "a dark look rests");
    assert_ne!(frame(&e, &lit), lit_before, "a lit one is drawn");
    // Selecting it (or the surface that shows it) wakes it for its preview.
    e.selection = Selection::Source(dark.clone());
    e.sources.set_time(3.0);
    e.poll_sources(false);
    let woken = frame(&e, &dark);
    assert_ne!(woken, dark_before);
    let layer = e
        .project
        .surfaces
        .iter()
        .find(|s| s.source == dark)
        .map(|s| s.id.clone())
        .unwrap();
    e.selection = Selection::Surface {
        id: layer,
        mask: None,
    };
    e.sources.set_time(4.0);
    e.poll_sources(false);
    assert_ne!(frame(&e, &dark), woken);
    // The Content step shows every look's thumbnail, so there everything is drawn.
    e.selection = Selection::Output("left".into());
    let rested = frame(&e, &dark);
    e.sources.set_time(5.0);
    e.poll_sources(false);
    assert_eq!(frame(&e, &dark), rested);
    e.poll_sources(true);
    assert_ne!(frame(&e, &dark), rested);
}

#[test]
fn the_check_before_going_live_looks_at_the_music() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("show.lumap.toml");
    let (mut e, _out) = editor(0.0);
    assert_eq!(e.preflight_music(), None, "no songs, no line");
    e.path = Some(show);
    std::fs::write(dir.path().join("here.flac"), b"x").unwrap();
    e.project.soundtrack.tracks = vec![track("here.flac", 61.0), track("gone.flac", 61.0)];
    let check = e.preflight_music().unwrap();
    assert!(!check.ok);
    assert_eq!(check.fix, Some(Fix::Music));
    assert_eq!(check.text, "The music has lost a file: gone");
    assert_eq!(Fix::Music.label(), "Open the music");
    e.project.soundtrack.tracks.pop();
    let check = e.preflight_music().unwrap();
    assert!(check.ok, "{check:?}");
    assert_eq!(check.text, "Music ready: 1 song, 1:01");
    assert!(e
        .preflight(&[], true)
        .iter()
        .any(|c| c.text.starts_with("Music ready")));
    // No player: said before the show, with where to put it right. Asked once, and again
    // after the tools may have changed.
    e.jukebox = Jukebox::new(Arc::new(FakeOut::broken("no ffplay")));
    let check = e.preflight_music().unwrap();
    assert_eq!(check.fix, Some(Fix::Settings));
    assert!(check.text.contains("ffplay"));
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    e.reload_sources();
    assert!(e.preflight_music().unwrap().ok);
}

/// Makes the show for real songs and prints its running order:
/// `LUMAP_SHOW_SONGS="a.flac;b.flac" cargo test -p lumap-app -- --ignored make_a_real_show
/// --nocapture`.
#[test]
#[ignore = "needs LUMAP_SHOW_SONGS to name audio files, separated by ;"]
#[allow(clippy::print_stderr)]
fn make_a_real_show() {
    let songs: Vec<PathBuf> = std::env::var("LUMAP_SHOW_SONGS")
        .unwrap()
        .split(';')
        .map(PathBuf::from)
        .collect();
    let mut project = demo_project();
    project.outputs[0].scan = Some("demo.scan/left".into());
    let mut e = Editor::new(project, None);
    e.add_songs(&songs);
    settle(&mut e);
    for t in &e.project.soundtrack.tracks {
        eprintln!("{:>7.1} s  {}", t.seconds, t.label());
    }
    let music = e.project.soundtrack.seconds();
    e.make_show(music);
    settle(&mut e);
    eprintln!("{}", e.status);
    let times = lumap_core::cues::start_times(&e.project.cues);
    let mut hits = 0;
    for (cue, at) in e.project.cues.iter().zip(&times) {
        match cue.name.as_str() {
            "Hit" => hits += 1,
            "Fall" => {}
            name => {
                if hits > 0 {
                    eprintln!("          + {hits} hits");
                    hits = 0;
                }
                eprintln!(
                    "{:>7}  {:<22} fade {:>5.2} s",
                    lumap_core::soundtrack::clock(*at),
                    name,
                    cue.fade_seconds
                );
            }
        }
    }
    eprintln!(
        "{} surfaces, {} looks",
        e.project.surfaces.len(),
        e.project.sources.len()
    );
    assert!(e.has_made_show());
}

/// Runs a saved show from GO to its end without a window and prints what every part of a
/// frame costs, and the frames that cost most:
/// `LUMAP_SHOW_FILE=show.lumap.toml cargo test -p lumap-app -- --ignored time_a_real_show
/// --nocapture`.
#[test]
#[ignore = "needs LUMAP_SHOW_FILE to name a show with cues that run themselves"]
#[allow(clippy::print_stderr)]
fn time_a_real_show() {
    let path = PathBuf::from(std::env::var("LUMAP_SHOW_FILE").unwrap());
    let project = Project::load(&path).unwrap();
    let output = project.outputs[0].id.clone();
    let end = lumap_core::cues::run_seconds(&project.cues).unwrap_or(60.0);
    let out = FakeOut::mute();
    let mut e = Editor::new(project, Some(path));
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.show_mode = true;
    let parts = ["sync", "poll", "cues", "scene", "transport"];
    let mut total = [Duration::ZERO; 5];
    let mut worst: Vec<(Duration, f64, [Duration; 5], Vec<String>)> = Vec::new();
    let (mut frames, step) = (0_u32, 1.0 / 30.0);
    let mut t = 0.0;
    e.cue_go(0, 0.0);
    while t < end + 2.0 {
        out.set_now(t);
        let mut took = [Duration::ZERO; 5];
        let mut lap = Instant::now();
        let mut mark = |i: usize| {
            took[i] = lap.elapsed();
            lap = Instant::now();
        };
        e.sources.set_time(t);
        e.sources.sync(&e.project);
        mark(0);
        e.poll_sources(false);
        mark(1);
        e.tick_cues(t);
        mark(2);
        let scene = super::super::helpers::scene_for(&mut e, &output);
        mark(3);
        std::hint::black_box((scene, e.transport(t)));
        mark(4);
        for (sum, one) in total.iter_mut().zip(took) {
            *sum += one;
        }
        let all: Duration = took.iter().sum();
        if worst.len() < 12 || all > worst[worst.len() - 1].0 {
            let mut lit: Vec<String> = e
                .project
                .surfaces
                .iter()
                .filter(|s| s.visible && s.opacity > 0.0)
                .map(|s| s.source.clone())
                .collect();
            lit.sort();
            lit.dedup();
            worst.push((all, t, took, lit));
            worst.sort_by_key(|w| std::cmp::Reverse(w.0));
            worst.truncate(12);
        }
        frames += 1;
        t += step;
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    eprintln!("{frames} frames of a {end:.0} s show; a frame costs on average:");
    for (name, sum) in parts.iter().zip(total) {
        eprintln!("  {name:<10} {:>7.3} ms", ms(sum) / f64::from(frames));
    }
    eprintln!("the frames that cost most:");
    for (all, at, took, lit) in worst {
        let each: Vec<String> = took.iter().map(|d| format!("{:.1}", ms(*d))).collect();
        eprintln!(
            "  {:>6.1} ms at {at:>6.1} s  [{}]  {}",
            ms(all),
            each.join(" "),
            lit.join(" ")
        );
    }
}

#[test]
fn a_room_game_is_told_the_beat_of_a_listened_song_where_it_is_heard() {
    let (mut e, out) = editor(0.25);
    e.project.soundtrack = Soundtrack {
        crossfade: 2.0,
        length: None,
        tracks: vec![track("a.flac", 60.0)],
    };
    assert_eq!(e.beat_for_game(), None, "nothing plays");
    e.project.cues = vec![cue("open", 1.0, None, 0.0)];
    e.cue_go_next(100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 100.5);
    tick(&mut e, &out, 103.0);
    assert_eq!(e.beat_for_game(), None, "no beat is known for it");
    // A bar every two seconds: 2.75 s in is a quarter second past the second bar's second beat.
    e.project.beatmap.set(lumap_core::beatmap::SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        bars: (0..30_u8).map(|i| f64::from(i) * 2.0).collect(),
        energy: Vec::new(),
        ..Default::default()
    });
    let beat = e.beat_for_game().unwrap();
    assert!((beat.since - 0.25).abs() < 1e-4, "{beat:?}");
    assert!((beat.bpm - 120.0).abs() < 1e-3);
    assert_eq!(beat.in_bar, 1);
}

#[test]
fn the_looks_are_told_the_place_of_the_song_in_beats_through_songs_scrubs_and_pauses() {
    let (mut e, out) = editor(0.4);
    e.project.soundtrack = Soundtrack {
        crossfade: 0.0,
        length: None,
        tracks: vec![track("a.flac", 60.0), track("b.flac", 300.0)],
    };
    for (path, bpm) in [("a.flac", 119.6), ("b.flac", 120.4)] {
        e.project.beatmap.set(lumap_core::beatmap::SongBeat {
            path: path.into(),
            bpm,
            bars: (0..149_u8).map(|i| f64::from(i) * 240.0 / bpm).collect(),
            energy: Vec::new(),
            ..Default::default()
        });
    }
    e.project.cues = vec![
        cue("open", 1.0, Some(360.0), 0.0),
        cue("end", 1.0, None, 0.0),
    ];
    let beats = |e: &mut Editor| {
        e.hear_music(Instant::now());
        e.sources.song_place().map(|p| p.beats)
    };
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    assert_eq!(beats(&mut e), None, "not heard yet");
    let mut now = 100.0;
    let mut compared = 0;
    while now < 358.0 {
        now += 0.05;
        tick(&mut e, &out, now);
        let at = e.jukebox.position(now).unwrap();
        let (into, bpm) = if at < 60.0 {
            (at, 119.6)
        } else {
            (at - 60.0, 120.4)
        };
        if let Some(beats) = beats(&mut e) {
            assert!((beats - into * bpm / 60.0).abs() < 1e-6, "{at}: {beats}");
            compared += 1;
        }
    }
    assert!(compared > 5000, "{compared}");
    // Scrubbed, then held: the place is the song's, and stands still with it.
    assert!(e.seek_show(90.0, now));
    for _ in 0..20 {
        now += 0.05;
        tick(&mut e, &out, now);
    }
    let at = e.jukebox.position(now).unwrap();
    let there = beats(&mut e).unwrap();
    assert!((there - (at - 60.0) * 120.4 / 60.0).abs() < 1e-6);
    assert!(e.pause_show(now));
    tick(&mut e, &out, now + 5.0);
    assert!((beats(&mut e).unwrap() - there).abs() < 1e-6);
    e.cue_stop();
    assert_eq!(beats(&mut e), None);
}

#[test]
fn editing_songs_while_a_show_plays_keeps_the_music_on() {
    let (mut e, out) = editor(0.25);
    e.project.soundtrack = Soundtrack {
        crossfade: 2.0,
        length: None,
        tracks: vec![
            track("a.flac", 10.0),
            track("b.flac", 8.0),
            track("c.flac", 12.0),
        ],
    };
    e.project.cues = vec![
        cue("open", 1.0, Some(6.0), 0.0),
        cue("mid", 1.0, Some(6.0), 1.0),
        cue("end", 1.0, None, 0.0),
    ];

    // Editing while no show or music is playing never starts playback.
    assert!(e.move_song(1, 1));
    assert!(!e.jukebox.playing());
    assert!(out.started().is_empty());
    assert!(e.move_song(1, 1));

    // Start the show: a.flac plays at 3.0 s into the timeline.
    assert!(e.cue_go(0, 100.0));
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 100.5);
    tick(&mut e, &out, 103.25);
    assert_eq!(out.started().len(), 1);
    assert_eq!(out.stopped(), 0);
    assert!((e.jukebox.position(103.25).unwrap() - 3.0).abs() < 1e-9);

    // Moving or removing a later song, changing crossfade, or changing gain keeps a.flac playing.
    e.status.clear();
    assert!(e.move_song(1, 1));
    assert!(e.remove_song(2));
    assert!(e.set_crossfade(3.0));
    e.project.music_volume = 0.6;
    tick(&mut e, &out, 103.25);
    assert!(e.jukebox.playing());
    assert_eq!(out.started().len(), 1, "first song was never restarted");
    assert_eq!(out.stopped(), 0);
    assert_eq!(out.volume_changes(), [0.6]);
    assert_eq!(e.status, "", "unchanged active song leaves status alone");

    // Removing the first song starts the new first song at the same show second and says so.
    assert!(e.remove_song(0));
    assert_eq!(out.stopped(), 1);
    assert_eq!(
        e.status,
        "Music changed. Continuing with c from 0:03 in the show."
    );
    tick(&mut e, &out, 103.25);
    assert_eq!(out.started().len(), 2);
    assert!(out.started()[1].path.ends_with("c.flac"));
    assert!((out.started()[1].play.from - 3.0).abs() < 1e-9);
    assert!(e.show_running());

    // Removing while paused keeps the show paused and resumes at the replacement song.
    assert!(e.pause_show(103.25));
    assert!(!e.move_song_to(0, 0));
    e.project.soundtrack.tracks.push(track("d.flac", 9.0));
    assert!(e.remove_song(0));
    assert!(e.show_paused());
    assert_eq!(e.status, "Music changed. Paused at 0:03 with d.");
    out.set_now(150.0);
    assert!(e.resume_show(150.0));
    tick(&mut e, &out, 150.0);
    assert_eq!(out.started().len(), 3);
    assert!(out.started()[2].path.ends_with("d.flac"));
    assert!((out.started()[2].play.from - 3.0).abs() < 1e-9);

    // End the previous show before replacing the entire playlist outside the editor.
    e.cue_stop();
    // Removing a song that makes the list shorter than the current position stops playback.
    e.project.soundtrack = Soundtrack {
        crossfade: 0.0,
        length: None,
        tracks: vec![track("short.flac", 2.0), track("later.flac", 10.0)],
    };
    assert!(e.cue_go(0, 200.0));
    tick(&mut e, &out, 200.0);
    tick(&mut e, &out, 200.5);
    tick(&mut e, &out, 203.0);
    assert_eq!(out.started().len(), 5);
    assert!(e.remove_song(1));
    assert!(!e.jukebox.playing());
    assert_eq!(
        e.status,
        "Music stopped: the list now ends before this point in the show."
    );

    // Removing the only remaining song stops the music cleanly and says why.
    assert!(e.cue_go(0, 300.0));
    tick(&mut e, &out, 300.0);
    assert_eq!(out.started().len(), 6);
    assert!(e.remove_song(0));
    assert!(!e.jukebox.playing());
    assert_eq!(e.status, "Music stopped: no songs left in the list.");

    // Stopping and editing while silent still starts nothing.
    e.cue_stop();
    e.project.soundtrack.tracks = vec![track("a.flac", 10.0), track("b.flac", 8.0)];
    assert!(e.move_song(0, 1));
    assert!(e.remove_song(0));
    assert!(!e.jukebox.playing());
    assert_eq!(out.started().len(), 6);
}
