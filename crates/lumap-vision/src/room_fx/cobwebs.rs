//! Corner cobwebs: spiders have been busy in the room's real corners. A web is only ever hung
//! where the scan found something to hang it from: in a corner between its two real edges, or
//! under the end of a shelf, from the shelf to a thread pulled straight by a drop of dew. Its
//! silk sways in a slow draught and catches the light as it moves, and glowing drops of dew
//! run along the threads, gather at the tips and fall.
//!
//! The first webs have a spider each, with eyes. It sits in its corner and looks about, walks
//! out along the real edge its web hangs from, and every so often lets itself down on a
//! thread, onto the shelf below if there is one, and climbs back. A trigger sends the one
//! nearest the controller down at once, and a beat makes every web tremble.
//!
//! Every located controller is a light behind the webs: the silk near it lights up in its
//! light bar's colour. The spiders do not like it: one that a controller comes near hurries
//! off along its edge, away from it. In a room with no corner and no shelf there is no web.

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    bar_colour, between, ease, finish, finish_glowing_faded, hash01, hot_line, noise, v2, Due, Hot,
    Moments, Pulls, Wonder,
};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use std::f32::consts::{PI, TAU};

/// The most webs spun.
pub const MOST: usize = 6;
/// How many of them have a spider.
pub const SPIDERS: usize = 3;
/// How many threads run out from a web's corner, the two along its edges among them.
const THREADS: usize = 7;
/// How many rings are laid across them.
const RINGS: usize = 7;
/// Drops of dew running along each web.
const DEW: u32 = 7;
/// Seconds a web takes to spin.
const SPIN: f32 = 6.0;
/// Seconds of a spider's drop, its hang and its climb.
const DROP: f32 = 1.6;
const HANG: f32 = 4.0;
const CLIMB: f32 = 3.0;
/// The colours of the silk, of the dew and of a spider.
const SILK: [f32; 3] = [0.72, 0.84, 1.0];
const DEWDROP: [f32; 3] = [0.35, 0.95, 1.0];
const SPIDER: [f32; 3] = [0.72, 0.3, 1.0];

/// One web, hung between two sides that meet in a corner.
#[derive(Debug, Clone)]
pub struct Web {
    /// The corner it is hung in, in pixels.
    pub hub: [f32; 2],
    /// Where its first and last threads are fixed. The first is on a real edge; so is the last,
    /// unless [`hanging`](Self::hanging).
    pub sides: [[f32; 2]; 2],
    /// Whether its last thread hangs free, pulled straight by a drop of dew.
    pub hanging: bool,
    /// How far along the real edge of its first side the spider walks, in pixels from the hub.
    pub walk: [f32; 2],
    /// The tip of every thread.
    tips: [[f32; 2]; THREADS],
}

/// What a spider is doing.
#[derive(Debug, Clone, Copy)]
struct Spider {
    /// Where along its walk it is, 0 at the hub to 1 at the end.
    at: f32,
    /// Where it is going.
    to: f32,
    /// Seconds until it thinks of somewhere else to go.
    rest: f32,
    /// How far it has walked, in pixels, for its legs.
    walked: f32,
    /// Seconds into its drop, when it is dropping, and how far down it goes.
    drop: Option<(f32, f32)>,
    /// Hurrying off from a controller.
    scared: bool,
    /// How many times it has set off.
    trips: u32,
}

/// The webs in a room's corners. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Cobwebs {
    width: u32,
    height: u32,
    webs: Vec<Web>,
    spiders: Vec<Spider>,
    /// The webs' own clock, in seconds.
    clock: f32,
    /// How hard the webs tremble, in pixels, dying away.
    tremble: f32,
    /// How many drops have come by themselves, so they take turns.
    drops: usize,
    due: Due,
    moments: Moments,
    pulls: Pulls,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

/// Distance to the nearest real edge, geometric crease, or unreached-patch rim at `(x, y)`.
fn edge_or_rim_dist(fields: &RoomFields, x: f32, y: f32) -> f32 {
    let mut e = if fields.edge_dt.data.is_empty() {
        (fields.width + fields.height) as f32
    } else {
        fields.edge_dt.sample(x, y)
    };
    if !fields.crease_dt.data.is_empty() {
        e = e.min(fields.crease_dt.sample(x, y));
    }
    if fields.unreached_edges.data.is_empty() || fields.unreached_dt.data.is_empty() {
        e
    } else {
        e.min(fields.unreached_dt.sample(x, y))
    }
}

/// Whether `(x, y)` lies on a pixel the effect must leave dark (unreached patch or clutter).
fn is_blocked_px(fields: &RoomFields, x: f32, y: f32) -> bool {
    (!fields.unreached_mask.data.is_empty() && fields.unreached_mask.sample(x, y) > 0.5)
        || (!fields.clutter_keep.data.is_empty() && fields.clutter_keep.sample(x, y) < 0.5)
        || (!fields.reach.fade.data.is_empty() && fields.reach.fade.sample(x, y) <= 0.25)
}

