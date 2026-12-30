//! What a scan should have found in a drawn [`Room`], and how far what it found is from that.
//!
//! Everything is measured in camera pixels, where the finder works. The outlines a scan gives
//! are in projector pixels, so each is carried back through the plane of the face it stands for:
//! an outline that hugs a side in the photo but was carried to the projector wrongly is off here
//! too, as it would be on the wall.

use super::room::{Eye, Face, Hit, Room};
use super::Scanned;
use crate::features::{point_in_polygon, polygon_area};
use crate::testroom::{add, dot, sub};
use lumap_core::geom::Vec2;
use std::fmt;

/// What makes a side visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Paint: a change of colour on one flat face.
    Color,
    /// The thing ends there, and what is behind it begins.
    Depth,
    /// Two faces of one thing meet.
    Crease,
}

/// A side of a face that a scan could find.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// From this corner of the face to the next.
    pub from: usize,
    /// What makes it visible.
    pub kind: Kind,
    /// Places along the middle four fifths of it, in camera pixels.
    pub places: Vec<Vec2>,
}

/// A face that a scan could find.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    /// Its number in the room.
    pub face: usize,
    /// Its corners, in camera pixels.
    pub corners: [Vec2; 4],
    /// Its sides in plain sight and in the projector's light.
    pub sides: Vec<Side>,
}

/// The least part of the camera's picture a face must fill to be asked for: twice what the
/// finder leaves out as too small.
const LEAST_AREA: f64 = 0.004;
/// The least it must be across, in camera pixels.
const LEAST_ACROSS: f64 = 5.0;
/// Places looked at along a side.
const PLACES: u32 = 17;
/// An outline stands for a face when what they share is this much of what they fill together.
const SAME: f64 = 0.5;
/// A side found further than this from every real edge, in camera pixels, is false.
const FALSE_AT: f64 = 5.0;
/// How far off a reading of the map may be, in projector pixels, before it is wrong.
const MISREAD: f64 = 2.0;

/// The camera pixel a little further in than `p`, towards `middle`.
fn inward(p: Vec2, middle: Vec2, by: f64) -> Vec2 {
    let d = middle - p;
    p + d.scale(by / d.length().max(1e-9))
}

/// `n` places from `lo` to `hi` (0 to 1) along the side of `face` that starts at corner `from`,
/// in camera pixels.
fn along(eye: &Eye, face: &Face, from: usize, (lo, hi): (f64, f64), n: u32) -> Vec<Vec2> {
    let c = face.corners();
    let (a, b) = (c[from], c[(from + 1) % 4]);
    (0..n)
        .filter_map(|k| {
            let t = lo + (hi - lo) * f64::from(k) / f64::from(n - 1);
            eye.pixel(add(a, sub(b, a), t))
        })
        .collect()
}

fn on_camera(room: &Room, face: &Face) -> Option<[Vec2; 4]> {
    let mut out = [Vec2::ZERO; 4];
    for (o, c) in out.iter_mut().zip(face.corners()) {
        *o = room.camera.pixel(c)?;
    }
    Some(out)
}

fn middle(points: &[Vec2]) -> Vec2 {
    points
        .iter()
        .fold(Vec2::ZERO, |sum, &p| sum + p)
        .scale(1.0 / points.len().max(1) as f64)
}

/// The faces and sides a scan of `room` should find: large enough, in the camera's sight and in
/// the projector's light. The wall itself is not asked for: it has no sides in view.
#[must_use]
pub fn wanted(room: &Room) -> Vec<Wanted> {
    // Of a wide picture: a phone standing upright sees more wall above and below, and the same
    // things are asked of it.
    let [_, _, wide, high] = room.camera.view().map(f64::from);
    let picture = wide * high.min(wide * 9.0 / 16.0);
    let mut out = Vec::new();
    for (i, face) in room.faces.iter().enumerate().skip(1) {
        let Some(corners) = on_camera(room, face) else {
            continue;
        };
        let area = polygon_area(&corners);
        let longest = (0..4)
            .map(|k| corners[k].distance(corners[(k + 1) % 4]))
            .fold(0.0, f64::max);
        if area < LEAST_AREA * picture || area < LEAST_ACROSS * longest {
            continue;
        }
        let centre = middle(&corners);
        let sides: Vec<Side> = (0..4)
            .filter_map(|from| {
                let places = along(&room.camera, face, from, (0.1, 0.9), PLACES);
                let plain = places
                    .iter()
                    .filter(|&&p| {
                        room.camera.holds(p, 3.0)
                            && room
                                .seen(inward(p, centre, 1.0))
                                .is_some_and(|h| h.face == i && room.lit(&h).is_some())
                    })
                    .count();
                (plain + 2 >= places.len() && places.len() == PLACES as usize).then(|| Side {
                    from,
                    kind: kind(
                        room,
                        face,
                        inward(places[PLACES as usize / 2], centre, -1.5),
                    ),
                    places,
                })
            })
            .collect();
        if !sides.is_empty() {
            out.push(Wanted {
                face: i,
                corners,
                sides,
            });
        }
    }
    out
}

