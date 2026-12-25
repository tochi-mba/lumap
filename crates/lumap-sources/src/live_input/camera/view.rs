//! The show's camera set upright, for everyone who watches it.
//!
//! A phone mounted on its side sends the room on its side, often between black bars. The show
//! says how to set it upright (a [`CameraView`]: crop, turn, flip) and [`set_view`] hands that
//! here; every stream [`super::shared`] gives out is wrapped so its pictures come out upright.
//! That is the one place a camera picture enters lumap, so the Camera step, the room view, the
//! scan, the checks, the lab and the recorder all see the same upright room.
//!
//! A turned picture is made once per camera picture, when somebody first asks for it.

use super::film_size::{enlarge, reduce};
use super::{lock, CameraStream, FILM_SIZE, PREFERRED_SIZE};
use crate::Frame;
use lumap_core::camview::CameraView;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// How each camera is set upright, by name. The editor sets only the show's camera, so a desk
/// webcam used for painting stays as it comes.
fn table() -> &'static Mutex<HashMap<String, CameraView>> {
    static VIEWS: OnceLock<Mutex<HashMap<String, CameraView>>> = OnceLock::new();
    VIEWS.get_or_init(Mutex::default)
}

/// Sets how `device` (its name as the camera list gives it) is set upright; a plain view
/// forgets it. Takes effect on the next picture anyone asks for: streams need not be opened
/// again.
pub fn set_view(device: &str, view: CameraView) {
    let mut table = lock(table());
    if view.is_plain() {
        table.remove(device);
    } else if table.get(device) != Some(&view) {
        table.insert(device.to_string(), view);
    }
}

/// How `device`'s pictures are set upright: plain unless [`set_view`] said otherwise.
pub fn view_of(device: &str) -> CameraView {
    lock(table()).get(device).copied().unwrap_or_default()
}

/// `frame` set upright by `view`.
pub fn apply(view: &CameraView, frame: &Frame) -> Frame {
    let raw = (frame.width, frame.height);
    let (w, h) = view.size(raw);
    let stride = frame.width as usize;
    Frame::from_fn_scoped(w, h, |x, y| {
        let (sx, sy) = view.to_raw(raw, x, y);
        let i = (sy as usize * stride + sx as usize) * 4;
        frame
            .rgba
            .get(i..i + 4)
            .and_then(|p| p.try_into().ok())
            .unwrap_or([0, 0, 0, 255])
    })
}

fn apply_arc(view: CameraView, frame: Arc<Frame>) -> Frame {
    let raw = (frame.width, frame.height);
    let (w, h) = view.size(raw);
    let stride = frame.width as usize;
    Frame::from_fn_shared(w, h, move |x, y| {
        let (sx, sy) = view.to_raw(raw, x, y);
        let i = (sy as usize * stride + sx as usize) * 4;
        frame
            .rgba
            .get(i..i + 4)
            .and_then(|p| p.try_into().ok())
            .unwrap_or([0, 0, 0, 255])
    })
}

/// What a picture says about black bars around the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bars {
    /// Too dark to tell where the room ends.
    Unknown,
    /// No bars: the room fills the picture.
    None,
    /// The room is inside this box (left, top, right, bottom; right and bottom not included).
    Room([u32; 4]),
}

/// Brightest a pixel of a bar may be (0 to 255).
pub(super) const BAR_DARK: u32 = 20;
/// The room must be at least this bright on average for its edges to be told.
pub(super) const ROOM_LIT: u32 = 24;

