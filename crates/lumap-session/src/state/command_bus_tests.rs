use super::*;
use lumap_core::project::demo_project;
use std::sync::Arc;

#[test]
fn command_bus_parity_across_actors_and_dry_run_audit() {
    let mut e = Editor::new(demo_project(), None);
    let sid = e.project.surfaces[0].id.clone();

    // Dry run validates without mutating state and logs audit entry without event emission.
    let dry = e
        .dispatch(
            CommandEnvelope {
                actor: Actor::Palette,
                command: Command::ToggleBlackout,
                dry_run: true,
                batch_id: None,
            },
            0.0,
        )
        .unwrap();
    assert!(dry.dry_run && !dry.changed);
    assert!(!e.project.blackout);
    assert_eq!(e.bus.recent_audit().len(), 1);
    assert!(e.bus.drain_events().is_empty());

    // Parity across Palette, PhoneRemote, Osc, Mcp, Rule, and Lab.
    for actor in [
        Actor::Palette,
        Actor::PhoneRemote,
        Actor::Osc,
        Actor::Mcp,
        Actor::Rule,
        Actor::Lab,
    ] {
        let before = e.project.blackout;
        let out = e
            .dispatch(CommandEnvelope::new(actor, Command::ToggleBlackout), 1.0)
            .unwrap();
        assert!(out.ok);
        assert_ne!(e.project.blackout, before);
    }
    assert_eq!(e.bus.drain_events().len(), 6);

    // Room Breaker + Hold Wall + Push to Wall parity via Palette/Remote.
    e.dispatch(
        CommandEnvelope::new(Actor::Palette, Command::PlayRoomBreaker),
        2.0,
    )
    .unwrap();
    assert!(e.builtin_game_active());
    e.dispatch(
        CommandEnvelope::new(Actor::PhoneRemote, Command::SetWallHeld { held: true }),
        2.1,
    )
    .unwrap();
    assert!(e.stage_state().wall_held);
    e.dispatch(
        CommandEnvelope::new(Actor::PhoneRemote, Command::PushToWall),
        2.2,
    )
    .unwrap();
    e.dispatch(
        CommandEnvelope::new(Actor::PhoneRemote, Command::StopRoomBreaker),
        2.3,
    )
    .unwrap();
    assert!(!e.builtin_game_active());
    // It stops whichever game runs, so it names none.
    assert_eq!(Command::StopRoomBreaker.meta().title, "Stop the room game");
    // Any built-in game by name; a name that is no game starts nothing.
    let play = |game: &str| Command::PlayRoomGame { game: game.into() };
    e.dispatch(
        CommandEnvelope::new(Actor::PhoneRemote, play("Light Chase")),
        2.4,
    )
    .unwrap();
    assert_eq!(
        e.builtin_game_kind(),
        Some(lumap_core::arcade::GameKind::LightChase)
    );
    assert_eq!(play("light_chase").meta().says, "play Light Chase");
    assert_eq!(play("pong").meta().says, "play pong");
    let refused = e.dispatch(CommandEnvelope::new(Actor::Palette, play("pong")), 2.5);
    assert!(refused.unwrap_err().contains("pong"));
    e.dispatch(
        CommandEnvelope::new(Actor::Palette, Command::StopRoomBreaker),
        2.6,
    )
    .unwrap();
    assert!(!e.builtin_game_active());

    // SelectSurface and Param dispatch work end-to-end.
    e.dispatch(
        CommandEnvelope::new(Actor::Lab, Command::SelectSurface { id: sid }),
        3.0,
    )
    .unwrap();
    assert!(matches!(e.selection, Selection::Surface { .. }));
}

#[test]
fn the_lab_edits_with_undo_and_keeps_every_commands_live_rule() {
    let mut e = Editor::new(demo_project(), None);
    let set = |address: &str, value: f64| Command::SetParam {
        address: address.into(),
        value: lumap_core::params::ParamValue::Number(value),
    };
    let ask = |e: &mut Editor, command: Command, now: f64| {
        e.dispatch(CommandEnvelope::new(Actor::Lab, command), now)
    };
    // A value of the show is an edit, with undo, whatever part of the show it belongs to.
    for address in ["/show/master", "/ambient/level"] {
        let before = e.history.undo_len();
        ask(&mut e, set(address, 0.25), 0.0).unwrap();
        assert_eq!(e.history.undo_len(), before + 1, "{address}");
    }
    assert!(ask(&mut e, set("/no/such", 1.0), 0.0).is_err());

    let action = |v: serde_json::Value| serde_json::from_value::<Action>(v).unwrap();
    let store = action(serde_json::json!({"do": "store_cue", "name": "a", "fade": 1.0}));
    let store_rule = Command::StoreCue {
        name: "a".into(),
        fade_seconds: 1.0,
    };
    assert_eq!(
        refused_lab_action_live(&store, true),
        store_rule.meta().live_refusal
    );
    let game = action(serde_json::json!({"do": "game", "builtin": true}));
    assert_eq!(refused_lab_action_live(&game, true), None);
    assert_eq!(
        refused_lab_action_live(&game, false),
        Command::PlayRoomBreaker.meta().live_refusal
    );

    // Live, with no show on the wall, a surface may be renamed: the command says so, and
    // does it.
    e.enter_show_mode();
    let old = e.project.surfaces[0].id.clone();
    let rename = Command::RenameSurface {
        old,
        new: "window".into(),
    };
    assert!(e.wall_can_be_borrowed());
    ask(&mut e, rename, 1.0).unwrap();
    assert!(e.project.surface("window").is_some());
}

