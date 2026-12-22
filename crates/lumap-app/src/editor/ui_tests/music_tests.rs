//! Show: the music card, the show maker and the transport of a show that runs itself.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::LumapApp;
use super::*;
use crate::editor::panels::steps::scrub::{SCRUB_LABEL, START_AGAIN, TAKE_BACK, WAITS_LABEL};
use crate::editor::Editor;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The demo on Show, with a fake player and a fake ear (every song a minute long).
fn on_show() -> (Harness<'static, LumapApp>, FakeOut) {
    let out = FakeOut::new(0.0);
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.jukebox = Jukebox::new(Arc::new(out.clone()));
    h.state_mut().editor.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    cue_list(&mut h);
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

fn add_songs(h: &mut Harness<'static, LumapApp>, names: &[&str]) {
    let songs: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    fake(h, |d| d.songs = songs);
    click(h, "Add songs");
    wait_for_maker(h);
}

fn labels(h: &Harness<'static, LumapApp>) -> Vec<String> {
    let music = &h.state().editor.project.soundtrack;
    music
        .tracks
        .iter()
        .map(lumap_core::soundtrack::Track::label)
        .collect()
}

#[test]
fn songs_are_added_listed_reordered_and_removed_on_show() {
    let (mut h, out) = on_show();
    assert!(h.query_by_label("Music").is_some());
    assert!(h.query_by_label("None").is_some(), "no songs yet");
    assert!(h.query_by_label("Play music").is_none());
    // Nothing picked: nothing added.
    click(&mut h, "Add songs");
    wait_for_maker(&mut h);
    assert!(h.state().editor.project.soundtrack.is_empty());
    add_songs(
        &mut h,
        &["sunrise.flac", "holiday-photo.png", "midnight.mp3"],
    );
    assert_eq!(labels(&h), vec!["sunrise", "midnight"]);
    assert!(
        h.query_by_label("2 songs · 1:56").is_some(),
        "two minutes less the crossfade"
    );
    assert_eq!(
        h.query_all_by_label("1:00").count(),
        2,
        "each song's length beside it"
    );
    // A song is moved and removed through the row that is selected.
    assert!(h.query_by_label("Remove sunrise").is_none());
    click(&mut h, "sunrise");
    click(&mut h, "Move sunrise down");
    assert_eq!(labels(&h), vec!["midnight", "sunrise"]);
    assert_eq!(
        h.state().panels.song,
        Some(1),
        "the selection follows the song"
    );
    click(&mut h, "Move sunrise down");
    assert_eq!(labels(&h), vec!["midnight", "sunrise"], "already last");
    click(&mut h, "Move sunrise up");
    assert_eq!(labels(&h), vec!["sunrise", "midnight"]);
    // The music can be heard without the cues.
    click(&mut h, "Play music");
    assert!(h.state().editor.jukebox.playing());
    assert_eq!(out.started().len(), 1);
    assert!(
        !h.get_by_label("Stop all").accesskit_node().is_disabled(),
        "the bus can stop it"
    );
    click(&mut h, "Stop music");
    assert!(!h.state().editor.jukebox.playing());
    click(&mut h, "Remove sunrise");
    assert_eq!(labels(&h), vec!["midnight"]);
    assert_eq!(h.state().panels.song, None);
    assert!(h.query_by_label("1 song · 1:00").is_some());
    click(&mut h, "midnight");
    click(&mut h, "midnight");
    assert_eq!(h.state().panels.song, None, "a second click lets go");
    assert!(h.query_by_label("Crossfade").is_some());
}

#[test]
fn the_show_maker_makes_a_show_that_runs_from_go() {
    let (mut h, out) = on_show();
    assert!(h.query_by_label("Show maker").is_some());
    assert!(h.query_by_label("Not made yet").is_some());
    assert!(
        h.query_by_label("Show length").is_some(),
        "no music: a length in minutes"
    );
    add_songs(&mut h, &["sunrise.flac"]);
    assert!(
        h.query_by_label("Show length").is_none(),
        "with music it is as long as the music"
    );
    click(&mut h, "As long as the music (1:00)");
    assert!(h.query_by_label("Show length").is_some());
    click(&mut h, "As long as the music (1:00)");
    click(&mut h, "Make the show");
    wait_for_maker(&mut h);
    {
        let e = &h.state().editor;
        assert!(e.has_made_show());
        assert!((lumap_core::cues::run_seconds(&e.project.cues).unwrap() - 60.0).abs() < 1e-6);
    }
    assert!(h.query_by_label("Made").is_some());
    assert!(h.query_by_label("Make the show again").is_some());
    // The running order lists the scenes; the hits are one click away.
    let scenes = h
        .state()
        .editor
        .project
        .cues
        .iter()
        .filter(|c| c.name != "Hit" && c.name != "Fall")
        .count();
    assert!(
        scenes < h.state().editor.project.cues.len(),
        "the fake song has loud bars"
    );
    assert!(h.query_by_label("GO Hit").is_none());
    click(&mut h, "List hits too");
    assert!(h.query_all_by_label("GO Hit").count() > 0);
    click(&mut h, "List hits too");
    // A scene folds its own hits under it: one click lists them, another folds them away.
    let (scene, hits) = {
        let cues = &h.state().editor.project.cues;
        let is_hit = |c: &lumap_core::cues::Cue| c.name == "Hit" || c.name == "Fall";
        let first = cues.iter().position(is_hit).unwrap();
        let scene = cues[..first].iter().rposition(|c| !is_hit(c)).unwrap();
        let hits = cues[first..].iter().take_while(|c| is_hit(c)).count();
        (cues[scene].name.clone(), hits)
    };
    let noun = if hits == 1 { "hit" } else { "hits" };
    let show = format!("Show {hits} {noun} of {scene}");
    h.query_all_by_label(&show).next().unwrap().scroll_to_me();
    h.run_steps(6);
    h.query_all_by_label(&show).next().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().panels.open_scenes.len(), 1);
    assert_eq!(
        h.query_all_by_label("GO Hit").count() + h.query_all_by_label("GO Fall").count(),
        hits,
        "only that scene's hits are listed"
    );
    let hide = format!("Hide {hits} {noun} of {scene}");
    h.query_all_by_label(&hide).next().unwrap().scroll_to_me();
    h.run_steps(6);
    h.query_all_by_label(&hide).next().unwrap().click();
    settle(&mut h);
    assert!(h.state().panels.open_scenes.is_empty());
    assert!(h.query_by_label("GO Hit").is_none());
    // GO starts the list and the music; the transport says so and stops both.
    click(&mut h, "GO");
    assert!(h.state().editor.show_running());
    assert_eq!(out.started().len(), 1);
    assert!(!h.get_by_label("Stop all").accesskit_node().is_disabled());
    assert!(h.query_by_label("From the top").is_none());
    click(&mut h, "Stop all");
    assert!(!h.state().editor.show_running());
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
    click(&mut h, "From the top");
    assert_eq!(h.state().editor.cues.current, Some(0));
    assert!(h.state().editor.show_running());
    assert_eq!(out.started().len(), 2);
    // Pause holds the show and its music where they are; Resume lets them run on.
    assert!(h.query_by_label("Show position").is_some(), "the scrub bar");
    click(&mut h, "Pause show");
    assert!(h.state().editor.show_paused());
    assert_eq!(out.pauses(), [true], "the song is held, not stopped");
    assert!(h.query_by_label("PAUSED").is_some());
    click(&mut h, "Resume show");
    assert!(!h.state().editor.show_paused());
    assert_eq!(out.pauses(), [true, false]);
    // Live, the console tells where the show is and what plays, and lists the songs.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.query_by_label("LIVE LOCK").is_some());
    assert!(h.query_by_label("sunrise").is_some());
    assert!(h.query_by_label("1. sunrise (1:00)").is_some());
    h.state_mut().editor.exit_show_mode();
    h.state_mut().editor.open_outputs.clear();
    h.state_mut().editor.cue_stop();
    settle(&mut h);
    // The made show comes out again, and the songs stay.
    click(&mut h, "Remove made show");
    assert!(!h.state().editor.has_made_show());
    assert_eq!(labels(&h), vec!["sunrise"]);
    assert!(h.query_by_label("Not made yet").is_some());
}

