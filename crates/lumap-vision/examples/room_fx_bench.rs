//! What a frame of the room effects that read the camera's shadows and keep a long clock
//! costs: Perching fireflies, Room wave tank, Shadow portals and Relief contours at 640 by
//! 360, with a lamp in the picture and someone standing in the light whose outline the
//! camera's noise moves from frame to frame.
//!
//! `cargo run --release -p lumap-vision --example room_fx_bench`
#![allow(clippy::pedantic, clippy::print_stdout)]

use lumap_vision::image::{Gray, Rgba};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::{
    AcousticRipples, Drive, Fireflies, Lamps, LightDrive, ShadowPortals, Topography,
};
use std::time::Instant;

const SIZE: (u32, u32) = (640, 360);
const FRAMES: usize = 600;
const DT: f32 = 1.0 / 30.0;

fn boxed(x0: u32, y0: u32, x1: u32, y1: u32, rim_only: bool) -> Gray {
    Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
        let rim = x == x0 || x + 1 == x1 || y == y0 || y + 1 == y1;
        if inside && (rim || !rim_only) {
            255
        } else {
            0
        }
    })
}

/// Someone standing still at the middle, the border moved by noise of its own every frame.
fn person(frame: usize) -> Gray {
    Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        let (dx, dy) = ((x as f32 - 320.0) / 60.0, (y as f32 - 200.0) / 150.0);
        let d = dx.hypot(dy);
        let mut n =
            ((x as u64) * 73_856_093) ^ ((y as u64) * 19_349_663) ^ ((frame as u64) * 83_492_791);
        n ^= n >> 13;
        n = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let noise = ((n >> 40) & 0xFF) as f32 / 255.0 - 0.5;
        if d + noise * 0.06 < 1.0 {
            255
        } else {
            0
        }
    })
}

fn main() {
    let edges = boxed(80, 60, 300, 250, true);
    let unreached = boxed(420, 90, 560, 260, false);
    let off_wall = Field::from_fn(SIZE.0, SIZE.1, |x, y| {
        let d = (x as f32 - 190.0).hypot(y as f32 - 155.0);
        (1.0 - d / 140.0).max(0.0)
    });
    let blank = Gray::new(SIZE.0, SIZE.1);
    let fields = RoomFields::compute(&Layers {
        size: SIZE,
        edges: &edges,
        off_wall: &off_wall,
        steps: &blank,
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let people: Vec<Gray> = (0..8).map(person).collect();
    let lamps = Lamps::one([500.0, 300.0], [1.0, 0.6, 0.2]);
    let mut out = Rgba::default();
    let colour = [0.6, 0.9, 1.0, 1.0];
    let report = |name: &str, times: &mut Vec<f64>| {
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "{name}: {mean:.2} ms a frame, {:.2} median, {:.2} at worst",
            times[times.len() / 2],
            times[times.len() - 1]
        );
    };

    let mut flies = Fireflies::new(&fields, 7);
    let mut tank = AcousticRipples::new(&fields, 7);
    let mut times = Vec::with_capacity(FRAMES);
    for f in 0..FRAMES {
        let mut drive = Drive::quiet(&fields, &people[f % 8], 1.0);
        drive.lamps = lamps;
        let t0 = Instant::now();
        flies.step(&drive, DT);
        flies.render(&mut out, colour, &drive);
        times.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    report("Perching fireflies", &mut times);
    times.clear();
    for f in 0..FRAMES {
        let mut drive = Drive::quiet(&fields, &people[f % 8], 1.0);
        drive.lamps = lamps;
        let t0 = Instant::now();
        tank.step(&drive, DT);
        tank.render(&mut out, colour, &drive);
        times.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    report("Room wave tank", &mut times);

    let mut portals = ShadowPortals::new(&fields, 7);
    let mut contours = Topography::new(&fields, 19);
    times.clear();
    for f in 0..FRAMES {
        let drive = LightDrive {
            intensity: 1.0,
            people: Some(&people[f % 8]),
            t: f as f64 * f64::from(DT),
            dt: f64::from(DT),
            ..LightDrive::default()
        };
        let t0 = Instant::now();
        portals.render(&mut out, &fields, &drive);
        times.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    report("Shadow portals", &mut times);
    times.clear();
    for f in 0..FRAMES {
        let drive = LightDrive {
            intensity: 1.0,
            people: Some(&people[f % 8]),
            t: f as f64 * f64::from(DT),
            dt: f64::from(DT),
            ..LightDrive::default()
        };
        let t0 = Instant::now();
        contours.render(&mut out, &fields, &drive);
        times.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    report("Relief contours", &mut times);
}
