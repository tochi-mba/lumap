//! Content that cannot be shown: nothing on the wall but what was there, the reason for the
//! person, and the picture back by itself. Through [`crate::SourceSet`], the way a show opens
//! its content with a window, and with a clock the test turns by hand.

use super::*;
use crate::live_input::camera::{CameraBackend, FakeCamera};
use crate::SourceSet;
use lumap_core::project::{Project, Source};
use std::time::{Duration, Instant};

fn photo(path: &Path, v: u8) {
    image::RgbaImage::from_pixel(4, 2, image::Rgba([v, v, v, 255]))
        .save(path)
        .unwrap();
}

fn show(kind: SourceKind) -> Project {
    let mut p = Project::default();
    p.sources.push(Source {
        id: "pic".into(),
        kind,
    });
    p
}

fn image(path: &str) -> SourceKind {
    SourceKind::Image { path: path.into() }
}

fn film(path: &str) -> SourceKind {
    SourceKind::Video {
        path: path.into(),
        playback: Playback::default(),
    }
}

/// `project` opened over an empty show the way the app opens one, on the content thread or not.
fn opened(dir: &Path, project: &Project, thread: bool) -> SourceSet {
    let (mut set, _) = SourceSet::open_with(&Project::default(), dir, &camera());
    if thread {
        set.enable_content_thread();
    }
    set.reload_diff(project, dir, &camera());
    set
}

fn camera() -> Arc<dyn CameraBackend> {
    Arc::new(FakeCamera::solid("fake", 4, 4, [0; 4]))
}

/// Polls with a clock that runs a hundred times too fast until `done`, or twenty real seconds.
/// Returns whether it was done.
fn run_until(set: &mut SourceSet, done: impl Fn(&SourceSet) -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(set) {
        if Instant::now() > deadline {
            return false;
        }
        let t = set.time() + 0.5;
        set.poll_at(t);
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

fn grey(set: &SourceSet) -> Option<u8> {
    set.frame("pic").map(|f| f.pixel(0, 0)[0])
}

#[test]
fn a_photo_that_is_not_there_draws_nothing_and_shows_itself_once_it_is() {
    for thread in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut set = opened(dir.path(), &show(image("late.png")), thread);
        assert!(run_until(&mut set, |s| s.trouble("pic").is_some()));
        assert!(
            grey(&set).is_none(),
            "no picture of its own, thread {thread}"
        );
        assert!(set.trouble("pic").unwrap().contains("late.png is missing"));
        assert!(!set.is_buffering("pic"), "nothing waits for it");
        // The drive comes back. Written beside and moved in, so it is whole when it is seen.
        photo(&dir.path().join("whole.png"), 90);
        std::fs::rename(dir.path().join("whole.png"), dir.path().join("late.png")).unwrap();
        assert!(
            run_until(&mut set, |s| grey(s) == Some(90)),
            "it comes back by itself, thread {thread}: {:?}",
            set.trouble("pic")
        );
        assert!(run_until(&mut set, |s| s.trouble("pic").is_none()));
    }
}

#[test]
fn content_changed_to_a_file_that_will_not_open_keeps_the_last_good_picture() {
    for thread in [false, true] {
        for bad in ["nope.png", "junk.png", "https://example.com/a.png"] {
            let dir = tempfile::tempdir().unwrap();
            photo(&dir.path().join("good.png"), 70);
            std::fs::write(dir.path().join("junk.png"), b"not a picture").unwrap();
            let mut set = opened(dir.path(), &show(image("good.png")), thread);
            assert!(run_until(&mut set, |s| grey(s) == Some(70)));
            assert!(set.trouble("pic").is_none());
            set.reload_diff(&show(image(bad)), dir.path(), &camera());
            assert_eq!(grey(&set), Some(70), "{bad}: not even for a frame");
            assert!(run_until(&mut set, |s| s.trouble("pic").is_some()), "{bad}");
            for _ in 0..20 {
                let t = set.time() + 1.0;
                set.poll_at(t);
                assert_eq!(grey(&set), Some(70), "{bad}, thread {thread}");
            }
        }
    }
}

#[test]
fn a_half_copied_photo_is_opened_again_when_the_rest_of_it_has_arrived() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.png");
    photo(&path, 120);
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    let mut set = opened(dir.path(), &show(image("copy.png")), false);
    assert!(run_until(&mut set, |s| s.trouble("pic").is_some()));
    assert!(grey(&set).is_none());
    std::fs::write(&path, &whole).unwrap();
    assert!(run_until(&mut set, |s| grey(s) == Some(120)));
    assert!(set.trouble("pic").is_none());
}

