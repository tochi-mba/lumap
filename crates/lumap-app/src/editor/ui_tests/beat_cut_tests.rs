//! The takes browser and the beat cut through the real UI: a take recorded with music is
//! listed, its cut is planned over the show's bars, made on its thread with fake encoders, and
//! a cut under way can be cancelled. The folder is a temporary one; no video is written.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::record_cut::{CANCEL, HEADER, LEAVE_OUT, MAKE, PREVIEW};
use crate::editor::record::beats::{BeatMap, Span};
use crate::editor::record::Recorder;
use lumap_core::beatmap::SongBeat;
use lumap_core::soundtrack::Track;
use lumap_sources::record::{Clip, FakeEncoders};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The editor on Perform with a show called Dream whose one song has been listened to (six
/// bars of two seconds: quiet, loud, loud, quiet, loud, quiet), and one take of it in a folder
/// of the test's own, recorded while that song played from 2.3 s into the film.
pub(super) fn studio() -> (
    Harness<'static, LumapApp>,
    FakeEncoders,
    tempfile::TempDir,
    PathBuf,
) {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut project = demo_project();
    project.name = "Dream".into();
    project.soundtrack.tracks.push(Track {
        path: "song.flac".into(),
        title: String::new(),
        seconds: 12.0,
    });
    project.beatmap.set(SongBeat {
        path: "song.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0],
        energy: vec![0.1, 0.8, 0.9, 0.2, 0.7, 0.1],
        ..Default::default()
    });
    let film = dir.path().join("Dream - take 01.mp4");
    std::fs::write(&film, b"film").unwrap();
    BeatMap {
        spans: vec![Span {
            music: 0.0,
            film: 2.3,
            seconds: 12.0,
        }],
        clips: vec![Clip {
            file: "song.flac".into(),
            at: 2.3,
            from: 0.0,
            to: 12.0,
            fade_in: 0.0,
            fade_out: 0.0,
            end: 12.0,
        }],
        sound: true,
        seconds: 16.0,
    }
    .write(&film)
    .unwrap();
    let mut app = app(Editor::new(project, None));
    app.record = Recorder::new(Arc::new(fake.clone()));
    app.settings.record_folder = dir.path().display().to_string();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    cue_list(&mut h);
    (h, fake, dir, film)
}

/// Runs frames until the cut under way is over and the takes have been listed again with it,
/// for up to ten seconds: the cut is made on a thread of its own, and its end starts another
/// that reads the recording folders (`tick_cut`), whose list the panel shows only once it has
/// returned.
fn until_made(h: &mut Harness<'static, LumapApp>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().panels.cut.busy()
        || h.state().beat_cut.montage.is_some()
        || h.state().beat_cut.scanning()
    {
        assert!(Instant::now() < deadline, "the cut never ended");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(h);
}

/// Runs frames until the thread that reads the recording folders has returned and its takes
/// are listed, for up to ten seconds.
pub(super) fn until_listed(h: &mut Harness<'static, LumapApp>) {
    settle(h);
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().beat_cut.scanning() {
        assert!(Instant::now() < deadline, "the takes were never listed");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(h);
}

#[test]
fn a_take_is_listed_planned_over_the_bars_and_cut_to_the_beat() {
    let (mut h, fake, dir, film) = studio();
    click(&mut h, HEADER);
    until_listed(&mut h);
    // The take is found and chosen; with one camera its film is the wide one.
    // (The take's name is the Take menu's value, not a label; its camera row shows it was found.)
    assert!(h.query_by_role_and_label(Role::ComboBox, "Take").is_some());
    assert!(h.query_by_label("Wide: main").is_some());
    assert!(h.query_by_label(PREVIEW).is_some());
    // Keeping the quiet bars, one camera is one piece from the first bar to the last.
    assert!(h
        .query_by_label_contains("6 bars (3 quiet), 1 pieces, 0 cuts")
        .is_some());
    // Leaving them out keeps the two loud stretches.
    click(&mut h, LEAVE_OUT);
    settle(&mut h);
    assert!(h
        .query_by_label_contains("6 bars (3 quiet), 2 pieces, 1 cuts: the cut runs 0:06.")
        .is_some());
    click(&mut h, MAKE);
    until_made(&mut h);
    // The pieces were copied out of the take on whole seconds and joined; the take had its
    // music, so nothing was laid under the cut.
    let trims = fake.trims();
    assert_eq!(trims.len(), 2);
    assert_eq!(trims[0].film, film);
    assert!((trims[0].from - 4.0).abs() < 1e-6 && (trims[0].to - 8.0).abs() < 1e-6);
    assert!((trims[1].from - 10.0).abs() < 1e-6 && (trims[1].to - 12.0).abs() < 1e-6);
    assert_eq!(fake.joins().len(), 1);
    assert!(fake.sounded().is_empty());
    let cut = dir.path().join("Dream - take 01 - cut.mp4");
    assert!(cut.is_file());
    assert_eq!(h.state().editor.status, "Made Dream - take 01 - cut.mp4.");
    // The take is listed again, with its cut.
    assert!(h.query_by_label("Cut: Dream - take 01 - cut.mp4").is_some());
    assert_eq!(
        h.state().panels.cut.take().unwrap().cut.as_deref(),
        Some(Path::new(&cut))
    );
}

#[test]
fn a_cut_under_way_can_be_cancelled_and_leaves_nothing() {
    let (mut h, fake, dir, _) = studio();
    click(&mut h, HEADER);
    until_listed(&mut h);
    fake.cut_stalls(true);
    click(&mut h, MAKE);
    let deadline = Instant::now() + Duration::from_secs(10);
    while fake.trims().is_empty() {
        assert!(Instant::now() < deadline, "the cut never started");
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(&mut h);
    // The cut is on its way: the choices wait, and it can be given up.
    assert!(h.query_by_label(CANCEL).is_some());
    assert!(h.state().panels.cut.busy());
    let progress = h.state().panels.cut.progress.clone().unwrap();
    assert_eq!(progress.text(), "Copying piece 1 of 1.");
    // The progress line redraws as the cut goes, so the button is pressed through its
    // accessible action rather than at a point that may have moved.
    h.get_by_label(CANCEL).click_accesskit();
    settle(&mut h);
    fake.cut_stalls(false);
    until_made(&mut h);
    assert_eq!(h.state().editor.status, "The cut was cancelled.");
    assert!(h.query_by_label(MAKE).is_some());
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left.len(), 2, "only the take and its beat map: {left:?}");
}

#[test]
fn a_take_is_deleted_only_after_the_dialog_is_confirmed() {
    use super::context_menu_tests::{item, right_click_at};
    use crate::editor::panels::confirm_delete;
    use crate::editor::panels::steps::{music_menus, record_cut};
    let (mut h, _fake, dir, film) = studio();
    click(&mut h, HEADER);
    until_listed(&mut h);
    let line = record_cut::film_label(&film);
    let open_menu = |h: &mut Harness<'static, LumapApp>| {
        h.get_by_label(&line).scroll_to_me();
        h.run_steps(6);
        let at = h.get_by_label(&line).rect().center();
        right_click_at(h, at);
        item(h, music_menus::DELETE_TAKE);
    };

    // The dialog names the take's film and says it cannot be undone; keeping it keeps it.
    open_menu(&mut h);
    assert!(h.query_by_label("Delete Take 01?").is_some());
    assert!(h.query_by_label("Dream - take 01.mp4").is_some());
    assert!(h.query_by_label(confirm_delete::NO_UNDO).is_some());
    assert!(
        h.query_by_label(record_cut::DELETE_CUT_TOO).is_none(),
        "no cut"
    );
    click(&mut h, confirm_delete::CANCEL);
    assert!(h.state().panels.cut.delete.is_none());
    assert!(film.is_file());
    assert!(h.query_by_label(confirm_delete::NO_UNDO).is_none());

    // Confirmed, the film and its beat map go and the takes list is read again.
    open_menu(&mut h);
    click(&mut h, confirm_delete::DELETE);
    // The files are removed, and the takes listed again, on the thread that reads the folders.
    until_listed(&mut h);
    assert!(!film.is_file());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(h.state().panels.cut.takes.is_empty());
    assert!(h
        .query_by_label_contains("No takes of this show yet")
        .is_some());
    assert!(h
        .query_by_label_contains("Take 01 is deleted (2 files).")
        .is_some());
}

#[test]
fn the_wide_camera_of_a_two_camera_take_is_chosen_and_each_camera_is_cut_at_its_offset() {
    use crate::editor::record::angles::Sync;
    let (mut h, fake, dir, film) = studio();
    // The take was filmed by a second camera too, whose film runs 0.4 s behind the show's
    // camera's: both saw the projectors' sync flash.
    let side = dir.path().join("Dream - take 01 - Side.mp4");
    std::fs::write(&side, b"side film").unwrap();
    let own = Sync {
        flash: Some(1.0),
        offset: 0.0,
    };
    own.write(&film).unwrap();
    Sync {
        flash: Some(0.6),
        offset: -0.4,
    }
    .write(&side)
    .unwrap();
    click(&mut h, HEADER);
    until_listed(&mut h);
    // Each camera with its tick and how it lines up.
    assert!(h.query_by_label("Wide: main").is_some());
    assert!(h.query_by_label("Wide: Side").is_some());
    assert!(h.query_by_label("flash at 1.00 s, +0.00 s").is_some());
    assert!(h.query_by_label("flash at 0.60 s, -0.40 s").is_some());
    let take = h.state().panels.cut.take().unwrap().clone();
    assert_eq!(take.name(), "Take 01 (2 cameras)");
    assert!(take.angles[0].wide && !take.angles[1].wide);

    // The side camera frames the whole wall: the quiet bars hold it.
    click(&mut h, "Wide: Side");
    settle(&mut h);
    let take = h.state().panels.cut.take().unwrap().clone();
    assert!(!take.angles[0].wide && take.angles[1].wide);
    let Some(Ok(plan)) = h.state().panels.cut.plan.clone() else {
        panic!("{:?}", h.state().panels.cut.plan);
    };
    assert_eq!(plan.cameras, vec![1, 0, 1, 0, 1]);
    assert!(h
        .query_by_label_contains("6 bars (3 quiet), 5 pieces, 4 cuts: the cut runs 0:12.")
        .is_some());
    click(&mut h, MAKE);
    let made = format!("{}; {}", whereabouts(&h, &[MAKE]), h.state().editor.status);
    until_made(&mut h);
    // Each piece came out of its own camera's film: the side camera's at each bar plus its
    // offset, on its own whole seconds (its first quiet bar starts 2.3 s into the show's
    // camera's film, 1.9 s into its own).
    let trims = fake.trims();
    assert_eq!(trims.len(), 5, "{made}");
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert_eq!(trims[0].film, side);
    assert!(
        near(trims[0].from, 2.0) && near(trims[0].to, 3.6),
        "{trims:?}"
    );
    assert_eq!(trims[1].film, film);
    assert!(near(trims[1].from, 4.0) && near(trims[1].to, 6.4));
    assert_eq!(trims[2].film, side);
    assert!(near(trims[2].from, 6.0) && near(trims[2].to, 9.6));
    assert!(dir.path().join("Dream - take 01 - cut.mp4").is_file());
}
