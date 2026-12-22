//! How the camera's picture is set upright.
//!
//! A phone mounted on its side sends the room on its side, and often between black bars. A
//! [`CameraView`] says which part of the camera's own picture to keep (the bars cut off) and how
//! to turn and flip it; everything that uses the camera sees the result. The maths is here,
//! pixel exact both ways, so the live picture, a scan and a suggestion all agree.
//!
//! The order is always: keep the crop of the camera's own ("raw") picture, turn it clockwise,
//! then flip it left to right.

use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

/// How the camera's picture is cropped, turned and flipped to show the room upright.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraView {
    /// Degrees the picture is turned clockwise: 0, 90, 180 or 270 (anything else is taken to
    /// the nearest of those).
    pub turn: u16,
    /// Flipped left to right after turning: a camera that mirrors its picture.
    pub mirror: bool,
    /// The part of the camera's own picture kept, in its pixels: left, top, right, bottom
    /// (right and bottom not included). `None` keeps all of it, as does a crop that does not
    /// fit the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<[u32; 4]>,
}

/// How far from straight, in degrees, a direction may be and still count as clearly along an
/// axis.
const CLEARLY: f64 = 25.0;

impl CameraView {
    /// The turn as 0, 90, 180 or 270.
    #[must_use]
    pub fn quarter_turns(&self) -> u16 {
        ((u32::from(self.turn) + 45) / 90 % 4) as u16
    }

    /// The turn in degrees, as 0, 90, 180 or 270.
    #[must_use]
    pub fn degrees(&self) -> u16 {
        self.quarter_turns() * 90
    }

