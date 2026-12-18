use super::*;
use crate::state::ambient::{Content, Put};
use lumap_core::follower::ZonePreset;
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, ClockFace, Project, SourceKind, Surface};
use lumap_core::spatial_grab::CancelReason;
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};
use std::time::{Duration, Instant};

fn make_wall(template: &Surface, id: &str, corners: [Vec2; 4]) -> Surface {
    Surface {
        id: id.into(),
        output: "left".into(),
        source: "grid".into(),
        warp: WarpKind::Quad(Quad { corners }),
        ..template.clone()
    }
}

fn two_wall_editor() -> Editor {
    let mut project = demo_project();
    project.outputs.truncate(1);
    let template = project.surfaces[0].clone();
    project.surfaces = vec![
        make_wall(
            &template,
            "wall-left",
            [
                Vec2::new(0.0, 0.1),
                Vec2::new(0.45, 0.1),
                Vec2::new(0.45, 0.9),
                Vec2::new(0.0, 0.9),
            ],
        ),
        make_wall(
            &template,
            "wall-right",
            [
                Vec2::new(0.55, 0.1),
                Vec2::new(1.0, 0.1),
                Vec2::new(1.0, 0.9),
                Vec2::new(0.55, 0.9),
            ],
        ),
    ];
    let mut editor = Editor::new(project, None);
    editor.set_grab_enabled(true);
    editor
}

fn gyro_pad(gyro: [f32; 3], lt: u8, buttons: u16) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([1, 2, 3, 4, 5, 1]),
        slot: 0,
        rumble_slot: Some(0),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            motion: true,
            accel: [0.0, 1.0, 0.0],
            gyro,
            lt,
            buttons: GamepadButtons(buttons),
            ..GamepadState::default()
        },
    }
}

fn standard_pad(buttons: u16, left_x: f32) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Slot(0),
        slot: 0,
        rumble_slot: Some(0),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            motion: false,
            left_x,
            buttons: GamepadButtons(buttons),
            ..GamepadState::default()
        },
    }
}

#[test]
fn ignored_and_cancelled_when_show_mode_or_wall_game_is_running() {
    let mut editor = two_wall_editor();
    let slot_id = editor.add_follower_slot("Main screen", "grid");
    editor.pin_follower_slot(&slot_id, Some("wall-left"));

    // Hand pinch starts dwelling, then show_mode engages -> paused & never grabs.
    editor.tick_spatial_grab(1.0);
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.2, 0.5), true));
    editor.tick_spatial_grab(1.10);
    assert!(matches!(
        editor.active_grab_summary().phase,
        GrabPhase::Acquiring(_)
    ));

    editor.show_mode = true;
    editor.tick_spatial_grab(1.30);
    let summary = editor.active_grab_summary();
    assert_eq!(summary.pill_text, "Grab: Paused during show");
    assert_eq!(summary.phase, GrabPhase::PausedForShow);
    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("wall-left")
    );

    // Exit show mode, acquire lock with hand pinch, then launch built-in wall game.
    editor.show_mode = false;
    editor.hand_cursor.clear();
    editor.tick_spatial_grab(1.40);
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.2, 0.5), true));
    editor.tick_spatial_grab(1.41);
    editor.tick_spatial_grab(1.62);
    assert!(matches!(
        editor.active_grab_summary().phase,
        GrabPhase::Holding { .. }
    ));

    editor.start_builtin_game();
    let evs = editor.tick_spatial_grab(1.70);
    assert!(evs.iter().any(|e| matches!(
        e,
        GrabEvent::Cancelled {
            reason: CancelReason::ShowOrGameActive,
            ..
        }
    )));
    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("wall-left")
    );
}

