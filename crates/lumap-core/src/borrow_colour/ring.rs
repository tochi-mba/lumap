//! What the camera sees in the ring on the wall, and when it has seen enough.
//!
//! The ring is lit plain white while lumap looks. First it is empty, and the camera's picture of
//! the bare lit wall there is kept, spot by spot ([`BareWall`]). A thing held in the ring is then
//! read as what it does to that same light at that same spot: its linear reading divided by the
//! wall's. The projector's white, the room's lamps and the camera's own idea of white are in both,
//! so they cancel, and what is left is exactly the light that makes this wall look like the thing.
//!
//! A camera that changes its exposure or its white balance when a thing comes in changes the wall
//! round the edge of the ring by the same amount, so that is taken out as well.
//!
//! Only something with a colour is taken by itself. A hand is not (its colour is told by its hue
//! and how weak it is, on skin of every depth), nor is anything grey, black or white: a shadow
//! looks grey, and somebody walking past must not turn the wall grey. Those are for a person to
//! take, by a button ([`Seen::taken_by_hand`]).

use super::colour::{clamp_rgb, linear_to_oklab, oklab_dist, rgb_to_hsv, to_srgb};
use std::f32::consts::TAU;

/// The ring is read on a grid this many cells across.
pub const GRID: usize = 24;
/// Seconds a thing is held still before its colour is taken. Long enough that a sleeve going
/// past is not taken, short enough that an arm does not tire.
pub const HOLD_SECONDS: f64 = 1.2;
/// The pictures a colour is read from at least, however slow the camera.
const HOLD_PICTURES: u32 = 3;
/// The most one picture counts for, in seconds: a camera that stood still for a while saw the
/// thing once, not for all that time.
const PICTURE_COUNTS: f64 = 0.35;
/// How far the colour may wander while it is held, in `OKLab`: camera noise and the light on a
/// scarf that moves stay under it, another thing does not.
const STEADY_COLOUR: f32 = 0.075;
/// How far its middle may move while it is held, in ring radii.
const STEADY_PLACE: f32 = 0.35;
/// The least of the ring a thing covers to be read: a berry between two fingers.
const LEAST_AREA: f32 = 0.06;
/// Further out than this is the wall round the thing, by which the camera's changes are told.
const RIM: f32 = 0.75;
/// Linear light above which a camera has no more to give (about 250 of 255).
const CLIPPED: f32 = 0.955;

/// The ring's disc as the camera sees it: linear light on a square grid of [`GRID`] cells, the
/// cells outside the disc and those the camera does not see left out.
#[derive(Debug, Clone, PartialEq)]
pub struct RingView {
    cells: Vec<Option<[f32; 3]>>,
}

/// Where cell `i` lies, in ring radii from the middle.
fn place(i: usize) -> [f32; 2] {
    let at = |k: usize| (k as f32 + 0.5) / GRID as f32 * 2.0 - 1.0;
    [at(i % GRID), at(i / GRID)]
}

fn within(i: usize) -> f32 {
    let [x, y] = place(i);
    x.hypot(y)
}

/// The cells of the disc.
fn disc() -> impl Iterator<Item = usize> {
    (0..GRID * GRID).filter(|&i| within(i) <= 1.0)
}

fn middle(mut values: Vec<f32>) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

impl RingView {
    /// The view whose cell at `(x, y)`, in ring radii from the middle, is `read(x, y)` in linear
    /// light, `None` where the camera does not see the wall.
    pub fn from_fn(mut read: impl FnMut(f32, f32) -> Option<[f32; 3]>) -> Self {
        let cells = (0..GRID * GRID)
            .map(|i| {
                let [x, y] = place(i);
                (x.hypot(y) <= 1.0).then(|| read(x, y)).flatten()
            })
            .map(|c| c.filter(|c| c.iter().all(|v| v.is_finite() && *v >= 0.0)))
            .collect();
        Self { cells }
    }

    /// How much of the disc the camera sees, `0..=1`.
    #[must_use]
    pub fn known(&self) -> f32 {
        let (mut seen, mut all) = (0_u32, 0_u32);
        for i in disc() {
            all += 1;
            seen += u32::from(self.cells[i].is_some());
        }
        seen as f32 / all.max(1) as f32
    }

