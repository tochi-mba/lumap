//! The recipe, the stand-ins, a stand-in ffmpeg on Unix and the real one where there is one.

#![allow(clippy::unwrap_used, clippy::print_stderr)]

use super::*;

const GPL: &str = "Encoders:\n V..... = Video\n A..... = Audio\n ------\n \
    V....D libx264              libx264 H.264 / AVC / MPEG-4 AVC (codec h264)\n \
    V....D libopenh264          OpenH264 H.264 (codec h264)\n \
    V....D h264_mf              H264 via MediaFoundation (codec h264)\n \
    V.S..D mpeg4                MPEG-4 part 2\n \
    A....D aac                  AAC (Advanced Audio Coding)\n";
const LGPL: &str = " V....D libopenh264          OpenH264 H.264 (codec h264)\n \
    V....D h264_mf              H264 via MediaFoundation (codec h264)\n \
    V....D h264_nvenc           NVIDIA NVENC H.264 encoder (codec h264)\n \
    V.S..D mpeg4                MPEG-4 part 2\n";

#[test]
fn the_best_encoder_a_build_lists_comes_first() {
    assert_eq!(Codec::offered(GPL), Codec::ALL.to_vec());
    assert_eq!(
        Codec::offered(LGPL),
        vec![Codec::OpenH264, Codec::MediaFoundation, Codec::Mpeg4]
    );
    assert_eq!(
        Codec::offered(" V.S..D mpeg4      MPEG-4 part 2\n"),
        vec![Codec::Mpeg4]
    );
    // An audio encoder of the same name, a header and an empty listing offer nothing.
    assert!(Codec::offered(" A....D mpeg4   not video\n V..... = Video\n").is_empty());
    assert!(Codec::offered("").is_empty());
}

#[test]
fn recordings_are_even_and_no_larger_than_full_hd() {
    assert_eq!(fit((1280, 720)), (1280, 720));
    assert_eq!(fit((1281, 721)), (1280, 720));
    assert_eq!(fit((3840, 2160)), (1920, 1080));
    assert_eq!(fit((4000, 1000)), (1920, 480));
    assert_eq!(fit((1080, 1920)), (606, 1080));
    assert_eq!(fit((1, 1)), (2, 2));
    assert_eq!(fit((0, 0)), (2, 2));
}

fn words(args: &[OsString]) -> Vec<String> {
    args.iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_recording_is_fragmented_flushed_and_described() {
    let out = Path::new("shows/recordings/a show - take 01.recording.mp4");
    let args = words(&encode_args(Codec::OpenH264, (1280, 720), "a show", out));
    let has = |pair: [&str; 2]| args.windows(2).any(|w| w == pair);
    assert!(has(["-video_size", "1280x720"]) && has(["-framerate", "30"]));
    assert!(has(["-pix_fmt", "rgba"]) && has(["-i", "-"]));
    assert!(has(["-c:v", "libopenh264"]) && has(["-b:v", "8000k"]));
    assert!(has(["-flush_packets", "1"]) && has(["-g", "60"]));
    // A keyframe on every second, where a beat cut may cut.
    assert!(has(["-force_key_frames", "expr:gte(t,n_forced*1)"]));
    assert!(has(["-metadata", "title=a show"]) && has(["-f", "mp4"]));
    assert!(args.iter().any(|a| a.contains("frag_keyframe")));
    assert_eq!(args.last().unwrap(), &out.to_string_lossy());
    // Each encoder is asked for quality its own way, and a bit rate grows with the picture.
    let own = |codec, size| words(&encode_args(codec, size, "t", out)).join(" ");
    assert!(own(Codec::X264, (1280, 720)).contains("-preset veryfast -crf 21"));
    assert!(own(Codec::Mpeg4, (1280, 720)).contains("-q:v 4"));
    assert!(own(Codec::MediaFoundation, (1920, 1080)).contains("-b:v 16000k -bsf:v h264_"));
    assert!(own(Codec::OpenH264, (320, 240)).contains("-b:v 1500k"));
    // Tidying copies the pictures and keeps nothing else of the recipe.
    let tidy = words(&tidy_args(out, Path::new("done.mp4"))).join(" ");
    assert!(tidy.contains("-c copy") && tidy.contains("+faststart") && tidy.ends_with("done.mp4"));
    assert!(words(&trial_args(Codec::Mpeg4))
        .join(" ")
        .ends_with("-f null -"));
}

#[test]
fn the_usual_reasons_are_said_in_plain_words() {
    assert_eq!(
        plain("av_interleaved_write_frame(): No space left on device"),
        "the disk is full"
    );
    assert!(plain("out.mp4: Permission denied").contains("not allowed"));
    assert!(plain("x: No such file or directory").contains("folder is gone"));
    assert_eq!(plain("Unknown encoder"), "Unknown encoder");
}

#[test]
fn fake_recordings_note_frames_and_fail_on_request() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let part = dir.path().join("a.recording.mp4");
    let frame = Frame::solid(4, 2, [9, 8, 7, 255]);
    // Refused, then started; a wrong-sized picture is an error, a right one is noted.
    fake.refuse(1);
    assert!(fake.start((4, 2), "t", &part).is_err());
    let mut sink = fake.start((4, 2), "t", &part).unwrap();
    assert!(sink.write(&Frame::solid(2, 2, [0; 4])).is_err());
    sink.write(&frame).unwrap();
    sink.write(&frame).unwrap();
    assert_eq!((fake.frames(), fake.starts()), (2, vec![part.clone()]));
    assert_eq!(fake.written()[0].first, [9, 8, 7, 255]);
    sink.finish(Duration::from_secs(1)).unwrap();
    assert_eq!(std::fs::metadata(&part).unwrap().len(), 2);
    // Tidying copies the part file, unless it is told to fail.
    let done = dir.path().join("a.mp4");
    fake.tidy(&part, &done).unwrap();
    assert!(done.is_file());
    fake.tidy_fails(true);
    assert!(fake.tidy(&part, &done).is_err());
    // A doomed recording fails after its frames, saying the disk is full.
    fake.doom(1, 1);
    let mut sink = fake.start((4, 2), "t", &part).unwrap();
    sink.write(&frame).unwrap();
    assert_eq!(sink.write(&frame).unwrap_err(), "the disk is full");
    // A stalled one blocks until it is killed.
    let mut sink = fake.start((4, 2), "t", &part).unwrap();
    let killer = sink.killer();
    fake.stall(true);
    let writer = std::thread::spawn(move || sink.write(&Frame::solid(4, 2, [0; 4])));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!writer.is_finished());
    killer.kill();
    killer.kill();
    assert!(writer.join().unwrap().is_err());
    assert_eq!((fake.kills(), fake.finished()), (1, 1));
    // A folder that is not there cannot be recorded into.
    fake.stall(false);
    assert!(fake
        .start(
            (4, 2),
            "t",
            &dir.path().join("gone").join("b.recording.mp4")
        )
        .is_err());
}

