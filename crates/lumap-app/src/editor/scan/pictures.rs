//! The camera's stream as a row of pictures it held still. A scan that shows its patterns at a
//! steady pace (see `session/pipeline`) does not know when the camera will show each one: a
//! phone streamed to a busy computer runs many seconds behind, freezes, and then hurries to
//! catch up. What it can count on is the order. Every pattern the projector held is a picture
//! the camera holds too, however late and however briefly, and the pictures between them are
//! one pattern fading into the next. This watches the projector's light pixel by pixel
//! (`Detail`) and hands back each held picture once it is over, with its last frames to make a
//! photo from.

use super::detail::{Detail, FLIPPED};
use lumap_sources::Frame;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A frame may differ from each of the two before it by at most this share of the swing
/// between white and black for the picture to be holding still. A camera's noise stays under
/// it; a pattern fading in moves several times as far from one frame to the next but one.
const HELD: f64 = 0.04;
/// How long a picture may go on settling after the camera first holds it: phones smooth their
/// video over time, so a pattern is first held a little before it has finished fading in.
const SETTLING: Duration = Duration::from_millis(500);
/// A picture held this long is no passing thing (a pulse of autofocus, a hand through the
/// light): the picture before it is over for good.
const LASTING: Duration = Duration::from_millis(600);
/// Frames kept of each picture: the newest, whose median is its photo.
const KEPT: usize = 3;

/// One picture the camera held still.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    /// The watched pixels as the picture settled: what later frames are compared with.
    anchor: Vec<u8>,
    /// The watched pixels as last seen.
    pub sample: Vec<u8>,
    /// Its newest frames, oldest first.
    pub frames: Vec<Arc<Frame>>,
    /// When the camera first held it.
    pub since: Instant,
}

impl Picture {
    fn new(sample: Vec<u8>, frame: &Arc<Frame>, now: Instant) -> Self {
        Self {
            anchor: sample.clone(),
            sample,
            frames: vec![Arc::clone(frame)],
            since: now,
        }
    }

    /// Another frame of the same picture, `off` from what it settled as.
    fn keep(&mut self, sample: Vec<u8>, off: f64, frame: &Arc<Frame>, now: Instant) {
        let settling = now.duration_since(self.since) < SETTLING;
        if settling {
            self.anchor.clone_from(&sample);
        }
        // Past the half-way mark the next pattern may be starting to fade in: such frames
        // still belong to this picture, but not to its photo.
        if settling || off <= FLIPPED / 2.0 {
            if self.frames.len() == KEPT {
                self.frames.remove(0);
            }
            self.frames.push(Arc::clone(frame));
            self.sample = sample;
        }
    }
}

/// Splits the camera's frames into the pictures it held.
#[derive(Debug, Default)]
pub(super) struct Pictures {
    /// The watched pixels of the two frames before the newest.
    recent: VecDeque<Vec<u8>>,
    /// The picture before the current one, until the current one is known to be more than a
    /// passing change in it.
    before: Option<Picture>,
    current: Option<Picture>,
}

impl Pictures {
    /// Takes the camera's newest frame. Returns a picture once it is certainly over: the
    /// camera went on to hold something else, and either kept to that or moved on again.
    pub(super) fn see(
        &mut self,
        detail: &Detail,
        fresh: &Arc<Frame>,
        now: Instant,
    ) -> Option<Picture> {
        let sample = detail.sample(fresh)?;
        let held = self.recent.len() == 2
            && self
                .recent
                .iter()
                .all(|r| detail.differs(r, &sample) <= HELD);
        if self.recent.len() == 2 {
            self.recent.pop_front();
        }
        self.recent.push_back(sample.clone());
        if !held {
            return None;
        }
        if let Some(current) = &mut self.current {
            let off = detail.differs(&current.anchor, &sample);
            if off <= FLIPPED {
                current.keep(sample, off, fresh, now);
                let lasting = now.duration_since(current.since) >= LASTING;
                return if lasting { self.before.take() } else { None };
            }
        }
        // Something else holds. Back to the picture before: what came between was a pulse of
        // autofocus or a hand through the light, and no pattern is ever shown twice that way.
        if let Some(before) = &mut self.before {
            let off = detail.differs(&before.anchor, &sample);
            if off <= FLIPPED {
                before.keep(sample, off, fresh, now);
                self.current = self.before.take();
                return None;
            }
        }
        let over = self.before.take();
        self.before = self.current.take();
        self.current = Some(Picture::new(sample, fresh, now));
        over
    }