    /// Nothing changed: the camera's picture as it comes.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.quarter_turns() == 0 && !self.mirror && self.crop.is_none()
    }

    /// This view turned `degrees` further clockwise (negative turns it anticlockwise), kept as
    /// a quarter turn.
    #[must_use]
    pub fn turned(self, degrees: i32) -> Self {
        let quarters = (f64::from(degrees) / 90.0).round() as i32;
        let turn = (i32::from(self.quarter_turns()) + quarters).rem_euclid(4) * 90;
        Self {
            turn: turn as u16,
            ..self
        }
    }

    /// The part of a `raw`-sized picture kept: the crop when it fits, else all of it.
    #[must_use]
    pub fn kept(&self, raw: (u32, u32)) -> [u32; 4] {
        let (w, h) = raw;
        match self.crop {
            Some([l, t, r, b]) if l < r && t < b && r <= w && b <= h => [l, t, r, b],
            _ => [0, 0, w, h],
        }
    }

    /// The size of the picture this view makes from a `raw`-sized one.
    #[must_use]
    pub fn size(&self, raw: (u32, u32)) -> (u32, u32) {
        let [l, t, r, b] = self.kept(raw);
        let (w, h) = (r - l, b - t);
        if self.quarter_turns() % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// The camera's own pixel shown at `(x, y)` of the upright picture made from a `raw`-sized
    /// one. `(x, y)` must be inside [`CameraView::size`].
    #[must_use]
    pub fn to_raw(&self, raw: (u32, u32), x: u32, y: u32) -> (u32, u32) {
        let [l, t, r, b] = self.kept(raw);
        let (cw, ch) = (r - l, b - t);
        let (vw, _) = self.size(raw);
        let x = if self.mirror { vw - 1 - x } else { x };
        let (sx, sy) = match self.quarter_turns() {
            1 => (y, ch - 1 - x),
            2 => (cw - 1 - x, ch - 1 - y),
            3 => (cw - 1 - y, x),
            _ => (x, y),
        };
        (sx + l, sy + t)
    }

    /// Where the camera's own pixel `(x, y)` lands in the upright picture made from a
    /// `raw`-sized one: `None` when it was cropped off.
    #[must_use]
    pub fn from_raw(&self, raw: (u32, u32), x: u32, y: u32) -> Option<(u32, u32)> {
        let [l, t, r, b] = self.kept(raw);
        if x < l || y < t || x >= r || y >= b {
            return None;
        }
        let (cw, ch) = (r - l, b - t);
        let (sx, sy) = (x - l, y - t);
        let (vx, vy) = match self.quarter_turns() {
            1 => (ch - 1 - sy, sx),
            2 => (cw - 1 - sx, ch - 1 - sy),
            3 => (sy, cw - 1 - sx),
            _ => (sx, sy),
        };
        let (vw, _) = self.size(raw);
        Some((if self.mirror { vw - 1 - vx } else { vx }, vy))
    }

    /// The point of the camera's own picture shown at point `p` of the upright picture made from
    /// a `raw`-sized one. Points count from the pictures' corners, so a pixel's middle is at its
    /// number and a half, and the middle of pixel [`CameraView::to_raw`] is where the middle of
    /// `(x, y)` goes. A point outside the pictures is carried along the same way.
    #[must_use]
    pub fn point_to_raw(&self, raw: (u32, u32), p: Vec2) -> Vec2 {
        let [l, t, r, b] = self.kept(raw).map(f64::from);
        let (cw, ch) = (r - l, b - t);
        let vw = f64::from(self.size(raw).0);
        let x = if self.mirror { vw - p.x } else { p.x };
        let (sx, sy) = match self.quarter_turns() {
            1 => (p.y, ch - x),
            2 => (cw - x, ch - p.y),
            3 => (cw - p.y, x),
            _ => (x, p.y),
        };
        Vec2::new(sx + l, sy + t)
    }

    /// Where the point `p` of the camera's own picture lands in the upright picture made from a
    /// `raw`-sized one: outside that picture when it was cropped off. The way back of
    /// [`CameraView::point_to_raw`].
    #[must_use]
    pub fn point_from_raw(&self, raw: (u32, u32), p: Vec2) -> Vec2 {
        let [l, t, r, b] = self.kept(raw).map(f64::from);
        let (cw, ch) = (r - l, b - t);
        let (sx, sy) = (p.x - l, p.y - t);
        let (vx, vy) = match self.quarter_turns() {
            1 => (ch - sy, sx),
            2 => (cw - sx, ch - sy),
            3 => (sy, cw - sx),
            _ => (sx, sy),
        };
        let vw = f64::from(self.size(raw).0);
        Vec2::new(if self.mirror { vw - vx } else { vx }, vy)
    }

    /// The view that sets the room upright, from which way the room's "down" points in the
    /// picture this view makes now (a projector's downward direction, seen by the camera).
    /// `None` when it already is upright, or when `down` is not clearly along one of the
    /// picture's sides.
    #[must_use]
    pub fn upright(self, down: Vec2) -> Option<Self> {
        let turn = upright_turn(down)?;
        if turn == 0 {
            return None;
        }
        // Turning after a flip is the flip after the opposite turn.
        let by = if self.mirror {
            -i32::from(turn)
        } else {
            i32::from(turn)
        };
        Some(self.turned(by))
    }

    /// Maps a normalised coordinate `p` in `self`'s upright picture to its corresponding
    /// normalised coordinate in `to`'s upright picture, optionally using the raw camera frame
    /// size `raw` when either view crops black bars.
    #[must_use]
    pub fn remap_norm(&self, to: Self, p: Vec2, raw: Option<(u32, u32)>) -> Vec2 {
        if *self == to || !p.is_finite() {
            return p;
        }
        let raw_dim = raw.unwrap_or_else(|| {
            let max_edge = self
                .crop
                .into_iter()
                .chain(to.crop)
                .fold((1000u32, 1000u32), |(mw, mh), [_, _, r, b]| {
                    (mw.max(r), mh.max(b))
                });
            (max_edge.0.max(1), max_edge.1.max(1))
        });
        let [l, t, r, b] = self.kept(raw_dim);
        let (cw, ch) = (
            f64::from(r.saturating_sub(l).max(1)),
            f64::from(b.saturating_sub(t).max(1)),
        );
        let ux = if self.mirror { 1.0 - p.x } else { p.x };
        let uy = p.y;
        let (sx, sy) = match self.quarter_turns() {
            1 => (uy, 1.0 - ux),
            2 => (1.0 - ux, 1.0 - uy),
            3 => (1.0 - uy, ux),
            _ => (ux, uy),
        };
        let rx = f64::from(l) + sx * cw;
        let ry = f64::from(t) + sy * ch;

        let [tl, tt, tr, tb] = to.kept(raw_dim);
        let (tcw, tch) = (
            f64::from(tr.saturating_sub(tl).max(1)),
            f64::from(tb.saturating_sub(tt).max(1)),
        );
        let (tsx, tsy) = ((rx - f64::from(tl)) / tcw, (ry - f64::from(tt)) / tch);
        let (vx, vy) = match to.quarter_turns() {
            1 => (1.0 - tsy, tsx),
            2 => (1.0 - tsx, 1.0 - tsy),
            3 => (tsy, 1.0 - tsx),
            _ => (tsx, tsy),
        };
        let vx = if to.mirror { 1.0 - vx } else { vx };
        Vec2::new(vx.clamp(0.0, 1.0), vy.clamp(0.0, 1.0))
    }
}

