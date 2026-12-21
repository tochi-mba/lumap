//! A photo decoded on a thread of its own, so opening a big one never holds the wall still.
//!
//! A 48 megapixel phone photo takes a moment to decode, turn upright and shrink (see
//! [`crate::sequence::load_photo`]). While a show runs, a photo that is added or changed opens
//! here: until it is ready the surface keeps what it showed (the frame cache keeps the source's
//! last picture, as it does for a film that opens in the background), and a file that will not
//! decode shows the magenta "missing" picture and says why. A render without a window
//! ([`crate::SourceSet::open`], used by `lumap render` and the golden tests) never comes here:
//! it decodes the photo before it returns, so its first frame always has the picture.

use crate::late::{Hold, Late};
use crate::{Frame, FrameSource, Standby};
use std::path::Path;
use std::sync::Arc;

/// A photo source that decodes its file on a thread of its own.
pub struct StillSource {
    late: Late<Arc<Frame>>,
}

impl StillSource {
    /// Starts decoding the photo at `path` on a thread and returns at once.
    #[must_use]
    pub fn open_background(path: &Path) -> Self {
        Self::open_held(path, None)
    }

    /// [`StillSource::open_background`], waiting for `hold` on the thread before it decodes.
    pub(crate) fn open_held(path: &Path, hold: Option<Hold>) -> Self {
        Self {
            late: Late::spawn("photo", "lumap-photo", path, hold, |file| {
                crate::sequence::load_photo(file).map(Arc::new)
            }),
        }
    }

    /// True while the photo is still being decoded.
    #[must_use]
    pub fn is_decoding(&self) -> bool {
        self.late.is_waiting()
    }
}

impl FrameSource for StillSource {
    /// Nothing while it decodes (the surface keeps its last picture), then the photo, or the
    /// missing picture when the file would not decode.
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.late.settle();
        self.late.ready().or(self.late.missing()).map(Arc::clone)
    }

    /// Asked again every frame until its picture arrives; a still after that.
    fn is_live(&self) -> bool {
        self.is_decoding()
    }

    fn standby(&self) -> Option<Standby> {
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
    use crate::SourceSet;
    use crate::{missing_frame, SourceError};
    use lumap_core::project::{Project, Source, SourceKind};
    use std::sync::mpsc::sync_channel;

    #[test]
    fn a_photo_shows_nothing_new_until_it_is_decoded_then_stays_still() {
        let (tx, rx) = sync_channel(1);
        let mut still = StillSource {
            late: Late::from_channel("photo", Path::new("big.jpg"), rx),
        };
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
    fn a_photo_that_will_not_decode_shows_the_missing_picture_and_says_why() {
        let (tx, rx) = sync_channel(1);
        let mut still = StillSource {
            late: Late::from_channel("photo", Path::new("bad.jpg"), rx),
        };
        let why = SourceError::Image("bad.jpg".into(), "not a picture".into());
        tx.send(Err(why)).unwrap();
        let f = still.frame(0.0).unwrap();
        assert_eq!(*f, missing_frame());
        assert!(still.buffer_error().unwrap().contains("not a picture"));
        assert!(!still.is_live() && still.standby().is_none());
        // A decoder that ends without an answer is said too.
        let (tx, rx) = sync_channel::<Result<Arc<Frame>, SourceError>>(1);
        drop(tx);
        let mut gone = StillSource {
            late: Late::from_channel("photo", Path::new("gone.jpg"), rx),
        };
        assert_eq!(*gone.frame(0.0).unwrap(), missing_frame());
        assert!(gone.buffer_error().unwrap().contains("decoder stopped"));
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
        // A file that cannot be read is said at once, with the missing picture in its place.
        let (mut set, errors) = SourceSet::open(&show("nope.png"), dir.path());
        assert_eq!(errors.len(), 1);
        set.poll();
        assert_eq!(**set.frame("pic").unwrap(), missing_frame());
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
