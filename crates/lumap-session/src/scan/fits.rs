//! Whether the picture a camera sends now is still the one a scan was taken in. Turning the
//! picture in lumap costs a scan nothing; turning the phone itself, or having it send another
//! shape of picture, shows the room anew, and no turning of the scan follows that. It is told
//! from the size of the picture and from which way round the room lies in it between its black
//! bars, never from what is in the room.

use super::reorient::Misfit;
use super::{ScanData, ScanStore};
use lumap_sources::live_input::camera::{bars, Bars};
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::Arc;

/// Looks in a row that must say the same before it is said: a phone sends odd pictures while it
/// starts, and one being picked up is not turned yet.
const LOOKS: u8 = 3;

/// What the looks at the camera's own picture have said so far.
#[derive(Default)]
pub(super) struct Fits {
    /// The last answer for each projector, and how many looks in a row gave it.
    said: HashMap<String, (Misfit, u8)>,
    /// Whether each scan with uncut bars shows an upright room, by the scan it was told from.
    shapes: HashMap<String, (usize, Option<bool>)>,
}

/// Whether a phone that sends a `w` by `h` picture with these bars is held upright: `None`
/// when that cannot be told.
fn upright(found: Bars, (w, h): (u32, u32)) -> Option<bool> {
    let tall = |w: u32, h: u32| w * 6 < h * 5;
    match found {
        Bars::Unknown => None,
        Bars::None => Some(tall(w, h)),
        // A phone's bars run the whole height or the whole width of the picture; a light in a
        // dark room is dark all round.
        Bars::Room([l, 0, r, b]) if b == h => Some(tall(r - l, h)),
        Bars::Room([0, t, r, b]) if r == w => Some(tall(w, b - t)),
        Bars::Room(_) => None,
    }
}

/// Whether the phone was held upright when `scan` was taken, told from its photo when its bars
/// were not cut.
fn scanned_upright(scan: &ScanData) -> Option<bool> {
    let sideways = scan.stats.view.quarter_turns() % 2 == 1;
    let size = |(w, h): (u32, u32)| if sideways { (h, w) } else { (w, h) };
    if scan.stats.view.crop.is_some() {
        let (w, h) = size((scan.corr.cam_w, scan.corr.cam_h));
        return upright(Bars::None, (w, h));
    }
    let white = &scan.white;
    let photo = Frame::from_fn(white.width, white.height, |x, y| {
        let v = white.get(x, y);
        [v, v, v, 255]
    });
    let up = upright(bars(&photo), (white.width, white.height))?;
    // Told in the turned picture: a room that is tall there lies down in the camera's own.
    let lies = upright(
        match bars(&photo) {
            Bars::Room([l, t, r, b]) if sideways => Bars::Room([t, l, b, r]),
            other => other,
        },
        size((white.width, white.height)),
    );
    lies.or(Some(up))
}

/// The size of the picture the camera itself sent for `scan`, when it is known.
fn sent(scan: &ScanData) -> Option<(u32, u32)> {
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    let whole = || (scan.stats.view.crop.is_none()).then_some((w, h));
    let turned = |(w, h)| {
        if scan.stats.view.quarter_turns() % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    };
    scan.stats.raw_size.or_else(|| whole().map(turned))
}

fn same_shape(a: (u32, u32), b: (u32, u32)) -> bool {
    let (x, y) = (
        f64::from(a.0) * f64::from(b.1),
        f64::from(b.0) * f64::from(a.1),
    );
    (x - y).abs() <= x.max(y) * 0.01
}

impl ScanStore {
    /// Looks at `raw`, a picture as the main camera sent it (never cut or turned): scans that
    /// waited to know its size follow, and one the camera cannot be showing any more is told by
    /// [`ScanStore::unfit`]. Call it every few seconds while the camera is on anyway.
    pub fn look_at(&mut self, camera: &str, raw: &Frame) {
        let size = (raw.width, raw.height);
        // A phone that is starting sends a small sign first, not its picture.
        if size.0 < 16 || size.1 < 16 {
            return;
        }
        self.note_raw_size(size);
        let scans: Vec<Arc<ScanData>> = self
            .taken()
            .filter(|s| super::eyes::is_camera(&s.stats.camera, camera))
            .collect();
        self.fits
            .said
            .retain(|id, _| scans.iter().any(|s| s.projector == *id));
        if scans.is_empty() {
            return;
        }
        let now = upright(bars(raw), size);
        for scan in scans {
            let id = scan.projector.clone();
            let cut = scan.stats.view.crop.is_some();
            let odd = match sent(&scan) {
                Some(was) if !same_shape(was, size) || (cut && was != size) => {
                    Some(Misfit::OtherPicture)
                }
                _ => {
                    let was = self.fits.shape(&scan);
                    // Too dark to tell: what was said stays.
                    if now.is_none() {
                        continue;
                    }
                    (was.is_some() && was != now).then_some(Misfit::PhoneTurned)
                }
            };
            match odd {
                None => {
                    self.fits.said.remove(&id);
                }
                Some(why) => {
                    let said = self.fits.said.entry(id).or_insert((why, 0));
                    *said = if said.0 == why {
                        (why, said.1.saturating_add(1))
                    } else {
                        (why, 1)
                    };
                }
            }
        }
    }
}

impl Fits {
    fn shape(&mut self, scan: &Arc<ScanData>) -> Option<bool> {
        let which = Arc::as_ptr(scan) as usize;
        match self.shapes.get(&scan.projector) {
            Some((of, shape)) if *of == which => *shape,
            _ => {
                let shape = scanned_upright(scan);
                self.shapes.insert(scan.projector.clone(), (which, shape));
                shape
            }
        }
    }

    /// What is wrong with the scan of `projector`, once enough looks agreed.
    pub(super) fn told(&self, projector: &str) -> Option<Misfit> {
        self.said
            .get(projector)
            .filter(|(_, looks)| *looks >= LOOKS)
            .map(|(why, _)| *why)
    }
}