/// Feels out from `from` toward `dir` until it meets a real edge, unreached patch, or clutter
/// zone, at most `most` pixels; how far that is.
fn feel(fields: &RoomFields, from: [f32; 2], dir: [f32; 2], most: f32) -> Option<f32> {
    let mut gone = 0.0;
    while gone < most {
        let px = from[0] + dir[0] * gone;
        let py = from[1] + dir[1] * gone;
        if px < 0.0 || py < 0.0 || px >= fields.width as f32 || py >= fields.height as f32 {
            return Some(gone);
        }
        if is_blocked_px(fields, px, py) {
            return Some(gone);
        }
        let d = fields.edge_dt.sample(px, py);
        if d < 1.0 {
            return Some(gone);
        }
        gone += d.max(1.0);
    }
    None
}

/// How far a real edge or unreached rim runs on from `from` toward `dir`, at most `most` pixels.
fn runs(fields: &RoomFields, from: [f32; 2], dir: [f32; 2], most: f32) -> f32 {
    let near = 1.4 + fields.width.min(fields.height) as f32 * 0.002;
    let (mut k, mut last) = (1.0, 0.0);
    // Over a gap of a few pixels, no more.
    while k < most && k - last < 5.0 {
        let p = [from[0] + dir[0] * k, from[1] + dir[1] * k];
        let inside =
            p[0] >= 0.0 && p[1] >= 0.0 && p[0] < fields.width as f32 && p[1] < fields.height as f32;
        if !inside {
            break;
        }
        if edge_or_rim_dist(fields, p[0], p[1]) <= near {
            last = k;
        }
        k += 1.0;
    }
    last
}

fn toward(angle: f32) -> [f32; 2] {
    [angle.cos(), angle.sin()]
}

/// How far angle `b` is round from `a`, from 0 up to a whole turn.
fn round_from(a: f32, b: f32) -> f32 {
    (b - a).rem_euclid(TAU)
}

/// The real edges or unreached rims that run out of `corner`: which way and how far, the
/// longest of any that lie close together.
fn edges_from(fields: &RoomFields, corner: [f32; 2]) -> Vec<(f32, f32)> {
    let short = fields.width.min(fields.height) as f32;
    let mut all: Vec<(f32, f32)> = (0..120u8)
        .map(|k| f32::from(k) / 120.0 * TAU)
        .map(|a| (a, runs(fields, corner, toward(a), short * 0.36)))
        .filter(|(_, len)| *len > short * 0.06)
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut kept: Vec<(f32, f32)> = Vec::new();
    for (a, len) in all {
        let close = |(b, _): &(f32, f32)| {
            let d = round_from(*b, a);
            d.min(TAU - d) < 0.45
        };
        if !kept.iter().any(close) {
            kept.push((a, len));
        }
    }
    kept
}

/// The web hung from `hub` over the open angle from `first` on by `turn` (either way round),
/// its two sides `lens` long.
fn hang(hub: [f32; 2], first: f32, turn: f32, lens: [f32; 2], hanging: bool) -> Web {
    let tips = std::array::from_fn(|i| {
        let k = i as f32 / (THREADS - 1) as f32;
        let dir = toward(first + turn * k);
        // The outline is drawn in between its two sides, as silk under pull is.
        let len = (lens[0] + (lens[1] - lens[0]) * k) * (1.0 - 0.24 * (k * PI).sin());
        [hub[0] + dir[0] * len, hub[1] + dir[1] * len]
    });
    Web {
        hub,
        sides: [tips[0], tips[THREADS - 1]],
        hanging,
        walk: tips[0],
        tips,
    }
}

/// The web in the corner `at`, between the two real edges that meet there with the most open
/// room between them; `None` when no two do.
fn in_corner(fields: &RoomFields, at: [f32; 2], out: [f32; 2]) -> Option<Web> {
    let short = fields.width.min(fields.height) as f32;
    let edges = edges_from(fields, at);
    let mut best: Option<(f32, Web)> = None;
    for (i, a) in edges.iter().enumerate() {
        for (j, b) in edges.iter().enumerate() {
            let turn = round_from(a.0, b.0);
            if i == j || !(0.7..2.45).contains(&turn) {
                continue;
            }
            let mid = toward(a.0 + turn * 0.5);
            let start = [at[0] + mid[0] * 4.0, at[1] + mid[1] * 4.0];
            if is_blocked_px(fields, start[0], start[1]) {
                continue;
            }
            let open = feel(fields, start, mid, short * 0.32).unwrap_or(short * 0.32);
            if open < short * 0.05 {
                continue;
            }
            // Never larger than the open room it hangs in.
            let most = (open * 1.35 + 4.0).min(short * 0.34);
            let lens = [a.1.min(most), b.1.min(most)];
            let facing = mid[0] * out[0] + mid[1] * out[1];
            let score = lens[0].min(lens[1]) + short * 0.05 * facing;
            if best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((score, hang(at, a.0, turn, lens, false)));
            }
        }
    }
    best.map(|(_, web)| web)
}

