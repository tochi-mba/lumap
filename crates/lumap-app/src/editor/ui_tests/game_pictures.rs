//! Pictures of the room games for people to look at: each game's start, the middle of play and
//! its end on a made-up room, a strip of frames to make a film of, the table of a party, and
//! the Game card. A simple bot plays. They are drawn only when `LUMAP_PICTURES` names a folder
//! for them, as GitHub does on `todos/` branches.

use super::*;
use image::{imageops, RgbaImage};
use lumap_core::arcade::{
    ArcadeInput, Dark, Difficulty, GameKind, HeardBeat, Held, Night, NightMode, OwnGame, PadAim,
    RoomGame,
};
use lumap_core::game::{build_stage_kit, flatten_corners, StageFeature, StageKit, StageSurface};

/// The size of a picture, and of the smaller one the bot plays by.
const BIG: (u32, u32) = (960, 540);
const SMALL: (u32, u32) = (480, 270);
/// Seconds a step plays: the bot looks this often.
const DT: f32 = 0.05;
/// The frames of a film strip, in rows of eight.
const STRIP: u32 = 64;

type Quad = [[f32; 2]; 4];

const ROOM: [Quad; 7] = [
    [[0.06, 0.20], [0.22, 0.17], [0.23, 0.46], [0.07, 0.47]],
    [[0.30, 0.13], [0.43, 0.13], [0.43, 0.36], [0.30, 0.36]],
    [[0.52, 0.22], [0.72, 0.20], [0.73, 0.50], [0.53, 0.50]],
    [[0.81, 0.16], [0.95, 0.19], [0.94, 0.52], [0.80, 0.49]],
    [[0.10, 0.62], [0.30, 0.62], [0.31, 0.78], [0.09, 0.78]],
    [[0.41, 0.60], [0.60, 0.61], [0.60, 0.77], [0.40, 0.78]],
    [[0.72, 0.65], [0.90, 0.64], [0.92, 0.78], [0.71, 0.79]],
];
/// Things in the way of the light, upright: they stay dark.
const CLUTTER: [f32; 4] = [0.455, 0.16, 0.05, 0.34];

fn folder() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LUMAP_PICTURES")?);
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

fn kit() -> StageKit {
    let mut kit = build_stage_kit(&demo_project());
    kit.projectors.clear();
    kit.canvas_width = 1920;
    kit.canvas_height = 1080;
    kit.controller_location = None;
    kit.surfaces = ROOM
        .iter()
        .enumerate()
        .map(|(i, &corners)| {
            let low = |k: usize| corners.iter().map(|c| c[k]).fold(1.0_f32, f32::min);
            let high = |k: usize| corners.iter().map(|c| c[k]).fold(0.0_f32, f32::max);
            StageSurface {
                id: format!("s{i}"),
                name: format!("s{i}"),
                output_id: "left".into(),
                role: "wall".into(),
                role_auto: false,
                bounds: [low(0), low(1), high(0) - low(0), high(1) - low(1)],
                corners,
                corners_flat: flatten_corners(&corners),
                masks: Vec::new(),
                aspect_ratio: 1.0,
            }
        })
        .collect();
    let [x, y, w, h] = CLUTTER;
    kit.room_features = vec![StageFeature {
        id: "clutter-1".into(),
        kind: "clutter".into(),
        output_id: "left".into(),
        outline_flat: vec![x, y, x + w, y, x + w, y + h, x, y + h],
        keep_dark: true,
        score: 0.1,
    }];
    kit
}

/// The point `u` across and `v` down a surface.
fn at(q: &Quad, u: f32, v: f32) -> [f32; 2] {
    let mix =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    mix(mix(q[0], q[1], u), mix(q[3], q[2], u), v)
}

/// The light at a place of the small picture, added up over the three colours.
fn glow(buf: &[u8], p: [f32; 2]) -> i32 {
    colour_at(buf, p).into_iter().sum()
}

fn colour_at(buf: &[u8], p: [f32; 2]) -> [i32; 3] {
    let x = ((p[0] * SMALL.0 as f32) as u32).min(SMALL.0 - 1);
    let y = ((p[1] * SMALL.1 as f32) as u32).min(SMALL.1 - 1);
    let i = ((y * SMALL.0 + x) * 4) as usize;
    [buf[i], buf[i + 1], buf[i + 2]].map(i32::from)
}