/// What lies just outside a side, at the camera pixel `outside`, says what kind it is.
fn kind(room: &Room, face: &Face, outside: Vec2) -> Kind {
    let faces = room.faces.iter().filter(|f| f.thing == face.thing).count();
    let next = room.seen(outside).map(|h| room.faces[h.face].thing);
    if faces == 1 {
        Kind::Color
    } else if next == Some(face.thing) {
        Kind::Crease
    } else {
        Kind::Depth
    }
}

/// Every edge of a thing the camera can see, in short pieces.
fn edges(room: &Room) -> Vec<[Vec2; 2]> {
    let mut out = Vec::new();
    for (i, face) in room.faces.iter().enumerate().skip(1) {
        let Some(corners) = on_camera(room, face) else {
            continue;
        };
        let centre = middle(&corners);
        for from in 0..4 {
            let places = along(&room.camera, face, from, (0.0, 1.0), 33);
            for pair in places.windows(2) {
                let half = pair[0].lerp(pair[1], 0.5);
                let seen = room.seen(inward(half, centre, 0.7));
                if seen.is_some_and(|h| h.face == i) {
                    out.push([pair[0], pair[1]]);
                }
            }
        }
    }
    out
}

/// Where the projector's pixel `p` lands on the 3D plane of `face`, in metres.
#[must_use]
pub fn carry_3d(room: &Room, face: &Face, p: Vec2) -> Option<[f64; 3]> {
    let (from, dir) = (room.projector.at, room.projector.ray(p));
    let t = face.reach(from, dir)?;
    Some(add(from, dir, t))
}

/// Area error (`%`) and max outward spill (`mm`) of `outline` projected onto `face`'s 3D plane.
fn size_and_spill(room: &Room, face: &Face, outline: &[Vec2]) -> Option<(f64, f64)> {
    let w = dot(face.across, face.across).sqrt();
    let h = dot(face.up, face.up).sqrt();
    if w <= 1e-6 || h <= 1e-6 {
        return None;
    }
    let uvs: Option<Vec<Vec2>> = outline
        .iter()
        .map(|&p| {
            let at = carry_3d(room, face, p)?;
            let d = sub(at, face.corner);
            Some(Vec2::new(dot(d, face.across) / w, dot(d, face.up) / h))
        })
        .collect();
    let uvs = uvs?;
    let true_area = w * h;
    let found_area = polygon_area(&uvs);
    let size_err_pct = 100.0 * (found_area - true_area).abs() / true_area.max(1e-9);
    let spill_m = uvs
        .iter()
        .map(|p| {
            let dx = (-p.x).max(0.0).max(p.x - w);
            let dy = (-p.y).max(0.0).max(p.y - h);
            dx.hypot(dy)
        })
        .fold(0.0, f64::max);
    Some((size_err_pct, spill_m * 1000.0))
}

/// Where the projector's pixel `p` lands on the plane of `face`, as the camera sees it.
fn carry(room: &Room, face: &Face, p: Vec2) -> Option<Vec2> {
    room.camera.pixel(carry_3d(room, face, p)?)
}

fn to_piece(p: Vec2, [a, b]: [Vec2; 2]) -> f64 {
    let d = b - a;
    let t = (p - a).dot(d) / d.dot(d).max(1e-12);
    p.distance(a.lerp(b, t.clamp(0.0, 1.0)))
}

fn nearest(p: Vec2, pieces: &[[Vec2; 2]]) -> f64 {
    pieces
        .iter()
        .map(|&e| to_piece(p, e))
        .fold(f64::MAX, f64::min)
}

/// The sides of `outline` (projector pixels) on the plane of `face`, each in pieces short enough
/// to follow the lens's bend.
fn carried(room: &Room, face: &Face, outline: &[Vec2]) -> Option<Vec<Vec<[Vec2; 2]>>> {
    (0..outline.len())
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let places: Option<Vec<Vec2>> = (0..=10)
                .map(|k| carry(room, face, a.lerp(b, f64::from(k) / 10.0)))
                .collect();
            Some(places?.windows(2).map(|w| [w[0], w[1]]).collect())
        })
        .collect()
}