/// The web hung on the open exterior side of a convex corner `at` (for example the outer rim
/// corner of a TV or valance), anchored along one real edge/rim arm and fanning into reached
/// wall space without entering the unreached cutout.
fn around_convex_corner(fields: &RoomFields, at: [f32; 2], out: [f32; 2]) -> Option<Web> {
    let short = fields.width.min(fields.height) as f32;
    let edges = edges_from(fields, at);
    if edges.len() < 2 {
        return None;
    }
    let mut best: Option<(f32, Web)> = None;
    for (i, a) in edges.iter().enumerate() {
        for (j, b) in edges.iter().enumerate() {
            if i == j {
                continue;
            }
            // Reflex exterior sector between `a` and `b`.
            let open_turn = round_from(a.0, b.0);
            if !(3.4..5.5).contains(&open_turn) {
                continue;
            }
            let mid = toward(a.0 + open_turn * 0.5);
            let probe = [at[0] + mid[0] * 4.0, at[1] + mid[1] * 4.0];
            if is_blocked_px(fields, probe[0], probe[1]) {
                continue;
            }
            let fan = 1.35_f32.min(open_turn * 0.45);
            let side_dir = toward(a.0 + fan);
            let side_start = [at[0] + side_dir[0] * 4.0, at[1] + side_dir[1] * 4.0];
            if is_blocked_px(fields, side_start[0], side_start[1]) {
                continue;
            }
            let open = feel(fields, side_start, side_dir, short * 0.28).unwrap_or(short * 0.28);
            let mid_dir = toward(a.0 + fan * 0.5);
            let mid_start = [at[0] + mid_dir[0] * 4.0, at[1] + mid_dir[1] * 4.0];
            let mid_open = feel(fields, mid_start, mid_dir, short * 0.28).unwrap_or(short * 0.28);
            if open < short * 0.06
                || mid_open < short * 0.06
                || is_blocked_px(fields, mid_start[0], mid_start[1])
            {
                continue;
            }
            let l0 = a.1.min(short * 0.28).min(mid_open * 1.45 + 4.0);
            let l1 = (open * 0.85 + 3.0).min(short * 0.24);
            let facing = mid[0] * out[0] + mid[1] * out[1];
            let score = l0.min(l1) + short * 0.04 * facing;
            if best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((score, hang(at, a.0, fan, [l0, l1], false)));
            }
        }
    }
    best.map(|(_, web)| web)
}

/// Candidate corner points from rail intersections and rail endpoints.
fn rail_corners(fields: &RoomFields) -> Vec<([f32; 2], [f32; 2])> {
    let (w, h) = (fields.width, fields.height);
    let short = w.min(h) as f32;
    let rails: Vec<_> = fields.anchors.rails().copied().collect();
    let mut pts: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for i in 0..rails.len() {
        let ra = rails[i];
        for r in rails.iter().skip(i + 1) {
            let da = [ra.b[0] - ra.a[0], ra.b[1] - ra.a[1]];
            let db = [r.b[0] - r.a[0], r.b[1] - r.a[1]];
            let la = da[0].hypot(da[1]).max(1e-3);
            let lb = db[0].hypot(db[1]).max(1e-3);
            let dot = ((da[0] * db[0] + da[1] * db[1]) / (la * lb)).clamp(-1.0, 1.0);
            if dot.abs() > 0.82 {
                continue;
            }
            for pa in [ra.a, ra.b] {
                for pb in [r.a, r.b] {
                    if (pa[0] - pb[0]).hypot(pa[1] - pb[1]) <= short * 0.08 {
                        let mid = between(pa, pb, 0.5);
                        let n = [ra.normal[0] + r.normal[0], ra.normal[1] + r.normal[1]];
                        pts.push((mid, way_out(n, mid, w, h)));
                    }
                }
            }
            let denom = da[0] * db[1] - da[1] * db[0];
            if denom.abs() > 1e-3 {
                let s = ((r.a[0] - ra.a[0]) * db[1] - (r.a[1] - ra.a[1]) * db[0]) / denom;
                let t = ((r.a[0] - ra.a[0]) * da[1] - (r.a[1] - ra.a[1]) * da[0]) / denom;
                if (-0.1..=1.1).contains(&s) && (-0.1..=1.1).contains(&t) {
                    let hit = [ra.a[0] + da[0] * s, ra.a[1] + da[1] * s];
                    let n = [ra.normal[0] + r.normal[0], ra.normal[1] + r.normal[1]];
                    pts.push((hit, way_out(n, hit, w, h)));
                }
            }
        }
    }
    for r in &rails {
        pts.push((r.a, way_out(r.normal, r.a, w, h)));
        pts.push((r.b, way_out(r.normal, r.b, w, h)));
    }
    pts
}

