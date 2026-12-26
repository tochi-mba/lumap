//! A photo decoded on a thread of its own, so opening a big one never holds the wall still.
//!
//! A 48 megapixel phone photo takes a moment to decode, turn upright and shrink (see
//! [`crate::sequence::load_photo`]). While a show runs, a photo that is added or changed opens
//! here: until it is ready the surface keeps what it showed (the frame cache keeps the source's
//! last picture, as it does for a film that opens in the background), and a file that will not
//! decode gives no picture, says why (see `crate::mend`), and is tried again after 2, 4 and then
//! every 8 seconds: a photo still being copied appears once it is all there. A render without a window
//! ([`crate::SourceSet::open`], used by `lumap render` and the golden tests) never comes here:
//! it decodes the photo before it returns, so its first frame always has the picture.

use crate::late::{Hold, Late};
use crate::video::retry::Retry;
use crate::{Frame, FrameSource, Standby};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// A photo source that decodes its file on a thread of its own.
pub struct StillSource {
    path: PathBuf,
    late: Late<Arc<Frame>>,
    /// The next try, running while `late` still holds why the last one failed.
    again: Option<Late<Arc<Frame>>>,
    retry: Retry,
    /// The file as it was when it was last tried: its size and when it was last written.
    tried: Option<(u64, SystemTime)>,
}

/// The tries that are made whatever the file looks like. After those a photo is only decoded
/// again once its file has changed, so a big broken one does not keep the computer busy.
const SURE_TRIES: u32 = 2;

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let file = std::fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()?))
}

impl StillSource {
    /// Starts decoding the photo at `path` on a thread and returns at once.
    #[must_use]
    pub fn open_background(path: &Path) -> Self {
        Self::open_held(path, None)
    }

    /// [`StillSource::open_background`], waiting for `hold` on the thread before it decodes.
    pub(crate) fn open_held(path: &Path, hold: Option<Hold>) -> Self {
        Self::open_held_allowing_half(path, hold, false)
    }

    /// [`StillSource::open_held`], letting a JPEG missing its end mark decode when `allow_half`.
    pub(crate) fn open_held_allowing_half(
        path: &Path,
        hold: Option<Hold>,
        allow_half: bool,
    ) -> Self {
        Self::reading(path, Self::read(path, hold, allow_half))
    }

    fn read(path: &Path, hold: Option<Hold>, allow_half: bool) -> Late<Arc<Frame>> {
        Late::spawn("photo", "lumap-photo", path, hold, move |file| {
            let frame = if allow_half {
                crate::sequence::load_photo_allowing_half(file)
            } else {
                crate::sequence::load_photo(file)
            };
            frame.map(Arc::new)
        })
    }

    fn reading(path: &Path, late: Late<Arc<Frame>>) -> Self {
        Self {
            path: path.to_path_buf(),
            late,
            again: None,
            retry: Retry::default(),
            tried: stamp(path),
        }
    }

    /// True while the photo is still being decoded for the first time.
    #[must_use]
    pub fn is_decoding(&self) -> bool {
        self.late.is_waiting()
    }

    /// Tries a photo that would not open again, on a thread, when its time has come.
    fn try_again(&mut self, t: f64) {
        if let Some(mut again) = self.again.take() {
            again.settle();
            if again.is_waiting() {
                self.again = Some(again);
                return;
            }
            // The photo, or why it still will not open.
            self.late = again;
            if self.late.ready().is_some() {
                self.retry.worked();
                return;
            }
            self.retry.failed(t);
        } else if self.retry.tries() == 0 {
            self.retry.failed(t);
        } else if self.retry.is_due(t) {
            let now = stamp(&self.path);
            if self.retry.tries() > SURE_TRIES && now == self.tried {
                self.retry.failed(t);
                return;
            }
            self.tried = now;
            self.retry.started();
            self.again = Some(Self::read(&self.path, None, false));
        }
    }
}

