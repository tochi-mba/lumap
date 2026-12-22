//! The reveal: what plays on the wall the moment a room has been scanned, as pure numbers and
//! frames. No window, clock, thread or file: the scan, the time and the lamps go in, a frame
//! comes out, the same one every time.
//!
//! [`Score::new`] works out once what happens when: a pulse starts at a point (a controller
//! that was located, else the middle of the light) and spreads through the room ([`wave`]), and
//! everything it meets has the time it meets it. The found surfaces then lock on one after
//! another, nearest first, the whole room breathes in, flashes once and hands over to the show.
//! [`Brush::paint`] draws any moment of it for one projector, and [`Score::lamp`] says what a
//! controller's light bar shows then. Several projectors are several [`View`]s of one score:
//! one pulse and one clock.
//!
//! Every position is in the pixels of a view's fields. The room's flat map, where the pulse's
//! distances are measured, is in heights of the first projector's picture.
//!
//! Another reveal is another [`Kind`]: what a score is asked for stays the same.

mod lock;
mod paint;
mod wave;

#[cfg(test)]
mod tests;

pub use paint::Brush;

use crate::image::Gray;
use crate::paint::light::{self, smoothstep};
use crate::room_fields::{Field, RoomFields};
use lock::Lock;
use lumap_core::geom::{Homography, Vec2};
use std::sync::Arc;

/// How long the reveal takes, in seconds.
pub const LENGTH: f32 = 9.0;
/// The point of light wakes from here on, in the dark.
pub const WAKE: f32 = 0.12;
/// The pulse leaves it.
pub const PULSE: f32 = 0.6;
/// The pulse has met the furthest thing in the light.
pub const SPREAD: f32 = 3.6;
/// The first surface locks on; the last one has locked by [`BREATH`].
pub const LOCK: f32 = 3.6;
/// The room breathes in.
pub const BREATH: f32 = 6.0;
/// The one flash, through every edge and every lamp at the same instant.
pub const FLASH: f32 = 6.7;
/// The show starts coming through.
pub const MELT: f32 = 8.0;

/// The time between two surfaces locking on, at most and all together.
const LOCK_APART: f32 = 0.36;
const LOCKS_WITHIN: f32 = 1.55;
/// The pulse sets off fast and settles: a share `d` of the way takes `d` to this power.
const SLOWING: f32 = 0.88;
/// The furthest past the picture a lamp's place still counts, as a share of the pulse's way.
const BEYOND: f32 = 1.2;
/// The least time between two flickers of one lamp: a lamp never flashes three times a second.
const FLICKER_APART: f32 = 0.5;
/// How near something must lock for a lamp to flicker with it, in room units.
const FLICKER_REACH: f32 = 0.9;

/// Which reveal plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// A pulse of light finds the room.
    #[default]
    Pulse,
}

/// A surface the scan found.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// Its outline.
    pub outline: Vec<Vec2>,
    /// Its name, drawn: how much of each pixel the letters cover.
    pub label: Option<Gray>,
}

/// One projector's picture of the room.
#[derive(Debug, Clone)]
pub struct View {
    /// What its scan says about every pixel.
    pub fields: Arc<RoomFields>,
    /// From its pixels to the room's flat map.
    pub to_room: Homography,
    /// The surfaces its scan found, best first.
    pub found: Vec<Found>,
}

/// Where a lamp stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stand {
    /// Nobody has located it: it joins the finish.
    Unknown,
    /// In the picture of a view, at a pixel.
    In(usize, Vec2),
    /// Outside every picture, at a place of the room's flat map.
    Beyond(Vec2),
}

/// What a reveal is made from.
#[derive(Debug, Clone, Default)]
pub struct Cast {
    /// Which reveal.
    pub kind: Kind,
    /// The projectors it plays on.
    pub views: Vec<View>,
    /// The lamps in the room.
    pub lamps: Vec<Stand>,
    /// Which of the lamps the pulse starts from; the middle of the light when `None`.
    pub from: Option<usize>,
    /// Without flashes and without anything flying about, for people who asked for less motion.
    pub calm: bool,
}

/// A pixel of an edge the scan found.
#[derive(Debug, Clone, Copy)]
struct EdgePx {
    x: u16,
    y: u16,
    /// When the pulse meets it, see [`tick_of`].
    met: u16,
    /// How much of it is edge, 0 to 1.
    level: f32,
}

/// A point of the cloud that lies on the room.
#[derive(Debug, Clone, Copy)]
struct Dot {
    x: u16,
    y: u16,
    met: u16,
    /// How far off the wall what it lies on is, 0 to 1.
    relief: f32,
    /// Its own place in its twinkle, 0 to 1.
    phase: f32,
}

