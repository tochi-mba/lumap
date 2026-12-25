//! Dome over Your Mug through the editor and the runtime that draws it.
#![allow(clippy::unwrap_used)]

use lumap_core::geom::Vec2;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Project, SourceKind};
use lumap_core::snow_dome::read_snow_dome;
use lumap_core::stand_in::STAND_IN;
use lumap_session::room::snow_dome::{
    apply_snow_dome, dome_trouble, move_dome_to, shake_dome, snow_dome_for_surface,
    take_off_dome_source, take_off_snow_dome, DomeTrouble,
};
use lumap_session::room::Runtime;
use lumap_session::Editor;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};
use lumap_sources::{Frame, SourceSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn motion_pad(g: f32) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([9, 8, 7, 6, 5, 4]),
        slot: 0,
        rumble_slot: None,
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            motion: true,
            accel: [0.0, g, 0.0],
            ..GamepadState::default()
        },
    }
}

/// The demo show with a dome over its logo, running.
struct Stage {
    editor: Editor,
    rt: Runtime,
    dome: String,
    t: f64,
}

impl Stage {
    fn new() -> Self {
        let mut show = demo_project();
        for o in &mut show.outputs {
            (o.width, o.height) = (480, 270);
        }
        let mut editor = Editor::new(show, None);
        editor.preview_hour = Some(22.0);
        let dome = apply_snow_dome(&mut editor, "logo").unwrap();
        Self {
            editor,
            rt: Runtime::default(),
            dome,
            t: 0.0,
        }
    }

    fn run(&mut self, frames: usize) -> Arc<Frame> {
        for _ in 0..frames {
            self.rt.sync(&mut self.editor, None);
            self.t += 1.0 / 30.0;
            self.editor.sources.poll_at(self.t);
        }
        Arc::clone(self.editor.sources.frame(&self.dome).unwrap())
    }
}

fn lit(f: &Frame) -> usize {
    f.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
}

/// Light in the top third of the lit rows of `like`, in `f`.
fn high_light(f: &Frame, like: &Frame) -> u64 {
    let row = |f: &Frame, y: usize| -> u64 {
        let stride = f.width as usize * 4;
        let line = &f.rgba[y * stride..(y + 1) * stride];
        line.chunks_exact(4).map(|p| u64::from(p[3])).sum()
    };
    let rows: Vec<usize> = (0..like.height as usize)
        .filter(|&y| row(like, y) > 0)
        .collect();
    rows[..rows.len() / 3].iter().map(|&y| row(f, y)).sum()
}

#[test]
fn a_dome_goes_on_and_off_and_each_is_one_undo_step() {
    let mut editor = Editor::new(demo_project(), None);
    let before = editor.project.clone();
    let dome = apply_snow_dome(&mut editor, "logo").unwrap();
    assert!(snow_dome_for_surface(&editor.project, "logo").is_some());
    assert_eq!(
        editor.project.source(&dome).unwrap().kind,
        SourceKind::Solid { color: STAND_IN }
    );
    assert!(take_off_snow_dome(&mut editor, "logo"));
    assert!(snow_dome_for_surface(&editor.project, "logo").is_none());
    assert!(editor.undo());
    assert!(snow_dome_for_surface(&editor.project, "logo").is_some());
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn a_saved_show_opened_without_the_app_has_no_light_in_its_dome() {
    let mut old = {
        let mut editor = Editor::new(demo_project(), None);
        apply_snow_dome(&mut editor, "logo").unwrap();
        editor.project.clone()
    };
    let dome = snow_dome_for_surface(&old, "logo").unwrap().0;
    // As a show saved before domes were stored black has it.
    let source = old.sources.iter_mut().find(|s| s.id == dome).unwrap();
    source.kind = SourceKind::Solid { color: [1.0; 4] };
    let show = Project::from_toml(&old.to_toml().unwrap()).unwrap();
    let (mut sources, errors) = SourceSet::open(&show, Path::new("."));
    assert!(errors.is_empty());
    sources.sync(&show);
    sources.poll();
    assert_eq!(lit(sources.frame(&dome).unwrap()), 0);
}

#[test]
fn a_dome_whose_object_goes_draws_nothing_until_it_gets_another() {
    let mut stage = Stage::new();
    assert!(lit(&stage.run(5)) > 500);
    let dome = stage.dome.clone();
    assert!(stage.editor.edit(|p| p.surfaces.retain(|s| s.id != "logo")));
    assert_eq!(lit(&stage.run(2)), 0);
    assert_eq!(
        dome_trouble(&stage.editor.project, &dome),
        Some(DomeTrouble::NoObject)
    );

    // Onto a surface of the other projector: the dome goes there with it.
    assert!(move_dome_to(&mut stage.editor, &dome, "wall-right"));
    let project = &stage.editor.project;
    assert_eq!(dome_trouble(project, &dome), None);
    let own = project.surfaces.iter().find(|s| s.source == dome).unwrap();
    assert_eq!(own.output, project.surface("wall-right").unwrap().output);
    assert!(lit(&stage.run(3)) > 500);

    assert!(take_off_dome_source(&mut stage.editor, &dome));
    assert!(stage.editor.project.source(&dome).is_none());
}

#[test]
fn shaking_the_controller_throws_the_snow_up_within_a_tenth_of_a_second() {
    let mut stage = Stage::new();
    let before = stage.run(6 * 30);
    let t0 = Instant::now();
    for i in 0..50u64 {
        let g = if i % 10 < 5 { 2.5 } else { 0.5 };
        let at = t0 + Duration::from_millis(i * 10);
        stage.editor.set_pads_at(&[motion_pad(g)], at);
    }
    assert_eq!(stage.editor.game.pads.motion.shakes, 1);
    assert_ne!(before.rgba, stage.run(3).rgba);
    let high = high_light(&stage.run(30), &before);
    let still = high_light(&before, &before);
    assert!(high > still, "{high} over {still}");
}

#[test]
fn a_press_a_rule_and_a_hand_shake_it_too_and_a_press_is_no_undo_step() {
    let mut stage = Stage::new();
    let dome = stage.dome.clone();
    let count = |e: &Editor| read_snow_dome(&e.project, &dome).unwrap().shake_nonce;
    let (still, mut other) = (stage.run(30), Stage::new());
    assert_eq!(still.rgba, other.run(30).rgba, "same show, same snow");

    assert!(shake_dome(&mut stage.editor, &dome));
    assert_eq!(count(&stage.editor), 1);
    assert_ne!(stage.run(3).rgba, other.run(3).rgba);

    let address = format!("/source/{dome}/shake");
    let patch = ParamPatch {
        address: ParamAddress::parse(&address).unwrap(),
        value: ParamValue::Bool(true),
    };
    stage.editor.project.apply_patch(&patch).unwrap();
    assert_eq!(count(&stage.editor), 2);

    // A hand comes into the middle of the object, beside a dome that is left alone.
    let mut alone = Stage::new();
    alone.run(33);
    let object = other.editor.project.surface("logo").unwrap();
    let corners = lumap_session::room::whole::surface_outline(&object.warp);
    let mid = |axis: usize| {
        corners.iter().map(|c| f64::from(c[axis])).sum::<f64>() / corners.len() as f64
    };
    let hand = (Vec2::new(mid(0), mid(1)), false);
    let on = object.output.clone();
    other.editor.hand_cursor.insert(on, hand);
    assert_ne!(other.run(3).rgba, alone.run(3).rgba);

    // The one thing to undo is the dome itself.
    assert!(stage.editor.undo());
    assert!(read_snow_dome(&stage.editor.project, &dome).is_none());
}
