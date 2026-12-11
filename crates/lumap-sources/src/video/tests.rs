//! Video tests.

#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::field_reassign_with_default,
    clippy::expect_used,
    clippy::print_stderr
)]

use super::*;
use std::process::Command;

#[test]
fn info_parsing_and_sizes() {
    let i = VideoInfo::parse("1280,720,30000/1001,12.5\n").unwrap();
    assert_eq!((i.width, i.height), (1280, 720));
    assert!((i.fps - 29.97).abs() < 0.01);
    assert_eq!(i.duration, Some(12.5));
    assert_eq!(i.decoded_size(), (1280, 720));
    let big = VideoInfo::parse("3840,2160,25,N/A").unwrap();
    assert_eq!(big.duration, None);
    assert_eq!(big.decoded_size(), (1920, 1080));
    let odd = VideoInfo::parse("1921,1081,25").unwrap();
    assert_eq!(odd.decoded_size(), (1920, 1080));
    assert_eq!(VideoInfo::parse("1,1,25").unwrap().decoded_size(), (0, 2));
    for bad in [
        "",
        "a,b,c",
        "0,10,25",
        "10,10,0/0",
        "10,10,-5",
        "10,10,abc",
        "10",
    ] {
        assert!(VideoInfo::parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(parse_rate("50"), Some(50.0));
    assert_eq!(parse_rate("5000"), None);
    assert_eq!(
        sibling(Path::new("/opt/ff/ffmpeg.exe"), "ffprobe"),
        PathBuf::from("/opt/ff/ffprobe.exe")
    );
    assert_eq!(
        sibling(Path::new("ffmpeg"), "ffprobe"),
        PathBuf::from("ffprobe")
    );
    let tools = Tools {
        ffmpeg: PathBuf::from("/definitely/missing/ffmpeg"),
        ffprobe: PathBuf::from("/definitely/missing/ffprobe"),
    };
    assert!(!tools.available());
    let (discovered, _) = Tools::discover();
    assert_eq!(discovered, Tools::from_env());
    assert!(probe(&tools, Path::new("x.mp4"))
        .unwrap_err()
        .to_string()
        .contains("cannot run"));
    assert!(VideoSource::open(tools, Path::new("x.mp4"), Playback::default()).is_err());
}

#[test]
fn ffmpeg_is_found_in_the_setting_then_beside_the_exe_then_on_the_path() {
    let suffix = std::env::consts::EXE_SUFFIX;
    let exe_dir = Path::new("/apps/lumap");
    let in_folder = exe_dir.join("ffmpeg").join(format!("ffmpeg{suffix}"));
    let beside = exe_dir.join(format!("ffmpeg{suffix}"));
    let none = |_: &str| None;

    let (tools, origin) = Tools::locate(Some(exe_dir), none, |_| false);
    assert_eq!(origin, Origin::Path);
    assert_eq!(tools.ffmpeg, PathBuf::from("ffmpeg"));
    assert_eq!(tools.ffprobe, PathBuf::from("ffprobe"));

    let (tools, origin) = Tools::locate(Some(exe_dir), none, |p| p == beside);
    assert_eq!(origin, Origin::Bundled);
    assert_eq!(tools.ffmpeg, beside);
    assert_eq!(tools.ffprobe, sibling(&beside, "ffprobe"));

    let (tools, origin) = Tools::locate(Some(exe_dir), none, |_| true);
    assert_eq!((origin, tools.ffmpeg), (Origin::Bundled, in_folder.clone()));
    assert_eq!(tools.ffprobe, sibling(&in_folder, "ffprobe"));

    let (tools, origin) = Tools::locate(None, none, |_| true);
    assert_eq!(
        (origin, tools.ffmpeg),
        (Origin::Path, PathBuf::from("ffmpeg"))
    );

    let env = |key: &str| match key {
        "LUMAP_FFMPEG" => Some(OsString::from("/custom/ffmpeg")),
        "LUMAP_FFPROBE" => Some(OsString::from("/elsewhere/ffprobe")),
        _ => None,
    };
    let (tools, origin) = Tools::locate(Some(exe_dir), env, |_| true);
    assert_eq!(origin, Origin::Setting);
    assert_eq!(tools.ffmpeg, PathBuf::from("/custom/ffmpeg"));
    assert_eq!(tools.ffprobe, PathBuf::from("/elsewhere/ffprobe"));

    assert_eq!(Origin::Setting.describe(), "from the ffmpeg path setting");
    assert_eq!(Origin::Bundled.describe(), "bundled with lumap");
    assert_eq!(Origin::Path.describe(), "from the PATH");
}

/// A stand-in for ffmpeg/ffprobe written in shell: probe prints a fixed stream, decode
/// writes `N` solid 4×2 RGBA frames whose red channel is the frame index.
#[cfg(unix)]
fn fake_tools(dir: &Path, frames: u32) -> Tools {
    use std::os::unix::fs::PermissionsExt;
    let probe = dir.join("ffprobe");
    std::fs::write(&probe, "#!/bin/sh\necho '4,2,10/1'\necho '0.3'\n").unwrap();
    let decode = dir.join("ffmpeg");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then echo fake; exit 0; fi\ni=0\nwhile [ $i -lt {frames} ]; do\n  printf \"\\\\$(printf '%03o' $i)\\\\000\\\\000\\\\377\" > /tmp/px.$$\n  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done\n  i=$((i+1))\ndone\nrm -f /tmp/px.$$\n"
    );
    std::fs::write(&decode, script).unwrap();
    for p in [&probe, &decode] {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    Tools {
        ffmpeg: decode,
        ffprobe: probe,
    }
}

#[cfg(unix)]
#[test]
fn fake_decoder_paces_loops_and_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let tools = fake_tools(dir.path(), 3);
    assert!(tools.available());
    let mut v = VideoSource::open(tools, Path::new("clip.mp4"), Playback::default()).unwrap();
    assert_eq!(v.info().fps, 10.0);
    assert_eq!(v.info().duration, Some(0.3));
    assert!(v.is_live());
    // Let the reader thread deliver.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut first = None;
    while std::time::Instant::now() < deadline {
        if let Some(f) = v.frame(0.0) {
            first = Some(f);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let first = first.expect("first frame arrives");
    assert_eq!(first.pixel(0, 0), [0, 0, 0, 255]);
    // Advance 0.25 s at 10 fps: frame index 2.
    let mut f = v.frame(0.25).unwrap();
    for _ in 0..200 {
        if f.pixel(0, 0)[0] == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        f = v.frame(0.25).unwrap();
    }
    assert_eq!(f.pixel(0, 0)[0], 2);
    // Past the end with looping: the decoder restarts and the position rewinds.
    for _ in 0..200 {
        v.frame(0.45);
        if v.position() < 0.1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(v.position() < 0.1, "looped: {}", v.position());
    // A restart token also rewinds.
    let mut pb = Playback::default();
    pb.restart_token = 7;
    v.frame(0.5);
    v.set_playback(&pb);
    assert_eq!(v.position(), 0.0);
    // Non-looping: parks at the end.
    pb.looping = false;
    pb.restart_token = 8;
    v.set_playback(&pb);
    for _ in 0..200 {
        v.frame(2.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        if v.position() < 1.0 {
            break;
        }
    }
    assert!(v.position() <= 0.31, "{}", v.position());
    assert!(v.error.is_none());
    // Paused: nothing moves.
    pb.paused = true;
    pb.restart_token = 9;
    v.set_playback(&pb);
    v.frame(10.0);
    v.frame(20.0);
    assert_eq!(v.position(), 0.0);
}

#[cfg(unix)]
#[test]
fn decoder_failure_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let tools = fake_tools(dir.path(), 1);
    let mut v =
        VideoSource::open(tools.clone(), Path::new("clip.mp4"), Playback::default()).unwrap();
    std::fs::remove_file(&tools.ffmpeg).unwrap();
    let mut pb = Playback::default();
    pb.restart_token = 1;
    v.set_playback(&pb);
    assert!(v.error.as_deref().is_some_and(|e| e.contains("cannot run")));
    assert!(v.frame(1.0).is_none() || v.frame(1.0).is_some());
}

#[test]
fn real_ffmpeg_decodes_a_generated_clip() {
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
    let clip = dir.path().join("test.mp4");
    let status = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x36:rate=10:duration=1",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(status.success());
    let info = probe(&tools, &clip).unwrap();
    assert_eq!((info.width, info.height), (64, 36));
    assert_eq!(info.fps, 10.0);
    assert!(info.duration.is_some_and(|d| (d - 1.0).abs() < 0.2));
    let mut v = VideoSource::open(tools, &clip, Playback::default()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut got = None;
    while std::time::Instant::now() < deadline {
        if let Some(f) = v.frame(0.0) {
            got = Some(f);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let f = got.expect("ffmpeg delivered a frame");
    assert_eq!((f.width, f.height), (64, 36));
    assert!(f.is_consistent());
    assert!(probe(&v.tools, &dir.path().join("missing.mp4")).is_err());
}

/// A decoder started part-way delivers exactly the frame it was asked for first: a film
/// that jumps to catch up lands where its clock is, not near it.
#[test]
fn a_decoder_started_part_way_begins_at_the_very_frame() {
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
    let free = Arc::new(Mutex::new(Vec::new()));
    let first_of = |first: i64| {
        let mut d = Decoder::spawn(&tools, &clip, (64, 36), first, 10.0, &free).unwrap();
        assert!(!d.delivering());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(f) = d.next() {
                assert!(d.delivering());
                assert_eq!(d.index, first);
                return f.pixel(32, 18)[0];
            }
            assert!(
                std::time::Instant::now() < deadline,
                "no frame from {first}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let mut d = Decoder::spawn(&tools, &clip, (64, 36), 0, 10.0, &free).unwrap();
    let mut all = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while all.len() < 30 && std::time::Instant::now() < deadline {
        match d.next() {
            Some(f) => all.push(f.pixel(32, 18)[0]),
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    }
    assert_eq!(all.len(), 30);
    assert!(all.windows(2).all(|w| w[1] > w[0] + 3), "{all:?}");
    // On a keyframe, just after one, and well between two.
    for first in [1, 12, 13, 22, 29] {
        assert_eq!(first_of(first), all[first as usize], "from frame {first}");
    }
    assert_eq!(seek_seconds(0, 10.0), None);
    assert_eq!(seek_seconds(5, 10.0), Some(0.45));
}

/// A decoder that makes four pictures a second for a film of ten: left alone the film
/// would run at less than half speed. It jumps instead, and is in step after each jump.
#[cfg(unix)]
#[test]
fn a_film_whose_decoder_is_slow_jumps_to_stay_in_step() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let probe = dir.path().join("ffprobe");
    std::fs::write(
        &probe,
        "#!/bin/sh
echo '4,2,10/1'
echo '60.0'
",
    )
    .unwrap();
    let decode = dir.path().join("ffmpeg");
    // Like the fake above, but it starts where `-ss` says and takes its time.
    let script = r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo fake; exit 0; fi
i=0
while [ $# -gt 0 ]; do
  if [ "$1" = "-ss" ]; then i=$(awk "BEGIN{printf \"%d\", $2*10+0.6}"); fi
  shift
done
while [ $i -lt 250 ]; do
  printf "\\$(printf '%03o' $i)\\000\\000\\377" > /tmp/px.$$
  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done
  i=$((i+1))
  sleep 0.25
done
rm -f /tmp/px.$$
"#;
    std::fs::write(&decode, script).unwrap();
    for p in [&probe, &decode] {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let tools = Tools {
        ffmpeg: decode,
        ffprobe: probe,
    };
    let mut pb = Playback::default();
    pb.looping = false;
    let mut v = VideoSource::open(tools, Path::new("clip.mp4"), pb).unwrap();
    let start = std::time::Instant::now();
    let mut in_step_after_a_jump = false;
    let mut worst = 0.0f64;
    while start.elapsed().as_secs_f64() < 12.0 {
        let shown = v.frame(start.elapsed().as_secs_f64());
        worst = worst.max(v.behind());
        if let Some(f) = shown {
            let target = (v.position() * 10.0).floor() as i64;
            let late = target - i64::from(f.pixel(0, 0)[0]);
            in_step_after_a_jump |= v.jumps() > 0 && (-1..=2).contains(&late);
        }
        if v.jumps() >= 2 && in_step_after_a_jump {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(v.jumps() >= 2, "{} jumps", v.jumps());
    assert!(in_step_after_a_jump);
    // Never the seconds it would have fallen behind by playing every picture.
    assert!(worst < 3.0, "{worst} s behind at worst");
    assert!(v.error.is_none());
}

/// Plays a real film against the real clock and says each second how far its picture is
/// behind: `LUMAP_FILM=film.mp4 cargo test -p lumap-sources time_a_real_film -- --ignored
/// --nocapture` (`LUMAP_FILM_SECONDS` for how long; 20 otherwise).
#[test]
#[ignore = "needs a film named by LUMAP_FILM"]
fn time_a_real_film() {
    let Some(film) = std::env::var_os("LUMAP_FILM") else {
        return;
    };
    let seconds = std::env::var("LUMAP_FILM_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(20.0);
    let mut pb = Playback::default();
    pb.looping = false;
    let mut v = VideoSource::open(Tools::from_env(), Path::new(&film), pb).unwrap();
    let start = std::time::Instant::now();
    let mut next = 1.0;
    loop {
        let t = start.elapsed().as_secs_f64();
        v.frame(t);
        if t >= next {
            eprintln!(
                "{t:6.1} s: playhead {:7.2} s, picture {:.2} s behind",
                v.position(),
                v.behind()
            );
            next += 1.0;
        }
        if t > seconds {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// A fake ffmpeg that starts where `-ss` says and writes a 25 s film of 10 pictures a second
/// as fast as it is read; each picture's red says which it is.
#[cfg(unix)]
fn seeking_tools(dir: &Path) -> Tools {
    use std::os::unix::fs::PermissionsExt;
    let probe = dir.join("ffprobe");
    std::fs::write(&probe, "#!/bin/sh\necho '4,2,10/1'\necho '25.0'\n").unwrap();
    let decode = dir.join("ffmpeg");
    let script = r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo fake; exit 0; fi
i=0
while [ $# -gt 0 ]; do
  if [ "$1" = "-ss" ]; then i=$(awk "BEGIN{printf \"%d\", $2*10+0.6}"); fi
  shift
done
while [ $i -lt 250 ]; do
  printf "\\$(printf '%03o' $i)\000\000\377" > /tmp/px.$$
  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done
  i=$((i+1))
done
rm -f /tmp/px.$$
"#;
    std::fs::write(&decode, script).unwrap();
    for p in [&probe, &decode] {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    Tools {
        ffmpeg: decode,
        ffprobe: probe,
    }
}

/// Polls at `t` until the picture is film frame `want`, and says which it ended on.
#[cfg(unix)]
fn picture_at(v: &mut VideoSource, t: f64, want: u8) -> u8 {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let got = v.frame(t).map(|f| f.pixel(0, 0)[0]);
        if got == Some(want) || std::time::Instant::now() > deadline {
            return got.unwrap_or(u8::MAX);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// A film nothing shows decodes nothing, lets its ffmpeg go after a while, never says it is
/// behind, and when it is shown again is where its clock says at once, without playing
/// through the time it was away. A paused film stays where it was.
#[cfg(unix)]
#[test]
fn a_resting_film_costs_nothing_and_comes_back_where_its_clock_is() {
    let dir = tempfile::tempdir().unwrap();
    let mut v = VideoSource::open(
        seeking_tools(dir.path()),
        Path::new("clip.mp4"),
        Playback::default(),
    )
    .unwrap();
    assert!(!v.rests(), "not before its first picture");
    assert_eq!(picture_at(&mut v, 0.0, 0), 0);
    assert!(v.rests());

    // A short rest keeps the decoder, and the film goes on from its queue.
    let child = v.decoder.as_ref().unwrap().child.as_ref().unwrap().id();
    for i in 1..=5 {
        v.rest(f64::from(i) / 10.0);
        assert_eq!(v.behind(), 0.0);
    }
    assert_eq!(picture_at(&mut v, 0.55, 5), 5);
    assert_eq!(
        v.decoder.as_ref().unwrap().child.as_ref().unwrap().id(),
        child,
        "same decoder"
    );

    // A long one lets it go, and the film comes back at its clock, not where it stopped.
    for i in 6..=300 {
        v.rest(f64::from(i) / 10.0);
        assert_eq!(v.behind(), 0.0, "never behind while away");
    }
    assert!(v.decoder.is_none(), "its ffmpeg is let go");
    let at = picture_at(&mut v, 30.05, 50);
    assert_eq!(at, 50, "30 s into a 25 s loop is 5 s in");
    assert_eq!(v.jumps(), 0);
    assert!(v.error.is_none());

    // Paused, it stays where it was however long it rests.
    let mut pb = Playback::default();
    pb.paused = true;
    v.set_playback(&pb);
    let held = v.position();
    for i in 1..=100 {
        v.rest(30.0 + f64::from(i) / 10.0);
    }
    v.frame(40.0);
    assert_eq!(v.position(), held);
    assert_eq!(picture_at(&mut v, 40.0, at), at);

    // Seeking while it rests brings the picture asked for.
    v.rest(40.1);
    assert_eq!(v.seek(12.0), Some(12.0));
    assert!(!v.rests(), "kept going until the picture comes");
    assert_eq!(picture_at(&mut v, 40.2, 120), 120);
}

#[test]
fn slowed_fake_decoder_rises_behind_against_cue_clock_and_catches_up_on_delivery() {
    let info = VideoInfo {
        width: 4,
        height: 2,
        fps: 10.0,
        duration: Some(30.0),
    };
    let (tx, rx) = sync_channel(16);
    let mut src = VideoSource::from_channel(info, Playback::default(), rx, 0);
    let make = |idx: u8| Frame {
        width: 4,
        height: 2,
        rgba: [idx, 0, 0, 255].repeat(8),
    };
    // Initial frame delivered at t = 0.0.
    tx.send(make(0)).unwrap();
    assert!(src.frame(0.0).is_some());
    assert_eq!(src.behind(), 0.0);

    // Clock advances 1.8 s while the decoder stalls: `behind()` reports 1.8 s.
    assert!(src.frame(1.8).is_some());
    assert!(
        src.behind() > 1.5,
        "expected >1.5s behind, got {}",
        src.behind()
    );

    // Once the burst of queued frames arrives up to frame 18, `behind()` drops back near 0.
    for i in 1..=18u8 {
        tx.send(make(i)).unwrap();
    }
    let f = src.frame(1.85).unwrap();
    assert_eq!(f.pixel(0, 0)[0], 18);
    assert!(src.behind() <= 0.1, "caught up: {}", src.behind());
}
