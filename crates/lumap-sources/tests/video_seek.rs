//! Seeking a real film: needs `ffmpeg` on the path (`LUMAP_REQUIRE_FFMPEG=1` makes its
//! absence a failure).
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use lumap_core::project::Playback;
use lumap_sources::video::{Tools, VideoSource};
use lumap_sources::FrameSource;
use std::process::Command;
use std::time::{Duration, Instant};

/// A paused film sent to a moment shows that very frame, and stays on it.
#[test]
fn a_paused_film_sent_to_a_moment_shows_that_frame() {
    let tools = Tools::from_env();
    if !tools.available() {
        assert!(
            std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
        );
        eprintln!("skipping: ffmpeg not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("count.mp4");
    // Every frame a flat grey that says which frame it is.
    let status = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("color=black:size=64x36:rate=10:duration=3,geq=lum='16+N*7':cb=128:cr=128")
        .args(["-pix_fmt", "yuv420p", "-g", "12"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(status.success());
    let paused = Playback {
        paused: true,
        ..Playback::default()
    };
    let mut v = VideoSource::open(tools, &clip, paused).unwrap();
    // Waits until the frame shown is the one at the playhead, and says which it is.
    let shown = |v: &mut VideoSource, t: f64| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let at = (v.position() * 10.0).round() as u8;
            if let Some(f) = v.frame(t) {
                // Frame n is lit 16 + 7n in video levels: 7n * 255 / 219 in full range.
                let seen = (f64::from(f.pixel(32, 18)[0]) * 219.0 / 255.0 / 7.0).round();
                if seen as u8 == at {
                    return at;
                }
            }
            assert!(Instant::now() < deadline, "no frame at {at}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    assert_eq!(shown(&mut v, 0.0), 0);
    assert_eq!(v.seek(1.75), Some(1.7));
    assert_eq!(shown(&mut v, 1.0), 17);
    // Paused, it stays there however the clock runs.
    assert_eq!(shown(&mut v, 5.0), 17);
    assert_eq!(v.playhead(), Some((1.7, v.info().duration)));
    // Past the end it goes to the last frame; before the start, to the first.
    let last = v.seek(99.0).unwrap();
    assert!((last - 2.9).abs() < 0.11, "{last}");
    assert_eq!(v.seek(-3.0), Some(0.0));
}
