//! Places of a room an effect can hold on to: the shelves and lips water pools on and
//! fireflies perch on, the corners arcs jump between, the things that stand proudest of the
//! wall. They come from the features a scan named and from its relief, in the pixels the
//! effects draw in, so an effect never has to read a scan's outlines itself.

use super::Field;
use crate::room_features::{FeatureKind, RoomFeature, Why};
use lumap_core::geom::Vec2;

/// The least relief (see `RoomFields::relief`) that counts as a peak.
const PEAK_LEAST: f32 = 0.15;
/// How far apart two peaks are at least, as a share of the frame's shorter side.
const PEAK_APART: f32 = 1.0 / 8.0;
/// The most peaks told.
const PEAKS: usize = 12;

/// A straight run to move along: the line of a ledge, or the top of a lip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rail {
    /// One end, in source pixels: the left end of a level rail, the top of an upright one.
    pub a: [f32; 2],
    /// The other end.
    pub b: [f32; 2],
    /// The way off the surface the scan gave it (unit length, y down, so `[0, -1]` is up), or
    /// zero where it gave none.
    pub normal: [f32; 2],
    /// How good it looked to the scan, 0 to 1.
    pub score: f32,
    /// Whether the scan is sure it stands out from the wall. One it doubts may be a shadow or
    /// paint: [`RoomAnchors::rails`] leaves it out.
    pub sure: bool,
}

impl Rail {
    /// How long the rail is, in source pixels.
    #[must_use]
    pub fn length(&self) -> f32 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }

    /// The point a share `t` of the way from `a` to `b` (0 to 1, kept within).
    #[must_use]
    pub fn at(&self, t: f32) -> [f32; 2] {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        [
            self.a[0] + (self.b[0] - self.a[0]) * t,
            self.a[1] + (self.b[1] - self.a[1]) * t,
        ]
    }

    /// Whether the rail runs more across than down: something can rest on it.
    #[must_use]
    pub fn is_level(&self) -> bool {
        (self.b[0] - self.a[0]).abs() >= (self.b[1] - self.a[1]).abs()
    }
}

/// A single place: where a ledge meets an upright edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Where, in source pixels.
    pub at: [f32; 2],
    /// The way out of the corner the scan gave it (unit length), or zero.
    pub normal: [f32; 2],
    /// How sure the scan is of it, 0 to 1.
    pub score: f32,
}

/// A place that stands prouder of the wall than what is round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Where, in source pixels.
    pub at: [f32; 2],
    /// The relief there, 0 to 1.
    pub height: f32,
}

/// Everything of a room an effect can hold on to, in source pixels. What the scan marked to
/// be kept dark is never among it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoomAnchors {
    /// The level and the upright edges, as the line each runs along, at the angle it leans:
    /// in the scan's order, the ones it is sure of first and then the ones it doubts.
    pub ledges: Vec<Rail>,
    /// The lips, as their top edge, doubted ones too.
    pub lips: Vec<Rail>,
    /// The corners.
    pub corners: Vec<Anchor>,
    /// What stands proudest of the wall, the broadest and highest first (see [`peaks`]).
    pub peaks: Vec<Peak>,
}

/// A direction at unit length; zero stays zero, and so does anything that is not a number.
fn unit(v: [f64; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-9 {
        [(v[0] / len) as f32, (v[1] / len) as f32]
    } else {
        [0.0; 2]
    }
}

/// A place in source pixels, kept inside the frame. `None` when it is no number.
fn inside(p: Vec2, size: (u32, u32)) -> Option<[f32; 2]> {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    p.is_finite().then(|| {
        [
            (p.x * w).clamp(0.0, w) as f32,
            (p.y * h).clamp(0.0, h) as f32,
        ]
    })
}

impl RoomAnchors {
    /// The anchors the scan's `features` give, for a frame of `size` (the peaks are added
    /// from the relief, see [`peaks`]).
    #[must_use]
    pub fn from_features(features: &[RoomFeature], size: (u32, u32)) -> Self {
        let mut out = Self::default();
        for f in features {
            // A shadow is nothing to hold on to: it goes when the light does.
            if f.keep_dark || f.why == Why::MaybeShadow || f.outline.is_empty() {
                continue;
            }
            let (normal, score) = (unit(f.normal), f.score.clamp(0.0, 1.0) as f32);
            let (Some(a), Some(b)) = (inside(f.ends[0], size), inside(f.ends[1], size)) else {
                continue;
            };
            let rail = Rail {
                a,
                b,
                normal,
                score,
                sure: f.sure,
            };
            match f.kind {
                FeatureKind::Ledge | FeatureKind::Upright => out.ledges.push(rail),
                FeatureKind::Lip => out.lips.push(rail),
                FeatureKind::Corner => {
                    if let Some(at) = inside(f.middle(), size) {
                        out.corners.push(Anchor { at, normal, score });
                    }
                }
                FeatureKind::Clutter => {}
            }
        }
        out
    }

    /// Every rail the scan is sure of, ledges first and then lips: what an effect may put
    /// weight on. With none, Cascade and pool only rains, Room wave tank drops anywhere and
    /// Fireflies perch in corners and along edges.
    pub fn rails(&self) -> impl Iterator<Item = &Rail> {
        self.ledges.iter().chain(&self.lips).filter(|r| r.sure)
    }

    /// Every single place: the corners, both ends of every rail the scan is sure of, and the
    /// peaks. What an effect strings something between.
    pub fn points(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.corners
            .iter()
            .map(|c| c.at)
            .chain(self.rails().flat_map(|r| [r.a, r.b]))
            .chain(self.peaks.iter().map(|p| p.at))
    }

    /// True when the scan gave nothing to hold on to that it is sure of.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points().next().is_none()
    }
}

/// What stands proudest of the wall in a smoothed `relief`: the place that is highest over
/// its surroundings, then the next such at least an eighth of the frame's shorter side from
/// every one before it, and so on, at most twelve. Something flat-topped gives its middle,
/// not its rim.
#[must_use]
pub fn peaks(relief: &Field) -> Vec<Peak> {
    let (w, h) = (relief.width as usize, relief.height as usize);
    let mut out: Vec<Peak> = Vec::new();
    if w == 0 || h == 0 || relief.data.len() != w * h || relief.max() < PEAK_LEAST {
        return out;
    }
    let apart = (relief.width.min(relief.height) as f32 * PEAK_APART).max(2.0);
    // Over a flat top every pixel is as high as the next: the wide mean is highest in its
    // middle, so that is where its peak is put.
    let wide = relief.blurred((apart / 2.0) as u32);
    let centre = |i: usize| [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
    while out.len() < PEAKS {
        let mut best: Option<(usize, f32)> = None;
        for (i, height) in relief.data.iter().enumerate() {
            if *height < PEAK_LEAST || best.is_some_and(|(_, v)| wide.data[i] <= v) {
                continue;
            }
            let at = centre(i);
            let clear = out
                .iter()
                .all(|p| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) >= apart);
            if clear {
                best = Some((i, wide.data[i]));
            }
        }
        let Some((i, _)) = best else {
            break;
        };
        out.push(Peak {
            at: centre(i),
            height: relief.data[i],
        });
    }
    out
}
