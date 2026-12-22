//! What the shipped hand models see and what they cost, on a drawn hand put into made-up
//! pictures. No camera and nobody's photograph.
//!
//! `hands_bench MODELS_FOLDER HAND.raw` where `HAND.raw` is `drawn-hand.png` as two little-endian
//! `u32` (width, height) and then RGB bytes. Everything is seeded: the same run gives the same
//! numbers, apart from the times.
#![allow(clippy::pedantic, clippy::print_stdout, clippy::unwrap_used)]

use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_vision::gestures::{pinch_point, GestureClassifier, HandPose};
use lumap_vision::hands::HandTracker;
use lumap_vision::motion::MotionDetector;
use lumap_vision::shadow::{self, ShadowSettings};
use lumap_vision::spots::{OneEuro, SpotSettings, SpotTracker};
use lumap_vision::{Gray, Rgba};
use std::path::Path;
use std::time::Instant;
use tract_linalg::multithread::{set_default_executor, Executor};
use tract_onnx::prelude::*;

const TIPS: [(usize, f64, f64); 5] = [
    (4, 214.2, 190.0),
    (8, 265.95, 104.9),
    (12, 308.5, 84.2),
    (16, 349.9, 100.3),
    (20, 389.0, 137.1),
];
/// Wrist to middle fingertip in the drawing, pixels.
const TALL: f64 = 205.0;
/// The middle of the hand in the drawing.
const MID: (f64, f64) = (305.0, 190.0);

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / f64::from(1u32 << 31)
    }
    fn gauss(&mut self) -> f64 {
        (0..12).map(|_| self.next()).sum::<f64>() - 6.0
    }
}