/// The middle of what is nearly white below `top`.
fn white(buf: &[u8], top: f32) -> Option<[f32; 2]> {
    let (mut n, mut x, mut y) = (0.0f32, 0.0, 0.0);
    for row in (top * SMALL.1 as f32) as u32..SMALL.1 {
        for col in 0..SMALL.0 {
            let i = ((row * SMALL.0 + col) * 4) as usize;
            if buf[i..i + 3].iter().all(|&c| c > 244) {
                (n, x, y) = (n + 1.0, x + col as f32, y + row as f32);
            }
        }
    }
    (n > 0.0).then(|| [x / n / SMALL.0 as f32, y / n / SMALL.1 as f32])
}

#[derive(Default)]
struct Bot {
    seen: Vec<usize>,
    lit: [bool; 7],
    quiet: f32,
    next: usize,
    wait: f32,
    pick: usize,
}

impl Bot {
    /// What Player 1 does with the picture, `t` seconds into the game.
    fn think(&mut self, kind: GameKind, game: &Night, buf: &[u8], t: f32) -> ArcadeInput {
        let mut input = ArcadeInput::default();
        let mut go = |p: [f32; 2]| {
            input.pointer_x = Some(p[0]);
            input.pointer_y = Some(p[1]);
        };
        self.wait -= DT;
        match kind {
            GameKind::RoomBreaker => {
                if let Some(p) = white(buf, 0.5) {
                    go(p);
                }
                input.launch = game.hud().waiting_launch;
            }
            GameKind::LightChase => {
                if let Some(p) = white(buf, 0.12) {
                    go(p);
                }
            }
            GameKind::EchoTheRoom => {
                if let Some((p, press)) = self.echo(buf) {
                    go(p);
                    input.launch = press;
                }
            }
            GameKind::CoolWall => {
                if self.wait <= 0.0 {
                    let heat = |i: &usize| glow(buf, at(&ROOM[*i], 0.15, 0.2));
                    self.pick = (0..7).min_by_key(heat).unwrap_or(0);
                    self.wait = 0.5;
                }
                go(at(&ROOM[self.pick], 0.5, 0.55));
            }
            GameKind::PaintTheRoom => {
                let order = [5, 2, 3, 6, 4, 0, 1];
                go(at(&ROOM[order[(t / 2.6) as usize % 7]], 0.5, 0.5));
            }
            GameKind::BeatCatch => {
                // Under the lowest note in sight.
                let spots = ROOM.iter().flat_map(|q| [0.25, 0.5, 0.75].map(|u| (q, u)));
                let low = spots.filter_map(|(q, u)| {
                    let mut heights = (4..84).rev().map(|k| k as f32 / 100.0);
                    let v = heights.find(|&v| glow(buf, at(q, u, v)) > 560)?;
                    Some((v, at(q, u, 0.86)))
                });
                if let Some((v, p)) = low.max_by(|a, b| a.0.total_cmp(&b.0)) {
                    go(p);
                    input.launch = v > 0.83;
                }
                let beats = f64::from(t) * 110.0 / 60.0;
                input.beat = Some(HeardBeat {
                    since: (beats.fract() * 60.0 / 110.0) as f32,
                    bpm: 110.0,
                    in_bar: (beats as u64 % 4) as u8,
                });
            }
            GameKind::PassItOn => {
                // Handed on every second and a half.
                if self.wait <= 0.0 {
                    input.launch = true;
                    self.wait = 1.5;
                }
            }
            GameKind::MoteFetch => {
                let aims = [5, 2, 0, 6, 3, 1];
                if game.hud().waiting_launch {
                    go(at(&ROOM[aims[self.pick % aims.len()]], 0.5, 0.0));
                    if self.wait <= -0.9 {
                        input.launch = true;
                        self.pick += 1;
                        self.wait = 0.0;
                    }
                } else {
                    self.wait = 0.0;
                }
            }
            GameKind::OwnGame => {
                let gold = |q: &&Quad| {
                    let [r, g, b] = colour_at(buf, at(q, 0.2, 0.25));
                    r > 70 && g > 55 && b < 60
                };
                if let Some(q) = ROOM.iter().find(gold) {
                    go(at(q, 0.5, 0.5));
                }
                input.launch = ((t / DT) as u32).is_multiple_of(4);
            }
        }
        input
    }