    /// How much of what it sees is too bright for the camera to tell a colour from, `0..=1`.
    #[must_use]
    pub fn clipped(&self) -> f32 {
        let (mut over, mut seen) = (0_u32, 0_u32);
        for cell in self.cells.iter().flatten() {
            seen += 1;
            over += u32::from(cell.iter().any(|v| *v >= CLIPPED));
        }
        over as f32 / seen.max(1) as f32
    }

    /// The mean light of the disc.
    #[must_use]
    pub fn light(&self) -> f32 {
        let (mut sum, mut seen) = (0.0, 0_u32);
        for c in self.cells.iter().flatten() {
            sum += 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            seen += 1;
        }
        sum / seen.max(1) as f32
    }
}

/// Why the empty ring cannot be measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BareTrouble {
    /// The camera sees too little of it.
    NotSeen,
    /// It is too bright for the camera: the lamp must come down.
    TooBright,
    /// Hardly any of the lamp's light comes back.
    TooDark,
}

/// The empty ring, lit: what every colour is measured against.
#[derive(Debug, Clone, PartialEq)]
pub struct BareWall {
    cells: Vec<Option<[f32; 3]>>,
}

/// The least light the lit wall gives back to be measured from: 8 of 255 in the picture. Darker,
/// a camera's noise is as large as the colour.
const LEAST_LIGHT: f32 = 0.0025;

impl BareWall {
    /// The bare wall in `views` of the empty lit ring: each cell's middle value, so one picture
    /// with an arm in it changes nothing.
    pub fn from_views(views: &[RingView]) -> Result<Self, BareTrouble> {
        let Some(last) = views.last() else {
            return Err(BareTrouble::NotSeen);
        };
        if last.known() < 0.5 {
            return Err(BareTrouble::NotSeen);
        }
        if last.clipped() > 0.08 {
            return Err(BareTrouble::TooBright);
        }
        if last.light() < LEAST_LIGHT {
            return Err(BareTrouble::TooDark);
        }
        let cell = |i: usize| {
            let seen: Vec<[f32; 3]> = views.iter().filter_map(|v| v.cells[i]).collect();
            if seen.len() * 2 <= views.len() {
                return None;
            }
            let channel = |c: usize| middle(seen.iter().map(|s| s[c]).collect());
            Some([channel(0)?, channel(1)?, channel(2)?])
        };
        let cells: Vec<_> = (0..GRID * GRID).map(cell).collect();
        Ok(Self { cells })
    }

    /// False when the ring does not look like one plain wall: part of it has another colour, or
    /// is much darker than the rest, as with something in it already. A wall can be patterned, so the
    /// caller asks for it to be cleared, and takes it as the wall when it stays.
    #[must_use]
    pub fn plain(&self) -> bool {
        let channel = |c: usize| middle(self.cells.iter().flatten().map(|v| v[c]).collect());
        let (Some(r), Some(g), Some(b)) = (channel(0), channel(1), channel(2)) else {
            return false;
        };
        let (mut odd, mut seen) = (0_u32, 0_u32);
        for c in self.cells.iter().flatten() {
            seen += 1;
            let ratio = [c[0] / r.max(1e-4), c[1] / g.max(1e-4), c[2] / b.max(1e-4)];
            let top = ratio[0].max(ratio[1]).max(ratio[2]);
            let low = ratio[0].min(ratio[1]).min(ratio[2]).max(1e-4);
            odd += u32::from(top / low > 1.35 || top < 0.5);
        }
        (odd as f32) < 0.12 * seen as f32
    }
}

/// What is in the ring in one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seen {
    /// The bare wall, or something just like it.
    Wall,
    /// A hand with nothing in it, or something of a hand's colour.
    Skin {
        /// Its colour, sRGB.
        rgb: [f32; 3],
    },
    /// Something grey or white, or a shadow.
    Grey {
        /// Its colour, sRGB.
        rgb: [f32; 3],
    },
    /// Something black.
    Dark,
    /// Something with a colour.
    Colour {
        /// Its colour, sRGB: the light that makes this wall look like it.
        rgb: [f32; 3],
        /// Its middle, in ring radii from the ring's.
        at: [f32; 2],
        /// How much of the ring it covers, `0..=1`.
        area: f32,
    },
}

