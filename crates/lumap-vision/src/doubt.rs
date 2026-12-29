//! Where a scan is unsure, and how to read those places again close up.
//!
//! A room scan reads the whole picture with one set of stripes, so the hardest parts of a room
//! come out worst: a glossy box glares, pale paint in daylight is washed out, a dark corner
//! hardly lights, small things and the edges of things read only the coarse stripes. On the
//! rig a close-up scan of just such a box (`crate::closeup`), lit for what is there, read them
//! far better. This module finds those places by itself.
//!
//! The projector's picture is looked at in tiles of [`TILE`] pixels. Each tile gets a share of
//! its sampled pixels for every reason to doubt it ([`Reason`]); their weighted sum is its
//! doubt, and a tile at [`DOUBTFUL`] or more is doubtful. Neighbouring doubtful tiles with the
//! same main reason become one box (none over [`MAX_SIDE`] tiles a side), padded by [`PAD`],
//! and each box is a close-up job with settings chosen for its reason and for the light
//! measured there ([`choose`]). Jobs are ranked by their doubt, more for the outline of a
//! surface running through them, and kept within a number and a time ([`Limits`]).

use crate::closeup::Closeup;
use crate::correspondence::{Correspondence, ProjectorMap};
use crate::depth::Steps;
use crate::Gray;
use crate::Rgba;
use lumap_core::geom::Vec2;

/// The side of the tiles the picture is judged in, projector pixels.
pub const TILE: u32 = 64;
/// Projector pixels between the samples a tile is judged by.
const STRIDE: u32 = 4;
/// Projector pixels added round a job's box, so its edges are read with the rest.
pub const PAD: u32 = 16;
/// A tile at this doubt or more is doubtful.
pub const DOUBTFUL: f64 = 0.25;
/// The most tiles a job's box spans either way: a bigger doubtful area is cut into several.
pub const MAX_SIDE: u32 = 6;
/// A reading this many finest stripe pairs short (a band 8 pixels wide or wider) is coarse.
pub const COARSE_BAND: u8 = 3;
/// Per-axis reading error (projector px) at or above which a reading counts as coarse when
/// `cam2proj-error.png` is present.
const COARSE_SIGMA_PX: f64 = 2.0;
/// Chance of being plain wrong at or above which a reading counts as coarse when error data exists.
const COARSE_WRONG: f64 = 0.25;
/// White at or above this, with the projector adding plenty, is a glossy or pale surface that
/// glares and bleeds into its neighbours.
pub const GLOSS_WHITE: u8 = 235;
/// White over black by this much or more counts toward glare (with [`GLOSS_WHITE`]).
pub const GLARE_GAIN: u8 = 150;
/// The projector adding less than this, in a dark room, is too dark to read well.
pub const DARK_GAIN: u8 = 16;
/// How far, in camera pixels, the map may bend between samples before it is uneven.
const ROUGH: f64 = 3.0;
/// The fewest samples a tile needs to be judged.
const LEAST_SEEN: usize = 8;
/// Projector pixels between the points a surface's outline is checked at.
const OUTLINE_STEP: f64 = 8.0;
/// What a doubtful point of a surface's outline adds to the rank of the job it falls in.
const OUTLINE_WEIGHT: f64 = 0.1;
/// The camera level bright stripes should reach on most things.
const AIM: f64 = 200.0;
/// ...and on a glossy or pale thing, which bleeds well before it clips.
const GLARE_AIM: f64 = 160.0;
/// The stripe level for a thing so bright the camera clips under white: the rig's white box
/// and carton read at about this.
pub const CLIPPED_LEVEL: u8 = 110;
/// ...and for one clipped over most of it.
pub const CLIPPED_DIMMER: u8 = 80;
/// The dim grey round a box that holds a phone's exposure still.
pub const DIM: u8 = crate::closeup::SURROUND;
/// The time one camera frame takes, as a guess, for the estimate.
const FRAME_S: f64 = 0.1;
/// The camera's lag behind the projector, as a guess, for the estimate: a phone streamed over
/// Wi-Fi ran 1.5 to over 4 seconds behind on the rig.
const LAG_S: f64 = 2.5;
/// Merging a job's readings and deriving the scan again, as a guess.
const MERGE_S: f64 = 3.0;

