//! Keeping a scan in step with a camera that lags. The projector changes pattern at once; the
//! camera shows it some time later (a webcam a frame or two, a phone streamed over Wi-Fi up to
//! a second, and not the same every time). This module answers three questions from small grey
//! thumbnails of the camera's frames: has the new pattern arrived, is the picture holding
//! still, and how long is this camera's delay.
//!
//! Once the projection is found (the white and black photos), only the part of the picture the
//! projector lights is watched: a television, a window or a person elsewhere in the camera's
//! view neither looks like a pattern arriving nor keeps the picture from ever holding still.

use lumap_core::words::count;
use lumap_sources::Frame;
use lumap_vision::Gray;
use std::time::Duration;

/// Thumbnail width and height: enough to see a pattern change, cheap to compare every frame.
pub(super) const THUMB: (u32, u32) = (80, 45);
/// How different in shape (1 - correlation) the camera's picture must become to count as the
/// new pattern arriving. Auto-exposure makes the whole picture brighter or darker, which keeps
/// the correlation near 1; a new stripe pattern moves where the light is.
const CHANGED: f64 = 0.15;
/// Change in shape (1 - correlation) between frames below which the picture is holding still.
const STEADY_SHAPE: f64 = 0.02;
/// Mean change of the softened picture, in brightness levels, below which nothing moved even
/// when the watched area is too even for its shape to be compared.
const STEADY_LEVELS: f64 = 1.5;
/// Maximum change in edge energy between consecutive photos. Phone autofocus changes edge
/// energy sharply even when neither the phone nor the projected pattern moved.
const STEADY_FOCUS: f64 = 0.12;
/// Mean brightness change between frames below which the picture is holding still.
const STEADY: f64 = 7.5;
/// The fewest watched thumbnail pixels worth trusting on their own.
const WATCH_MIN: usize = 40;
/// The longest wait for the camera to show a new pattern before the lag is known. Phone cameras
/// streamed as webcams can lag by most of a second.
pub(super) const FIRST_WAIT: Duration = Duration::from_millis(2500);
/// Once the lag is known, a pattern the camera shows no change for (stripes finer than the
/// camera can see) is photographed after at least this much more than the lag.
const LAG_MARGIN: Duration = Duration::from_millis(250);
/// The most a jittery camera can stretch that margin.
const JITTER_CAP: Duration = Duration::from_secs(2);
/// Lags measured before their spread means anything.
const JITTER_SAMPLES: usize = 5;
/// What the projector lit must dim to, against how the rest of the picture dimmed, for its
/// light to count as gone. Exposure settling leaves the two alike (1, or above it where the
/// white was clipped); even a weak projector in a bright room falls below this.
const DARKENED: f64 = 0.85;
/// A drop this deep in what was brightest is the light going out whatever the rest did: a
/// projection that fills the camera's view dims all of it alike.
const DEEP: f64 = 0.5;

/// A small grey version of a camera frame.
pub(super) fn thumbnail(f: &Frame) -> Vec<u8> {
    let (tw, th) = THUMB;
    let mut out = Vec::with_capacity((tw * th) as usize);
    for ty in 0..th {
        for tx in 0..tw {
            let x = (u64::from(tx) * u64::from(f.width) / u64::from(tw)) as usize;
            let y = (u64::from(ty) * u64::from(f.height) / u64::from(th)) as usize;
            let i = (y * f.width as usize + x) * 4;
            let p = f.rgba.get(i..i + 3).unwrap_or(&[0, 0, 0]);
            let l = (u32::from(p[0]) * 54 + u32::from(p[1]) * 183 + u32::from(p[2]) * 19) >> 8;
            out.push(l as u8);
        }
    }
    out
}

/// The part of the camera's picture the projector lights, at thumbnail size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Watch {
    mask: Vec<bool>,
}

impl Watch {
    /// From the framing check's footprint (255 where the projector's light lands). `None` when
    /// too little of the picture is lit to judge by it alone.
    pub(super) fn from_footprint(footprint: &Gray) -> Option<Self> {
        let (tw, th) = THUMB;
        if footprint.width == 0 || footprint.height == 0 {
            return None;
        }
        let mask: Vec<bool> = (0..th)
            .flat_map(|ty| (0..tw).map(move |tx| (tx, ty)))
            .map(|(tx, ty)| {
                let x = (u64::from(tx) * u64::from(footprint.width) / u64::from(tw)) as u32;
                let y = (u64::from(ty) * u64::from(footprint.height) / u64::from(th)) as u32;
                footprint.get(x, y) > 0
            })
            .collect();
        (mask.iter().filter(|m| **m).count() >= WATCH_MIN).then_some(Self { mask })
    }