impl FrameSource for StillSource {
    /// Nothing while it decodes, or while the file will not decode (the surface keeps its last
    /// picture), then the photo.
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.late.settle();
        if self.late.why().is_some() {
            self.try_again(t);
        }
        self.late.ready().map(Arc::clone)
    }

    /// Asked again every frame until its picture arrives; a still after that.
    fn is_live(&self) -> bool {
        self.late.ready().is_none()
    }

    fn standby(&self) -> Option<Standby> {
        if let Some(why) = self.late.why() {
            return Some(Standby::Retrying(why.to_string()));
        }
        self.is_decoding().then_some(Standby::Starting)
    }

    fn is_buffering(&self) -> bool {
        self.is_decoding()
    }

    fn buffer_error(&self) -> Option<&str> {
        self.late.why()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live_input::camera::{CameraBackend, FakeCamera};
    use crate::SourceError;
    use crate::SourceSet;
    use lumap_core::project::{Project, Source, SourceKind};
    use std::sync::mpsc::sync_channel;

    #[test]
    fn a_photo_shows_nothing_new_until_it_is_decoded_then_stays_still() {
        let (tx, rx) = sync_channel(1);
        let mut still = StillSource::reading(
            Path::new("big.jpg"),
            Late::from_channel("photo", Path::new("big.jpg"), rx),
        );
        assert!(still.frame(0.0).is_none(), "nothing until it is decoded");
        assert!(still.is_live() && still.is_buffering());
        assert_eq!(still.standby(), Some(Standby::Starting));
        tx.send(Ok(Arc::new(Frame::solid(3, 2, [9, 8, 7, 255]))))
            .unwrap();
        let f = still.frame(0.1).unwrap();
        assert_eq!((f.width, f.height, f.pixel(0, 0)), (3, 2, [9, 8, 7, 255]));
        assert!(!still.is_live() && !still.is_buffering() && still.standby().is_none());
        assert!(
            Arc::ptr_eq(&f, &still.frame(5.0).unwrap()),
            "the same picture"
        );
        assert!(still.buffer_error().is_none());
    }

    #[test]
    fn a_photo_that_will_not_decode_gives_no_picture_and_says_why() {
        let (tx, rx) = sync_channel(1);
        let mut still = StillSource::reading(
            Path::new("bad.jpg"),
            Late::from_channel("photo", Path::new("bad.jpg"), rx),
        );
        let why = SourceError::Image("bad.jpg".into(), "not a picture".into());
        tx.send(Err(why)).unwrap();
        assert!(still.frame(0.0).is_none());
        assert!(still.buffer_error().unwrap().contains("not a picture"));
        // It is asked again, so a photo that comes back is seen.
        assert!(still.is_live() && !still.is_buffering());
        assert!(matches!(still.standby(), Some(Standby::Retrying(_))));
        // A decoder that ends without an answer is said too.
        let (tx, rx) = sync_channel::<Result<Arc<Frame>, SourceError>>(1);
        drop(tx);
        let mut gone = StillSource::reading(
            Path::new("gone.jpg"),
            Late::from_channel("photo", Path::new("gone.jpg"), rx),
        );
        assert!(gone.frame(0.0).is_none());
        assert!(gone.buffer_error().unwrap().contains("decoder stopped"));
    }

    /// Polls at `t` until `done`, or for 20 seconds.
    fn poll_until(still: &mut StillSource, t: f64, done: impl Fn(&StillSource) -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !done(still) {
            still.frame(t);
            assert!(std::time::Instant::now() < deadline, "it never came");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn a_photo_that_was_still_being_copied_appears_once_it_is_all_there() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("late.png");
        std::fs::write(&path, b"").unwrap();
        let mut still = StillSource::open_background(&path);
        poll_until(&mut still, 10.0, |s| s.buffer_error().is_some());
        photo(dir.path(), "late.png", 6, 4, 90);
        // Not before its time, however often it is asked.
        for _ in 0..50 {
            assert!(still.frame(11.9).is_none());
            assert!(still.again.is_none());
        }
        still.frame(12.0);
        assert!(still.again.is_some(), "tried after two seconds");
        assert!(still.buffer_error().is_some(), "said until it is there");
        poll_until(&mut still, 12.0, |s| s.buffer_error().is_none());
        assert_eq!(still.frame(12.1).unwrap().pixel(0, 0), [90, 90, 90, 255]);
        assert!(!still.is_live() && still.standby().is_none());
    }

    fn photo(dir: &Path, name: &str, w: u32, h: u32, v: u8) -> String {
        let path = dir.join(name);
        image::RgbaImage::from_pixel(w, h, image::Rgba([v, v, v, 255]))
            .save(&path)
            .unwrap();
        name.into()
    }

    fn show(path: &str) -> Project {
        let mut p = Project::default();
        p.sources.push(Source {
            id: "pic".into(),
            kind: SourceKind::Image { path: path.into() },
        });
        p
    }

    #[test]
    fn a_render_without_a_window_has_the_photo_in_its_first_frame() {
        let dir = tempfile::tempdir().unwrap();
        let name = photo(dir.path(), "a.png", 6, 4, 200);
        // What `lumap render` and the golden tests do: open, poll once, draw.
        let (mut set, errors) = SourceSet::open(&show(&name), dir.path());
        assert!(errors.is_empty(), "{errors:?}");
        set.poll();
        let f = set.frame("pic").unwrap();
        assert_eq!(
            (f.width, f.height, f.pixel(0, 0)),
            (6, 4, [200, 200, 200, 255])
        );
        // A file that cannot be read is said at once, and nothing is drawn for it.
        let (mut set, errors) = SourceSet::open(&show("nope.png"), dir.path());
        assert_eq!(errors.len(), 1);
        set.poll();
        assert!(set.frame("pic").is_none());
        assert!(set.trouble("pic").unwrap().contains("nope.png is missing"));
    }

    #[test]
    fn a_photo_changed_during_the_show_keeps_the_old_one_until_the_new_one_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        let first = photo(dir.path(), "a.png", 6, 4, 200);
        let second = photo(dir.path(), "b.png", 5, 7, 40);
        let cam: Arc<dyn CameraBackend> = Arc::new(FakeCamera::solid("fake", 4, 4, [0; 4]));
        let (mut set, _) = SourceSet::open_with(&show(&first), dir.path(), &cam);
        set.poll();
        assert_eq!(set.frame("pic").unwrap().width, 6);
        let errors = set.reload_diff(&show(&second), dir.path(), &cam);
        assert!(errors.is_empty(), "{errors:?}");
        // Whenever it is looked at, the surface has a picture: the old one or the new one.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            set.poll();
            let f = Arc::clone(
                set.frame("pic")
                    .unwrap_or_else(|| panic!("never without a picture")),
            );
            match (f.width, f.height) {
                (5, 7) => {
                    assert_eq!(f.pixel(0, 0), [40, 40, 40, 255]);
                    break;
                }
                (6, 4) => {}
                other => panic!("neither photo: {other:?}"),
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the new photo never came"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