/// A stand-in ffmpeg: lists `listing` as its encoders, "encodes" by copying stdin to the
/// output file, and tidies by copying the file. `encode` is the shell line that takes the
/// frames (`$last` is the output path).
#[cfg(unix)]
fn fake_tools(dir: &Path, listing: &str, trial: &str, encode: &str) -> Tools {
    use std::os::unix::fs::PermissionsExt;
    let ffmpeg = dir.join("ffmpeg");
    let script = format!(
        "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\ncase \" $* \" in\n  \
         *\" -encoders \"*) printf '%s\\n' '{listing}'; exit 0;;\n  \
         *\" -c copy \"*) prev=\"\"; for a in \"$@\"; do \
         if [ \"$prev\" = \"-i\" ]; then in=\"$a\"; fi; prev=\"$a\"; done; \
         cp \"$in\" \"$last\"; exit $?;;\n  \
         *\" -f null \"*) {trial};;\n  \
         *) {encode};;\nesac\n"
    );
    std::fs::write(&ffmpeg, script).unwrap();
    std::fs::set_permissions(&ffmpeg, std::fs::Permissions::from_mode(0o755)).unwrap();
    Tools {
        ffprobe: dir.join("ffprobe"),
        ffmpeg,
    }
}

#[cfg(unix)]
#[test]
fn frames_reach_the_encoder_and_the_part_file_is_tidied() {
    let dir = tempfile::tempdir().unwrap();
    let tools = fake_tools(
        dir.path(),
        " V....D mpeg4   MPEG-4 part 2",
        "cat > /dev/null; exit 0",
        "cat > \"$last\"; exit 0",
    );
    let ffmpeg = Ffmpeg::new(tools);
    assert_eq!(ffmpeg.codec().unwrap(), Codec::Mpeg4);
    let part = dir.path().join("take.recording.mp4");
    let mut sink = ffmpeg.start((4, 2), "take", &part).unwrap();
    for v in 0..3 {
        sink.write(&Frame::solid(4, 2, [v, v, v, 255])).unwrap();
    }
    assert!(sink.write(&Frame::solid(2, 2, [0; 4])).is_err());
    sink.finish(Duration::from_secs(10)).unwrap();
    assert_eq!(std::fs::metadata(&part).unwrap().len(), 3 * 4 * 2 * 4);
    let done = dir.path().join("take.mp4");
    ffmpeg.tidy(&part, &done).unwrap();
    assert_eq!(std::fs::read(&done).unwrap(), std::fs::read(&part).unwrap());
    // A part file that is not there cannot be tidied, and leaves nothing behind.
    let other = dir.path().join("other.mp4");
    assert!(ffmpeg
        .tidy(&dir.path().join("none.recording.mp4"), &other)
        .is_err());
    assert!(!other.exists());
}

