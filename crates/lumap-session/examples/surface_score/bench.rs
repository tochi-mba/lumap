//! The drawn rooms' wanted faces followed through the finder, and whether each could have been
//! found at all: how much of it is in plain sight, and how strongly its sides show.

use super::closed;
use super::lines::{self, Order};
use super::shape::{corner_miss, inside, share};
use super::steps::{Made, HEAD};
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::find::{self, FindSettings, Suggestion};
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode};
use lumap_vision::scan_bench::{score, Camera, Room, Shoot, Sizes};
use lumap_vision::{Gray, Rgba};
use std::collections::BTreeMap;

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

/// The share of a face the camera sees lit, of its whole outline.
fn plain(room: &Room, face: usize, corners: &[Vec2; 4]) -> f64 {
    let (mut all, mut seen) = (0u32, 0u32);
    for y in 0..room.camera.size.1 {
        for x in 0..room.camera.size.0 {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if inside(p, corners) {
                all += 1;
                let hit = room.seen(p);
                seen += u32::from(hit.is_some_and(|h| h.face == face && room.lit(&h).is_some()));
            }
        }
    }
    f64::from(seen) / f64::from(all.max(1))
}

/// The grey step across each wanted side, three pixels in against three out, the middle of its
/// places; the weakest two sides decide whether a shape can close.
fn steps(color: &Rgba, want: &score::Wanted) -> Vec<f64> {
    let grey = Gray::from_rgba(color);
    let centre = want.corners.iter().fold(Vec2::ZERO, |a, &c| a + c) * 0.25;
    want.sides
        .iter()
        .map(|side| {
            let mut v: Vec<f64> = side
                .places
                .iter()
                .filter_map(|&p| {
                    let to = centre - p;
                    let d = to * (3.0 / to.length().max(1e-9));
                    let at = |q: Vec2| {
                        (q.x >= 0.0
                            && q.y >= 0.0
                            && q.x < f64::from(grey.width)
                            && q.y < f64::from(grey.height))
                        .then(|| f64::from(grey.get(q.x as u32, q.y as u32)))
                    };
                    Some((at(p + d)? - at(p - d)?).abs())
                })
                .collect();
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        })
        .collect()
}

/// Counts the faces `list` has an outline for, those with every corner close, and the outlines
/// that stand for none.
fn tally(list: &[Suggestion], keys: &[Vec<Vec2>], [found, close, spare]: &mut [usize; 3]) {
    for key in keys {
        let best = list
            .iter()
            .map(|s| (share(key, &s.points), s))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, s)) = best.filter(|b| b.0 >= 0.5) {
            *found += 1;
            *close += usize::from(key.iter().all(|c| corner_miss(*c, &s.points) <= 3.0));
        }
    }
    *spare += list
        .iter()
        .filter(|s| !keys.iter().any(|k| share(k, &s.points) >= 0.5))
        .count();
}

/// What is scored on the drawn rooms: the finder and the experiments.
const NAMES: [&str; 6] = [
    "today's finder",
    "crossing lines, large first",
    "crossing lines, sides that show first",
    "inside closed edges",
    "lines backed by closed edges",
    "the first six of those",
];

pub fn run(rooms: u64, clean: bool, each: bool) {
    let mut lost: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    let mut faces = 0;
    let mut tried = [[0usize; 3]; 6];
    println!("{HEAD}   in sight%, sides asked, grey steps");
    for seed in 1..=rooms {
        let Some((room, camera)) = Room::random(seed, Sizes::SMALL) else {
            continue;
        };
        let shoot = Shoot::new(&room, if clean { Camera::PERFECT } else { camera });
        let (color, map) = scan(&shoot);
        let made = Made::new(&color, &map);
        let offered = find::from_camera(&color, &map, &FindSettings::default());
        let grey = Gray::from_rgba(&color);
        let none = |_| None;
        let photos = [&grey];
        let large = lines::offered(&photos, &map, 12, Order::Large, &none);
        let shown = lines::offered(&photos, &map, 12, Order::Shown, &none);
        let ground = closed::offered(&photos, &map, 12, &none);
        let agreed = lines::agreed(&photos, &map, 12, &none);
        let few: Vec<Suggestion> = agreed.iter().take(6).cloned().collect();
        let mut keys = Vec::new();
        for want in score::wanted(&room) {
            let corners: Vec<Vec2> = room.faces[want.face]
                .corners()
                .iter()
                .filter_map(|c| room.projector.pixel(*c))
                .collect();
            keys.push(corners.clone());
            let row = made.follow(&want.corners, &corners, &offered);
            let sight = plain(&room, want.face, &want.corners);
            let mut shown = steps(&color, &want);
            shown.sort_by(f64::total_cmp);
            let faint = shown.first().is_some_and(|s| *s < 12.0);
            let hidden = sight < 0.7;
            faces += 1;
            let n = lost.entry(row.lost()).or_default();
            n[0] += 1;
            n[1] += usize::from(hidden);
            n[2] += usize::from(faint && !hidden);
            n[3] += usize::from(!faint && !hidden);
            if each {
                let said: Vec<String> = shown.iter().map(|s| format!("{s:.0}")).collect();
                println!(
                    "{:<34} {row}   {:.0}, {}, {}",
                    format!("room {seed} face {}", want.face),
                    100.0 * sight,
                    want.sides.len(),
                    said.join(" ")
                );
            }
        }
        for (list, sum) in [&offered, &large, &shown, &ground, &agreed, &few]
            .iter()
            .zip(&mut tried)
        {
            tally(list, &keys, sum);
        }
    }
    for (name, [found, close, spare]) in NAMES.iter().zip(tried) {
        println!("{name}: {found} of {faces} faces found, {close} with every corner within 3 px, {spare} offered that stand for none");
    }
    println!("\n{faces} faces wanted. Of each group: a third or more hidden / a side with under 12 levels of step / neither");
    for (why, [n, hidden, faint, fair]) in lost {
        println!("{n:>5}  {why:<34} {hidden:>4} {faint:>4} {fair:>4}");
    }
}