/// The clockwise turn (0, 90, 180 or 270) that makes `down`, a direction in a picture (y
/// growing downwards), point down; `None` when it is not clearly along one side.
#[must_use]
pub fn upright_turn(down: Vec2) -> Option<u16> {
    let length = down.x.hypot(down.y);
    if !length.is_finite() || length <= f64::EPSILON {
        return None;
    }
    // Turning clockwise by a quarter takes the direction (x, y) to (-y, x).
    let turns: [(u16, f64); 4] = [(0, down.y), (90, down.x), (180, -down.y), (270, -down.x)];
    let (turn, along) = turns
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0));
    (along >= length * CLEARLY.to_radians().cos()).then_some(turn)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn every_view() -> Vec<CameraView> {
        let mut all = Vec::new();
        for turn in [0, 90, 180, 270] {
            for mirror in [false, true] {
                for crop in [None, Some([2, 1, 6, 4])] {
                    all.push(CameraView { turn, mirror, crop });
                }
            }
        }
        all
    }

    #[test]
    fn every_view_maps_each_kept_pixel_once_and_back() {
        let raw = (7, 5);
        for view in every_view() {
            let (w, h) = view.size(raw);
            let mut seen = std::collections::HashSet::new();
            for y in 0..h {
                for x in 0..w {
                    let (rx, ry) = view.to_raw(raw, x, y);
                    assert!(rx < raw.0 && ry < raw.1, "{view:?}");
                    assert_eq!(view.from_raw(raw, rx, ry), Some((x, y)), "{view:?}");
                    assert!(seen.insert((rx, ry)), "{view:?} shows a pixel twice");
                }
            }
            let [l, t, r, b] = view.kept(raw);
            assert_eq!(seen.len() as u32, (r - l) * (b - t));
        }
    }

    #[test]
    fn a_pixels_middle_goes_where_its_pixel_goes() {
        let raw = (7, 5);
        let middle = |(x, y): (u32, u32)| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        for view in every_view() {
            let (w, h) = view.size(raw);
            for y in 0..h {
                for x in 0..w {
                    let there = view.point_to_raw(raw, middle((x, y)));
                    let pixel = middle(view.to_raw(raw, x, y));
                    assert!(there.distance(pixel) < 1e-12, "{view:?} {x},{y}: {there:?}");
                    let back = view.point_from_raw(raw, there);
                    assert!(back.distance(middle((x, y))) < 1e-12, "{view:?}: {back:?}");
                }
            }
        }
    }

    #[test]
    fn a_quarter_turn_clockwise_puts_the_left_edge_on_top() {
        // A phone on its side: the room's top is the picture's left edge.
        let view = CameraView {
            turn: 90,
            ..CameraView::default()
        };
        let raw = (4, 2);
        assert_eq!(view.size(raw), (2, 4));
        // The raw top-left corner ends up top right; the bottom-left ends up top left.
        assert_eq!(view.from_raw(raw, 0, 0), Some((1, 0)));
        assert_eq!(view.from_raw(raw, 0, 1), Some((0, 0)));
        assert_eq!(view.from_raw(raw, 3, 1), Some((0, 3)));
        let half = CameraView { turn: 180, ..view };
        assert_eq!(half.from_raw(raw, 0, 0), Some((3, 1)));
        let back = CameraView { turn: 270, ..view };
        assert_eq!(back.from_raw(raw, 0, 0), Some((0, 3)));
        let flipped = CameraView {
            mirror: true,
            turn: 0,
            crop: None,
        };
        assert_eq!(flipped.from_raw(raw, 0, 0), Some((3, 0)));
    }

    #[test]
    fn a_crop_cuts_the_bars_and_one_that_does_not_fit_keeps_everything() {
        // The rig's phone: the room between x 388 and 893 of a 1280 by 720 picture.
        let view = CameraView {
            turn: 90,
            mirror: false,
            crop: Some([388, 0, 893, 720]),
        };
        assert_eq!(view.size((1280, 720)), (720, 505));
        assert_eq!(view.from_raw((1280, 720), 10, 10), None, "in a bar");
        assert_eq!(view.size((640, 360)), (360, 640), "another camera size");
        let bad = CameraView {
            crop: Some([5, 5, 5, 9]),
            ..CameraView::default()
        };
        assert_eq!(bad.kept((10, 10)), [0, 0, 10, 10]);
        assert!(!bad.is_plain());
        assert!(CameraView::default().is_plain());
    }

    #[test]
    fn turns_are_kept_to_quarters() {
        let v = CameraView::default();
        assert_eq!(v.turned(90).degrees(), 90);
        assert_eq!(v.turned(-90).degrees(), 270);
        assert_eq!(v.turned(450).degrees(), 90);
        assert_eq!(v.turned(90).turned(-180).degrees(), 270);
        let odd = CameraView { turn: 100, ..v };
        assert_eq!(odd.degrees(), 90);
        assert_eq!(CameraView { turn: 359, ..v }.degrees(), 0);
    }

    #[test]
    fn the_projectors_down_tells_the_turn() {
        assert_eq!(upright_turn(Vec2::new(0.0, 1.0)), Some(0));
        assert_eq!(upright_turn(Vec2::new(1.0, 0.1)), Some(90));
        assert_eq!(upright_turn(Vec2::new(0.1, -1.0)), Some(180));
        assert_eq!(upright_turn(Vec2::new(-1.0, 0.0)), Some(270));
        assert_eq!(upright_turn(Vec2::new(1.0, 1.0)), None, "diagonal");
        assert_eq!(upright_turn(Vec2::new(0.0, 0.0)), None);
        assert_eq!(upright_turn(Vec2::new(f64::NAN, 1.0)), None);
        let plain = CameraView::default();
        assert_eq!(plain.upright(Vec2::new(0.0, 1.0)), None, "already upright");
        assert_eq!(plain.upright(Vec2::new(1.0, 0.0)).unwrap().degrees(), 90);
        // Whatever the view, the one suggested really does put down at the bottom.
        let raw = (8, 6);
        for view in every_view() {
            for down in [(1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)] {
                let next = view.upright(Vec2::new(down.0, down.1)).unwrap();
                assert_eq!(next.mirror, view.mirror);
                // A step "down" in the old picture, from the middle, taken through the raw
                // picture into the new one.
                let (w, h) = view.size(raw);
                let (cx, cy) = (w / 2, h / 2);
                let step = (
                    (i64::from(cx) + down.0 as i64) as u32,
                    (i64::from(cy) + down.1 as i64) as u32,
                );
                let a = view.to_raw(raw, cx, cy);
                let b = view.to_raw(raw, step.0, step.1);
                let a = next.from_raw(raw, a.0, a.1).unwrap();
                let b = next.from_raw(raw, b.0, b.1).unwrap();
                assert_eq!(
                    (
                        i64::from(b.0) - i64::from(a.0),
                        i64::from(b.1) - i64::from(a.1)
                    ),
                    (0, 1),
                    "{view:?} {down:?}"
                );
            }
        }
    }

    #[test]
    fn a_view_round_trips_through_toml() {
        let view = CameraView {
            turn: 270,
            mirror: true,
            crop: Some([388, 0, 893, 720]),
        };
        let text = toml::to_string(&view).unwrap();
        assert_eq!(toml::from_str::<CameraView>(&text).unwrap(), view);
        let plain: CameraView = toml::from_str("").unwrap();
        assert!(plain.is_plain());
    }

    #[test]
    fn remap_norm_round_trips_across_all_views() {
        let raw = (64, 36);
        let pt = Vec2::new(0.25, 0.75);
        for from in every_view() {
            for to in every_view() {
                if from.crop != to.crop {
                    continue;
                }
                let moved = from.remap_norm(to, pt, Some(raw));
                let back = to.remap_norm(from, moved, Some(raw));
                assert!(back.distance(pt) < 1e-9, "{from:?} -> {to:?}: {back:?}");
            }
        }
        let plain = CameraView::default();
        let cw90 = CameraView { turn: 90, ..plain };
        // Normalized top-left `(0.1, 0.2)` rotates 90 deg clockwise to `(0.8, 0.1)`.
        let rot = plain.remap_norm(cw90, Vec2::new(0.1, 0.2), None);
        assert!(
            (rot.x - 0.8).abs() < 1e-9 && (rot.y - 0.1).abs() < 1e-9,
            "{rot:?}"
        );
    }
}
