//! People's shadows steadied over time. The camera's mask of who stands in the light is
//! noisy: the pixels along a shadow's border come and go from one picture to the next, and an
//! effect that draws that border, or answers to someone stepping in or out, fizzes round a
//! person who is standing still. A [`SteadyMask`] follows the camera's mask with a short lag,
//! reads each pixel with the eight round it (the noise of one is not that of its neighbours)
//! and has two thresholds, so a pixel changes side only once the camera has meant it for a
//! while. It stays hard-edged: `shadowplay` has a soft silhouette of its own for its fills.
//!
//! Part of the effects' shared kit ([`super::fx_kit`]). Nothing here allocates once it runs.

use crate::image::Gray;

/// How long the steadied mask takes to follow the camera's, in seconds (the time constant of
/// the lag: a shadow that appears is in the mask about 0.14 s later, its rim a little after).
const SETTLE: f32 = 0.15;
/// A pixel joins the mask once its level passes this: under the 6 of 9 marked pixels round
/// one on a straight border, so that the border itself is in the mask...
const JOIN: f32 = 0.6;
/// ...and leaves it once its level falls under this: over the 3 of 9 round the pixel outside.
const LEAVE: f32 = 0.4;
/// A level this near where it is going is there.
const THERE: f32 = 0.004;

/// A mask that follows the camera's over time (see the module's notes). One per effect that
/// reads people's shadows; give it every frame's mask with [`SteadyMask::settle`].
#[derive(Debug, Clone, Default)]
pub struct SteadyMask {
    /// This frame's mask from the camera, 0 or 1.
    raw: Vec<u8>,
    /// How much each pixel and those round it have been in the camera's mask lately, 0 to 1.
    level: Vec<f32>,
    out: Gray,
    /// Nothing seen yet: the next mask is taken as it is.
    fresh: bool,
    /// Some level is above nothing.
    busy: bool,
}

impl SteadyMask {
    /// A blank mask `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let n = width as usize * height as usize;
        Self {
            raw: vec![0; n],
            level: vec![0.0; n],
            out: Gray::new(width, height),
            fresh: true,
            busy: false,
        }
    }

    /// Takes this frame's mask from the camera, `dt` real seconds after the last, and gives
    /// back the steadied one (0 or 255). A mask of another size reads as nobody there. The
    /// first mask after [`SteadyMask::new`] or [`SteadyMask::clear`] is taken as it is.
    pub fn settle(&mut self, raw: &Gray, dt: f32) -> &Gray {
        let fits = raw.width == self.out.width
            && raw.height == self.out.height
            && raw.data.len() == self.level.len();
        self.settle_with(dt, |i| fits && raw.data[i] > 0);
        &self.out
    }

    /// As [`SteadyMask::settle`], for a mask read some other way: `marked(i)` says whether
    /// someone's shadow is over pixel `i` (row by row) this frame.
    pub fn settle_with(&mut self, dt: f32, marked: impl Fn(usize) -> bool) {
        let mut anyone = false;
        for (i, raw) in self.raw.iter_mut().enumerate() {
            let on = marked(i);
            *raw = u8::from(on);
            anyone |= on;
        }
        let fresh = std::mem::take(&mut self.fresh);
        if !anyone && !self.busy {
            return;
        }
        let k = if fresh {
            1.0
        } else if dt.is_finite() && dt > 0.0 {
            1.0 - (-dt / SETTLE).exp()
        } else {
            0.0
        };
        let (w, h) = (self.out.width as usize, self.out.height as usize);
        let raw = &self.raw;
        let row = |y: usize| &raw[y * w..(y + 1) * w];
        let mut busy = false;
        for y in 0..h {
            // The three rows round this one, the frame's border repeated outside it.
            let (above, here, below) = (row(y.saturating_sub(1)), row(y), row((y + 1).min(h - 1)));
            let column = |x: usize| above[x] + here[x] + below[x];
            let (mut left, mut middle) = (column(0), column(0));
            for (x, &mark) in here.iter().enumerate() {
                let right = column((x + 1).min(w - 1));
                let goal = f32::from(left + middle + right) / 9.0;
                (left, middle) = (middle, right);
                let i = y * w + x;
                let level = &mut self.level[i];
                *level += (goal - *level) * k;
                if (goal - *level).abs() < THERE {
                    *level = goal;
                }
                let out = &mut self.out.data[i];
                if fresh {
                    *out = mark * 255;
                } else if *level > JOIN {
                    *out = 255;
                } else if *level < LEAVE {
                    *out = 0;
                }
                busy |= *level > 0.0;
            }
        }
        self.busy = busy;
    }

    /// Forgets everyone: a blank mask, and the next one given is taken as it is.
    pub fn clear(&mut self) {
        if self.busy {
            self.level.fill(0.0);
            self.out.data.fill(0);
            self.busy = false;
        }
        self.fresh = true;
    }

    /// Whether pixel `i` (row by row) is in the steadied mask.
    #[must_use]
    pub fn on(&self, i: usize) -> bool {
        self.out.data.get(i).is_some_and(|v| *v > 0)
    }

    /// The room its buffers hold: unchanged from one frame to the next.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.raw.capacity() + self.level.capacity() + self.out.data.capacity()
    }
}