    /// Watches the flashes, then goes through them in order: where to, and whether to press.
    fn echo(&mut self, buf: &[u8]) -> Option<([f32; 2], bool)> {
        let lit: [bool; 7] = std::array::from_fn(|i| glow(buf, at(&ROOM[i], 0.2, 0.25)) > 190);
        self.quiet += DT;
        let before = std::mem::replace(&mut self.lit, lit);
        if self.next == 0 {
            for i in (0..7).filter(|&i| lit[i] && !before[i]) {
                self.seen.push(i);
                self.quiet = 0.0;
            }
            if self.quiet > 1.3 && !self.seen.is_empty() {
                (self.next, self.wait) = (1, 0.5);
            }
        }
        if self.next == 0 {
            return None;
        }
        let Some(&goal) = self.seen.get(self.next - 1) else {
            self.seen.clear();
            (self.next, self.quiet) = (0, 0.0);
            return None;
        };
        let press = self.wait <= 0.0;
        if press {
            self.next += 1;
            self.wait = 0.55;
        }
        Some((at(&ROOM[goal], 0.6, 0.6), press))
    }
}

/// How the room itself looks, faintly lit: a wall, what is mapped on it, and the clutter.
fn room_at(x: f32, y: f32) -> [u8; 3] {
    let inside = |q: &Quad| {
        (0..4).all(|i| {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0.0
        })
    };
    let [cx, cy, w, h] = CLUTTER;
    if (cx..cx + w).contains(&x) && (cy..cy + h).contains(&y) {
        [12, 11, 12]
    } else if ROOM.iter().any(inside) {
        [40, 37, 36]
    } else {
        [24, 22, 23]
    }
}

/// The game's light on the room.
fn shot(game: &Night, dark: &mut Dark, (w, h): (u32, u32)) -> RgbaImage {
    let mut light = vec![0u8; (w * h * 4) as usize];
    game.render_rgba(w, h, &mut light);
    dark.put_out(w, h, &mut light);
    let mut image = RgbaImage::from_raw(w, h, light).unwrap();
    for (x, y, px) in image.enumerate_pixels_mut() {
        let wall = room_at(x as f32 / w as f32, y as f32 / h as f32);
        for (c, add) in px.0.iter_mut().zip(wall) {
            *c = c.saturating_add(add);
        }
        px.0[3] = 255;
    }
    image
}

/// The others wander: their sticks go round, each at their own pace.
fn crowd(input: &mut ArcadeInput, players: usize, t: f32) {
    let aim = |p: usize| {
        let k = t * (0.7 + 0.23 * p as f32) + 1.9 * p as f32;
        PadAim {
            axis_x: k.cos(),
            axis_y: (1.3 * k).sin(),
            launch: ((t / DT) as usize).is_multiple_of(9 + p),
        }
    };
    input.player2 = (players > 1).then(|| aim(1));
    for (i, more) in input.more.iter_mut().enumerate() {
        *more = (players > i + 2).then(|| aim(i + 2));
    }
}

/// Plays `game` and saves its pictures as `<number> <title> - start`, `- play`, `- end` and the
/// strip of frames.
fn film(number: u32, title: &str, mut game: Night, kind: GameKind, players: usize) {
    let Some(dir) = folder() else {
        return;
    };
    let save = |image: &RgbaImage, what: &str| {
        let name = format!("{number:02} {title} - {what}.png");
        image.save(dir.join(name)).unwrap();
    };
    let mut dark = Dark::of(&kit());
    let mut bot = Bot::default();
    let mut strip = RgbaImage::new(SMALL.0 * 8, SMALL.1 * STRIP / 8);
    let mut buf = vec![0u8; (SMALL.0 * SMALL.1 * 4) as usize];
    let mut frames = 0;
    for step in 0..2400u32 {
        let t = step as f32 * DT;
        game.render_rgba(SMALL.0, SMALL.1, &mut buf);
        let mut input = match step {
            0..20 => ArcadeInput::default(),
            20 => ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
            _ => bot.think(kind, &game, &buf, t),
        };
        crowd(&mut input, players, t);
        // Several have a controller each.
        let held = if players > 1 { Held::Pad } else { Held::Keys };
        input.held = held;
        if step < 20 {
            // They are here and have not pressed.
            input.player2 = input.player2.map(|_| PadAim::default());
            for more in input.more.iter_mut().flatten() {
                *more = PadAim::default();
            }
        }
        game.step(DT, input);
        let _ = (game.take_sounds(), game.take_rumble());
        if step == 15 {
            save(&shot(&game, &mut dark, BIG), "start");
        }
        if step == 300 {
            save(&shot(&game, &mut dark, BIG), "play");
        }
        if step >= 240 && step.is_multiple_of(2) && frames < STRIP {
            let small = shot(&game, &mut dark, SMALL);
            let (col, row) = (frames % 8 * SMALL.0, frames / 8 * SMALL.1);
            imageops::replace(&mut strip, &small, i64::from(col), i64::from(row));
            frames += 1;
        }
        if game.hud().game_over && step > 310 {
            break;
        }
    }
    // Past the winner's flash, while no press counts.
    for _ in 0..20 {
        let held = if players > 1 { Held::Pad } else { Held::Keys };
        game.step(
            DT,
            ArcadeInput {
                held,
                ..ArcadeInput::default()
            },
        );
    }
    save(&shot(&game, &mut dark, BIG), "end");
    save(&strip, "strip");
}

