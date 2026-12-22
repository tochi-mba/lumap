//! Where the room's sounds are placed, and what holds them.
#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{demo_project, Output, Placement};
use lumap_core::warp::{Quad, WarpKind};

fn surf_at(id: &str, out: &str, x0: f64, x1: f64) -> lumap_core::project::Surface {
    let mut s = demo_project().surfaces[0].clone();
    s.id = id.into();
    s.output = out.into();
    s.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, 0.2),
            Vec2::new(x1, 0.2),
            Vec2::new(x1, 0.8),
            Vec2::new(x0, 0.8),
        ],
    });
    s
}

#[test]
fn left_and_right_surfaces_and_multi_projector_spans_place_sound_physically() {
    let mut proj = demo_project();
    let out_left = Output {
        id: "out-left".into(),
        placement: Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        }),
        ..proj.outputs[0].clone()
    };
    let out_right = Output {
        id: "out-right".into(),
        placement: Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        }),
        ..proj.outputs[0].clone()
    };
    proj.outputs = vec![out_left, out_right];
    proj.surfaces = vec![
        surf_at("clock-left", "out-left", 0.1, 0.3),
        surf_at("pin-right", "out-right", 0.7, 0.9),
    ];

    let editor = Editor::new(proj, None);
    let (left_place, _, _) = editor.surface_place(Some("clock-left"), None, 0.0);
    let (right_place, _, _) = editor.surface_place(Some("pin-right"), None, 0.0);
    assert!(
        left_place.round < -15.0,
        "left projector surface must pan left, got {}",
        left_place.round
    );
    assert!(
        right_place.round > 15.0,
        "right projector surface must pan right, got {}",
        right_place.round
    );
}

#[test]
fn effective_audio_env_gates_focus_asleep_wind_down_and_show_cleanly() {
    let mut editor = Editor::new(demo_project(), None);
    assert!((editor.effective_audio_env().room_gain_scale(true) - 1.0).abs() < 1e-6);

    editor.set_focus_enabled(true);
    assert!(editor.effective_audio_env().room_gain_scale(true).abs() < 1e-6);
    assert!((editor.effective_audio_env().room_gain_scale(false) - 1.0).abs() < 1e-6);

    editor.set_focus_enabled(false);
    editor.edit(|p| p.blackout = true);
    assert!(editor.effective_audio_env().room_gain_scale(false).abs() < 1e-6);
}

#[test]
fn soundboard_sfx_synthesizes_and_honors_focus_and_sleep_gating() {
    for (id, _) in SOUNDBOARD_SFX {
        let clip = synthesize_soundboard_sfx(id);
        assert!(clip.frames() >= 64);
        assert!(clip.samples.iter().all(|s| s.is_finite()));
    }

    let mut editor = Editor::new(demo_project(), None);
    let sid = editor.project.surfaces[0].id.clone();
    editor.set_focus_enabled(true);
    assert!(
        !editor.play_soundboard_sfx(Some(&sid), Some([0.1, 0.2]), "door_knock"),
        "focus mode mutes soundboard one-shots cleanly"
    );
    editor.set_focus_enabled(false);
    editor.edit(|p| p.blackout = true);
    assert!(
        !editor.play_soundboard_sfx(Some(&sid), Some([0.9, 0.8]), "thunder"),
        "sleep blackout mutes soundboard one-shots cleanly"
    );
}