    /// The watched pixels of a thumbnail, in order.
    fn pick(&self, v: &[u8]) -> Vec<u8> {
        v.iter()
            .zip(&self.mask)
            .filter(|(_, m)| **m)
            .map(|(p, _)| *p)
            .collect()
    }

    fn covers(&self, i: usize) -> bool {
        self.mask.get(i).copied().unwrap_or(false)
    }
}

/// A thumbnail of a grey photo, sampled like [`thumbnail`].
pub(super) fn thumbnail_of(photo: &Gray) -> Vec<u8> {
    let (tw, th) = THUMB;
    if photo.width == 0 || photo.height == 0 {
        return Vec::new();
    }
    (0..th)
        .flat_map(|ty| (0..tw).map(move |tx| (tx, ty)))
        .map(|(tx, ty)| {
            let x = (u64::from(tx) * u64::from(photo.width) / u64::from(tw)) as u32;
            let y = (u64::from(ty) * u64::from(photo.height) / u64::from(th)) as u32;
            photo.get(x, y)
        })
        .collect()
}

/// Has the projector's light gone out since the white photo? After white a phone's exposure
/// keeps settling for seconds, which changes the picture's shape as much as a pattern does,
/// but it dims everything alike (and what was clipped least of all). The projector going black
/// dims what it lit far more than the rest, or, where its light fills the camera's view, by
/// more than half. Compares how much the brightest three tenths of the white photo dimmed with
/// how much its darker half did; `None` when there is too little of either to tell.
pub(super) fn darkened(white: &[u8], now: &[u8]) -> Option<bool> {
    if white.len() != now.len() || white.len() < 4 * WATCH_MIN {
        return None;
    }
    let (w, n) = (softened(white), softened(now));
    let mut levels = w.clone();
    levels.sort_unstable();
    let at = |q: usize| levels[(levels.len() - 1) * q / 100];
    let (dim, bright) = (at(50), at(70));
    if bright < 24 || bright <= dim {
        return None;
    }
    let ratio = |a: u8, b: u8| (f64::from(b) + 1.0) / (f64::from(a) + 1.0);
    let quantile = |mut v: Vec<f64>, q: usize| {
        v.sort_by(f64::total_cmp);
        v.get(v.len().saturating_sub(1) * q / 100).copied()
    };
    let pairs = || w.iter().zip(&n);
    let lit: Vec<f64> = pairs()
        .filter(|(a, _)| **a >= bright)
        .map(|(a, b)| ratio(*a, *b))
        .collect();
    let rest: Vec<f64> = pairs()
        .filter(|(a, _)| **a <= dim)
        .map(|(a, b)| ratio(*a, *b))
        .collect();
    if lit.len() < WATCH_MIN || rest.len() < WATCH_MIN {
        return None;
    }
    let (lit, rest) = (quantile(lit, 25)?, quantile(rest, 50)?);
    Some(lit < DEEP || lit < DARKENED * rest)
}

/// How much more the part of the picture that changed most must have changed than the middle
/// of it, as a logarithm of the brightness ratio (about a tenth brighter or dimmer), for the
/// projector's light to have come on or gone out.
const LIT: f64 = 0.1;
/// The whole picture changing by this much (doubling or halving) is the projector's light too:
/// a projection that fills the camera's view leaves no rest to compare with.
const LIT_ALL: f64 = 0.69;