#[test]
fn the_bus_says_when_the_show_waits_for_go() {
    let (mut h, _out) = on_show();
    {
        let e = &mut h.state_mut().editor;
        for name in ["Opening", "Closing"] {
            e.store_cue(name, 0.0);
        }
        assert!(e.set_cue_goes_on(0, true));
        assert!(e.set_cue_goes_on(0, false));
        // Its second was up a while ago.
        let now = e.sources.time();
        assert!(e.cue_go(0, now - 5.0));
    }
    settle(&mut h);
    assert!(h.state().editor.cues.waiting.is_some());
    assert!(h.query_by_label(WAITS_LABEL).is_some());
    assert!(
        h.query_by_label("Resume show").is_none(),
        "GO is the button"
    );
    assert!(h.query_by_label("Pause show").is_none());
    click(&mut h, "GO");
    assert_eq!(h.state().editor.cues.current, Some(1));
    assert!(h.query_by_label(WAITS_LABEL).is_none());
}

#[test]
fn the_beat_strip_shows_what_was_heard_and_puts_the_tempo_right() {
    let (mut h, _out) = on_show();
    add_songs(&mut h, &["sunrise.flac"]);
    // Heard by itself, before any show is made.
    assert!(h.query_by_label("1 of 1 heard").is_some());
    assert!(h.query_by_label("120 BPM").is_some());
    click(&mut h, "Make the show");
    wait_for_maker(&mut h);
    assert!(h.query_by_label("Beat and energy: 0:00 of 1:00").is_some());
    assert!(h.query_by_label("Rebuild show").is_none(), "in step");
    // Doubled: the made show is out of date until it is rebuilt.
    click(&mut h, "x2");
    assert_eq!(h.state().editor.song_beat(0).unwrap().bpm, 240.0);
    assert!(h.query_by_label("240 BPM").is_some());
    assert!(h.query_all_by_label("Out of date").count() > 0);
    click(&mut h, "Rebuild show");
    assert!(!h.state().editor.made_show_stale());
    assert!(h.query_by_label("Rebuild show").is_none());
    click(&mut h, "x0.5");
    assert_eq!(h.state().editor.song_beat(0).unwrap().bpm, 120.0);
    // Keeping your surfaces lit is a choice the next make follows.
    click(&mut h, "Keep my surface content");
    assert!(h.state().editor.project.beatmap.keep_surfaces);
    assert!(h.state().editor.made_show_stale());
    assert!(h.query_by_label("Listen again").is_some());
}