/// Finds the black bars a phone streamed on its side sends on either side of the room (or above
/// and below). A bar must be nearly pure black from end to end, at least a fiftieth of the
/// picture across, and matched by one about as wide on the other side, so a dark corner of the
/// room is never mistaken for one.
pub fn bars(frame: &Frame) -> Bars {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
        return Bars::Unknown;
    }
    let luma = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        let p = &frame.rgba[i..i + 3];
        (u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8
    };
    // A line is dark when no more than one in fifty of its pixels is lit.
    let dark = |lit: usize, of: usize| lit * 50 <= of;
    let column = |x: usize| dark((0..h).filter(|&y| luma(x, y) > BAR_DARK).count(), h);
    let row = |y: usize| dark((0..w).filter(|&x| luma(x, y) > BAR_DARK).count(), w);
    let left = (0..w).take_while(|&x| column(x)).count();
    if left == w {
        return Bars::Unknown;
    }
    let right = (0..w).rev().take_while(|&x| column(x)).count();
    let top = (0..h).take_while(|&y| row(y)).count();
    let bottom = (0..h).rev().take_while(|&y| row(y)).count();
    let pair = |a: usize, b: usize, of: usize| {
        let least = (of / 50).max(1);
        a.min(b) >= least && a.abs_diff(b) <= least + 4 && of - a - b >= of / 5
    };
    let (l, r) = if pair(left, right, w) {
        (left, w - right)
    } else {
        (0, w)
    };
    let (t, b) = if pair(top, bottom, h) {
        (top, h - bottom)
    } else {
        (0, h)
    };
    let room = (r - l) * (b - t);
    let lit: u64 = (t..b)
        .flat_map(|y| (l..r).map(move |x| (x, y)))
        .map(|(x, y)| u64::from(luma(x, y)))
        .sum();
    if lit < u64::from(ROOM_LIT) * room as u64 {
        return Bars::Unknown;
    }
    if (l, t, r, b) == (0, 0, w, h) {
        Bars::None
    } else {
        Bars::Room([l as u32, t as u32, r as u32, b as u32])
    }
}

/// The last picture set upright, kept for everyone who asks before the camera sends another.
struct Turned {
    raw: Arc<Frame>,
    view: CameraView,
    out: Arc<Frame>,
}

/// A camera stream whose pictures come out set upright by the show's view of its camera.
pub(super) struct Viewed {
    inner: Arc<dyn CameraStream>,
    device: String,
    /// It was opened at a film's size: everybody but the recorder gets its pictures brought
    /// down to the usual one.
    film: bool,
    last: Mutex<Option<Turned>>,
    /// The last whole picture set upright, for the recorder.
    last_full: Mutex<Option<Turned>>,
    /// The last picture brought down: the camera's own, and what became of it.
    small: Mutex<Option<(Arc<Frame>, Arc<Frame>)>>,
}

impl Viewed {
    /// `inner`, the stream of `device`, set upright; `film` when it was opened at a film's size.
    pub(super) fn wrap(
        inner: Arc<dyn CameraStream>,
        device: &str,
        film: bool,
    ) -> Arc<dyn CameraStream> {
        Arc::new(Self {
            inner,
            device: device.to_string(),
            film,
            last: Mutex::new(None),
            last_full: Mutex::new(None),
            small: Mutex::new(None),
        })
    }

    /// True while the camera sends pictures bigger than everybody but the recorder gets.
    fn big(&self) -> bool {
        self.film && self.inner.size() == FILM_SIZE
    }

    /// The camera's picture at the usual size, not set upright yet.
    fn usual(&self) -> Option<Arc<Frame>> {
        let whole = self.inner.latest()?;
        if !self.big() {
            return Some(whole);
        }
        let mut small = lock(&self.small);
        if let Some((_, made)) = small.as_ref().filter(|(of, _)| Arc::ptr_eq(of, &whole)) {
            return Some(Arc::clone(made));
        }
        let Some(made) = reduce(&whole) else {
            return Some(whole);
        };
        let made = Arc::new(made);
        *small = Some((whole, Arc::clone(&made)));
        Some(made)
    }

    /// `raw` set upright by `view`, made once and kept in `last`.
    fn upright(last: &Mutex<Option<Turned>>, raw: Arc<Frame>, view: CameraView) -> Arc<Frame> {
        if view.is_plain() {
            return raw;
        }
        let mut last = lock(last);
        if let Some(t) = last
            .as_ref()
            .filter(|t| t.view == view && Arc::ptr_eq(&t.raw, &raw))
        {
            return Arc::clone(&t.out);
        }
        let out = Arc::new(apply_arc(view, Arc::clone(&raw)));
        *last = Some(Turned {
            raw,
            view,
            out: Arc::clone(&out),
        });
        out
    }
}