/// Why a place is doubted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// So bright it clips or bleeds: a glossy or pale thing.
    Glare,
    /// Bounced light beat direct light there (a wide stripe switched sign).
    Glow,
    /// The room's light swamps the projector's there (daylight on pale paint).
    Washed,
    /// The projector adds too little light to read.
    Dark,
    /// Nothing read there, only gap-filled or guessed.
    Unread,
    /// Readings that disagree with their neighbours, or a map that is not smooth.
    Uneven,
    /// Only the coarse stripes read.
    Coarse,
    /// The room steps there: the edge of something in front of what is behind it.
    Edge,
    /// Three-number plane fit over this area had too few or poorly spread readings.
    PlaneNotSure,
}

impl Reason {
    /// Every reason, the order settings are chosen in when several apply.
    pub const ALL: [Self; 9] = [
        Self::Glare,
        Self::Glow,
        Self::Washed,
        Self::Dark,
        Self::Unread,
        Self::Uneven,
        Self::Coarse,
        Self::Edge,
        Self::PlaneNotSure,
    ];

    /// A short name for files and scripts.
    pub fn code(self) -> &'static str {
        match self {
            Self::Glare => "glare",
            Self::Glow => "glow",
            Self::Washed => "washed",
            Self::Dark => "dark",
            Self::Unread => "unread",
            Self::Uneven => "uneven",
            Self::Coarse => "coarse",
            Self::Edge => "edge",
            Self::PlaneNotSure => "plane_not_sure",
        }
    }

    /// The reason in a few words, for people.
    pub fn say(self) -> &'static str {
        match self {
            Self::Glare => "glare",
            Self::Glow => "bounced light glow",
            Self::Washed => "washed out by daylight",
            Self::Dark => "too dark",
            Self::Unread => "unread",
            Self::Uneven => "readings disagree",
            Self::Coarse => "only coarse stripes read",
            Self::Edge => "an edge",
            Self::PlaneNotSure => "plane not sure",
        }
    }

    /// How much a full share of this reason counts toward a tile's doubt.
    fn weight(self) -> f64 {
        match self {
            Self::Glare | Self::Glow | Self::Unread | Self::Uneven => 1.0,
            Self::Washed | Self::Dark => 0.8,
            Self::PlaneNotSure => 0.7,
            Self::Coarse => 0.6,
            Self::Edge => 0.5,
        }
    }
}

/// The share of a place's samples that each reason applies to, 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shares {
    /// Gap-filled or guessed.
    pub unread: f64,
    /// Read to a coarse band.
    pub coarse: f64,
    /// Disagreeing with their neighbours, or where the map bends sharply.
    pub uneven: f64,
    /// Clipped, or glossy.
    pub glare: f64,
    /// Bounced light beat direct light (wide stripe switched sign).
    pub glow: f64,
    /// Washed out by the room's light.
    pub washed: f64,
    /// Too dark.
    pub dark: f64,
    /// On a step in the room.
    pub edge: f64,
    /// Three-number plane fit is uncertain (too few or collinear readings).
    pub plane_not_sure: f64,
}

impl Shares {
    /// The share for one reason. An edge counts fully once a quarter of the place is on one:
    /// a step is a line, and a line never covers much of a tile.
    pub fn of(&self, reason: Reason) -> f64 {
        match reason {
            Reason::Glare => self.glare,
            Reason::Glow => self.glow,
            Reason::Washed => self.washed,
            Reason::Dark => self.dark,
            Reason::Unread => self.unread,
            Reason::Uneven => self.uneven,
            Reason::Coarse => self.coarse,
            Reason::Edge => (self.edge * 4.0).min(1.0),
            Reason::PlaneNotSure => self.plane_not_sure,
        }
    }

    /// The doubt: every reason's share, weighted, summed.
    pub fn doubt(&self) -> f64 {
        Reason::ALL.iter().map(|r| r.weight() * self.of(*r)).sum()
    }

    /// The reason that counts most, when any does.
    pub fn main(&self) -> Option<Reason> {
        // The first of equals wins: the order of `ALL`.
        let mut best: Option<(Reason, f64)> = None;
        for r in Reason::ALL {
            let v = r.weight() * self.of(r);
            if v > 0.0 && best.is_none_or(|(_, b)| v > b) {
                best = Some((r, v));
            }
        }
        best.map(|(r, _)| r)
    }
}

/// What a place of the picture came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    /// The share for each reason.
    pub shares: Shares,
    /// The middle camera level there with the projector white.
    pub white: u8,
    /// The brightest tenth of it starts here: what a glossy or pale thing in the place reads.
    pub bright: u8,
    /// ...and black.
    pub black: u8,
    /// How many samples the camera saw.
    pub seen: usize,
}

