//! Seeing fine stripes arrive. A thumbnail shows coarse stripes change; fine ones blur to the
//! same grey whichever way round they are, so those were photographed "on the clock", once the
//! camera's usual delay had passed. A phone streamed over Wi-Fi keeps to no usual delay: on a
//! busy computer its picture freezes for seconds and then runs behind, and a photo taken on
//! the clock shows the pattern before. At the camera's own resolution the same stripes still
//! flip whole pixels, so this watches the projector's light pixel by pixel: a pattern is
//! photographed once the camera is seen to show something new that has stopped changing.

use lumap_sources::Frame;
use lumap_vision::Gray;

/// How far the watched pixels must have moved, on average and as a share of the swing between
/// white and black, for the camera to be showing a different pattern. Stripes the camera
/// resolves at all move them several times this; its noise and a breath of focus do not.
const FLIPPED: f64 = 0.08;
/// The newest frame may differ from the one before it by at most this share of the change
/// since the pattern went up. A pattern still fading in (a phone smooths its video over a few
/// frames) is not here yet, and noise alone changes as much from frame to frame as it does
/// from the start.
const SETTLED: f64 = 0.2;
/// A pixel is watched when white lifts it at least this far above black.
const SWING: u8 = 8;
/// The fewest watched pixels worth judging by.
const ENOUGH: usize = 200;
/// Every this-many pixels each way are watched: stripes one camera pixel wide are beyond any
/// decoder, and a quarter of the pixels is a quarter of the work.
const STEP: usize = 2;

/// Stripes this clear in the pair before (see `sync::pair_contrast`) are sure to show when
/// another pattern replaces them, however fine that one is.
const SHOWS_WHEN_REPLACED: f64 = 0.2;
/// Stripes this clear in the pair before are still clear one step finer, so their inverse is
/// sure to show too. Below it the next step may be the first the camera cannot resolve.
const SHOWS_WHEN_INVERTED: f64 = 0.4;

/// True when the camera is sure to show a change as this stripe pattern goes up, so the scan
/// should wait to see it and not go by the clock. `coarser` is the contrast of the last pair
/// photographed on the same axis; the first pattern of an axis is too coarse to miss.
pub(super) fn sure_to_show(inverted: bool, coarser: Option<f64>) -> bool {
    let needed = if inverted {
        SHOWS_WHEN_INVERTED
    } else {
        SHOWS_WHEN_REPLACED
    };
    coarser.is_none_or(|c| c >= needed)
}

/// Same arrival expectation check for local second-pass stripes of width `stripe_px`.
pub(super) fn sure_to_show_local(inverted: bool, stripe_px: u32, coarser: Option<f64>) -> bool {
    if stripe_px < 4 {
        return false;
    }
    sure_to_show(inverted, coarser)
}

/// The projector's light in the camera's picture, pixel by pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Detail {
    size: (u32, u32),
    /// Where each watched pixel starts in a camera frame's bytes.
    at: Vec<u32>,
    /// White minus black summed over them: what all of them flipping would change.
    range: u64,
    /// The watched pixels as the camera showed them when the pattern went up.
    reference: Option<Vec<u8>>,
    /// The same for the frame before the newest.
    previous: Option<Vec<u8>>,
}

impl Detail {
    /// From the white and black photos and the framing check's footprint (255 where the
    /// projector's light lands). `None` when too little of the picture is lit to judge by.
    pub(super) fn new(white: &Gray, black: &Gray, footprint: &Gray) -> Option<Self> {
        let (w, h) = (footprint.width as usize, footprint.height as usize);
        let n = footprint.data.len();
        if n != w * h || white.data.len() != n || black.data.len() != n {
            return None;
        }
        let mut at = Vec::new();
        let mut range = 0_u64;
        for y in (0..h).step_by(STEP) {
            for x in (0..w).step_by(STEP) {
                let i = y * w + x;
                let swing = white.data[i].saturating_sub(black.data[i]);
                if footprint.data[i] > 0 && swing >= SWING {
                    at.push(u32::try_from(i * 4).ok()?);
                    range += u64::from(swing);
                }
            }
        }
        (at.len() >= ENOUGH).then_some(Self {
            size: (footprint.width, footprint.height),
            at,
            range,
            reference: None,
            previous: None,
        })
    }