#[test]
fn command_bus_enforces_auth_scope_live_policy_and_busy_guard() {
    let mut e = Editor::new(demo_project(), None);
    let out_id = e.project.outputs[0].id.clone();

    // Osc / PhoneRemote are blocked from LocalUi-only structural commands like AddSurface/Undo.
    let err = e
        .dispatch(
            CommandEnvelope::new(
                Actor::Osc,
                Command::AddSurface {
                    output: out_id.clone(),
                },
            ),
            0.0,
        )
        .unwrap_err();
    assert!(err.contains("not authorized"), "{err}");

    let err_remote = e
        .dispatch(CommandEnvelope::new(Actor::PhoneRemote, Command::Undo), 0.0)
        .unwrap_err();
    assert!(err_remote.contains("not authorized"), "{err_remote}");

    // Live Show Mode blocks RefusedLive commands while allowing Blackout / SetParam.
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    assert!(e
        .dispatch(
            CommandEnvelope::new(
                Actor::Lab,
                Command::AddSurface {
                    output: out_id.clone(),
                },
            ),
            1.0,
        )
        .is_ok());

    e.cue_go(0, 1.0);
    e.tick_ambient(1.1);
    assert!(!e.wall_can_be_borrowed());
    assert!(e
        .dispatch(
            CommandEnvelope::new(Actor::Lab, Command::AddSurface { output: out_id }),
            1.2,
        )
        .is_err());
    assert!(e
        .dispatch(
            CommandEnvelope::new(Actor::Osc, Command::ToggleBlackout),
            1.3
        )
        .is_ok());
    e.exit_show_mode();

    // Unknown names suggest the nearest candidates.
    let bad_surf = e
        .dispatch(
            CommandEnvelope::new(Actor::Lab, Command::SelectSurface { id: "wal".into() }),
            2.5,
        )
        .unwrap_err();
    assert!(bad_surf.contains("No surface"), "{bad_surf}");
    assert!(bad_surf.contains("Did you mean"), "{bad_surf}");

    // BusyGuard blocks HardwareOptical scans while scan_pattern is active.
    e.scan_pattern = Some((
        "left".into(),
        Arc::new(lumap_sources::Frame::solid(4, 4, [0, 0, 0, 255])),
    ));
    let busy_err = e
        .dispatch(CommandEnvelope::new(Actor::Palette, Command::ScanAll), 2.0)
        .unwrap_err();
    assert!(busy_err.contains("scan is already running"), "{busy_err}");
    e.scan_pattern = None;
}

#[test]
fn shell_deferred_commands_refuse_honestly_without_sentinel() {
    use lumap_core::shell_deferral::FORBIDDEN_SENTINEL;
    let mut e = Editor::new(demo_project(), None);
    let commands = [
        Command::ToggleProjectors,
        Command::Save,
        Command::RescanDisplays,
        Command::ScanAll,
        Command::AlignCheck,
        Command::ApplyRoomEffect {
            effect: lumap_core::project::RoomEffect::Trace,
        },
    ];
    for cmd in commands {
        let err = e
            .dispatch(CommandEnvelope::new(Actor::Palette, cmd.clone()), 3.0)
            .unwrap_err();
        assert!(!err.is_empty(), "{cmd:?} returned empty error");
        assert!(
            !err.contains(FORBIDDEN_SENTINEL),
            "{cmd:?} leaked sentinel: {err}"
        );
        let entry = e.bus.recent_audit().back().unwrap();
        assert!(!entry.accepted, "{cmd:?} recorded as accepted");
        assert!(
            entry
                .reason
                .as_deref()
                .is_some_and(|r| !r.contains(FORBIDDEN_SENTINEL)),
            "{cmd:?} audit reason: {:?}",
            entry.reason
        );
    }
    // Verify plain next-step wording on Save and ToggleProjectors.
    let save_err = e
        .dispatch(CommandEnvelope::new(Actor::Palette, Command::Save), 4.0)
        .unwrap_err();
    assert_eq!(save_err, "I cannot save from here. Press Ctrl+S.");
    let proj_err = e
        .dispatch(
            CommandEnvelope::new(Actor::Palette, Command::ToggleProjectors),
            4.1,
        )
        .unwrap_err();
    assert_eq!(
        proj_err,
        "I cannot open the projector windows from here. Press F10 or use the output pill."
    );
}

#[test]
fn shell_deferred_window_and_scan_commands_refuse_during_show_mode() {
    let mut e = Editor::new(demo_project(), None);
    e.enter_show_mode();
    for cmd in [
        Command::ToggleProjectors,
        Command::RescanDisplays,
        Command::ScanAll,
        Command::AlignCheck,
    ] {
        let err = e
            .dispatch(CommandEnvelope::new(Actor::Palette, cmd.clone()), 5.0)
            .unwrap_err();
        assert!(!err.is_empty(), "{cmd:?} returned empty error in show mode");
        assert!(
            !err.contains(lumap_core::shell_deferral::FORBIDDEN_SENTINEL),
            "{cmd:?} leaked sentinel: {err}"
        );
    }
    e.exit_show_mode();
}
