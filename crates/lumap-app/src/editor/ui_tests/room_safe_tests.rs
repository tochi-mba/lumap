//! The room between shows: the card says why the wall is dark, an hour looked at stays on the
//! screen, and lumap asks before it lights the wall. The pictures of it, made-up room and all,
//! are drawn for people to look at, and only when `LUMAP_PICTURES` names a folder (GitHub sets it
//! for `todos/` branches and keeps every PNG found there as the run's `pictures`).

use super::*;
use crate::editor::follow::LightNotice;
use egui_kittest::wgpu::{create_render_state, default_wgpu_setup, WgpuTestRenderer};
use lumap_core::project::{day_part, ClockFace, Piece, Source, SourceKind};
use lumap_render::gpu::GpuRenderer;

const DARK: &str = "The wall is dark: no piece is set for this hour.";
const SWITCH: &str = "Check that the projector has not moved";

/// A live-ready show with looks on its walls and an ambient scene for the evening only, a clock
/// on `wall-left`, with the computer's clock held at `hour`.
fn evening_room(hour: f64) -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    let p = &mut editor.project;
    let look = lumap_core::looks::find("Northern lights").unwrap();
    let walls: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
    for id in &walls {
        look.apply(p, id);
    }
    p.sources.push(Source {
        id: "ambient-clock".into(),
        kind: SourceKind::Clock {
            face: ClockFace::Analog,
            seconds: false,
            hours24: true,
            color: [1.0, 0.8, 0.5, 1.0],
            glow: 0.0,
            wide: false,
        },
    });
    let mut evening = Piece::new("evening-clock", "wall-left", "ambient-clock");
    evening.hours = Some(day_part("evening").unwrap().hours);
    p.ambient.pieces = vec![evening];
    p.ambient.enabled = true;
    p.ambient.fade_seconds = 0.2;
    editor.fixed_clock_secs = Some(hour * 3600.0);
    editor.reload_sources();
    editor
}

/// Runs frames until the scene has all of the wall.
fn until_on(h: &mut Harness<'static, LumapApp>) {
    for _ in 0..80 {
        h.run_steps(3);
        std::thread::sleep(std::time::Duration::from_millis(50));
        if h.state().editor.ambient.mix() >= 1.0 {
            return;
        }
    }
    panic!("the scene did not come up");
}

#[test]
fn the_card_says_why_the_wall_is_dark_and_a_previewed_hour_stays_on_the_screen() {
    let mut h = harness(evening_room(23.5));
    workspace(&mut h, "Ambient");
    assert!(h.query_by_label(DARK).is_none(), "the wall is the show's");
    h.state_mut().editor.ambient.show();
    until_on(&mut h);
    h.state_mut().editor.open_outputs.push("left".into());
    settle(&mut h);
    let said = h.query_all_by_label(DARK).count();
    assert_eq!(said, 2, "the card and the bar over the canvas say the same");
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);

    h.get_by_label("Preview an hour").scroll_to_me();
    h.run_steps(20);
    click(&mut h, "Preview an hour");
    assert_eq!(h.state().editor.preview_hour, Some(12.0));
    assert!(h.query_by_label("Only on this screen").is_some());
    assert_eq!(
        h.state().editor.local_hour(),
        23.5,
        "the room's is as it was"
    );
    click(&mut h, "Preview an hour");
    assert_eq!(h.state().editor.preview_hour, None);

    // Off until somebody asks for it.
    assert!(!h.state().editor.project.ambient.check_position);
    h.get_by_label(SWITCH).scroll_to_me();
    h.run_steps(20);
    click(&mut h, SWITCH);
    assert!(h.state().editor.project.ambient.check_position);
    let waits = "No check now: it is night. Next one: about 20:10.";
    assert!(h.query_by_label(waits).is_some());
}

