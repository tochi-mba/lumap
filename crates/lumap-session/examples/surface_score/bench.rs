//! The finder on the drawn rooms: how many of the wanted faces are among the offers shown first
//! and among all, how close, and how many offers stand for none.

use super::shape::{self, corner_miss, share};
use anyhow::{Context, Result};
use lumap_core::geom::Vec2;
use lumap_vision::find::{self, FindSettings, Scene, Suggestion};
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode, Scan};
use lumap_vision::reach::Reach;
use lumap_vision::scan_bench::{score, Camera, Room, Shoot, Sizes};
use lumap_vision::{Gray, Rgba};
use std::time::Instant;

/// The scan of a room: its white photo and what was decoded, by the calls `scan_bench::scan`
/// makes.
fn scan(shoot: &Shoot<'_>) -> (Rgba, Scan) {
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
    let mut scan = decoder.finish(&DecodeSettings::default());
    scan.correspondence.median_filter();
    (color, scan)
}

/// What a list of offers comes to over all rooms.
#[derive(Default)]
struct Tally {
    found: usize,
    /// Of those, with every corner within three projector pixels.
    close: usize,
    /// Offers that stand for no wanted face.
    spare: usize,
    /// Offers that stand for no face at all, wanted or not.
    nothing: usize,
}

impl Tally {
    fn add(&mut self, list: &[Suggestion], faces: &[(Vec<Vec2>, bool)]) {
        for (key, _) in faces.iter().filter(|f| f.1) {
            let best = list
                .iter()
                .map(|s| (share(key, &s.points), s))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, s)) = best.filter(|b| b.0 >= 0.5) {
                self.found += 1;
                self.close += usize::from(key.iter().all(|c| corner_miss(*c, &s.points) <= 3.0));
            }
        }
        for s in list {
            let stands = |wanted: bool| {
                faces
                    .iter()
                    .any(|(key, asked)| (*asked || !wanted) && share(key, &s.points) >= 0.5)
            };
            self.spare += usize::from(!stands(true));
            self.nothing += usize::from(!stands(false));
        }
    }

    fn say(&self, name: &str, faces: usize) {
        println!(
            "{name}: {} of {faces} faces found, {} with every corner within 3 px, {} offers stand for none of them, {} for nothing drawn",
            self.found, self.close, self.spare, self.nothing
        );
    }
}

/// `FROM TO [--clean] [--size WxH] [--shapes]`.
pub fn run(args: &[String]) -> Result<()> {
    let number = |at: usize| args.get(at).and_then(|n| n.parse::<u64>().ok());
    let (from, to) = (number(0).unwrap_or(1), number(1).unwrap_or(40));
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let mut sizes = Sizes::SMALL;
    if let Some(at) = args.iter().position(|a| a == "--size") {
        let (w, h) = args
            .get(at + 1)
            .and_then(|s| s.split_once('x'))
            .context("--size is WIDTHxHEIGHT")?;
        sizes = Sizes {
            camera: (w.parse()?, h.parse()?),
            projector: (1920, 1080),
        };
    }
    let settings = FindSettings::default();
    let (mut first, mut all) = (Tally::default(), Tally::default());
    let mut asked = 0;
    let mut took: Vec<f64> = Vec::new();
    for seed in from..=to {
        let Some((room, camera)) = Room::random(seed, sizes) else {
            continue;
        };
        let camera = if has("--clean") {
            Camera::PERFECT
        } else {
            camera
        };
        let (color, scan) = scan(&Shoot::new(&room, camera));
        let map = &scan.correspondence;
        let reach = Reach::of_scan(map, &map.invert());
        let scene = Scene {
            photo: &color,
            black: Some(&scan.black),
            map,
            reach: Some(&reach),
        };
        let start = Instant::now();
        let found = find::in_scan(&scene, &settings);
        took.push(start.elapsed().as_secs_f64());
        let wanted: Vec<usize> = score::wanted(&room).iter().map(|w| w.face).collect();
        let faces: Vec<(Vec<Vec2>, bool)> = room
            .faces
            .iter()
            .enumerate()
            .map(|(i, face)| {
                let corners = face
                    .corners()
                    .iter()
                    .filter_map(|c| room.projector.pixel(*c))
                    .collect();
                (corners, wanted.contains(&i))
            })
            .collect();
        asked += wanted.len();
        first.add(&found.offers[..found.first], &faces);
        all.add(&found.offers, &faces);
        if has("--shapes") {
            let name = format!("room{seed}");
            shape::list(&name, &find::weigh(&scene, &settings), sizes.projector);
            for (i, (corners, wanted)) in faces.iter().enumerate() {
                println!(
                    "KEY\t{name}\tface{i}\t{}\t{}",
                    u8::from(*wanted),
                    shape::places(corners)
                );
            }
        }
    }
    println!("rooms {from} to {to}");
    first.say("shown at once", asked);
    all.say("all offers", asked);
    took.sort_by(f64::total_cmp);
    println!(
        "the finder took {:.2} s in the middle room and {:.2} s in the slowest",
        took.get(took.len() / 2).copied().unwrap_or(0.0),
        took.last().copied().unwrap_or(0.0)
    );
    Ok(())
}
