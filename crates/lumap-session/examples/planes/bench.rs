//! The planes of drawn rooms, found against known: how many of those that a scan can tell
//! apart, how many that are not there, and how far off corners and crossings are.

use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::facets::{segment_with_planes, Borrowed, FacetSettings, Planes};
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode};
use lumap_vision::lens::{fit_from_scan_with_photo, LensDistortion};
use lumap_vision::scan_bench::{score, Camera, Face, Room, Shoot, Sizes};
use lumap_vision::{Gray, Rgba};
use std::collections::BTreeMap;
use std::time::Instant;

pub struct Asked {
    pub rooms: u64,
    pub first: u64,
    pub small: bool,
    pub clean: bool,
}

/// A plane is asked for when it moves the light at least this far off the wall, in projector
/// pixels: less cannot be seen.
const APART: f64 = 2.0;
/// The least share of the photo that must be on it.
const LEAST: f64 = 0.002;
/// What a found face and a drawn one must share, over what they fill together.
const SAME: f64 = 0.5;
const NONE: u32 = u32::MAX;

/// What one way of looking found, face by face.
struct Found<'a> {
    /// The face of every camera pixel that was read, or [`NONE`].
    of: Vec<u32>,
    faces: usize,
    /// Where face `n` puts a place of the photo in the projector's picture.
    carry: Box<dyn Fn(usize, Vec2) -> Option<Vec2> + 'a>,
}

#[derive(Default)]
struct Score {
    asked: usize,
    found: usize,
    spare: usize,
    corners: Vec<f64>,
}

impl std::fmt::Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} of {} planes, {} not there, corners {}",
            self.found,
            self.asked,
            self.spare,
            spread(&self.corners)
        )
    }
}

/// The middle one and the worst tenth's best.
fn spread(v: &[f64]) -> String {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => "-".into(),
        n => format!("{:.2} px (nine in ten {:.2})", v[n / 2], v[n * 9 / 10]),
    }
}

/// The scan of a room: its white photo and its map, by the calls `scan_bench::scan` makes.
fn scan(shoot: &Shoot<'_>) -> (Rgba, Correspondence) {
    let (cam, proj) = (shoot.room.camera.size, shoot.room.projector.size);
    let code = GrayCode::new(proj.0, proj.1);
    let mut decoder = Decoder::new(&code, cam.0, cam.1);
    let mut color = Rgba::default();
    for (i, frame) in code.frames().iter().enumerate() {
        let picture = code.render(frame);
        if i == 0 {
            color = shoot.color(&picture, 0);
            decoder.add(0, &Gray::from_rgba(&color));
        } else {
            decoder.add(i, &shoot.grey(&picture, i as u64));
        }
    }
    let mut map = decoder.finish(&DecodeSettings::default()).correspondence;
    map.median_filter();
    (color, map)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(p, q)| p * q).sum()
}

fn on_one_plane(a: &Face, b: &Face) -> bool {
    let apart: [f64; 3] = std::array::from_fn(|i| b.corner[i] - a.corner[i]);
    dot(a.normal, b.normal).abs() > 1.0 - 1e-9 && dot(apart, a.normal).abs() < 1e-3
}

/// What is true of a room, for every camera pixel.
struct Truth {
    /// The first face on the same plane as what the pixel sees lit, or [`NONE`].
    plane: Vec<u32>,
    /// The planes a scan can tell apart, by their first face.
    asked: Vec<usize>,
}