#[test]
fn a_made_shows_layers_are_hidden_from_the_layers_until_asked_for() {
    let (mut h, _out) = on_show();
    // No music: the show is made at once.
    click(&mut h, "Make the show");
    settle(&mut h);
    assert!(h.state().editor.has_made_show());
    let layer = h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .find(|s| lumap_core::autoshow::is_made(&s.id) && s.output == "left")
        .unwrap()
        .id
        .clone();
    design_surfaces(&mut h);
    assert!(
        h.query_by_label("wall-left").is_some(),
        "your own surfaces are listed"
    );
    assert!(h.query_by_label(&layer).is_none(), "the made ones are not");
    click(&mut h, crate::editor::panels::steps::made_filter::LABEL);
    assert!(h.state().panels.show_made);
    assert!(h.query_by_label(&layer).is_some());
}

#[test]
fn a_cue_is_told_to_go_on_by_itself_and_the_check_names_missing_songs() {
    let (mut h, _out) = on_show();
    {
        let e = &mut h.state_mut().editor;
        e.store_cue("Opening", 2.0);
        e.store_cue("Closing", 1.0);
    }
    settle(&mut h);
    click(&mut h, "Opening");
    assert!(h.query_by_label("Follow after").is_none());
    click(&mut h, "Then go on by itself");
    assert_eq!(
        h.state().editor.project.cues[0].follow_seconds,
        Some(2.0),
        "it starts at the cue's fade"
    );
    assert!(h.query_by_label("Follow after").is_some());
    assert!(
        h.query_by_label("0:00").is_some(),
        "a cue on the timeline shows when it goes"
    );
    click(&mut h, "Then go on by itself");
    let opening = h.state().editor.project.cues[0].clone();
    assert!(opening.wait_for_go && !h.state().editor.cue_goes_on(0));
    assert_eq!(
        opening.follow_seconds,
        Some(2.0),
        "it waits for GO and keeps its time"
    );
    assert!(h.query_by_label("Follow after").is_none());
    // The one after it says when it goes, and can be given another time.
    click(&mut h, "Closing");
    assert!(h.query_by_label("Goes at").is_some());
    // Songs whose files are gone are named before going live, with the way to the music.
    add_songs(&mut h, &["sunrise.flac"]);
    workspace(&mut h, "Rig");
    click(&mut h, "Go live");
    assert!(h
        .query_by_label("The music has lost a file: sunrise")
        .is_some());
    click(&mut h, "Open the music");
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Perform
    );
}

