//! THROWAWAY, never committed: looks at The room comes apart on a drawn bedroom.
#![allow(clippy::all, clippy::pedantic, clippy::unwrap_used)]
#![allow(clippy::print_stdout, clippy::print_stderr)]
use lumap_core::geom::Vec2;
use lumap_vision::reach::Reach;
use lumap_vision::room_features::{FeatureKind, RoomFeature};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::apart::{ApartLook, RoomApart};
use lumap_vision::room_fx::{Lamp, LightDrive};
use lumap_vision::{Gray, Rgba};
use std::io::Write;

const PW: u32 = 1920;
const PH: u32 = 1080;

struct Room {
    col: Vec<[f32; 3]>,
    rel: Vec<f32>,
}
fn hash(x: i64, y: i64, s: i64) -> f32 {
    let mut h =
        (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ s.wrapping_mul(1442695)) as u64;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}
impl Room {
    fn rect(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: [f32; 3], rel: f32, grain: f32) {
        for y in y0.max(0)..y1.min(PH as i64) {
            for x in x0.max(0)..x1.min(PW as i64) {
                let i = (y * PW as i64 + x) as usize;
                let g = 1.0 + grain * (hash(x / 40, y / 2, 3) - 0.5);
                self.col[i] = c.map(|v| (v * g).clamp(0.0, 1.0));
                self.rel[i] = rel;
            }
        }
        // cast shadow under
        if rel > 0.0 && y1 - y0 > 5 {
            for y in y1.max(0)..(y1 + (rel * 60.0) as i64).min(PH as i64) {
                for x in x0.max(0)..x1.min(PW as i64) {
                    let i = (y * PW as i64 + x) as usize;
                    let k = 0.72 + 0.28 * (y - y1) as f32 / (rel * 60.0);
                    self.col[i] = self.col[i].map(|v| v * k);
                }
            }
        }
    }
    fn disc(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [f32; 3], rel: f32) {
        for y in (cy - ry) as i64..(cy + ry) as i64 {
            for x in (cx - rx) as i64..(cx + rx) as i64 {
                if x < 0 || y < 0 || x >= PW as i64 || y >= PH as i64 {
                    continue;
                }
                let d = ((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2);
                if d < 1.0 {
                    let i = (y * PW as i64 + x) as usize;
                    let s = 1.0 - 0.35 * d;
                    self.col[i] = c.map(|v| v * s);
                    self.rel[i] = rel;
                }
            }
        }
    }
}
fn bedroom(dark: bool) -> Room {
    let wall = if dark {
        [0.17, 0.2, 0.27]
    } else {
        [0.82, 0.79, 0.73]
    };
    let n = (PW * PH) as usize;
    let mut r = Room {
        col: vec![wall; n],
        rel: vec![0.0; n],
    };
    for y in 0..PH {
        for x in 0..PW {
            let g = 0.86
                + 0.14
                    * (1.0
                        - ((x as f32 / PW as f32 - 0.5).powi(2)
                            + (y as f32 / PH as f32 - 0.45).powi(2)));
            let i = (y * PW + x) as usize;
            r.col[i] = r.col[i].map(|v| v * g);
        }
    }
    let white = if dark {
        [0.55, 0.53, 0.5]
    } else {
        [0.93, 0.92, 0.9]
    };
    // door
    r.rect(120, 190, 450, 1080, white, 0.15, 0.0);
    r.rect(
        150,
        220,
        420,
        1080,
        if dark {
            [0.32, 0.22, 0.15]
        } else {
            [0.72, 0.6, 0.46]
        },
        0.05,
        0.25,
    );
    for (a, b) in [(260, 560), (620, 980)] {
        r.rect(
            185,
            a,
            385,
            b,
            if dark {
                [0.27, 0.18, 0.12]
            } else {
                [0.64, 0.52, 0.39]
            },
            0.05,
            0.25,
        );
        r.rect(
            200,
            a + 15,
            370,
            b - 15,
            if dark {
                [0.34, 0.24, 0.16]
            } else {
                [0.74, 0.62, 0.48]
            },
            0.05,
            0.25,
        );
    }
    r.disc(400.0, 640.0, 11.0, 11.0, [0.8, 0.65, 0.3], 0.3);
    // picture
    r.rect(620, 200, 940, 430, [0.12, 0.1, 0.09], 0.12, 0.0);
    r.rect(636, 216, 924, 414, [0.88, 0.86, 0.8], 0.1, 0.0);
    r.rect(660, 240, 900, 390, [0.15, 0.4, 0.5], 0.1, 0.0);
    r.disc(830.0, 290.0, 28.0, 28.0, [0.95, 0.7, 0.25], 0.1);
    for i in 0..240 {
        let h = 330.0 - 40.0 * (i as f32 * 0.03).sin() - 15.0 * (i as f32 * 0.09).cos();
        r.rect(660 + i, h as i64, 661 + i, 390, [0.1, 0.2, 0.18], 0.1, 0.0);
    }
    // shelves with books
    let wood = [0.45, 0.3, 0.18];
    let books = [
        [0.7, 0.15, 0.13],
        [0.12, 0.3, 0.55],
        [0.85, 0.65, 0.2],
        [0.16, 0.42, 0.28],
        [0.85, 0.82, 0.75],
        [0.35, 0.16, 0.4],
        [0.9, 0.42, 0.2],
    ];
    for (sy, s) in [(330i64, 1i64), (560, 2)] {
        r.rect(1180, sy, 1780, sy + 22, wood, 0.55, 0.3);
        let mut x = 1200;
        let mut k = 0;
        while x < 1560 - s * 40 {
            let wd = 18 + (hash(x, s, 1) * 26.0) as i64;
            let ht = 90 + (hash(x, s, 2) * 70.0) as i64;
            r.rect(
                x,
                sy - ht,
                x + wd,
                sy,
                books[(k + s as usize) % 7],
                0.5,
                0.0,
            );
            r.rect(
                x + 3,
                sy - ht + 14,
                x + wd - 3,
                sy - ht + 20,
                [0.8, 0.75, 0.6],
                0.5,
                0.0,
            );
            x += wd + 2;
            k += 1;
        }
    }
    // plant and pot
    r.rect(1640, 260, 1710, 330, [0.75, 0.4, 0.28], 0.6, 0.0);
    for i in 0..26 {
        let a = i as f32 / 26.0 * 3.4 - 0.15;
        let l = 60.0 + 50.0 * hash(i, 5, 5);
        r.disc(
            1675.0 + a.cos() * l * 0.8,
            250.0 - a.sin() * l * 0.8,
            17.0,
            11.0,
            [0.15, 0.42 + 0.15 * hash(i, 1, 1), 0.18],
            0.65,
        );
    }
    // clock-ish vase
    r.disc(1690.0, 505.0, 34.0, 55.0, [0.25, 0.5, 0.6], 0.55);
    // bed: headboard, pillows, blanket
    r.rect(640, 640, 1420, 1080, [0.38, 0.26, 0.18], 0.7, 0.35);
    r.rect(670, 800, 1390, 1080, [0.8, 0.78, 0.76], 0.85, 0.0);
    r.disc(850.0, 800.0, 150.0, 60.0, [0.9, 0.89, 0.88], 0.95);
    r.disc(1210.0, 800.0, 150.0, 60.0, [0.9, 0.89, 0.88], 0.95);
    for i in 0..720 {
        let y = 890 + (14.0 * (i as f32 * 0.02).sin()) as i64;
        let c = if (i / 45) % 2 == 0 {
            [0.2, 0.32, 0.5]
        } else {
            [0.26, 0.4, 0.6]
        };
        r.rect(670 + i, y, 671 + i, 1080, c, 1.0, 0.0);
    }
    // nightstand and lamp
    r.rect(1480, 830, 1740, 1080, wood, 0.75, 0.3);
    r.rect(1500, 850, 1720, 930, [0.52, 0.36, 0.22], 0.75, 0.3);
    r.disc(1610.0, 890.0, 9.0, 9.0, [0.85, 0.8, 0.7], 0.8);
    r.rect(1602, 720, 1618, 830, [0.6, 0.55, 0.45], 0.8, 0.0);
    for i in 0..90 {
        let hw = 45 + i / 2;
        r.rect(
            1610 - hw,
            640 + i,
            1610 + hw,
            641 + i,
            [0.92, 0.84, 0.66],
            0.85,
            0.0,
        );
    }
    r
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str, d: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|i| a.get(i + 1))
            .cloned()
            .unwrap_or(d.into())
    };
    let out = get("--out", "x.png");
    let (w, h): (u32, u32) = match get("--size", "960").as_str() {
        "1920" => (1920, 1080),
        "640" => (640, 360),
        _ => (960, 540),
    };
    let dark = get("--wall", "pale") == "dark";
    let lamps: usize = get("--lamps", "0").parse().unwrap();
    let music = get("--music", "0") == "1";
    let kind = get("--room", "bed");
    let look = ApartLook {
        amount: get("--amount", "0.6").parse().unwrap(),
        wild: get("--wild", "0.5").parse().unwrap(),
        apart: get("--apart", "16").parse().unwrap(),
        own_colours: get("--own", "1") == "1",
        ..ApartLook::default()
    };
    let r = bedroom(dark);
    let photo = if kind == "none" {
        Rgba::new(0, 0)
    } else {
        Rgba::from_fn(PW, PH, |x, y| {
            let c = r.col[(y * PW + x) as usize];
            let g = (hash(x as i64, y as i64, 9) - 0.5) * 6.0;
            let v = |c: f32| (c * 225.0 + g).clamp(0.0, 255.0) as u8;
            let c = if kind == "blank" {
                if dark {
                    [0.17, 0.2, 0.27]
                } else {
                    [0.82, 0.79, 0.73]
                }
            } else {
                c
            };
            [v(c[0]), v(c[1]), v(c[2]), 255]
        })
    };
    let at = |x: u32, y: u32| ((y * PH / h) * PW + x * PW / w) as usize;
    let grey = Gray::from_fn(w, h, |x, y| {
        let c = r.col[at(x, y)];
        ((c[0] + c[1] + c[2]) * 80.0) as u8
    });
    let reach = Reach::whole(w, h);
    let real = kind == "bed";
    let edges = if real {
        reach.room_edges(&grey)
    } else {
        Gray::new(w, h)
    };
    let off = Field::from_fn(w, h, |x, y| {
        if real {
            (r.rel[at(x, y)] + 0.12 * (hash(x as i64 / 9, y as i64 / 9, 4) - 0.5)).max(0.0)
        } else {
            0.0
        }
    });
    let shelf = |id: &str, x0: f64, x1: f64, y: f64| {
        let p = |x: f64, y: f64| Vec2::new(x / 1920.0, y / 1080.0);
        RoomFeature::from_outline(
            id,
            FeatureKind::Ledge,
            vec![p(x0, y), p(x1, y), p(x1, y + 20.0), p(x0, y + 20.0)],
        )
    };
    let feats = if real {
        vec![
            shelf("ledge-1", 1180.0, 1780.0, 325.0),
            shelf("ledge-2", 1180.0, 1780.0, 555.0),
            shelf("ledge-3", 640.0, 1420.0, 636.0),
            shelf("ledge-4", 1480.0, 1740.0, 826.0),
        ]
    } else {
        vec![]
    };
    let empty = Gray::new(w, h);
    let fields = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &edges,
        off_wall: &off,
        steps: &empty,
        unreached: &empty,
        features: &feats,
        photo: &photo,
        blur: None,
        projector_per_px: 1920.0 / w as f32,
        reach: Some(&reach),
    });
    let k = w as f32 / 1920.0;
    let doors = if real {
        vec![
            [120.0 * k, 190.0 * k, 450.0 * k, 1080.0 * k],
            [620.0 * k, 200.0 * k, 940.0 * k, 430.0 * k],
        ]
    } else {
        vec![]
    };
    let mut fx = RoomApart::new(&fields, &photo, &doors, get("--seed", "7").parse().unwrap());
    let from: f64 = get("--from", "0").parse().unwrap();
    let to: f64 = get("--to", "42").parse().unwrap();
    let shots: Vec<f64> = get("--at", "")
        .split(',')
        .filter_map(|v| v.parse().ok())
        .collect();
    let short = get("--short", "0") == "1";
    let film = out.ends_with(".mp4");
    let (vw, vh) = (960u32, 540u32);
    let mut ff = film.then(|| {
        std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                "960x540",
                "-r",
                "30",
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                &get("--crf", "25"),
                "-preset",
                "slow",
                "-movflags",
                "+faststart",
                &out,
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    });
    let lin: Vec<f32> = (0..256).map(|v| (v as f32 / 255.0).powf(2.2)).collect();
    let compose = |f: &Rgba| -> Vec<u8> {
        let mut o = Vec::with_capacity((vw * vh * 3) as usize);
        for y in 0..vh {
            for x in 0..vw {
                let c = if real || kind == "none" {
                    r.col[((y * 2 * PW) + x * 2) as usize]
                } else if dark {
                    [0.17, 0.2, 0.27]
                } else {
                    [0.82, 0.79, 0.73]
                };
                let p = f.get(x * w / vw, y * h / vh);
                let al = p[3] as f32 / 255.0;
                for i in 0..3 {
                    let alb = c[i].powf(1.6);
                    let light = lin[(p[i] as f32 * al) as usize] * 1.15 + 0.004;
                    o.push(((alb * light).min(1.0).powf(1.0 / 2.2) * 255.0) as u8);
                }
            }
        }
        o
    };
    let mut frame = Rgba::default();
    let mut took = vec![];
    let mut most = 0;
    let mut pics = vec![];
    let n = (to * 30.0) as u32;
    let mut si = 0;
    for i in 0..n {
        let t = i as f64 / 30.0;
        let beat = if music {
            (-(t % 0.5) / 0.15).exp() as f32
        } else {
            0.0
        };
        let all = [
            ([0.3, 0.42], [1.0, 0.12, 0.1]),
            ([0.72, 0.62], [0.1, 1.0, 0.3]),
            ([0.52, 0.3], [0.2, 0.35, 1.0]),
        ];
        let ls = all[..lamps]
            .iter()
            .enumerate()
            .map(|(j, (p, c))| {
                let s = (t + j as f64 * 2.3) % 7.0;
                Lamp {
                    number: j as u8,
                    pos: [p[0] * w as f32, p[1] * h as f32],
                    rgb: *c,
                    trigger: 0.0,
                    held: if s > 4.0 && s < 6.0 { 1.0 } else { 0.0 },
                    shake: if s > 2.0 && s < 2.12 { 1.0 } else { 0.0 },
                }
            })
            .collect();
        let d = LightDrive {
            color: [0.2, 0.7, 1.0, 1.0],
            audio: if music {
                (0.6 * beat + 0.25) * 0.5
            } else {
                0.0
            },
            raw_beat: beat,
            lamps: ls,
            t,
            dt: 1.0 / 30.0,
            ..LightDrive::default()
        };
        let s = std::time::Instant::now();
        if short {
            fx.short(&mut frame, &fields, (t / 6.0) as f32, &d.lamps);
        } else {
            fx.render(&mut frame, &fields, &d, &look);
        }
        took.push(s.elapsed().as_secs_f64() * 1000.0);
        most = most.max(fx.cost().0);
        if let Some(f) = &mut ff {
            if t >= from {
                f.stdin
                    .as_mut()
                    .unwrap()
                    .write_all(&compose(&frame))
                    .unwrap();
            }
        }
        if si < shots.len() && t >= shots[si] {
            pics.push(compose(&frame));
            si += 1;
        }
    }
    if let Some(mut f) = ff {
        drop(f.stdin.take());
        f.wait().unwrap();
    }
    let g = |i: usize| {
        lumap_vision::room_fx::apart::TT[i].load(std::sync::atomic::Ordering::Relaxed) as f64
            / 1e6
            / n as f64
    };
    println!(
        "  mean ms: move {:.1}, dots {:.1}, bend {:.1}, bloom {:.1}",
        g(0),
        g(1) - g(2) - g(3),
        g(2),
        g(3)
    );
    if get("--fire", "0") == "1" {
        let mut f = lumap_vision::room_fx::Fireflies::new(&fields, 4);
        let people = Gray::new(w, h);
        let mut ms = vec![];
        for _ in 0..200 {
            let d = lumap_vision::room_fx::Drive {
                fields: &fields,
                people: &people,
                lamps: Default::default(),
                trigger: 0.0,
                audio: 0.0,
                beat: 0.0,
                raw_beat: 0.0,
                intensity: 0.75,
                respect_clutter: true,
                real_dt: None,
            };
            let s = std::time::Instant::now();
            f.step(&d, 1.0 / 30.0);
            f.render(&mut frame, [1.0, 0.8, 0.3, 1.0], &d);
            ms.push(s.elapsed().as_secs_f64() * 1000.0);
        }
        ms.sort_by(f64::total_cmp);
        println!("  fireflies for comparison: median {:.1} ms", ms[100]);
    }
    took.sort_by(f64::total_cmp);
    println!("{out}: {w}x{h} median {:.1} p95 {:.1} worst {:.1} ms, most {} Mpx writes {:.1} per px, {} MB", took[took.len() / 2], took[took.len() * 95 / 100], took[took.len() - 1], most as f32 / 1e6, most as f32 / (w * h) as f32, fx.cost().1 / 1_000_000);
    if !pics.is_empty() {
        let g = 6usize;
        let (sw, sh) = (vw as usize, vh as usize);
        let rows = pics.len().div_ceil(2);
        let (iw, ih) = (sw * 2 + g, rows * (sh + g) - g);
        let mut img = vec![60u8; iw * ih * 3];
        for (j, p) in pics.iter().enumerate() {
            let (ox, oy) = ((j % 2) * (sw + g), (j / 2) * (sh + g));
            for y in 0..sh {
                let a = ((oy + y) * iw + ox) * 3;
                img[a..a + sw * 3].copy_from_slice(&p[y * sw * 3..(y + 1) * sw * 3]);
            }
        }
        let mut c = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                &format!("{iw}x{ih}"),
                "-i",
                "-",
                "-frames:v",
                "1",
                &out,
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(&img).unwrap();
        c.wait().unwrap();
    }
}