impl Stats {
    /// The doubt.
    pub fn doubt(&self) -> f64 {
        self.shares.doubt()
    }
}

/// What the doubt is judged from: one projector's scan, and the outlines of the surfaces on it.
pub struct Input<'a> {
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// Projector pixel to camera pixel, with what was filled in or guessed.
    pub map: &'a ProjectorMap,
    /// The camera's view with the projector white (exposure-normalised)...
    pub white: &'a Gray,
    /// ...and black (exposure-normalised).
    pub black: &'a Gray,
    /// Saved exposure gain for `white` (`1.0` when unknown). Multiplied back to recover sensor levels.
    pub white_gain: f64,
    /// Saved exposure gain for `black` (`1.0` when unknown).
    pub black_gain: f64,
    /// Camera-resolution mask (`> 0`) where bounced light switched the sign of wide stripes.
    pub glow: Option<&'a Gray>,
    /// Optional per-reading error layer (`cam2proj-error.png`); falls back to `COARSE_BAND` when
    /// absent or for `KIND_OLD` pixels.
    pub errors: Option<&'a Rgba>,
    /// Where the room steps back, when known.
    pub steps: Option<&'a Steps>,
    /// Each surface's id and outline, projector pixels.
    pub surfaces: &'a [(String, Vec<Vec2>)],
}

/// Multiplies an exposure-normalised level back by `gain` to recover what the camera sensor saw.
fn sensor_level(normalised: u8, gain: f64) -> u8 {
    let g = if gain.is_finite() && gain > 0.0 {
        gain
    } else {
        1.0
    };
    (f64::from(normalised) * g).round().clamp(0.0, 255.0) as u8
}

/// The middle of some levels.
fn middle(v: &mut [u8]) -> u8 {
    rank(v, 0.5)
}

/// The level `share` of the way up some levels.
fn rank(v: &mut [u8], share: f64) -> u8 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    let at = ((v.len() - 1) as f64 * share).round() as usize;
    v[at.min(v.len() - 1)]
}

fn sorted_at(sorted: &[u8], share: f64) -> u8 {
    if sorted.is_empty() {
        return 0;
    }
    let at = ((sorted.len() - 1) as f64 * share).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

/// The camera pixel index nearest a camera position, inside the picture.
fn pixel(corr: &Correspondence, c: Vec2) -> Option<usize> {
    if !c.is_finite() || c.x < 0.0 || c.y < 0.0 {
        return None;
    }
    let (x, y) = (c.x as u32, c.y as u32);
    (x < corr.cam_w && y < corr.cam_h).then(|| (y * corr.cam_w + x) as usize)
}

fn is_coarse(corr: &Correspondence, errors: Option<&Rgba>, i: usize) -> bool {
    if let Some(layer) = errors.filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h)) {
        if let Some(e) = crate::reading_error::error_at(layer, corr, i) {
            if e.kind() != crate::reading_error::KIND_OLD {
                return e.sigma[0].max(e.sigma[1]) >= COARSE_SIGMA_PX || e.wrong >= COARSE_WRONG;
            }
        }
    }
    corr.band(i) >= COARSE_BAND
}