#[test]
fn the_music_card_switches_the_looks_to_music_from_other_apps() {
    use crate::editor::panels::steps::soundtrack::OUTSIDE_MUSIC;
    use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};
    let _settings = settings_guard();
    let (mut h, _out) = on_show();
    // A fake meter stands in for the system's, so the test never reads the real one.
    let reader = Arc::new(FakeMedia::new(MediaReading::default()));
    h.state_mut()
        .editor
        .sources
        .listen_outside_with(Box::new(Direct::new(reader)));
    assert!(!h.state().editor.project.outside_music);
    click(&mut h, OUTSIDE_MUSIC);
    assert!(h.state().editor.project.outside_music);
    assert!(h.state().editor.sources.listens_outside());
    click(&mut h, OUTSIDE_MUSIC);
    assert!(!h.state().editor.project.outside_music);
    assert!(!h.state().editor.sources.listens_outside());
}

#[test]
fn the_music_card_chooses_how_the_show_waits_for_a_film_or_the_music() {
    use crate::editor::panels::steps::sync_mode_ui::SYNC_MODE;
    use lumap_session::state::ShowAvSyncMode;
    let (mut h, _out) = on_show();
    assert!(
        h.query_by_label(SYNC_MODE).is_none(),
        "no songs: nothing to keep in step"
    );
    add_songs(&mut h, &["sunrise.flac"]);
    assert_eq!(
        h.state().editor.show_av_sync_mode(),
        ShowAvSyncMode::StrictLock,
        "the strict lock is the default"
    );
    click(&mut h, SYNC_MODE);
    click(&mut h, ShowAvSyncMode::NeverPauseAudio.label());
    assert_eq!(
        h.state().editor.show_av_sync_mode(),
        ShowAvSyncMode::NeverPauseAudio
    );
    click(&mut h, SYNC_MODE);
    click(&mut h, ShowAvSyncMode::StrictLock.label());
    assert_eq!(
        h.state().editor.show_av_sync_mode(),
        ShowAvSyncMode::StrictLock
    );
    // Each pick is one undo step.
    h.state_mut().editor.undo();
    assert_eq!(
        h.state().editor.show_av_sync_mode(),
        ShowAvSyncMode::NeverPauseAudio
    );
}

/// Where on the beat strip `at` seconds of a one-minute show is, with the strip in view.
fn strip_point(h: &mut Harness<'static, LumapApp>, at: f64) -> egui::Pos2 {
    use crate::editor::panels::steps::beat_strip::STRIP_LABEL;
    h.query_all_by_label_contains(STRIP_LABEL)
        .next()
        .unwrap()
        .scroll_to_me();
    h.run_steps(20);
    let rect = h
        .query_all_by_label_contains(STRIP_LABEL)
        .next()
        .unwrap()
        .rect();
    #[allow(clippy::cast_possible_truncation)]
    let x = rect.left() + rect.width() * (at / 60.0) as f32;
    egui::pos2(x, rect.center().y)
}

