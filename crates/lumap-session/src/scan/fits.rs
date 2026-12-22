//! Whether the picture a camera sends now is still the one a scan was taken in.
//!
//! Turning the picture in lumap costs a scan nothing. Turning the phone itself, or having it
//! send a picture of another shape, shows the room anew, and no turning of the scan follows
//! that. It is told from the size of the picture and from which way round the room lies between
//! its black bars, never from what is in the room. A scan it is told of stays in use: this is a
//! warning, and a wrong one must not cost the scan.

use super::reorient::Misfit;
use super::{ScanData, ScanStore};
use crate::camera::CameraHub;
use lumap_core::camview::CameraView;
use lumap_sources::live_input::camera::{bars_at_a_glance, glance, Bars};
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Looks in a row that must say the same before it is said: a phone sends odd pictures while it
/// starts, and one being picked up is not turned yet.
const LOOKS: u8 = 3;
/// How often the camera's picture is looked at.
const EVERY: Duration = Duration::from_secs(2);
/// A camera that is starting sends a small sign first: no picture is this small.
const LEAST: u32 = 16;

/// What the looks at the camera's own picture have said so far.
#[derive(Default)]
pub(super) struct Fits {
    looked: Option<Instant>,
    /// The look being taken, and at which camera.
    looking: Option<(String, Receiver<Look>)>,
    /// By projector.
    told: HashMap<String, Told>,
}

/// What one look at a picture as the camera itself sent it says.
#[derive(Clone, Copy)]
struct Look {
    size: (u32, u32),
    /// See [`upright`].
    upright: Option<bool>,
}

impl Look {
    /// Reads a few hundred pixels of `raw` where they are.
    fn at(raw: &Frame) -> Self {
        let size = (raw.width, raw.height);
        Self {
            size,
            upright: upright(glance(raw), size),
        }
    }
}

struct Told {
    /// The scan it is told of, as it was taken.
    scan: Arc<ScanData>,
    /// Whether the phone was upright at the scan; `None` when its photo does not say.
    upright: Option<bool>,
    /// The last answer, and how many looks in a row gave it.
    odd: Option<Misfit>,
    looks: u8,
}

/// Whether a phone that sends a `size` picture with these bars is held upright: `None` when
/// that cannot be told.
fn upright(found: Bars, (w, h): (u32, u32)) -> Option<bool> {
    let tall = |w: u32, h: u32| w * 6 < h * 5;
    match found {
        Bars::None => Some(tall(w, h)),
        // A phone's bars run the whole height or the whole width of the picture; a light in a
        // dark room is dark all round.
        Bars::Room([l, 0, r, b]) if b == h => Some(tall(r - l, h)),
        Bars::Room([0, t, r, b]) if r == w => Some(tall(w, b - t)),
        Bars::Unknown | Bars::Room(_) => None,
    }
}

/// A picture's size with the turn of `view` taken back.
fn unturned(view: CameraView, (w, h): (u32, u32)) -> (u32, u32) {
    if view.quarter_turns() % 2 == 1 {
        (h, w)
    } else {
        (w, h)
    }
}

/// Whether the phone was upright when `scan` was taken: told by how its bars were cut, or by
/// the bars in its photo when they were not.
fn was_upright(scan: &ScanData) -> Option<bool> {
    let view = scan.stats.view;
    let size = unturned(view, (scan.corr.cam_w, scan.corr.cam_h));
    if view.crop.is_some() {
        return upright(Bars::None, size);
    }
    let white = &scan.white;
    let brightness = |x: u32, y: u32| u32::from(white.get(x, y));
    let found = match bars_at_a_glance((white.width, white.height), brightness) {
        Bars::Room([l, t, r, b]) if view.quarter_turns() % 2 == 1 => Bars::Room([t, l, b, r]),
        found => found,
    };
    upright(found, size)
}

/// The size of the picture the camera itself sent for `scan`, when it is known.
fn sent(scan: &ScanData) -> Option<(u32, u32)> {
    let view = scan.stats.view;
    scan.stats.raw_size.or_else(|| {
        let size = (scan.corr.cam_w, scan.corr.cam_h);
        view.crop.is_none().then(|| unturned(view, size))
    })
}

