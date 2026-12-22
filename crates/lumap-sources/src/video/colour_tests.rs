//! Films look as they do in an ordinary player: which colours a film's numbers stand for, HDR
//! brought down to a projector, and see-through parts.
//!
//! Every film is one flat red, `RED`, written losslessly (FFV1) as the numbers that stand for
//! it in that sort of film, so what comes out is known. `NEAR` allows for the rounding to video
//! levels and back, which was 2 at most in these films; the wrong matrix is 15 out, and the wrong
//! range 11.

use super::*;

const RED: [u8; 3] = [200, 40, 40];
const NEAR: u8 = 4;

/// The ffmpeg to test with, or `None` to skip.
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

/// Makes `name` in `dir`: `picture` is ffmpeg's description of it, `how` its codec and tags.
fn film(tools: &Tools, dir: &Path, name: &str, picture: &str, how: &[&str]) -> PathBuf {
    let path = dir.join(name);
    let status = Command::new(&tools.ffmpeg)
        .args([
            "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", picture,
        ])
        .args(how)
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success(), "{name}");
    path
}

/// A flat film of `size` whose every pixel is the numbers `yuv` in the pixel format `format`.
fn flat(size: &str, format: &str, yuv: [u32; 3]) -> String {
    let [y, u, v] = yuv;
    format!(
        "color=black:size={size}:rate=10:duration=0.3,format={format},geq=lum={y}:cb={u}:cr={v}"
    )
}

fn first_picture(v: &mut VideoSource) -> Arc<Frame> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some(f) = v.frame(0.0) {
            return f;
        }
        assert!(v.error.is_none(), "{:?}", v.error);
        assert!(std::time::Instant::now() < deadline, "no picture");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn assert_red(f: &Frame, what: &str) {
    let got = f.pixel(i64::from(f.width / 2), i64::from(f.height / 2));
    let near = RED
        .iter()
        .zip(got)
        .all(|(want, is)| want.abs_diff(is) <= NEAR);
    assert!(near && got[3] == 255, "{what}: {got:?}, not {RED:?}");
}

/// A film that does not say how its colours are written is read the way players read it: by
/// BT.709 when it is larger than a DVD, by BT.601 when not. One that says is believed.
#[test]
fn a_film_that_does_not_say_its_colours_looks_as_in_a_player() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let bt709 = [80, 112, 198];
    let bt601 = [91, 104, 198];
    let cases: [(&str, &str, [u32; 3], &[&str]); 5] = [
        ("hd.mkv", "1280x720", bt709, &[]),
        ("upright.mkv", "406x720", bt709, &[]),
        (
            "full.mkv",
            "1280x720",
            [74, 110, 208],
            &["-color_range", "pc"],
        ),
        ("dvd.mkv", "720x576", bt601, &[]),
        ("said.mkv", "1280x720", bt601, &["-colorspace", "smpte170m"]),
    ];
    for (name, size, yuv, tags) in cases {
        let how = [&["-c:v", "ffv1"][..], tags].concat();
        let path = film(&tools, dir.path(), name, &flat(size, "yuv420p", yuv), &how);
        let mut v = VideoSource::open(tools.clone(), &path, Playback::default()).unwrap();
        assert_red(&first_picture(&mut v), name);
        assert_eq!(v.picture_note(), None, "{name}: nothing was changed");
    }
}

/// A red in an HDR film is the same red, and as light, as in an ordinary film, also when the film does not name everything it should. It says what was
/// done, on the frame loop's side and through the content thread.
#[test]
fn an_hdr_film_keeps_its_light_and_colours_and_says_it_was_brought_down() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    // RED with white at 203 nits, in PQ and BT.2020.
    let picture = flat("64x36", "yuv420p10le", [364, 461, 593]);
    let pq = ["-c:v", "ffv1", "-color_trc", "smpte2084"];
    let all = [
        &pq[..],
        &["-color_primaries", "bt2020", "-colorspace", "bt2020nc"],
    ]
    .concat();
    for (name, how) in [("hdr.mkv", all.as_slice()), ("half-said.mkv", &pq[..])] {
        let path = film(&tools, dir.path(), name, &picture, how);
        let mut v = VideoSource::open(tools.clone(), &path, Playback::default()).unwrap();
        let f = first_picture(&mut v);
        if tools.supports_tonemap() {
            assert_red(&f, name);
            assert_eq!(v.picture_note(), Some(HDR_MAPPED));
        } else {
            // An ffmpeg without the filters still plays it, and it says so.
            assert_eq!(v.picture_note(), Some(HDR_PALE));
        }
    }

    let mut show = lumap_core::project::Project::default();
    show.sources.push(lumap_core::project::Source {
        id: "film".into(),
        kind: lumap_core::project::SourceKind::Video {
            path: "hdr.mkv".into(),
            playback: Playback::default(),
        },
    });
    let (mut set, errors) = crate::SourceSet::open(&show, dir.path());
    assert!(errors.is_empty());
    let said = set.picture_note("film");
    assert!(said.as_deref().is_some_and(|s| s.starts_with("HDR film")));
    set.enable_content_thread();
    for _ in 0..20 {
        set.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(set.picture_note("film"), said);
    assert_eq!(set.picture_note("no such source"), None);
}