impl Seen {
    /// The colour a person may take of it with the button, when the ring does not take it by
    /// itself: anything but the bare wall and black (no light at all).
    #[must_use]
    pub fn taken_by_hand(&self) -> Option<[f32; 3]> {
        match self {
            Self::Wall | Self::Dark => None,
            Self::Skin { rgb } | Self::Grey { rgb } | Self::Colour { rgb, .. } => Some(*rgb),
        }
    }
}

/// True for the colour of skin, of every depth, under light already evened out: a weak orange.
/// A carrot or a tangerine is a strong one, and a berry is redder.
#[must_use]
pub fn is_skin_tone(rgb: [f32; 3]) -> bool {
    let [r, g, b] = clamp_rgb(rgb);
    if !(r > g && r > b && (r - b) >= 0.03) {
        return false;
    }
    let (h, s, v) = rgb_to_hsv([r, g, b]);
    if v < 0.12 {
        return false;
    }
    let [_, oa, ob] = linear_to_oklab([r, g, b].map(super::colour::to_linear));
    let chroma = oa.hypot(ob);
    let cb = 128.0 + (-0.168_736 * r - 0.331_264 * g + 0.5 * b) * 255.0;
    let cr = 128.0 + (0.5 * r - 0.418_688 * g - 0.081_312 * b) * 255.0;
    let warm = (3.0..=45.0).contains(&h)
        || ((76.0..=130.0).contains(&cb) && (132.0..=175.0).contains(&cr));
    // Deep skin is dark, and in the dark the same tint has a higher saturation.
    let deep = v < 0.42 && s < 0.72 && chroma < 0.085;
    warm && ((s < 0.59 && chroma < 0.145) || deep)
}

/// One cell of the ring, sorted.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Wall,
    Grey,
    Dark,
    Skin,
    Colour,
}

struct Cell {
    /// Its light against the bare wall's, the camera's change taken out.
    ratio: [f32; 3],
    lab: [f32; 3],
    at: [f32; 2],
    kind: Kind,
}

/// How much the camera itself changed since the ring was empty, by the wall round the thing:
/// each channel's middle change where the change is small and nearly the same in all three. One
/// where too little of the wall shows to tell.
fn camera_change(ratios: &[(usize, [f32; 3])]) -> [f32; 3] {
    let rim: Vec<[f32; 3]> = ratios
        .iter()
        .filter(|(i, _)| within(*i) > RIM)
        .map(|(_, r)| *r)
        .collect();
    let wall: Vec<[f32; 3]> = rim
        .iter()
        .copied()
        .filter(|r| {
            let (top, low) = (r[0].max(r[1]).max(r[2]), r[0].min(r[1]).min(r[2]));
            low >= 0.6 && top <= 1.6 && top <= 1.25 * low
        })
        .collect();
    if wall.is_empty() || wall.len() * 10 < rim.len() * 3 {
        return [1.0; 3];
    }
    let channel = |c: usize| middle(wall.iter().map(|r| r[c]).collect()).unwrap_or(1.0);
    [channel(0), channel(1), channel(2)]
}

/// What `view` shows in the ring that is `bare` when it is empty.
#[must_use]
pub fn look(view: &RingView, bare: &BareWall) -> Seen {
    let ratios: Vec<(usize, [f32; 3])> = disc()
        .filter_map(|i| {
            let (v, b) = (view.cells[i]?, bare.cells[i]?);
            let ratio = [
                v[0] / b[0].max(1e-3),
                v[1] / b[1].max(1e-3),
                v[2] / b[2].max(1e-3),
            ];
            Some((i, ratio))
        })
        .collect();
    if ratios.len() < 40 {
        return Seen::Wall;
    }
    let change = camera_change(&ratios);
    let mut cells: Vec<Cell> = ratios
        .iter()
        .map(|(i, r)| {
            sorted(
                [r[0] / change[0], r[1] / change[1], r[2] / change[2]],
                place(*i),
            )
        })
        .collect();
    leave_fingers_out(&mut cells);
    let all = cells.len() as f32;
    if let Some(found) = strongest(&cells, all) {
        return found;
    }
    let share = |kind: Kind| cells.iter().filter(|c| c.kind == kind).count() as f32 / all;
    let (skin, grey, dark) = (share(Kind::Skin), share(Kind::Grey), share(Kind::Dark));
    if skin >= LEAST_AREA {
        Seen::Skin {
            rgb: mean_colour(cells.iter().filter(|c| c.kind == Kind::Skin)),
        }
    } else if dark >= LEAST_AREA && dark >= grey {
        Seen::Dark
    } else if grey >= LEAST_AREA {
        Seen::Grey {
            rgb: mean_colour(cells.iter().filter(|c| c.kind == Kind::Grey)),
        }
    } else {
        Seen::Wall
    }
}

