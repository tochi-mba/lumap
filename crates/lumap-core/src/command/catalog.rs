//! One example of every [`Command`] and [`Query`] variant, so tool lists (MCP, the Co-Pilot) can
//! read each variant's metadata without hand-kept tables. The `match` in [`variant_name`] has
//! no catch-all: a new variant does not compile until it is listed here.

use super::{Command, Query};
use crate::companion::ambient::PieceWhat;
use crate::companion::CompanionMood;
use crate::params::ParamValue;
use crate::project::RoomEffect;

/// The serde tag of a command (`"set_param"`, `"toggle_blackout"`, ...).
#[must_use]
pub fn variant_name(cmd: &Command) -> &'static str {
    match cmd {
        Command::SetParam { .. } => "set_param",
        Command::GoCue { .. } => "go_cue",
        Command::StopShow => "stop_show",
        Command::StoreCue { .. } => "store_cue",
        Command::ToggleBlackout => "toggle_blackout",
        Command::Identify => "identify",
        Command::SetWallHeld { .. } => "set_wall_held",
        Command::PushToWall => "push_to_wall",
        Command::GoLive => "go_live",
        Command::LeaveLive => "leave_live",
        Command::SetAmbientEnabled { .. } => "set_ambient_enabled",
        Command::ShowAmbient { .. } => "show_ambient",
        Command::ToggleAmbient => "toggle_ambient",
        Command::ApplyAtmosphere { .. } => "apply_atmosphere",
        Command::PlayRoomBreaker => "play_room_breaker",
        Command::StopRoomBreaker => "stop_room_breaker",
        Command::PlayRoomGame { .. } => "play_room_game",
        Command::ToggleGameMode { .. } => "toggle_game_mode",
        Command::ApplyRoomEffect { .. } => "apply_room_effect",
        Command::SetCompanionEnabled { .. } => "set_companion_enabled",
        Command::CompanionMove { .. } => "companion_move",
        Command::CompanionMood { .. } => "companion_mood",
        Command::CompanionLookAt { .. } => "companion_look_at",
        Command::CompanionQuiet { .. } => "companion_quiet",
        Command::CompanionCard { .. } => "companion_card",
        Command::DispatchNotification { .. } => "dispatch_notification",
        Command::SelectSurface { .. } => "select_surface",
        Command::AddSurface { .. } => "add_surface",
        Command::MapRoom { .. } => "map_room",
        Command::RenameSurface { .. } => "rename_surface",
        Command::SetSurfaceNicknames { .. } => "set_surface_nicknames",
        Command::AmbientAddPiece { .. } => "ambient_add_piece",
        Command::AmbientRemovePiece { .. } => "ambient_remove_piece",
        Command::AmbientReplacePiece { .. } => "ambient_replace_piece",
        Command::AmbientMovePiece { .. } => "ambient_move_piece",
        Command::AmbientSetPiece { .. } => "ambient_set_piece",
        Command::ApplyLook { .. } => "apply_look",
        Command::SetOverlay { .. } => "set_overlay",
        Command::OpenWindow { .. } => "open_window",
        Command::CloseWindow { .. } => "close_window",
        Command::ToggleProjectors => "toggle_projectors",
        Command::Undo => "undo",
        Command::Redo => "redo",
        Command::Save => "save",
        Command::RescanDisplays => "rescan_displays",
        Command::ScanAll => "scan_all",
        Command::AlignCheck => "align_check",
    }
}