    /// Variant scoped to active second-pass cell regions `[x, y, w, h]` in camera pixels so
    /// unrelated motion outside those cells never triggers false arrival.
    pub(super) fn for_cells(
        white: &Gray,
        black: &Gray,
        footprint: &Gray,
        regions: &[[u32; 4]],
    ) -> Option<Self> {
        let (w, h) = (footprint.width as usize, footprint.height as usize);
        let n = footprint.data.len();
        if n != w * h || white.data.len() != n || black.data.len() != n || regions.is_empty() {
            return None;
        }
        let mut at = Vec::new();
        let mut range = 0_u64;
        for y in (0..h).step_by(STEP) {
            for x in (0..w).step_by(STEP) {
                let inside = regions.iter().any(|&[rx, ry, rw, rh]| {
                    let (xu, yu) = (x as u32, y as u32);
                    xu >= rx && xu < rx.saturating_add(rw) && yu >= ry && yu < ry.saturating_add(rh)
                });
                if !inside {
                    continue;
                }
                let i = y * w + x;
                let swing = white.data[i].saturating_sub(black.data[i]);
                if footprint.data[i] > 0 && swing >= SWING {
                    at.push(u32::try_from(i * 4).ok()?);
                    range += u64::from(swing);
                }
            }
        }
        (at.len() >= ENOUGH / 4).then_some(Self {
            size: (footprint.width, footprint.height),
            at,
            range,
            reference: None,
            previous: None,
        })
    }

    /// The watched pixels of a frame, as brightness. `None` for a frame of another size.
    fn sample(&self, f: &Frame) -> Option<Vec<u8>> {
        if (f.width, f.height) != self.size {
            return None;
        }
        self.at
            .iter()
            .map(|&i| {
                let p = f.rgba.get(i as usize..i as usize + 3)?;
                Some(
                    ((u32::from(p[0]) * 54 + u32::from(p[1]) * 183 + u32::from(p[2]) * 19) >> 8)
                        as u8,
                )
            })
            .collect()
    }

    /// How far the watched pixels moved between two samples: 0 for the same picture, near 1 for
    /// clear stripes turned inside out.
    fn moved(&self, a: &[u8], b: &[u8]) -> f64 {
        let sum: u64 = a
            .iter()
            .zip(b)
            .map(|(x, y)| u64::from(x.abs_diff(*y)))
            .sum();
        sum as f64 / self.range.max(1) as f64
    }

    /// A pattern just went up; `showing` is the camera's newest frame at that moment. With
    /// none, the first frame seen afterwards is what later ones are compared with.
    pub(super) fn pattern_up(&mut self, showing: Option<&Frame>) {
        self.reference = showing.and_then(|f| self.sample(f));
        self.previous = None;
    }