/// Discovers strong concave and convex corners along `unreached_edges` using the unreached
/// mask and outward rim direction.
fn unreached_corners(fields: &RoomFields) -> Vec<(f32, [f32; 2], [f32; 2])> {
    let (w, h) = (fields.width, fields.height);
    let (wu, hu) = (w as usize, h as usize);
    if w < 12
        || h < 12
        || fields.unreached_edges.data.len() != wu * hu
        || fields.unreached_mask.data.len() != wu * hu
    {
        return Vec::new();
    }
    let short = w.min(h) as f32;
    let step = if short <= 240.0 {
        1
    } else {
        ((short * 0.012).round() as usize).clamp(2, 4)
    };
    let r = (short * 0.045).clamp(4.0, 14.0);
    let margin = (short * 0.04).clamp(3.0, 12.0) as usize;
    let mut found: Vec<(f32, [f32; 2], [f32; 2])> = Vec::new();
    for y in (margin..hu.saturating_sub(margin)).step_by(step) {
        for x in (margin..wu.saturating_sub(margin)).step_by(step) {
            if fields.unreached_edges.data[y * wu + x] <= 0.5 {
                continue;
            }
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut open_hits = 0u32;
            let mut arm_angles: Vec<f32> = Vec::new();
            for k in 0..24u8 {
                let a = f32::from(k) / 24.0 * TAU;
                let dir = toward(a);
                let sx = fx + dir[0] * r;
                let sy = fy + dir[1] * r;
                if fields.unreached_mask.sample(sx, sy) < 0.5 {
                    open_hits += 1;
                }
                if fields.unreached_edges.sample(sx, sy) > 0.35
                    || fields.unreached_dt.sample(sx, sy) <= 1.2
                {
                    let close = arm_angles.iter().any(|&b| {
                        let d = round_from(b, a);
                        d.min(TAU - d) < 0.5
                    });
                    if !close {
                        arm_angles.push(a);
                    }
                }
            }
            // Corners have ~25% open (concave) or ~75% open (convex), away from straight 50% rims.
            let frac = open_hits as f32 / 24.0;
            let cornerness = (frac - 0.5).abs();
            if cornerness < 0.14 || arm_angles.len() < 2 {
                continue;
            }
            let out = fields
                .unreached_outward(fx, fy)
                .or_else(|| {
                    (!fields.unreached_grad.data.is_empty()).then(|| {
                        let g = fields.unreached_grad.sample(fx, fy);
                        way_out(g, [fx, fy], w, h)
                    })
                })
                .unwrap_or_else(|| way_out([0.0, 0.0], [fx, fy], w, h));
            let score = cornerness + (arm_angles.len() as f32 * 0.05);
            found.push((score, [fx, fy], out));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found
}

/// The web under the end `at` of a shelf that runs from there toward `along`: from the shelf
/// to a thread hanging straight down.
fn under_shelf(fields: &RoomFields, at: [f32; 2], along: [f32; 2]) -> Option<Web> {
    let short = fields.width.min(fields.height) as f32;
    let len = runs(fields, at, along, short * 0.32);
    let below = [at[0], at[1] + short * 0.03];
    let open = feel(fields, below, [0.0, 1.0], short * 0.3).unwrap_or(short * 0.3);
    if len < short * 0.12 || open < short * 0.1 {
        return None;
    }
    let first = along[1].atan2(along[0]);
    // Round by way of straight down.
    let down = round_from(first, PI * 0.5);
    let turn = if down > PI { down - TAU } else { down };
    let long = (open * 0.8).min(short * 0.24);
    Some(hang(at, first, turn, [len.min(short * 0.3), long], true))
}

/// Unit `v`, or the way from `p` to the middle of a `w` by `h` frame when it is zero.
fn way_out(v: [f32; 2], p: [f32; 2], w: u32, h: u32) -> [f32; 2] {
    let v = if v == [0.0, 0.0] {
        [w as f32 * 0.5 - p[0], h as f32 * 0.5 - p[1]]
    } else {
        v
    };
    let len = v[0].hypot(v[1]);
    if len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        [0.0, 1.0]
    }
}

/// Every web the room has a place for, the ones in real corners first, then rail corners,
/// shelf ends, and concave/convex corners along unreached rims.
fn spin(fields: &RoomFields) -> Vec<Web> {
    let (w, h) = (fields.width, fields.height);
    let short = w.min(h) as f32;
    let corners = fields
        .anchors
        .corners
        .iter()
        .map(|c| in_corner(fields, c.at, way_out(c.normal, c.at, w, h)));
    let rails = rail_corners(fields).into_iter().map(|(at, out)| {
        in_corner(fields, at, out).or_else(|| around_convex_corner(fields, at, out))
    });
    let shelves = fields.anchors.rails().filter(|r| r.is_level());
    let ends = shelves.flat_map(|r| {
        let len = r.length().max(1e-3);
        let along = [(r.b[0] - r.a[0]) / len, (r.b[1] - r.a[1]) / len];
        [
            under_shelf(fields, r.a, along),
            under_shelf(fields, r.b, [-along[0], -along[1]]),
        ]
    });
    let creases = fields.anchors.creases.iter().flat_map(|c| {
        let out = way_out(c.normal, c.a, w, h);
        let out_b = way_out(c.normal, c.b, w, h);
        [
            in_corner(fields, c.a, out).or_else(|| around_convex_corner(fields, c.a, out)),
            in_corner(fields, c.b, out_b).or_else(|| around_convex_corner(fields, c.b, out_b)),
        ]
    });
    let occ_webs = fields
        .occluder_anchors(short * 0.05, MOST * 2)
        .into_iter()
        .map(|a| {
            in_corner(fields, a.at, a.out).or_else(|| around_convex_corner(fields, a.at, a.out))
        });
    let rim_webs = unreached_corners(fields).into_iter().map(|(_, at, out)| {
        in_corner(fields, at, out).or_else(|| around_convex_corner(fields, at, out))
    });
    let mut webs: Vec<Web> = Vec::new();
    for mut web in corners
        .chain(creases)
        .chain(rails)
        .chain(ends)
        .chain(occ_webs)
        .chain(rim_webs)
        .flatten()
    {
        let apart = |other: &Web| {
            (other.hub[0] - web.hub[0]).hypot(other.hub[1] - web.hub[1]) > short * 0.12
        };
        if webs.len() < MOST && webs.iter().all(apart) {
            let to = [web.sides[0][0] - web.hub[0], web.sides[0][1] - web.hub[1]];
            let len = to[0].hypot(to[1]).max(1e-3);
            let dir = [to[0] / len, to[1] / len];
            let far = runs(fields, web.hub, dir, short * 0.9).max(len);
            web.walk = [web.hub[0] + dir[0] * far, web.hub[1] + dir[1] * far];
            webs.push(web);
        }
    }
    webs
}

/// Clears rendered silk/dew/spider pixels on unreached patches and fades cleanly inside reach.
fn mask_unreached_and_reach(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if out.width == fields.width
        && out.height == fields.height
        && fields.unreached_mask.data.len() == n
        && out.data.len() == n * 4
    {
        for (px, &u) in out
            .data
            .chunks_exact_mut(4)
            .zip(&fields.unreached_mask.data)
        {
            if u >= 0.5 {
                px.copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    if out.width == fields.reach.width && out.height == fields.reach.height {
        fields.reach.fade_rgba(&mut out.data);
    }
}

impl Cobwebs {
    /// The webs of `fields`; `seed` decides what the spiders get up to.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let webs = if fits(fields, w, h) {
            spin(fields)
        } else {
            Vec::new()
        };
        let spider = |k: usize| Spider {
            at: 0.12,
            to: 0.12,
            rest: 3.0 + 2.0 * k as f32,
            walked: 0.0,
            drop: None,
            scared: false,
            trips: 0,
        };
        Self {
            width: w,
            height: h,
            spiders: (0..webs.len().min(SPIDERS)).map(spider).collect(),
            webs,
            clock: 0.0,
            tremble: 0.0,
            drops: 0,
            due: Due::new(seed, 11.0, 12.0, 26.0),
            moments: Moments::default(),
            pulls: Pulls::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            seed,
        }
    }

    /// The webs spun.
    #[must_use]
    pub fn webs(&self) -> &[Web] {
        &self.webs
    }

    /// Where spider `k` is, and whether it is hanging on its thread.
    #[must_use]
    pub fn spider(&self, k: usize) -> Option<([f32; 2], bool)> {
        let (web, s) = (self.webs.get(k)?, self.spiders.get(k)?);
        let on = between(web.hub, web.walk, s.at);
        let Some((age, deep)) = s.drop else {
            return Some((on, false));
        };
        let down = if age < DROP {
            ease(0.0, DROP, age)
        } else if age < DROP + HANG {
            1.0 - 0.05 * ((age - DROP) * 2.5).sin().abs()
        } else {
            1.0 - ease(DROP + HANG, DROP + HANG + CLIMB, age)
        };
        // It swings a little on its thread.
        let swing = (self.clock * 1.9 + k as f32).sin() * deep * 0.05 * down;
        Some(([on[0] + swing, on[1] + deep * down], true))
    }

    /// Lets spider `k` down from where it is.
    fn let_down(&mut self, fields: &RoomFields, k: usize) {
        let short = self.width.min(self.height) as f32;
        let (Some(web), Some(s)) = (self.webs.get(k), self.spiders.get_mut(k)) else {
            return;
        };
        if s.drop.is_none() {
            let on = between(web.hub, web.walk, s.at);
            let from = [on[0], on[1] + short * 0.03];
            let deep = feel(fields, from, [0.0, 1.0], short * 0.42)
                .map_or(short * 0.3, |d| d + short * 0.012);
            s.drop = Some((0.0, deep));
        }
    }

    /// Moves the spiders on by `dt` seconds.
    fn crawl(&mut self, lamps: &Lamps, dt: f32) {
        let short = self.width.min(self.height) as f32;
        let seed = self.seed;
        for (k, (s, web)) in self.spiders.iter_mut().zip(&self.webs).enumerate() {
            let on = between(web.hub, web.walk, s.at);
            let far = |p: [f32; 2], l: &super::Lamp| (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]);
            let near = lamps
                .iter()
                .min_by(|a, b| far(on, a).total_cmp(&far(on, b)))
                .filter(|l| far(on, l) < short * 0.24);
            s.scared = near.is_some();
            if let Some((age, _)) = &mut s.drop {
                // Up again at once when a controller comes near.
                *age = if s.scared && *age < DROP + HANG {
                    DROP + HANG
                } else {
                    *age + dt * if s.scared { 2.5 } else { 1.0 }
                };
                if *age > DROP + HANG + CLIMB {
                    s.drop = None;
                    s.rest = 1.0;
                }
                continue;
            }
            if let Some(l) = near {
                s.to = if far(web.hub, l) > far(web.walk, l) {
                    0.02
                } else {
                    1.0
                };
                s.rest = 2.0;
            }
            let len = (web.walk[0] - web.hub[0])
                .hypot(web.walk[1] - web.hub[1])
                .max(1.0);
            let pace = short * if s.scared { 0.8 } else { 0.13 };
            let step = (s.to - s.at).clamp(-pace * dt / len, pace * dt / len);
            s.at += step;
            s.walked += step.abs() * len;
            if (s.to - s.at).abs() < 1e-3 {
                s.rest -= dt;
                if s.rest <= 0.0 {
                    s.trips = s.trips.wrapping_add(1);
                    s.to = 0.04 + 0.92 * hash01(s.trips, k as u32, seed);
                    s.rest = 1.5 + 4.0 * hash01(s.trips, k as u32 + 9, seed);
                }
            }
        }
    }

    /// The colour and the light of the silk at `p`, `a` of `rgb` before the controllers shine
    /// through it from behind.
    fn lit_silk(&self, lamps: &Lamps, p: [f32; 2], rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
        let reach = self.width.min(self.height) as f32 * 0.2;
        let (mut mixed, mut sum) = (rgb.map(|v| v * a), a);
        for l in lamps.iter() {
            let d = (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]) / reach;
            let shine = 1.4 * (-d * d).exp();
            if shine > 0.01 {
                let bar = bar_colour(l).unwrap_or(rgb);
                mixed = std::array::from_fn(|i| mixed[i] + bar[i] * shine);
                sum += shine;
            }
        }
        if sum > 0.0 {
            mixed = mixed.map(|v| v / sum);
        }
        (mixed, sum)
    }

    /// Where the point `f` of the way out along thread `i` (which may be between two) of web
    /// `k` is now: the silk bellies in the draught, most in the middle, not at all where it is
    /// fixed.
    fn on_web(&self, k: usize, i: f32, f: f32) -> [f32; 2] {
        let web = &self.webs[k];
        let short = self.width.min(self.height) as f32;
        let low = (i.max(0.0) as usize).min(THREADS - 2);
        let tip = between(web.tips[low], web.tips[low + 1], i - low as f32);
        let p = between(web.hub, tip, f);
        let across = i / (THREADS - 1) as f32;
        let loose = if web.hanging {
            across
        } else {
            (across * PI).sin()
        } * f;
        let t = self.clock;
        let wind = noise(t * 0.45 + k as f32 * 7.0, f * 0.8, self.seed) - 0.5;
        let breath = (t * 1.3 + f * 2.0 + k as f32).sin() * 0.25;
        let shake = self.tremble * (t * 31.0 + i * 1.7 + f * 9.0).sin();
        let s = loose * short * 0.03 * (wind + breath) + shake * loose;
        [p[0] + s, p[1] + s * 0.4]
    }

    /// Draws web `k`, spun as far as it is, the light running over it as it sways.
    fn draw_web(&self, out: &mut Rgba, drive: &Drive<'_>, lamps: &Lamps, k: usize) {
        let spun = unit((self.clock - k as f32 * 0.7) / SPIN);
        if spun <= 0.0 {
            return;
        }
        let px = (self.width.min(self.height) as f32 / 300.0).max(0.65);
        let rgb = tinted(SILK, drive.rgb(), 0.5);
        let a0 = drive.strength();
        let t = self.clock;
        // A sheen that runs out along the web and round it.
        let sheen = |i: f32, f: f32| {
            let run = (i / THREADS as f32 + f * 0.8 - t * 0.22 + k as f32 * 0.37).rem_euclid(1.0);
            let d = (run - 0.5) * 5.0;
            (-d * d).exp()
        };
        let silk = |out: &mut Rgba, a: (f32, f32), b: (f32, f32), base: f32, core: f32| {
            let (p, q) = (self.on_web(k, a.0, a.1), self.on_web(k, b.0, b.1));
            let mid = between(p, q, 0.5);
            let shine = sheen((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            let (colour, light) = self.lit_silk(lamps, mid, rgb, base + 0.7 * shine);
            let hot = Hot {
                core: core * px,
                halo: (1.4 + 1.8 * shine) * px,
                light: light * a0,
            };
            hot_line(out, p, q, colour, hot);
        };
        // The threads first, then the rings one after another from the hub.
        let threads = unit(spun * 3.0);
        for i in 0..THREADS {
            let i = i as f32;
            for part in 0..4u8 {
                let f = |n: u8| f32::from(n) / 4.0 * threads;
                silk(out, (i, f(part)), (i, f(part + 1)), 0.58, 0.9);
            }
        }
        let laid = (spun * 1.5 - 0.5) * RINGS as f32;
        for ring in 0..RINGS {
            if unit(laid - ring as f32) <= 0.0 {
                break;
            }
            let f = ((ring as f32 + 1.0) / RINGS as f32).powf(0.85) * 0.97;
            for i in 0..THREADS - 1 {
                // Each arc hangs in toward the hub between its two threads.
                let arc = |u: f32| (i as f32 + u, f * (1.0 - 0.36 * u * (1.0 - u)));
                for part in 0..3u8 {
                    let u = |n: u8| f32::from(n) / 3.0;
                    silk(out, arc(u(part)), arc(u(part + 1)), 0.48, 0.72);
                }
            }
        }
        if spun >= 1.0 {
            self.draw_dew(out, drive, lamps, k);
        }
    }

    /// The dew on web `k`: drops that run out along its threads, gather at the tips and fall.
    fn draw_dew(&self, out: &mut Rgba, drive: &Drive<'_>, lamps: &Lamps, k: usize) {
        let short = self.width.min(self.height) as f32;
        let px = (short / 360.0).max(0.45);
        let rgb = tinted(DEWDROP, drive.rgb(), 0.5);
        let a0 = drive.strength();
        let mut drop = |at: [f32; 2], size: f32, a: f32| {
            let (colour, _) = self.lit_silk(lamps, at, rgb, 0.8);
            let size = f64::from(size);
            light::radial_add(out, v2(at), size * 3.2, |d, _| {
                let middle = light::disc(d, size);
                let round = 0.55 * light::glow(d, size * 1.3);
                light::tint(colour, unit(a * a0 * middle.max(round)), 0.75 * middle)
            });
        };
        for n in 0..DEW {
            let own = |m: u32| hash01(n + 31 * k as u32, m, self.seed);
            let long = 7.0 + 5.0 * own(1);
            let age = (self.clock + own(2) * long).rem_euclid(long) / long;
            let i = (own(3) * THREADS as f32).floor().min(THREADS as f32 - 1.0);
            let twinkle = 0.75 + 0.25 * (self.clock * 6.0 + own(4) * TAU).sin();
            if age < 0.8 {
                // It creeps, then runs.
                let f = (age / 0.8).powf(1.6);
                let swell = 1.0 + 0.5 * ease(0.6, 0.8, age);
                drop(self.on_web(k, i, f), 1.7 * px * swell, twinkle);
            } else {
                let gone = (age - 0.8) * long;
                let from = self.on_web(k, i, 1.0);
                let y = from[1] + short * 0.9 * gone * gone;
                drop([from[0], y], 1.9 * px, 1.0 - ease(0.6, 1.6, gone));
            }
        }
        if self.webs[k].hanging {
            drop(self.on_web(k, (THREADS - 1) as f32, 1.0), 3.2 * px, 1.0);
        }
    }

    /// Draws spider `k`: a round body with a bright rim, eight legs that walk, and two eyes
    /// that look where it is going, or at the controller it is running from.
    fn draw_spider(&self, out: &mut Rgba, drive: &Drive<'_>, lamps: &Lamps, k: usize) {
        let (Some((at, hanging)), Some(s)) = (self.spider(k), self.spiders.get(k)) else {
            return;
        };
        let short = self.width.min(self.height) as f32;
        let size = (short * 0.027 * (1.0 + 0.25 * hash01(k as u32, 5, self.seed))).max(2.2);
        let web = &self.webs[k];
        let rgb = tinted(SPIDER, drive.rgb(), 0.6);
        let a0 = unit(1.2 * drive.strength());
        // It holds on just below the edge.
        let body = if hanging {
            at
        } else {
            [at[0], at[1] + size * 0.9]
        };
        let hot = |core: f32, light: f32| Hot {
            core,
            halo: size * 0.22,
            light: light * a0,
        };
        if hanging {
            let top = between(web.hub, web.walk, s.at);
            let silk = tinted(SILK, drive.rgb(), 0.5);
            hot_line(out, top, body, silk, hot(0.6, 0.8));
        }
        let gait = s.walked / size * 1.6;
        for leg in 0..8u8 {
            let side = if leg < 4 { -1.0 } else { 1.0 };
            let n = f32::from(leg % 4);
            // Four legs step while the other four stand; hanging, they paddle slowly.
            let phase = f32::from((leg % 2) ^ (leg / 4)) * PI;
            let step = if hanging {
                (self.clock * 3.0 + n).sin() * 0.12
            } else {
                (gait + phase).sin() * 0.28
            };
            let angle = -0.95 + 0.62 * n + step;
            let (sin, cos) = angle.sin_cos();
            let knee = [
                body[0] + side * cos * size * 1.5,
                body[1] + sin * size * 1.2 - size * 0.55,
            ];
            let foot = [
                body[0] + side * cos * size * 2.35,
                body[1] + sin * size * 1.9 + size * 0.45,
            ];
            hot_line(out, body, knee, rgb, hot(size * 0.09, 0.95));
            hot_line(out, knee, foot, rgb, hot(size * 0.07, 0.85));
        }
        light::radial(out, v2(body), f64::from(size) * 1.2 + 1.5, |d, _| {
            let r = f64::from(size);
            let rim = light::glow(d - r * 0.92, r * 0.16);
            let inside = light::disc(d, r);
            light::tint(rgb, unit(rim.max(0.4 * inside)) * a0, 0.35 * rim)
        });
        // Where it looks.
        let look = lamps.nearest(body).filter(|_| s.scared).map_or_else(
            || {
                let way = (s.to - s.at) * (web.walk[0] - web.hub[0]);
                let idle = (self.clock * 0.7 + k as f32 * 2.0).sin();
                [if way.abs() > 1.0 { way.signum() } else { idle }, 0.15]
            },
            |l| [l.pos[0] - body[0], l.pos[1] - body[1]],
        );
        let len = look[0].hypot(look[1]).max(1.0);
        let blink = (self.clock * 0.31 + k as f32 * 0.4).fract() < 0.035;
        let wide = if s.scared { 0.5 } else { 0.4 } * size;
        for side in [-1.0, 1.0] {
            let eye = [body[0] + side * size * 0.42, body[1] - size * 0.12];
            let (px, py) = (look[0] / len * wide * 0.4, look[1] / len * wide * 0.4);
            light::radial(out, v2(eye), f64::from(wide) + 1.0, |d, o| {
                let white = light::disc(d, f64::from(wide));
                if blink && o.y.abs() > 0.8 {
                    return [0.0; 4];
                }
                light::tint([1.0; 3], a0 * white, 1.0)
            });
            if !blink {
                pupil(out, [eye[0] + px, eye[1] + py], wide * 0.5);
            }
        }
    }
}

/// A dark pupil: the light taken away in a disc of `size` round `at`.
fn pupil(out: &mut Rgba, at: [f32; 2], size: f32) {
    let r = size.ceil() as i64 + 1;
    let (cx, cy) = (at[0].floor() as i64, at[1].floor() as i64);
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
            let keep = 1.0 - unit(size - dx.hypot(dy) + 0.5);
            let inside =
                (0..i64::from(out.width)).contains(&x) && (0..i64::from(out.height)).contains(&y);
            if keep < 1.0 && inside {
                let i = (y as usize * out.width as usize + x as usize) * 4;
                for v in &mut out.data[i..i + 4] {
                    *v = (f32::from(*v) * keep) as u8;
                }
            }
        }
    }
}

