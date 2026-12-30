//! The room as a space, whatever stands in it: for every pixel a net that bends over what stands
//! off the wall, where a plane of light passing through the room meets it, how near a lamp it
//! is, and how deep inside a thing it lies. Worked out once; a frame only reads it.

use super::View;
use crate::image::Gray;
use crate::room_fields::{distance, Field, RoomFields};
use lumap_core::geom::Vec2;

/// The steps a place in the room is kept in: across, down and away from the lamps.
pub(super) const STEPS: usize = 1024;
/// How far past the picture a plane of light starts and ends, as a share of it.
const PAST: f32 = 0.12;
/// The side of the net's squares, in pixels of a picture 540 high.
const NET: f32 = 36.0;
/// How far the net and a plane of light move over what stands fully off the wall, in the same
/// pixels.
const LIFT: [f32; 2] = [30.0, -40.0];
const BEND: f32 = 90.0;
/// How much sooner the finish reaches what stands fully off the wall, as a share of its way.
const NEAR_FIRST: f32 = 0.14;
/// The least relief that is a thing with a depth of its own.
const BODY: f32 = 0.10;
/// The steps to a pixel of the depth inside a thing, and the deepest kept.
pub(super) const DEEP: f32 = 4.0;

/// The room of one picture.
#[derive(Debug, Clone, Default)]
pub(super) struct Space {
    /// How much of each pixel is net, 0 to 255; its knots are the brightest.
    pub net: Vec<u8>,
    /// Where an upright plane of light that crosses the room meets each pixel, in [`STEPS`].
    pub across: Vec<u16>,
    /// Where a level one that comes down does.
    pub down: Vec<u16>,
    /// How far from the nearest lamp each pixel is, in [`STEPS`]; near things first.
    pub away: Vec<u16>,
}

fn step(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * (STEPS - 1) as f32) as u16
}

/// Where a plane that is the share `k` of its way through the room is, as a step.
pub(super) fn plane_at(k: f32) -> f32 {
    k * (STEPS - 1) as f32
}

/// How much of a net line covers a place at `g` squares when one pixel is `step` squares.
fn on_line(g: f32, step: f32) -> f32 {
    let off = (g - g.round()).abs() / step.max(1e-6);
    (1.2 - off).clamp(0.0, 1.0)
}

impl Space {
    /// The room of `view`, lit at the finish from `sources` (room units); `furthest` is the
    /// furthest any pixel of any view is from the nearest of them.
    pub(super) fn of(view: &View, relief: &Field, sources: &[Vec2], furthest: f32) -> Self {
        let (w, h) = (view.fields.width, view.fields.height);
        let scale = h as f32 / 540.0;
        let cell = NET * scale;
        let place = |x: i64, y: i64| {
            let off = relief.at(x, y).clamp(0.0, 1.0) * scale;
            [
                (x as f32 + 0.5 - w as f32 / 2.0 + LIFT[0] * off) / cell,
                (y as f32 + 0.5 - h as f32 / 2.0 + LIFT[1] * off) / cell,
            ]
        };
        let n = w as usize * h as usize;
        let mut out = Self {
            net: Vec::with_capacity(n),
            across: Vec::with_capacity(n),
            down: Vec::with_capacity(n),
            away: Vec::with_capacity(n),
        };
        for y in 0..i64::from(h) {
            for x in 0..i64::from(w) {
                let (p, q, r) = (place(x, y), place(x + 1, y), place(x, y + 1));
                let line = |a: usize| on_line(p[a], (q[a] - p[a]).hypot(r[a] - p[a]));
                let (u, v) = (line(0), line(1));
                // Its lines are dim, and its knots burn.
                let net = (0.55 * u.max(v) + 0.9 * u * v).min(1.0);
                out.net.push((net * 255.0) as u8);
                let off = relief.at(x, y).clamp(0.0, 1.0);
                let through = |at: i64, size: u32| {
                    let k = (at as f32 + 0.5 + BEND * scale * off) / size.max(1) as f32;
                    step((k + PAST) / (1.0 + 2.0 * PAST))
                };
                out.across.push(through(x, w));
                out.down.push(through(y, h));
                let far = nearest(view, sources, x, y) / furthest.max(1e-3);
                out.away.push(step(far - NEAR_FIRST * off));
            }
        }
        out
    }
}

/// How far the nearest of `sources` is from the pixel at `(x, y)`, in room units.
fn nearest(view: &View, sources: &[Vec2], x: i64, y: i64) -> f32 {
    let p = Vec2::new(x as f64 + 0.5, y as f64 + 0.5);
    let Some(p) = view.to_room.map(p).filter(|p| p.is_finite()) else {
        return 1e6;
    };
    let far = sources.iter().map(|s| s.distance(p)).fold(1e6, f64::min);
    far as f32
}

/// The furthest a lit pixel of `view` is from the nearest of `sources`, looked at every few
/// pixels.
pub(super) fn reach_of(view: &View, sources: &[Vec2]) -> f32 {
    let fade = &view.fields.reach.fade;
    let mut most = 0.0f32;
    for y in (0..view.fields.height).step_by(12) {
        for x in (0..view.fields.width).step_by(12) {
            if fade.get(x, y) > 0.1 {
                let far = nearest(view, sources, i64::from(x), i64::from(y));
                most = if far < 1e5 { most.max(far) } else { most };
            }
        }
    }
    most
}

/// The relief the net hangs on: without the scan's own steps in it.
pub(super) fn smooth(fields: &RoomFields) -> Field {
    let radius = (fields.height / 270).max(1);
    fields.relief.blurred(radius).blurred(radius)
}

/// How deep inside a thing that stands off the wall each pixel lies, in [`DEEP`] steps a pixel;
/// 0 on the wall and on clutter.
pub(super) fn bodies(fields: &RoomFields, relief: &Field) -> Vec<u16> {
    let (w, h) = (fields.width, fields.height);
    let on = |i: usize| {
        relief.data.get(i).is_some_and(|r| *r > BODY)
            && fields.clutter_keep.data.get(i).is_none_or(|k| *k > 0.98)
    };
    let outside = Gray::from_fn(w, h, |x, y| if on((y * w + x) as usize) { 0 } else { 255 });
    let deep = distance(&outside);
    deep.dt
        .data
        .iter()
        .map(|d| (d * DEEP).min((STEPS - 1) as f32) as u16)
        .collect()
}