/// One example of every command variant (`GoCue` once, with an id).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn command_examples() -> Vec<Command> {
    let s = String::new;
    vec![
        Command::SetParam {
            address: "/show/master".into(),
            value: ParamValue::Number(1.0),
        },
        Command::GoCue { id: None },
        Command::StopShow,
        Command::StoreCue {
            name: s(),
            fade_seconds: 0.0,
        },
        Command::ToggleBlackout,
        Command::Identify,
        Command::SetWallHeld { held: true },
        Command::PushToWall,
        Command::GoLive,
        Command::LeaveLive,
        Command::SetAmbientEnabled { enabled: true },
        Command::ShowAmbient { on: true },
        Command::ToggleAmbient,
        Command::ApplyAtmosphere {
            preset: "Warm room".into(),
        },
        Command::PlayRoomBreaker,
        Command::StopRoomBreaker,
        Command::PlayRoomGame {
            game: "light_chase".into(),
        },
        Command::ToggleGameMode { enabled: true },
        Command::ApplyRoomEffect {
            effect: RoomEffect::Trace,
        },
        Command::SetCompanionEnabled { enabled: true },
        Command::CompanionMove {
            x: None,
            y: None,
            surface: Some("the shelf".into()),
            size: None,
            instant: false,
        },
        Command::CompanionMood {
            mood: CompanionMood::Happy,
        },
        Command::CompanionLookAt {
            target: Some("the door".into()),
        },
        Command::CompanionQuiet {
            minutes: Some(60),
            quiet: None,
        },
        Command::CompanionCard {
            title: "Timer".into(),
            body: "Tea is ready".into(),
            bullets: Vec::new(),
            progress: None,
            clear: false,
        },
        Command::DispatchNotification {
            topic: s(),
            title: s(),
            body: s(),
        },
        Command::SelectSurface { id: s() },
        Command::AddSurface { output: s() },
        Command::MapRoom {
            projector: None,
            leave_out: Vec::new(),
        },
        Command::RenameSurface { old: s(), new: s() },
        Command::SetSurfaceNicknames {
            surface: s(),
            nicknames: vec![s()],
        },
        Command::AmbientAddPiece {
            what: PieceWhat {
                illusion: Some("globe".into()),
                ..PieceWhat::default()
            },
            place: "surface 2".into(),
            zone: None,
        },
        Command::AmbientRemovePiece {
            piece: None,
            shows: Some("clock".into()),
            place: None,
            all: false,
        },
        Command::AmbientReplacePiece {
            piece: None,
            shows: None,
            place: Some("the shelf".into()),
            what: PieceWhat::default(),
        },
        Command::AmbientMovePiece {
            piece: None,
            shows: Some("clock".into()),
            place: None,
            to: s(),
            zone: None,
        },
        Command::AmbientSetPiece {
            piece: None,
            shows: None,
            place: None,
            visible: Some(false),
            day_parts: None,
        },
        Command::ApplyLook {
            look: s(),
            surface: None,
        },
        Command::SetOverlay {
            output: s(),
            overlay: None,
        },
        Command::OpenWindow { output: s() },
        Command::CloseWindow { output: s() },
        Command::ToggleProjectors,
        Command::Undo,
        Command::Redo,
        Command::Save,
        Command::RescanDisplays,
        Command::ScanAll,
        Command::AlignCheck,
    ]
}

/// The serde tag of a query.
#[must_use]
pub fn query_name(q: &Query) -> &'static str {
    match q {
        Query::State => "state",
        Query::StageState => "stage_state",
        Query::Surfaces => "surfaces",
        Query::Ambient => "ambient",
        Query::Cues => "cues",
        Query::CompanionZones => "companion_zones",
        Query::CompanionEvents { .. } => "companion_events",
        Query::Logs { .. } => "logs",
        Query::Activity { .. } => "activity",
        Query::CommandSchema => "command_schema",
    }
}

/// One example of every query variant.
#[must_use]
pub fn query_examples() -> Vec<Query> {
    vec![
        Query::State,
        Query::StageState,
        Query::Surfaces,
        Query::Ambient,
        Query::Cues,
        Query::CompanionZones,
        Query::CompanionEvents { since: None },
        Query::Logs { lines: None },
        Query::Activity { limit: None },
        Query::CommandSchema,
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::command::{command_schema_json, query_schema_json};

    #[test]
    fn examples_cover_every_variant_and_match_the_serde_tags() {
        let cmds = command_examples();
        let schema = command_schema_json();
        assert_eq!(cmds.len(), schema["oneOf"].as_array().unwrap().len());
        for c in &cmds {
            let v = serde_json::to_value(c).unwrap();
            assert_eq!(v["cmd"], variant_name(c));
            assert!(!c.meta().id.is_empty());
        }
        let qs = query_examples();
        assert_eq!(
            qs.len(),
            query_schema_json()["oneOf"].as_array().unwrap().len()
        );
        for q in &qs {
            assert_eq!(serde_json::to_value(q).unwrap()["query"], query_name(q));
        }
    }
}