#[cfg(unix)]
#[test]
fn an_encoder_that_fails_its_trial_is_passed_over_and_a_full_disk_is_said() {
    let dir = tempfile::tempdir().unwrap();
    // Lists two encoders; the first fails on trial (the script sees its name).
    let tools = fake_tools(
        dir.path(),
        " V....D libopenh264  OpenH264\n V....D mpeg4   MPEG-4 part 2",
        "cat > /dev/null; case \" $* \" in *libopenh264*) echo 'Error while opening encoder' >&2; \
         exit 1;; esac; exit 0",
        "head -c 32 > \"$last\"; echo 'av_interleaved_write_frame(): No space left on device' >&2; \
         exit 1",
    );
    let ffmpeg = Ffmpeg::new(tools);
    assert_eq!(ffmpeg.codec().unwrap(), Codec::Mpeg4);
    // The encoder takes one frame and dies of a full disk: the write that meets the closed
    // pipe says so in plain words, and finishing after that is quiet.
    let part = dir.path().join("full.recording.mp4");
    let mut sink = ffmpeg.start((4, 2), "full", &part).unwrap();
    let frame = Frame::solid(4, 2, [5, 5, 5, 255]);
    let mut why = None;
    for _ in 0..20_000 {
        if let Err(e) = sink.write(&frame) {
            why = Some(e);
            break;
        }
    }
    assert_eq!(why.as_deref(), Some("the disk is full"));
    assert!(sink.write(&frame).is_err());
    // No encoder that works: recording says why and does not start.
    let none = tempfile::tempdir().unwrap();
    let broken = Ffmpeg::new(fake_tools(
        none.path(),
        " V....D mpeg4   MPEG-4 part 2",
        "cat > /dev/null; echo 'Error while opening encoder' >&2; exit 1",
        "exit 1",
    ));
    let e = broken.codec().unwrap_err();
    assert!(
        // ffmpeg's own words are for the log, not for whoever pressed Record.
        e.contains("cannot write video")
            && e.contains("ffmpeg stopped with an error")
            && !e.contains("opening encoder"),
        "{e}"
    );
    assert!(broken.start((4, 2), "t", &part).is_err());
    let empty = Ffmpeg::new(fake_tools(none.path(), "", "exit 0", "exit 1"));
    assert!(empty.codec().unwrap_err().contains("no H.264 or MPEG-4"));
    // No ffmpeg at all.
    let missing = Ffmpeg::new(Tools {
        ffmpeg: none.path().join("nothing-here"),
        ffprobe: none.path().join("nothing-there"),
    });
    assert!(missing.codec().unwrap_err().contains("cannot run"));
}

#[cfg(unix)]
#[test]
fn an_encoder_whose_trial_hangs_is_stopped_at_the_limit_and_the_next_is_chosen() {
    let dir = tempfile::tempdir().unwrap();
    // OpenH264's trial hangs without reading a frame (a frame is larger than the pipe, so the
    // writing would wait for ever too); MPEG-4's works.
    let tools = fake_tools(
        dir.path(),
        " V....D libopenh264  OpenH264\n V....D mpeg4   MPEG-4 part 2",
        "case \" $* \" in *libopenh264*) exec sleep 600;; esac; cat > /dev/null; exit 0",
        "cat > \"$last\"; exit 0",
    );
    let ffmpeg = Ffmpeg::new(tools).trying_for(Duration::from_secs(1));
    let started = Instant::now();
    assert_eq!(ffmpeg.codec().unwrap(), Codec::Mpeg4);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(1),
        "the held trial was waited for up to its limit: {took:?}"
    );
    assert!(
        took < Duration::from_secs(15),
        "the held trial was stopped at its limit: {took:?}"
    );
    // The choice is remembered: the hanging encoder is not tried again.
    let again = Instant::now();
    assert_eq!(ffmpeg.codec().unwrap(), Codec::Mpeg4);
    assert!(again.elapsed() < Duration::from_secs(1));
    // With nothing to fall back on, the stop is the reason given.
    let alone = tempfile::tempdir().unwrap();
    let held = Ffmpeg::new(fake_tools(
        alone.path(),
        " V....D libopenh264  OpenH264",
        "exec sleep 600",
        "exit 1",
    ))
    .trying_for(Duration::from_secs(1));
    let why = held.codec().unwrap_err();
    assert!(
        why.contains("trying libopenh264 took longer than 1 s and was stopped"),
        "{why}"
    );
}