impl Truth {
    fn new(room: &Room, map: &Correspondence) -> Self {
        let (w, h) = room.camera.size;
        let first: Vec<usize> = room
            .faces
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let same = room.faces.iter().position(|g| on_one_plane(g, f));
                same.unwrap_or(i)
            })
            .collect();
        let mut plane = vec![NONE; (w * h) as usize];
        let mut away: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        let mut read: BTreeMap<usize, usize> = BTreeMap::new();
        for i in 0..w * h {
            let c = middle(i, w);
            let Some(hit) = room.seen(c) else { continue };
            let Some(lit) = room.lit(&hit) else { continue };
            let p = first[hit.face];
            plane[i as usize] = p as u32;
            *read.entry(p).or_default() += usize::from(map.get(i % w, i / w).is_some());
            // Where the light would be if the pixel saw the wall there.
            let ray = room.camera.ray(c);
            let wall = room.faces[0].reach(room.camera.at, ray).and_then(|t| {
                let at = std::array::from_fn(|k| room.camera.at[k] + ray[k] * t);
                room.projector.pixel(at)
            });
            let off = wall.map_or(f64::INFINITY, |q| q.distance(lit));
            away.entry(p).or_default().push(off);
        }
        let asked = away
            .into_iter()
            .filter(|(p, off)| {
                let seen = off.len();
                let mut off = off.clone();
                off.sort_by(f64::total_cmp);
                let large = seen as f64 >= LEAST * f64::from(w) * f64::from(h);
                let told = *p == 0 || off[seen / 2] >= APART;
                // One the scan could not read is no fault of the planes.
                large && told && read[p] * 10 >= seen * 3
            })
            .map(|(p, _)| p)
            .collect();
        Self { plane, asked }
    }
}

fn middle(i: u32, w: u32) -> Vec2 {
    Vec2::new(f64::from(i % w) + 0.5, f64::from(i / w) + 0.5)
}

fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut odd = false;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}

/// Gives every read pixel to the smallest outline round it that `takes` it.
fn painted(
    map: &Correspondence,
    outlines: &[&[Vec2]],
    takes: impl Fn(usize, u32, u32) -> bool,
) -> Vec<u32> {
    let mut of = vec![NONE; map.proj.len()];
    let mut order: Vec<usize> = (0..outlines.len()).collect();
    let area = |n: &usize| lumap_vision::features::polygon_area(outlines[*n]);
    order.sort_by(|a, b| area(b).total_cmp(&area(a)));
    for n in order {
        for i in 0..map.cam_w * map.cam_h {
            let (x, y) = (i % map.cam_w, i / map.cam_w);
            let here = map.get(x, y).is_some() && takes(n, x, y);
            if here && inside(middle(i, map.cam_w), outlines[n]) {
                of[i as usize] = n as u32;
            }
        }
    }
    of
}

/// Which found face stands for which asked plane, and what is wrong with it.
fn judge(room: &Room, map: &Correspondence, truth: &Truth, found: &Found<'_>, sum: &mut Score) {
    let mut both: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    let mut drawn: BTreeMap<u32, usize> = BTreeMap::new();
    let mut held = vec![0_usize; found.faces];
    for (i, (&p, &f)) in truth.plane.iter().zip(&found.of).enumerate() {
        if !map.proj[i][0].is_finite() {
            continue;
        }
        if p != NONE {
            *drawn.entry(p).or_default() += 1;
        }
        if f != NONE {
            held[f as usize] += 1;
            if p != NONE {
                *both.entry((p, f)).or_default() += 1;
            }
        }
    }
    let mut pairs: Vec<(f64, u32, u32)> = both
        .iter()
        .map(|(&(p, f), &n)| {
            let all = drawn[&p] + held[f as usize] - n;
            (n as f64 / all as f64, p, f)
        })
        .filter(|p| p.0 >= SAME)
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut of_plane: BTreeMap<u32, u32> = BTreeMap::new();
    for (_, p, f) in pairs {
        if !of_plane.contains_key(&p) && !of_plane.values().any(|v| *v == f) {
            of_plane.insert(p, f);
        }
    }
    sum.asked += truth.asked.len();
    for &p in &truth.asked {
        let Some(&f) = of_plane.get(&(p as u32)) else {
            continue;
        };
        sum.found += 1;
        if p == 0 {
            continue;
        }
        for c in room.faces[p].corners() {
            let (Some(photo), Some(lit)) = (room.camera.pixel(c), room.projector.pixel(c)) else {
                continue;
            };
            if room.camera.holds(photo, 0.0) {
                let put = (found.carry)(f as usize, photo);
                sum.corners
                    .push(put.map_or(f64::INFINITY, |q| q.distance(lit)));
            }
        }
    }
    // A face that stands for nothing is false, unless it lies whole on a drawn plane that was
    // only too small or too near the wall to be asked for.
    for f in 0..found.faces as u32 {
        if held[f as usize] == 0 || of_plane.values().any(|v| *v == f) {
            continue;
        }
        let most = both
            .iter()
            .filter(|(k, _)| k.1 == f)
            .max_by_key(|(_, n)| **n)
            .map_or((NONE, 0), |(k, n)| (k.0, *n));
        let pure = most.1 * 5 >= held[f as usize] * 4;
        sum.spare += usize::from(!pure || truth.asked.contains(&(most.0 as usize)));
    }
}