impl Input<'_> {
    /// Judges the projector pixels from `(x0, y0)` up to `(x1, y1)`. `None` when the camera
    /// saw too little of it.
    pub fn judge(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> Option<Stats> {
        let (x1, y1) = (x1.min(self.map.proj_w), y1.min(self.map.proj_h));
        let mut seen = 0usize;
        let mut read = 0usize;
        let mut count = [0usize; 8];
        let (mut whites, mut blacks) = (Vec::new(), Vec::new());
        let at = |x: i64, y: i64| {
            (x >= 0 && y >= 0)
                .then(|| self.map.get(x as u32, y as u32))
                .flatten()
        };
        let s = i64::from(STRIDE);
        for y in (y0..y1).step_by(STRIDE as usize) {
            for x in (x0..x1).step_by(STRIDE as usize) {
                let Some(c) = self.map.get(x, y) else {
                    continue;
                };
                let Some(i) = pixel(self.corr, c) else {
                    continue;
                };
                seen += 1;
                let (w, b) = (
                    sensor_level(self.white.data[i], self.white_gain),
                    sensor_level(self.black.data[i], self.black_gain),
                );
                whites.push(w);
                blacks.push(b);
                let gain = w.saturating_sub(b);
                let washed = crate::trouble::washed(w, b);
                if w >= crate::trouble::CLIPPED || (w >= GLOSS_WHITE && gain >= GLARE_GAIN) {
                    count[0] += 1;
                } else if washed {
                    count[1] += 1;
                } else if gain < DARK_GAIN {
                    count[2] += 1;
                }
                if self
                    .glow
                    .is_some_and(|g| g.data.get(i).copied().unwrap_or(0) > 0)
                {
                    count[7] += 1;
                }
                let step = self.steps.is_some_and(|st| st.is_step(c));
                if step {
                    count[6] += 1;
                }
                if self.map.is_filled(x, y) {
                    count[3] += 1;
                    continue;
                }
                read += 1;
                let (cx, cy) = (i as u32 % self.corr.cam_w, i as u32 / self.corr.cam_w);
                let disagrees = self
                    .corr
                    .get(cx, cy)
                    .is_some_and(|p| !self.corr.agrees(cx, cy, p));
                // The map bends: the camera position half way between two neighbours is not
                // where this pixel lands. Where the room steps, it bends by right.
                let (xi, yi) = (i64::from(x), i64::from(y));
                let bent = [(s, 0), (0, s)].iter().any(|(dx, dy)| {
                    match (at(xi - dx, yi - dy), at(xi + dx, yi + dy)) {
                        (Some(a), Some(b)) => {
                            let mid = Vec2::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y));
                            mid.distance(c) > ROUGH
                        }
                        _ => false,
                    }
                });
                if disagrees || (bent && !step) {
                    count[4] += 1;
                }
                if self.corr.get(cx, cy).is_some() && is_coarse(self.corr, self.errors, i) {
                    count[5] += 1;
                }
            }
        }
        if seen < LEAST_SEEN {
            return None;
        }
        whites.sort_unstable();
        blacks.sort_unstable();
        let of = |n: usize, all: usize| n as f64 / all.max(1) as f64;
        Some(Stats {
            shares: Shares {
                glare: of(count[0], seen),
                glow: of(count[7], seen),
                washed: of(count[1], seen),
                dark: of(count[2], seen),
                unread: of(count[3], seen),
                uneven: of(count[4], read),
                coarse: of(count[5], read),
                edge: of(count[6], seen),
                plane_not_sure: 0.0,
            },
            bright: sorted_at(&whites, 0.9),
            white: sorted_at(&whites, 0.5),
            black: sorted_at(&blacks, 0.5),
            seen,
        })
    }

    /// Judges the picture tile by tile.
    pub fn tiles(&self) -> Tiles {
        let (cols, rows) = (
            self.map.proj_w.div_ceil(TILE),
            self.map.proj_h.div_ceil(TILE),
        );
        let mut tiles = Vec::with_capacity((cols * rows) as usize);
        for r in 0..rows {
            for c in 0..cols {
                tiles.push(self.judge(c * TILE, r * TILE, (c + 1) * TILE, (r + 1) * TILE));
            }
        }
        Tiles {
            cols,
            rows,
            size: (self.map.proj_w, self.map.proj_h),
            tiles,
        }
    }
}

/// A tile's column and row.
type Tile = (u32, u32);

/// The picture judged tile by tile.
#[derive(Debug, Clone)]
pub struct Tiles {
    /// Tiles across.
    pub cols: u32,
    /// Tiles down.
    pub rows: u32,
    /// The projector's size.
    pub size: (u32, u32),
    /// Row by row; `None` where the camera saw too little.
    pub tiles: Vec<Option<Stats>>,
}

impl Tiles {
    /// The tile at column `c`, row `r`.
    pub fn at(&self, c: u32, r: u32) -> Option<&Stats> {
        (c < self.cols && r < self.rows)
            .then(|| self.tiles[(r * self.cols + c) as usize].as_ref())
            .flatten()
    }

    /// The main reason the tile at `(c, r)` is doubtful, when it is.
    pub fn doubtful(&self, c: u32, r: u32) -> Option<Reason> {
        self.at(c, r)
            .filter(|t| t.doubt() >= DOUBTFUL)
            .and_then(|t| t.shares.main())
    }

