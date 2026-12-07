//! Camera tests.

use super::parse::explain;

#[test]
fn a_camera_that_will_not_start_is_explained_in_plain_words() {
    // What ffmpeg says for a phone used as a webcam once the phone has locked.
    let locked = [
        "[in#0 @ 0000022eec0d9f40] Error opening input: I/O error / Error opening input",
        "file video=Phone (Windows Virtual Camera). / Error opening input files: I/O error",
    ]
    .join(" ");
    let said = explain(&locked);
    assert!(!said.contains("  "), "one space between words: {said}");
    assert!(
        said.starts_with("it is connected but will not start"),
        "{said}"
    );
    assert!(
        said.contains("unlock it") && said.ends_with("(i/o error)"),
        "{said}"
    );
    assert!(
        explain("Could not run graph (sometimes caused by a device already in use)")
            .contains("another program is using the camera")
    );
    // A camera that has gone.
    let gone = explain("[dshow @ 000001] Could not find video device with name [Phone].");
    assert!(gone.starts_with("it is no longer connected"), "{gone}");
    assert!(explain("/dev/video7: No such file or directory").contains("no longer connected"));
    // Anything else is passed on untouched.
    assert_eq!(
        explain("Unrecognized option 'fps_mode'"),
        "Unrecognized option 'fps_mode'"
    );
    assert_eq!(explain(""), "");
}
