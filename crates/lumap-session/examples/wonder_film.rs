//! Films the ten wonders in the drawn room: `shots DIR SCENE t1,t2 effects..` or
//! `raw EFFECT SCENE START SECS` (rgb24 on stdout).
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::print_stderr
)]
use lumap_core::project::RoomEffect;
use lumap_session::room_stage::{Run, Scene, Stage};
use std::io::Write;
use std::time::Instant;
fn effect(n: &str) -> RoomEffect {
    serde_json::from_str(&format!("\"{n}\"")).unwrap()
}
fn scene(n: &str) -> Scene {
    Scene::ALL.into_iter().find(|s| s.name() == n).unwrap()
}
fn rgb(f: &lumap_sources::Frame) -> Vec<u8> {
    f.rgba
        .chunks_exact(4)
        .flat_map(|p| [0, 1, 2].map(|c| (u16::from(p[c]) * u16::from(p[3]) / 255) as u8))
        .collect()
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let stage = Stage::new();
    if a[0] == "raw" {
        let mut run = Run::new(&stage, effect(&a[1]), scene(&a[2]), None);
        let (from, secs): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
        let mut out = std::io::stdout().lock();
        for i in 0..((from + secs) * 30.0) as u32 {
            let f = run.next_frame();
            if f64::from(i) >= from * 30.0 {
                out.write_all(&rgb(&f)).unwrap();
            }
        }
        return;
    }
    let times: Vec<f64> = a[3].split(',').map(|t| t.parse().unwrap()).collect();
    for name in &a[4..] {
        let mut run = Run::new(&stage, effect(name), scene(&a[2]), None);
        let mut took = Vec::new();
        let mut next = 0;
        let mut i = 0u32;
        while next < times.len() {
            let s = Instant::now();
            let f = run.next_frame();
            if i > 0 {
                took.push(s.elapsed().as_secs_f64() * 1000.0);
            }
            if f64::from(i) >= times[next] * 30.0 - 0.5 {
                let mut bytes = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
                let px = rgb(&f);
                let max = px.iter().max().unwrap();
                bytes.extend(&px);
                std::fs::write(format!("{}/{name}-{}-{next}.ppm", a[1], a[2]), bytes).unwrap();
                eprintln!("  {name} {}s brightest {max}", times[next]);
                next += 1;
            }
            i += 1;
        }
        took.sort_by(f64::total_cmp);
        let at = |q: f64| took[((took.len() - 1) as f64 * q) as usize];
        println!(
            "{name} {}: best {:.1} median {:.1} p95 {:.1} worst {:.1} ms",
            a[2],
            at(0.0),
            at(0.5),
            at(0.95),
            at(1.0)
        );
    }
}