/// A cell by what it does to the light: `ratio` is 1 in every channel on the bare wall.
fn sorted(ratio: [f32; 3], at: [f32; 2]) -> Cell {
    let top = ratio[0].max(ratio[1]).max(ratio[2]);
    // Lighter than the wall, or nearer the projector: its colour is what counts.
    let level = if top > 1.0 {
        ratio.map(|v| v / top)
    } else {
        ratio
    };
    let lab = linear_to_oklab(level);
    let chroma = lab[1].hypot(lab[2]);
    // The deepest skin gives back so little light that its colour is weak as well.
    let least = if lab[0] < 0.5 { 0.022 } else { 0.045 };
    let kind = if top < 0.045 {
        Kind::Dark
    } else if chroma >= least && is_skin_tone(level.map(to_srgb)) {
        Kind::Skin
    } else if chroma < 0.045 {
        // 0.05 of lightness is about 14 % less light: a wall under a passing cloud.
        if lab[0] > 0.95 && top < 1.2 {
            Kind::Wall
        } else if lab[0] < 0.42 {
            Kind::Dark
        } else {
            Kind::Grey
        }
    } else {
        Kind::Colour
    };
    Cell {
        ratio,
        lab,
        at,
        kind,
    }
}

/// Between fingers, light bounces off skin twice and comes back stronger in colour than skin is.
/// With a hand in the ring, cells of the hand's hue and hardly stronger are the hand.
fn leave_fingers_out(cells: &mut [Cell]) {
    let skin: Vec<[f32; 3]> = cells
        .iter()
        .filter(|c| c.kind == Kind::Skin)
        .map(|c| c.lab)
        .collect();
    if skin.len() < 6 {
        return;
    }
    let mean = |k: usize| skin.iter().map(|l| l[k]).sum::<f32>() / skin.len() as f32;
    let (a, b) = (mean(1), mean(2));
    let (hue, chroma) = (b.atan2(a), a.hypot(b));
    for c in cells.iter_mut().filter(|c| c.kind == Kind::Colour) {
        let off = turn_between(c.lab[2].atan2(c.lab[1]), hue);
        if off < 0.35 && c.lab[1].hypot(c.lab[2]) < chroma + 0.045 {
            c.kind = Kind::Skin;
        }
    }
}

