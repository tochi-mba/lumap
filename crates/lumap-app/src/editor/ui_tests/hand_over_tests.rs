//! A show double-clicked while lumap is open: the second start hands it over through the real
//! listener and sender, and the open editor opens it as Menu > Open does.

use super::*;
use lumap_control::hand_over::{Answer, Asked, Listener, SEND_WAIT};
use std::path::Path;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A show file in `dir` to hand over.
fn show_in(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(format!("{name}.lumap.toml"));
    let mut show = demo_project();
    show.name = name.into();
    show.save(&path).unwrap();
    path
}

/// The second start, on a thread of its own: the call `main` makes when the lock is held.
fn second_start(dir: &Path, show: &Path) -> JoinHandle<Option<Answer>> {
    let marker = dir.join(crate::one_lumap::FILE);
    let show = show.to_path_buf();
    std::thread::spawn(move || {
        crate::one_lumap::hand_to_the_open_one(Some(&marker), &show, SEND_WAIT)
    })
}

/// What reached the open lumap's listener, waiting for the first show.
fn handed(listener: &Listener) -> Vec<Asked> {
    let until = Instant::now() + SEND_WAIT;
    while Instant::now() < until {
        let asked = listener.drain();
        if !asked.is_empty() {
            return asked;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing was handed over");
}

#[test]
fn a_show_handed_over_opens_in_the_lumap_that_is_open() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(dir.path(), "double clicked");
    let listener = Listener::start(dir.path()).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    let sent = second_start(dir.path(), &show);
    let ctx = h.ctx.clone();
    h.state_mut().take_handed(&ctx, handed(&listener));
    assert_eq!(sent.join().unwrap(), Some(Answer::Opened));
    settle(&mut h);
    assert_eq!(h.state().editor.path.as_deref(), Some(show.as_path()));
    assert_eq!(h.state().editor.project.name, "double clicked");
}

#[test]
fn unsaved_work_is_asked_about_before_a_handed_show_opens() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(dir.path(), "next show");
    let listener = Listener::start(dir.path()).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.dirty = true;
    let sent = second_start(dir.path(), &show);
    let ctx = h.ctx.clone();
    h.state_mut().take_handed(&ctx, handed(&listener));
    assert_eq!(
        sent.join().unwrap(),
        Some(Answer::Opened),
        "the second start closes; the question is asked here"
    );
    settle(&mut h);
    assert!(
        h.state().editor.path.is_none(),
        "not opened over unsaved work"
    );
    h.get_by_label("Unsaved changes");
    click(&mut h, "Open without saving");
    assert_eq!(h.state().editor.path.as_deref(), Some(show.as_path()));
}

#[test]
fn a_question_already_up_is_never_answered_for_a_handed_show() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(dir.path(), "came in late");
    let listener = Listener::start(dir.path()).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    // The person asked for a new show with unsaved work: the question is up.
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::New);
    settle(&mut h);
    h.get_by_label("Unsaved changes");
    let sent = second_start(dir.path(), &show);
    let ctx = h.ctx.clone();
    h.state_mut().take_handed(&ctx, handed(&listener));
    assert_eq!(sent.join().unwrap(), Some(Answer::Busy));
    assert_eq!(
        h.state().editor.pending,
        Some(Pending::New),
        "the person's own question is still the one up"
    );
    settle(&mut h);
    click(&mut h, "Create without saving");
    assert_ne!(h.state().editor.path.as_deref(), Some(show.as_path()));
    assert_ne!(h.state().editor.project.name, "came in late");
}

#[test]
fn nothing_is_opened_while_a_show_runs_or_a_projector_window_is_open() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(dir.path(), "not now");
    let listener = Listener::start(dir.path()).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    let ctx = h.ctx.clone();
    for live in [true, false] {
        if live {
            h.state_mut().editor.show_mode = true;
        } else {
            h.state_mut().editor.show_mode = false;
            h.state_mut().editor.open_outputs.push("wall".into());
        }
        let sent = second_start(dir.path(), &show);
        h.state_mut().take_handed(&ctx, handed(&listener));
        assert_eq!(sent.join().unwrap(), Some(Answer::ShowRunning));
        assert!(h.state().editor.path.is_none(), "nothing was opened");
    }
}

#[test]
fn a_second_start_with_no_lumap_listening_falls_back_to_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(dir.path(), "nobody home");
    let started = Instant::now();
    assert_eq!(second_start(dir.path(), &show).join().unwrap(), None);
    assert!(started.elapsed() < SEND_WAIT);
    // A file that is not a show is refused, and `main` then says lumap is open already.
    let _listener = Listener::start(dir.path()).unwrap();
    let notes = dir.path().join("notes.toml");
    std::fs::write(&notes, "").unwrap();
    assert_eq!(
        second_start(dir.path(), &notes).join().unwrap(),
        Some(Answer::Refused)
    );
}

/// What `installer/prepare-upgrade.ps1` hears when it asks the lumap whose files are in `dir`
/// whether it may be closed, asked the way the script does.
fn installer_asks(dir: &Path) -> String {
    use lumap_control::hand_over::{FILE, MAY_CLOSE};
    use std::io::{BufRead, BufReader, Write};
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
    let parts: Vec<&str> = text.split_whitespace().collect();
    let mut stream =
        std::net::TcpStream::connect(("127.0.0.1", parts[0].parse::<u16>().unwrap())).unwrap();
    stream.set_read_timeout(Some(SEND_WAIT)).unwrap();
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    assert!(lines.next().unwrap().unwrap().ends_with(parts[1]));
    stream
        .write_all(format!("{}\n{MAY_CLOSE}\n", parts[2]).as_bytes())
        .unwrap();
    lines.next().unwrap().unwrap()
}

#[test]
fn an_installer_run_by_hand_hears_that_a_show_is_live() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join(crate::one_lumap::FILE);
    let _listening = crate::one_lumap::listen(Some(&marker));
    assert_eq!(installer_asks(dir.path()), "busy", "still starting");
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);
    assert_eq!(installer_asks(dir.path()), "quiet");
    h.state_mut().editor.show_mode = true;
    h.run_steps(2);
    assert_eq!(installer_asks(dir.path()), "show-running", "show mode");
    h.state_mut().editor.show_mode = false;
    h.state_mut().editor.open_outputs.push("left".into());
    h.run_steps(2);
    assert_eq!(
        installer_asks(dir.path()),
        "show-running",
        "a projector window alone is a picture on the wall"
    );
    h.state_mut().editor.open_outputs.clear();
    h.run_steps(2);
    assert_eq!(installer_asks(dir.path()), "quiet");
}
