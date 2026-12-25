//! Where the points of The room comes apart live: chosen once per scan from the wall as the
//! projector sees it, close together on real edges and details and thin over the plain wall,
//! each with the colour of the place it stands on. With no scan, a drawn room stands in.

#![allow(clippy::decimal_bitwise_operands)]
#![allow(
    clippy::needless_range_loop,
    clippy::verbose_bit_mask,
    clippy::unusual_byte_groupings,
    clippy::bad_bit_mask,
    clippy::decimal_literal_representation
)]
use crate::image::Rgba;
use crate::paint::light;
use crate::physics::rng::{hash01, Rng};
use crate::room_fields::{Field, RoomFields};

/// One point of light.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Point {
    /// Its place in the room, in pixels: it is drawn there, and nowhere else, when home.
    pub home: [f32; 2],
    /// The colour of its place, lifted.
    pub rgb: [f32; 3],
    /// Where between two chosen colours it is, 0 to 1.
    pub tone: f32,
    /// How bright it is at home, 0 to 1, and how wide (1 is ordinary).
    pub lum: f32,
    pub size: f32,
    /// How near the thing it stands on is, 0 to 1.
    pub near: f32,
    /// Three dice of its own, 0 to 1.
    pub dice: [f32; 3],
    /// Where it is: across, down, and out of the wall. Then where it was a tick ago.
    pub p: [f32; 3],
    pub was: [f32; 3],
    pub v: [f32; 3],
    /// Where it turned home, and how fast it was going.
    pub from: [f32; 3],
    pub from_v: [f32; 3],
    /// When it lets go, or when it turned home, on the effect's tick clock.
    pub when: f32,
    /// How long its way home is, in seconds.
    pub takes: f32,
    pub state: State,
    /// A spark that dies away: it has just landed, or a beat ran through it.
    pub spark: f32,
    /// The colour a controller lent it, and how much of it is left.
    pub lent: [f32; 3],
    pub lent_by: f32,
    /// Where in the air's colours it is, 0 to 1, and how much of them it has taken on.
    pub air: f32,
    pub aired: f32,
}

/// What a point is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum State {
    /// In its place.
    #[default]
    Home,
    /// In its place, and about to let go.
    Waiting,
    /// Out.
    Out,
    /// Out because a controller took it: it goes home by itself when let go of.
    Taken,
    /// On its way home.
    Back,
}

/// The light a plain patch of wall gets against an edge.
const FILL: f32 = 0.022;
/// The share of the picture that must be edge or detail for a scan to be drawn from alone.
const POOR: f32 = 0.004;

/// The photo at the size of the frame, each pixel the mean of what is under it: its colour,
/// and whether the camera saw it.
fn shrunk(photo: &Rgba, (w, h): (u32, u32)) -> Vec<Option<[f32; 3]>> {
    let n = w as usize * h as usize;
    if photo.width == 0 || photo.height == 0 || !photo.is_consistent() {
        return vec![None; n];
    }
    let span = |i: u32, n: u32, of: u32| {
        let a = (u64::from(i) * u64::from(of) / u64::from(n)) as u32;
        let b = (u64::from(i + 1) * u64::from(of) / u64::from(n)) as u32;
        a..b.max(a + 1).min(of)
    };
    let mut out = Vec::with_capacity(n);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut seen, mut all) = ([0.0f32; 3], 0.0f32, 0.0f32);
            for py in span(y, h, photo.height) {
                for px in span(x, w, photo.width) {
                    let [r, g, b, a] = photo.get(px, py);
                    all += 1.0;
                    if a > 0 {
                        seen += 1.0;
                        for (s, v) in sum.iter_mut().zip([r, g, b]) {
                            *s += f32::from(v) / 255.0;
                        }
                    }
                }
            }
            out.push((seen > all * 0.5).then(|| sum.map(|s| s / seen)));
        }
    }
    out
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// The value a share `part` of `values` is under.
fn quantile(values: impl Iterator<Item = f32>, part: f32) -> f32 {
    let mut all: Vec<f32> = values.filter(|v| v.is_finite()).collect();
    if all.is_empty() {
        return 0.0;
    }
    let i = ((all.len() - 1) as f32 * part) as usize;
    *all.select_nth_unstable_by(i, f32::total_cmp).1
}

