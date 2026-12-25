//! What the hands' search and signs do and cost, before anything reaches the wall: a drawn hand put
//! into made-up pictures and followed as the app follows one, and people made of numbers who walk
//! past or make a sign on purpose. No camera and nobody's photograph.
//!
//! `hands_bench MODELS_FOLDER HAND.raw [--quick]`, where `HAND.raw` is `drawn-hand.png` as two
//! little-endian `u32` (width, height) and then RGB bytes. Everything is seeded: the same run gives
//! the same numbers, apart from the times.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::unwrap_used
)]

use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_vision::fake_people::{draws, means, passes, Doing};
use lumap_vision::gestures::{GestureClassifier, HandPose};
use lumap_vision::hand_track::Follower;
use lumap_vision::hands::HandTracker;
use lumap_vision::Rgba;
use std::path::Path;
use std::time::Instant;
use tract_linalg::multithread::{set_default_executor, Executor};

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

/// Pictures a second the camera sends.
const RATE: f64 = 15.0;
/// Pictures a hand is looked for in before it counts as not found.
const PATIENCE: u32 = 24;

/// Follows the hand of `scene` in the same picture again and again, `bright` times as bright, and
/// says in what row it is found.
fn followed(tracker: &HandTracker, hand: &Hand, what: &str, scene: Scene, bright: f64) {
    let (mut after, mut errors, mut took) = (Vec::new(), Vec::new(), Vec::new());
    let mut glimpsed = 0;
    let all = tries(scene);
    for s in &all {
        let mut picture = s.draw(hand);
        for v in &mut picture.data {
            *v = (f64::from(*v) * bright).min(255.0) as u8;
        }
        let mut follower = Follower::new();
        let mut seen_small = false;
        for k in 0..PATIENCE {
            let start = Instant::now();
            let t = f64::from(k) / RATE;
            let hands = tracker.follow(&mut follower, &picture, &picture, &[], t);
            took.push(start.elapsed().as_secs_f64() * 1000.0);
            seen_small |= follower.glimpse().is_some();
            if let Some(error) = s.judge(&hands) {
                after.push(f64::from(k + 1));
                errors.push(error * 100.0);
                break;
            }
        }
        glimpsed += usize::from(seen_small);
    }
    let most = |v: &[f64]| v.iter().copied().fold(f64::NAN, f64::max);
    println!(
        "{what:34} {}/{}  after {:3.0} pictures, at most {:3.0}  tips {:4.1} % off  too small to \
         read {glimpsed}  a picture {:5.1} ms, at most {:5.1}",
        after.len(),
        all.len(),
        middle(after.clone()),
        most(&after),
        middle(errors),
        middle(took.clone()),
        most(&took),
    );
}