/// Did the projector's light come on (`Some(true)`) or go out (`Some(false)`) between two
/// thumbnails? Light coming on brightens a part of the picture far more than the rest changes;
/// exposure settling moves everything alike. Compares the twentieth of the picture that
/// brightened most and the twentieth that dimmed most with how the middle of it changed.
/// `None` when neither stands out: nothing happened, or nothing this camera can tell apart.
pub(super) fn lit(before: &[u8], now: &[u8]) -> Option<bool> {
    if before.len() != now.len() || before.len() < 4 * WATCH_MIN {
        return None;
    }
    let mut change: Vec<f64> = softened(before)
        .iter()
        .zip(softened(now))
        .map(|(b, n)| ((f64::from(n) + 8.0) / (f64::from(*b) + 8.0)).ln())
        .collect();
    change.sort_by(f64::total_cmp);
    let part = (change.len() / 20).max(1);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let middle = change[change.len() / 2];
    if middle.abs() >= LIT_ALL {
        return Some(middle > 0.0);
    }
    let rose = mean(&change[change.len() - part..]) - middle;
    let fell = middle - mean(&change[..part]);
    if rose >= LIT && rose >= 2.0 * fell {
        Some(true)
    } else if fell >= LIT && fell >= 2.0 * rose {
        Some(false)
    } else {
        None
    }
}

fn picked(v: &[u8], watch: Option<&Watch>) -> Vec<u8> {
    watch.map_or_else(|| v.to_vec(), |w| w.pick(v))
}

/// True when plain white (`white`) or black has come since `reference` by its light alone:
/// what the projector lights rose (or fell) against the rest. In daylight the room's own shape
/// rules the picture and a phone turns its exposure down as the projector comes on, so the
/// shape test ([`arrived`]) can miss a white that is plainly there.
pub(super) fn light_arrived(white: bool, reference: &[u8], now: &[u8]) -> bool {
    lit(reference, now) == Some(white)
}

/// True when the camera's picture has taken a new shape since `reference`: the pattern that is
/// up has arrived. Judged at a deliberately defocused scale: a phone hunting focus can make
/// every edge change without the projected pattern having reached the camera yet.
pub(super) fn arrived(reference: &[u8], now: &[u8], watch: Option<&Watch>) -> bool {
    change(reference, now, watch) > CHANGED
}

/// How much the picture's shape changed, 0 (the same) to 2 (inverted), where it is watched.
pub(super) fn change(reference: &[u8], now: &[u8], watch: Option<&Watch>) -> f64 {
    let (a, b) = (softened(reference), softened(now));
    reshaped(&picked(&a, watch), &picked(&b, watch))
}

/// True when two frames in a row agree: low-frequency structure and brightness hold, and
/// autofocus has stopped changing edge energy.
pub(super) fn still(previous: &[u8], now: &[u8], watch: Option<&Watch>) -> bool {
    let (a, b) = (
        picked(&softened(previous), watch),
        picked(&softened(now), watch),
    );
    let same_shape =
        reshaped(&a, &b) < STEADY_SHAPE || (watch.is_some() && difference(&a, &b) < STEADY_LEVELS);
    same_shape
        && difference(&picked(previous, watch), &picked(now, watch)) < STEADY
        && focus_change(previous, now, watch) < STEADY_FOCUS
}

/// How long the places that are not burnt must keep their brightness before a burnt picture
/// counts as still: two frames of a camera lowering its exposure slowly look alike.
pub(super) const HOLD: Duration = Duration::from_millis(500);
/// The least a place brightens to count as lit by the projector.
const ROSE: u8 = 24;
/// How much the places that are not burnt may brighten or dim over [`HOLD`].
const HELD: f64 = 0.03;

/// The share of what lit up between two thumbnails that is burnt (pure white) in the second.
/// 0 when too little lit up to tell.
pub(super) fn burnt(before: &[u8], now: &[u8]) -> f64 {
    let lit = || {
        before
            .iter()
            .zip(now)
            .filter(|(b, n)| n.saturating_sub(**b) >= ROSE)
    };
    let count = lit().count();
    if count < WATCH_MIN {
        return 0.0;
    }
    let white = lit()
        .filter(|(_, n)| **n >= lumap_vision::framing::BURNT)
        .count();
    white as f64 / count as f64
}

/// Whether the places of two thumbnails that are neither burnt nor black kept their
/// brightness. `None` when there are too few of them to tell.
pub(super) fn rest_held(before: &[u8], now: &[u8]) -> Option<bool> {
    let tells = |v: u8| (12..lumap_vision::framing::BURNT).contains(&v);
    let (mut a, mut b, mut n) = (0_u32, 0_u32, 0_usize);
    for (&x, &y) in before.iter().zip(now) {
        if tells(x) && tells(y) {
            a += u32::from(x);
            b += u32::from(y);
            n += 1;
        }
    }
    (n >= WATCH_MIN).then(|| (f64::from(b) / f64::from(a) - 1.0).abs() < HELD)
}

