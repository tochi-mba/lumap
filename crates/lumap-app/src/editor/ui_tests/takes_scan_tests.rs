//! The takes browser reads the recording folders off the frame loop, through the real UI with a
//! stand-in scanner that counts its calls and can be held: opening a take's delete reads
//! nothing, the list found last stays while the folders are read again, a scan held for good
//! never holds a frame, and a folder that does not answer is said and looked at afresh.

#![allow(clippy::unwrap_used)]

use super::beat_cut_tests::{studio, until_listed};
use super::*;
use crate::editor::panels::steps::record_cut::{
    film_label, DeleteTake, HEADER, LOOKING, NOT_ANSWERING, RESCAN,
};
use crate::editor::record::takes::{self, Scanner};
use crate::editor::record::BeatCut;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// A stand-in for the disk: lists the takes as the disk does, once its gate is open, and
/// counts how often it was asked.
#[derive(Clone, Default)]
struct Stand {
    calls: Arc<AtomicUsize>,
    /// Open (`true`) lets a scan through; closed holds it, for up to twenty seconds.
    gate: Arc<(Mutex<bool>, Condvar)>,
}

impl Stand {
    fn open() -> Self {
        let stand = Self::default();
        stand.release();
        stand
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn hold(&self) {
        *self.gate.0.lock().unwrap() = false;
    }

    fn release(&self) {
        *self.gate.0.lock().unwrap() = true;
        self.gate.1.notify_all();
    }

    fn scanner(&self) -> Scanner {
        let me = self.clone();
        Arc::new(move |folders: &[PathBuf], show: &str| {
            me.calls.fetch_add(1, Ordering::SeqCst);
            let (lock, wake) = &*me.gate;
            let open = lock.lock().unwrap();
            drop(
                wake.wait_timeout_while(open, Duration::from_secs(20), |open| !*open)
                    .unwrap(),
            );
            takes::list(folders, show)
        })
    }
}

/// Runs frames until `stand` has been asked `n` times, for up to ten seconds: it is asked on a
/// thread of its own.
fn until_asked(h: &mut Harness<'static, LumapApp>, stand: &Stand, n: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while stand.calls() < n {
        assert!(
            Instant::now() < deadline,
            "the scanner was asked {} times",
            stand.calls()
        );
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    assert_eq!(stand.calls(), n);
}

/// The studio of the beat cut tests with its takes listed by `stand`.
fn studio_with(
    stand: &Stand,
    limit: Option<Duration>,
) -> (Harness<'static, LumapApp>, tempfile::TempDir, PathBuf) {
    let (mut h, _fake, dir, film) = studio();
    let mut cut = BeatCut::with_scanner(stand.scanner());
    if let Some(limit) = limit {
        cut = cut.with_limit(limit);
    }
    h.state_mut().beat_cut = cut;
    (h, dir, film)
}

#[test]
fn opening_a_take_s_delete_reads_nothing_and_offers_what_its_scan_measured() {
    use super::context_menu_tests::{item, right_click_at};
    use crate::editor::panels::steps::music_menus::DELETE_TAKE;
    let stand = Stand::open();
    let (mut h, _dir, film) = studio_with(&stand, None);
    click(&mut h, HEADER);
    until_listed(&mut h);
    assert_eq!(stand.calls(), 1);
    let listed = h.state().panels.cut.take().unwrap().clone();
    let sizes = h.state().panels.cut.sizes[0];
    assert_eq!(
        sizes,
        takes::list(&[film.parent().unwrap().to_path_buf()], "Dream")[0].sizes
    );
    // The film grows on the disk after the scan: the dialog still says what the scan measured,
    // since opening it reads nothing.
    std::fs::write(&film, vec![0_u8; 4096]).unwrap();
    let line = film_label(&film);
    h.get_by_label(&line).scroll_to_me();
    h.run_steps(6);
    let at = h.get_by_label(&line).rect().center();
    right_click_at(&mut h, at);
    item(&mut h, DELETE_TAKE);
    assert!(h.query_by_label("Delete Take 01?").is_some());
    assert_eq!(stand.calls(), 1, "opening the delete scanned the folder");
    // Everything the dialog says and deletes, compared field by field: once drawn it has
    // given Cancel the keyboard focus, which a dialog made fresh here has not.
    let shown = h.state().panels.cut.delete.clone().unwrap();
    let want = DeleteTake::of_listed(&listed, sizes);
    assert_eq!(shown.take, want.take);
    assert_eq!(shown.confirm.title, want.confirm.title);
    assert_eq!(shown.confirm.name, want.confirm.name);
    assert_eq!(
        shown.confirm.bytes, want.confirm.bytes,
        "what the scan measured"
    );
    assert_eq!(shown.confirm.extra, want.confirm.extra);
}

#[test]
fn the_takes_found_last_stay_while_the_folders_are_read_again() {
    let stand = Stand::open();
    let (mut h, dir, _film) = studio_with(&stand, None);
    click(&mut h, HEADER);
    until_listed(&mut h);
    assert_eq!(h.state().panels.cut.takes.len(), 1);
    assert!(h.query_by_label(LOOKING).is_none());

    // A second take is recorded; the folders are read again, slowly.
    std::fs::write(dir.path().join("Dream - take 02.mp4"), b"film").unwrap();
    stand.hold();
    click(&mut h, RESCAN);
    until_asked(&mut h, &stand, 2);
    settle(&mut h);
    assert!(h.state().beat_cut.scanning());
    assert!(h.query_by_label(LOOKING).is_some());
    // The take listed before is still there, with its camera and film line.
    assert_eq!(h.state().panels.cut.takes.len(), 1);
    assert!(h.query_by_label("Wide: main").is_some());

    // Once the scan returns, the new take is listed, newest first, and the old one stays chosen.
    stand.release();
    until_listed(&mut h);
    let cut = &h.state().panels.cut;
    let numbers: Vec<u32> = cut.takes.iter().map(|t| t.number).collect();
    assert_eq!(numbers, vec![2, 1]);
    assert_eq!(cut.take().unwrap().number, 1);
    assert!(h.query_by_label(LOOKING).is_none());
}

#[test]
fn a_scan_held_for_good_does_not_hold_a_frame() {
    let stand = Stand::default();
    let (mut h, _dir, _film) = studio_with(&stand, None);
    // Opening the section asks for the takes; the scanner holds it for twenty seconds, and
    // the frames go on meanwhile.
    let started = Instant::now();
    click(&mut h, HEADER);
    settle(&mut h);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "a frame waited for the scan: {:?}",
        started.elapsed()
    );
    until_asked(&mut h, &stand, 1);
    assert!(h.state().beat_cut.scanning());
    assert!(h.query_by_label(LOOKING).is_some());
    assert!(h
        .query_by_label_contains("No takes of this show yet")
        .is_none());
    stand.release();
    until_listed(&mut h);
    assert_eq!(h.state().panels.cut.takes.len(), 1);
    assert!(h.query_by_label("Wide: main").is_some());
}

