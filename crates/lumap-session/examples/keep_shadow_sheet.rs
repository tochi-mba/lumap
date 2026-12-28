//! Draws *Keep your shadow* in the drawn room to four sheets, with drawn people, and says how
//! long a frame took: `keep_shadow_sheet C:/some/folder`.

use anyhow::{Context, Result};
use lumap_session::room::fields::fields_for;
use lumap_session::scan::drawn_scan;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::{apply_clutter_mask, Drive, KeepShadow, Lamp, Lamps, ShadowWatch};
use lumap_vision::testroom::DrawnRoom;
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const SIZE: (u32, u32) = (960, 540);
const DT: f32 = 1.0 / 30.0;
const GREEN: [f32; 4] = [0.25, 1.0, 0.5, 1.0];

type Limb = ([f32; 2], [f32; 2], f32);

/// Somebody at `x` with their feet at the foot of the wall, in one of four poses.
fn somebody(mask: &mut Gray, x: f32, tall: f32, pose: usize) {
    let arms: [[[f32; 2]; 4]; 4] = [
        [[-0.2, 0.92], [-0.3, 1.08], [0.2, 0.92], [0.3, 1.08]],
        [[-0.21, 0.64], [-0.09, 0.53], [0.21, 0.64], [0.09, 0.53]],
        [[-0.17, 0.62], [-0.2, 0.46], [0.22, 0.88], [0.17, 1.05]],
        [[-0.24, 0.78], [-0.42, 0.79], [0.24, 0.78], [0.42, 0.79]],
    ];
    let [le, lh, re, rh] = arms[pose % 4];
    let limbs: [Limb; 11] = [
        ([0.0, 0.92], [0.0, 0.94], 0.066),
        ([0.0, 0.86], [0.0, 0.8], 0.035),
        ([-0.05, 0.76], [-0.03, 0.54], 0.07),
        ([0.05, 0.76], [0.03, 0.54], 0.07),
        ([-0.05, 0.5], [-0.1, 0.03], 0.043),
        ([0.05, 0.5], [0.1, 0.03], 0.043),
        ([-0.09, 0.78], le, 0.032),
        (le, lh, 0.028),
        ([0.09, 0.78], re, 0.032),
        (re, rh, 0.028),
        ([-0.1, 0.02], [-0.14, 0.02], 0.02),
    ];
    let foot = SIZE.1 as f32 * 0.97;
    for (i, px) in mask.data.iter_mut().enumerate() {
        let (cx, cy) = (i as u32 % SIZE.0, i as u32 / SIZE.0);
        let at = [(cx as f32 - x) / tall, (foot - cy as f32) / tall];
        if limbs.iter().any(|(a, b, r)| {
            let ab = [b[0] - a[0], b[1] - a[1]];
            let t =
                ((at[0] - a[0]) * ab[0] + (at[1] - a[1]) * ab[1]) / (ab[0].powi(2) + ab[1].powi(2));
            let t = t.clamp(0.0, 1.0);
            (at[0] - a[0] - ab[0] * t).hypot(at[1] - a[1] - ab[1] * t) < *r
        }) {
            *px = 255;
        }
    }
}

struct Stage {
    fields: Arc<RoomFields>,
    keep: KeepShadow,
    lamps: Lamps,
    music: bool,
    color: [f32; 4],
    frame: u32,
    shots: Vec<Rgba>,
    took: Vec<f64>,
}

impl Stage {
    fn new(fields: &Arc<RoomFields>, color: [f32; 4]) -> Self {
        Self {
            fields: Arc::clone(fields),
            keep: KeepShadow::new(fields, 0x5eed_0005),
            lamps: Lamps::default(),
            music: false,
            color,
            frame: 0,
            shots: Vec::new(),
            took: Vec::new(),
        }
    }

