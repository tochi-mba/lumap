//! Which exposure, gain and focus a scan sets the camera to: the searches themselves, fed with
//! numbers measured in photos. They know nothing of cameras, projectors or time.

use lumap_sources::live_input::camera::Control;
use lumap_vision::focus::{self, COARSE, UNKNOWN, WIDTHS};
use lumap_vision::{Gray, Rgba};
use std::collections::VecDeque;

/// White, where the projector lights it, is bright enough from here (of 255)...
pub(super) const DIMMEST: f64 = 220.0;
/// ...and still tells light from more light up to here. Pure white tells nothing.
pub(super) const BRIGHTEST: f64 = 238.0;
/// The shortest exposure, as a power of two of a second: 1/64 s. It is longer than one flicker
/// of a lamp (1/100 s at 50 Hz, 1/120 s at 60 Hz) and about one picture of a projector, so
/// neither can leave a band of the photo dark. It is not a whole number of flickers, as no power
/// of two is, so faint bands can remain; a longer one, taken when white allows, has fainter ones.
const SHORTEST: i32 = -6;
/// The longest: 1/16 s. A longer one makes the camera send fewer pictures.
const LONGEST: i32 = -4;
/// Gains tried before the best one so far is taken.
const GAINS: usize = 6;

/// A level that counts as pure white.
const BURNT: u8 = 250;
/// How much of the wall burnt is as bad as white one level too dim: a quarter of a hundredth.
/// So 15 % of it burnt, from where a scan turns the projector down, is as bad as white at 160.
const A_LEVEL: f64 = 0.0025;

/// How white came out where the projector lights the wall.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wall {
    /// See [`brightness`].
    pub(super) bright: f64,
    /// The share of it that is pure white.
    burnt: f64,
}

impl Wall {
    pub(super) fn of(photo: &Gray, lit: &Gray) -> Self {
        let on = || photo.data.iter().zip(&lit.data).filter(|(_, l)| **l > 0);
        let burnt = on().filter(|(v, _)| **v >= BURNT).count();
        Self {
            bright: brightness(photo, lit),
            burnt: burnt as f64 / on().count().max(1) as f64,
        }
    }

    /// How far white is from just under burnt, in levels.
    fn lost(self) -> f64 {
        let off = (DIMMEST - self.bright).max(self.bright - BRIGHTEST);
        off.max(0.0) + self.burnt / A_LEVEL
    }

    /// Whether this is worth holding the camera for when it made `own` by itself: white is
    /// right, or nearer to it.
    pub(super) fn beats(self, own: Self) -> bool {
        (DIMMEST..=BRIGHTEST).contains(&self.bright) || self.lost() < own.lost()
    }
}

/// Levels that can still get brighter and darker.
const TELLS: std::ops::RangeInclusive<u8> = 24..=245;
/// How much a picture must darken or brighten with its exposure, one stop shorter or longer. A
/// camera's tone curve makes about a quarter of a stop.
const FOLLOWED: f64 = 0.12;
/// How much a picture may differ from what it was once the exposure is what it was.
const CAME_BACK: f64 = 0.08;

/// Whether the camera's picture does what the camera says: `other`, taken at a shorter exposure
/// (or a longer one, when not `darker`), must be clearly darker than `kept`, and `back`, at the
/// first exposure again, like `kept`. An automatic that drifts by itself does not come back.
pub(super) fn followed(kept: &Gray, other: &Gray, back: &Gray, darker: bool) -> bool {
    let size = kept.data.len();
    if other.data.len() != size || back.data.len() != size {
        return false;
    }
    let (mut was, mut then, mut is, mut places) = (0.0, 0.0, 0.0, 0usize);
    for ((k, o), b) in kept.data.iter().zip(&other.data).zip(&back.data) {
        if TELLS.contains(k) || TELLS.contains(o) {
            was += f64::from(*k);
            then += f64::from(*o);
            is += f64::from(*b);
            places += 1;
        }
    }
    let changed = if darker {
        then <= was * (1.0 - FOLLOWED)
    } else {
        then >= was * (1.0 + FOLLOWED)
    };
    places * 200 >= size && size > 0 && changed && (is - was).abs() <= was * CAME_BACK
}

/// How bright the brightest hundredth of `photo` starts, over the places `lit` marks.
pub(super) fn brightness(photo: &Gray, lit: &Gray) -> f64 {
    let mut counts = [0usize; 256];
    let mut all = 0usize;
    for (v, _) in photo.data.iter().zip(&lit.data).filter(|(_, l)| **l > 0) {
        counts[usize::from(*v)] += 1;
        all += 1;
    }
    let mut above = 0usize;
    for (v, n) in counts.iter().enumerate().rev() {
        above += n;
        if above > 0 && above * 100 >= all {
            return v as f64;
        }
    }
    0.0
}

/// Finds the longest exposure at which white is not burnt, a stop at a time.
#[derive(Debug, Clone)]
pub(super) struct ExposureWalk {
    shortest: i32,
    longest: i32,
    at: i32,
    /// The shortest exposure seen to burn.
    burns: Option<i32>,
}