/// The clear half of a `WebM` film is clear, and the other half is not.
#[test]
fn a_webm_film_keeps_its_see_through_parts() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let picture = "color=red:size=64x36:rate=10:duration=0.3,format=yuva420p,\
                   geq=lum='p(X,Y)':cb='p(X,Y)':cr='p(X,Y)':a='if(lt(X,32),0,255)'";
    for (name, codec) in [("vp9.webm", "libvpx-vp9"), ("vp8.webm", "libvpx")] {
        if !tools.has_decoder(codec) {
            eprintln!("skipping {name}: this ffmpeg has no {codec}");
            continue;
        }
        let how = ["-c:v", codec, "-auto-alt-ref", "0"];
        let path = film(&tools, dir.path(), name, picture, &how);
        let mut v = VideoSource::open(tools.clone(), &path, Playback::default()).unwrap();
        let f = first_picture(&mut v);
        assert!(f.pixel(8, 18)[3] < 8, "{name}: {:?}", f.pixel(8, 18));
        assert!(f.pixel(56, 18)[3] > 247, "{name}: {:?}", f.pixel(56, 18));
        assert_eq!(v.picture_note(), None);
    }
}

/// An ffmpeg that cannot read the see-through parts still plays the film, and it says so.
#[cfg(unix)]
#[test]
fn a_film_whose_see_through_parts_cannot_be_read_plays_and_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let ffprobe = dir.path().join("ffprobe");
    std::fs::write(
        &ffprobe,
        "#!/bin/sh\necho '{\"streams\":[{\"codec_name\":\"vp9\",\"width\":4,\"height\":2,\"avg_frame_rate\":\"10/1\",\"duration\":\"0.3\",\"tags\":{\"alpha_mode\":\"1\"}}]}'\n",
    )
    .unwrap();
    // `-decoders` lists ffmpeg's own only; asked for another it fails, as ffmpeg does.
    let ffmpeg = dir.path().join("ffmpeg");
    std::fs::write(
        &ffmpeg,
        "#!/bin/sh\nif [ \"$2\" = \"-decoders\" ]; then echo ' VFS..D vp9  Google VP9'; exit 0; fi\ncase \"$*\" in *libvpx*) exit 1;; esac\nhead -c 32 /dev/zero\n",
    )
    .unwrap();
    for p in [&ffprobe, &ffmpeg] {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let film = dir.path().join("clear.webm");
    std::fs::write(&film, b"not really a film").unwrap();
    let mut v = VideoSource::open(Tools { ffmpeg, ffprobe }, &film, Playback::default()).unwrap();
    assert_eq!(v.info().clear_decoder, Some("libvpx-vp9"));
    assert_eq!(first_picture(&mut v).width, 4);
    assert_eq!(v.picture_note(), Some(CLEAR_LOST));
}

/// A film that says its colours is decoded with the very filters it always was: nothing here
/// makes an ordinary film slower.
#[test]
fn an_ordinary_film_is_decoded_as_before() {
    let json = r#"{"streams":[{"codec_name":"h264","width":1280,"height":720,
        "avg_frame_rate":"25/1","color_space":"bt709","tags":{"language":"und"}}]}"#;
    let info = VideoInfo::parse_probe(json).unwrap();
    assert_eq!((info.unsaid_matrix, info.clear_decoder), (None, None));
    let chain = build_filter_chain(&Tools::from_env(), &info, info.decoded_size());
    assert_eq!(chain, "fps=25/1,scale=1280:720");
}
