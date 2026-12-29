//! Which part of a picture a surface shows, and how a picture that is not the surface's shape
//! sits on it: stretched to it, filling it with the overhang cut off, or whole with bars.
//!
//! Everything here is arithmetic on the surface, the size of the picture and the projector's
//! size in pixels, worked out again for every frame. So a moved corner or a picture that
//! changes size needs nothing stored, and one source sits right on two surfaces at once.
//!
//! # How a surface's shape is measured
//!
//! A projector sees a panel that leans away from it foreshortened: a square one may look half
//! as wide as it is tall. The four corners say by how much, because the far side also looks
//! shorter than the near one. [`shown`] takes the plane the corners lie in, seen from a
//! projector that throws [`THROW`] times as far as its picture is wide, and gives the panel's
//! own width over its height. A curved surface is measured the same way from its four outer
//! corners, then by how much longer its curved sides are than the straight lines between them.
//!
//! How wrong it can be, worked out over 80 000 made-up panels with throws from 0.9 to 2.2 and
//! up to half a picture of lens shift. Facing the projector: exact. Leaning 30 degrees: 3 to
//! 7 % in the middle case, 28 % at worst. Leaning 45 degrees: 6 to 9 %, 43 % at worst. The plain
//! average of the sides gives 25 % and 152 % at 45 degrees. A curve that bulges straight at the projector
//! hides its own depth, and is taken to be flatter than it is.

use super::{Project, SourceKind, Surface};
use crate::geom::{Homography, Vec2};
use crate::mask::Mask;
use crate::warp::{BezierMesh, WarpKind};
use serde::{Deserialize, Serialize};

/// A region of the source to sample, in normalised source coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }
}

/// What happens to a picture that is not the shape of its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    /// It is pulled to the surface's shape.
    #[default]
    Stretch,
    /// It covers the surface in its own shape; what hangs over is cut off.
    Fill,
    /// All of it shows in its own shape, with bars beside it or above and below.
    Whole,
}

impl FitMode {
    /// Every mode, in the order of their numbers in `/surface/<id>/fit`.
    pub const ALL: [Self; 3] = [Self::Stretch, Self::Fill, Self::Whole];

    /// Its name in a message: `stretch`, `fill` or `whole`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Stretch => "stretch",
            Self::Fill => "fill",
            Self::Whole => "whole",
        }
    }
}

/// Where Fill holds the picture when nobody has said: the middle, a little above half way
/// down, because that is where faces are.
pub const FOCUS: Vec2 = Vec2 { x: 0.5, y: 0.42 };