impl ExposureWalk {
    /// Starts at the exposure the camera has, or the nearest one that will do. `None` when the
    /// camera has none that will: shorter ones show the lamps' flicker as bands, and longer ones
    /// slow it down.
    pub(super) fn new(control: &Control) -> Option<Self> {
        let near = control.nearest(SHORTEST);
        let shortest = if near < SHORTEST {
            near.saturating_add(control.step.max(1))
        } else {
            near
        };
        if shortest > control.max.min(LONGEST) {
            return None;
        }
        let near = control.nearest(LONGEST);
        let longest = if near > LONGEST {
            shortest
        } else {
            near.max(shortest)
        };
        Some(Self {
            shortest,
            longest,
            at: control.nearest(control.value).clamp(shortest, longest),
            burns: None,
        })
    }

    /// The exposure to photograph at.
    pub(super) fn at(&self) -> i32 {
        self.at
    }

    /// Takes in how bright white came out there. Gives the exposure to try next, or `None`
    /// when this one is kept.
    pub(super) fn saw(&mut self, bright: f64) -> Option<i32> {
        let next = if bright > BRIGHTEST {
            self.burns = Some(self.burns.map_or(self.at, |b| b.min(self.at)));
            self.at - 1
        } else if bright < DIMMEST {
            self.at + 1
        } else {
            return None;
        };
        let known_to_burn = self.burns.is_some_and(|b| next >= b);
        if next < self.shortest || next > self.longest || known_to_burn {
            return None;
        }
        self.at = next;
        Some(next)
    }
}

/// Finds the gain at which white is just under burnt, by halving the range.
#[derive(Debug, Clone)]
pub(super) struct GainWalk {
    control: Control,
    /// The most gain known to be too little, and the least known to burn.
    low: i32,
    high: i32,
    at: i32,
    tries: usize,
    last: bool,
}

impl GainWalk {
    /// White came out too dim at the least gain: half-way up first.
    pub(super) fn new(control: &Control) -> Self {
        let mut walk = Self {
            control: *control,
            low: control.min,
            high: control.max,
            at: control.min,
            tries: 0,
            last: false,
        };
        walk.at = walk.middle();
        walk
    }

    fn middle(&self) -> i32 {
        self.control.nearest(i32::midpoint(self.low, self.high))
    }

    /// The gain to photograph at.
    pub(super) fn at(&self) -> i32 {
        self.at
    }

    /// Takes in how bright white came out there. Gives the gain to try next, or `None` when
    /// this one is kept.
    pub(super) fn saw(&mut self, bright: f64) -> Option<i32> {
        if self.last || (DIMMEST..=BRIGHTEST).contains(&bright) {
            return None;
        }
        if bright > BRIGHTEST {
            self.high = self.at;
        } else {
            self.low = self.at;
        }
        self.tries += 1;
        let next = self.middle();
        if self.tries >= GAINS || next == self.low || next == self.high {
            // The most gain that did not burn.
            self.last = true;
            if self.at == self.low {
                return None;
            }
            self.at = self.low;
        } else {
            self.at = next;
        }
        Some(self.at)
    }
}

/// Places the whole focus range is first looked at.
const COARSE_PLACES: i32 = 6;
/// Times the distance to the best place is then halved.
const FINER: u32 = 3;
/// How much sharper than autofocus a place must be to be kept: this much of the stripes'
/// contrast, and this many times.
const SHARPER: (f64, f64) = (0.05, 1.1);
/// A lens held still must keep this share of the sharpness autofocus had: all of it, but for
/// what two photos of the same thing differ by.
const AS_SHARP: f64 = 0.98;
/// Sharpness that differs by less than this from one end of the range to the other means the
/// lens did not move.
const LENS_MOVED: f64 = 0.03;

/// What to do with the focus after looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focused {
    /// Hold the lens here.
    At(i32),
    /// Leave it to the camera: it does not follow, or held still it is worse.
    Itself,
}

/// Finds where the stripes are sharpest: over the whole range first, then nearer and nearer
/// around the best place.
#[derive(Debug, Clone)]
pub(super) struct FocusWalk {
    control: Control,
    /// Where autofocus had it, and how sharp that was.
    found: (i32, f64),
    seen: Vec<(i32, f64)>,
    next: VecDeque<i32>,
    reach: i32,
    finer: u32,
}

impl FocusWalk {
    /// `control` as autofocus left it, with the picture `sharp` there.
    pub(super) fn new(control: &Control, sharp: f64) -> Self {
        let here = control.nearest(control.value);
        let span = control.max.saturating_sub(control.min);
        let apart = (span / (COARSE_PLACES - 1)).max(1);
        let mut walk = Self {
            control: *control,
            found: (here, sharp),
            seen: Vec::new(),
            next: VecDeque::from([here]),
            reach: apart,
            finer: 0,
        };
        for k in 0..COARSE_PLACES {
            walk.plan(control.min.saturating_add(apart.saturating_mul(k)));
        }
        walk
    }

