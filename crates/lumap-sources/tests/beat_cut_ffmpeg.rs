//! A beat cut made by the real ffmpeg: needs `ffmpeg` and `ffprobe` on the path
//! (`LUMAP_REQUIRE_FFMPEG=1` makes their absence a failure).
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use lumap_core::cut_plan::BarEnergy;
use lumap_sources::record::{Ffmpeg, Halt};
use lumap_sources::recorder::beats::{BeatMap, Span};
use lumap_sources::recorder::montage::{self, Choice, Progress, Stage};
use lumap_sources::recorder::takes::{Angle, Take};
use lumap_sources::video::Tools;
use std::process::Command;
use std::sync::Mutex;

/// Six seconds of film with a keyframe on every second, as lumap records, cut to its four loud
/// bars: the pieces are copied, joined, and the cut is four seconds long.
#[test]
fn a_take_is_cut_on_its_loud_bars_by_copying() {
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
    let film = dir.path().join("Dream - take 01.mp4");
    let status = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc=size=64x36:rate=30:duration=6")
        .args(["-c:v", "mpeg4", "-pix_fmt", "yuv420p", "-g", "60"])
        .args(["-force_key_frames", "expr:gte(t,n_forced*1)"])
        .arg(&film)
        .status()
        .unwrap();
    assert!(status.success());
    let take = Take {
        number: 1,
        folder: dir.path().to_path_buf(),
        angles: vec![Angle {
            label: "main".into(),
            file: film,
            wide: true,
            sync: None,
        }],
        cut: None,
        beats: Some(BeatMap {
            spans: vec![Span {
                music: 0.0,
                film: 0.0,
                seconds: 6.0,
            }],
            clips: Vec::new(),
            sound: true,
            seconds: 6.0,
        }),
    };
    let bar = |start: f64, energy: f32| BarEnergy {
        start_secs: start,
        end_secs: start + 1.0,
        energy,
    };
    let score = [
        bar(0.0, 0.9),
        bar(1.0, 0.9),
        bar(2.0, 0.1),
        bar(3.0, 0.9),
        bar(4.0, 0.1),
        bar(5.0, 0.9),
    ];
    let choice = Choice {
        quiet: 0.35,
        leave_out_quiet: true,
    };
    let plan = montage::plan(&take, "Dream", &score, choice).unwrap();
    assert_eq!(plan.pieces.len(), 3);
    let progress = Mutex::new(Progress {
        of: 4,
        pieces: 3,
        ..Progress::default()
    });
    let ffmpeg = Ffmpeg::new(tools.clone());
    let (cut, note) = montage::run(&ffmpeg, &plan, &progress, &Halt::default()).unwrap();
    assert_eq!(note, None);
    assert_eq!(cut, dir.path().join("Dream - take 01 - cut.mp4"));
    assert_eq!(
        progress.lock().unwrap().stage,
        Stage::Done(cut.clone(), None)
    );
    let probe = Command::new(&tools.ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(&cut)
        .output()
        .unwrap();
    let seconds: f64 = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse()
        .unwrap();
    assert!((seconds - 4.0).abs() < 0.25, "{seconds}");
    // The pieces and the half-made cut are gone; the take, the cut and nothing else stay.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