#[test]
fn real_ffmpeg_records_what_it_is_given_and_a_killed_recording_still_plays() {
    use crate::video::{probe, VideoSource};
    use crate::FrameSource;
    use lumap_core::project::Playback;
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
    let ffmpeg = Ffmpeg::new(tools.clone());
    let codec = ffmpeg.codec().unwrap();
    eprintln!("recording with {}", codec.name());
    // Two seconds of one colour, finished and tidied.
    let colour = [200, 60, 30, 255];
    let part = dir.path().join(format!("take{PART_SUFFIX}"));
    let mut sink = ffmpeg.start((320, 240), "a test", &part).unwrap();
    let frame = Frame::solid(320, 240, colour);
    for _ in 0..FPS * 2 {
        sink.write(&frame).unwrap();
    }
    sink.finish(Duration::from_secs(30)).unwrap();
    let done = dir.path().join("take.mp4");
    ffmpeg.tidy(&part, &done).unwrap();
    for file in [&part, &done] {
        let info = probe(&tools, file).unwrap();
        assert_eq!((info.width, info.height), (320, 240));
        assert!((info.fps - f64::from(FPS)).abs() < 0.01, "{}", info.fps);
        assert!(
            info.duration.is_some_and(|d| (d - 2.0).abs() < 0.25),
            "{info:?}"
        );
    }
    // The colour that went in comes out (within what 4:2:0 video keeps of it).
    let mut video = VideoSource::open(tools.clone(), &done, Playback::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let got = loop {
        if let Some(f) = video.frame(0.0) {
            break f;
        }
        assert!(Instant::now() < deadline, "ffmpeg delivered no frame");
        std::thread::sleep(Duration::from_millis(10));
    };
    let px = got.pixel(160, 120);
    for c in 0..3 {
        assert!(px[c].abs_diff(colour[c]) <= 16, "{px:?} for {colour:?}");
    }
    // A recording whose encoder is killed after six seconds still plays, less at most the
    // last fragment, and tidies into an ordinary file.
    let part = dir.path().join(format!("killed{PART_SUFFIX}"));
    let mut sink = ffmpeg.start((320, 240), "killed", &part).unwrap();
    for i in 0..FPS * 6 {
        let v = u8::try_from(i % 200).unwrap();
        sink.write(&Frame::solid(320, 240, [v, 255 - v, v, 255]))
            .unwrap();
    }
    // Encoders keep some frames in hand; give those time to reach the file.
    std::thread::sleep(Duration::from_millis(1500));
    sink.killer().kill();
    assert!(sink.finish(Duration::from_secs(5)).is_err());
    let done = dir.path().join("killed.mp4");
    ffmpeg.tidy(&part, &done).unwrap();
    let info = probe(&tools, &done).unwrap();
    assert!(
        info.duration.is_some_and(|d| d > 1.9 && d < 6.1),
        "{info:?}"
    );
}

#[test]
fn real_ffmpeg_reads_how_bright_each_picture_of_a_film_is() {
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
    let ffmpeg = Ffmpeg::new(tools);
    // A second of a dark wall, then the projectors' flash.
    let part = dir.path().join(format!("flash{PART_SUFFIX}"));
    let mut sink = ffmpeg.start((320, 240), "flash", &part).unwrap();
    for i in 0..FPS * 2 {
        let v = if i < FPS { 20 } else { 230 };
        sink.write(&Frame::solid(320, 240, [v, v, v, 255])).unwrap();
    }
    sink.finish(Duration::from_secs(30)).unwrap();
    let done = dir.path().join("flash.mp4");
    ffmpeg.tidy(&part, &done).unwrap();
    let lumas = ffmpeg.lumas(&done, 2.0).unwrap();
    assert!(lumas.len() >= 55 && lumas.len() <= 61, "{}", lumas.len());
    let at = crate::recorder::multicam::detect_flash_start_frame(&lumas).unwrap();
    assert!(at.abs_diff(FPS as usize) <= 2, "{at}");
    assert!(ffmpeg.lumas(&dir.path().join("none.mp4"), 2.0).is_err());
}

#[test]
fn fake_encoders_read_the_brightness_they_are_given() {
    let dir = tempfile::tempdir().unwrap();
    let done = dir.path().join("flash.mp4");
    std::fs::write(&done, b"film").unwrap();
    // Encoders that cannot read a film say so.
    let fake = FakeEncoders::default();
    assert!(fake.lumas(&done, 2.0).is_err());
    fake.read_lumas(Some(vec![1.0, 2.0]));
    assert_eq!(fake.lumas(&done, 2.0).unwrap(), vec![1.0, 2.0]);
    assert!(fake.lumas(&dir.path().join("none.mp4"), 2.0).is_err());
}