/// The pixels on the border of what `mask` marks, in order: marked, with a clear pixel beside
/// them (left, right, above or below).
#[cfg(test)]
pub(crate) fn border(mask: &Gray) -> Vec<u32> {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let d = &mask.data;
    (0..w * h)
        .filter(|&i| {
            let (x, y) = (i % w, i / w);
            d[i] > 0
                && ((x > 0 && d[i - 1] == 0)
                    || (x + 1 < w && d[i + 1] == 0)
                    || (y > 0 && d[i - w] == 0)
                    || (y + 1 < h && d[i + w] == 0))
        })
        .map(|i| i as u32)
        .collect()
}

/// Someone standing still at the middle of a `w` by `h` frame as a noisy camera sees them in
/// picture `frame`: an oval whose border the noise moves by a pixel or two, differently in
/// every picture.
#[cfg(test)]
pub(crate) fn noisy_person(w: u32, h: u32, frame: u64) -> Gray {
    Gray::from_fn(w, h, |x, y| {
        let (rx, ry) = (w as f32 / 8.0, h as f32 / 2.6);
        let d = ((x as f32 - w as f32 / 2.0) / rx).hypot((y as f32 - h as f32 / 2.0) / ry);
        let mut n =
            (u64::from(x) * 73_856_093) ^ (u64::from(y) * 19_349_663) ^ (frame * 83_492_791);
        n ^= n >> 13;
        n = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let noise = ((n >> 40) & 0xFF) as f32 / 255.0 - 0.5;
        if d + noise * 0.12 < 1.0 {
            255
        } else {
            0
        }
    })
}