/// A lamp of a score.
#[derive(Debug, Clone)]
struct Lamp {
    stand: Stand,
    /// When the pulse meets it; `None` for one nobody has located.
    met: Option<f32>,
    /// When it flickers with something locking near it, and how strongly.
    flickers: Vec<(f32, f32)>,
}

/// One view of a score, ready to draw.
#[derive(Debug, Clone)]
struct Part {
    size: (u32, u32),
    /// When the pulse meets each pixel.
    met: Vec<u16>,
    /// How much light each pixel may take, 0 to 255: none near the border of the light.
    keep: Vec<u8>,
    edges: Vec<EdgePx>,
    dots: Vec<Dot>,
    locks: Vec<Lock>,
    /// Where the pulse starts, when that is in or near this picture.
    from: Option<Vec2>,
    /// The lamps in this picture: which, where and when the pulse meets them.
    lamps: Vec<(Vec2, f32)>,
}

/// A whole reveal, worked out: what happens when, on every projector and every lamp.
#[derive(Debug, Clone)]
pub struct Score {
    calm: bool,
    parts: Vec<Part>,
    lamps: Vec<Lamp>,
}

/// The steps the time a pixel is met at is kept in.
const TICKS: usize = 4096;
/// The latest time kept, in seconds.
const LATEST: f32 = PULSE + (SPREAD - PULSE) * BEYOND;

fn tick_of(met: f32) -> u16 {
    ((met / LATEST).clamp(0.0, 1.0) * (TICKS - 1) as f32) as u16
}

fn time_of(tick: usize) -> f32 {
    tick as f32 / (TICKS - 1) as f32 * LATEST
}

/// When the pulse has come the share `d` of its way.
fn met_at(d: f32) -> f32 {
    PULSE + (SPREAD - PULSE) * d.clamp(0.0, BEYOND).powf(SLOWING)
}

/// The colour of the pulse where it is met at `met`: cyan where it starts, through blue and
/// violet to magenta at the far end of the room.
fn hue_at(met: f32) -> [f32; 3] {
    let f = ((met - PULSE) / (SPREAD - PULSE)).clamp(0.0, 1.0);
    hue(f)
}

fn hue(f: f32) -> [f32; 3] {
    const STOPS: [[f32; 3]; 4] = [
        [0.10, 0.95, 1.00],
        [0.16, 0.52, 1.00],
        [0.56, 0.26, 1.00],
        [1.00, 0.20, 0.72],
    ];
    let along = f.clamp(0.0, 1.0) * 3.0;
    let i = (along as usize).min(2);
    let k = along - i as f32;
    std::array::from_fn(|c| STOPS[i][c] + (STOPS[i + 1][c] - STOPS[i][c]) * k)
}

/// [`hue`] there and back again, for a colour that travels without a jump.
fn hue_round(f: f32) -> [f32; 3] {
    hue(1.0 - (f.rem_euclid(1.0) * 2.0 - 1.0).abs())
}

fn ramp(from: f32, to: f32, t: f32) -> f32 {
    smoothstep(f64::from(from), f64::from(to), f64::from(t)) as f32
}

/// How much light is left at `t` where the pulse was met at `met`: all of it until the room
/// breathes in, which takes it from the far end back to where the pulse began.
fn breath(met: f32, t: f32) -> f32 {
    if !(BREATH..FLASH).contains(&t) {
        return 1.0;
    }
    let f = ((met - PULSE) / (SPREAD - PULSE)).clamp(0.0, 1.0);
    let front = 1.25 * (1.0 - (t - BREATH) / (FLASH - BREATH - 0.06));
    1.0 - 0.86 * ramp(front - 0.1, front + 0.12, f)
}

/// How much of the show is covered at `t` where the pulse was met at `met`: the show comes
/// through where the pulse began first, and spreads.
fn cover(met: f32, t: f32) -> f32 {
    let f = ((met - PULSE) / (SPREAD - PULSE)).clamp(0.0, BEYOND);
    let opens = MELT + 0.42 * f;
    ramp(0.0, 0.35, t) * (1.0 - ramp(opens, opens + 0.45, t))
}

/// How bright a flash that began `since` seconds ago is.
fn flash(since: f32, rise: f32, fall: f32) -> f32 {
    if since < 0.0 {
        0.0
    } else if since < rise {
        ramp(0.0, rise, since)
    } else {
        (-(since - rise) / fall).exp()
    }
}