/// How differently two thumbnails are lit, ignoring overall brightness: 1 minus their
/// correlation (0 = the same picture, however bright; 1 = unrelated; up to 2 = inverted). Two
/// flat pictures have no shape to compare, so their mean brightness difference decides.
pub(super) fn reshaped(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 1.0;
    }
    let n = a.len() as f64;
    let mean = |v: &[u8]| v.iter().map(|&x| f64::from(x)).sum::<f64>() / n;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (dx, dy) = (f64::from(x) - ma, f64::from(y) - mb);
        ab += dx * dy;
        aa += dx * dx;
        bb += dy * dy;
    }
    // Below about two brightness levels of spread, a picture is flat (a black frame).
    let flat = 4.0 * n;
    if aa < flat || bb < flat {
        return ((ma - mb).abs() / 32.0).min(1.0);
    }
    1.0 - ab / (aa * bb).sqrt()
}

/// A 5x5 box blur of a thumbnail. Projected stripes survive at this scale; autofocus breathing
/// and fine room texture do not, so they cannot masquerade as a newly-arrived pattern.
fn softened(src: &[u8]) -> Vec<u8> {
    let (w, h) = (THUMB.0 as usize, THUMB.1 as usize);
    if src.len() != w * h {
        return src.to_vec();
    }
    let mut out = vec![0; src.len()];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0_u32;
            let mut n = 0_u32;
            for yy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
                for xx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                    sum += u32::from(src[yy * w + xx]);
                    n += 1;
                }
            }
            out[y * w + x] = (sum / n) as u8;
        }
    }
    out
}

/// Relative change in mean neighbour contrast (edge energy) where it is watched, 0 when focus
/// is unchanged.
fn focus_change(a: &[u8], b: &[u8], watch: Option<&Watch>) -> f64 {
    let energy = |src: &[u8]| {
        let (w, h) = (THUMB.0 as usize, THUMB.1 as usize);
        if src.len() != w * h {
            return 0.0;
        }
        let seen = |i: usize| watch.is_none_or(|m| m.covers(i));
        let mut total = 0_u64;
        let mut n = 0_u64;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if !seen(i) {
                    continue;
                }
                let here = i32::from(src[i]);
                if x + 1 < w && seen(i + 1) {
                    total += u64::from((here - i32::from(src[i + 1])).unsigned_abs());
                    n += 1;
                }
                if y + 1 < h && seen(i + w) {
                    total += u64::from((here - i32::from(src[i + w])).unsigned_abs());
                    n += 1;
                }
            }
        }
        total as f64 / n.max(1) as f64
    };
    let (ea, eb) = (energy(a), energy(b));
    (ea - eb).abs() / ea.max(eb).max(1.0)
}

/// Mean absolute difference of two thumbnails, in brightness levels.
pub(super) fn difference(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return f64::MAX;
    }
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / a.len() as f64
}

/// The camera's typical lag: the median of every clear change measured, so one slow frame from
/// a phone streamed over Wi-Fi does not stretch every later wait.
pub(super) fn typical(lags: &[Duration]) -> Option<Duration> {
    let mut sorted = lags.to_vec();
    sorted.sort_unstable();
    sorted.get(sorted.len() / 2).copied()
}

/// How unevenly the camera lags: how much later than typical its slow frames (nine in ten
/// arrive sooner) show a change. Zero until enough lags are measured.
pub(super) fn jitter(lags: &[Duration]) -> Duration {
    if lags.len() < JITTER_SAMPLES {
        return Duration::ZERO;
    }
    let mut sorted = lags.to_vec();
    sorted.sort_unstable();
    let slow = sorted[(sorted.len() * 9 / 10).min(sorted.len() - 1)];
    slow.saturating_sub(sorted[sorted.len() / 2])
}