    /// Adds a place to look at, unless it was or will be.
    fn plan(&mut self, place: i32) {
        let place = self.control.nearest(place);
        let known = self.next.contains(&place) || self.seen.iter().any(|(p, _)| *p == place);
        if !known {
            self.next.push_back(place);
        }
    }

    fn best(&self) -> Option<(i32, f64)> {
        self.seen.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The place to look at next; `None` when the walk is over.
    pub(super) fn next(&mut self) -> Option<i32> {
        while self.next.is_empty() && self.finer < FINER {
            self.finer += 1;
            self.reach /= 2;
            let (place, _) = self.best()?;
            if self.reach == 0 {
                break;
            }
            self.plan(place.saturating_sub(self.reach));
            self.plan(place.saturating_add(self.reach));
        }
        self.next.pop_front()
    }

    /// Takes in how sharp the picture was at `place`.
    pub(super) fn saw(&mut self, place: i32, sharp: f64) {
        self.seen.push((place, sharp));
    }

    /// Whether a lens that is `sharp` where it is held is as sharp as autofocus was.
    pub(super) fn as_sharp(&self, sharp: f64) -> bool {
        sharp >= self.found.1 * AS_SHARP
    }

    /// What to do, from everything seen so far.
    pub(super) fn verdict(&self) -> Focused {
        let (Some((place, sharp)), Some(least)) = (
            self.best(),
            self.seen.iter().map(|(_, s)| *s).min_by(f64::total_cmp),
        ) else {
            return Focused::Itself;
        };
        if self.seen.len() > 1 && sharp - least < LENS_MOVED {
            return Focused::Itself;
        }
        let (here, before) = self.found;
        let (more, times) = SHARPER;
        if sharp > before + more && sharp > before * times {
            return Focused::At(place);
        }
        let held = self.seen.iter().find(|(p, _)| *p == here);
        if held.is_some_and(|(_, s)| self.as_sharp(*s)) {
            Focused::At(here)
        } else {
            Focused::Itself
        }
    }
}

/// Camera pixels a stripe needs for its contrast to tell sharp from soft.
const STRIPE_SEEN: f64 = 3.0;
/// The least the projector must brighten a place for its sharpness to count, in levels.
const LEAST: f64 = 24.0;
/// Rows of the photo from one that is measured to the next.
const ROWS: u32 = 4;

/// The finest stripes to focus by, in projector pixels, for a projector `across` pixels wide
/// whose light covers `seen` of the camera's.
pub(super) fn stripe_for(across: u32, seen: u32) -> u32 {
    let scale = f64::from(seen) / f64::from(across.max(1));
    WIDTHS[1..]
        .iter()
        .copied()
        .find(|w| f64::from(*w) * scale >= STRIPE_SEEN)
        .unwrap_or(WIDTHS[3])
}

/// Photos to measure sharpness by: white, black, and where the projector's light lands.
pub(super) struct Lit<'a> {
    pub(super) white: &'a Gray,
    pub(super) black: &'a Gray,
    pub(super) footprint: &'a Gray,
    /// How many camera pixels wide the light is, and how many projector pixels.
    pub(super) wide: (u32, u32),
}

/// How sharp upright stripes `stripe` projector pixels wide are in `photo`: the share of the
/// projector's full contrast they keep, over everything it lights. `None` when there is
/// nothing to measure.
pub(super) fn sharpness(photo: &Gray, on: &Lit<'_>, stripe: u32) -> Option<f64> {
    let size = (photo.width, photo.height);
    let same = |g: &Gray| (g.width, g.height) == size && g.is_consistent();
    if !(same(on.white) && same(on.black) && same(on.footprint)) {
        return None;
    }
    let scale = f64::from(on.wide.0) / f64::from(on.wide.1.max(1));
    // A light and a dark stripe, whole.
    let long = ((2.0 * f64::from(stripe) * scale).ceil() as u32 + 1).max(4);
    let (across, down) = (photo.width / long, photo.height / ROWS);
    if across == 0 || down == 0 {
        return None;
    }
    let cells = Rgba::from_fn(across, down, |cx, cy| {
        let (left, y) = (cx * long, cy * ROWS);
        let (mut least, mut most, mut full) = (255u8, 0u8, 0.0);
        for x in left..left + long {
            if on.footprint.get(x, y) == 0 {
                return [UNKNOWN; 4];
            }
            let v = photo.get(x, y);
            (least, most) = (least.min(v), most.max(v));
            full += f64::from(on.white.get(x, y)) - f64::from(on.black.get(x, y));
        }
        let kept = focus::pixel(
            |width| {
                if width == stripe {
                    Some(f64::from(most) - f64::from(least))
                } else if width == COARSE[0] {
                    Some(full / f64::from(long))
                } else {
                    None
                }
            },
            LEAST,
        );
        focus::encode(kept, [None; 4])
    });
    let everywhere = (0..down).flat_map(|y| (0..across).map(move |x| (x, y)));
    let at = WIDTHS.iter().position(|w| *w == stripe)?;
    focus::of(&cells, everywhere).kept[at]
}

#[cfg(test)]
#[path = "camera_search_tests.rs"]
mod tests;