/// The middle of what a view lights: the pixel nearest the middle of its light that has light.
fn middle_of(view: &View) -> Vec2 {
    let fade = &view.fields.reach.fade;
    let (mut sum, mut n) = (Vec2::ZERO, 0.0);
    for (i, _) in fade.data.iter().enumerate().filter(|(_, v)| **v > 0.5) {
        let (x, y) = (i as u32 % fade.width, i as u32 / fade.width);
        sum = sum + Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        n += 1.0;
    }
    if n > 0.0 {
        sum * (1.0 / n)
    } else {
        Vec2::new(
            f64::from(view.fields.width) / 2.0,
            f64::from(view.fields.height) / 2.0,
        )
    }
}

/// How much light each pixel may take.
fn keep_of(fields: &RoomFields) -> Vec<u8> {
    let n = fields.width as usize * fields.height as usize;
    let or_one = |f: &Field, i: usize| f.data.get(i).copied().unwrap_or(1.0);
    (0..n)
        .map(|i| {
            let k = or_one(&fields.reach.fade, i) * or_one(&fields.clutter_keep, i);
            (k.clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect()
}

fn edges_of(fields: &RoomFields, met: &[u16], keep: &[u8]) -> Vec<EdgePx> {
    let w = fields.width.max(1);
    met.iter()
        .zip(keep)
        .enumerate()
        .filter(|(_, (_, keep))| **keep > 0)
        .filter_map(|(i, (met, _))| {
            let near = fields.edge_dt.data.get(i).copied().unwrap_or(f32::MAX);
            let step = fields.steps_proj.data.get(i).copied().unwrap_or(0.0);
            let level = (1.5 - near).max(step * 0.7).clamp(0.0, 1.0);
            (level > 0.02).then_some(EdgePx {
                x: (i as u32 % w) as u16,
                y: (i as u32 / w) as u16,
                met: *met,
                level,
            })
        })
        .collect()
}

/// A number from 0 to 1 that is the same for the same cell every time.
fn grain(x: u32, y: u32, k: u32) -> f32 {
    let mut v =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    (v ^ (v >> 15)) as f32 / u32::MAX as f32
}

/// The point cloud: one point in every cell, more of them on what stands off the wall.
fn dots_of(fields: &RoomFields, met: &[u16], keep: &[u8]) -> Vec<Dot> {
    const APART: u32 = 7;
    let (w, h) = (fields.width, fields.height);
    let mut out = Vec::new();
    for cy in 0..h / APART {
        for cx in 0..w / APART {
            for k in 0..2 {
                let at = |c: u32, n: u32| {
                    (c * APART + (grain(cx, cy, n + k * 7) * APART as f32) as u32) as usize
                };
                let (x, y) = (at(cx, 1), at(cy, 2));
                let i = y * w as usize + x;
                let relief = fields.relief.data.get(i).copied().unwrap_or(0.0);
                if keep[i] == 0 || (k == 1 && relief < 0.12) {
                    continue;
                }
                out.push(Dot {
                    x: x as u16,
                    y: y as u16,
                    met: met[i],
                    relief,
                    phase: grain(cx, cy, 5 + k),
                });
            }
        }
    }
    out
}

impl Score {
    /// Works a reveal out. Takes a while (tens of milliseconds a projector): once, and not on
    /// a thread that draws.
    #[must_use]
    pub fn new(cast: &Cast) -> Self {
        match cast.kind {
            Kind::Pulse => Self::pulse(cast),
        }
    }

    fn pulse(cast: &Cast) -> Self {
        let place = |stand: &Stand| match stand {
            Stand::Unknown => None,
            Stand::In(view, at) => cast.views.get(*view)?.to_room.map(*at),
            Stand::Beyond(at) => Some(*at),
        };
        let hand = cast.from.and_then(|i| cast.lamps.get(i));
        let start = hand
            .and_then(place)
            .or_else(|| cast.views.first().and_then(|v| v.to_room.map(middle_of(v))))
            .filter(|p| p.is_finite())
            .unwrap_or(Vec2::ZERO);
        let ways: Vec<Field> = cast
            .views
            .iter()
            .map(|v| wave::spread(&v.fields, &v.to_room, start))
            .collect();
        let furthest = cast
            .views
            .iter()
            .zip(&ways)
            .flat_map(|(v, way)| way.data.iter().zip(&v.fields.reach.fade.data))
            .filter(|(d, fade)| **fade > 0.1 && **d < 1e6)
            .map(|(d, _)| *d)
            .fold(0.0, f32::max);
        let furthest = if furthest > 0.05 { furthest } else { 1.0 };
        let mut parts: Vec<Part> = cast
            .views
            .iter()
            .zip(&ways)
            .map(|(view, way)| Part::of(view, way, furthest, start))
            .collect();
        lock_in_turn(&cast.views, &mut parts);
        let lamps = cast
            .lamps
            .iter()
            .map(|stand| {
                let way = match stand {
                    Stand::In(view, at) => ways
                        .get(*view)
                        .map(|way| way.sample(at.x as f32, at.y as f32)),
                    _ => place(stand).map(|p| p.distance(start) as f32),
                };
                let met = way.filter(|d| d.is_finite()).map(|d| met_at(d / furthest));
                Lamp {
                    stand: *stand,
                    met,
                    flickers: place(stand)
                        .map(|p| flickers(p, &cast.views, &parts))
                        .unwrap_or_default(),
                }
            })
            .collect::<Vec<_>>();
        for lamp in &lamps {
            if let (Stand::In(view, at), Some(met)) = (lamp.stand, lamp.met) {
                if let Some(part) = parts.get_mut(view) {
                    part.lamps.push((at, met));
                }
            }
        }
        Self {
            calm: cast.calm,
            parts,
            lamps,
        }
    }

    /// The size of a view's frames.
    #[must_use]
    pub fn size(&self, view: usize) -> (u32, u32) {
        self.parts.get(view).map_or((0, 0), |p| p.size)
    }

    /// When the pulse meets each lamp, in seconds; `None` for one nobody has located.
    #[must_use]
    pub fn lamps_met(&self) -> Vec<Option<f32>> {
        self.lamps.iter().map(|l| l.met).collect()
    }

    /// Everything that locks on: which view it is in, when, and its middle in that view's
    /// pixels. In the order they lock.
    #[must_use]
    pub fn locks(&self) -> Vec<(usize, f32, Vec2)> {
        let mut out: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .flat_map(|(v, p)| p.locks.iter().map(move |l| (v, l.at, l.middle)))
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }

    /// What lamp `lamp` shows `t` seconds in, straight RGB from 0 to 1. It is dark until the
    /// pulse meets it, burns white, settles in the colour the pulse has there, and goes off
    /// with the whole wall at [`FLASH`].
    #[must_use]
    pub fn lamp(&self, lamp: usize, t: f32) -> [f32; 3] {
        let Some(lamp) = self.lamps.get(lamp).filter(|_| (0.0..LENGTH).contains(&t)) else {
            return [0.0; 3];
        };
        let ends = 1.0 - ramp(MELT, LENGTH - 0.1, t);
        let own = lamp.met.map_or([0.35, 0.6, 1.0], hue_at);
        if t >= FLASH {
            let since = t - FLASH;
            let burst = self.burst(since);
            let travelling = hue_round(since * 0.35 + lamp.met.unwrap_or(2.0) * 0.12);
            let calm = light::tint(travelling, 0.62, 0.0);
            return std::array::from_fn(|c| (calm[c] + (1.0 - calm[c]) * burst) * ends);
        }
        let Some(met) = lamp.met else {
            return [0.0; 3];
        };
        let age = t - met;
        if age < 0.0 {
            // The point of light wakes at the one the pulse starts from.
            let wakes = if met < PULSE + 0.05 {
                0.55 * ramp(WAKE, PULSE, t).powi(2)
            } else {
                0.0
            };
            return hue(0.0).map(|c| c * wakes);
        }
        let burst = if self.calm { 0.0 } else { (-age / 0.2).exp() };
        let rise = if self.calm { ramp(0.0, 0.6, age) } else { 1.0 };
        let near: f32 = lamp
            .flickers
            .iter()
            .map(|(at, k)| k * flash(t - at, 0.03, 0.16))
            .sum();
        let level = (0.5 + 0.3 * near.min(1.0)) * rise * breath(met, t);
        std::array::from_fn(|c| {
            let settled = own[c] * level;
            settled + (1.0 - settled) * burst
        })
    }

    /// The one flash, `since` seconds after it began.
    fn burst(&self, since: f32) -> f32 {
        if self.calm {
            0.3 * flash(since, 0.6, 0.6)
        } else {
            flash(since, 0.03, 0.2)
        }
    }

    /// The lamps the pulse meets after `from` and up to `to` seconds in.
    #[must_use]
    pub fn struck(&self, from: f32, to: f32) -> Vec<usize> {
        let met = |l: &Lamp| l.met.is_some_and(|m| m > from && m <= to);
        (0..self.lamps.len())
            .filter(|i| met(&self.lamps[*i]))
            .collect()
    }

    /// Whether every lamp goes off after `from` and up to `to` seconds in.
    #[must_use]
    pub fn flashes(&self, from: f32, to: f32) -> bool {
        FLASH > from && FLASH <= to
    }

    /// What locks on after `from` and up to `to` seconds in: how far across all of the
    /// pictures each is, 0 to 1, for a sound that comes from there.
    #[must_use]
    pub fn locked(&self, from: f32, to: f32) -> Vec<f64> {
        let n = self.parts.len().max(1) as f64;
        self.locks()
            .into_iter()
            .filter(|(_, at, _)| *at > from && *at <= to)
            .map(|(v, _, m)| (v as f64 + m.x / f64::from(self.size(v).0.max(1))) / n)
            .collect()
    }
}

impl Part {
    fn of(view: &View, way: &Field, furthest: f32, start: Vec2) -> Self {
        let fields = &view.fields;
        let met: Vec<u16> = way
            .data
            .iter()
            .map(|d| tick_of(met_at(d / furthest)))
            .collect();
        let keep = keep_of(fields);
        let near = |p: &Vec2| {
            let edge = f64::from(fields.height) * 0.3;
            (-edge..f64::from(fields.width) + edge).contains(&p.x)
                && (-edge..f64::from(fields.height) + edge).contains(&p.y)
        };
        Self {
            size: (fields.width, fields.height),
            edges: edges_of(fields, &met, &keep),
            dots: dots_of(fields, &met, &keep),
            met,
            keep,
            locks: Vec::new(),
            from: view.to_room.unmap(start).filter(near),
            lamps: Vec::new(),
        }
    }

    /// When the pulse meets the pixel at `p`.
    fn met_near(&self, p: Vec2) -> f32 {
        let (w, h) = self.size;
        let on = |v: f64, n: u32| (v.max(0.0) as u32).min(n.saturating_sub(1)) as usize;
        let i = on(p.y, h) * w as usize + on(p.x, w);
        self.met.get(i).map_or(SPREAD, |m| time_of(usize::from(*m)))
    }
}

/// Chooses what locks on and when: the found surfaces of every view, nearest along the pulse
/// first. With none found, the wall itself and then its longest edges.
fn lock_in_turn(views: &[View], parts: &mut [Part]) {
    let mut turns: Vec<(usize, f32, Lock)> = Vec::new();
    for (v, (view, part)) in views.iter().zip(parts.iter()).enumerate() {
        for lock in lock::surfaces(view) {
            turns.push((v, part.met_near(lock.middle), lock));
        }
    }
    if turns.is_empty() {
        for (v, (view, part)) in views.iter().zip(parts.iter()).enumerate() {
            turns.push((v, 0.0, lock::wall(view)));
            for lock in lock::edges(view) {
                turns.push((v, part.met_near(lock.middle), lock));
            }
        }
    } else if turns.len() > lock::MOST {
        // The best of every view, in the order each scan ranked them.
        let mut rank = vec![0usize; views.len()];
        let mut ranked: Vec<_> = turns
            .into_iter()
            .map(|turn| {
                let r = rank[turn.0];
                rank[turn.0] += 1;
                (r, turn)
            })
            .collect();
        ranked.sort_by_key(|(r, turn)| (*r, turn.0));
        ranked.truncate(lock::MOST);
        turns = ranked.into_iter().map(|(_, turn)| turn).collect();
    }
    turns.sort_by(|a, b| a.1.total_cmp(&b.1));
    let gaps = turns.len().saturating_sub(1).max(1) as f32;
    let apart = LOCK_APART.min(LOCKS_WITHIN / gaps);
    for (n, (view, _, mut lock)) in turns.into_iter().enumerate() {
        lock.at = LOCK + n as f32 * apart;
        parts[view].locks.push(lock);
    }
    for part in parts {
        lock::give_faces(&mut part.locks, part.size);
    }
}

/// When a lamp at `place` flickers with what locks near it: the nearest first, none too soon
/// after another.
fn flickers(place: Vec2, views: &[View], parts: &[Part]) -> Vec<(f32, f32)> {
    let mut near: Vec<(f32, f32)> = parts
        .iter()
        .zip(views)
        .flat_map(|(p, v)| p.locks.iter().map(move |l| (l.at, v.to_room.map(l.middle))))
        .filter_map(|(at, middle)| {
            let far = middle?.distance(place) as f32;
            (far < FLICKER_REACH).then_some((at, 1.0 - far / FLICKER_REACH))
        })
        .collect();
    near.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for (at, k) in near {
        if out
            .iter()
            .all(|(other, _)| (at - other).abs() >= FLICKER_APART)
        {
            out.push((at, k));
        }
    }
    out
}
