//! Tests of how films look and of films that stop: colours without tags, HDR, transparency,
//! trying again, and the first picture. The clips are made here, a few pictures each.

use super::*;
use std::process::Command;
use std::time::{Duration, Instant};

/// The ffmpeg to test with, or `None` when there is none and that is allowed.
fn tools() -> Option<Tools> {
    let tools = Tools::from_env();
    if tools.available() {
        return Some(tools);
    }
    assert!(
        std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
        "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
    );
    eprintln!("skipping: ffmpeg not available");
    None
}

/// Runs ffmpeg with `args`; false when it says no.
fn ffmpeg(tools: &Tools, args: &[&str], out: &Path) -> bool {
    Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-nostdin"])
        .args(args)
        .arg(out)
        .status()
        .unwrap()
        .success()
}

/// The first picture of a film, read the way a show does.
fn first_picture(tools: &Tools, film: &Path) -> Arc<Frame> {
    let mut v = VideoSource::open(tools.clone(), film, Playback::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(f) = v.frame(0.0) {
            return f;
        }
        assert!(Instant::now() < deadline, "no picture: {:?}", v.error);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A film of `w` by `h` pixels, all one colour given as its bytes in `pix_fmt` (4:2:0), kept
/// without loss. What ffmpeg is not told about its colours the film does not say.
fn flat_film(
    tools: &Tools,
    out: &Path,
    (w, h): (usize, usize),
    pix_fmt: &str,
    [y, u, v]: [&[u8]; 3],
    says: &[&str],
) {
    let raw = out.with_extension("raw");
    let one = [y.repeat(w * h), u.repeat(w * h / 4), v.repeat(w * h / 4)].concat();
    std::fs::write(&raw, one.repeat(3)).unwrap();
    let size = format!("{w}x{h}");
    let raw = raw.to_str().unwrap();
    let mut args = vec![
        "-f", "rawvideo", "-pix_fmt", pix_fmt, "-s", &size, "-r", "10",
    ];
    args.extend(says);
    args.extend(["-i", raw, "-c:v", "ffv1"]);
    args.extend(says);
    assert!(ffmpeg(tools, &args, out));
}

fn info(stream: &str) -> VideoInfo {
    VideoInfo::parse_probe(&format!(
        r#"{{"streams":[{{"avg_frame_rate":"25/1",{stream}}}],"format":{{}}}}"#
    ))
    .unwrap()
}

#[test]
fn a_film_that_names_no_colours_is_read_as_bt709_when_it_is_high_definition() {
    let untagged = |stream: &str| info(stream).untagged_hd;
    assert!(untagged(r#""width":1280,"height":720"#));
    assert!(untagged(
        r#""width":1920,"height":1080,"color_space":"unknown""#
    ));
    assert!(untagged(r#""width":1280,"height":536"#), "cinema shape");
    assert!(!untagged(r#""width":720,"height":576"#), "a DVD's size");
    assert!(!untagged(
        r#""width":1920,"height":1080,"color_space":"smpte170m""#
    ));
    assert!(!untagged(
        r#""width":1920,"height":1080,"color_primaries":"bt2020""#
    ));
    // An upright phone film counts by its size as coded.
    let phone = info(r#""width":1280,"height":720,"side_data_list":[{"rotation":-90}]"#);
    assert!(phone.untagged_hd && (phone.width, phone.height) == (720, 1280));

    let missing = Tools {
        ffmpeg: "/definitely/missing/ffmpeg".into(),
        ffprobe: "/definitely/missing/ffprobe".into(),
    };
    let chain = |i: &VideoInfo| colour::filter_chain(&missing, i, (1280, 720));
    assert_eq!(
        chain(&info(r#""width":1280,"height":720"#)),
        "fps=25/1,scale=1280:720:in_color_matrix=bt709"
    );
    assert_eq!(
        chain(&info(
            r#""width":1280,"height":720,"color_space":"bt470bg""#
        )),
        "fps=25/1,scale=1280:720"
    );
    // Without the HDR filters an HDR film is shown as it always was, and that is said.
    let hdr = info(r#""width":1280,"height":720,"color_transfer":"smpte2084""#);
    assert_eq!(chain(&hdr), "fps=25/1,scale=1280:720");
    assert!(colour::warning(&missing, Path::new("x"), &hdr).is_some());
}

#[test]
fn real_ffmpeg_shows_an_untagged_hd_red_as_it_was_made() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("untagged.mkv");
    // 230,30,30 in BT.709 video levels.
    flat_film(
        &tools,
        &film,
        (1280, 720),
        "yuv420p",
        [&[78], &[108], &[216]],
        &[],
    );
    assert!(probe(&tools, &film).unwrap().untagged_hd);
    let got = first_picture(&tools, &film).pixel(640, 360);
    // Read as BT.601 it is about 211,7,31.
    for (got, want) in got.iter().zip([230, 30, 30, 255u8]) {
        assert!(got.abs_diff(want) <= 4, "{got} for {want}");
    }
}

#[test]
fn real_ffmpeg_shows_hdr_white_near_full_white() {
    let Some(tools) = tools() else { return };
    if !tools.supports_tonemap() {
        eprintln!("skipping: this ffmpeg has no zscale or tonemap");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("hdr.mkv");
    let says = [
        "-color_trc",
        "smpte2084",
        "-color_primaries",
        "bt2020",
        "-colorspace",
        "bt2020nc",
        "-color_range",
        "tv",
    ];
    // White at 203 candela is 0.5807 of the PQ signal: 64 + 876 * 0.5807 = 573 of 1023.
    let (y, grey) = (573u16.to_le_bytes(), 512u16.to_le_bytes());
    flat_film(
        &tools,
        &film,
        (64, 36),
        "yuv420p10le",
        [&y, &grey, &grey],
        &says,
    );
    assert!(probe(&tools, &film).unwrap().hdr.is_some());
    let got = first_picture(&tools, &film).pixel(32, 18);
    // It was 194 before.
    for v in &got[..3] {
        assert!((238..=252).contains(v), "{got:?}");
    }
}

/// Builds a 10-bit TV-range BT.2020 FFV1 clip of side-by-side neutral grey stripes (`steps`)
/// and returns its first decoded picture.
fn ramp_film(tools: &Tools, out: &Path, steps: &[u16], says: &[&str]) -> Arc<Frame> {
    let cell = 16usize;
    let w = steps.len() * cell;
    let h = 16usize;
    let mut y_plane = Vec::with_capacity(w * h * 2);
    for _ in 0..h {
        for &y in steps {
            let le = y.to_le_bytes();
            for _ in 0..cell {
                y_plane.extend_from_slice(&le);
            }
        }
    }
    let chroma = 512u16.to_le_bytes().repeat((w * h) / 2);
    let raw = out.with_extension("raw");
    let frame = [y_plane, chroma].concat();
    std::fs::write(&raw, frame.repeat(3)).unwrap();
    let size = format!("{w}x{h}");
    let raw_str = raw.to_str().unwrap();
    let mut args = vec![
        "-f",
        "rawvideo",
        "-pix_fmt",
        "yuv420p10le",
        "-s",
        &size,
        "-r",
        "10",
    ];
    args.extend(says);
    args.extend(["-i", raw_str, "-c:v", "ffv1"]);
    args.extend(says);
    assert!(ffmpeg(tools, &args, out));
    assert!(probe(tools, out).unwrap().hdr.is_some());
    first_picture(tools, out)
}

fn sample_grey_ramp(frame: &Frame, steps: usize) -> Vec<u8> {
    (0..steps)
        .map(|i| {
            let x = i64::try_from(i * 16 + 8).unwrap();
            let px = frame.pixel(x, 8);
            assert!(
                px[0].abs_diff(px[1]) <= 1 && px[1].abs_diff(px[2]) <= 1,
                "step {i} not neutral grey: {px:?}"
            );
            px[0]
        })
        .collect()
}

#[test]
fn real_ffmpeg_maps_pq_grey_ramp_with_dark_shadows_bright_white_and_highlight_rolloff() {
    let Some(tools) = tools() else { return };
    if !tools.supports_tonemap() {
        eprintln!("skipping: this ffmpeg has no zscale or tonemap");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("pq_ramp.mkv");
    // 10-bit TV-range PQ (SMPTE ST 2084) codes for:
    // 0, 0.5, 5, 100, 162, 203 (BT.2408 diffuse white), 300, 400, 1000 nits.
    let steps = [64u16, 167, 281, 509, 552, 573, 609, 636, 723];
    let says = [
        "-color_trc",
        "smpte2084",
        "-color_primaries",
        "bt2020",
        "-colorspace",
        "bt2020nc",
        "-color_range",
        "tv",
    ];
    let frame = ramp_film(&tools, &film, &steps, &says);
    let got = sample_grey_ramp(&frame, steps.len());
    assert!(got[0] <= 2, "black lifted: {got:?}");
    assert!((10..=35).contains(&got[1]), "0.5 nit shadow: {got:?}");
    assert!((40..=70).contains(&got[2]), "5 nit shadow: {got:?}");
    assert!((175..=205).contains(&got[3]), "100 nit midtone: {got:?}");
    assert!((220..=242).contains(&got[4]), "162 nit knee: {got:?}");
    // Diffuse white (203 nits) was 194 with npl=100/hable; lands near SDR white now.
    assert!((238..=252).contains(&got[5]), "203 nit white: {got:?}");
    // Highlights above 203 nits roll off smoothly instead of hard-clipping at diffuse white.
    assert!(
        got[6] > got[5] && got[6] <= 254,
        "300 nit roll-off: {got:?}"
    );
    assert!(
        got[7] >= got[6] && got[7] <= 254,
        "400 nit roll-off: {got:?}"
    );
    assert!(got[8] >= got[7], "1000 nit highlight: {got:?}");
    assert!(
        got.windows(2).all(|w| w[1] >= w[0]),
        "non-monotonic: {got:?}"
    );
}

#[test]
fn real_ffmpeg_maps_hlg_grey_ramp_with_dark_shadows_bright_white_and_highlight_rolloff() {
    let Some(tools) = tools() else { return };
    if !tools.supports_tonemap() {
        eprintln!("skipping: this ffmpeg has no zscale or tonemap");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("hlg_ramp.mkv");
    // 10-bit TV-range HLG (ARIB STD-B67) codes for:
    // 0%, 10%, 25%, 50%, 75% (BT.2408 203 nit diffuse white), 85%, 100% (1000 nits).
    let steps = [64u16, 152, 283, 502, 721, 809, 940];
    let says = [
        "-color_trc",
        "arib-std-b67",
        "-color_primaries",
        "bt2020",
        "-colorspace",
        "bt2020nc",
        "-color_range",
        "tv",
    ];
    let frame = ramp_film(&tools, &film, &steps, &says);
    let got = sample_grey_ramp(&frame, steps.len());
    assert!(got[0] <= 2, "black lifted: {got:?}");
    assert!((15..=45).contains(&got[1]), "10% shadow: {got:?}");
    assert!((55..=90).contains(&got[2]), "25% low mid: {got:?}");
    assert!((125..=165).contains(&got[3]), "50% mid: {got:?}");
    // Diffuse white (75% HLG / 203 nits) was 194 with npl=100/hable; matches PQ now.
    assert!((238..=252).contains(&got[4]), "75% HLG white: {got:?}");
    assert!(got[5] > got[4] && got[5] <= 254, "85% roll-off: {got:?}");
    assert!(got[6] >= got[5], "100% highlight: {got:?}");
    assert!(
        got.windows(2).all(|w| w[1] >= w[0]),
        "non-monotonic: {got:?}"
    );
}

#[test]
fn a_see_through_webm_is_told_from_an_ordinary_one() {
    let clear = |codec: &str, mode: &str| {
        info(&format!(
            r#""width":64,"height":36,"codec_name":"{codec}","tags":{{"ALPHA_MODE":"{mode}"}}"#
        ))
        .clear_vpx
    };
    assert_eq!(clear("vp9", "1"), Some(ClearVpx::Vp9));
    assert_eq!(clear("vp8", "1"), Some(ClearVpx::Vp8));
    assert_eq!(clear("vp9", "0"), None);
    assert_eq!(clear("h264", "1"), None);
    assert_eq!(ClearVpx::Vp9.decoder(), "libvpx-vp9");
    let list =
        " V....D libvpx  libvpx VP8 (codec vp8)\n V..... libvpx-vp9  libvpx VP9 (codec vp9)\n";
    assert!(probe::decoders_include_vpx(list));
    assert!(!probe::decoders_include_vpx(" VFS..D vp9  Google VP9\n"));
    // Without that decoder the film plays as it always did, and a sentence says what is lost.
    let missing = Tools {
        ffmpeg: "/definitely/missing/ffmpeg-vpx".into(),
        ffprobe: "/definitely/missing/ffprobe-vpx".into(),
    };
    let film = info(r#""width":64,"height":36,"codec_name":"vp9","tags":{"alpha_mode":"1"}"#);
    assert_eq!(colour::decoder(&missing, &film), None);
    let said = colour::warning(&missing, Path::new("x"), &film).unwrap();
    assert!(said.contains("see-through"), "{said}");
}

#[test]
fn real_ffmpeg_keeps_a_vp9_film_see_through() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("clear.webm");
    // Clear on the left, solid on the right.
    let source = "color=red:size=128x64:rate=10:duration=0.5,format=yuva420p,\
                  geq=lum='lum(X,Y)':cb='cb(X,Y)':cr='cr(X,Y)':a='if(lt(X,64),0,255)'";
    let args = [
        "-f",
        "lavfi",
        "-i",
        source,
        "-c:v",
        "libvpx-vp9",
        "-b:v",
        "1M",
    ];
    if !tools.supports_clear_vpx() || !ffmpeg(&tools, &args, &film) {
        eprintln!("skipping: this ffmpeg has no libvpx");
        return;
    }
    assert_eq!(probe(&tools, &film).unwrap().clear_vpx, Some(ClearVpx::Vp9));
    let f = first_picture(&tools, &film);
    assert!(f.pixel(20, 32)[3] < 10, "{:?}", f.pixel(20, 32));
    assert!(f.pixel(108, 32)[3] > 245, "{:?}", f.pixel(108, 32));
}

/// A 20 second film of 10 pictures a second, each a grey that says which it is.
fn counting_film(tools: &Tools, out: &Path) {
    let source = "color=black:size=64x36:rate=10:duration=20,geq=lum='16+N':cb=128:cr=128";
    let args = ["-f", "lavfi", "-i", source, "-c:v", "ffv1", "-g", "10"];
    assert!(ffmpeg(tools, &args, out));
}

/// Which picture of [`counting_film`] this is, to within one.
fn count(f: &Frame) -> i64 {
    (f64::from(f.pixel(32, 18)[0]) * 219.0 / 255.0).round() as i64
}

/// Polls at the clock time `t` until `done`.
fn poll(v: &mut VideoSource, t: f64, what: &str, done: impl Fn(&VideoSource) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        v.frame(t);
        if done(v) {
            return;
        }
        assert!(Instant::now() < deadline, "{what} (at {t}): {:?}", v.error);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn shows(v: &VideoSource, picture: i64) -> bool {
    v.current
        .as_ref()
        .is_some_and(|f| (count(f) - picture).abs() <= 1)
}

fn end_decoder(v: &mut VideoSource) {
    let child = v.decoder.as_mut().unwrap().child.as_mut().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_film_whose_decoder_died_or_file_went_away_comes_back_on_its_clock() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (film, away) = (dir.path().join("count.mkv"), dir.path().join("away.mkv"));
    counting_film(&tools, &film);
    let mut v = VideoSource::open(tools, &film, Playback::default()).unwrap();
    poll(&mut v, 0.0, "it starts", |v| shows(v, 0));
    poll(&mut v, 1.0, "it plays", |v| shows(v, 10));

    // Its decoder is ended from outside: the last picture stays, and it says so.
    end_decoder(&mut v);
    poll(&mut v, 4.0, "it is seen to stop", |v| v.error.is_some());
    let held = Arc::clone(v.current.as_ref().unwrap());
    assert!((10..=30).contains(&count(&held)));
    assert!(v.error.as_deref().unwrap().contains("stopped playing"));
    assert!(Arc::ptr_eq(&v.frame(5.9).unwrap(), &held));
    assert!(v.decoder.is_none(), "not before two seconds");
    v.frame(6.0);
    assert!(v.decoder.is_some(), "then it is tried");
    assert!(v.error.is_some(), "and said until it plays");
    poll(&mut v, 6.05, "it comes back where its clock is", |v| {
        shows(v, 60)
    });
    assert!(v.error.is_none());

    // Now the file goes too. The second stop so soon is tried after four seconds, in vain.
    end_decoder(&mut v);
    std::fs::rename(&film, &away).unwrap();
    poll(&mut v, 8.0, "it is seen to stop", |v| v.error.is_some());
    assert!(v.error.as_deref().unwrap().contains("not there any more"));
    let held = Arc::clone(v.current.as_ref().unwrap());
    v.frame(11.9);
    assert!(v.decoder.is_none());
    poll(&mut v, 12.0, "the try fails", |v| v.decoder.is_none());
    assert!(Arc::ptr_eq(v.current.as_ref().unwrap(), &held));
    // Back again: eight seconds after that try it plays, one time round its 20 seconds later.
    std::fs::rename(&away, &film).unwrap();
    v.frame(19.9);
    assert!(v.decoder.is_none(), "not before eight seconds");
    v.frame(20.0);
    assert!(v.decoder.is_some());
    poll(&mut v, 20.55, "it comes back", |v| shows(v, 5));
    assert!(v.error.is_none() && v.buffer_error().is_none());
}

#[test]
fn a_film_that_was_not_there_when_the_show_opened_plays_when_it_comes() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("later.mkv");
    let mut v = VideoSource::open_background(tools.clone(), &film, Playback::default());
    poll(&mut v, 0.0, "it says it is not there", |v| {
        v.buffer_error().is_some()
    });
    assert!(matches!(v.standby(), Some(Standby::Retrying(_))));
    counting_film(&tools, &film);
    v.frame(1.9);
    assert!(!v.is_probing(), "not before two seconds");
    v.frame(2.0);
    assert!(v.is_probing());
    assert!(matches!(v.standby(), Some(Standby::Retrying(_))));
    poll(&mut v, 2.55, "it plays from where its clock is", |v| {
        shows(v, 25)
    });
    assert!(v.buffer_error().is_none() && v.standby().is_none());
}

/// A film that was just added has its first picture ready the moment it is handed over, and
/// starts with it however long that took, instead of skipping what the clock ran past.
#[test]
fn a_film_that_was_just_added_starts_with_its_first_picture() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("count.mkv");
    counting_film(&tools, &film);
    let mut v = VideoSource::open_background(tools, &film, Playback::default());
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut t = 0.0;
    loop {
        let picture = v.frame(t);
        if !v.is_probing() {
            let picture = picture.expect("the picture is there at once");
            assert!(count(&picture) <= 1, "picture {}", count(&picture));
            break;
        }
        assert!(picture.is_none());
        assert!(Instant::now() < deadline, "it never opened");
        std::thread::sleep(Duration::from_millis(5));
        t += 0.02;
    }
}

/// A film that does not loop stays on its last picture and is not taken for one that stopped.
#[test]
fn a_film_that_played_to_its_end_is_not_tried_again() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let film = dir.path().join("count.mkv");
    counting_film(&tools, &film);
    let once = Playback {
        looping: false,
        ..Playback::default()
    };
    let mut v = VideoSource::open(tools, &film, once).unwrap();
    v.frame(0.0);
    v.seek(19.0);
    poll(&mut v, 0.1, "it is near its end", |v| shows(v, 190));
    poll(&mut v, 3.0, "it ends", |v| {
        v.decoder
            .as_ref()
            .is_some_and(|d| d.end == Some(again::End::Played))
    });
    for i in 0..100 {
        v.frame(3.0 + f64::from(i));
    }
    assert!(shows(&v, 199) && v.error.is_none() && v.decoder.is_some());
}

#[test]
fn cut_short_margin_and_message_are_honest_without_false_alarms() {
    use cut_short::{
        detect_cut_short, format_duration_clock, EndCheckInput, EndReason, LiveWallBehavior,
        CUT_SHORT_ICON,
    };
    let check = |ended, total, reason, looping| {
        detect_cut_short(EndCheckInput {
            decoded_end_secs: ended,
            probed_duration_secs: total,
            fps: 10.0,
            reason,
            looping,
        })
    };
    assert!(
        check(10.0, 10.5, EndReason::ReachedEof, false).is_none(),
        "audio tail"
    );
    assert!(
        check(2.5, 3.0, EndReason::ReachedEof, false).is_none(),
        "short film rounding"
    );
    assert!(
        check(218.0, 220.0, EndReason::ReachedEof, false).is_none(),
        "within 2% margin"
    );
    assert!(
        check(72.0, 220.0, EndReason::StoppedByTrim, false).is_none(),
        "trim exempt"
    );
    assert!(
        check(72.0, 220.0, EndReason::StoppedByCue, false).is_none(),
        "cue exempt"
    );
    assert!(
        check(72.0, 220.0, EndReason::StoppedByUser, false).is_none(),
        "user stop exempt"
    );
    assert!(check(f64::NAN, 10.0, EndReason::ReachedEof, false).is_none());
    assert!(check(1.0, 0.0, EndReason::ReachedEof, false).is_none());

    let sample = check(72.0, 220.0, EndReason::ReachedEof, false).unwrap();
    assert_eq!(
        sample.message,
        "This film ends at 1:12 of 3:40: the file looks cut off. Copy it again."
    );
    assert_eq!(sample.icon, CUT_SHORT_ICON);
    assert_eq!(sample.live_wall, LiveWallBehavior::KeepLastFrame);
    assert!(!sample.show_on_wall);
    let looping_sample = check(72.0, 220.0, EndReason::ReachedEof, true).unwrap();
    assert_eq!(looping_sample.live_wall, LiveWallBehavior::Loop);
    assert!(!looping_sample.show_on_wall);
    assert_eq!(format_duration_clock(3661.0), "1:01:01");

    // Clean end at 2.0 s of 10.0 s reports cut short while keeping the last frame.
    let dir = tempfile::tempdir().unwrap();
    let existing = dir.path().join("short.mp4");
    std::fs::write(&existing, b"stub").unwrap();
    let (tx, rx) = sync_channel(24);
    for _ in 0..20 {
        tx.send(Frame::solid(4, 4, [80, 90, 100, 255])).unwrap();
    }
    drop(tx);
    let info = VideoInfo::new(4, 4, 10.0, Some(10.0));
    let once = Playback {
        looping: false,
        ..Playback::default()
    };
    let mut v = VideoSource::from_channel(info, once, rx, 0);
    v.path = existing.clone();
    assert!(v.frame(0.0).is_some());
    assert!(v.frame(2.5).is_some());
    assert_eq!(
        v.buffer_error(),
        Some("This film ends at 0:02 of 0:10: the file looks cut off. Copy it again.")
    );
    let notice = v.cut_short_notice().unwrap();
    assert_eq!(notice.icon, CUT_SHORT_ICON);
    assert!(!notice.show_on_wall);
    assert!(v.current.is_some());

    // Clean end at 9.5 s of 10.0 s stays silent.
    let (tx, rx) = sync_channel(100);
    for _ in 0..95 {
        tx.send(Frame::solid(4, 4, [80, 90, 100, 255])).unwrap();
    }
    drop(tx);
    let mut whole = VideoSource::from_channel(info, once, rx, 0);
    whole.path = existing;
    assert!(whole.frame(0.0).is_some());
    assert!(whole.frame(10.0).is_some());
    assert_eq!(whole.buffer_error(), None);
    assert!(whole.cut_short_notice().is_none());
}

#[test]
fn real_ffmpeg_truncated_film_reports_trouble_and_whole_film_stays_silent() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let whole_path = dir.path().join("count.mkv");
    counting_film(&tools, &whole_path);
    let once = Playback {
        looping: false,
        ..Playback::default()
    };
    let mut whole = VideoSource::open(tools.clone(), &whole_path, once).unwrap();
    whole.frame(0.0);
    whole.seek(19.0);
    poll(&mut whole, 0.1, "near end", |v| shows(v, 190));
    poll(&mut whole, 3.0, "whole film ends", |v| {
        v.decoder
            .as_ref()
            .is_some_and(|d| d.end == Some(again::End::Played))
    });
    assert_eq!(whole.buffer_error(), None);

    // Cut the MKV in half so it ends well before its probed 20 s length.
    let bytes = std::fs::read(&whole_path).unwrap();
    let cut_path = dir.path().join("cut.mkv");
    std::fs::write(&cut_path, &bytes[..bytes.len() / 2]).unwrap();
    let mut cut = VideoSource::open(tools, &cut_path, once).unwrap();
    poll(&mut cut, 0.0, "cut starts", |v| v.current.is_some());
    poll(&mut cut, 25.0, "cut ends early", |v| {
        v.buffer_error().is_some()
    });
    let msg = cut.buffer_error().unwrap();
    assert!(
        msg.contains("the file looks cut off") || msg.contains("stopped playing"),
        "unexpected error for truncated film: {msg}"
    );
}