fn default_focus() -> Vec2 {
    FOCUS
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// How a surface's picture sits on it. The default is stretched, which is what every show
/// saved before there was a choice holds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    /// The choice.
    #[serde(default)]
    pub mode: FitMode,
    /// The point of the picture, 0 to 1 each way inside the crop, that Fill keeps in view: it
    /// falls as far across the surface as it is across the picture.
    #[serde(default = "default_focus")]
    pub focus: Vec2,
    /// How far on the way to the next mode it is, from 0 up to 1: a cue's fade or a fader
    /// moves the picture from one to the other without a jump.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub toward_next: f64,
    /// True when somebody picked the mode for this surface: the next photo put there keeps it,
    /// also when it is Stretch, which a show from before there was a choice holds too.
    #[serde(default, skip_serializing_if = "is_false")]
    pub chosen: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(v: &bool) -> bool {
    !*v
}

impl Default for Fit {
    fn default() -> Self {
        Self::of(FitMode::Stretch)
    }
}

impl Fit {
    /// `mode` with the focus where it starts.
    #[must_use]
    pub fn of(mode: FitMode) -> Self {
        Self {
            mode,
            focus: FOCUS,
            toward_next: 0.0,
            chosen: false,
        }
    }

    /// What a surface gets when `kind` is put on it. Photos and films fill it; a screen, a
    /// window, a Spout picture and a camera stay whole, because what is cut off a window is a
    /// button somebody needs. Everything lumap draws itself is drawn at the surface's shape.
    #[must_use]
    pub fn for_content(kind: &SourceKind) -> Self {
        Self::of(match kind {
            SourceKind::Image { .. }
            | SourceKind::Video { .. }
            | SourceKind::Sequence { .. }
            | SourceKind::Turns(_) => FitMode::Fill,
            SourceKind::Spout { .. } | SourceKind::Camera { .. } | SourceKind::Screen(_) => {
                FitMode::Whole
            }
            _ => FitMode::Stretch,
        })
    }

    /// True for content drawn for the place it is on: a painted stroke lies under the hand
    /// that draws it and a room effect on the things in the room. Moved or scaled it would
    /// miss them, so no fit applies to it.
    #[must_use]
    pub fn is_not_for(kind: &SourceKind) -> bool {
        matches!(
            kind,
            SourceKind::Room { .. }
                | SourceKind::Paint { .. }
                | SourceKind::RoomView { .. }
                | SourceKind::RoomEdges { .. }
                | SourceKind::BringToLife(_)
                | SourceKind::Illusion(_)
        )
    }

    /// True for the fit of a show that never chose one: not written to the file.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// True when the picture is stretched and nothing else.
    #[must_use]
    pub fn is_stretch(&self) -> bool {
        self.mode == FitMode::Stretch && self.toward_next <= 0.0
    }

    /// As one number: 0 stretched, 1 filling, 2 whole, and between two of them part way.
    #[must_use]
    pub fn number(&self) -> f64 {
        let whole = match self.mode {
            FitMode::Stretch => 0.0,
            FitMode::Fill => 1.0,
            FitMode::Whole => return 2.0,
        };
        whole + self.toward_next.clamp(0.0, 1.0)
    }

    /// Sets the mode from [`Fit::number`], held to 0 to 2. The focus stays.
    pub fn set_number(&mut self, v: f64) {
        // The last step of a fade can land a rounding away from the number it goes to.
        const NEAR: f64 = 1e-6;
        let v = v.clamp(0.0, 2.0);
        let near = v.round();
        let v = if (v - near).abs() < NEAR { near } else { v };
        self.mode = FitMode::ALL[v.floor() as usize];
        self.toward_next = v.fract();
    }

    /// Where the picture falls: `part` is the crop, `picture` the source's size in pixels.
    #[must_use]
    pub fn place(&self, part: Crop, picture: (u32, u32), shown: &Shown) -> Placed {
        let stretched = Placed {
            crop: part,
            edge: None,
        };
        let shape = f64::from(picture.0) * part.w / (f64::from(picture.1) * part.h);
        let ratio = shown.aspect / shape;
        if self.is_stretch() || !(ratio.is_finite() && ratio > 0.0) {
            return stretched;
        }
        let at = |mode| self.over_surface(mode, part, ratio, shown.area);
        let on = if self.toward_next.is_finite() {
            self.toward_next
        } else {
            0.0
        };
        let crop = match self.mode {
            FitMode::Stretch => between(part, at(FitMode::Fill), on),
            FitMode::Fill if on > 0.0 => between(at(FitMode::Fill), at(FitMode::Whole), on),
            mode => at(mode),
        };
        // What the part of the surface that can be seen reaches of the picture.
        let [x0, y0, x1, y1] = shown.area;
        let past = |from: f64, len: f64, a: f64, b: f64, lo: f64, size: f64| {
            const SLACK: f64 = 1e-9;
            from + a * len < lo - SLACK || from + b * len > lo + size + SLACK
        };
        let bars = past(crop.x, crop.w, x0, x1, part.x, part.w)
            || past(crop.y, crop.h, y0, y1, part.y, part.h);
        Placed {
            crop,
            edge: bars.then(|| PictureEdge {
                part,
                soft: [crop.w / shown.pixels[0], crop.h / shown.pixels[1]],
            }),
        }
    }

    /// The crop that puts `part` in `area` of a surface under `mode`, carried on to the whole
    /// of the surface. `ratio` is the area's shape over the picture's.
    fn over_surface(&self, mode: FitMode, part: Crop, ratio: f64, area: [f64; 4]) -> Crop {
        let (mut w, mut h) = (part.w, part.h);
        match mode {
            FitMode::Stretch => return part,
            FitMode::Fill if ratio < 1.0 => w *= ratio,
            FitMode::Fill => h /= ratio,
            FitMode::Whole if ratio < 1.0 => h /= ratio,
            FitMode::Whole => w *= ratio,
        }
        let hold = if mode == FitMode::Fill && self.focus.is_finite() {
            [self.focus.x.clamp(0.0, 1.0), self.focus.y.clamp(0.0, 1.0)]
        } else {
            [0.5, 0.5]
        };
        let (x, y) = (
            part.x + (part.w - w) * hold[0],
            part.y + (part.h - h) * hold[1],
        );
        let (w, h) = (w / (area[2] - area[0]), h / (area[3] - area[1]));
        Crop {
            x: x - area[0] * w,
            y: y - area[1] * h,
            w,
            h,
        }
    }
}

fn between(a: Crop, b: Crop, t: f64) -> Crop {
    let mix = |a: f64, b: f64| a + (b - a) * t.clamp(0.0, 1.0);
    Crop {
        x: mix(a.x, b.x),
        y: mix(a.y, b.y),
        w: mix(a.w, b.w),
        h: mix(a.h, b.h),
    }
}

/// Where a picture falls on its surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// What the surface's own 0 to 1 covers of the source. With bars it reaches outside it.
    pub crop: Crop,
    /// Where the picture ends, when bars show beside it.
    pub edge: Option<PictureEdge>,
}