/// How much detail the photo has at each pixel, 0 to 1: the change of light across it, against
/// the strongest in the room. The camera's grain is left out.
fn detail(photo: &[Option<[f32; 3]>], (w, h): (u32, u32)) -> Field {
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, i64::from(w) - 1) as usize;
        let y = y.clamp(0, i64::from(h) - 1) as usize;
        photo[y * w as usize + x].map(|c| luma(c).sqrt())
    };
    let raw = Field::from_fn(w, h, |x, y| {
        let (x, y) = (i64::from(x), i64::from(y));
        let mut around = [0.0f32; 9];
        for (i, v) in around.iter_mut().enumerate() {
            // Beside what the camera did not see there is no telling.
            match at(x + i as i64 % 3 - 1, y + i as i64 / 3 - 1) {
                Some(l) => *v = l,
                None => return 0.0,
            }
        }
        let [a, b, c, d, _, f, g, i, j] = around;
        let gx = (c + 2.0 * f + j) - (a + 2.0 * d + g);
        let gy = (g + 2.0 * i + j) - (a + 2.0 * b + c);
        gx.hypot(gy) / 4.0
    });
    let grain = quantile(raw.data.iter().copied(), 0.5) * 2.5 + 0.004;
    let most = quantile(raw.data.iter().copied().filter(|v| *v > grain), 0.9).max(0.05);
    let mut out = raw;
    for v in &mut out.data {
        *v = ((*v - grain) / (most - grain).max(0.01)).clamp(0.0, 1.0);
    }
    out
}

/// How near the things of the room are, 0 to 1, in broad soft steps: a scan's depth is rough,
/// and one point alone in front of the shelf it stands on would look like a mistake. `None`
/// when the scan found nothing in front of the wall.
fn nearness(fields: &RoomFields) -> Option<Field> {
    let (w, h) = (fields.width, fields.height);
    let most = quantile(fields.relief.data.iter().copied().filter(|v| *v > 0.0), 0.9);
    let out = fields.relief.data.iter().filter(|v| **v > 0.0).count();
    if most < 0.03 || out * 200 < fields.relief.data.len() {
        return None;
    }
    let mut soft = Field::from_fn(w, h, |x, y| (fields.relief.get(x, y) / most).min(1.0));
    // An edge lies half on the wall behind it: it takes the depth of the thing.
    soft = soft.blurred((h / 60).max(2));
    for v in &mut soft.data {
        *v = (*v * 2.2).min(1.0);
    }
    Some(soft.blurred((h / 45).max(2)))
}

/// The colour a point has for the room's colour `c` there, `mean` being the room's own: what
/// sets the place apart is pushed, dark things lean cool and light ones warm, and all of it is
/// bright, since light that only repeats a wall on itself cannot be seen.
fn lifted(c: [f32; 3], mean: [f32; 3]) -> [f32; 3] {
    let (l, lm) = (luma(c).max(0.01), luma(mean).max(0.01));
    let light = ((l / lm).ln() * 0.9).clamp(-1.0, 1.0);
    let warm = 0.5 + 0.5 * light;
    let (cool, gold) = ([0.16f32, 0.46, 1.0], [1.0f32, 0.66, 0.3]);
    let own: [f32; 3] = std::array::from_fn(|i| (c[i] / l - mean[i] / lm) * 3.2);
    let strength = own.iter().fold(0.0f32, |m, v| m.max(v.abs())).min(1.0);
    let mut out: [f32; 3] = std::array::from_fn(|i| {
        let graded = cool[i] + (gold[i] - cool[i]) * warm;
        graded * (1.0 - 0.75 * strength) + (0.55 + own[i]) * 0.75 * strength
    });
    let top = out.iter().copied().fold(0.05f32, f32::max);
    for v in &mut out {
        *v = (*v / top).clamp(0.03, 1.0);
    }
    out
}

/// How much more light the points give on the wall in `photo`: a dark wall swallows most of it.
pub(super) fn against(photo: &Rgba) -> f32 {
    let (mut sum, mut count) = (0.0f32, 0.0f32);
    for px in photo.data.chunks_exact(4).step_by(7).filter(|p| p[3] > 0) {
        sum += f32::from(px[0].max(px[1]).max(px[2])) / 255.0;
        count += 1.0;
    }
    if count > 0.0 {
        1.0 + 1.6 * ((0.55 - sum / count) / 0.4).clamp(0.0, 1.0)
    } else {
        1.3
    }
}

/// How many steps the colours of the air have.
pub(super) const AIR: usize = 32;