    /// The tile a projector point falls in.
    fn tile_of(&self, p: Vec2) -> Option<(u32, u32)> {
        let inside = p.is_finite()
            && p.x >= 0.0
            && p.y >= 0.0
            && p.x < f64::from(self.size.0)
            && p.y < f64::from(self.size.1);
        inside.then_some((p.x as u32 / TILE, p.y as u32 / TILE))
    }

    /// How far a surface's outline (projector pixels) runs through doubtful tiles, 0 to 1.
    pub fn outline_share(&self, outline: &[Vec2]) -> f64 {
        let points = crate::outline::densify(outline, OUTLINE_STEP);
        if points.is_empty() {
            return 0.0;
        }
        let doubtful = points
            .iter()
            .filter(|p| {
                self.tile_of(**p)
                    .is_some_and(|(c, r)| self.doubtful(c, r).is_some())
            })
            .count();
        doubtful as f64 / points.len() as f64
    }

    /// The doubtful tiles in groups: neighbours with the same main reason, cut into pieces no
    /// more than [`MAX_SIDE`] tiles a side.
    fn groups(&self) -> Vec<(Reason, Vec<(u32, u32)>)> {
        let n = (self.cols * self.rows) as usize;
        let mut done = vec![false; n];
        let mut out = Vec::new();
        for start in 0..n {
            let (c0, r0) = (start as u32 % self.cols, start as u32 / self.cols);
            if done[start] {
                continue;
            }
            let Some(reason) = self.doubtful(c0, r0) else {
                continue;
            };
            let mut group = Vec::new();
            let mut stack = vec![(c0, r0)];
            done[start] = true;
            while let Some((c, r)) = stack.pop() {
                group.push((c, r));
                let near = [
                    (c.wrapping_sub(1), r),
                    (c + 1, r),
                    (c, r.wrapping_sub(1)),
                    (c, r + 1),
                ];
                for (nc, nr) in near {
                    if nc >= self.cols || nr >= self.rows {
                        continue;
                    }
                    let k = (nr * self.cols + nc) as usize;
                    if !done[k] && self.doubtful(nc, nr) == Some(reason) {
                        done[k] = true;
                        stack.push((nc, nr));
                    }
                }
            }
            // A big area in pieces: a close-up of a whole wall is just another room scan.
            let mut pieces: Vec<(Tile, Vec<Tile>)> = Vec::new();
            for t in group {
                let key = (t.0 / MAX_SIDE, t.1 / MAX_SIDE);
                match pieces.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, v)) => v.push(t),
                    None => pieces.push((key, vec![t])),
                }
            }
            out.extend(pieces.into_iter().map(|(_, v)| (reason, v)));
        }
        out
    }
}

/// How a close-up job shows its stripes and photographs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Bright stripes, of 255.
    pub level: u8,
    /// Dark stripes.
    pub low: u8,
    /// Everything outside the box: black, so glare does not spill, or a dim grey that holds a
    /// phone's exposure still.
    pub surround: u8,
    /// The finest stripe bit shown.
    pub finest: u32,
    /// Frames whose median makes each photo.
    pub frames: usize,
    /// How long each picture is up before its photo starts, milliseconds.
    pub settle_ms: u64,
    /// A stripe and its inverse must differ by this many levels to be read.
    pub min_diff: u8,
}

/// The stripe level that brings a place reading `black` under black and `white` under full
/// white to about `aim`: brightness scales with level (the projector's gamma and the
/// camera's roughly cancel).
fn level_for(white: u8, black: u8, aim: f64, least: f64, most: f64) -> u8 {
    let gain = f64::from(white.saturating_sub(black));
    if gain < 1.0 {
        return most as u8;
    }
    (255.0 * (aim - f64::from(black)).max(0.0) / gain)
        .clamp(least, most)
        .round() as u8
}