/// What a picture costs while `count` hands are followed.
fn cost(tracker: &HandTracker, hand: &Hand, count: usize) {
    let mut picture = Scene::new(186.0);
    picture.at = (350.0, 360.0);
    let mut room = picture.draw(hand);
    if count == 2 {
        let other = Scene {
            at: (930.0, 360.0),
            ..picture
        };
        room = other.draw_over(hand, Some(room));
    }
    if count == 0 {
        room = Rgba::from_fn(1280, 720, |x, y| {
            let v = 100 + ((x / 40 + y / 40) % 3) as u8 * 20;
            [v, v, v, 255]
        });
    }
    let mut follower = Follower::new();
    let mut took = Vec::new();
    let mut seen = 0;
    for k in 0..45u32 {
        let start = Instant::now();
        let t = f64::from(k) / RATE;
        seen = tracker.follow(&mut follower, &room, &room, &[], t).len();
        if k >= 15 {
            took.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let mean = took.iter().sum::<f64>() / took.len() as f64;
    let most = took.iter().copied().fold(0.0, f64::max);
    println!("{count} hands, {seen} followed: a picture {mean:5.1} ms, at most {most:5.1} ms");
}

/// The gestures that counted for one person, and whether a pinch drew without being a sign.
fn signs(pictures: &[(f64, HandPose)]) -> (Vec<Gesture>, bool) {
    let mut signs = GestureClassifier::new();
    let (mut counted, mut drew) = (Vec::new(), false);
    for (t, pose) in pictures {
        for r in signs.update(Some(pose), *t) {
            if r.value < 0.5 {
                continue;
            }
            if r.gesture == Gesture::Pinch && signs.only_a_pen() {
                drew = true;
            } else if !counted.contains(&r.gesture) {
                counted.push(r.gesture);
            }
        }
    }
    (counted, drew)
}

fn people(count: u64) {
    let share = |n: usize| n as f64 * 100.0 / count as f64;
    println!("== {count} people who mean nothing: how many made each sign, %");
    for doing in Doing::NOTHING.into_iter().chain(Doing::NEARLY) {
        let all: Vec<_> = (0..count).map(|p| signs(&passes(doing, p))).collect();
        print!("{:18}", format!("{doing:?}"));
        for gesture in Gesture::ALL {
            let n = all.iter().filter(|(c, _)| c.contains(&gesture)).count();
            print!(" {gesture:?} {:.1}", share(n));
        }
        let pen = all.iter().filter(|(_, drew)| *drew).count();
        println!("  only the pen {:.1}", share(pen));
    }
    println!("== {count} people who mean it: how many are read, and how many make another, %");
    for size in [1.0, 0.6] {
        for gesture in Gesture::ALL {
            let all: Vec<_> = (0..count)
                .map(|p| signs(&means(gesture, p, size)).0)
                .collect();
            let right = all.iter().filter(|c| c.contains(&gesture)).count();
            let other = |g: &Gesture| *g != gesture && *g != Gesture::OpenPalm;
            let wrong = all.iter().filter(|c| c.iter().any(other)).count();
            println!(
                "{:12} hand {size}: read {:5.1}, another {:4.1}",
                format!("{gesture:?}"),
                share(right),
                share(wrong)
            );
        }
    }
    let (mut together, mut drawn, mut broken, mut lines) = (0, 0, 0, 0);
    for person in 0..count {
        let mut signs = GestureClassifier::new();
        let (mut before, mut line) = (false, false);
        for (t, pose, on) in draws(person) {
            let read = signs.update(Some(&pose), t);
            let down = read
                .iter()
                .any(|r| r.gesture == Gesture::Pinch && r.value >= 0.5);
            together += usize::from(on);
            drawn += usize::from(on && down);
            broken += usize::from(on && line && !down);
            lines += usize::from(on && !before);
            (before, line) = (on, on && down);
        }
    }
    println!(
        "== drawing: {:.1} % of what is meant is drawn, {broken} of {lines} lines break",
        drawn as f64 * 100.0 / together as f64
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let quick = args.iter().any(|a| a == "--quick");
    let raw = std::fs::read(&args[2]).unwrap();
    let number = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap()) as usize;
    let hand = Hand {
        w: number(0),
        h: number(4),
        px: raw[8..].to_vec(),
    };
    // One thread, as in the app.
    set_default_executor(Executor::SingleThread);
    people(if quick { 200 } else { 2000 });
    let tracker = HandTracker::load(Path::new(&args[1])).unwrap();
    println!("== what a picture costs, 1280x720");
    for count in 0..=2 {
        cost(&tracker, &hand, count);
    }
    println!("== found by following, 1280x720 (metres for an 18.5 cm hand and a 65 degree lens)");
    let far: &[f64] = if quick {
        &[2.0, 3.0, 4.0, 5.0]
    } else {
        &[1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0]
    };
    let at = |metres: f64| Scene::new(185.9 / metres);
    for metres in far {
        let tall = 185.9 / metres;
        followed(
            &tracker,
            &hand,
            &format!("{metres} m, {tall:.0} px"),
            at(*metres),
            1.0,
        );
    }
    println!("== the projector's picture on hand and wall, 3 m");
    let mut lights = vec![("squares", Light::Checks(40.0))];
    if !quick {
        lights.push(("stripes", Light::Stripes(30.0)));
        lights.push(("patches of colour", Light::Blobs));
    }
    for (what, light) in lights {
        followed(&tracker, &hand, what, Scene { light, ..at(3.0) }, 1.0);
    }
    println!("== in the dark, 2 m: as it is, and made as bright as it can be");
    let gains: &[f64] = if quick {
        &[0.08]
    } else {
        &[0.3, 0.15, 0.08, 0.04]
    };
    for gain in gains {
        let dark = Scene {
            gain: *gain,
            noise: 4.0,
            ..at(2.0)
        };
        followed(&tracker, &hand, &format!("{gain} of the light"), dark, 1.0);
        let up = (0.6 / gain).min(5.0);
        followed(
            &tracker,
            &hand,
            &format!("  {up:.1} times brighter"),
            dark,
            up,
        );
    }
}