fn single(number: u32, kind: GameKind, players: usize) {
    let game = Night::new(kind, &kit(), Difficulty::Normal, NightMode::Single, 1);
    film(number, kind.title(), game, kind, players);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_room_breaker() {
    single(1, GameKind::RoomBreaker, 1);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_light_chase() {
    single(2, GameKind::LightChase, 4);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_echo_the_room() {
    single(3, GameKind::EchoTheRoom, 1);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_cool_wall() {
    single(4, GameKind::CoolWall, 4);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_paint_the_room() {
    single(5, GameKind::PaintTheRoom, 4);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_beat_catch() {
    single(6, GameKind::BeatCatch, 2);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_pass_it_on() {
    single(9, GameKind::PassItOn, 1);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_mote_fetch() {
    single(7, GameKind::MoteFetch, 1);
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_a_game_of_ones_own() {
    let [whack, ..] = OwnGame::starting_points();
    let mode = NightMode::Single;
    let game = Night::own(&whack, &kit(), Difficulty::Normal, mode, 1);
    film(8, "Your own game", game, GameKind::OwnGame, 2);
}

/// The table after the first round of a party of four.
#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_a_party() {
    let Some(dir) = folder() else {
        return;
    };
    let kind = GameKind::PaintTheRoom;
    let mut game = Night::new(kind, &kit(), Difficulty::Normal, NightMode::Party, 5);
    let mut buf = vec![0u8; (SMALL.0 * SMALL.1 * 4) as usize];
    let mut bot = Bot::default();
    for step in 0..1600u32 {
        let t = step as f32 * DT;
        let over = game.hud().game_over;
        let mut input = if over {
            ArcadeInput::default()
        } else {
            game.render_rgba(SMALL.0, SMALL.1, &mut buf);
            bot.think(kind, &game, &buf, t)
        };
        if !over {
            crowd(&mut input, 4, t);
            input.launch = step == 0;
        }
        game.step(DT, input);
        if game.hud().night.is_some_and(|n| n.next.is_some()) {
            break;
        }
    }
    // Player 1 has a controller.
    let held = Held::Pad;
    game.step(
        DT,
        ArcadeInput {
            held,
            ..ArcadeInput::default()
        },
    );
    let image = shot(&game, &mut Dark::of(&kit()), BIG);
    image.save(dir.join("09 Party - table.png")).unwrap();
}

/// The Game card before a game, with a game of one's own open, and while one is played.
#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_the_game_card() {
    use crate::editor::panels::steps::own_game::MAKE_YOUR_OWN;
    let Some(dir) = folder() else {
        return;
    };
    let _settings = settings_guard();
    let mut editor = Editor::new(demo_project(), None);
    let [.., away, _] = OwnGame::starting_points();
    editor.add_own_game(away);
    // With the show's own renderer, for without it the canvas stays black.
    let gpu = pad_pictures::with_the_shows_renderer();
    let mut app = app(editor);
    app.surface_format = gpu.target_format;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(gpu))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Interactive");
    let save = |h: &mut Harness<'static, LumapApp>, name: &str| {
        h.render().unwrap().save(dir.join(name)).unwrap();
    };
    // Each tile's game is played to its first picture.
    h.run_steps(400);
    save(&mut h, "10 Game card.png");
    let mut low = pad_cards_tests::sony(2);
    low.state.battery = Some("Low");
    let pads = [pad_cards_tests::sony(0), pad_cards_tests::sony(1), low];
    h.state_mut().editor.set_pads(&pads);
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    h.run_steps(60);
    save(&mut h, "10 Game card - three controllers, wide.png");
    h.set_size(egui::Vec2::new(900.0, 900.0));
    h.run_steps(60);
    save(&mut h, "10 Game card - narrow.png");
    h.set_size(egui::Vec2::new(1400.0, 900.0));
    h.run_steps(30);
    click(&mut h, MAKE_YOUR_OWN);
    save(&mut h, "11 Game card - make your own game.png");
    h.state_mut().editor.start_room_game(GameKind::CoolWall);
    h.run_steps(3);
    h.state_mut().editor.launch_builtin_game();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    save(&mut h, "12 Game card - playing.png");
}
