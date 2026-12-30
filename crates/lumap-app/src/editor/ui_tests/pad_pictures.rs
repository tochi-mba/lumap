//! Pictures of the controllers' cards, the lamps on the wall and the game that waits for a
//! player, from made-up controllers: for people to look at after a change. They are drawn only
//! when `LUMAP_PICTURES` names a folder for them. GitHub sets it for `todos/` branches and keeps
//! every PNG found there as the run's `pictures`.

use super::pad_cards_tests::{place, sony, xbox};
use super::*;
use crate::editor::panels::steps::pad_card::{more_label, place_label};
use crate::editor::panels::steps::pads_ui::{CONTROLLERS, TILT_STEERS};
use egui_kittest::wgpu::{create_render_state, default_wgpu_setup, WgpuTestRenderer};
use lumap_core::arcade::GameKind;
use lumap_core::game::LampMode;
use lumap_core::haptics::ControllerRole;
use lumap_render::gpu::GpuRenderer;
use lumap_session::state::lamps::Lighting;
use lumap_sources::live_input::gamepad::{ControllerDevice, GamepadButtons};
use std::time::{Duration, Instant};

const NORMAL: [f32; 2] = [1400.0, 860.0];
const NARROW: [f32; 2] = [900.0, 700.0];

/// The folder pictures go to, made when it is missing.
pub(super) fn folder() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LUMAP_PICTURES")?);
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