fn busy_jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_fn(160, 120, |x, y| {
        let v = (x * 7 + y * 13 + (x * y) % 31 * 5) % 256;
        image::Rgb([v as u8, (v / 2 + 60) as u8, 255 - v as u8])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&img)
        .unwrap();
    out
}

#[test]
fn a_half_copied_jpeg_waits_for_the_rest_and_opens_when_it_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.jpg");
    let whole = busy_jpeg();
    let first_px = image::load_from_memory(&whole)
        .unwrap()
        .into_rgba8()
        .get_pixel(0, 0)[0];
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    let mut set = opened(dir.path(), &show(image("copy.jpg")), false);
    assert!(run_until(&mut set, |s| s.trouble("pic").is_some()));
    assert!(grey(&set).is_none(), "no half-grey JPEG on the wall");
    assert!(
        set.trouble("pic")
            .unwrap()
            .contains(crate::sequence::HALF_COPIED),
        "{:?}",
        set.trouble("pic")
    );
    std::fs::write(&path, &whole).unwrap();
    assert!(run_until(&mut set, |s| grey(s) == Some(first_px)));
    assert!(set.trouble("pic").is_none());
}

#[test]
fn a_half_copied_jpeg_that_never_finishes_is_shown_after_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stuck.jpg");
    let whole = busy_jpeg();
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    let mut set = opened(dir.path(), &show(image("stuck.jpg")), false);
    assert!(run_until(&mut set, |s| s.trouble("pic").is_some()));
    assert!(grey(&set).is_none());
    assert!(set
        .trouble("pic")
        .unwrap()
        .contains(crate::sequence::HALF_COPIED));
    // Advance the clock past SAME_FILE (60 s) without touching the file: half a photo shows.
    let started = set.time();
    let mut shown = false;
    for _ in 0..200 {
        let t = set.time() + 1.0;
        set.poll_at(t);
        std::thread::sleep(Duration::from_millis(5));
        if set.frame("pic").is_some() {
            shown = true;
            break;
        }
    }
    assert!(shown, "still hidden: {:?}", set.trouble("pic"));
    assert!(
        set.time() - started >= SAME_FILE,
        "shown too early: {:.1}s",
        set.time() - started
    );
    assert!(run_until(&mut set, |s| s.trouble("pic").is_none()));
}

#[test]
fn a_film_with_no_ffmpeg_draws_nothing_and_nothing_waits_for_it() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("clip.mp4"), b"a film").unwrap();
    let (mut set, _) = SourceSet::open_with(&Project::default(), dir.path(), &camera());
    set.use_video_tools(video::Tools {
        ffmpeg: PathBuf::from("/definitely/missing/ffmpeg"),
        ffprobe: PathBuf::from("/definitely/missing/ffprobe"),
    });
    set.reload_diff(&show(film("clip.mp4")), dir.path(), &camera());
    assert!(run_until(&mut set, |s| s.trouble("pic").is_some()));
    assert!(set.trouble("pic").unwrap().contains("cannot run"));
    for _ in 0..200 {
        let t = set.time() + 1.0;
        set.poll_at(t);
        assert!(grey(&set).is_none());
        assert!(
            !set.is_buffering("pic"),
            "a show in step with its films would stop for it"
        );
        assert!(set.trouble("pic").is_some());
    }
}