/// Whether two pictures are the same shape, whatever their size.
fn same_shape(a: (u32, u32), b: (u32, u32)) -> bool {
    let x = f64::from(a.0) * f64::from(b.1);
    let y = f64::from(b.0) * f64::from(a.1);
    (x - y).abs() <= x.max(y) * 0.01
}

impl Told {
    fn new(scan: Arc<ScanData>) -> Self {
        Self {
            upright: was_upright(&scan),
            scan,
            odd: None,
            looks: 0,
        }
    }

    /// Takes in one look: a picture `size` big in which the phone is `upright`.
    fn look(&mut self, size: (u32, u32), upright: Option<bool>) {
        // A cut is made in the camera's own pixels, so it needs the very size.
        let cut = self.scan.stats.view.crop.is_some();
        let other = sent(&self.scan).is_some_and(|s| !same_shape(s, size) || (cut && s != size));
        let odd = if other {
            Some(Misfit::OtherPicture)
        } else {
            match (self.upright, upright) {
                (Some(was), Some(is)) => (was != is).then_some(Misfit::PhoneTurned),
                (None, _) => None,
                // Too dark to tell: what was said stays.
                (_, None) => return,
            }
        };
        if odd == self.odd {
            self.looks = self.looks.saturating_add(1);
        } else {
            (self.odd, self.looks) = (odd, 1);
        }
    }
}

impl Fits {
    /// Forgets what was told of `projector`'s scan, and lets go of the scan.
    pub(super) fn forget(&mut self, projector: &str) {
        self.told.remove(projector);
    }

    /// What is wrong with `scan`, the scan of a projector as it was taken, once enough looks
    /// agreed.
    pub(super) fn told(&self, scan: &Arc<ScanData>) -> Option<Misfit> {
        self.told
            .get(&scan.projector)
            .filter(|t| Arc::ptr_eq(&t.scan, scan) && t.looks >= LOOKS)
            .and_then(|t| t.odd)
    }
}

impl ScanStore {
    /// Every few seconds, looks at the picture `camera`, the show's main one, sends while it is
    /// on anyway. It never opens it. Call it every frame: the picture is looked at on a thread
    /// of its own, for a camera's stream may have it to make first, and the answer is taken in
    /// by a later call.
    pub fn watch_camera(&mut self, hub: &CameraHub, camera: &str, now: Instant) {
        if let Some((of, answer)) = self.fits.looking.take() {
            match answer.try_recv() {
                // Another camera since: nothing to do with this one.
                Ok(look) if of == camera => self.take_look(camera, look),
                Ok(_) | Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => {
                    self.fits.looking = Some((of, answer));
                    return;
                }
            }
        }
        let due = |at: Instant| now.saturating_duration_since(at) >= EVERY;
        if !self.fits.looked.is_none_or(due) {
            return;
        }
        self.fits.looked = Some(now);
        let Some(stream) = hub.stream(camera) else {
            return;
        };
        let (tx, rx) = channel();
        self.fits.looking = Some((camera.to_string(), rx));
        std::thread::spawn(move || {
            if let Some(raw) = stream.raw() {
                let _ = tx.send(Look::at(&raw));
            }
        });
    }

    /// Looks at `raw`, a picture as `camera`, the show's main one, sent it, neither cut nor
    /// turned: scans that waited to know its size follow, and a scan the camera shows the room
    /// another way than is told of by [`ScanStore::unfit`] once a few looks say so.
    pub fn look_at(&mut self, camera: &str, raw: &Frame) {
        self.take_look(camera, Look::at(raw));
    }

    fn take_look(&mut self, camera: &str, Look { size, upright }: Look) {
        if size.0 < LEAST || size.1 < LEAST {
            return;
        }
        let scans: Vec<Arc<ScanData>> = self
            .all_as_taken()
            .filter(|s| super::eyes::is_camera(&s.stats.camera, camera))
            .collect();
        self.note_raw_size(size);
        self.fits
            .told
            .retain(|_, t| scans.iter().any(|s| Arc::ptr_eq(s, &t.scan)));
        if scans.is_empty() {
            return;
        }
        for scan in scans {
            self.fits
                .told
                .entry(scan.projector.clone())
                .or_insert_with(|| Told::new(scan))
                .look(size, upright);
        }
    }
}
