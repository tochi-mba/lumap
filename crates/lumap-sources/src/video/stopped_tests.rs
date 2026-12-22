//! Films that give no picture, stop in the middle, or end too soon because their file was cut off.

use super::*;

/// A film played once whose decoder ends without a picture says so; before, it stayed
/// "starting" for ever and a show in step with it waited.
#[test]
fn a_film_played_once_that_never_gives_a_picture_is_said() {
    let (tx, rx) = sync_channel::<Frame>(1);
    drop(tx);
    let mut once = Playback::default();
    once.looping = false;
    let info = VideoInfo::new(2, 2, 10.0, Some(5.0));
    let mut v = VideoSource::from_channel(info, once, rx, 0);
    assert!(v.frame(0.0).is_none());
    assert!(v
        .buffer_error()
        .is_some_and(|e| e.contains("without delivering")));
    assert!(!v.is_buffering());
}

/// A film played to its end is not a failure, however it ended; one whose ffmpeg fails in the
/// middle is, and holds its last picture.
#[cfg(unix)]
#[test]
fn a_film_that_stops_in_the_middle_is_said_and_holds_its_last_picture() {
    use std::os::unix::fs::PermissionsExt;
    let mut once = Playback::default();
    once.looping = false;
    for (length, stopped) in [("5.0", true), ("0.3", false)] {
        let dir = tempfile::tempdir().unwrap();
        let tools = fake_tools(dir.path(), 3);
        let script = std::fs::read_to_string(&tools.ffmpeg).unwrap();
        std::fs::write(&tools.ffmpeg, script + "exit 1\n").unwrap();
        std::fs::write(
            &tools.ffprobe,
            format!("#!/bin/sh\necho '4,2,10/1'\necho '{length}'\n"),
        )
        .unwrap();
        for p in [&tools.ffmpeg, &tools.ffprobe] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut v = VideoSource::open(tools, Path::new("clip.mp4"), once).unwrap();
        assert_eq!(picture_at(&mut v, 0.0, 0), 0);
        assert_eq!(picture_at(&mut v, 0.25, 2), 2);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while v.buffer_error().is_none() && std::time::Instant::now() < deadline {
            v.frame(2.0);
            std::thread::sleep(std::time::Duration::from_millis(5));
            if !stopped && v.decoder.as_ref().is_some_and(|d| d.ended) {
                // Its ffmpeg has had time to be seen to fail, and it is still no failure.
                std::thread::sleep(std::time::Duration::from_millis(100));
                v.frame(2.0);
                break;
            }
        }
        assert_eq!(v.buffer_error().is_some(), stopped, "{length}");
        assert_eq!(v.frame(3.0).unwrap().pixel(0, 0)[0], 2, "it stays up");
    }
}

/// The ffmpeg of this machine; `None` when it has none and need not.
fn real_tools() -> Option<Tools> {
    let tools = Tools::from_env();
    let there = tools.available();
    assert!(
        there || std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
        "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
    );
    there.then_some(tools)
}

/// Makes a film of ten pictures a second at `path`, `seconds` long.
fn make(tools: &Tools, path: &Path, seconds: u32, more: &[&str]) {
    let status = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!("testsrc=size=64x36:rate=10:duration={seconds}"))
        .args(more)
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success(), "{}", path.display());
}

/// Says how long it is at its start, so that what is left of it still plays.
const LENGTH_FIRST: [&str; 6] = [
    "-c:v",
    "mjpeg",
    "-pix_fmt",
    "yuvj420p",
    "-movflags",
    "+faststart",
];

fn once() -> Playback {
    let mut once = Playback::default();
    once.looping = false;
    once
}

