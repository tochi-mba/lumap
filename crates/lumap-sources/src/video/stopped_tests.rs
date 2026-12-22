//! Films that give no picture, or stop in the middle.

use super::*;

/// A film played once whose decoder ends without a picture says so; before, it stayed
/// "starting" for ever and a show in step with it waited.
#[test]
fn a_film_played_once_that_never_gives_a_picture_is_said() {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Frame>(1);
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
