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

fn mean_light(f: &Frame) -> f64 {
    let sum: f64 = f
        .rgba
        .chunks_exact(4)
        .map(|p| f64::from(p[0].max(p[1]).max(p[2])) * f64::from(p[3]) / 65_025.0)
        .sum();
    sum / f64::from(f.width * f.height)
}

fn mean_rgb_diff(a: &Frame, b: &Frame) -> f64 {
    assert_eq!(a.rgba.len(), b.rgba.len());
    let sum: f64 = a
        .rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .map(|(p, q)| {
            let dr = (i32::from(p[0]) - i32::from(q[0])).abs();
            let dg = (i32::from(p[1]) - i32::from(q[1])).abs();
            let db = (i32::from(p[2]) - i32::from(q[2])).abs();
            let da = (i32::from(p[3]) - i32::from(q[3])).abs();
            f64::from(dr + dg + db + da) / (4.0 * 255.0)
        })
        .sum();
    sum / f64::from(a.width * a.height)
}

fn full_white_pixels(f: &Frame) -> usize {
    f.rgba
        .chunks_exact(4)
        .filter(|p| p[0] >= 250 && p[1] >= 250 && p[2] >= 250 && p[3] >= 250)
        .count()
}

fn green_minus_blue(f: &Frame) -> f64 {
    let sum: f64 = f
        .rgba
        .chunks_exact(4)
        .map(|p| (f64::from(p[1]) - f64::from(p[2])) * f64::from(p[3]) / 65_025.0)
        .sum();
    sum / f64::from(f.width * f.height)
}

struct TurnoverStats {
    max_light: f64,
    max_light_jump: f64,
    max_white: usize,
    mid_warmth: f64,
    end_frame: Arc<Frame>,
    ctrl_end: Arc<Frame>,
}

fn run_turnover_window(
    switched: &mut Stage,
    control: &mut Stage,
    prev: Arc<Frame>,
    mut prev_light: f64,
    mut max_light: f64,
    mut max_light_jump: f64,
    mut max_white: usize,
) -> TurnoverStats {
    let mut mid_warmth = None;
    let mut elapsed = 0.5;
    let mut last = prev;
    while elapsed < 50.0 {
        let dt = 0.15;
        switched.rt.sync(&mut switched.editor, None);
        switched.t += dt;
        switched.editor.sources.poll_at(switched.t);
        let frame = Arc::clone(switched.editor.sources.frame(&switched.dome).unwrap());

        control.rt.sync(&mut control.editor, None);
        control.t += dt;
        control.editor.sources.poll_at(control.t);
        let ctrl = Arc::clone(control.editor.sources.frame(&control.dome).unwrap());
        elapsed += dt;

        let l = mean_light(&frame);
        max_light = max_light.max(l);
        max_light_jump = max_light_jump.max((l - prev_light).abs());
        max_white = max_white.max(full_white_pixels(&frame));
        if mid_warmth.is_none() && elapsed >= 23.0 {
            mid_warmth = Some(green_minus_blue(&frame) - green_minus_blue(&ctrl));
        }
        prev_light = l;
        last = frame;
    }
    TurnoverStats {
        max_light,
        max_light_jump,
        max_white,
        mid_warmth: mid_warmth.unwrap(),
        end_frame: last,
        ctrl_end: Arc::clone(control.editor.sources.frame(&control.dome).unwrap()),
    }
}