#[test]
fn the_words_of_an_atmosphere_stand_under_its_name_in_a_narrow_window_too() {
    use crate::editor::state::ambient::AmbientPreset;
    for wide in [1400.0, 900.0] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(wide, 860.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(evening_room(21.0)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        workspace(&mut h, "Ambient");
        settle(&mut h);
        for preset in AmbientPreset::ALL {
            let words = h.get_by_label(preset.blurb()).rect();
            let name = h
                .query_all_by_label(preset.label())
                .map(|n| n.rect())
                .find(|r| r.bottom() <= words.top() && words.top() - r.bottom() < 20.0);
            let card = preset.label();
            assert!(name.is_some(), "{card} at {wide}: {words:?}");
            assert!(words.height() < 120.0, "{card} at {wide}: {words:?}");
        }
    }
}

/// The folder pictures go to, made when it is missing.
fn folder() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LUMAP_PICTURES")?);
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

/// A window drawn with the show's own renderer, so the projectors' pictures are in it.
fn drawn(editor: Editor) -> Harness<'static, LumapApp> {
    let gpu = create_render_state(
        default_wgpu_setup(),
        eframe::egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let show = GpuRenderer::new(gpu.device.clone(), gpu.queue.clone());
    gpu.renderer.write().callback_resources.insert(show);
    let mut app = app(editor);
    app.surface_format = gpu.target_format;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 860.0))
        .with_pixels_per_point(1.5)
        .renderer(WgpuTestRenderer::from_render_state(gpu))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

/// Projector windows get a screen of their own, as on a real computer, so that they are not
/// drawn over the app in a picture of it.
fn projector_windows_apart(ctx: &egui::Context) {
    ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
        let id = viewport.ids.this;
        let mut raw = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        let info = egui::ViewportInfo {
            parent: Some(viewport.ids.parent),
            native_pixels_per_point: Some(1.5),
            ..egui::ViewportInfo::default()
        };
        raw.viewports.insert(id, info);
        // What it shows is in the other pictures.
        let mut drawn = ctx.run_ui(raw, |ui| (viewport.viewport_ui_cb)(ui));
        drawn.textures_delta.clear();
    });
}

fn save(h: &mut Harness<'static, LumapApp>, out: &std::path::Path, name: &str) {
    h.run_steps(3);
    let picture = h.render().unwrap();
    picture.save(out.join(format!("{name}.png"))).unwrap();
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_the_room_between_shows() {
    let Some(out) = folder() else {
        return;
    };
    let _settings = settings_guard();

    // What lands on the wall at half past ten and, an hour later, before and after.
    for (hour, name) in [
        (22.5, "room 01 the wall at 22-30, the Evening piece"),
        (23.5, "room 03 the wall at 23-30, after - dark"),
    ] {
        let mut e = evening_room(hour);
        e.ambient.arrive(0.0, 0.0);
        e.ambient.show();
        e.tick_show(0.0);
        e.tick_show(1.0);
        e.poll_sources(true);
        let scene = crate::editor::scene_for(&mut e, "left").unwrap();
        let wall = lumap_render::software::render_at(&scene, 960, 540);
        wall.save(out.join(format!("{name}.png"))).unwrap();
    }
    let mut e = evening_room(23.5);
    e.poll_sources(true);
    let show = crate::editor::scene_for(&mut e, "left").unwrap();
    lumap_render::software::render_at(&show, 960, 540)
        .save(out.join("room 02 the wall at 23-30, before - the last show is back.png"))
        .unwrap();

    // The card in the dark, and an hour looked at on the screen only.
    let mut h = drawn(evening_room(23.5));
    workspace(&mut h, "Ambient");
    h.state_mut().editor.ambient.show();
    until_on(&mut h);
    projector_windows_apart(&h.ctx);
    h.state_mut().editor.open_outputs.push("left".into());
    save(&mut h, &out, "room 04 the card says why the wall is dark");
    h.state_mut().editor.open_outputs.clear();
    h.state_mut().editor.preview_hour = Some(21.0);
    settle(&mut h);
    h.get_by_label("Only on this screen").scroll_to_me();
    h.run_steps(25);
    save(&mut h, &out, "room 05 preview an hour, only on this screen");

    // The check is off until it is asked for, and says when it waits.
    h.state_mut().editor.preview_hour = None;
    h.get_by_label(SWITCH).scroll_to_me();
    h.run_steps(25);
    save(
        &mut h,
        &out,
        "room 06 the projector check is off until you ask",
    );
    h.state_mut()
        .editor
        .ambient_settings(|a| a.check_position = true);
    save(
        &mut h,
        &out,
        "room 07 the projector check is on, and waits at night",
    );

    // Something stays in the light: lumap asks, and has moved nothing.
    let mut h = drawn(evening_room(21.0));
    workspace(&mut h, "Ambient");
    h.state_mut().editor.ambient.show();
    until_on(&mut h);
    h.state_mut().live.light_notice = Some(LightNotice {
        projector: "left".into(),
        scan_id: 1,
        say: crate::editor::follow_run::new_in_the_light("left"),
    });
    save(
        &mut h,
        &out,
        "room 08 something stays in the light, lumap asks",
    );
}