/// How many pixels are in one of `a` and `b` and not the other (both sorted).
#[cfg(test)]
pub(crate) fn changed(a: &[u32], b: &[u32]) -> usize {
    let only = |p: &[u32], q: &[u32]| p.iter().filter(|i| q.binary_search(i).is_err()).count();
    only(a, b) + only(b, a)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_noisy_still_person_has_a_steady_outline() {
        let (w, h) = (160, 90);
        let mut steady = SteadyMask::new(w, h);
        let caps = steady.capacity();
        // Let it settle on the person for a second, then watch two seconds at 30 a second.
        for f in 0..30 {
            steady.settle(&noisy_person(w, h, f), 1.0 / 30.0);
        }
        let (mut raw_was, mut steady_was) = (border(&noisy_person(w, h, 29)), border(&steady.out));
        let outline = steady_was.len();
        let (mut raw_moved, mut steady_moved) = (0, 0);
        for f in 30..90 {
            let raw = noisy_person(w, h, f);
            let now = border(&raw);
            raw_moved += changed(&raw_was, &now);
            raw_was = now;
            let now = border(steady.settle(&raw, 1.0 / 30.0));
            steady_moved += changed(&steady_was, &now);
            steady_was = now;
        }
        // The camera's own outline (some 230 px, ragged) changes by about 250 px a
        // frame; the steadied one (some 160) by about one.
        assert!((140..200).contains(&outline), "{outline}");
        assert!(
            raw_moved > 60 * 100,
            "the camera's outline moved {raw_moved}"
        );
        assert!(
            steady_moved < 60 * 2,
            "the steadied outline moved {steady_moved}"
        );
        assert_eq!(steady.capacity(), caps, "no buffer grew");
    }

    #[test]
    fn a_camera_slower_than_the_picture_is_steadied_too() {
        // 15 pictures a second, each read by two frames of 30.
        let (w, h) = (160, 90);
        let mut steady = SteadyMask::new(w, h);
        let (mut raw_moved, mut steady_moved) = (0, 0);
        let (mut raw_was, mut steady_was) = (Vec::new(), Vec::new());
        for f in 0..120 {
            let raw = noisy_person(w, h, f / 2);
            let now = border(&raw);
            let held = border(steady.settle(&raw, 1.0 / 30.0));
            if f >= 60 {
                raw_moved += changed(&raw_was, &now);
                steady_moved += changed(&steady_was, &held);
            }
            (raw_was, steady_was) = (now, held);
        }
        assert!(
            steady_moved * 20 < raw_moved,
            "{steady_moved} of {raw_moved}"
        );
    }

    #[test]
    fn it_follows_someone_in_and_out_within_a_fifth_of_a_second() {
        let (w, h) = (40, 20);
        let person = Gray::from_fn(w, h, |x, _| if x < 10 { 255 } else { 0 });
        let nobody = Gray::new(w, h);
        let mut steady = SteadyMask::new(w, h);
        // The first mask is taken as it is, with no time gone.
        assert_eq!(steady.settle(&person, 0.0), &person);
        assert!(steady.on(0) && !steady.on(15) && !steady.on(9999));
        // They leave: still there at 0.1 s, gone by 0.2 s.
        let dt = 1.0 / 60.0;
        for _ in 0..6 {
            steady.settle(&nobody, dt);
        }
        assert!(steady.on(0), "still there at 0.1 s");
        for _ in 0..6 {
            steady.settle(&nobody, dt);
        }
        assert!(!steady.on(0), "gone at 0.2 s");
        // And back, from nothing, as slowly; the border itself a little later.
        for _ in 0..90 {
            steady.settle(&nobody, dt);
        }
        for _ in 0..6 {
            steady.settle(&person, dt);
        }
        assert!(!steady.on(0));
        for _ in 0..6 {
            steady.settle(&person, dt);
        }
        assert!(steady.on(0));
        for _ in 0..60 {
            steady.settle(&person, dt);
        }
        assert_eq!(
            steady.out, person,
            "the whole of a clean shadow, no more and no less"
        );
        // One picture without them at a slow camera's pace (0.1 s) leaves the body of the
        // shadow in; its border, which has less to fall, may go and come back.
        steady.settle(&nobody, 0.1);
        assert!(steady.on(0), "one picture without them");
        steady.settle(&person, 0.1);
        // A stopped clock holds the mask; a mask of another size is nobody.
        steady.settle(&nobody, 0.0);
        steady.settle(&nobody, f32::NAN);
        assert!(steady.on(0));
        for _ in 0..80 {
            steady.settle(&Gray::new(3, 3), dt);
        }
        assert_eq!(steady.out, nobody);
        // Settled on nobody, it does no work (and stays blank).
        steady.settle(&nobody, dt);
        assert!(!steady.busy);
        // Cleared, the next mask is taken as it is again.
        steady.settle(&person, dt);
        steady.clear();
        assert_eq!(steady.out, nobody);
        assert_eq!(steady.settle(&person, 0.0), &person);
        steady.clear();
        steady.clear();
        assert_eq!(SteadyMask::default().settle(&person, dt).data.len(), 0);
    }
}