#[test]
fn hand_pinch_dwell_180ms_and_follower_drop_pins_over_zone_preset() {
    let mut editor = two_wall_editor();
    let slot_id = editor.add_follower_slot("Main screen", "grid");
    editor.apply_zone_preset(ZonePreset::Desk, "wall-left", Vec::new());
    editor.enter_follower_zone(ZonePreset::Desk.zone_id(), 0.5);
    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("wall-left")
    );

    // Baseline frame
    editor.tick_spatial_grab(1.00);
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.2, 0.5), true));
    // 100 ms: still acquiring, must NOT lock yet.
    let ev_100 = editor.tick_spatial_grab(1.10);
    assert!(ev_100.is_empty());
    assert!(editor.grab_preview_state().is_some_and(|p| p.acquiring));

    // 190 ms total: locks!
    let ev_lock = editor.tick_spatial_grab(1.19);
    assert!(ev_lock.iter().any(|e| matches!(
        e,
        GrabEvent::Locked {
            mode: GrabInputMode::HandPinch,
            ..
        }
    )));

    // Drag to wall-right and release -> emits SnapChanged + Dropped + haptics, pins over zone rule!
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.8, 0.5), true));
    let ev_snap = editor.tick_spatial_grab(1.25);
    assert!(ev_snap.iter().any(|e| matches!(
        e,
        GrabEvent::SnapChanged {
            to: Some(s),
            ..
        } if s == "wall-right"
    )));

    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.8, 0.5), false));
    let ev_drop = editor.tick_spatial_grab(1.30);
    assert!(ev_drop.iter().any(|e| matches!(
        e,
        GrabEvent::Dropped {
            to_surface,
            ..
        } if to_surface == "wall-right"
    )));

    assert_eq!(
        editor
            .project
            .followers
            .slot(&slot_id)
            .unwrap()
            .pinned_surface
            .as_deref(),
        Some("wall-right")
    );
    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("wall-right")
    );
    let haptics = editor.recent_grab_haptics();
    assert!(haptics.contains(&GrabHapticCue::LightTick));
    assert!(haptics.contains(&GrabHapticCue::SoftDropThud));
}

#[test]
fn ambient_piece_drop_is_undoable_and_off_wall_or_east_cancel_restores_wall() {
    let mut editor = two_wall_editor();
    let piece_id = editor
        .ambient_put(Put {
            id: "clock".into(),
            surface: "wall-left".into(),
            content: Content::Kind(SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();

    // Standard controller: R1 to pick clock, stick/D-pad right to hop to wall-right, East cancels.
    editor.tick_spatial_grab(1.0);
    editor.set_pads(&[standard_pad(GamepadButtons::R1, 0.0)]);
    editor.tick_spatial_grab(1.05);
    assert_eq!(
        editor.active_grab_summary().pill_text,
        "Grab: Moving clock -> wall-left"
    );

    editor.set_pads(&[standard_pad(GamepadButtons::DPAD_RIGHT, 0.0)]);
    editor.tick_spatial_grab(1.10);
    assert_eq!(
        editor.active_grab_summary().pill_text,
        "Grab: Moving clock -> wall-right"
    );

    editor.set_pads(&[standard_pad(GamepadButtons::EAST, 0.0)]);
    editor.tick_spatial_grab(1.15);
    assert_eq!(
        editor.project.ambient.piece(&piece_id).unwrap().surface,
        "wall-left"
    );

    // Now pick with R1, hop right with stick, confirm with South -> moves & Ctrl+Z undoes cleanly!
    editor.set_pads(&[standard_pad(0, 0.0)]);
    editor.tick_spatial_grab(1.20);
    editor.set_pads(&[standard_pad(GamepadButtons::R1, 0.0)]);
    editor.tick_spatial_grab(1.25);
    editor.set_pads(&[standard_pad(0, 0.9)]);
    editor.tick_spatial_grab(1.30);
    editor.set_pads(&[standard_pad(GamepadButtons::SOUTH, 0.0)]);
    editor.tick_spatial_grab(1.35);

    assert_eq!(
        editor.project.ambient.piece(&piece_id).unwrap().surface,
        "wall-right"
    );
    assert!(editor.undo());
    assert_eq!(
        editor.project.ambient.piece(&piece_id).unwrap().surface,
        "wall-left"
    );
}

#[test]
fn releasing_off_wall_glides_back_without_mutating_project() {
    let mut project = demo_project();
    project.outputs.truncate(1);
    let template = project.surfaces[0].clone();
    project.surfaces = vec![make_wall(
        &template,
        "poster",
        [
            Vec2::new(0.05, 0.05),
            Vec2::new(0.25, 0.05),
            Vec2::new(0.25, 0.35),
            Vec2::new(0.05, 0.35),
        ],
    )];
    let mut editor = Editor::new(project, None);
    editor.set_grab_enabled(true);
    let slot_id = editor.add_follower_slot("Poster screen", "grid");
    editor.pin_follower_slot(&slot_id, Some("poster"));

    editor.tick_spatial_grab(1.00);
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.15, 0.20), true));
    editor.tick_spatial_grab(1.20);
    assert!(matches!(
        editor.active_grab_summary().phase,
        GrabPhase::Holding { .. }
    ));

    // Drag far off the poster wall (> 0.20 away) and release -> Cancelled(ReleasedOffWall).
    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.95, 0.95), true));
    let ev_off = editor.tick_spatial_grab(1.25);
    assert!(ev_off.iter().any(|e| matches!(
        e,
        GrabEvent::SnapChanged {
            from: Some(s),
            to: None
        } if s == "poster"
    )));
    assert_eq!(
        editor.active_grab_summary().pill_text,
        "Grab: Moving Poster screen -> off wall"
    );

    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.95, 0.95), false));
    let ev_rel = editor.tick_spatial_grab(1.30);
    assert!(ev_rel.iter().any(|e| matches!(
        e,
        GrabEvent::Cancelled {
            reason: CancelReason::ReleasedOffWall,
            ..
        }
    )));
    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("poster")
    );
}