#[test]
fn the_song_strip_puts_the_storyboard_on_the_moment_it_is_put_at() {
    use lumap_core::cues::{part_of, start_times};
    let (mut h, out) = on_show();
    add_songs(&mut h, &["sunrise.flac"]);
    click(&mut h, "Make the show");
    wait_for_maker(&mut h);
    click(&mut h, "Storyboard");
    assert!(!h.state().editor.show_running());
    // The middle of the first and of the last moment: far from where one ends, so the show
    // running on for a few frames never crosses into the next.
    let cues = h.state().editor.project.cues.clone();
    let times = start_times(&cues);
    let scenes: Vec<usize> = (0..times.len()).filter(|&i| !cues[i].is_hit()).collect();
    assert!(scenes.len() >= 2, "the made show has more than one moment");
    let middle = |k: usize| {
        let end = scenes.get(k + 1).map_or(60.0, |&next| times[next]);
        f64::midpoint(times[scenes[k]], end.min(60.0))
    };
    let (first, last) = (scenes[0], scenes[scenes.len() - 1]);
    let (early, late) = (middle(0), middle(scenes.len() - 1));
    let playing = |h: &Harness<'static, LumapApp>| {
        let e = &h.state().editor;
        e.cues.current.and_then(|i| part_of(&e.project.cues, i))
    };
    let music = |h: &Harness<'static, LumapApp>| {
        let e = &h.state().editor;
        e.jukebox.position(e.sources.time()).unwrap()
    };
    // A stopped show starts at the moment the strip is clicked in, with its music.
    let at = strip_point(&mut h, late);
    click_at(&mut h, at);
    assert!(h.state().editor.show_running());
    assert_eq!(playing(&h), Some(last));
    assert!(!out.started().is_empty(), "the music plays with it");
    assert!((music(&h) - late).abs() < 2.0, "music at {}", music(&h));
    settle(&mut h);
    assert_eq!(
        h.state().panels.cue_scrolled,
        Some(last),
        "its card is the current one and scrolled into view"
    );
    // Dragged back while it runs, the show and its music move there when it is let go.
    let from = strip_point(&mut h, late);
    let to = strip_point(&mut h, early);
    drag(&mut h, from, to);
    settle(&mut h);
    assert_eq!(playing(&h), Some(first));
    assert_eq!(
        h.state()
            .editor
            .selected_cue
            .and_then(|i| part_of(&cues, i)),
        Some(first)
    );
    assert_eq!(h.state().panels.cue_scrolled, Some(first));
    assert!((music(&h) - early).abs() < 2.0, "music at {}", music(&h));
}

#[test]
fn stop_all_in_a_live_show_is_taken_back_or_started_again_from_its_place() {
    let (mut h, _out) = on_show();
    add_songs(&mut h, &["sunrise.flac"]);
    click(&mut h, "Make the show");
    wait_for_maker(&mut h);
    let place = |h: &Harness<'static, LumapApp>| {
        let e = &h.state().editor;
        e.transport(e.sources.time()).unwrap().elapsed
    };
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let now = h.state().editor.sources.time();
    assert!(h.state_mut().editor.cue_go(0, now));
    assert!(h.state_mut().editor.seek_show(20.0, now));
    settle(&mut h);
    assert!(h.query_by_label(TAKE_BACK).is_none(), "nothing was stopped");

    click(&mut h, "Stop all");
    assert!(!h.state().editor.show_running() && !h.state().editor.jukebox.playing());
    assert!(h.state().editor.status.starts_with("Stopped at 0:2"));
    click(&mut h, TAKE_BACK);
    let e = &h.state().editor;
    assert!(e.show_running() && e.jukebox.playing() && e.show_mode);
    assert!(
        e.cues.is_running(&e.project.cues),
        "the cues, not the song alone"
    );
    assert!((20.0..30.0).contains(&place(&h)), "at {}", place(&h));
    assert!(h.query_by_label(TAKE_BACK).is_none());
    assert!(h.query_by_label(START_AGAIN).is_none(), "it runs");

    // Stopped for longer: the bar and the button that starts it at its place.
    click(&mut h, "Stop all");
    assert!(h.query_by_label(SCRUB_LABEL).is_some(), "the bar stays");
    assert!(h.query_all_by_label_contains("Stopped at 0:2").count() > 0);
    click(&mut h, START_AGAIN);
    let e = &h.state().editor;
    assert!(e.show_running() && e.jukebox.playing());
    assert!((20.0..35.0).contains(&place(&h)), "at {}", place(&h));
}