/// Where a picture ends and its bars begin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureEdge {
    /// The part of the source that is picture; the rest is bars.
    pub part: Crop,
    /// How far past it, across and down in the source, the picture takes to fade out: one
    /// pixel of the projector, so a slanted edge is not a staircase.
    pub soft: [f64; 2],
}

impl PictureEdge {
    /// How much picture there is at `(x, y)` of the source: 1 on it, 0 on a bar.
    #[must_use]
    pub fn cover(&self, x: f64, y: f64) -> f64 {
        let side = |v: f64, from: f64, len: f64, soft: f64| {
            let past = (from - v).max(v - (from + len)).max(0.0);
            (1.0 - past / soft.max(1e-9)).clamp(0.0, 1.0)
        };
        side(x, self.part.x, self.part.w, self.soft[0])
            * side(y, self.part.y, self.part.h, self.soft[1])
    }

    /// The nearest place to `(x, y)` that is read from the picture alone, for a source of
    /// `pixels`: half a pixel inside its edge, where the smooth reading of a neighbour starts to
    /// reach past it. So what the crop left out does not show in the fade. (A picture drawn much
    /// smaller than it is, is read from a shrunk copy, whose pixels at a crop's edge hold a
    /// little of both sides.)
    #[must_use]
    pub fn nearest(&self, x: f64, y: f64, pixels: (u32, u32)) -> (f64, f64) {
        let side = |v: f64, from: f64, len: f64, pixels: u32| {
            let half = (0.5 / f64::from(pixels.max(1))).min(0.5 * len);
            v.max(from + half).min(from + len - half)
        };
        let p = &self.part;
        (side(x, p.x, p.w, pixels.0), side(y, p.y, p.h, pixels.1))
    }
}

/// The part of a surface that can be seen, and its real shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// Its width over its height, as somebody standing in front of it would measure it.
    pub aspect: f64,
    /// The box around it in the surface's own 0 to 1: left, top, right, bottom. All of the
    /// surface, unless a window mask hides an edge of it.
    pub area: [f64; 4],
    /// The whole surface across and down, in the projector's pixels.
    pub pixels: [f64; 2],
}

/// How far a projector stands from the wall, in widths of its picture: the middle of the home
/// and hall projectors people own (0.9 to 2.2).
pub const THROW: f64 = 1.4;

/// The furthest the lean may take a shape from the plain average of its sides, either way.
/// Four corners that no flat panel could give (halfway through a drag) stay sensible.
const MOST_LEAN: f64 = 3.0;

/// Measures a surface on a projector `output` pixels in size. `None` when it has no shape: a
/// side with no length, or a mesh that cannot be drawn.
#[must_use]
pub fn shown(warp: &WarpKind, masks: &[Mask], output: (u32, u32)) -> Option<Shown> {
    let (w, h) = (f64::from(output.0.max(1)), f64::from(output.1.max(1)));
    let (corners, bend) = match warp {
        WarpKind::Quad(q) => (q.corners, 1.0),
        WarpKind::Bezier(mesh) => {
            mesh.validate().ok()?;
            (mesh.outer_quad().corners, bend_of(mesh, w, h))
        }
    };
    let away = THROW * w;
    let seen = corners.map(|c| Vec2::new((c.x - 0.5) * w / away, (c.y - 0.5) * h / away));
    // Corners run top left, top right, bottom right, bottom left.
    let wide = 0.5 * (seen[0].distance(seen[1]) + seen[3].distance(seen[2]));
    let tall = 0.5 * (seen[0].distance(seen[3]) + seen[1].distance(seen[2]));
    if !(wide.is_finite() && tall.is_finite() && wide > 1e-9 && tall > 1e-9) {
        return None;
    }
    let flat = wide / tall;
    let lean = Homography::unit_square_to(seen).ok().map_or(1.0, |plane| {
        // The first two columns are the panel's own sides, in space, up to one scale.
        let m = plane.matrix().0;
        let side = |i: usize| (m[i] * m[i] + m[3 + i] * m[3 + i] + m[6 + i] * m[6 + i]).sqrt();
        let lean = side(0) / side(1) / flat;
        if lean.is_finite() {
            lean.clamp(1.0 / MOST_LEAN, MOST_LEAN)
        } else {
            1.0
        }
    });
    let area = seen_area(masks);
    let aspect = flat * lean * bend * (area[2] - area[0]) / (area[3] - area[1]);
    (aspect.is_finite() && aspect > 0.0).then_some(Shown {
        aspect,
        area,
        pixels: [(wide * away).max(1.0), (tall * away).max(1.0)],
    })
}

