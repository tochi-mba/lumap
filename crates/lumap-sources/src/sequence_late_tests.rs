//! A GIF or folder of pictures opened on a thread: through [`crate::SourceSet`], the way a show
//! opens with a window, with the decode held until the test lets it go.

use super::*;
use crate::live_input::camera::{CameraBackend, FakeCamera};
use crate::sequence::Clip;
use crate::{missing_frame, SourceError, SourceSet};
use lumap_core::project::{Project, Source};
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

/// A two-frame 3x3 GIF, grey 10 then grey 200, a fifth of a second each.
fn gif(dir: &Path, name: &str) -> String {
    let file = std::fs::File::create(dir.join(name)).unwrap();
    let mut enc = image::codecs::gif::GifEncoder::new(file);
    for v in [10u8, 200u8] {
        let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([v, v, v, 255]));
        let f = image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(200, 1));
        enc.encode_frame(f).unwrap();
    }
    name.into()
}

fn show(path: &str) -> Project {
    let mut p = Project::default();
    p.sources.push(Source {
        id: "seq".into(),
        kind: SourceKind::Sequence {
            path: path.into(),
            fps: 25.0,
            playback: Playback::default(),
        },
    });
    p
}

/// A hold that keeps each decode waiting until `release` is written (or twenty seconds pass).
fn held_until(release: PathBuf) -> Hold {
    Hold::new(move |_| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !release.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    })
}

/// A set opened the way a show opens with a window: empty, then its content in the background.
fn opened(dir: &Path, project: &Project, hold: Hold) -> (SourceSet, Vec<SourceError>) {
    let cam: Arc<dyn CameraBackend> = Arc::new(FakeCamera::solid("fake", 4, 4, [0; 4]));
    let (mut set, _) = SourceSet::open_with(&Project::default(), dir, &cam);
    set.hold_pictures(hold);
    let errors = set.reload_diff(project, dir, &cam);
    (set, errors)
}

fn poll_until(set: &mut SourceSet, done: impl Fn(&SourceSet) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(set) && Instant::now() < deadline {
        set.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_gif_opens_after_the_show_does_and_its_pictures_arrive_later() {
    let dir = tempfile::tempdir().unwrap();
    let name = gif(dir.path(), "anim.gif");
    let release = dir.path().join("release");
    let (mut set, errors) = opened(dir.path(), &show(&name), held_until(release.clone()));
    assert!(errors.is_empty(), "{errors:?}");
    set.poll();
    // The decode cannot have run: it waits for a file nobody has written yet.
    assert!(set.frame("seq").is_none(), "its surface waits empty");
    assert!(set.is_buffering("seq"), "the GIF is on its way");
    assert!(set.buffer_error("seq").is_none());
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut set, |s| s.frame("seq").is_some());
    let f = set.frame("seq").expect("the GIF arrives");
    assert_eq!((f.width, f.height, f.pixel(0, 0)[0]), (3, 3, 10));
    assert!(!set.is_buffering("seq"));
    assert!(set.buffer_error("seq").is_none());
}

#[test]
fn a_broken_gif_is_said_once_it_fails_with_the_missing_picture() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bad.gif"), b"GIF89a junk").unwrap();
    let release = dir.path().join("release");
    let (mut set, errors) = opened(dir.path(), &show("bad.gif"), held_until(release.clone()));
    assert!(errors.is_empty(), "nothing has failed yet: {errors:?}");
    set.poll();
    assert!(set.buffer_error("seq").is_none());
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut set, |s| s.buffer_error("seq").is_some());
    assert!(set.buffer_error("seq").is_some(), "the failure is said");
    set.poll();
    assert_eq!(**set.frame("seq").unwrap(), missing_frame());
    assert!(!set.is_buffering("seq"));
}

#[test]
fn a_gif_that_is_not_there_is_refused_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let (mut set, errors) = opened(dir.path(), &show("nope.gif"), held_until(release));
    assert_eq!(errors.len(), 1, "said when the show opens");
    set.poll();
    assert_eq!(**set.frame("seq").unwrap(), missing_frame());
}

#[test]
fn a_folder_of_pictures_opens_late_too() {
    let dir = tempfile::tempdir().unwrap();
    let frames = dir.path().join("frames");
    std::fs::create_dir(&frames).unwrap();
    for (i, v) in [30u8, 90].into_iter().enumerate() {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([v, v, v, 255]))
            .save(frames.join(format!("f{i}.png")))
            .unwrap();
    }
    let release = dir.path().join("release");
    let (mut set, errors) = opened(dir.path(), &show("frames"), held_until(release.clone()));
    assert!(errors.is_empty(), "{errors:?}");
    set.poll();
    assert!(set.frame("seq").is_none());
    std::fs::write(&release, b"go").unwrap();
    poll_until(&mut set, |s| s.frame("seq").is_some());
    assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], 30);
}

#[test]
fn what_the_show_asks_while_it_opens_is_given_to_it_when_it_arrives() {
    let (tx, rx) = sync_channel(1);
    let mut late = LateSequence {
        late: Late::from_channel("picture sequence", Path::new("a.gif"), rx),
        playback: Playback::default(),
        kind: None,
        seek: None,
    };
    assert!(late.is_opening() && late.is_live() && !late.rests());
    assert_eq!(late.standby(), Some(Standby::Starting));
    assert!(late.frame(0.0).is_none());
    assert_eq!(late.seek(0.25), Some(0.25));
    assert_eq!(late.playhead(), Some((0.25, None)));
    let mut paused = Playback::default();
    paused.paused = true;
    late.set_playback(&paused);
    let frames = (0..4u8)
        .map(|v| Arc::new(Frame::solid(1, 1, [v, 0, 0, 255])))
        .collect();
    tx.send(Ok(SequenceSource::new(
        Clip::constant_rate(frames, 10.0),
        Playback::default(),
    )))
    .unwrap();
    // Paused at a quarter of a second: frame 2, however far the clock goes.
    assert_eq!(late.frame(1.0).unwrap().pixel(0, 0)[0], 2);
    assert_eq!(late.frame(3.0).unwrap().pixel(0, 0)[0], 2);
    assert!(!late.is_opening() && late.standby().is_none() && !late.is_buffering());
    assert!(late.is_live() && late.rests());
    let (pos, len) = late.playhead().unwrap();
    assert!((pos - 0.25).abs() < 1e-9 && (len.unwrap() - 0.4).abs() < 1e-9);
}

#[test]
fn a_sequence_whose_opening_thread_ends_without_an_answer_is_said() {
    let (tx, rx) = sync_channel::<Result<SequenceSource, SourceError>>(1);
    drop(tx);
    let mut late = LateSequence {
        late: Late::from_channel("picture sequence", Path::new("a.gif"), rx),
        playback: Playback::default(),
        kind: None,
        seek: None,
    };
    assert_eq!(*late.frame(0.0).unwrap(), missing_frame());
    assert!(late.buffer_error().unwrap().contains("decoder stopped"));
    assert!(!late.is_live() && !late.is_buffering() && late.standby().is_none());
}