    /// Goes on for `seconds` with `people` there; a picture at each of `at` seconds of it.
    fn run(&mut self, people: Option<&Gray>, seconds: f32, at: &[f32]) {
        let nobody = Gray::new(SIZE.0, SIZE.1);
        let mut out = Rgba::default();
        for i in 0..(seconds / DT) as u32 {
            let beat = if self.music {
                (-((self.frame % 15) as f32) * DT / 0.15).exp()
            } else {
                0.0
            };
            let drive = Drive {
                lamps: self.lamps,
                audio: beat * 0.6,
                beat: beat * 0.6,
                raw_beat: beat,
                ..Drive::quiet(&self.fields, people.unwrap_or(&nobody), 0.75)
            };
            let started = Instant::now();
            self.keep.watch(ShadowWatch {
                camera: people.is_some(),
                ..ShadowWatch::default()
            });
            self.keep.step(&drive, DT);
            self.keep.render(&mut out, self.color, &drive);
            self.took.push(started.elapsed().as_secs_f64() * 1000.0);
            self.frame += 1;
            if at.iter().any(|t| (t / DT) as u32 == i) {
                let mut shot = out.clone();
                apply_clutter_mask(&mut shot, &self.fields, true);
                // Whoever stands there is in the way of the light.
                if let Some(people) = people {
                    for (px, p) in shot.data.chunks_exact_mut(4).zip(&people.data) {
                        if *p > 0 {
                            px.fill(0);
                        }
                    }
                }
                self.shots.push(shot);
            }
        }
    }

    #[allow(clippy::print_stdout)]
    fn save(mut self, folder: &std::path::Path, name: &str) -> Result<()> {
        let down = (self.shots.len() as u32).div_ceil(3);
        let (w, h) = SIZE;
        let mut sheet =
            image::RgbImage::from_pixel(3 * w + 12, down * (h + 6), image::Rgb([60; 3]));
        for (i, shot) in (0u32..).zip(&self.shots) {
            let (left, top) = (i % 3 * (w + 6), i / 3 * (h + 6));
            for (k, p) in (0u32..).zip(shot.data.chunks_exact(4)) {
                let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
                let c = image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]);
                sheet.put_pixel(left + k % w, top + k / w, c);
            }
        }
        sheet.save(folder.join(format!("{name}.png")))?;
        self.took.sort_by(f64::total_cmp);
        let n = self.took.len();
        println!(
            "{name}: {:.1} ms a frame, 19 in 20 under {:.1}, {:.1} at worst",
            self.took[n / 2],
            self.took[n * 19 / 20],
            self.took[n - 1]
        );
        Ok(())
    }
}

fn main() -> Result<()> {
    let folder = PathBuf::from(std::env::args().nth(1).context("name a folder")?);
    std::fs::create_dir_all(&folder)?;
    let scan = Arc::new(drawn_scan("left", DrawnRoom::shelves(1.5).scan()));
    let fields = fields_for(&scan, SIZE);
    let mask = |people: &[(f32, f32, usize)]| {
        let mut out = Gray::new(SIZE.0, SIZE.1);
        for (x, tall, pose) in people {
            somebody(&mut out, *x, *tall, *pose);
        }
        out
    };

    let mut pose = Stage::new(&fields, GREEN);
    let two = mask(&[(390.0, 330.0, 0), (525.0, 215.0, 0)]);
    pose.run(Some(&two), 11.2, &[1.0, 6.6, 8.3, 9.5]);
    pose.run(
        None,
        24.0,
        &[0.5, 8.0, 8.4, 8.8, 10.2, 13.5, 15.5, 17.6, 23.0],
    );
    pose.save(&folder, "pose")?;

    let mut alone = Stage::new(&fields, GREEN);
    alone.run(None, 45.0, &[0.9, 3.5, 6.0, 9.0, 12.0, 44.0]);
    alone.save(&folder, "nobody")?;

    let mut lamps = Stage::new(&fields, GREEN);
    let standing = [
        ([190.0, 390.0], [1.0, 0.25, 0.35]),
        ([490.0, 140.0], [0.25, 0.5, 1.0]),
        ([790.0, 420.0], [1.0, 0.7, 0.15]),
    ];
    for n in 1..=3 {
        lamps.lamps = (0u8..)
            .zip(standing)
            .take(n)
            .map(|(number, (pos, rgb))| Lamp {
                number,
                pos,
                rgb,
                ..Lamp::default()
            })
            .collect();
        lamps.run(None, 6.0, &[5.9]);
    }
    lamps.save(&folder, "lamps")?;

    let mut party = Stage::new(&fields, [1.0, 0.35, 0.75, 1.0]);
    party.music = true;
    let first = [
        (170.0, 320.0, 0),
        (340.0, 300.0, 1),
        (500.0, 340.0, 2),
        (680.0, 330.0, 3),
        (840.0, 210.0, 0),
    ];
    let second = first.map(|(x, tall, pose)| (960.0 - x, tall, pose + 1));
    for people in [first, second] {
        party.run(Some(&mask(&people)), 11.4, &[6.5]);
        party.run(None, 26.0, &[0.8, 11.0, 25.0]);
    }
    party.save(&folder, "party")
}