/// How far the crossings of the found planes are from the drawn creases, in camera pixels.
/// Also how many creases there are.
fn creases(room: &Room, truth: &Truth, planes: &Planes) -> (Vec<f64>, usize) {
    let w = room.camera.size.0;
    let plane_at = |p: usize| {
        let mut count = vec![0_usize; planes.flat.len()];
        for (i, _) in truth.plane.iter().enumerate().filter(|t| *t.1 == p as u32) {
            if let Some(n) = planes.at(i as u32 % w, i as u32 / w) {
                count[n] += 1;
            }
        }
        (0..count.len()).max_by_key(|n| (count[*n], std::cmp::Reverse(*n)))
    };
    let (mut off, mut all) = (Vec::new(), 0);
    for (k, &a) in truth.asked.iter().enumerate() {
        for &b in &truth.asked[k + 1..] {
            let (f, g) = (&room.faces[a], &room.faces[b]);
            if f.thing != g.thing {
                continue;
            }
            let near =
                |p: [f64; 3], q: [f64; 3]| p.iter().zip(q).all(|(u, v)| (u - v).abs() < 1e-9);
            let ends: Vec<Vec2> = f
                .corners()
                .into_iter()
                .filter(|c| g.corners().iter().any(|d| near(*c, *d)))
                .filter_map(|c| room.camera.pixel(c))
                .filter(|c| room.camera.holds(*c, 0.0))
                .collect();
            if ends.len() != 2 {
                continue;
            }
            all += 1;
            let (Some(m), Some(n)) = (plane_at(a), plane_at(b)) else {
                continue;
            };
            let pair = [m.min(n), m.max(n)];
            if let Some(c) = planes.crossings.iter().find(|c| c.planes == pair) {
                let run = (c.ends[1] - c.ends[0]) * (1.0 / c.ends[0].distance(c.ends[1]).max(1e-9));
                off.extend(ends.iter().map(|e| (*e - c.ends[0]).cross(run).abs()));
            }
        }
    }
    (off, all)
}

/// Every painted panel made unread, and asked for: how far off its corners are put. Also how
/// many came with the wrong story of where the plane is from.
fn borrowed(room: &Room, map: &Correspondence, lens: Option<&LensDistortion>) -> (Vec<f64>, usize) {
    let mut dark = map.clone();
    let mut panels = Vec::new();
    for want in score::wanted(room) {
        let thing = room.faces[want.face].thing;
        if room.faces.iter().filter(|f| f.thing == thing).count() == 1 {
            for i in 0..map.cam_w * map.cam_h {
                if inside(middle(i, map.cam_w), &want.corners) {
                    dark.proj[i as usize] = [f32::NAN; 2];
                }
            }
            panels.push(want);
        }
    }
    if panels.is_empty() {
        return (Vec::new(), 0);
    }
    let Some(planes) = Planes::find(&dark, lens, None) else {
        return (vec![f64::INFINITY; panels.len() * 4], panels.len());
    };
    let (mut off, mut wrong) = (Vec::new(), 0);
    for want in panels {
        let carried = planes.carries(&want.corners);
        wrong += usize::from(carried.as_ref().is_none_or(|c| c.from != Borrowed::Around));
        for (k, c) in room.faces[want.face].corners().into_iter().enumerate() {
            let put = carried.as_ref().map(|f| f.lit[k]);
            let miss = put.zip(room.projector.pixel(c)).map(|(p, q)| p.distance(q));
            off.push(miss.unwrap_or(f64::INFINITY));
        }
    }
    (off, wrong)
}