/// The settings for a place doubted for `reason`, with what was measured there.
///
/// - Glare: dimmer stripes, by the measured white (110 for a place that clips, 80 when most of
///   it does), on black, so the light does not spill onto the neighbours and bounce back.
/// - Washed out: the brightest stripes there are, black between, the median of 7 frames after
///   a long settle, and a floor of 3 levels.
/// - Dark: full stripes on a dim grey that keeps the camera's exposure up, 5 frames.
/// - Unread, uneven, coarse: stripes lit for the place, on dim grey, 5 frames (7 for uneven
///   readings: noise), a lower floor than the room scan's.
/// - An edge, or a place an edge runs through: one bit finer.
pub fn choose(reason: Reason, stats: &Stats) -> Settings {
    let (white, black, bright) = (stats.white, stats.black, stats.bright);
    let lit = level_for(white, black, AIM, 80.0, 255.0);
    let mut s = match reason {
        Reason::Glare => {
            // By what the glossy or pale thing reads, not the place round it.
            let level = if bright >= crate::trouble::CLIPPED {
                if stats.shares.glare > 0.6 {
                    CLIPPED_DIMMER
                } else {
                    CLIPPED_LEVEL
                }
            } else {
                level_for(bright, black, GLARE_AIM, 60.0, 160.0)
            };
            Settings {
                level,
                low: level / 8,
                surround: 0,
                finest: crate::closeup::FINEST,
                frames: 5,
                settle_ms: 1500,
                min_diff: 4,
            }
        }
        Reason::Glow => Settings {
            // Black surround keeps the reflecting wall dark while re-scanning the glowing tile.
            level: lit,
            low: 0,
            surround: 0,
            finest: crate::closeup::FINEST,
            frames: 7,
            settle_ms: 1500,
            min_diff: 4,
        },
        Reason::Washed => Settings {
            level: 255,
            low: 0,
            surround: DIM,
            finest: crate::closeup::FINEST,
            frames: 7,
            settle_ms: 1800,
            min_diff: crate::closeup::SLOW_MIN_DIFF,
        },
        Reason::Dark => Settings {
            level: 255,
            low: 0,
            surround: DIM,
            finest: crate::closeup::FINEST,
            frames: 5,
            settle_ms: 1500,
            min_diff: 4,
        },
        Reason::Unread | Reason::Uneven | Reason::Coarse => Settings {
            level: lit,
            low: lit / 4,
            surround: DIM,
            finest: crate::closeup::FINEST,
            frames: if reason == Reason::Uneven { 7 } else { 5 },
            settle_ms: if reason == Reason::Uneven { 1500 } else { 1200 },
            min_diff: 4,
        },
        Reason::Edge => Settings {
            level: lit,
            low: lit / 4,
            surround: DIM,
            finest: crate::closeup::FINEST - 1,
            frames: 3,
            settle_ms: 1200,
            min_diff: 5,
        },
        Reason::PlaneNotSure => Settings {
            level: lit,
            low: lit / 4,
            surround: DIM,
            finest: crate::closeup::FINEST - 1,
            frames: 5,
            settle_ms: 1500,
            min_diff: 4,
        },
    };
    let faint = matches!(reason, Reason::Washed | Reason::Dark);
    if !faint && stats.shares.of(Reason::Edge) >= 1.0 {
        s.finest = s.finest.min(crate::closeup::FINEST - 1);
    }
    s
}

/// A close-up scan to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// The box, projector pixels: left, top, width, height.
    pub area: [u32; 4],
    /// Why it is doubted.
    pub reason: Reason,
    /// How to scan it.
    pub settings: Settings,
    /// The surfaces whose outline runs through it, most of it first.
    pub surfaces: Vec<String>,
    /// How much it is worth: the doubt of its tiles, and of the outlines through it.
    pub rank: f64,
    /// How long it takes, as a guess, in seconds.
    pub seconds: f64,
}

impl Job {
    /// The close-up scan of this job on a projector of `size`. `None` for a box with nothing
    /// in it.
    pub fn scan(&self, size: (u32, u32)) -> Option<Closeup> {
        let mut scan = Closeup::new(size, self.area)?;
        let s = self.settings;
        (scan.level, scan.low, scan.surround) = (s.level, s.low, s.surround);
        scan.finest = s.finest;
        scan.min_diff = s.min_diff;
        Some(scan)
    }
}

/// How long a job of these settings takes over `area`, in seconds, as a guess: every photo
/// waits for the picture to settle and the camera's lag, then takes its frames.
pub fn seconds(size: (u32, u32), area: [u32; 4], settings: &Settings) -> f64 {
    // The stripes, and the box lit and dark first, to tell whether it can be read at all.
    let photos = 2 + Job {
        area,
        reason: Reason::Unread,
        settings: *settings,
        surfaces: Vec::new(),
        rank: 0.0,
        seconds: 0.0,
    }
    .scan(size)
    .map_or(0, |s| s.shots().len());
    let each = settings.settle_ms as f64 / 1000.0 + settings.frames as f64 * FRAME_S + LAG_S;
    photos as f64 * each + MERGE_S
}