impl CameraStream for Viewed {
    fn latest(&self) -> Option<Arc<Frame>> {
        let raw = self.usual()?;
        Some(Self::upright(&self.last, raw, view_of(&self.device)))
    }

    fn raw(&self) -> Option<Arc<Frame>> {
        self.usual()
    }

    fn full(&self) -> Option<Arc<Frame>> {
        if !self.big() {
            return self.latest();
        }
        let mut view = view_of(&self.device);
        view.crop = view.crop.map(enlarge);
        Some(Self::upright(&self.last_full, self.inner.latest()?, view))
    }

    fn full_size(&self) -> (u32, u32) {
        let mut view = view_of(&self.device);
        if self.big() {
            view.crop = view.crop.map(enlarge);
        }
        view.size(self.inner.size())
    }

    fn frames_seen(&self) -> u64 {
        self.inner.frames_seen()
    }

    fn size(&self) -> (u32, u32) {
        let sent = if self.big() {
            PREFERRED_SIZE
        } else {
            self.inner.size()
        };
        view_of(&self.device).size(sent)
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn error(&self) -> Option<String> {
        self.inner.error()
    }

    fn stop(&self, why: &str) {
        self.inner.stop(why);
        if why == super::TURNED_OFF {
            // The last picture it set upright goes too: turned off, nothing of it is kept.
            *lock(&self.last) = None;
            *lock(&self.last_full) = None;
            *lock(&self.small) = None;
        }
    }
}

/// A camera's stream with its pictures set upright one way, whatever the show has done with the
/// camera since: a scan photographs every pattern in the picture it began with.
struct Held {
    inner: Arc<dyn CameraStream>,
    view: CameraView,
    last: Mutex<Option<Turned>>,
}

/// `stream`, one of `device`'s that [`super::shared`] gives, with its pictures set upright by
/// `view` even when the show sets the camera upright another way now.
pub fn held_as(
    stream: Arc<dyn CameraStream>,
    device: &str,
    view: CameraView,
) -> Arc<dyn CameraStream> {
    if view_of(device) == view {
        return stream;
    }
    Arc::new(Held {
        inner: stream,
        view,
        last: Mutex::new(None),
    })
}

impl CameraStream for Held {
    fn latest(&self) -> Option<Arc<Frame>> {
        let raw = self.inner.raw()?;
        if self.view.is_plain() {
            return Some(raw);
        }
        let mut last = lock(&self.last);
        if let Some(t) = last.as_ref().filter(|t| Arc::ptr_eq(&t.raw, &raw)) {
            return Some(Arc::clone(&t.out));
        }
        let out = Arc::new(apply_arc(self.view, Arc::clone(&raw)));
        *last = Some(Turned {
            raw,
            view: self.view,
            out: Arc::clone(&out),
        });
        Some(out)
    }

    fn raw(&self) -> Option<Arc<Frame>> {
        self.inner.raw()
    }

    fn frames_seen(&self) -> u64 {
        self.inner.frames_seen()
    }