fn turn_between(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

/// The thing with a colour in the ring, when there is one: the hue with the most of it, counted
/// more the nearer the middle it is, so a sleeve at the rim or somebody else's scarf loses to
/// what is held in the ring.
fn strongest(cells: &[Cell], all: f32) -> Option<Seen> {
    const BINS: usize = 24;
    let coloured: Vec<&Cell> = cells.iter().filter(|c| c.kind == Kind::Colour).collect();
    if (coloured.len() as f32) < LEAST_AREA * all {
        return None;
    }
    let hue = |c: &Cell| c.lab[2].atan2(c.lab[1]).rem_euclid(TAU);
    let weight = |c: &Cell| {
        let far = c.at[0].hypot(c.at[1]);
        1.0 - 0.75 * far * far
    };
    let mut bins = [0.0_f32; BINS];
    for c in &coloured {
        let bin = (hue(c) / TAU * BINS as f32) as usize % BINS;
        bins[bin] += weight(c);
    }
    let around =
        |i: usize| 0.5 * bins[(i + BINS - 1) % BINS] + bins[i] + 0.5 * bins[(i + 1) % BINS];
    let best = (0..BINS).max_by(|a, b| around(*a).total_cmp(&around(*b)))?;
    let aim = (best as f32 + 0.5) / BINS as f32 * TAU;
    // Half a turn's sixth each way: the lit and the shaded side of one thing, not its neighbour.
    let own: Vec<&Cell> = coloured
        .into_iter()
        .filter(|c| turn_between(hue(c), aim) < TAU / 12.0)
        .collect();
    let area = own.len() as f32 / all;
    if area < LEAST_AREA {
        return None;
    }
    let sum: f32 = own.iter().map(|c| weight(c)).sum();
    let at = [0, 1].map(|k| own.iter().map(|c| c.at[k] * weight(c)).sum::<f32>() / sum.max(1e-4));
    Some(Seen::Colour {
        rgb: mean_colour(own.into_iter()),
        at,
        area,
    })
}

/// The mean colour of `cells` in linear light, as sRGB: their darkest fifth (folds and shade) and
/// their brightest tenth (shine) left out, and brought down together when it is more than full.
fn mean_colour<'a>(cells: impl Iterator<Item = &'a Cell>) -> [f32; 3] {
    let mut all: Vec<[f32; 3]> = cells.map(|c| c.ratio).collect();
    let light = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    all.sort_by(|a, b| light(a).total_cmp(&light(b)));
    let (from, to) = (all.len() / 5, all.len() - all.len() / 10);
    let kept = &all[from..to.max(from + 1).min(all.len())];
    let n = kept.len().max(1) as f32;
    let mean = [0, 1, 2].map(|c| kept.iter().map(|v| v[c]).sum::<f32>() / n);
    let top = mean[0].max(mean[1]).max(mean[2]).max(1.0);
    mean.map(|v| to_srgb(v / top))
}

/// A thing held in the ring: it fills while the same colour stays in the same place, runs back
/// when the thing goes, and starts again when it is another one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RingHold {
    held: f64,
    pictures: u32,
    /// The colour so far, `OKLab`, and where its middle is.
    of: Option<([f32; 3], [f32; 2])>,
    /// Every picture's colour added up, linear light.
    sum: [f32; 3],
}

impl RingHold {
    /// How full the ring is, `0..=1`.
    #[must_use]
    pub fn filled(&self) -> f32 {
        let by_time = self.held / HOLD_SECONDS;
        let by_pictures = f64::from(self.pictures) / f64::from(HOLD_PICTURES);
        by_time.min(by_pictures).clamp(0.0, 1.0) as f32
    }

    /// The colour it is filling with, sRGB.
    #[must_use]
    pub fn colour(&self) -> Option<[f32; 3]> {
        (self.pictures > 0).then(|| {
            let n = self.pictures as f32;
            self.sum.map(|v| to_srgb(v / n))
        })
    }

    /// Takes one new picture, `dt` seconds after the one before it. Returns the colour, sRGB,
    /// once the thing has been held long enough; the ring is empty again after that.
    pub fn step(&mut self, dt: f64, seen: &Seen) -> Option<[f32; 3]> {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, PICTURE_COUNTS)
        } else {
            0.0
        };
        let Seen::Colour { rgb, at, .. } = seen else {
            self.held -= 2.0 * dt;
            if self.held <= 0.0 {
                *self = Self::default();
            }
            return None;
        };
        let lin = rgb.map(super::colour::to_linear);
        let lab = linear_to_oklab(lin);
        let same = self.of.is_some_and(|(l, p)| {
            oklab_dist(l, lab) < STEADY_COLOUR && (p[0] - at[0]).hypot(p[1] - at[1]) < STEADY_PLACE
        });
        if same {
            self.held += dt;
        } else {
            *self = Self::default();
        }
        self.pictures += 1;
        for (sum, v) in self.sum.iter_mut().zip(lin) {
            *sum += v;
        }
        let drawn = |from: f32, to: f32| from + 0.3 * (to - from);
        self.of = Some(self.of.map_or((lab, *at), |(l, p)| {
            (
                [0, 1, 2].map(|k| drawn(l[k], lab[k])),
                [0, 1].map(|k| drawn(p[k], at[k])),
            )
        }));
        if self.filled() < 1.0 {
            return None;
        }
        let taken = self.colour();
        *self = Self::default();
        taken
    }
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