/// How much curving lengthens a surface's top and bottom, over how much it lengthens its sides.
fn bend_of(mesh: &BezierMesh, w: f64, h: f64) -> f64 {
    const STEPS: u32 = 32;
    let longer = |edges: [[(f64, f64); 2]; 2]| {
        let (mut along, mut straight) = (0.0, 0.0);
        for [from, to] in edges {
            let at = |i: u32| {
                let t = f64::from(i) / f64::from(STEPS);
                let p = mesh.evaluate(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                Vec2::new(p.x * w, p.y * h)
            };
            along += (0..STEPS).map(|i| at(i).distance(at(i + 1))).sum::<f64>();
            straight += at(0).distance(at(STEPS));
        }
        along / straight
    };
    let bend = longer([[(0.0, 0.0), (1.0, 0.0)], [(0.0, 1.0), (1.0, 1.0)]])
        / longer([[(0.0, 0.0), (0.0, 1.0)], [(1.0, 0.0), (1.0, 1.0)]]);
    if bend.is_finite() && bend > 0.0 {
        bend.clamp(1.0 / MOST_LEAN, MOST_LEAN)
    } else {
        1.0
    }
}

/// The box around what window masks leave to be seen, soft edges included. Holes are left out:
/// a pillar cut out of the middle does not change where the picture belongs. All of the surface
/// when the windows leave next to nothing.
fn seen_area(masks: &[Mask]) -> [f64; 4] {
    const WHOLE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
    let mut area = WHOLE;
    for mask in masks.iter().filter(|m| !m.subtract && m.is_valid()) {
        let soft = 0.5 * mask.feather.max(0.0);
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in &mask.points {
            b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
        }
        area = [
            area[0].max(b[0] - soft),
            area[1].max(b[1] - soft),
            area[2].min(b[2] + soft),
            area[3].min(b[3] + soft),
        ];
    }
    if area[2] - area[0] > 0.01 && area[3] - area[1] > 0.01 {
        area
    } else {
        WHOLE
    }
}

impl Surface {
    /// Where a picture of `picture` pixels falls on this surface, on a projector of `output`
    /// pixels. A surface that shares one picture with others (`source_quad`) has its place in
    /// it already, and is left as it is.
    #[must_use]
    pub fn placed(&self, output: (u32, u32), picture: (u32, u32)) -> Placed {
        let stretched = Placed {
            crop: self.crop,
            edge: None,
        };
        if self.fit.is_stretch() || self.source_quad.is_some() {
            return stretched;
        }
        shown(&self.warp, &self.masks, output)
            .map_or(stretched, |s| self.fit.place(self.crop, picture, &s))
    }
}

impl Project {
    /// [`Surface::placed`] for what `surface` shows in this show: content drawn for its place
    /// ([`Fit::is_not_for`]) keeps to the crop.
    #[must_use]
    pub fn placed(&self, surface: &Surface, output: (u32, u32), picture: (u32, u32)) -> Placed {
        let kind = self.source(&surface.source).map(|s| &s.kind);
        if kind.is_some_and(Fit::is_not_for) {
            return Placed {
                crop: surface.crop,
                edge: None,
            };
        }
        surface.placed(output, picture)
    }

    /// Puts `source` on `surface` with the fit that suits it. A fit that was picked by hand
    /// ([`Fit::chosen`]), or that is not the one its content came with, stays for the next photo,
    /// film or live picture, with the focus back where it starts: it was a place in the old
    /// picture. Content lumap draws is stretched, and ends the choice. False when there is no
    /// such surface.
    pub fn put_on(&mut self, surface: &str, source: &str) -> bool {
        let new = self.source(source).map(|s| Fit::for_content(&s.kind));
        let Some(s) = self.surface(surface) else {
            return false;
        };
        let old = self.source(&s.source).map(|s| Fit::for_content(&s.kind));
        let Some(s) = self.surface_mut(surface) else {
            return false;
        };
        if s.source == source {
            return true;
        }
        let chosen =
            s.fit.chosen || (!s.fit.is_stretch() && old.is_some_and(|o| o.mode != s.fit.mode));
        if let Some(new) = new {
            s.fit = if chosen && !new.is_stretch() {
                Fit {
                    chosen: s.fit.chosen,
                    ..Fit::of(s.fit.mode)
                }
            } else {
                new
            };
        }
        s.source = source.to_string();
        true
    }
}

#[cfg(test)]
#[path = "fit_tests.rs"]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