/// What two outlines share, over what they fill together.
fn shared(a: &[Vec2], b: &[Vec2]) -> f64 {
    let (mut lo, mut hi) = (a[0], a[0]);
    for p in a.iter().chain(b) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let (mut both, mut either) = (0u32, 0u32);
    for k in 0..900u32 {
        let p = Vec2::new(
            lo.x + (hi.x - lo.x) * (f64::from(k % 30) + 0.5) / 30.0,
            lo.y + (hi.y - lo.y) * (f64::from(k / 30) + 0.5) / 30.0,
        );
        let (one, two) = (point_in_polygon(p, a), point_in_polygon(p, b));
        both += u32::from(one && two);
        either += u32::from(one || two);
    }
    f64::from(both) / f64::from(either.max(1))
}

/// What an outline is held against to tell which face it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    /// The whole face, the part behind other things too.
    Whole,
    /// The part the camera sees in the projector's light, which is all a scan can know of.
    InSight,
}

/// What the outline `on` (camera pixels) shares with the part of face `number` that is in sight
/// and in the light, over what they fill together.
fn shared_in_sight(room: &Room, number: usize, corners: &[Vec2], on: &[Vec2]) -> f64 {
    const ACROSS: u32 = 40;
    let (mut lo, mut hi) = (on[0], on[0]);
    for p in corners.iter().chain(on) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let step = (hi - lo).scale(1.0 / f64::from(ACROSS));
    let (mut both, mut either) = (0u32, 0u32);
    for k in 0..ACROSS * ACROSS {
        let p = lo
            + Vec2::new(
                step.x * (f64::from(k % ACROSS) + 0.5),
                step.y * (f64::from(k / ACROSS) + 0.5),
            );
        let there = point_in_polygon(p, corners)
            && room
                .seen(p)
                .is_some_and(|h| h.face == number && room.lit(&h).is_some());
        let outlined = point_in_polygon(p, on);
        both += u32::from(there && outlined);
        either += u32::from(there || outlined);
    }
    f64::from(both) / f64::from(either.max(1))
}

/// How many of the faces to find the first `many` outlines stand for, and how many of those
/// outlines stand for none.
#[must_use]
pub fn first(room: &Room, scanned: &Scanned, many: usize, against: Against) -> (usize, usize) {
    let outlines = &scanned.outlines[..scanned.outlines.len().min(many)];
    let stands = matched(room, &wanted(room), outlines, against);
    let found = stands.iter().flatten().count();
    (found, outlines.len() - found)
}