/// Polls `v` far past its end until its ffmpeg has been seen to end.
fn play_out(v: &mut VideoSource) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    v.frame(0.0);
    loop {
        v.frame(60.0);
        let d = v.decoder.as_mut().unwrap();
        if d.ended && d.ended_well().is_some() {
            v.frame(60.0);
            return;
        }
        assert!(std::time::Instant::now() < deadline, "it never ended");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// A copy that stopped, and one whose room was set aside and never filled: ffmpeg ends both
/// without a fault, and they say where. What there is of them stays up.
#[test]
fn a_film_whose_file_was_cut_off_says_where_it_ends() {
    let Some(tools) = real_tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let whole = dir.path().join("whole.mov");
    make(&tools, &whole, 4, &LENGTH_FIRST);
    let bytes = std::fs::read(&whole).unwrap();
    let left = bytes.len() * 6 / 10;
    let mut unfilled = bytes[..left].to_vec();
    unfilled.resize(bytes.len(), 0);
    for (name, file) in [("cut.mov", &bytes[..left]), ("unfilled.mov", &unfilled[..])] {
        let clip = dir.path().join(name);
        std::fs::write(&clip, file).unwrap();
        let mut v = VideoSource::open(tools.clone(), &clip, once()).unwrap();
        play_out(&mut v);
        assert_eq!(
            v.cut_short(),
            Some("This film ends at 0:02 of 0:04: the file looks cut off. Copy it again."),
            "{name}"
        );
        assert_eq!(
            v.buffer_error(),
            None,
            "{name}: it is shown as far as it goes"
        );
        assert!(v.frame(61.0).is_some(), "{name}: its last picture stays");
    }
}

#[test]
fn whole_films_of_several_kinds_say_nothing_when_they_end() {
    let Some(tools) = real_tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let mpeg4 = ["-c:v", "mpeg4"];
    // The length such a file gives is that of its sound, which goes on after the picture.
    let sound = [
        "-f",
        "lavfi",
        "-i",
        "sine=duration=6",
        "-c:v",
        "mpeg4",
        "-c:a",
        "aac",
    ];
    let films: [(&str, &[&str]); 5] = [
        ("whole.mov", &LENGTH_FIRST),
        ("whole.mp4", &mpeg4),
        ("whole.avi", &mpeg4),
        ("long-sound.mp4", &sound),
        ("long-sound.mkv", &sound),
    ];
    for (name, how) in films {
        let clip = dir.path().join(name);
        make(&tools, &clip, 2, how);
        let mut v = VideoSource::open(tools.clone(), &clip, once()).unwrap();
        play_out(&mut v);
        assert_eq!(v.cut_short(), None, "{name}");
        assert_eq!(v.buffer_error(), None, "{name}");
    }
}

/// ffmpeg goes back to the start of a looping film by itself, so its end is never seen: the
/// file says it. Copied again and restarted, it says nothing more.
#[test]
fn a_looping_film_whose_file_was_cut_off_says_so_until_it_is_copied_again() {
    let Some(tools) = real_tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("clip.mov");
    make(&tools, &clip, 4, &LENGTH_FIRST);
    let whole = std::fs::read(&clip).unwrap();
    std::fs::write(&clip, &whole[..whole.len() * 6 / 10]).unwrap();
    let mut v = VideoSource::open(tools, &clip, Playback::default()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let start = |v: &mut VideoSource| {
        while v.started.is_some() {
            assert!(std::time::Instant::now() < deadline, "no picture");
            v.frame(0.0);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    start(&mut v);
    assert_eq!(v.cut_short(), Some(CUT_OFF));
    assert_eq!(v.buffer_error(), None);

    std::fs::write(&clip, &whole).unwrap();
    let mut again = Playback::default();
    again.restart_token = 1;
    v.set_playback(&again);
    start(&mut v);
    assert_eq!(v.cut_short(), None);
}

/// The words come through the content thread, and the film is not in trouble: it plays.
#[test]
fn a_show_hears_of_a_film_whose_file_was_cut_off() {
    use lumap_core::project::{Project, Source, SourceKind};
    let Some(tools) = real_tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("clip.mov");
    make(&tools, &clip, 4, &LENGTH_FIRST);
    let whole = std::fs::read(&clip).unwrap();
    std::fs::write(&clip, &whole[..whole.len() * 6 / 10]).unwrap();
    let mut project = Project::default();
    project.sources.push(Source {
        id: "clip".into(),
        kind: SourceKind::Video {
            path: "clip.mov".into(),
            playback: Playback::default(),
        },
    });
    let (mut set, errors) = crate::SourceSet::open(&project, dir.path());
    assert!(errors.is_empty(), "{errors:?}");
    set.enable_content_thread();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while set.cut_short("clip").is_none() {
        assert!(std::time::Instant::now() < deadline, "it never said so");
        set.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(set.cut_short("clip").as_deref(), Some(CUT_OFF));
    assert_eq!(set.trouble("clip"), None);
    set.remove("clip");
    assert_eq!(set.cut_short("clip"), None);
}
