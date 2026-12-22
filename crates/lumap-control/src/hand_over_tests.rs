//! The hand-over between a listener and a second start, both in this test process.

#![allow(clippy::unwrap_used)]

use super::*;
use std::sync::atomic::AtomicUsize;

/// A folder of its own with a show file in it, and the show's path.
fn show_in(dir: &tempfile::TempDir) -> PathBuf {
    let show = dir.path().join("Room One.lumap.toml");
    std::fs::write(&show, "name = \"room one\"\n").unwrap();
    show
}

/// The next show handed to `listener`, or nothing within `within`.
fn asked_within(listener: &Listener, within: Duration) -> Option<Asked> {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if let Some(asked) = listener.drain().into_iter().next() {
            return Some(asked);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

/// Hands `show` over on a thread of its own, as the second process does.
fn second_start(dir: &Path, show: &Path) -> std::thread::JoinHandle<Result<Answer, String>> {
    let (dir, show) = (dir.to_path_buf(), show.to_path_buf());
    std::thread::spawn(move || hand(&dir, &show, SEND_WAIT))
}

/// Connects to `listener` as some other program would, sends `bytes` after its greeting and
/// returns what came back before it closed.
fn talk_raw(listener: &Listener, bytes: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(listener.addr()).unwrap();
    stream
        .set_read_timeout(Some(READ_WAIT + Duration::from_secs(2)))
        .unwrap();
    let greeting = read_lines(&stream, 1, 256).unwrap();
    assert!(greeting.starts_with(GREETING));
    let _ = stream.write_all(bytes);
    let mut back = Vec::new();
    let _ = stream.read_to_end(&mut back);
    back
}

#[test]
fn a_second_start_hands_its_show_to_the_open_lumap_and_hears_it_opened() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    let listener = Listener::start(dir.path()).unwrap();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    listener.wake.attach(move || {
        Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
    });
    assert!(dir.path().join(FILE).is_file(), "the port file is written");
    let sent = second_start(dir.path(), &show);
    let Some(asked) = asked_within(&listener, SEND_WAIT) else {
        panic!("the show never reached the editor");
    };
    assert_eq!(asked.path, show);
    assert!(woken.load(Ordering::SeqCst) >= 1, "the editor was woken");
    asked.reply(Answer::Opened);
    assert_eq!(sent.join().unwrap(), Ok(Answer::Opened));
}

#[test]
fn a_running_show_or_a_question_up_turns_the_hand_over_away_with_its_own_answer() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    let listener = Listener::start(dir.path()).unwrap();
    for answer in [Answer::ShowRunning, Answer::Busy, Answer::Refused] {
        let sent = second_start(dir.path(), &show);
        asked_within(&listener, SEND_WAIT).unwrap().reply(answer);
        assert_eq!(sent.join().unwrap(), Ok(answer));
    }
}

#[test]
fn the_installer_hears_whether_closing_would_end_a_show_without_the_editor_taking_part() {
    let dir = tempfile::tempdir().unwrap();
    let listener = Listener::start(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
    let client = text.split_whitespace().nth(2).unwrap().to_string();
    // The text of `$question` in installer/prepare-upgrade.ps1, which cannot use the constant.
    let question = format!("{client}\nmay-lumap-close\n");
    let ask = || String::from_utf8(talk_raw(&listener, question.as_bytes())).unwrap();
    assert_eq!(ask(), "busy\n", "no frame yet: lumap cannot say");
    listener.tell(true);
    assert_eq!(ask(), "show-running\n");
    listener.tell(false);
    assert_eq!(ask(), "quiet\n");
    assert!(listener.drain().is_empty(), "nothing reached the editor");
    // Without the key it says nothing at all.
    let guess = format!("{}\nmay-lumap-close\n", "0".repeat(32));
    assert!(talk_raw(&listener, guess.as_bytes()).is_empty());
}

#[test]
fn network_and_device_paths_are_refused_on_their_text_alone() {
    // None of these is looked up: the text says enough (on Windows a share would make even
    // asking whether the file exists reach out to that host).
    for text in [
        r"\\server\share\room.lumap.toml",
        "//server/share/room.lumap.toml",
        r"\\?\C:\shows\room.lumap.toml",
        r"\\?\UNC\server\share\room.lumap.toml",
        r"\\.\pipe\room.lumap.toml",
        r"\/server/share/room.lumap.toml",
        r"/\server\share\room.lumap.toml",
    ] {
        assert_eq!(show_path(text), Err(SHARE_OR_DEVICE), "{text}");
    }
    // One separator is an ordinary absolute path on Unix (and rooted on Windows).
    assert_ne!(show_path("/shows/room.lumap.toml"), Err(SHARE_OR_DEVICE));
    assert_ne!(show_path(r"C:\shows\room.lumap.toml"), Err(SHARE_OR_DEVICE));
}

#[test]
fn a_share_path_handed_over_is_refused_and_the_editor_never_hears_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let listener = Listener::start(dir.path()).unwrap();
    let share = Path::new(r"\\server\share\room.lumap.toml");
    assert_eq!(hand(dir.path(), share, SEND_WAIT), Ok(Answer::Refused));
    assert!(listener.drain().is_empty());
}

