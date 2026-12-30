use super::{AuthScope, Command, CommandMeta, LivePolicy, Query, Risk, UndoMode};

impl Command {
    /// Returns static + contextual metadata (`id`, `title`, shortcut, policy, scope, risk).
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn meta(&self) -> CommandMeta {
        match self {
            Self::SetParam { address, .. } => CommandMeta {
                id: "param.set",
                title: "Set parameter",
                shortcut: None,
                says: format!("set {address}"),
                place: None,
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: address.starts_with("/cam/"),
            },
            Self::GoCue { id: Some(id) } => CommandMeta {
                id: "show.cue_go",
                title: "Go cue",
                shortcut: Some("Space"),
                says: format!("GO cue {id}"),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::GoCue { id: None } => CommandMeta {
                id: "show.cue_go_next",
                title: "Go next cue",
                shortcut: Some("Space"),
                says: "GO next cue".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::StopShow => CommandMeta {
                id: "show.stop",
                title: "Stop show",
                shortcut: None,
                says: "stop show".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::StoreCue { name, .. } => CommandMeta {
                id: "show.cue_store",
                title: "Store cue",
                shortcut: None,
                says: format!("store cue {name}"),
                place: Some("Perform"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to store a cue."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::ToggleBlackout => CommandMeta {
                id: "show.blackout",
                title: "Toggle Blackout",
                shortcut: Some("B"),
                says: "toggle blackout".into(),
                place: None,
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::Identify => CommandMeta {
                id: "output.identify",
                title: "Identify projectors",
                shortcut: Some("I"),
                says: "identify projectors".into(),
                place: Some("Rig"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to identify the projectors."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::SetWallHeld { held } => CommandMeta {
                id: "stage.hold_wall",
                title: if *held { "Hold wall" } else { "Resume live wall" },
                shortcut: None,
                says: if *held { "hold wall snapshot" } else { "resume live wall" }.into(),
                place: None,
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::PushToWall => CommandMeta {
                id: "stage.push_wall",
                title: "Push to wall",
                shortcut: None,
                says: "push edits to wall".into(),
                place: None,
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::GoLive => CommandMeta {
                id: "show.go_live",
                title: "Go live (Show Mode)",
                shortcut: Some("F10"),
                says: "go live".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::Destructive,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::LeaveLive => CommandMeta {
                id: "show.leave_live",
                title: "Leave Show Mode",
                shortcut: Some("Esc Esc"),
                says: "leave live show mode".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::Destructive,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::SetAmbientEnabled { enabled } => CommandMeta {
                id: "ambient.enable",
                title: if *enabled { "Enable ambient" } else { "Disable ambient" },
                shortcut: None,
                says: if *enabled { "enable ambient" } else { "disable ambient" }.into(),
                place: Some("Ambient"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::ShowAmbient { on } => CommandMeta {
                id: "ambient.show",
                title: if *on { "Show ambient" } else { "Hide ambient" },
                shortcut: None,
                says: if *on { "show ambient on wall" } else { "hide ambient" }.into(),
                place: Some("Ambient"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::ToggleAmbient => CommandMeta {
                id: "ambient.toggle",
                title: "Toggle ambient on wall",
                shortcut: Some("A"),
                says: "toggle ambient on wall".into(),
                place: Some("Ambient"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::ApplyAtmosphere { preset } => CommandMeta {
                id: "ambient.atmosphere",
                title: "Apply atmosphere",
                shortcut: None,
                says: format!("put up the {preset} atmosphere"),
                place: Some("Ambient"),
                // As for the ambient pieces: allowed live (an always-on room is live all day),
                // and the editor refuses it while a show has the room.
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::PlayRoomBreaker => CommandMeta {
                id: "game.play_room_breaker",
                title: "Play Room Breaker",
                shortcut: None,
                says: "play Room Breaker".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("Stop the running show to launch Room Breaker."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::PlayRoomGame { game } => CommandMeta {
                id: "game.play_room_game",
                title: "Play a room game",
                shortcut: None,
                says: match crate::arcade::GameKind::parse(game) {
                    Some(kind) => format!("play {}", kind.title()),
                    None => format!("play {game}"),
                },
                place: Some("Perform"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("Stop the running show to launch a room game."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::StopRoomBreaker => CommandMeta {
                id: "game.stop_room_breaker",
                title: "Stop the room game",
                shortcut: Some("Esc"),
                says: "stop the room game".into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::ToggleGameMode { enabled } => CommandMeta {
                id: "game.toggle_spout",
                title: "Toggle Game Mode (Spout)",
                shortcut: None,
                says: if *enabled { "enable Game Mode" } else { "disable Game Mode" }.into(),
                place: Some("Perform"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::ApplyRoomEffect { effect } => CommandMeta {
                id: "content.room_effect",
                title: "Apply room effect",
                shortcut: None,
                says: format!("apply room effect {effect:?}"),
                place: Some("Design"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to apply room effects."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::SetCompanionEnabled { enabled } => CommandMeta {
                id: "companion.enable",
                title: if *enabled { "Enable AI Companion" } else { "Disable AI Companion" },
                shortcut: None,
                says: if *enabled { "enable AI Companion" } else { "disable AI Companion" }.into(),
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::CompanionMove {
                x, y, surface, ..
            } => CommandMeta {
                id: "companion.move",
                title: "Move companion",
                shortcut: None,
                says: match (surface, x, y) {
                    (Some(place), _, _) => format!("move companion to {place}"),
                    (None, Some(px), Some(py)) => format!("move companion to ({px:.2}, {py:.2})"),
                    _ => "move companion home".into(),
                },
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::CompanionMood { mood } => CommandMeta {
                id: "companion.mood",
                title: "Set companion mood",
                shortcut: None,
                says: format!("set companion mood to {}", mood.slug()),
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::CompanionLookAt { target } => CommandMeta {
                id: "companion.look_at",
                title: "Companion look at",
                shortcut: None,
                says: match target {
                    Some(t) => format!("look at {t}"),
                    None => "look at the person".into(),
                },
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::CompanionQuiet { minutes, quiet } => {
                let wake = *quiet == Some(false) || *minutes == Some(0);
                CommandMeta {
                    id: "companion.quiet",
                    title: if wake { "Wake companion" } else { "Quiet companion" },
                    shortcut: None,
                    says: if wake {
                        "wake companion up".into()
                    } else if let Some(m) = minutes {
                        format!("quiet companion for {m} minutes")
                    } else {
                        "quiet companion".into()
                    },
                    place: Some("Interactive"),
                    live_policy: LivePolicy::Allowed,
                    live_refusal: None,
                    undo_mode: UndoMode::LiveTransient,
                    risk: Risk::StageVisible,
                    auth_scope: AuthScope::ExternalControl,
                    camera_sensitive: false,
                }
            },
            Self::CompanionCard { title, clear, .. } => CommandMeta {
                id: "companion.card",
                title: if *clear { "Clear companion card" } else { "Show companion card" },
                shortcut: None,
                says: if *clear {
                    "clear companion card".into()
                } else if title.trim().is_empty() {
                    "show companion card".into()
                } else {
                    format!("show card {title}")
                },
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::DispatchNotification { topic, .. } => CommandMeta {
                id: "rules.notify",
                title: "Send notification",
                shortcut: None,
                says: format!("notify topic {topic}"),
                place: Some("Interactive"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::SelectSurface { id } => CommandMeta {
                id: "map.select_surface",
                title: "Select surface",
                shortcut: None,
                says: format!("select surface {id}"),
                place: Some("Design"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::ReadOnly,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::AddSurface { output } => CommandMeta {
                id: "map.add_surface",
                title: "Add surface",
                shortcut: None,
                says: format!("add a surface to {output}"),
                place: Some("Design"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::MapRoom { projector, .. } => CommandMeta {
                id: "map.map_room",
                title: "Map the room",
                shortcut: None,
                says: match projector {
                    Some(id) => format!("make a surface on every place {id}'s scan found"),
                    None => "make a surface on every place the scan found".into(),
                },
                place: Some("Design"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::RenameSurface { old, new } => CommandMeta {
                id: "map.rename_surface",
                title: "Rename surface",
                shortcut: None,
                says: format!("rename {old} to {new}"),
                place: Some("Design"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::SetSurfaceNicknames { surface, nicknames } => CommandMeta {
                id: "map.surface_nicknames",
                title: "Set surface nicknames",
                shortcut: None,
                says: if nicknames.is_empty() {
                    format!("clear the nicknames of {surface}")
                } else {
                    format!("call {surface} {}", nicknames.join(", "))
                },
                place: Some("Design"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end to rename the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::AmbientAddPiece { .. }
            | Self::AmbientRemovePiece { .. }
            | Self::AmbientReplacePiece { .. }
            | Self::AmbientMovePiece { .. }
            | Self::AmbientSetPiece { .. } => ambient_meta(self),
            Self::ApplyLook { look, surface } => CommandMeta {
                id: "content.apply_look",
                title: "Apply look",
                shortcut: None,
                says: match surface {
                    Some(s) => format!("apply {look} to {s}"),
                    None => format!("apply {look} everywhere"),
                },
                place: Some("Design"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::SetOverlay { output, overlay } => CommandMeta {
                id: "output.overlay",
                title: "Set calibration overlay",
                shortcut: None,
                says: match overlay {
                    Some(o) => format!("show {o:?} overlay on {output}"),
                    None => format!("clear overlay on {output}"),
                },
                place: Some("Rig"),
                // Taking a pattern down only gives the wall back to the show: always allowed.
                live_policy: if overlay.is_some() {
                    LivePolicy::AllowedWhenWallFree
                } else {
                    LivePolicy::Allowed
                },
                live_refusal: overlay.map(|_| "A show is running: wait for it to end, or leave show mode, to put up a pattern."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::OpenWindow { output } => CommandMeta {
                id: "output.open_window",
                title: "Open output window",
                shortcut: None,
                says: format!("open {output} window"),
                place: Some("Rig"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::CloseWindow { output } => CommandMeta {
                id: "output.close_window",
                title: "Close output window",
                shortcut: None,
                says: format!("close {output} window"),
                place: Some("Rig"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("A projector's window stays open during the show."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::ToggleProjectors => CommandMeta {
                id: "output.toggle_all",
                title: "Show / hide projector windows",
                shortcut: None,
                says: "toggle projector windows".into(),
                place: None,
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("A projector's window stays open during the show."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::Undo => CommandMeta {
                id: "edit.undo",
                title: "Undo",
                shortcut: Some("Ctrl+Z"),
                says: "undo".into(),
                place: None,
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to undo or redo."),
                undo_mode: UndoMode::HistoryOp,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::Redo => CommandMeta {
                id: "edit.redo",
                title: "Redo",
                shortcut: Some("Ctrl+Y"),
                says: "redo".into(),
                place: None,
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to undo or redo."),
                undo_mode: UndoMode::HistoryOp,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::Save => CommandMeta {
                id: "file.save",
                title: "Save show",
                shortcut: Some("Ctrl+S"),
                says: "save show".into(),
                place: None,
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::ReadOnly,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::RescanDisplays => CommandMeta {
                id: "setup.rescan_displays",
                title: "Rescan displays",
                shortcut: None,
                says: "rescan displays".into(),
                place: Some("Rig"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::ReadOnly,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::ScanAll => CommandMeta {
                id: "scan.all",
                title: "Scan the room (every projector)",
                shortcut: None,
                says: "scan every projector".into(),
                place: Some("Rig"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to scan."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::HardwareOptical,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: true,
            },
            Self::AlignCheck => CommandMeta {
                id: "scan.align_check",
                title: "Check projector alignment",
                shortcut: None,
                says: "check projector alignment".into(),
                place: Some("Rig"),
                live_policy: LivePolicy::RefusedLive,
                live_refusal: Some("Leave show mode to check the alignment."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::HardwareOptical,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: true,
            },
        }
    }
}

/// What an `ambient_*` command says: the request in a line, before its names are resolved.
fn ambient_meta(cmd: &Command) -> CommandMeta {
    let (id, title, says) = match cmd {
        Command::AmbientAddPiece { what, place, .. } => (
            "ambient.add_piece",
            "Put up an ambient piece",
            format!("put {} on {place}", what_in_words(what)),
        ),
        Command::AmbientRemovePiece {
            piece,
            shows,
            place,
            ..
        } => (
            "ambient.remove_piece",
            "Take down an ambient piece",
            format!(
                "take down {}",
                which_in_words(piece.as_deref(), shows.as_deref(), place.as_deref())
            ),
        ),
        Command::AmbientReplacePiece {
            piece,
            shows,
            place,
            what,
        } => (
            "ambient.replace_piece",
            "Replace an ambient piece",
            format!(
                "show {} on {}",
                what_in_words(what),
                which_in_words(piece.as_deref(), shows.as_deref(), place.as_deref())
            ),
        ),
        Command::AmbientMovePiece {
            piece,
            shows,
            place,
            to,
            ..
        } => (
            "ambient.move_piece",
            "Move an ambient piece",
            format!(
                "move {} to {to}",
                which_in_words(piece.as_deref(), shows.as_deref(), place.as_deref())
            ),
        ),
        Command::AmbientSetPiece {
            piece,
            shows,
            place,
            ..
        } => (
            "ambient.set_piece",
            "Set an ambient piece",
            format!(
                "set {}",
                which_in_words(piece.as_deref(), shows.as_deref(), place.as_deref())
            ),
        ),
        _ => ("ambient.piece", "Ambient piece", String::new()),
    };
    CommandMeta {
        id,
        title,
        shortcut: None,
        says,
        place: Some("Ambient"),
        // The scene is the one thing that may change while live (an always-on room is live all
        // day); the editor refuses it while a show has the room.
        live_policy: LivePolicy::Allowed,
        live_refusal: None,
        undo_mode: UndoMode::Undoable,
        risk: Risk::StageVisible,
        auth_scope: AuthScope::ExternalControl,
        camera_sensitive: false,
    }
}

fn what_in_words(what: &crate::companion::ambient::PieceWhat) -> String {
    [
        &what.widget,
        &what.look,
        &what.illusion,
        &what.soundscape,
        &what.name,
    ]
    .into_iter()
    .flatten()
    .next()
    .map_or_else(|| "something".to_string(), |n| format!("the {n}"))
}

fn which_in_words(piece: Option<&str>, shows: Option<&str>, place: Option<&str>) -> String {
    match (piece, shows, place) {
        (Some(id), _, _) => format!("piece {id}"),
        (None, Some(s), Some(p)) => format!("the {s} on {p}"),
        (None, Some(s), None) => format!("the {s}"),
        (None, None, Some(p)) => format!("what is on {p}"),
        (None, None, None) => "a piece".into(),
    }
}

/// Reads the discriminator of a tagged variant in the command or query schema.
#[must_use]
pub fn schema_variant_tag<'a>(variant: &'a serde_json::Value, tag: &str) -> Option<&'a str> {
    let property = &variant["properties"][tag];
    property["const"]
        .as_str()
        .or_else(|| property["enum"][0].as_str())
}

/// JSON Schema document for [`Command`].
#[must_use]
pub fn command_schema_json() -> serde_json::Value {
    let schema = schemars::generate::SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<Command>();
    serde_json::to_value(schema).unwrap_or(serde_json::Value::Null)
}

/// JSON Schema document for [`Query`].
#[must_use]
pub fn query_schema_json() -> serde_json::Value {
    let schema = schemars::generate::SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<Query>();
    serde_json::to_value(schema).unwrap_or(serde_json::Value::Null)
}