/// The box round some tiles, padded and kept in the picture: left, top, width, height.
fn box_of(tiles: &[(u32, u32)], size: (u32, u32)) -> [u32; 4] {
    let (mut c0, mut r0, mut c1, mut r1) = (u32::MAX, u32::MAX, 0, 0);
    for (c, r) in tiles {
        (c0, r0, c1, r1) = (c0.min(*c), r0.min(*r), c1.max(*c), r1.max(*r));
    }
    let x0 = (c0 * TILE).saturating_sub(PAD);
    let y0 = (r0 * TILE).saturating_sub(PAD);
    let x1 = ((c1 + 1) * TILE + PAD).min(size.0);
    let y1 = ((r1 + 1) * TILE + PAD).min(size.1);
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// The surfaces whose outline passes through `area`, and how many doubtful points of their
/// outlines lie in it, most first.
fn crossing(input: &Input<'_>, tiles: &Tiles, area: [u32; 4]) -> (Vec<String>, usize) {
    let [x, y, w, h] = area.map(f64::from);
    let mut found: Vec<(String, usize, usize)> = Vec::new();
    for (id, outline) in input.surfaces {
        let points = crate::outline::densify(outline, OUTLINE_STEP);
        let inside: Vec<&Vec2> = points
            .iter()
            .filter(|p| p.x >= x && p.y >= y && p.x < x + w && p.y < y + h)
            .collect();
        if inside.is_empty() {
            continue;
        }
        let doubtful = inside
            .iter()
            .filter(|p| {
                tiles
                    .tile_of(***p)
                    .is_some_and(|(c, r)| tiles.doubtful(c, r).is_some())
            })
            .count();
        found.push((id.clone(), inside.len(), doubtful));
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    let doubtful = found.iter().map(|f| f.2).sum();
    (found.into_iter().map(|f| f.0).collect(), doubtful)
}

/// The job for one box (projector pixels: left, top, width, height), its settings chosen for
/// what the scan read there: a close-up asked for by hand. A place with nothing wrong is read
/// as one only coarsely read: finer, and lit for it. `None` when the camera saw too little of it.
pub fn job_for(input: &Input<'_>, area: [u32; 4]) -> Option<Job> {
    job_or(input, area, Reason::Coarse)
}

/// The job for a box where two cameras disagree about what they see. The wall camera alone may
/// find nothing wrong there: it is read again as a place whose readings disagree then.
pub fn job_disagreeing(input: &Input<'_>, area: [u32; 4]) -> Option<Job> {
    job_or(input, area, Reason::Uneven)
}

/// The job for one box, `otherwise` its reason when the scan shows nothing wrong there.
fn job_or(input: &Input<'_>, area: [u32; 4], otherwise: Reason) -> Option<Job> {
    let size = (input.map.proj_w, input.map.proj_h);
    let scan = Closeup::new(size, area)?;
    let [x, y, w, h] = scan.area;
    let stats = input.judge(x, y, x + w, y + h)?;
    let reason = stats.shares.main().unwrap_or(otherwise);
    let settings = choose(reason, &stats);
    let tiles = input.tiles();
    let (surfaces, _) = crossing(input, &tiles, scan.area);
    Some(Job {
        area: scan.area,
        reason,
        settings,
        surfaces,
        rank: stats.doubt(),
        seconds: seconds(size, scan.area, &settings),
    })
}

/// Every close-up worth running on one projector, most worth first.
pub fn candidates(input: &Input<'_>) -> Vec<Job> {
    let tiles = input.tiles();
    candidates_for(input, &tiles)
}

fn candidates_for(input: &Input<'_>, tiles: &Tiles) -> Vec<Job> {
    let size = tiles.size;
    let mut jobs: Vec<Job> = tiles
        .groups()
        .into_iter()
        .filter_map(|(reason, group)| {
            let stats: Vec<&Stats> = group.iter().filter_map(|(c, r)| tiles.at(*c, *r)).collect();
            let seen: usize = stats.iter().map(|s| s.seen).sum();
            let weighted = |f: fn(&Shares) -> f64| {
                stats
                    .iter()
                    .map(|s| f(&s.shares) * s.seen as f64)
                    .sum::<f64>()
                    / seen.max(1) as f64
            };
            let mut whites: Vec<u8> = stats.iter().map(|s| s.white).collect();
            let mut blacks: Vec<u8> = stats.iter().map(|s| s.black).collect();
            let pooled = Stats {
                shares: Shares {
                    unread: weighted(|s| s.unread),
                    coarse: weighted(|s| s.coarse),
                    uneven: weighted(|s| s.uneven),
                    glare: weighted(|s| s.glare),
                    glow: weighted(|s| s.glow),
                    washed: weighted(|s| s.washed),
                    dark: weighted(|s| s.dark),
                    edge: weighted(|s| s.edge),
                    plane_not_sure: weighted(|s| s.plane_not_sure),
                },
                white: middle(&mut whites),
                bright: stats.iter().map(|s| s.bright).max().unwrap_or(0),
                black: middle(&mut blacks),
                seen,
            };
            let area = box_of(&group, size);
            Closeup::new(size, area)?;
            let settings = choose(reason, &pooled);
            let (surfaces, on_outline) = crossing(input, tiles, area);
            let doubt: f64 = stats.iter().map(|s| s.doubt()).sum();
            Some(Job {
                area,
                reason,
                settings,
                surfaces,
                rank: doubt + OUTLINE_WEIGHT * on_outline as f64,
                seconds: seconds(size, area, &settings),
            })
        })
        .collect();
    jobs.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    jobs
}

/// How much close-up checking a scan may do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// The most jobs.
    pub jobs: usize,
    /// The most time, in seconds, as estimated.
    pub seconds: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            jobs: 6,
            seconds: 240.0,
        }
    }
}