    /// The picture the camera is holding now, once it has held it long enough to last.
    pub(super) fn lasting(&self, now: Instant) -> Option<&Picture> {
        self.current
            .as_ref()
            .filter(|c| now.duration_since(c.since) >= LASTING)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::Gray;

    const CW: u32 = 128;
    const CH: u32 = 72;

    fn detail() -> Detail {
        let white = Gray::from_fn(CW, CH, |x, _| if x >= CW / 4 { 200 } else { 12 });
        let black = Gray::from_fn(CW, CH, |_, _| 10);
        let footprint = Gray::from_fn(CW, CH, |x, _| if x >= CW / 4 { 255 } else { 0 });
        Detail::new(&white, &black, &footprint).unwrap()
    }

    /// Stripes `width` camera pixels wide, `mix` of the way from one way round (0) to the
    /// other (1), at `gain` times the camera's usual exposure, with noise that differs from
    /// `seed` to `seed`.
    fn stripes(width: u32, mix: f64, gain: f64, seed: u32) -> Arc<Frame> {
        Arc::new(Frame::from_fn(CW, CH, |x, y| {
            let noise = f64::from((x * 7 + y * 13 + seed * 31) % 5) - 2.0;
            let up = (x / width).is_multiple_of(2);
            let (a, b) = if up { (200.0, 10.0) } else { (10.0, 200.0) };
            let v = if x >= CW / 4 {
                (a + (b - a) * mix) * gain + noise
            } else {
                12.0 + noise
            };
            let l = v.clamp(0.0, 255.0) as u8;
            [l, l, l, 255]
        }))
    }

    /// Feeds frames 33 ms apart from `t0 + start`, collecting the pictures that ended.
    fn feed(
        p: &mut Pictures,
        d: &Detail,
        t0: Instant,
        start: u32,
        frames: impl IntoIterator<Item = Arc<Frame>>,
    ) -> (Vec<Picture>, u32) {
        let mut over = Vec::new();
        let mut n = start;
        for f in frames {
            let now = t0 + Duration::from_millis(33) * n;
            over.extend(p.see(d, &f, now));
            n += 1;
        }
        (over, n)
    }

    #[test]
    fn each_pattern_held_is_one_picture_however_briefly() {
        let d = detail();
        let t0 = Instant::now();
        let mut p = Pictures::default();
        // Three patterns, the middle one for five frames only (a stream catching up).
        let (over, n) = feed(&mut p, &d, t0, 0, (0..30).map(|s| stripes(16, 0.0, 1.0, s)));
        assert!(over.is_empty());
        assert!(p.lasting(t0 + Duration::from_secs(1)).is_some());
        let (over, n) = feed(&mut p, &d, t0, n, (0..5).map(|s| stripes(8, 0.0, 1.0, s)));
        assert!(over.is_empty(), "the first may yet come back");
        let (over, n) = feed(&mut p, &d, t0, n, (0..30).map(|s| stripes(4, 0.0, 1.0, s)));
        // The first ended when the third began; the second once the third had lasted.
        assert_eq!(over.len(), 2);
        assert_eq!(over[0].since, t0 + Duration::from_millis(33) * 2);
        assert_eq!(over[0].frames.len(), KEPT);
        assert!(
            d.differs(
                &over[0].sample,
                &d.sample(&stripes(16, 0.0, 1.0, 9)).unwrap()
            ) < 0.03
        );
        assert!(
            d.differs(
                &over[1].sample,
                &d.sample(&stripes(8, 0.0, 1.0, 9)).unwrap()
            ) < 0.03
        );
        // A frame of another size (the camera restarted) is ignored.
        let odd = Arc::new(Frame::solid(64, 36, [255; 4]));
        assert!(p
            .see(&d, &odd, t0 + Duration::from_millis(33) * n)
            .is_none());
    }

    #[test]
    fn a_pattern_fading_in_is_one_picture_photographed_after_the_fade() {
        let d = detail();
        let t0 = Instant::now();
        let mut p = Pictures::default();
        let (_, n) = feed(&mut p, &d, t0, 0, (0..30).map(|s| stripes(16, 0.0, 1.0, s)));
        // The inverse fades in over fourteen frames, as a phone that smooths its video
        // shows it, then holds.
        let fade = (1..=14).map(|i| stripes(16, f64::from(i) / 14.0, 1.0, i));
        let (over, n) = feed(&mut p, &d, t0, n, fade);
        assert!(over.is_empty());
        let (over, n) = feed(&mut p, &d, t0, n, (0..30).map(|s| stripes(16, 1.0, 1.0, s)));
        assert_eq!(over.len(), 1, "the fade is not a picture of its own");
        // The photo of the first pattern holds none of the fade.
        let first = d.sample(&stripes(16, 0.0, 1.0, 3)).unwrap();
        assert!(d.differs(&over[0].sample, &first) < 0.03);
        // The second, once over, is photographed as it ended up.
        let (over, _) = feed(&mut p, &d, t0, n, (0..30).map(|s| stripes(4, 0.0, 1.0, s)));
        let last = d.sample(&stripes(16, 1.0, 1.0, 3)).unwrap();
        assert_eq!(over.len(), 1);
        assert!(d.differs(&over[0].sample, &last) < 0.03);
    }

    #[test]
    fn a_passing_change_and_a_change_of_exposure_are_not_new_pictures() {
        let d = detail();
        let t0 = Instant::now();
        let mut p = Pictures::default();
        let (_, n) = feed(&mut p, &d, t0, 0, (0..30).map(|s| stripes(4, 0.0, 1.0, s)));
        // Autofocus pulls the fine stripes to grey for a few frames, then lets them back.
        let (over, n) = feed(&mut p, &d, t0, n, (0..8).map(|s| stripes(4, 0.5, 1.0, s)));
        assert!(over.is_empty());
        let (over, n) = feed(&mut p, &d, t0, n, (0..30).map(|s| stripes(4, 0.0, 1.0, s)));
        assert!(over.is_empty(), "the same picture went on");
        // The phone then dims everything by a fifth, a little each frame.
        let dim = (0..30).map(|s| stripes(4, 0.0, 1.0 - f64::from(s) * 0.2 / 30.0, s));
        let (over, n) = feed(&mut p, &d, t0, n, dim);
        assert!(over.is_empty(), "the same picture, exposed differently");
        // The next pattern does end it, and its photo is from before the blur.
        let (over, _) = feed(&mut p, &d, t0, n, (0..30).map(|s| stripes(16, 0.0, 0.8, s)));
        assert_eq!(over.len(), 1);
        assert_eq!(over[0].since, t0 + Duration::from_millis(33) * 2);
    }
}