    /// Takes the camera's newest frame; true once it shows something other than what was up
    /// when the pattern went up, and has stopped changing.
    pub(super) fn arrived(&mut self, fresh: &Frame) -> bool {
        let Some(now) = self.sample(fresh) else {
            return false;
        };
        let Some(reference) = &self.reference else {
            self.reference = Some(now);
            return false;
        };
        let since_up = self.moved(reference, &now);
        let since_last = self.previous.as_ref().map(|p| self.moved(p, &now));
        self.previous = Some(now);
        since_up > FLIPPED && since_last.is_some_and(|l| l <= since_up * SETTLED)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const CW: u32 = 128;
    const CH: u32 = 72;

    /// The projector lights the right three quarters of the camera's picture.
    fn lit(x: u32) -> bool {
        x >= CW / 4
    }

    fn photos() -> (Gray, Gray, Gray) {
        let white = Gray::from_fn(CW, CH, |x, _| if lit(x) { 200 } else { 12 });
        let black = Gray::from_fn(CW, CH, |_, _| 10);
        let footprint = Gray::from_fn(CW, CH, |x, _| if lit(x) { 255 } else { 0 });
        (white, black, footprint)
    }

    /// Stripes `width` camera pixels wide at `contrast` (1 = white to black) around mid grey,
    /// with a little noise that differs from `seed` to `seed`, and a television flickering in
    /// the part of the picture the projector does not light.
    fn stripes(width: u32, inverted: bool, contrast: f64, seed: u32) -> Frame {
        Frame::from_fn(CW, CH, |x, y| {
            let noise = f64::from((x * 7 + y * 13 + seed * 31) % 5) - 2.0;
            let v = if lit(x) {
                let up = (x / width).is_multiple_of(2) != inverted;
                105.0 + if up { 95.0 } else { -95.0 } * contrast + noise
            } else {
                f64::from((seed * 97 + y) % 200)
            };
            let l = v.clamp(0.0, 255.0) as u8;
            [l, l, l, 255]
        })
    }

    #[test]
    fn fine_stripes_are_seen_to_arrive_once_they_hold() {
        let (white, black, footprint) = photos();
        let mut d = Detail::new(&white, &black, &footprint).unwrap();
        // Stripes two camera pixels wide: a thumbnail cannot tell them from their inverse.
        d.pattern_up(Some(&stripes(2, false, 0.5, 0)));
        // The camera still shows the old pattern, with new noise and a busy television.
        assert!(!d.arrived(&stripes(2, false, 0.5, 1)));
        assert!(!d.arrived(&stripes(2, false, 0.5, 2)));
        // The inverse appears: a change, but it has to hold for a frame first.
        assert!(!d.arrived(&stripes(2, true, 0.5, 3)));
        assert!(d.arrived(&stripes(2, true, 0.5, 4)));
        // A frozen picture never arrives, however long it is watched.
        d.pattern_up(Some(&stripes(2, true, 0.5, 4)));
        for _ in 0..50 {
            assert!(!d.arrived(&stripes(2, true, 0.5, 4)));
        }
        // A pattern fading in over several frames arrives when the fade is over.
        d.pattern_up(Some(&stripes(4, false, 0.6, 5)));
        for (step, contrast) in [0.3, 0.0, -0.3, -0.6].into_iter().enumerate() {
            assert!(
                !d.arrived(&stripes(4, false, contrast, 6 + step as u32)),
                "still fading at {contrast}"
            );
        }
        assert!(d.arrived(&stripes(4, false, -0.6, 20)));
    }

    #[test]
    fn noise_and_stripes_too_faint_to_read_are_not_an_arrival() {
        let (white, black, footprint) = photos();
        let mut d = Detail::new(&white, &black, &footprint).unwrap();
        // Stripes at a twentieth of the range: nothing a decoder could use, nothing to wait for.
        d.pattern_up(Some(&stripes(2, false, 0.05, 0)));
        for seed in 1..20 {
            assert!(!d.arrived(&stripes(2, true, 0.05, seed)));
        }
        // With no frame when the pattern went up, the first one seen is the comparison.
        d.pattern_up(None);
        assert!(!d.arrived(&stripes(2, false, 0.5, 1)));
        assert!(!d.arrived(&stripes(2, false, 0.5, 2)));
        assert!(!d.arrived(&stripes(2, true, 0.5, 3)));
        assert!(d.arrived(&stripes(2, true, 0.5, 4)));
        // A frame of another size (the camera restarted at another resolution) is ignored.
        assert!(!d.arrived(&Frame::solid(64, 36, [255; 4])));
    }

    #[test]
    fn too_little_light_is_not_watched() {
        let (white, black, footprint) = photos();
        // A footprint of a few pixels, a projector that barely lifts the picture, and photos
        // that do not match the footprint's size.
        let speck = Gray::from_fn(CW, CH, |x, y| if x < 6 && y < 6 { 255 } else { 0 });
        assert!(Detail::new(&white, &black, &speck).is_none());
        let faint = Gray::from_fn(CW, CH, |_, _| 14);
        assert!(Detail::new(&faint, &black, &footprint).is_none());
        assert!(Detail::new(&Gray::new(4, 4), &black, &footprint).is_none());
        assert!(Detail::new(&white, &black, &footprint).is_some());
    }

    #[test]
    fn a_change_is_expected_where_the_stripes_before_were_clear() {
        // The first pattern of an axis is coarse: always.
        assert!(sure_to_show(false, None));
        assert!(sure_to_show(true, None));
        // Clear stripes vanish visibly whatever replaces them; their inverse one step finer
        // is only sure to show when they were clearer still.
        assert!(sure_to_show(false, Some(0.25)));
        assert!(!sure_to_show(true, Some(0.25)));
        assert!(sure_to_show(true, Some(0.45)));
        // Stripes already too fine to see: nothing to wait for.
        assert!(!sure_to_show(false, Some(0.07)));
        assert!(!sure_to_show(true, Some(0.07)));
        // Local second-pass stripes skip widths below 4 px.
        assert!(!sure_to_show_local(false, 2, Some(0.6)));
        assert!(sure_to_show_local(false, 8, Some(0.6)));
    }

    #[test]
    fn cell_scoped_detail_watches_only_active_second_pass_regions() {
        let (white, black, footprint) = photos();
        let d = Detail::for_cells(&white, &black, &footprint, &[[64, 0, 64, 72]]).unwrap();
        assert!(!d.at.is_empty());
        assert!(Detail::for_cells(&white, &black, &footprint, &[]).is_none());
        assert!(Detail::for_cells(&white, &black, &footprint, &[[0, 0, 4, 4]]).is_none());
    }
}
