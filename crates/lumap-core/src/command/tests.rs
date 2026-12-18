#![allow(clippy::unwrap_used)]
use super::*;
use proptest::prelude::*;

#[test]
fn command_and_query_schemas_are_generated_and_round_trip() {
    let cmd_schema = command_schema_json();
    assert!(cmd_schema.is_object());
    let cmd_text = cmd_schema.to_string();
    assert!(cmd_text.contains("toggle_blackout"));
    assert!(cmd_text.contains("set_wall_held"));

    let q_schema = query_schema_json();
    assert!(q_schema.is_object());
    assert!(q_schema.to_string().contains("stage_state"));

    let env = CommandEnvelope::new(
        Actor::Palette,
        Command::SetParam {
            address: "/show/master".into(),
            value: ParamValue::Number(0.5),
        },
    );
    let raw = serde_json::to_string(&env).unwrap();
    let back: CommandEnvelope = serde_json::from_str(&raw).unwrap();
    assert_eq!(back, env);
    assert_eq!(back.command.meta().id, "param.set");

    let q = Query::CompanionEvents { since: Some(42) };
    let q_raw = serde_json::to_string(&q).unwrap();
    let q_back: Query = serde_json::from_str(&q_raw).unwrap();
    assert_eq!(q_back, q);
}

#[test]
fn actor_scopes_and_policies_are_consistent() {
    assert!(!Actor::Osc.allows_scope(AuthScope::LocalUi));
    assert!(Actor::Osc.allows_scope(AuthScope::ExternalControl));
    assert!(Actor::PhoneRemote.allows_scope(AuthScope::PhoneRemote));
    assert!(!Actor::PhoneRemote.allows_scope(AuthScope::LocalUi));
    assert!(Actor::Lab.allows_scope(AuthScope::LocalUi));
    assert!(Command::ScanAll.meta().camera_sensitive);
    assert_eq!(Command::Undo.meta().live_policy, LivePolicy::RefusedLive);
}

#[test]
fn an_atmosphere_is_a_bus_command_any_controller_may_send() {
    let cmd = Command::ApplyAtmosphere {
        preset: "Calm night".into(),
    };
    let raw = serde_json::to_value(&cmd).unwrap();
    assert_eq!(raw["cmd"], "apply_atmosphere");
    assert_eq!(raw["preset"], "Calm night");
    assert_eq!(serde_json::from_value::<Command>(raw).unwrap(), cmd);
    let meta = cmd.meta();
    assert_eq!(meta.id, "ambient.atmosphere");
    assert!(meta.says.contains("Calm night"));
    // The same policy as the ambient pieces the companion puts up: live, undoable, and for
    // rules, OSC and the phone alike.
    let piece = Command::AmbientSetPiece {
        piece: None,
        shows: None,
        place: None,
        visible: None,
        day_parts: None,
    }
    .meta();
    assert_eq!(meta.live_policy, piece.live_policy);
    assert_eq!(meta.auth_scope, piece.auth_scope);
    assert_eq!(meta.undo_mode, UndoMode::Undoable);
    assert!(Actor::Rule.allows_scope(meta.auth_scope));
}

#[test]
fn companion_actor_and_own_commands_round_trip() {
    use crate::companion::rights::CompanionAsker;
    let cmds = [
        Command::CompanionMove {
            x: None,
            y: None,
            surface: Some("door".into()),
            size: None,
            instant: false,
        },
        Command::CompanionMood {
            mood: CompanionMood::Happy,
        },
        Command::CompanionLookAt { target: None },
        Command::CompanionQuiet {
            minutes: Some(30),
            quiet: None,
        },
        Command::CompanionCard {
            title: "Note".into(),
            body: "Hello".into(),
            bullets: vec!["one".into()],
            progress: Some(0.5),
            clear: false,
        },
    ];
    for cmd in cmds {
        let env = CommandEnvelope::new(Actor::Companion(CompanionAsker::Phone), cmd.clone());
        let raw = serde_json::to_string(&env).unwrap();
        let back: CommandEnvelope = serde_json::from_str(&raw).unwrap();
        assert_eq!(back, env);
        assert_eq!(cmd.meta().auth_scope, AuthScope::ExternalControl);
    }
    assert!(!Actor::Companion(CompanionAsker::GuestPhone).allows_scope(AuthScope::LabLocal));
    assert!(Actor::Companion(CompanionAsker::Phone).allows_scope(AuthScope::PhoneRemote));
}

proptest! {
    #[test]
    fn proptest_command_envelope_round_trip(
        addr in "[a-z0-9_/-]{1,24}",
        cents in -100_000_i32..=100_000_i32,
        topic in "[a-zA-Z0-9_-]{1,16}",
        title in ".*",
    ) {
        let cmd = Command::SetParam {
            address: format!("/{addr}"),
            value: ParamValue::Number(f64::from(cents) / 100.0),
        };
        let env = CommandEnvelope::new(Actor::Osc, cmd);
        let json = serde_json::to_string(&env).unwrap();
        let decoded: CommandEnvelope = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(decoded, env);

        let note = Command::DispatchNotification {
            topic,
            title,
            body: String::new(),
        };
        let note_raw = serde_json::to_string(&note).unwrap();
        let note_dec: Command = serde_json::from_str(&note_raw).unwrap();
        prop_assert_eq!(note_dec, note);
    }
}