#[test]
fn the_1630_turnover_crossfades_gradually_with_no_white_out_spike() {
    // Two identical domes starting at 16:24 (Petals) before the very first run.
    let mut switched = Stage::new();
    switched.editor.preview_hour = Some(16.4);
    let mut control = Stage::new();
    control.editor.preview_hour = Some(16.4);

    let before = switched.run(30);
    let control_before = control.run(30);
    assert_eq!(
        before.rgba, control_before.rgba,
        "identical seed and hour start identically"
    );
    let baseline = mean_light(&before);
    assert!(baseline > 0.0005, "dome should be visible before 16:30");

    // Cross 16:30 into golden hour (16:36 -> Gold) on `switched` only.
    switched.editor.preview_hour = Some(16.6);
    let first = switched.run(1);
    let control_first = control.run(1);
    let total_pixels = (first.width * first.height) as usize;
    let first_vs_control = mean_rgb_diff(&first, &control_first);
    assert!(
        first_vs_control <= 1e-4,
        "16:30 turnover jumped on the first frame: first_vs_control={first_vs_control}"
    );

    let mut max_light = baseline.max(mean_light(&first));
    let mut max_light_jump = (mean_light(&first) - baseline).abs();
    let mut max_white = full_white_pixels(&before).max(full_white_pixels(&first));
    let start_warmth = green_minus_blue(&first) - green_minus_blue(&control_first);

    // Check the first 0.5 s at 30 fps: flakes have not snapped over yet.
    let mut prev_light = mean_light(&first);
    let mut prev = first;
    for _ in 0..14 {
        let frame = switched.run(1);
        let ctrl = control.run(1);
        let l = mean_light(&frame);
        max_light = max_light.max(l);
        max_light_jump = max_light_jump.max((l - prev_light).abs());
        max_white = max_white.max(full_white_pixels(&frame));
        prev_light = l;
        prev = frame;
        let _ = ctrl;
    }
    let early_diff = mean_rgb_diff(&prev, control.editor.sources.frame(&control.dome).unwrap());
    assert!(
        early_diff <= 0.002,
        "16:30 turnover should barely begin in the first 0.5 s: early_diff={early_diff}"
    );

    let stats = run_turnover_window(
        &mut switched,
        &mut control,
        prev,
        prev_light,
        max_light,
        max_light_jump,
        max_white,
    );
    let end_warmth = green_minus_blue(&stats.end_frame) - green_minus_blue(&stats.ctrl_end);
    let total_diff = mean_rgb_diff(&stats.end_frame, &stats.ctrl_end);

    assert!(total_diff > 0.0, "dome should change after crossing 16:30");
    assert!(
        end_warmth > start_warmth + 0.0005,
        "dome should shift warmer from petals to gold: start={start_warmth} mid={} end={end_warmth}",
        stats.mid_warmth
    );
    assert!(
        stats.mid_warmth > start_warmth && stats.mid_warmth < end_warmth,
        "16:30 turnover should crossfade gradually across the 45 s window: start={start_warmth} mid={} end={end_warmth}",
        stats.mid_warmth
    );
    assert!(
        stats.max_light <= 0.10,
        "mean brightness spiked during 16:30 turnover: max_light={} baseline={baseline}",
        stats.max_light
    );
    assert!(
        stats.max_light <= baseline * 3.0 + 0.02,
        "relative white-out spike during 16:30 turnover: max_light={} baseline={baseline}",
        stats.max_light
    );
    assert!(
        stats.max_light_jump <= 0.01,
        "single frame brightness jumped during 16:30 turnover: max_light_jump={}",
        stats.max_light_jump
    );
    assert!(
        stats.max_white * 100 < total_pixels,
        "too many full-white pixels during 16:30 turnover: {} of {total_pixels}",
        stats.max_white
    );
}

#[test]
fn live_dome_source_fades_in_smoothly_after_object_returns_and_caps_alpha() {
    use lumap_vision::room_fx::dome_guard::{MAX_DOME_BRIGHTNESS, MAX_RISE_PER_SEC};

    let cap = (MAX_DOME_BRIGHTNESS * 255.0).round() as u8;
    let check_bounds_and_cap = |frame: &Frame, label: &str| {
        let (w, h) = (frame.width as usize, frame.height as usize);
        for (i, px) in frame.rgba.chunks_exact(4).enumerate() {
            assert!(px[3] <= cap, "{label}: alpha {} > {cap}", px[3]);
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                assert_eq!(px, [0, 0, 0, 0], "{label}: border lit at ({x}, {y})");
            }
        }
    };

    let mut stage = Stage::new();
    let dome = stage.dome.clone();
    let first = stage.run(1);
    check_bounds_and_cap(&first, "first frame");
    let first_light = mean_light(&first);
    assert!(
        first_light <= f64::from(MAX_RISE_PER_SEC / 30.0) + 1e-3,
        "first frame exceeded rise limiter: {first_light}"
    );

    // Deleting the object immediately cuts the live dome output to black.
    assert!(stage.editor.edit(|p| p.surfaces.retain(|s| s.id != "logo")));
    assert_eq!(lit(&stage.run(1)), 0);

    // Re-attaching onto another surface fades up smoothly from black instead of snapping on.
    assert!(move_dome_to(&mut stage.editor, &dome, "wall-right"));
    let resumed_first = stage.run(1);
    check_bounds_and_cap(&resumed_first, "resumed first frame");
    let resumed_first_light = mean_light(&resumed_first);
    assert!(
        resumed_first_light <= f64::from(MAX_RISE_PER_SEC / 30.0) + 1e-3,
        "resumed first frame snapped above rise limiter: {resumed_first_light}"
    );

    let resumed_later = stage.run(15);
    check_bounds_and_cap(&resumed_later, "resumed after 15 frames");
    let later_light = mean_light(&resumed_later);
    assert!(
        later_light > resumed_first_light && later_light <= 0.10,
        "expected smooth fade-in: first={resumed_first_light} later={later_light}"
    );
}