impl Wonder for Cobwebs {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.webs.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
        let now = self.moments.read(drive);
        if now.beat {
            let px = w.min(h) as f32 / 360.0;
            self.tremble = (self.tremble + 3.0 * px * (0.5 + drive.hit())).min(6.0 * px);
        }
        self.tremble *= (-dt * 2.5).exp();
        self.clock += dt;
        let lamps = drive.lamps.within(w, h);
        let fresh = self.pulls.fresh(&lamps);
        for l in fresh.iter() {
            // The spider nearest the controller whose trigger was pulled.
            let far = |web: &Web| (web.hub[0] - l.pos[0]).hypot(web.hub[1] - l.pos[1]);
            let near = (0..self.spiders.len())
                .min_by(|a, b| far(&self.webs[*a]).total_cmp(&far(&self.webs[*b])));
            self.let_down(fields, near.unwrap_or(0));
        }
        let due = self.due.step(dt, drive);
        if due || (now.pulled && fresh.is_empty()) {
            self.let_down(fields, self.drops % self.spiders.len().max(1));
            self.drops += 1;
        }
        self.crawl(&lamps, dt);
        for k in 0..self.webs.len() {
            self.draw_web(out, drive, &lamps, k);
        }
        for k in 0..self.spiders.len() {
            self.draw_spider(out, drive, &lamps, k);
        }
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.7, &self.fade);
        mask_unreached_and_reach(out, fields);
    }
}

#[cfg(test)]
#[path = "cobwebs_tests.rs"]
mod tests;
