//! Draws the join screen and the games' tiles on three shapes of wall to sheets, to look at
//! with your own eyes.
//!
//! ```text
//! cargo run --release -p lumap-session --example join_sheet -- C:/some/folder
//! ```

use anyhow::{Context, Result};
use image::{imageops, Rgba, RgbaImage};
use lumap_core::arcade::{
    ArcadeInput, Demo, Difficulty, GameKind, Held, Join, JoinCode, JoinList, Joiner, RoomGame,
};
use lumap_core::game::{build_stage_kit, flatten_corners, StageKit, StageSurface};
use lumap_core::project::demo_project;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const GAP: u32 = 8;
const GREY: Rgba<u8> = Rgba([60, 60, 60, 255]);

/// A room of `boxes` (`[x, y, w, h]`) on a picture `w` by `h`.
fn room(w: u32, h: u32, boxes: &[[f32; 4]]) -> StageKit {
    let mut kit = build_stage_kit(&demo_project());
    kit.projectors.clear();
    kit.canvas_width = w;
    kit.canvas_height = h;
    kit.controller_location = None;
    let surface = |(i, &[x, y, w, h]): (usize, &[f32; 4])| {
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        StageSurface {
            id: format!("s{i}"),
            name: format!("s{i}"),
            output_id: "left".into(),
            role: "wall".into(),
            role_auto: false,
            bounds: [x, y, w, h],
            corners,
            corners_flat: flatten_corners(&corners),
            masks: Vec::new(),
            aspect_ratio: 1.0,
        }
    };
    kit.surfaces = boxes.iter().enumerate().map(surface).collect();
    kit
}

fn list(players: &[(u8, &str, Held, bool)], waiting: usize, code: bool) -> JoinList {
    let joiner = |&(seat, name, held, here): &(u8, &str, Held, bool)| Joiner {
        seat,
        name: name.into(),
        held,
        holding: false,
        pressed: false,
        here,
    };
    let link = "http://192.168.1.23:8080/g/7Qm2vXc9TfKp";
    let code = lumap_control::web::qr_modules(link).filter(|_| code);
    JoinList {
        players: players.iter().map(joiner).collect(),
        waiting,
        code: code.map(|(side, dark)| Arc::new(JoinCode { side, dark })),
        note: None,
        calm: false,
    }
}

fn drawn(game: &dyn RoomGame, tall: u32) -> RgbaImage {
    let (w, h) = game.frame_size();
    let size = ((w * tall / h.max(1)).max(8), tall);
    let mut out = RgbaImage::new(size.0, size.1);
    game.render_rgba(size.0, size.1, &mut out);
    out
}

fn sheet(shots: &[RgbaImage], across: u32) -> RgbaImage {
    let (w, h) = shots.first().map_or((1, 1), RgbaImage::dimensions);
    let down = (shots.len() as u32).div_ceil(across);
    let size = (across * (w + GAP) + GAP, down * (h + GAP) + GAP);
    let mut out = RgbaImage::from_pixel(size.0, size.1, GREY);
    for (i, shot) in shots.iter().enumerate() {
        let (x, y) = (i as u32 % across, i as u32 / across);
        let (x, y) = (GAP + x * (w + GAP), GAP + y * (h + GAP));
        imageops::replace(&mut out, shot, i64::from(x), i64::from(y));
    }
    out
}

/// The moments of joining, one after another.
fn joining(kit: &StageKit, tall: u32) -> Vec<RgbaImage> {
    let pads = [
        (1, "Ana", Held::Pad, true),
        (2, "Pad 2", Held::Pad, true),
        (3, "Phone 3", Held::Phone, true),
        (4, "Keys", Held::Keys, true),
        (5, "", Held::Pad, true),
        (6, "Maximilian", Held::Pad, true),
        (7, "Phone 7", Held::Phone, true),
        (8, "Bo", Held::Pad, true),
    ];
    let mut away = pads[..3].to_vec();
    away[1].3 = false;
    let mut ready = list(&pads[..3], 0, true);
    ready.players[0].holding = true;
    let mut told = list(&pads[..2], 1, true);
    told.note = Some("Pad 4 is a lamp here".into());
    // What the wall is told, and for how long.
    let moments = [
        (list(&[], 0, false), 1.0),
        (list(&[], 3, true), 1.0),
        (list(&pads[..1], 0, true), 0.9),
        (list(&pads[..2], 1, true), 1.0),
        (list(&pads[..3], 0, true), 0.4),
        (ready, 0.5),
        (list(&away, 0, true), 3.0),
        (told, 1.0),
        (list(&pads, 0, true), 3.0),
        (list(&pads, 0, false), 3.0),
        (list(&[], 0, true), 70.0),
    ];
    moments
        .into_iter()
        .map(|(who, seconds)| {
            let game = GameKind::LightChase.build(kit, Difficulty::Normal);
            let mut join = Join::new(game, kit);
            for _ in 0..(seconds * 60.0) as u32 {
                join.meet(&who);
                join.step(1.0 / 60.0, ArcadeInput::default());
            }
            drawn(&join, tall)
        })
        .collect()
}

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).context("name a folder")?;
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder)?;
    let mut say = std::io::stdout();
    let wall = [
        [0.04, 0.2, 0.17, 0.3],
        [0.28, 0.12, 0.14, 0.25],
        [0.5, 0.2, 0.22, 0.32],
        [0.8, 0.16, 0.15, 0.36],
        [0.1, 0.62, 0.22, 0.18],
        [0.66, 0.64, 0.22, 0.16],
    ];
    let shapes = [
        ("wall", room(1920, 1080, &wall), 540, 3),
        ("door", room(520, 1200, &[[0.03, 0.02, 0.94, 0.96]]), 900, 6),
        ("shelf", room(1600, 320, &[[0.02, 0.1, 0.96, 0.8]]), 240, 2),
    ];
    for (name, kit, tall, across) in &shapes {
        let path = folder.join(format!("join-{name}.png"));
        sheet(&joining(kit, *tall), *across).save(&path)?;
        writeln!(say, "{}", path.display())?;
        let mut tiles = Vec::new();
        for kind in GameKind::ALL {
            let mut demo = Demo::of(kind, kit);
            let began = Instant::now();
            for moment in 0..4 {
                for _ in 0..if moment == 0 { 3 } else { 1 } {
                    demo.play(1.7);
                }
                let (rgba, [w, h]) = demo.picture(280);
                tiles.push(RgbaImage::from_raw(w, h, rgba).context("a whole picture")?);
            }
            let each = began.elapsed().as_secs_f64() * 1000.0 / 6.0;
            writeln!(
                say,
                "{name} {kind:?}: {each:.1} ms for 1.7 s of play, score {}",
                demo.score()
            )?;
        }
        let path = folder.join(format!("tiles-{name}.png"));
        sheet(&tiles, 4).save(&path)?;
        writeln!(say, "{}", path.display())?;
    }
    Ok(())
}