struct Hand {
    w: usize,
    h: usize,
    px: Vec<u8>,
}
impl Hand {
    /// Colour at a place of the drawing (mean over `span` pixels), `None` off the hand.
    fn at(&self, x: f64, y: f64, span: f64) -> Option<([f64; 3], f64)> {
        let n = span.ceil().clamp(1.0, 12.0) as i32;
        let (mut c, mut hit) = ([0.0; 3], 0.0);
        for j in 0..n {
            for i in 0..n {
                let o = |k: i32| (f64::from(k) + 0.5) / f64::from(n) - 0.5;
                let (xx, yy) = (x + o(i) * span, y + o(j) * span);
                if xx < 195.0 || yy < 65.0 || xx >= 405.0 || yy >= self.h as f64 {
                    continue;
                }
                let k = (yy as usize * self.w + xx as usize) * 3;
                let p = &self.px[k..k + 3];
                if i32::from(p[0]) - i32::from(p[2]) > 20 {
                    hit += 1.0;
                    for q in 0..3 {
                        c[q] += f64::from(p[q]);
                    }
                }
            }
        }
        (hit > 0.0).then(|| (c.map(|v| v / hit), hit / f64::from(n * n)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Light {
    Even,
    Checks(f64),
    Stripes(f64),
    Blobs,
}
impl Light {
    fn at(self, x: f64, y: f64) -> [f64; 3] {
        match self {
            Light::Even => [1.0; 3],
            Light::Checks(s) => {
                let on = ((x / s).floor() + (y / s).floor()) as i64 & 1 == 0;
                [if on { 1.0 } else { 0.04 }; 3]
            }
            Light::Stripes(s) => match ((x + y * 0.5) / s).floor() as i64 % 3 {
                0 => [1.0, 0.1, 0.1],
                1 => [0.1, 1.0, 0.2],
                _ => [0.1, 0.2, 1.0],
            },
            Light::Blobs => {
                let f = |a: f64, b: f64, c: f64| {
                    ((x / a + c).sin() * (y / b - c).cos() * 0.5 + 0.5).clamp(0.04, 1.0)
                };
                [f(31.0, 23.0, 0.3), f(19.0, 37.0, 1.7), f(27.0, 17.0, 4.1)]
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Scene {
    size: (u32, u32),
    /// Hand height in pixels.
    tall: f64,
    at: (f64, f64),
    turn: f64,
    skin: f64,
    light: Light,
    gain: f64,
    noise: f64,
    blur: f64,
    /// Everything further than this from the hand is black, as the projected-light mask does.
    keep: Option<f64>,
    seed: u64,
}
impl Scene {
    fn new(tall: f64) -> Self {
        Scene {
            size: (1280, 720),
            tall,
            at: (640.0, 360.0),
            turn: 0.0,
            skin: 1.0,
            light: Light::Even,
            gain: 1.0,
            noise: 2.0,
            blur: 0.0,
            keep: None,
            seed: 1,
        }
    }
    fn to_hand(&self, x: f64, y: f64) -> (f64, f64) {
        let s = TALL / self.tall;
        let (dx, dy) = ((x - self.at.0) * s, (y - self.at.1) * s);
        let (sn, cs) = self.turn.sin_cos();
        (MID.0 + dx * cs + dy * sn, MID.1 - dx * sn + dy * cs)
    }
    fn place(&self, hx: f64, hy: f64) -> Vec2 {
        let s = self.tall / TALL;
        let (dx, dy) = ((hx - MID.0) * s, (hy - MID.1) * s);
        let (sn, cs) = self.turn.sin_cos();
        Vec2::new(self.at.0 + dx * cs - dy * sn, self.at.1 + dx * sn + dy * cs)
    }
    fn draw_over(&self, hand: &Hand, wall: Option<Rgba>) -> Rgba {
        let mut rng = Rng(self.seed * 7919);
        let (w, h) = self.size;
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        let span = TALL / self.tall;
        let steps = if self.blur > 1.0 {
            (self.blur / 2.0).ceil() as i32
        } else {
            1
        };
        let reach = self.tall * 1.1 + self.blur;
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let k = ((y * w + x) * 4) as usize;
                let (dx, dy) = (fx - self.at.0, fy - self.at.1);
                let near = dx.hypot(dy) < reach;
                // A plain wall, a little uneven.
                let wall_c = match &wall {
                    Some(b) => [0, 1, 2].map(|q| f64::from(b.data[k + q])),
                    None => {
                        let v = 120.0 + 14.0 * (fx / 170.0).sin() + 10.0 * (fy / 90.0).cos();
                        let l = self.light.at(fx, fy);
                        [v * l[0], v * l[1], v * 0.95 * l[2]].map(|c| c * self.gain)
                    }
                };
                let mut sum = [0.0; 3];
                let mut covered = 0.0;
                for s in 0..steps {
                    let off = if steps > 1 {
                        (f64::from(s) / f64::from(steps - 1) - 0.5) * self.blur
                    } else {
                        0.0
                    };
                    let got = near
                        .then(|| self.to_hand(fx - off, fy))
                        .and_then(|(hx, hy)| hand.at(hx, hy, span));
                    let l = self.light.at(fx, fy);
                    match got {
                        Some((c, a)) => {
                            covered += a;
                            for q in 0..3 {
                                let v = c[q] * self.skin * l[q] * self.gain;
                                sum[q] += v * a + wall_c[q] * (1.0 - a);
                            }
                        }
                        None => (0..3).for_each(|q| sum[q] += wall_c[q]),
                    }
                }
                let mut c = sum.map(|v| v / f64::from(steps));
                if let Some(keep) = self.keep {
                    // Cheap distance to the hand: is any of a ring of places on it?
                    let on = covered > 0.0
                        || (near
                            && (0..16).any(|a| {
                                let t = f64::from(a) * std::f64::consts::TAU / 16.0;
                                [0.5, 1.0].iter().any(|r| {
                                    let (hx, hy) = self
                                        .to_hand(fx + t.cos() * keep * r, fy + t.sin() * keep * r);
                                    hand.at(hx, hy, 1.0).is_some()
                                })
                            }));
                    if !on {
                        c = [0.0; 3];
                    }
                }
                let n = if wall.is_some() || c == [0.0; 3] {
                    0.0
                } else {
                    self.noise
                };
                for v in c {
                    data.push((v + rng.gauss() * n).round().clamp(0.0, 255.0) as u8);
                }
                data.push(255);
            }
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }
    fn draw(&self, hand: &Hand) -> Rgba {
        self.draw_over(hand, None)
    }
    /// Mean fingertip error in hand heights, `None` when no hand is where the hand is.
    fn judge(&self, hands: &[HandPose]) -> Option<f64> {
        hands
            .iter()
            .map(|p| {
                TIPS.iter()
                    .map(|(i, x, y)| p.landmarks[*i].distance(self.place(*x, *y)))
                    .sum::<f64>()
                    / 5.0
                    / self.tall
            })
            .min_by(f64::total_cmp)
            .filter(|e| *e < 0.35)
    }
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Places and turns each scene is tried at.
fn tries(s: Scene) -> Vec<Scene> {
    [
        (640.0, 360.0, 0.0),
        (411.0, 303.0, 0.35),
        (873.0, 402.0, -0.3),
        (707.0, 291.0, 0.8),
        (530.0, 377.0, -1.2),
        (789.0, 333.0, 0.15),
        (597.0, 419.0, 1.57),
        (683.0, 371.0, -0.6),
    ]
    .iter()
    .enumerate()
    .map(|(i, (x, y, turn))| {
        let k = (f64::from(s.size.0) / 1280.0, f64::from(s.size.1) / 720.0);
        Scene {
            at: (x * k.0, y * k.1),
            turn: *turn,
            seed: i as u64 + 3,
            ..s
        }
    })
    .collect()
}

fn row(t: &mut HandTracker, hand: &Hand, what: &str, s: Scene) {
    let errs: Vec<Option<f64>> = tries(s)
        .iter()
        .map(|s| s.judge(&t.track(&s.draw(hand))))
        .collect();
    let good: Vec<f64> = errs.iter().flatten().copied().collect();
    println!(
        "{what:44} found {}/{}  tip error {:.1} % of the hand",
        good.len(),
        errs.len(),
        middle(good) * 100.0
    );
}

/// Cuts a square round a known place, as following from the last picture would.
fn cut(f: &Rgba, at: (f64, f64), side: f64) -> Rgba {
    let n = side.round().max(8.0) as u32;
    let (x0, y0) = ((at.0 - side / 2.0) as i64, (at.1 - side / 2.0) as i64);
    Rgba::from_fn(n, n, |x, y| {
        let (x, y) = (i64::from(x) + x0, i64::from(y) + y0);
        if x < 0 || y < 0 || x >= i64::from(f.width) || y >= i64::from(f.height) {
            [0, 0, 0, 255]
        } else {
            f.get(x as u32, y as u32)
        }
    })
}

fn times(name: &str, mut f: impl FnMut()) {
    f();
    let v: Vec<f64> = (0..15)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    let least = v.iter().copied().fold(f64::INFINITY, f64::min);
    println!(
        "{name:44} least {least:6.1} ms  middle {:6.1} ms",
        middle(v)
    );
}

/// A relaxed hand as 21 points in centimetres: x to the little finger, y along the fingers, z out
/// of the palm. Textbook lengths, every joint a little bent. A rough stand-in, not a person.
fn relaxed() -> [[f64; 3]; 21] {
    let mut p = [[0.0; 3]; 21];
    p[1] = [-2.5, 2.5, 0.8];
    p[2] = [-5.0, 5.0, 2.0];
    p[3] = [-6.0, 7.6, 3.0];
    p[4] = [-6.0, 10.0, 3.8];
    let f = [
        ([-2.5, 9.0], [4.5, 2.6, 2.2]),
        ([0.0, 9.2], [5.0, 3.0, 2.3]),
        ([2.0, 8.7], [4.6, 2.8, 2.3]),
        ([3.8, 7.8], [3.6, 2.0, 2.0]),
    ];
    for (k, (at, long)) in f.iter().enumerate() {
        let mut q = [at[0], at[1], 0.0];
        p[5 + k * 4] = q;
        let mut bend = 0.0f64;
        for (j, l) in long.iter().enumerate() {
            bend += [30.0f64, 40.0, 20.0][j].to_radians() + (k as f64 * 5.0).to_radians();
            q = [q[0], q[1] + l * bend.cos(), q[2] + l * bend.sin()];
            p[6 + k * 4 + j] = q;
        }
    }
    p
}

/// People walk past with a relaxed hand hanging and swinging: how often is that a gesture?
fn walkers() {
    let hand = relaxed();
    let mut rng = Rng(77);
    let n = 2000;
    let (mut any, mut three) = ([0; 7], [0; 7]);
    for _ in 0..n {
        let yaw = rng.next() * std::f64::consts::TAU;
        let look = (rng.next() - 0.5) * 0.7;
        let phase = rng.next() * 6.3;
        let dir = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let mut c = GestureClassifier::new();
        let (mut run, mut top) = ([0; 7], [0; 7]);
        for k in 0..30 {
            let t = f64::from(k) / 15.0;
            let swing = (t * 6.0 + phase).sin() * 0.45;
            let mut lm = [Vec2::ZERO; 21];
            for (o, q) in lm.iter_mut().zip(&hand) {
                // Hanging: the fingers point down. Swing about x, turn about the upright, look.
                let (x, y, z) = (q[0], -q[1], q[2]);
                let (y, z) = (
                    y * swing.cos() - z * swing.sin(),
                    y * swing.sin() + z * swing.cos(),
                );
                let (x, z) = (x * yaw.cos() - z * yaw.sin(), x * yaw.sin() + z * yaw.cos());
                let y = y * look.cos() - z * look.sin();
                // 5 pixels a centimetre, 1.2 m/s across, points good to 3 % of the palm.
                *o = Vec2::new(
                    x * 5.0 + dir * t * 600.0 + rng.gauss() * 1.35,
                    -y * 5.0 + rng.gauss() * 1.35,
                );
            }
            let pose = HandPose {
                landmarks: lm,
                handedness: 0.5,
                score: 0.9,
            };
            for (i, r) in c.update(Some(&pose), t).iter().enumerate() {
                run[i] = if r.value >= 0.5 { run[i] + 1 } else { 0 };
                top[i] = top[i].max(run[i]);
            }
        }
        for i in 0..7 {
            any[i] += usize::from(top[i] > 0);
            three[i] += usize::from(top[i] >= 3);
        }
    }
    println!("== {n} people walk past, relaxed hand hanging, 2 s at 15 pictures a second");
    for (i, g) in Gesture::ALL.iter().enumerate() {
        println!(
            "{:14} read at least once {:5.1} %   3 pictures in a row {:5.1} %",
            g.label(),
            any[i] as f64 / n as f64 * 100.0,
            three[i] as f64 / n as f64 * 100.0
        );
    }
}

fn save(path: &str, f: &Rgba) {
    let mut out = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
    f.data.chunks_exact(4).for_each(|p| out.extend(&p[..3]));
    std::fs::write(path, out).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let models = Path::new(&args[1]);
    let raw = std::fs::read(&args[2]).unwrap();
    let u = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap()) as usize;
    let hand = Hand {
        w: u(0),
        h: u(4),
        px: raw[8..].to_vec(),
    };
    let mut t = HandTracker::load(models).unwrap();
    walkers();

    println!("== time");
    let load = |name: &str| {
        tract_onnx::onnx()
            .model_for_path(models.join(name))
            .unwrap()
            .into_optimized()
            .unwrap()
            .into_runnable()
            .unwrap()
    };
    let palm = load("palm_detection_mediapipe_2023feb.onnx");
    let mark = load("handpose_estimation_mediapipe_2023feb.onnx");
    let zero = |n: usize| Tensor::zero::<f32>(&[1, n, n, 3]).unwrap();
    let one = Scene::new(200.0).draw(&hand);
    let small = Scene {
        size: (640, 360),
        at: (320.0, 180.0),
        ..Scene::new(100.0)
    }
    .draw(&hand);
    let large = Scene {
        size: (1920, 1080),
        at: (960.0, 540.0),
        ..Scene::new(300.0)
    }
    .draw(&hand);
    let none = Scene {
        at: (-900.0, -900.0),
        ..Scene::new(200.0)
    }
    .draw(&hand);
    for n in [1usize, 4, 8] {
        set_default_executor(if n == 1 {
            Executor::SingleThread
        } else {
            Executor::multithread(n)
        });
        times(&format!("{n} threads: palm model alone"), || {
            palm.run(tvec!(zero(192).into_tvalue())).unwrap();
        });
        times(&format!("{n} threads: hand model alone"), || {
            mark.run(tvec!(zero(224).into_tvalue())).unwrap();
        });
        times(&format!("{n} threads: track, 1280x720, no hand"), || {
            drop(t.track(&none))
        });
        times(&format!("{n} threads: track, 1280x720, one hand"), || {
            drop(t.track(&one))
        });
        times(&format!("{n} threads: track, 640x360, one hand"), || {
            drop(t.track(&small))
        });
        times(&format!("{n} threads: track, 1920x1080, one hand"), || {
            drop(t.track(&large))
        });
    }
    set_default_executor(Executor::multithread(4));
    {
        let grey = Gray::from_rgba(&one);
        let mut spots = SpotTracker::new(SpotSettings::default());
        let mut m = MotionDetector::new(1280, 720);
        let mut at = 0.0;
        times("light finder, 1280x720", || {
            at += 0.03;
            spots.update(&one, None, at);
        });
        times("movement, one picture", || m.update(&grey));
        let zone = [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.4, 0.1),
            Vec2::new(0.4, 0.8),
            Vec2::new(0.1, 0.8),
        ];
        times("movement, one zone read", || {
            std::hint::black_box(m.zone(&zone, 1.0));
        });
        times("shadow mask", || {
            std::hint::black_box(shadow::mask(&grey, &grey, &ShadowSettings::default()));
        });
    }
    if let Some(dir) = args.get(3) {
        let b = Scene {
            turn: 0.35,
            ..Scene::new(186.0)
        };
        save(&format!("{dir}/even.ppm"), &b.draw(&hand));
        save(
            &format!("{dir}/checks.ppm"),
            &Scene {
                light: Light::Checks(40.0),
                ..b
            }
            .draw(&hand),
        );
        save(
            &format!("{dir}/blobs.ppm"),
            &Scene {
                light: Light::Blobs,
                ..b
            }
            .draw(&hand),
        );
        save(
            &format!("{dir}/mask.ppm"),
            &Scene {
                keep: Some(14.0),
                ..b
            }
            .draw(&hand),
        );
    }

    println!("== size, 1280x720 (metres for an 18.5 cm hand and a 65 degree lens)");
    for tall in [
        320.0, 186.0, 124.0, 93.0, 75.0, 62.0, 53.0, 46.0, 37.0, 31.0, 23.0,
    ] {
        let s = Scene::new(tall);
        row(
            &mut t,
            &hand,
            &format!("{tall} px, about {:.1} m", 186.0 / tall),
            s,
        );
        let good = tries(s)
            .iter()
            .filter(|s| {
                let f = s.draw(&hand);
                let side = s.tall * 2.2;
                let c = cut(&f, s.at, side);
                let o = (
                    (s.at.0 - side / 2.0) as i64 as f64,
                    (s.at.1 - side / 2.0) as i64 as f64,
                );
                let shifted = Scene {
                    at: (s.at.0 - o.0, s.at.1 - o.1),
                    ..**s
                };
                shifted.judge(&t.track(&c)).is_some()
            })
            .count();
        println!(
            "{:44} found {good}/8",
            "    the same, looked for in a cut round it"
        );
    }

    println!("== light, 186 px hand");
    for gain in [1.0, 0.5, 0.25, 0.12, 0.06, 0.03] {
        row(
            &mut t,
            &hand,
            &format!("brightness {gain}, noise 4"),
            Scene {
                gain,
                noise: 4.0,
                ..Scene::new(186.0)
            },
        );
    }
    for skin in [1.0, 0.6, 0.35, 0.2] {
        row(
            &mut t,
            &hand,
            &format!("skin {skin} of the drawing's, room light"),
            Scene {
                skin,
                ..Scene::new(186.0)
            },
        );
        row(
            &mut t,
            &hand,
            &format!("skin {skin}, at brightness 0.25"),
            Scene {
                skin,
                gain: 0.25,
                noise: 4.0,
                ..Scene::new(186.0)
            },
        );
    }

    for (tall, gain) in [(186.0, 1.0), (93.0, 1.0), (186.0, 1.9)] {
        let found = tries(Scene {
            gain,
            ..Scene::new(tall)
        })
        .iter()
        .filter(|s| {
            let mut f = s.draw(&hand);
            for p in f.data.chunks_exact_mut(4) {
                let v = (u32::from(p[0]) * 30 + u32::from(p[1]) * 59 + u32::from(p[2]) * 11) / 100;
                p[..3].fill(v as u8);
            }
            s.judge(&t.track(&f)).is_some()
        })
        .count();
        println!(
            "{:44} found {found}/8",
            format!("grey picture, {tall} px hand, brightness {gain}")
        );
    }

    println!("== the projector's picture over hand and wall");
    for tall in [186.0, 93.0] {
        for (name, light) in [
            ("checks 40 px", Light::Checks(40.0)),
            ("checks 15 px", Light::Checks(15.0)),
            ("colour stripes 30 px", Light::Stripes(30.0)),
            ("colour blobs", Light::Blobs),
        ] {
            row(
                &mut t,
                &hand,
                &format!("{name}, {tall} px hand"),
                Scene {
                    light,
                    ..Scene::new(tall)
                },
            );
        }
    }
    println!("== wall blacked out beyond the hand (the mask)");
    for tall in [186.0, 93.0, 62.0] {
        row(
            &mut t,
            &hand,
            &format!("kept 14 px round, {tall} px hand"),
            Scene {
                keep: Some(14.0),
                ..Scene::new(tall)
            },
        );
    }
    println!("== movement blur");
    for (tall, blur) in [
        (186.0, 10.0),
        (186.0, 25.0),
        (186.0, 50.0),
        (186.0, 90.0),
        (93.0, 12.0),
        (93.0, 25.0),
        (93.0, 45.0),
    ] {
        row(
            &mut t,
            &hand,
            &format!("{tall} px hand smeared {blur} px"),
            Scene {
                blur,
                ..Scene::new(tall)
            },
        );
    }
    println!("== half out of the picture, 186 px hand");
    for (what, y) in [
        ("fingers cut by a third", 40.0),
        ("fingers gone", -10.0),
        ("wrist gone", 690.0),
        ("only fingers", 760.0),
    ] {
        let s = Scene {
            at: (640.0, y),
            ..Scene::new(186.0)
        };
        println!("{what:44} {:?}", s.judge(&t.track(&s.draw(&hand))));
    }

    println!("== a hand held still: how far the pen point wanders, noise 4, 60 pictures");
    for tall in [186.0, 93.0] {
        let (mut fx, mut fy) = (OneEuro::new(1.0, 0.02, 1.0), OneEuro::new(1.0, 0.02, 1.0));
        let (mut raw, mut even, mut lost) = (Vec::new(), Vec::new(), 0);
        for k in 0..60u64 {
            // Breath and tremor: a pixel or so.
            let sway = (k as f64 * 0.7).sin() * 0.8;
            let s = Scene {
                at: (640.0 + sway, 360.0),
                noise: 4.0,
                seed: 100 + k,
                ..Scene::new(tall)
            };
            match t.track(&s.draw(&hand)).first() {
                None => lost += 1,
                Some(p) => {
                    let p = pinch_point(p) - Vec2::new(sway, 0.0);
                    let time = k as f64 / 15.0;
                    raw.push(p);
                    even.push(Vec2::new(fx.filter(p.x, time), fy.filter(p.y, time)));
                }
            }
        }
        let wander = |v: &[Vec2]| {
            let v = &v[v.len().min(10)..];
            let m = v
                .iter()
                .fold(Vec2::ZERO, |a, b| a + *b)
                .scale(1.0 / v.len().max(1) as f64);
            let step = v
                .windows(2)
                .map(|w| w[0].distance(w[1]))
                .fold(0.0, f64::max);
            (middle(v.iter().map(|p| p.distance(m)).collect()), step)
        };
        println!(
            "{tall} px hand: lost {lost}/60, raw middle/worst step {:.2?} px, evened {:.2?} px",
            wander(&raw),
            wander(&even)
        );
    }

    println!("== two hands held still: does the first of the list stay the same hand?");
    let (mut swaps, mut one_only, mut last) = (0, 0, None);
    for k in 0..60u64 {
        let a = Scene {
            at: (400.0, 360.0),
            noise: 0.0,
            seed: 300 + k,
            ..Scene::new(150.0)
        }
        .draw(&hand);
        let two = Scene {
            at: (880.0 + (k as f64 * 0.7).sin(), 340.0),
            turn: 0.1,
            seed: 900 + k,
            ..Scene::new(150.0)
        }
        .draw_over(&hand, Some(a));
        let mut two = two;
        let mut rng = Rng(k + 5);
        two.data
            .iter_mut()
            .for_each(|v| *v = (f64::from(*v) + rng.gauss() * 4.0).clamp(0.0, 255.0) as u8);
        let hands = t.track(&two);
        one_only += usize::from(hands.len() < 2);
        if let Some(p) = hands.first() {
            let left = pinch_point(p).x < 640.0;
            swaps += usize::from(last.is_some_and(|l| l != left));
            last = Some(left);
        }
    }
    println!("first hand changed {swaps} times in 60 pictures; fewer than two hands in {one_only}");
}