/// The items worth most (by their job's rank) that fit the limits, in that order, and how
/// many were left out. A job that does not fit the time left is passed over for a smaller one
/// after it.
pub fn limit<T>(mut items: Vec<T>, job: impl Fn(&T) -> &Job, limits: &Limits) -> (Vec<T>, usize) {
    items.sort_by(|a, b| job(b).rank.total_cmp(&job(a).rank));
    let total = items.len();
    let mut spent = 0.0;
    let mut kept = Vec::new();
    for item in items {
        let s = job(&item).seconds;
        if kept.len() < limits.jobs && spent + s <= limits.seconds {
            spent += s;
            kept.push(item);
        }
    }
    let left = total - kept.len();
    (kept, left)
}

/// What the doubt map came to for one projector.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The jobs to run, most worth first.
    pub jobs: Vec<Job>,
    /// Jobs worth running that the limits left out.
    pub left_out: usize,
    /// For each surface, how far its outline runs through doubtful tiles, 0 to 1.
    pub surfaces: Vec<(String, f64)>,
    /// Doubtful tiles in all.
    pub doubtful: usize,
}

/// The close-up jobs for one projector's scan, within the limits.
pub fn plan(input: &Input<'_>, limits: &Limits) -> Plan {
    let tiles = input.tiles();
    let doubtful = (0..tiles.rows)
        .flat_map(|r| (0..tiles.cols).map(move |c| (c, r)))
        .filter(|(c, r)| tiles.doubtful(*c, *r).is_some())
        .count();
    let surfaces = input
        .surfaces
        .iter()
        .map(|(id, outline)| (id.clone(), tiles.outline_share(outline)))
        .collect();
    let (jobs, left_out) = limit(candidates_for(input, &tiles), |j| j, limits);
    Plan {
        jobs,
        left_out,
        surfaces,
        doubtful,
    }
}

/// Hands one doubtful tile into the single-door second pass planner.
#[must_use]
pub fn wish_for(
    reason: Reason,
    stats: &Stats,
    cell: (u32, u32),
    area_px: f64,
) -> crate::second_pass::CellWish {
    crate::second_pass::wish_from_doubt(reason, stats, cell.0, cell.1, area_px)
}

/// Hands every doubtful tile on one projector into the single-door second pass planner
/// (`crate::second_pass`) instead of starting separate close-up passes.
#[must_use]
pub fn wishes(input: &Input<'_>) -> Vec<crate::second_pass::CellWish> {
    crate::second_pass::wishes_from_doubt(input)
}

#[path = "doubt_warnings.rs"]
mod warnings;
pub use warnings::{
    ambient_floor_warning, collapsed_decode_warning, exposure_swing_warning, scan_quality_warnings,
    ScanWarning, HIGH_AMBIENT_FLOOR, MAX_ADJACENT_GAIN_RATIO, MAX_GAIN_RATIO, MIN_VALID_DECODE,
};

#[cfg(test)]
#[path = "doubt_tests.rs"]
mod tests;