/// The colours of the air, from one to a second to a third, out of the strongest of the room's
/// own: a hundred colours mixed in flight are grey noise, a few that lie in drifts are silk. A
/// room with none lends blue, rose and gold.
pub(super) fn air_colours(points: &[Point]) -> [[f32; 3]; AIR] {
    const HUES: usize = 24;
    let mut found = [0.0f32; HUES];
    for p in points {
        let top = p.rgb.iter().copied().fold(0.0f32, f32::max);
        let low = p.rgb.iter().copied().fold(1.0f32, f32::min);
        let much = top - low;
        if much > 0.35 {
            let [r, g, b] = p.rgb;
            let sixth = if top <= r {
                (g - b) / much
            } else if top <= g {
                2.0 + (b - r) / much
            } else {
                4.0 + (r - g) / much
            };
            let i = (sixth.rem_euclid(6.0) / 6.0 * HUES as f32) as usize % HUES;
            // Plants and book backs are green enough: it does not take the room over.
            let green = if (5..=10).contains(&i) { 0.35 } else { 1.0 };
            found[i] += much * much * green;
        }
    }
    let mut hues = [0.58f32, 0.93, 0.1];
    let all: f32 = found.iter().sum();
    for hue in &mut hues {
        let (i, most) =
            found
                .iter()
                .copied()
                .enumerate()
                .fold((0, 0.0), |m, v| if v.1 > m.1 { v } else { m });
        if most * 25.0 < all || most <= 0.0 || all * 40.0 < points.len() as f32 {
            continue;
        }
        *hue = (i as f32 + 0.5) / HUES as f32;
        // Its neighbours are the same colour to the eye.
        for k in 0..HUES {
            let apart = (k + HUES - i) % HUES;
            if apart.min(HUES - apart) <= 3 {
                found[k] = 0.0;
            }
        }
    }
    // Round the wheel from one to the next, the short way: straight through would be grey.
    std::array::from_fn(|i| {
        let k = i as f32 / (AIR - 1) as f32 * 2.0;
        let (from, to, k) = if k < 1.0 {
            (hues[0], hues[1], k)
        } else {
            (hues[1], hues[2], k - 1.0)
        };
        let way = (to - from + 0.5).rem_euclid(1.0) - 0.5;
        light::hsv(f64::from((from + way * k).rem_euclid(1.0)), 0.76, 1.0)
    })
}

/// Soft noise over the picture, 0 to 1.
pub(super) fn cloud(x: f32, y: f32, seed: u64) -> f32 {
    let at = |i: i64, j: i64| hash01(seed ^ (i as u64).wrapping_mul(0x9E37), j as u64) as f32;
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i64, j as i64);
    let top = at(i, j) + (at(i + 1, j) - at(i, j)) * u;
    let low = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u;
    top + (low - top) * v
}

/// The points of the room in `fields`, seen in `photo`, at most `most` of them, in an order in
/// which the first few already show the whole room.
pub(super) fn choose(fields: &RoomFields, photo: &Rgba, most: usize, seed: u64) -> Vec<Point> {
    let (w, h) = (fields.width, fields.height);
    let n = w as usize * h as usize;
    if n == 0 || fields.edge_dt.data.len() != n || fields.steps_proj.data.len() != n {
        return Vec::new();
    }
    let seen = shrunk(photo, (w, h));
    if seen.iter().all(Option::is_none) {
        return drawn_room((w, h), most, seed);
    }
    let detail = detail(&seen, (w, h));
    let near = nearness(fields);
    let reach = &fields.reach;
    let whole = (reach.width, reach.height) == (w, h);
    let lit = |x: u32, y: u32| {
        if whole {
            reach.fade_at([x as f32 + 0.5, y as f32 + 0.5])
        } else {
            1.0
        }
    };
    let edge = |x: u32, y: u32| {
        let line = (1.3 - fields.edge_dt.get(x, y)).clamp(0.0, 1.0);
        line.max(fields.steps_proj.get(x, y) * 0.5)
    };
    let mut want = Field::from_fn(w, h, |x, y| {
        let i = y as usize * w as usize + x as usize;
        if seen[i].is_none() || lit(x, y) < 0.35 {
            return 0.0;
        }
        let d = detail.get(x, y);
        (edge(x, y) * 0.8).max(d.powf(1.4)).min(1.0)
    });
    let marked = want.data.iter().filter(|v| **v > 0.4).count();
    let poor = (marked as f32) < POOR * n as f32;
    let scale = h as f32 / 9.0;
    for y in 0..h {
        for x in 0..w {
            let i = y as usize * w as usize + x as usize;
            if seen[i].is_none() || lit(x, y) < 0.35 {
                continue;
            }
            // On a bare wall the fill is the picture: drifts of stars, thick and thin.
            let drift = cloud(x as f32 / scale, y as f32 / scale, seed);
            let fill = if poor {
                0.02 + 0.22 * drift.powi(3)
            } else {
                FILL * (0.4 + 1.2 * drift)
            };
            want.data[i] = want.data[i].max(fill);
        }
    }
    let mean = {
        let (mut sum, mut count) = ([0.0f32; 3], 0.0f32);
        for c in seen.iter().flatten() {
            count += 1.0;
            for (s, v) in sum.iter_mut().zip(c) {
                *s += v;
            }
        }
        sum.map(|s| s / count.max(1.0))
    };
    let mut rng = Rng::new(seed);
    let mut out = scatter(&want, most, |x, y, want| {
        let i = y as usize * w as usize + x as usize;
        let edgy = want > FILL * 2.0;
        let mut spread = || (rng.unit() as f32 - 0.5) * if edgy { 0.5 } else { 0.9 };
        let mut home = [x as f32 + 0.5 + spread(), y as f32 + 0.5 + spread()];
        if whole && reach.fade_at(home) <= 0.25 {
            home = [x as f32 + 0.5, y as f32 + 0.5];
        }
        let depth = near.as_ref().map_or_else(
            || cloud(home[0] / scale / 2.0, home[1] / scale / 2.0, seed ^ 77),
            |f| f.get(x, y),
        );
        Point {
            lum: if edgy { 0.45 + 0.55 * want } else { 0.34 },
            size: if edgy { 1.0 } else { 0.9 },
            ..made(home, lifted(seen[i].unwrap_or(mean), mean), depth, (w, h))
        }
    });
    finish(&mut out, seed);
    out
}

