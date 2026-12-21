//! Listing the cameras has a limit: an ffmpeg that hangs listing devices (a camera driver that
//! does not answer) is stopped after [`crate::video::PROBE_TIMEOUT`], and the camera hub keeps
//! the list it had and says why in a sentence. A stand-in ffmpeg (a shell script), so Unix only.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::ffmpeg::{Api, FfmpegCamera};
use super::CameraBackend;
use crate::camera_hub::CameraHub;
use crate::video::{Tools, PROBE_TIMEOUT};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A stand-in ffmpeg that lists two `DirectShow` cameras, or hangs for half a minute without a
/// word while the file `hang` is in `dir`.
fn lister(dir: &Path) -> Tools {
    use std::os::unix::fs::PermissionsExt;
    let ffmpeg = dir.join("ffmpeg");
    let hang = dir.join("hang");
    let script = format!(
        "#!/bin/sh\nif [ -e '{}' ]; then exec sleep 30; fi\n\
         echo '[dshow @ 0x1] \"Desk webcam\" (video)' >&2\n\
         echo '[dshow @ 0x1] \"Phone cam\" (video)' >&2\n\
         exit 1\n",
        hang.display()
    );
    std::fs::write(&ffmpeg, script).unwrap();
    std::fs::set_permissions(&ffmpeg, std::fs::Permissions::from_mode(0o755)).unwrap();
    Tools {
        ffprobe: dir.join("ffprobe"),
        ffmpeg,
    }
}

/// Asks the hub for its list, as a frame would, until it is no longer looking. Returns how long
/// that took.
fn listed(hub: &mut CameraHub) -> Duration {
    let started = Instant::now();
    loop {
        let _ = hub.devices();
        if !hub.looking() {
            return started.elapsed();
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the list never came"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn names(hub: &mut CameraHub) -> Vec<String> {
    hub.devices().iter().map(|d| d.name.clone()).collect()
}

#[test]
fn a_hung_list_returns_at_the_limit_and_the_hub_keeps_its_last_list() {
    let dir = tempfile::tempdir().unwrap();
    let backend = FfmpegCamera::with_api(lister(dir.path()), Some(Api::Dshow));
    assert_eq!(backend.list_checked().unwrap().len(), 2);
    let mut hub = CameraHub::new(Arc::new(backend));
    listed(&mut hub);
    assert_eq!(names(&mut hub), ["Desk webcam", "Phone cam"]);
    assert_eq!(hub.list_trouble(), None);

    // The driver stops answering: the next list hangs.
    std::fs::write(dir.path().join("hang"), "").unwrap();
    hub.refresh();
    let took = listed(&mut hub);
    assert!(
        took + Duration::from_millis(200) >= PROBE_TIMEOUT,
        "gave up too soon: {took:?}"
    );
    assert!(
        took < PROBE_TIMEOUT + Duration::from_secs(5),
        "waited {took:?}"
    );
    // Not known is not none: the cameras stay listed, and the hub says why.
    assert_eq!(names(&mut hub), ["Desk webcam", "Phone cam"]);
    let trouble = hub.list_trouble().expect("the hub says why").to_string();
    assert!(
        trouble.contains("did not say which cameras") && trouble.contains("timed out"),
        "{trouble}"
    );

    // The driver answers again: the next list clears the sentence.
    std::fs::remove_file(dir.path().join("hang")).unwrap();
    hub.refresh();
    listed(&mut hub);
    assert_eq!(names(&mut hub), ["Desk webcam", "Phone cam"]);
    assert_eq!(hub.list_trouble(), None);
}

#[test]
fn opening_the_first_camera_while_the_list_hangs_says_why() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("hang"), "").unwrap();
    let backend = FfmpegCamera::with_api(lister(dir.path()), Some(Api::Dshow));
    let started = Instant::now();
    let err = backend
        .open("", &super::CaptureSettings::default())
        .err()
        .expect("nothing to open");
    assert!(started.elapsed() < PROBE_TIMEOUT + Duration::from_secs(5));
    assert!(err.to_string().contains("timed out"), "{err}");
}