/// The longest to wait for a pattern to show before photographing it anyway (stripes finer
/// than the camera can see change nothing). A steady camera waits its lag and a margin; a
/// jittery one waits out its slow frames too, or a late frame would be photographed as the
/// pattern after it. Until enough lags are measured to tell the two apart, the camera gets
/// its lag twice over and never less than the first wait: a phone two seconds behind is
/// rarely two seconds behind twice running.
pub(super) fn limit(lag: Option<Duration>, lags: &[Duration]) -> Duration {
    let Some(lag) = lag else {
        return FIRST_WAIT;
    };
    if lags.len() < JITTER_SAMPLES {
        return (lag * 2).max(FIRST_WAIT);
    }
    let spread = (jitter(lags) * 3 / 2 + Duration::from_millis(100)).min(JITTER_CAP);
    lag + spread.max(LAG_MARGIN)
}

/// How strongly a stripe pattern and its inverse differ where the projector's light lands, as
/// a share of the difference between white and black: near 1 for stripes the camera sees
/// clearly, falling towards 0 as they get finer than it can resolve. Near 0 for stripes it saw
/// well a moment ago means the two photos show the same pattern: one was taken late.
pub(super) fn pair_contrast(
    pattern: &Gray,
    inverse: &Gray,
    white: &Gray,
    black: &Gray,
    footprint: &Gray,
) -> Option<f64> {
    let n = footprint.data.len();
    if [pattern, inverse, white, black]
        .iter()
        .any(|g| g.data.len() != n)
    {
        return None;
    }
    let (mut flipped, mut range) = (0_u64, 0_u64);
    // Every other pixel each way: a quarter of the work, the same answer.
    for y in (0..footprint.height as usize).step_by(2) {
        for x in (0..footprint.width as usize).step_by(2) {
            let i = y * footprint.width as usize + x;
            if footprint.data[i] == 0 {
                continue;
            }
            flipped += u64::from(pattern.data[i].abs_diff(inverse.data[i]));
            range += u64::from(white.data[i].saturating_sub(black.data[i]));
        }
    }
    (range > 0).then(|| flipped as f64 / range as f64)
}

/// A pair's contrast this far below the pair before it on the same axis is a late photo, not
/// stripes getting finer: one step finer never costs this much on its own.
const COLLAPSED: f64 = 0.2;
/// The coarser pair must have been at least this clear for a collapse to mean anything.
const CLEAR: f64 = 0.3;

/// True when a stripe pair's contrast collapsed against the coarser pair before it: the camera
/// saw the coarser stripes clearly and now sees none, so one of the two photos was taken before
/// the camera caught up.
pub(super) fn collapsed(contrast: f64, coarser: Option<f64>) -> bool {
    coarser.is_some_and(|c| c >= CLEAR && contrast < c * COLLAPSED)
}

/// A pair cannot differ by more than white and black did, bar what auto-exposure adds when
/// half the light goes. Beyond this the white or black photo is not what was on the wall.
const OVERSHOT: f64 = 1.5;

/// True when a stripe pair's contrast says the white and black photos are wrong.
pub(super) fn overshot(contrast: f64) -> bool {
    contrast > OVERSHOT
}

/// What happened while one projector was photographed, for the log: the numbers that explain a
/// slow or a doubtful scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// Patterns the camera was seen to change to.
    pub seen: u32,
    /// Patterns photographed on the clock, with no change seen (stripes too fine to see).
    pub unseen: u32,
    /// Of those, patterns that were sure to show and were waited for in vain.
    pub missed: u32,
    /// Patterns photographed although the picture never held still.
    pub unsteady: u32,
    /// Stripe pairs photographed a second time after a late frame.
    pub reshoots: u32,
    /// Times the camera's picture went blank.
    pub blanks: u32,
}