fn made(home: [f32; 2], rgb: [f32; 3], near: f32, (w, h): (u32, u32)) -> Point {
    let across = home[0] / w.max(1) as f32;
    let down = home[1] / h.max(1) as f32;
    let at = [home[0], home[1], 0.0];
    Point {
        home,
        rgb,
        near,
        tone: across * 0.6 + down * 0.4,
        lum: 1.0,
        size: 1.0,
        p: at,
        was: at,
        ..Point::default()
    }
}

/// Puts up to `most` points where `want` asks for them (0 to 1 a pixel), evenly spread: what a
/// pixel is short of or over is handed on to those after it.
fn scatter(want: &Field, most: usize, mut make: impl FnMut(u32, u32, f32) -> Point) -> Vec<Point> {
    let (w, h) = (want.width as usize, want.height as usize);
    let total: f32 = want.data.iter().sum();
    if total <= 0.0 || most == 0 {
        return Vec::new();
    }
    // A pixel holds one point at most, so where a lot is asked for the rest is given again.
    let mut gain = most as f32 / total;
    for _ in 0..6 {
        let given: f32 = want.data.iter().map(|v| (v * gain).min(1.0)).sum();
        gain = (gain * most as f32 / given.max(1.0)).min(60.0);
    }
    let gain = gain.min(4.0);
    let mut owed = vec![0.0f32; w + 2];
    let mut next = vec![0.0f32; w + 2];
    let mut out = Vec::with_capacity(most);
    for y in 0..h {
        let mut carry = 0.0;
        for i in 0..w {
            let x = if y % 2 == 0 { i } else { w - 1 - i };
            let ask = want.data[y * w + x];
            if ask <= 0.0 {
                carry = 0.0;
                continue;
            }
            let v = (ask * gain).min(1.0) + carry + owed[x + 1];
            // The line it must pass is never quite the same, or the plain wall fills in rows.
            let put = v >= 0.5 + (hash01(i as u64, y as u64) as f32 - 0.5) * 0.7;
            if put && out.len() < most {
                out.push(make(x as u32, y as u32, ask));
            }
            let left = v - f32::from(u8::from(put));
            carry = left * 7.0 / 16.0;
            let (back, on) = if y % 2 == 0 { (x, x + 2) } else { (x + 2, x) };
            next[back] += left * 3.0 / 16.0;
            next[x + 1] += left * 5.0 / 16.0;
            next[on] += left / 16.0;
        }
        std::mem::swap(&mut owed, &mut next);
        next.fill(0.0);
    }
    out
}