    fn size(&self) -> (u32, u32) {
        self.inner.raw().map_or_else(
            || self.inner.size(),
            |f| self.view.size((f.width, f.height)),
        )
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn error(&self) -> Option<String> {
        self.inner.error()
    }

    fn stop(&self, why: &str) {
        self.inner.stop(why);
        if why == super::TURNED_OFF {
            *lock(&self.last) = None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::super::{shared, CaptureSettings, FakeCamera};
    use super::*;

    /// A picture whose every pixel says where it is.
    fn numbered(w: u32, h: u32) -> Frame {
        Frame::from_fn(w, h, |x, y| [x as u8, y as u8, 7, 255])
    }

    fn at(f: &Frame, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * f.width + x) * 4) as usize;
        f.rgba[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn all_four_turns_and_the_flip_move_every_pixel_where_the_view_says() {
        let raw = numbered(5, 3);
        for turn in [0, 90, 180, 270] {
            for mirror in [false, true] {
                for crop in [None, Some([1, 0, 4, 3])] {
                    let view = CameraView { turn, mirror, crop };
                    let out = apply(&view, &raw);
                    assert_eq!((out.width, out.height), view.size((5, 3)));
                    for y in 0..out.height {
                        for x in 0..out.width {
                            let (sx, sy) = view.to_raw((5, 3), x, y);
                            assert_eq!(at(&out, x, y), [sx as u8, sy as u8, 7, 255]);
                        }
                    }
                }
            }
        }
        // A quarter turn clockwise: the raw picture's left column becomes the top row, its
        // bottom-left corner at the top left.
        let q = apply(
            &CameraView {
                turn: 90,
                ..CameraView::default()
            },
            &raw,
        );
        assert_eq!((q.width, q.height), (3, 5));
        assert_eq!(at(&q, 0, 0), [0, 2, 7, 255]);
        assert_eq!(at(&q, 2, 0), [0, 0, 7, 255]);
        assert_eq!(at(&q, 2, 4), [4, 0, 7, 255]);
    }

    /// The rig's phone, small: the room between dark bars on the left and right.
    fn pillarboxed(w: u32, h: u32, from: u32, to: u32) -> Frame {
        Frame::from_fn(w, h, |x, _| {
            if (from..to).contains(&x) {
                [120, 110, 100, 255]
            } else {
                [3, 3, 3, 255]
            }
        })
    }

    #[test]
    fn bars_on_either_side_are_found_and_cut() {
        // 1280 by 720 with the room in 388..893, at a tenth of the size.
        let f = pillarboxed(128, 72, 39, 89);
        assert_eq!(bars(&f), Bars::Room([39, 0, 89, 72]));
        let view = CameraView {
            turn: 90,
            mirror: false,
            crop: Some([39, 0, 89, 72]),
        };
        let up = apply(&view, &f);
        assert_eq!((up.width, up.height), (72, 50));
        assert!(up.rgba.chunks(4).all(|p| p[0] == 120), "no bar left");
        // Letterboxed above and below too.
        let boxed = Frame::from_fn(100, 60, |x, y| {
            if (10..90).contains(&x) && (6..54).contains(&y) {
                [200, 200, 200, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        assert_eq!(bars(&boxed), Bars::Room([10, 6, 90, 54]));
    }

    #[test]
    fn a_dark_corner_or_a_dark_room_is_not_a_bar() {
        // The room fills the picture.
        assert_eq!(bars(&Frame::solid(64, 36, [90, 90, 90, 255])), Bars::None);
        // A dark strip down one side only: part of the room, not a bar.
        assert_eq!(bars(&pillarboxed(128, 72, 20, 128)), Bars::None);
        // Bars of very different widths are not a phone's.
        assert_eq!(bars(&pillarboxed(128, 72, 10, 100)), Bars::None);
        // All dark, or the room too dark to see where it ends.
        assert_eq!(bars(&Frame::solid(64, 36, [0, 0, 0, 255])), Bars::Unknown);
        assert_eq!(
            bars(&Frame::from_fn(64, 36, |x, _| if x > 20 && x < 44 {
                [22, 22, 22, 255]
            } else {
                [0, 0, 0, 255]
            })),
            Bars::Unknown
        );
        let empty = Frame {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert_eq!(bars(&empty), Bars::Unknown);
    }

    #[test]
    fn a_held_stream_keeps_its_picture_when_the_show_turns_the_camera() {
        let name = "turned while it is watched (view test)";
        let cameras = FakeCamera::stepped(
            vec![super::super::CameraInfo::new(name, name)],
            Arc::new(|_| numbered(6, 4)),
        );
        let began = CameraView {
            turn: 90,
            ..CameraView::default()
        };
        set_view(name, began);
        let stream = shared(&cameras, name, &CaptureSettings::default()).expect("opens");
        assert_eq!(cameras.advance(), 1);
        let first = stream.latest().unwrap();
        // Not turned since: the stream itself, nothing made twice.
        let held = held_as(Arc::clone(&stream), name, began);
        assert!(Arc::ptr_eq(&held.latest().unwrap(), &first));
        for now in [CameraView::default(), began.turned(180)] {
            set_view(name, now);
            assert_ne!(stream.latest().unwrap().rgba, first.rgba);
            let held = held_as(Arc::clone(&stream), name, began);
            assert_eq!(held.size(), (4, 6));
            assert_eq!(held.latest().unwrap().rgba, first.rgba);
        }
        set_view(name, CameraView::default());
    }

    #[test]
    fn the_shows_camera_comes_out_upright_from_every_shared_stream() {
        let name = "phone on its side (view test)";
        let cameras = FakeCamera::stepped(
            vec![super::super::CameraInfo::new(name, name)],
            Arc::new(|_| numbered(6, 4)),
        );
        let stream = shared(&cameras, name, &CaptureSettings::default()).expect("opens");
        assert_eq!(cameras.advance(), 1);
        // Nothing set: the picture as it comes, not even copied.
        assert_eq!(stream.size(), (6, 4));
        let plain = stream.latest().unwrap();
        assert_eq!(plain.width, 6);
        assert!(Arc::ptr_eq(&plain, &stream.raw().unwrap()));
        // The show turns its camera: the same stream turns at once.
        let view = CameraView {
            turn: 90,
            ..CameraView::default()
        };
        set_view(name, view);
        assert_eq!(view_of(name), view);
        assert_eq!(view_of("another camera (view test)"), CameraView::default());
        assert_eq!(stream.size(), (4, 6));
        let up = stream.latest().unwrap();
        assert_eq!((up.width, up.height), (4, 6));
        assert_eq!(
            stream.raw().unwrap().width,
            6,
            "the raw picture is still there"
        );
        // Asked again for the same picture: the same turned one, not made twice.
        assert!(Arc::ptr_eq(&up, &stream.latest().unwrap()));
        // A new picture is turned afresh.
        assert_eq!(cameras.advance(), 1);
        assert!(!Arc::ptr_eq(&up, &stream.latest().unwrap()));
        // Set back to plain, the table forgets it.
        set_view(name, CameraView::default());
        assert_eq!(stream.latest().unwrap().width, 6);
        assert!(stream.error().is_none());
        assert_eq!(stream.name(), name);
        assert!(stream.frames_seen() >= 1);
        stream.stop("done");
        assert!(stream.error().is_some());
    }

    #[test]
    fn a_camera_opened_for_a_film_gives_the_recorder_more_and_everybody_else_the_same() {
        use super::super::set_film_size;
        let name = "camera with a bigger picture (view test)";
        let cameras = FakeCamera::stepped(
            vec![super::super::CameraInfo::new(name, name)],
            Arc::new(|_| Frame::solid(1280, 720, [50, 60, 70, 255])),
        )
        .with_film(
            Vec::new(),
            Arc::new(|_| Frame::solid(1920, 1080, [50, 60, 70, 255])),
        );
        let settings = CaptureSettings::default();
        // As it always was: one size for everybody.
        let stream = shared(&cameras, name, &settings).expect("opens");
        cameras.advance();
        assert_eq!(
            (stream.size(), stream.full_size()),
            ((1280, 720), (1280, 720))
        );
        stream.stop("opened again for the film");
        // For the film: a scan, a map and a hand still see 1280 by 720, the film sees it all,
        // and the part the show keeps of the picture is the same part of both.
        set_film_size(name, Some(FILM_SIZE));
        let view = CameraView {
            crop: Some([320, 0, 960, 720]),
            ..CameraView::default()
        };
        set_view(name, view);
        let stream = shared(&cameras, name, &settings).expect("opens");
        cameras.advance();
        let (small, whole) = (stream.latest().unwrap(), stream.full().unwrap());
        assert_eq!((small.width, small.height), (640, 720));
        assert_eq!((whole.width, whole.height), (960, 1080));
        assert_eq!(at(&small, 9, 9), at(&whole, 9, 9));
        assert_eq!(
            (stream.size(), stream.full_size()),
            ((640, 720), (960, 1080))
        );
        assert_eq!(stream.raw().unwrap().width, 1280);
        // Asked again for the same picture, it is not brought down twice.
        assert!(Arc::ptr_eq(&small, &stream.latest().unwrap()));
        set_film_size(name, None);
        set_view(name, CameraView::default());
    }
}