/// What the window is drawn with, the projectors' pictures and the simulated wall included.
pub(super) fn with_the_shows_renderer() -> eframe::egui_wgpu::RenderState {
    let gpu = create_render_state(
        default_wgpu_setup(),
        eframe::egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let show = GpuRenderer::new(gpu.device.clone(), gpu.queue.clone());
    gpu.renderer.write().callback_resources.insert(show);
    gpu
}

/// One window with made-up controllers, and where its pictures go.
struct Scene {
    h: Harness<'static, LumapApp>,
    out: PathBuf,
}

impl Scene {
    fn new([wide, high]: [f32; 2], pads: &[ControllerDevice]) -> Self {
        let out = folder().unwrap();
        let mut editor = Editor::new(demo_project(), None);
        let light = &mut editor.project.game.lightbar;
        light.lamp_mode = LampMode::Manual;
        light.rgb = [255, 150, 40];
        // A show on the wall: the lamps are read on top of it.
        let look = lumap_core::looks::find("Northern lights").unwrap();
        let walls: Vec<String> = editor
            .project
            .surfaces
            .iter()
            .map(|s| s.id.clone())
            .collect();
        for id in &walls {
            look.apply(&mut editor.project, id);
        }
        editor.reload_sources();
        let gpu = with_the_shows_renderer();
        let mut app = app(editor);
        app.surface_format = gpu.target_format;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(wide, high))
            .with_pixels_per_point(1.5)
            .renderer(WgpuTestRenderer::from_render_state(gpu))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        workspace(&mut h, "Interactive");
        let mut scene = Self { h, out };
        scene.pads(pads);
        scene
    }

    fn editor(&mut self) -> &mut Editor {
        &mut self.h.state_mut().editor
    }

    /// `pads` are connected now, each with the light the show gives it.
    fn pads(&mut self, pads: &[ControllerDevice]) {
        let e = self.editor();
        e.set_pads(pads);
        let room = e.eval_lamp(1.0);
        e.pad_lights(&Lighting::Room(room), true, Instant::now());
        settle(&mut self.h);
    }

    /// The controllers `lamps` stand in the room, each at its place along the wall.
    fn lamps(&mut self, pads: &[ControllerDevice], lamps: &[(usize, Option<f64>)]) {
        for (n, at) in lamps {
            let id = pads[*n].id();
            let e = self.editor();
            let lamp = e.project.game.is_lamp(&id);
            assert!(lamp || e.bind_pad_role(&id, ControllerRole::RoomLamp));
            if let Some(x) = at {
                assert!(e.place_lamp(&id, place(*x)));
            }
        }
        self.pads(pads);
    }

    /// Scrolls the cards into view.
    fn show_the_cards(&mut self) {
        for label in [TILT_STEERS, CONTROLLERS] {
            self.h.get_by_label(label).scroll_to_me();
            self.h.run_steps(25);
        }
    }

    fn save(&mut self, name: &str) {
        self.h.run_steps(3);
        let picture = self.h.render().unwrap();
        picture.save(self.out.join(format!("{name}.png"))).unwrap();
    }
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_one_to_eight_controllers() {
    if folder().is_some() {
        let _settings = settings_guard();
        one_to_eight(&eight());
    }
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_what_can_go_wrong_with_a_controller() {
    if folder().is_some() {
        let _settings = settings_guard();
        what_can_go_wrong(&eight()[..4]);
    }
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_lamps_on_the_wall_and_a_game_that_waits() {
    if folder().is_some() {
        let _settings = settings_guard();
        the_room_and_a_game(&eight());
    }
}

fn eight() -> Vec<ControllerDevice> {
    (0..8).map(sony).collect()
}

/// The cards with one, four and eight controllers, wide and narrow.
fn one_to_eight(eight: &[ControllerDevice]) {
    let four = &eight[..4];
    let two_lamps = [(1, Some(0.3)), (3, Some(0.75))];
    for (size, width) in [(NORMAL, "normal"), (NARROW, "narrow")] {
        let mut one = Scene::new(size, &eight[..1]);
        one.show_the_cards();
        one.save(&format!("01 one controller, {width}"));

        let mut s = Scene::new(size, four);
        s.show_the_cards();
        s.save(&format!("02 four controllers, nothing chosen yet, {width}"));
        s.lamps(four, &[(1, None), (3, None)]);
        s.show_the_cards();
        s.save(&format!("03 four controllers, two are lamps, {width}"));
        s.lamps(four, &two_lamps);
        s.show_the_cards();
        s.save(&format!("04 four controllers, both lamps located, {width}"));

        let mut s = Scene::new([size[0], size[1] * 1.6], eight);
        s.lamps(eight, &[(5, Some(0.2)), (6, Some(0.5)), (7, Some(0.8))]);
        s.editor()
            .rename_pad(&eight[7].id(), "The one on the top shelf");
        s.pads(eight);
        s.show_the_cards();
        s.save(&format!("05 eight controllers, three are lamps, {width}"));
    }

    // Which one is which: a button pressed, then the card opened.
    let mut held = eight[..5].to_vec();
    let mut s = Scene::new(NORMAL, &held);
    held[2].state.buttons = GamepadButtons(GamepadButtons::SOUTH);
    s.pads(&held);
    s.show_the_cards();
    s.pads(&held);
    s.save("06 a button pressed on the third of five");
    s.editor().identify_pad(&held[1].id());
    s.pads(&held);
    s.save("16 Identify on the second of five");
    let mut s = Scene::new([NORMAL[0], 1100.0], four);
    s.lamps(four, &two_lamps);
    click(&mut s.h, &more_label("Pad 2", false));
    s.show_the_cards();
    s.save("07 everything else about a lamp, behind More");
}

/// Each said on the card it is about.
fn what_can_go_wrong(four: &[ControllerDevice]) {
    let mut s = Scene::new([NORMAL[0], 1100.0], four);
    s.lamps(four, &[(1, Some(0.3)), (2, None), (3, Some(0.75))]);
    let mut weak = four.to_vec();
    weak[1].state.battery = Some("Dying");
    s.pads(&weak);
    let why = "The camera did not see Pad 3's light. Turn its light bar toward the camera and \
               locate it again, or press Place it. If it stays blue, set DS4Windows' Lightbar \
               Mode to Passthru.";
    let e = s.editor();
    let live = e.game.pads.live.get_mut(&four[2].id()).unwrap();
    live.trouble = Some(why.into());
    let live = e.game.pads.live.get_mut(&four[3].id()).unwrap();
    live.moved = true;
    s.show_the_cards();
    s.save("08 battery low, not found and moved");
    s.pads(&weak[2..]);
    s.show_the_cards();
    s.save("09 a lamp and a player are away, the lamp's battery ran flat");

    let x = [xbox(0), xbox(1), xbox(2)];
    let mut s = Scene::new(NORMAL, &x);
    s.lamps(&x, &[(1, Some(0.4))]);
    s.pads(&[]);
    s.pads(&x);
    s.show_the_cards();
    s.save("10 Xbox controllers that may have changed places");

    // It has no light a camera could look for.
    let mut s = Scene::new(NORMAL, &x);
    s.lamps(&x, &[(1, None)]);
    s.show_the_cards();
    click(&mut s.h, &place_label("Pad 2"));
    s.save("11 placing a lamp by hand");
}

/// Three lamps on the wall, and a player whose battery dies in the middle of a game.
fn the_room_and_a_game(eight: &[ControllerDevice]) {
    let mut s = Scene::new(NORMAL, &eight[..5]);
    s.lamps(
        &eight[..5],
        &[(1, Some(0.2)), (2, Some(0.55)), (4, Some(0.85))],
    );
    let own = eight[4].id();
    s.editor()
        .game_settings(|g| g.lamp_mut(&own).rgb = Some([80, 140, 255]));
    s.pads(&eight[..5]);
    s.save("12 three lamps on the picture of the wall");
    s.h.state_mut().wall_sim.open = true;
    s.pads(&eight[..5]);
    s.save("13 three lamps in the wall simulator");

    let mut two = eight[..2].to_vec();
    let mut s = Scene::new(NORMAL, &two);
    s.editor().start_room_game(GameKind::LightChase);
    s.pads(&two);
    s.editor().launch_builtin_game();
    two[1].state.buttons = GamepadButtons(GamepadButtons::EAST);
    two[1].state.battery = Some("Dying");
    s.pads(&two);
    s.pads(&two[..1]);
    std::thread::sleep(Duration::from_millis(450));
    s.pads(&two[..1]);
    assert!(s.editor().waiting_for_players().is_some());
    s.show_the_cards();
    s.save("14 the game waits for a player whose battery ran out");
    s.h.state_mut().wall_sim.open = true;
    s.pads(&two[..1]);
    std::thread::sleep(Duration::from_millis(250));
    s.save("15 what the wall says meanwhile");
}