/// Deals the dice and shuffles, so any first part of the list is the whole room, thinner.
fn finish(points: &mut [Point], seed: u64) {
    let mut rng = Rng::new(seed ^ 0xD1CE);
    for i in (1..points.len()).rev() {
        points.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
    for p in points {
        p.dice = std::array::from_fn(|_| rng.unit() as f32);
        // One in thirty is a star.
        if p.dice[2] > 0.967 {
            p.size *= 1.7;
            p.lum = (p.lum * 1.3).min(1.2);
        }
        p.tone = (p.tone + (p.dice[1] - 0.5) * 0.35).clamp(0.0, 1.0);
    }
}

/// The lines of the drawn room, each its two ends as shares of the picture, and how near it is.
const DRAWN: &[([f32; 4], f32)] = &[
    // The far wall, and the floor and ceiling running to it.
    ([0.2, 0.22, 0.8, 0.22], 0.0),
    ([0.2, 0.72, 0.8, 0.72], 0.0),
    ([0.2, 0.22, 0.2, 0.72], 0.0),
    ([0.8, 0.22, 0.8, 0.72], 0.0),
    ([0.06, 0.06, 0.2, 0.22], 0.5),
    ([0.94, 0.06, 0.8, 0.22], 0.5),
    ([0.06, 0.93, 0.2, 0.72], 0.5),
    ([0.94, 0.93, 0.8, 0.72], 0.5),
    // A door.
    ([0.27, 0.36, 0.27, 0.72], 0.15),
    ([0.38, 0.36, 0.38, 0.72], 0.15),
    ([0.27, 0.36, 0.38, 0.36], 0.15),
    ([0.36, 0.55, 0.37, 0.55], 0.2),
    // A window with its cross and sill.
    ([0.47, 0.3, 0.62, 0.3], 0.1),
    ([0.47, 0.52, 0.62, 0.52], 0.1),
    ([0.47, 0.3, 0.47, 0.52], 0.1),
    ([0.62, 0.3, 0.62, 0.52], 0.1),
    ([0.545, 0.3, 0.545, 0.52], 0.1),
    ([0.47, 0.41, 0.62, 0.41], 0.1),
    ([0.455, 0.535, 0.635, 0.535], 0.25),
    // Shelves with books.
    ([0.66, 0.36, 0.77, 0.36], 0.35),
    ([0.66, 0.5, 0.77, 0.5], 0.35),
    ([0.67, 0.29, 0.67, 0.36], 0.4),
    ([0.685, 0.28, 0.685, 0.36], 0.4),
    ([0.7, 0.3, 0.7, 0.36], 0.4),
    ([0.72, 0.29, 0.735, 0.36], 0.4),
    ([0.69, 0.44, 0.69, 0.5], 0.4),
    ([0.705, 0.43, 0.705, 0.5], 0.4),
    ([0.75, 0.42, 0.75, 0.5], 0.4),
    // A table in front.
    ([0.36, 0.76, 0.66, 0.76], 0.9),
    ([0.32, 0.84, 0.7, 0.84], 1.0),
    ([0.36, 0.76, 0.32, 0.84], 0.95),
    ([0.66, 0.76, 0.7, 0.84], 0.95),
    ([0.34, 0.84, 0.34, 0.95], 1.0),
    ([0.68, 0.84, 0.68, 0.95], 1.0),
];

/// A room drawn in lines, for a projector with no scan: something to come apart until the
/// person scans their own.
fn drawn_room((w, h): (u32, u32), most: usize, seed: u64) -> Vec<Point> {
    let (fw, fh) = (w as f32, h as f32);
    let mut rng = Rng::new(seed);
    let length = |l: &[f32; 4]| ((l[2] - l[0]) * fw).hypot((l[3] - l[1]) * fh);
    let total: f32 = DRAWN.iter().map(|(l, _)| length(l)).sum();
    let lines = most * 9 / 10;
    let mut out = Vec::with_capacity(most);
    for (line, near) in DRAWN {
        // Two dots a pixel are a solid line already.
        let count = (lines as f32 * length(line) / total.max(1.0)).min(length(line) * 2.0) as usize;
        for i in 0..count {
            let t = (i as f32 + rng.unit() as f32) / count as f32;
            let mut off = || (rng.unit() as f32 + rng.unit() as f32 - 1.0) * 1.1;
            let home = [
                (line[0] + (line[2] - line[0]) * t) * fw + off(),
                (line[1] + (line[3] - line[1]) * t) * fh + off(),
            ];
            let rgb = lifted([0.3 + near * 0.6; 3], [0.5; 3]);
            out.push(made(home, rgb, *near, (w, h)));
        }
    }
    for _ in 0..(most / 14).min(out.len() / 3) {
        let home = [
            fw * rng.range(0.06, 0.94) as f32,
            fh * rng.range(0.07, 0.93) as f32,
        ];
        out.push(Point {
            lum: 0.3,
            ..made(home, lifted([0.35; 3], [0.5; 3]), 0.3, (w, h))
        });
    }
    out.truncate(most);
    finish(&mut out, seed);
    out
}