/// Gives a picture whose grey is `grey`, or none, and fails with `why`.
struct Fake {
    grey: Option<u8>,
    why: Option<&'static str>,
}

impl FrameSource for Fake {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.grey
            .map(|v| Arc::new(Frame::solid(1, 1, [v, v, v, 255])))
    }
    fn buffer_error(&self) -> Option<&str> {
        self.why
    }
}

fn mending(path: &Path, source: Fake) -> Mending {
    let opener = Opener {
        id: "pic".into(),
        path: path.to_path_buf(),
        tools: None,
        hold: None,
    };
    Mending::new(Box::new(source), image("a.png"), opener)
}

/// Asks at `t` until the look under way has answered.
fn look(m: &mut Mending, t: f64) {
    let deadline = Instant::now() + Duration::from_secs(20);
    m.frame(t);
    while m.trouble.as_ref().is_some_and(|x| x.looking.is_some()) {
        assert!(Instant::now() < deadline, "the look never answered");
        std::thread::sleep(Duration::from_millis(1));
        m.frame(t);
    }
}

#[test]
fn the_very_file_that_would_not_open_is_left_alone_for_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    std::fs::write(&path, b"junk").unwrap();
    let mut m = mending(
        &path,
        Fake {
            grey: None,
            why: Some("broken"),
        },
    );
    for t in 0..59 {
        look(&mut m, f64::from(t));
    }
    assert_eq!(m.tries, 0);
    assert_eq!(m.standby(), Some(Standby::Retrying("broken".into())));
    assert!(m.rests() && !m.is_live(), "the editor may sleep");
    look(&mut m, 70.0);
    assert_eq!(m.tries, 1);
    // A new show starts its clock again: the pauses are counted from there.
    look(&mut m, 0.0);
    assert!(m.trouble.as_ref().unwrap().next_look <= 8.0);
}

#[test]
fn a_file_that_comes_back_while_nothing_shows_it_is_ready_when_it_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    let mut m = mending(
        &path,
        Fake {
            grey: Some(5),
            why: None,
        },
    );
    assert_eq!(m.frame(0.0).unwrap().pixel(0, 0)[0], 5);
    // It stops, with its last picture still up, and its file gone.
    m.source = Box::new(Fake {
        grey: Some(5),
        why: Some("stopped"),
    });
    look(&mut m, 1.0);
    assert_eq!(m.frame(1.0).unwrap().pixel(0, 0)[0], 5, "it stays up");
    assert!(m.buffer_error().unwrap().contains("a.png is missing"));
    photo(&path, 33);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut t = 1.0;
    while m.buffer_error().is_some() {
        assert!(Instant::now() < deadline, "it never came back");
        t += 0.5;
        m.rest(t);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(m.is_live(), "its new picture is still to be fetched");
    assert_eq!(m.frame(t).unwrap().pixel(0, 0)[0], 33);
    assert!(!m.is_live() && m.standby().is_none());
}

#[test]
fn content_that_keeps_breaking_is_not_opened_over_and_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    photo(&path, 33);
    let good = Fake {
        grey: Some(5),
        why: None,
    };
    let mut m = mending(&path, good);
    m.frame(0.0);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut back = 0;
    for t in 1..50 {
        // It opens, gives a picture, and breaks again at once.
        m.source = Box::new(Fake {
            grey: Some(5),
            why: Some("stopped"),
        });
        look(&mut m, f64::from(t));
        while m.trouble.as_ref().is_some_and(|x| x.again.is_some()) {
            assert!(Instant::now() < deadline, "it never answered");
            std::thread::sleep(Duration::from_millis(1));
            m.frame(f64::from(t));
        }
        back += u32::from(m.buffer_error().is_none());
    }
    assert_eq!(
        back, SOON,
        "then it waits as long as a file that never opened"
    );
}