#[test]
fn a_folder_that_does_not_answer_is_said_and_a_new_look_starts_afresh() {
    let stand = Stand::default();
    let (mut h, _dir, _film) = studio_with(&stand, Some(Duration::from_millis(50)));
    click(&mut h, HEADER);
    std::thread::sleep(Duration::from_millis(100));
    settle(&mut h);
    assert!(h.query_by_label(NOT_ANSWERING).is_some());
    assert!(h.query_by_label(LOOKING).is_none());
    assert_eq!(stand.calls(), 1);

    // Looking again starts a fresh thread beside the held one, which is never waited for.
    click(&mut h, RESCAN);
    until_asked(&mut h, &stand, 2);
    // Both are let through; the fresh one's takes are listed.
    stand.release();
    until_listed(&mut h);
    assert_eq!(h.state().panels.cut.takes.len(), 1);
    assert!(h.query_by_label(NOT_ANSWERING).is_none());
}

#[test]
fn the_question_before_a_delete_holds_the_keys_and_escape_keeps_the_take() {
    use super::context_menu_tests::{item, right_click_at};
    use crate::editor::panels::steps::music_menus::DELETE_TAKE;
    let stand = Stand::open();
    let (mut h, _dir, film) = studio_with(&stand, None);
    click(&mut h, HEADER);
    until_listed(&mut h);
    let line = film_label(&film);
    h.get_by_label(&line).scroll_to_me();
    h.run_steps(6);
    let at = h.get_by_label(&line).rect().center();
    right_click_at(&mut h, at);
    item(&mut h, DELETE_TAKE);
    super::sheet_keys_tests::holds_the_keys_and_closes_on_escape(&mut h, "Delete Take 01?");
    assert!(h.state().panels.cut.delete.is_none());
    assert!(film.is_file(), "Escape deleted nothing");
}