impl Tally {
    /// One line for the log.
    pub(super) fn summary(&self, patterns: usize, took: Duration, lags: &[Duration]) -> String {
        let lag = typical(lags).map_or_else(
            || "camera lag not measured".to_string(),
            |l| {
                format!(
                    "camera lag {} ms (slow frames {} ms later, {} measured)",
                    l.as_millis(),
                    jitter(lags).as_millis(),
                    lags.len()
                )
            },
        );
        format!(
            "{patterns} patterns in {:.0} s; {lag}; {} seen arriving, {} photographed on the \
             clock ({} of them waited for in vain), {} never held still, {pairs} re-shot, {spells}",
            took.as_secs_f64(),
            self.seen,
            self.unseen,
            self.missed,
            self.unsteady,
            pairs = count(self.reshoots as usize, "pair"),
            spells = count(self.blanks as usize, "blank spell")
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const CW: u32 = 160;
    const CH: u32 = 90;

    /// A room: a projection on the right half showing `stripe` (lit where it returns true), and
    /// a television on the left showing `tv`.
    fn room(stripe: impl Fn(u32, u32) -> bool, tv: u8) -> Arc<Frame> {
        Arc::new(Frame::from_fn(CW, CH, |x, y| {
            let l = if x >= CW / 2 {
                // An uneven wall, so the lit area has a shape of its own.
                let wall = 150 + ((x + y) % 40) as u8;
                if stripe(x, y) {
                    wall
                } else {
                    wall / 10
                }
            } else if (10..60).contains(&x) && (20..60).contains(&y) {
                tv.wrapping_add(((x * 3 + y * 5) % 50) as u8)
            } else {
                4
            };
            [l, l, l, 255]
        }))
    }

    fn footprint() -> Gray {
        Gray::from_fn(CW, CH, |x, _| if x >= CW / 2 { 255 } else { 0 })
    }

    #[test]
    fn a_television_in_view_neither_arrives_nor_keeps_the_picture_moving() {
        let watch = Watch::from_footprint(&footprint()).unwrap();
        let left = |x: u32, _: u32| x < CW * 3 / 4;
        let a = thumbnail(&room(left, 40));
        let b = thumbnail(&room(left, 200));
        // The projection did not change; only the television did.
        assert!(arrived(&a, &b, None), "unwatched, the television fools it");
        assert!(!arrived(&a, &b, Some(&watch)));
        assert!(!still(&a, &b, None));
        assert!(still(&a, &b, Some(&watch)));
        // The inverse pattern arriving is seen through the watch, whatever the television does.
        let c = thumbnail(&room(|x, y| !left(x, y), 90));
        assert!(arrived(&a, &c, Some(&watch)));
        assert!(change(&a, &c, Some(&watch)) > 1.0, "inverted");
        assert!(!still(&a, &c, Some(&watch)));
    }

    #[test]
    fn an_even_watched_area_holds_still_by_its_brightness() {
        // Stripes too fine to see: the watched area is an even grey with a little noise.
        let grey = |seed: u32| {
            thumbnail(&Arc::new(Frame::from_fn(CW, CH, |x, y| {
                let l = 100 + ((x * 7 + y * 3 + seed) % 5) as u8;
                [l, l, l, 255]
            })))
        };
        let watch = Watch::from_footprint(&footprint()).unwrap();
        assert!(still(&grey(0), &grey(3), Some(&watch)));
        assert!(!arrived(&grey(0), &grey(3), Some(&watch)));
    }

    #[test]
    fn too_small_a_footprint_is_not_watched_alone() {
        let speck = Gray::from_fn(CW, CH, |x, y| if x < 4 && y < 4 { 255 } else { 0 });
        assert!(Watch::from_footprint(&speck).is_none());
        assert!(Watch::from_footprint(&Gray::new(0, 0)).is_none());
        assert!(Watch::from_footprint(&footprint()).is_some());
    }

    #[test]
    fn exposure_settling_after_white_is_not_the_light_going_out() {
        // A wall the projector lights on the right, a bright television top left, a dim room.
        let room = |wall: u8, tv: u8, rest: u8| -> Vec<u8> {
            let (w, h) = (THUMB.0 as usize, THUMB.1 as usize);
            (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    if x >= w / 2 && y >= h / 3 {
                        wall
                    } else if x < 8 && y < 8 {
                        tv
                    } else {
                        rest
                    }
                })
                .collect()
        };
        // Photographed while the phone still clipped the white wall.
        let white = room(250, 230, 40);
        // Exposure settles: everything dims alike, the clipped wall least.
        assert_eq!(darkened(&white, &room(200, 150, 26)), Some(false));
        // The projector goes black: the wall falls far more than the room, even when the
        // phone then brightens the whole picture.
        assert_eq!(darkened(&white, &room(45, 230, 40)), Some(true));
        assert_eq!(darkened(&white, &room(80, 255, 70)), Some(true));
        // A weak projector in a bright room: the wall dims by a quarter, the room not at all.
        let bright_room = room(200, 230, 150);
        assert_eq!(darkened(&bright_room, &room(152, 230, 150)), Some(true));
        // A projection that fills the camera's view: all of it falls, and far.
        assert_eq!(
            darkened(&room(220, 220, 180), &room(30, 30, 25)),
            Some(true)
        );
        // The television changing picture is too small to pass for it.
        assert_eq!(darkened(&white, &room(250, 20, 40)), Some(false));
        // Nothing to compare: a flat picture, or thumbnails of different sizes.
        assert_eq!(darkened(&[90; 3600], &[20; 3600]), None);
        assert_eq!(darkened(&white, &[0; 10]), None);
        assert!(thumbnail_of(&Gray::new(0, 0)).is_empty());
        let grey = Gray::from_fn(160, 90, |x, _| if x < 80 { 10 } else { 200 });
        let t = thumbnail_of(&grey);
        assert_eq!((t.len(), t[0], t[79]), (3600, 10, 200));
    }

    #[test]
    fn light_coming_on_is_told_from_light_going_out() {
        // A wall the projector lights over a third of the picture, and the room around it.
        let room = |wall: u8, rest: u8| -> Vec<u8> {
            let (w, h) = (THUMB.0 as usize, THUMB.1 as usize);
            (0..w * h)
                .map(|i| {
                    if i % w >= w / 2 && i / w >= h / 3 {
                        wall
                    } else {
                        rest
                    }
                })
                .collect()
        };
        // A dark room.
        assert_eq!(lit(&room(6, 5), &room(220, 9)), Some(true));
        assert_eq!(lit(&room(220, 9), &room(6, 5)), Some(false));
        // Daylight and a weak projector: the wall gains two fifths while the phone, seeing
        // more light, dims the rest a little.
        assert_eq!(lit(&room(80, 150), &room(112, 146)), Some(true));
        assert_eq!(lit(&room(112, 146), &room(80, 150)), Some(false));
        // A projection that fills the camera's view.
        assert_eq!(lit(&[20; 3600], &[200; 3600]), Some(true));
        assert_eq!(lit(&[200; 3600], &[20; 3600]), Some(false));
        // The same picture, or one the phone only exposed differently: neither.
        assert_eq!(lit(&room(80, 150), &room(80, 150)), None);
        assert_eq!(lit(&room(80, 150), &room(92, 172)), None);
        assert_eq!(lit(&room(80, 150), &[0; 10]), None);
    }

    #[test]
    fn daylight_white_is_found_by_its_light_when_the_shape_hardly_moves() {
        // A daylit room full of detail; the projector's white adds 70 levels over a sixth of
        // it, and the phone, seeing more light, turns the whole picture down by a fifth.
        let (w, h) = (THUMB.0 as usize, THUMB.1 as usize);
        let room: Vec<u8> = (0..w * h)
            .map(|i| 60 + ((i * 37 + (i / w) * 11) % 120) as u8)
            .collect();
        let lit_area = |i: usize| i % w >= w * 6 / 10 && i / w >= h * 6 / 10;
        let white: Vec<u8> = room
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let v = f64::from(*v) + if lit_area(i) { 70.0 } else { 0.0 };
                (v * 0.8).round().min(255.0) as u8
            })
            .collect();
        assert!(light_arrived(true, &room, &white), "white came");
        assert!(!light_arrived(false, &room, &white));
        assert!(light_arrived(false, &white, &room), "black came");
        // And black has dimmed what white lit, against the rest: black is sure.
        assert_eq!(darkened(&white, &room), Some(true));
        // Only the exposure moved: nothing came.
        let dimmer: Vec<u8> = room.iter().map(|v| (f64::from(*v) * 0.8) as u8).collect();
        assert!(!light_arrived(true, &room, &dimmer));
        assert!(!light_arrived(false, &room, &dimmer));
        assert_ne!(darkened(&white, &white), Some(true), "white still up");
    }

    #[test]
    fn the_wait_stretches_for_a_jittery_camera_only() {
        let ms = Duration::from_millis;
        assert_eq!(limit(None, &[]), FIRST_WAIT);
        // Too few lags to know the spread: nothing tighter than the first wait, and twice
        // the lag for a camera that runs far behind.
        assert_eq!(
            limit(Some(ms(400)), &[ms(400), ms(300), ms(2500)]),
            FIRST_WAIT
        );
        assert_eq!(limit(Some(ms(1900)), &[ms(1900)]), ms(3800));
        // A steady webcam: every lag alike.
        let steady = vec![ms(120); 10];
        assert_eq!(jitter(&steady), Duration::ZERO);
        assert_eq!(limit(typical(&steady), &steady), ms(370));
        // A phone over Wi-Fi: mostly 400 ms, one frame in five 900 ms late.
        let wifi: Vec<Duration> = (0..20)
            .map(|i| ms(if i % 5 == 0 { 900 } else { 400 }))
            .collect();
        assert_eq!(typical(&wifi), Some(ms(400)));
        assert_eq!(jitter(&wifi), ms(500));
        assert_eq!(limit(typical(&wifi), &wifi), ms(400 + 850));
        // However wild, the wait stays bounded.
        let wild: Vec<Duration> = (0..20)
            .map(|i| ms(if i % 2 == 0 { 9000 } else { 300 }))
            .collect();
        assert!(limit(typical(&wild), &wild) <= typical(&wild).unwrap() + JITTER_CAP);
        assert_eq!(typical(&[]), None);
        let tally = Tally {
            seen: 30,
            unseen: 16,
            ..Tally::default()
        };
        let line = tally.summary(46, Duration::from_secs(61), &wifi);
        assert!(line.contains("46 patterns in 61 s"), "{line}");
        assert!(
            line.contains("camera lag 400 ms (slow frames 500 ms later"),
            "{line}"
        );
        assert!(Tally::default()
            .summary(2, Duration::ZERO, &[])
            .contains("not measured"));
    }

    #[test]
    fn a_burnt_wall_holds_still_only_when_the_rest_of_the_picture_does() {
        // The right half of the room is lit pure white, the left half reads `rest`.
        let picture = |wall: u8, rest: u8| {
            let photo = Gray::from_fn(CW, CH, |x, _| if x >= CW / 2 { wall } else { rest });
            thumbnail_of(&photo)
        };
        let before = picture(20, 40);
        assert!(burnt(&before, &picture(255, 40)) > 0.99);
        assert!(burnt(&before, &picture(200, 40)) < 0.01);
        // White before the light came on: a window, not the projector.
        assert!(burnt(&picture(255, 40), &picture(255, 40)) < 0.01);
        let now = picture(255, 100);
        assert_eq!(rest_held(&now, &picture(255, 101)), Some(true));
        assert_eq!(rest_held(&now, &picture(255, 90)), Some(false));
        assert_eq!(rest_held(&now, &picture(255, 4)), None, "too dark to tell");
    }

    #[test]
    fn a_late_photo_shows_as_a_pair_with_no_contrast() {
        let fp = footprint();
        let white = Gray::from_fn(CW, CH, |x, _| if x >= CW / 2 { 200 } else { 10 });
        let black = Gray::from_fn(CW, CH, |_, _| 10);
        let stripes = |inverted: bool| {
            Gray::from_fn(CW, CH, |x, _| {
                if x >= CW / 2 && ((x / 8) % 2 == 0) != inverted {
                    200
                } else {
                    10
                }
            })
        };
        let good = pair_contrast(&stripes(false), &stripes(true), &white, &black, &fp).unwrap();
        assert!(good > 0.95, "{good}");
        // The "inverse" was photographed before the camera caught up: the same picture twice.
        let late = pair_contrast(&stripes(false), &stripes(false), &white, &black, &fp).unwrap();
        assert!(late < 0.01, "{late}");
        assert!(collapsed(late, Some(good)));
        // Stripes fading as they get finer is not a collapse, and nor is a faint pair after a
        // faint one.
        assert!(!collapsed(0.45, Some(0.9)));
        assert!(!collapsed(0.01, Some(0.2)));
        assert!(!collapsed(0.0, None));
        // No light, or photos of different sizes: nothing to say.
        assert!(pair_contrast(&black, &black, &black, &black, &fp).is_none());
        assert!(pair_contrast(&black, &black, &black, &black, &Gray::new(2, 2)).is_none());
    }
}