#[test]
fn controller_gyro_pointer_grabs_and_snaps_across_walls() {
    let mut editor = two_wall_editor();
    let slot_id = editor.add_follower_slot("Main screen", "grid");
    editor.pin_follower_slot(&slot_id, Some("wall-left"));

    let t0 = Instant::now();
    editor.set_pads_at(&[gyro_pad([0.0, 0.0, 0.0], 0, 0)], t0);
    editor.tick_spatial_grab(1.0);
    assert!(editor.has_gyro_pad());

    // Move gyro pointer onto wall-left (x ~ 0.25) and pull trigger to grab.
    editor.set_pads_at(
        &[gyro_pad([0.0, 30.0, 0.0], 255, 0)],
        t0 + Duration::from_millis(250),
    );
    editor.tick_spatial_grab(1.25);
    assert!(matches!(
        editor.active_grab_summary().phase,
        GrabPhase::Holding {
            mode: GrabInputMode::ControllerGyro,
            ..
        }
    ));

    // Sweep right across room onto wall-right while holding trigger, then release.
    editor.set_pads_at(
        &[gyro_pad([0.0, -60.0, 0.0], 255, 0)],
        t0 + Duration::from_millis(550),
    );
    editor.tick_spatial_grab(1.55);
    editor.set_pads_at(
        &[gyro_pad([0.0, 0.0, 0.0], 0, 0)],
        t0 + Duration::from_millis(600),
    );
    editor.tick_spatial_grab(1.60);

    assert_eq!(
        editor.follower_current_surface(&slot_id).as_deref(),
        Some("wall-right")
    );
}

#[test]
fn grab_config_round_trips_in_lumap_toml_without_schema_bump() {
    let base = demo_project();
    let mut project = base.clone();
    project.followers.grab = GrabConfig {
        enabled: true,
        hand_pinch: true,
        controller_gyro: false,
        controller_buttons: true,
        pinch_dwell_ms: 240,
        snap_hysteresis: 0.18,
        haptic_ticks: false,
        sound_pack: lumap_core::spatial_grab::GrabSoundPack::GlassChime,
        custom_snap_sound: Some("snap.wav".into()),
        custom_drop_sound: Some("drop.wav".into()),
        ..GrabConfig::default()
    };
    let toml_text = toml::to_string_pretty(&project).unwrap();
    assert!(toml_text.contains("[followers.grab]"));
    let parsed: Project = toml::from_str(&toml_text).unwrap();
    assert_eq!(parsed.followers.grab, project.followers.grab);
    assert_eq!(parsed.schema_version, base.schema_version);
}