/// Which outline stands for which wanted face, the best pairs first, each used once.
fn matched(
    room: &Room,
    wanted: &[Wanted],
    outlines: &[Vec<Vec2>],
    against: Against,
) -> Vec<Option<usize>> {
    let mut pairs = Vec::new();
    for (w, want) in wanted.iter().enumerate() {
        for (o, outline) in outlines.iter().enumerate().filter(|o| o.1.len() >= 3) {
            let face = &room.faces[want.face];
            let on: Option<Vec<Vec2>> = outline.iter().map(|&p| carry(room, face, p)).collect();
            if let Some(on) = on {
                let share = match against {
                    Against::Whole => shared(&want.corners, &on),
                    Against::InSight => shared_in_sight(room, want.face, &want.corners, &on),
                };
                if share >= SAME {
                    pairs.push((share, w, o));
                }
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut out = vec![None; wanted.len()];
    for (_, w, o) in pairs {
        if out[w].is_none() && !out.contains(&Some(o)) {
            out[w] = Some(o);
        }
    }
    out
}

/// What a number of rooms came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    /// Rooms scanned.
    pub rooms: usize,
    /// Numbers that made no room a camera could make sense of.
    pub impossible: usize,
    /// Faces there were to find.
    pub faces: usize,
    /// Faces an outline stands for.
    pub faces_found: usize,
    /// Every side there was to find: its kind, and how far off the outline is at the worst place
    /// along it, in camera pixels. `None` where no outline stands for its face.
    pub sides: Vec<(Kind, Option<f64>)>,
    /// How far each corner between two such sides is from the nearest one of the outline.
    pub corners: Vec<f64>,
    /// Absolute area error of each matched outline against its true face, in per cent.
    pub size_errors_pct: Vec<f64>,
    /// Maximum outward spill of each matched outline past its true face edge, in millimetres.
    pub spill_mm: Vec<f64>,
    /// Outlines found.
    pub outlines: usize,
    /// Outlines that stand for no face asked for, or for one that has a better outline.
    pub spare: usize,
    /// Their sides that lie along no edge in the room, nor along the end of the picture.
    pub false_sides: usize,
    /// Places of the photo looked at that the projector really lights.
    pub lit: usize,
    /// Those the map has a reading for.
    pub read: usize,
    /// Readings that are wrong, in the light or out of it.
    pub misread: usize,
}

impl Table {
    /// Adds what `scanned` found in `room`, held against the whole of every face.
    pub fn add(&mut self, room: &Room, scanned: &Scanned) {
        self.add_against(room, scanned, Against::Whole);
    }

    /// Adds what `scanned` found in `room`.
    pub fn add_against(&mut self, room: &Room, scanned: &Scanned, against: Against) {
        let wanted = wanted(room);
        let outlines = &scanned.outlines;
        let stands = matched(room, &wanted, outlines, against);
        self.rooms += 1;
        self.faces += wanted.len();
        self.outlines += outlines.len();
        for (want, stand) in wanted.iter().zip(&stands) {
            let outline = stand.map(|o| &outlines[o]);
            let on = outline.and_then(|o| carried(room, &room.faces[want.face], o));
            self.faces_found += usize::from(on.is_some());
            let pieces: Option<Vec<[Vec2; 2]>> = on.map(|sides| sides.concat());
            for side in &want.sides {
                let off = pieces.as_ref().map(|pieces| {
                    side.places
                        .iter()
                        .map(|&p| nearest(p, pieces))
                        .fold(0.0, f64::max)
                });
                self.sides.push((side.kind, off));
            }
            let Some(outline) = outline else { continue };
            if let Some((err_pct, spill)) = size_and_spill(room, &room.faces[want.face], outline) {
                self.size_errors_pct.push(err_pct);
                self.spill_mm.push(spill);
            }
            for side in &want.sides {
                let before = (side.from + 3) % 4;
                if !want.sides.iter().any(|s| s.from == before) {
                    continue;
                }
                let off = outline
                    .iter()
                    .filter_map(|&p| carry(room, &room.faces[want.face], p))
                    .map(|p| p.distance(want.corners[side.from]))
                    .fold(f64::MAX, f64::min);
                self.corners.push(off);
            }
        }
        let real = edges(room);
        for (_, outline) in outlines
            .iter()
            .enumerate()
            .filter(|(o, _)| !stands.contains(&Some(*o)))
        {
            self.spare += 1;
            self.false_sides += false_sides(room, outline, &real);
        }
        self.add_map(room, scanned);
    }

    /// Adds the rooms of `other`.
    pub fn join(&mut self, other: Self) {
        self.rooms += other.rooms;
        self.impossible += other.impossible;
        self.faces += other.faces;
        self.faces_found += other.faces_found;
        self.sides.extend(other.sides);
        self.corners.extend(other.corners);
        self.size_errors_pct.extend(other.size_errors_pct);
        self.spill_mm.extend(other.spill_mm);
        self.outlines += other.outlines;
        self.spare += other.spare;
        self.false_sides += other.false_sides;
        self.lit += other.lit;
        self.read += other.read;
        self.misread += other.misread;
    }

    /// Compares the map with where the light really came from, at every third pixel each way.
    fn add_map(&mut self, room: &Room, scanned: &Scanned) {
        let (w, h) = room.camera.size;
        for y in (1..h).step_by(3) {
            for x in (1..w).step_by(3) {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let truth = room.seen(p).and_then(|hit: Hit| room.lit(&hit));
                let read = scanned.map.get(x, y);
                self.lit += usize::from(truth.is_some());
                self.read += usize::from(truth.is_some() && read.is_some());
                self.misread += usize::from(
                    read.is_some_and(|r| truth.is_none_or(|t| r.distance(t) > MISREAD)),
                );
            }
        }
    }

    /// The share of the sides to find, of one `kind` or of all, that were found within `px`.
    #[must_use]
    pub fn within(&self, px: f64, kind: Option<Kind>) -> f64 {
        let of = |s: &&(Kind, Option<f64>)| kind.is_none_or(|k| k == s.0);
        let all = self.sides.iter().filter(of).count();
        let good = self
            .sides
            .iter()
            .filter(of)
            .filter(|s| s.1.is_some_and(|off| off <= px))
            .count();
        share(good, all)
    }
}

/// How many sides of an outline that stands for no face lie along nothing real.
fn false_sides(room: &Room, outline: &[Vec2], real: &[[Vec2; 2]]) -> usize {
    // On the plane of what the projector's light hits in its middle.
    let hit = room.hit(room.projector.at, room.projector.ray(middle(outline)));
    let face = &room.faces[hit.map_or(0, |h| h.face)];
    let Some(sides) = carried(room, face, outline) else {
        return outline.len();
    };
    let (w, h) = room.projector.size;
    let near = f64::from(w) * 0.01;
    sides
        .iter()
        .enumerate()
        .filter(|(i, side)| {
            let ends = [outline[*i], outline[(i + 1) % outline.len()]];
            // The end of the projector's picture, or of the camera's, is no thing and no mistake.
            let rim = ends.iter().all(|p| p.x <= near)
                || ends.iter().all(|p| p.y <= near)
                || ends.iter().all(|p| p.x >= f64::from(w) - near)
                || ends.iter().all(|p| p.y >= f64::from(h) - near)
                || side.iter().all(|s| !room.camera.holds(s[0], 3.0));
            !rim && side[1..].iter().any(|s| nearest(s[0], real) > FALSE_AT)
        })
        .count()
}

pub(super) fn share(part: usize, all: usize) -> f64 {
    100.0 * part as f64 / all.max(1) as f64
}

/// The value `part` of the way through `values` when they are in order.
pub(super) fn through(values: impl Iterator<Item = f64>, part: f64) -> Option<f64> {
    let mut v: Vec<f64> = values.collect();
    v.sort_unstable_by(f64::total_cmp);
    let last = v.len().checked_sub(1)?;
    v.get((last as f64 * part).round() as usize).copied()
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rooms = self.rooms.max(1) as f64;
        writeln!(
            f,
            "{} rooms, {} faces and {} sides to find{}",
            self.rooms,
            self.faces,
            self.sides.len(),
            match self.impossible {
                0 => String::new(),
                n => format!(" ({n} numbers made no possible room)"),
            }
        )?;
        let faces = share(self.faces_found, self.faces);
        writeln!(f, "{:<28}{faces:6.1} %", "faces found")?;
        let [one, two, five] = ["1 px", "2 px", "5 px"];
        writeln!(
            f,
            "{:<20}{one:>8} {two:>8} {five:>8} of the camera",
            "sides found within"
        )?;
        for (name, kind) in [
            ("all", None),
            ("colour", Some(Kind::Color)),
            ("depth", Some(Kind::Depth)),
            ("crease", Some(Kind::Crease)),
        ] {
            let n = self
                .sides
                .iter()
                .filter(|s| kind.is_none_or(|k| k == s.0))
                .count();
            let [one, two, five] = [1.0, 2.0, 5.0].map(|px| self.within(px, kind));
            writeln!(f, "- {name:<18}{one:8.1} {two:8.1} {five:8.1} % of {n}")?;
        }
        let mut row = |name: &str, values: Vec<f64>| {
            let show = |part| {
                through(values.iter().copied(), part).map_or("-".into(), |v| format!("{v:.2}"))
            };
            let (half, tenth) = (show(0.5), show(0.9));
            writeln!(
                f,
                "{name:<26}{half:>8} px in the middle, {tenth} px at the worst tenth"
            )
        };
        row(
            "side error, faces found",
            self.sides.iter().filter_map(|s| s.1).collect(),
        )?;
        row("corner error, faces found", self.corners.clone())?;
        if !self.size_errors_pct.is_empty() {
            let show = |vals: &[f64], part: f64| {
                through(vals.iter().copied(), part).map_or("-".into(), |v| format!("{v:.1}"))
            };
            writeln!(
                f,
                "{:<26}{:>8} % in the middle, {} % at the worst tenth",
                "size error, faces found",
                show(&self.size_errors_pct, 0.5),
                show(&self.size_errors_pct, 0.9)
            )?;
            writeln!(
                f,
                "{:<26}{:>8} mm in the middle, {} mm at the worst tenth",
                "spill width, faces found",
                show(&self.spill_mm, 0.5),
                show(&self.spill_mm, 0.9)
            )?;
        }
        for (name, count) in [
            ("outlines a room", self.outlines),
            ("- that stand for no face", self.spare),
            ("false sides a room", self.false_sides),
        ] {
            writeln!(f, "{name:<28}{:6.1}", count as f64 / rooms)?;
        }
        let (read, wrong) = (share(self.read, self.lit), share(self.misread, self.read));
        writeln!(f, "{:<28}{read:6.1} %", "lit places the map reads")?;
        write!(f, "{:<28}{wrong:6.1} %", "readings over 2 px wrong")
    }
}