pub fn run(asked: &Asked) {
    let sizes = if asked.small {
        Sizes::SMALL
    } else {
        Sizes::FULL
    };
    let (mut before, mut after) = (Score::default(), Score::default());
    let (mut crossings, mut drawn) = (Vec::new(), 0);
    let (mut dark, mut wrong) = (Vec::new(), 0);
    let mut times = Vec::new();
    for seed in asked.first..asked.first + asked.rooms {
        let Some((room, camera)) = Room::random(seed, sizes) else {
            println!("room {seed}: could not be drawn");
            continue;
        };
        let shoot = Shoot::new(&room, if asked.clean { Camera::PERFECT } else { camera });
        let (color, map) = scan(&shoot);
        let truth = Truth::new(&room, &map);
        let fit = fit_from_scan_with_photo(&map, Some(&Gray::from_rgba(&color)));
        let lens = fit.map(|f| f.lens).filter(|l| !l.is_identity());
        let rule = fit.and_then(|f| f.rule);

        let settings = FacetSettings {
            min_area: f64::from(color.width) * f64::from(color.height) * LEAST,
            ..FacetSettings::default()
        };
        let mut patches = segment_with_planes(&color, Some(&map.proj), &settings);
        patches.retain(|p| p.plane.is_some());
        let outlines: Vec<&[Vec2]> = patches.iter().map(|p| &p.facet.outline[..]).collect();
        let old = Found {
            of: painted(&map, &outlines, |_, _, _| true),
            faces: patches.len(),
            carry: Box::new(|n, c| {
                let m = lumap_core::geom::Mat3(patches[n].plane?.map);
                m.apply(c)
            }),
        };
        let mut was = Score::default();
        judge(&room, &map, &truth, &old, &mut was);

        let started = Instant::now();
        let planes = Planes::find(&map, lens.as_ref(), rule);
        let took = started.elapsed().as_secs_f64();
        times.push(took);
        let mut is = Score::default();
        let (mut off, mut lines) = (Vec::new(), 0);
        if let Some(planes) = &planes {
            let outlines: Vec<&[Vec2]> = planes.faces.iter().map(|f| &f.outline[..]).collect();
            let new = Found {
                of: painted(&map, &outlines, |n, x, y| {
                    planes.at(x, y) == Some(planes.faces[n].plane)
                }),
                faces: planes.faces.len(),
                carry: Box::new(|n, c| planes.to_projector(planes.faces[n].plane, c)),
            };
            judge(&room, &map, &truth, &new, &mut is);
            (off, lines) = creases(&room, &truth, planes);
        } else {
            is.asked = truth.asked.len();
        }
        let (panels, odd) = borrowed(&room, &map, lens.as_ref());
        println!(
            "room {seed}: before {was}\n        after {is}; crossings {} of {lines}, {}; unread panels {}; {took:.2} s",
            off.len() / 2,
            spread(&off),
            spread(&panels)
        );
        for (sum, one) in [(&mut before, was), (&mut after, is)] {
            sum.asked += one.asked;
            sum.found += one.found;
            sum.spare += one.spare;
            sum.corners.extend(one.corners);
        }
        crossings.extend(off);
        drawn += lines;
        dark.extend(panels);
        wrong += odd;
    }
    println!("\nbefore: {before}\nafter:  {after}");
    println!(
        "crossings: {} of {drawn} drawn creases, {} on the photo",
        crossings.len() / 2,
        spread(&crossings)
    );
    println!(
        "unread painted panels: {}, corners {}; {wrong} not said to be borrowed from around",
        dark.len() / 4,
        spread(&dark)
    );
    println!(
        "the slowest took {:.2} s",
        times.into_iter().fold(0.0, f64::max)
    );
}