#[test]
fn a_lumap_that_cannot_listen_takes_away_the_file_a_crashed_one_left() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(FILE);
    std::fs::write(&file, "41234 aaaa bbbb\n").unwrap();
    // Its own temporary file's name is taken by a folder, so writing the file fails.
    let blocked = dir
        .path()
        .join(format!(".{FILE}.{}.tmp", std::process::id()));
    std::fs::create_dir_all(blocked.join("inside")).unwrap();
    assert!(Listener::start(dir.path()).is_err());
    assert!(!file.exists(), "the crashed lumap's file is gone");
    std::fs::remove_dir_all(&blocked).unwrap();
    // `forget` alone does the same, and is quiet when there is nothing.
    std::fs::write(&file, "41234 aaaa bbbb\n").unwrap();
    forget(dir.path());
    assert!(!file.exists());
    forget(dir.path());
}

#[test]
fn a_path_that_is_not_a_show_is_refused_before_the_editor_hears_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let listener = Listener::start(dir.path()).unwrap();
    let notes = dir.path().join("notes.txt");
    std::fs::write(&notes, "not a show").unwrap();
    let toml = dir.path().join("Cargo.toml");
    std::fs::write(&toml, "[package]").unwrap();
    let missing = dir.path().join("gone.lumap.toml");
    let folder = dir.path().join("folder.lumap.toml");
    std::fs::create_dir_all(&folder).unwrap();
    for path in [&notes, &toml, &missing, &folder] {
        assert_eq!(
            hand(dir.path(), path, SEND_WAIT),
            Ok(Answer::Refused),
            "{}",
            path.display()
        );
    }
    assert!(listener.drain().is_empty(), "the editor heard of none");
}

#[test]
fn only_an_absolute_existing_show_file_passes() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    assert_eq!(show_path(show.to_str().unwrap()), Ok(show.clone()));
    let upper = dir.path().join("LOUD.LUMAP.TOML");
    std::fs::write(&upper, "").unwrap();
    assert!(show_path(upper.to_str().unwrap()).is_ok(), "any case");
    assert!(show_path("Room One.lumap.toml").is_err(), "relative");
    assert!(show_path("").is_err());
    let with_break = format!("{}\nrm", show.display());
    assert!(show_path(&with_break).is_err(), "a line break");
}

#[test]
fn a_message_with_the_wrong_key_gets_no_answer_and_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    let listener = Listener::start(dir.path()).unwrap();
    let message = format!("{}\n{}\n", "0".repeat(32), show.display());
    assert!(talk_raw(&listener, message.as_bytes()).is_empty());
    assert!(listener.drain().is_empty());
}

#[test]
fn a_web_page_knocking_on_the_port_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    let listener = Listener::start(dir.path()).unwrap();
    let request = format!(
        "POST /open HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\n\r\n{}\n",
        show.display()
    );
    assert!(talk_raw(&listener, request.as_bytes()).is_empty());
    assert!(listener.drain().is_empty());
}

#[test]
fn a_message_too_long_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let listener = Listener::start(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
    let client = text.split_whitespace().nth(2).unwrap().to_string();
    let long = format!(
        "{client}\n{}\n",
        dir.path().join("a".repeat(5000) + SHOW_EXTENSION).display()
    );
    assert!(talk_raw(&listener, long.as_bytes()).is_empty());
    assert!(listener.drain().is_empty());
}

#[test]
fn a_crashed_lumaps_file_pointing_at_another_program_hands_it_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    // Another program has the port the crashed lumap's file names.
    let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = other.local_addr().unwrap().port();
    std::fs::write(
        dir.path().join(FILE),
        format!("{port} {} {}\n", "a".repeat(32), "b".repeat(32)),
    )
    .unwrap();
    let heard = std::thread::spawn(move || {
        let (mut stream, _) = other.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(b"HTTP/1.0 200 OK\r\n\r\n").unwrap();
        let mut got = Vec::new();
        let _ = stream.read_to_end(&mut got);
        got
    });
    assert!(hand(dir.path(), &show, SEND_WAIT).is_err());
    assert!(
        heard.join().unwrap().is_empty(),
        "neither the key nor the path went to the other program"
    );
}

#[test]
fn no_file_or_an_editor_that_never_answers_fails_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let show = show_in(&dir);
    assert!(hand(dir.path(), &show, SEND_WAIT).is_err(), "no file");
    let _listener = Listener::start(dir.path()).unwrap();
    let started = Instant::now();
    assert!(hand(dir.path(), &show, Duration::from_millis(500)).is_err());
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn the_file_goes_with_its_listener_unless_a_later_lumap_wrote_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(FILE);
    drop(Listener::start(dir.path()).unwrap());
    assert!(!file.exists(), "a lumap ending cleanly leaves no file");
    let first = Listener::start(dir.path()).unwrap();
    let second = Listener::start(dir.path()).unwrap();
    drop(first);
    assert!(file.is_file(), "the later lumap's file stays");
    let show = show_in(&dir);
    let sent = second_start(dir.path(), &show);
    asked_within(&second, SEND_WAIT)
        .unwrap()
        .reply(Answer::Opened);
    assert_eq!(sent.join().unwrap(), Ok(Answer::Opened));
}
