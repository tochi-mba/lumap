//! Canonical command and query protocol shared by UI buttons, Command Palette, keyboard
//! shortcuts, Lab HTTP, Phone Remote, OSC/MIDI, MCP tools, Assistant, and automation rules.

use crate::params::ParamValue;
use crate::project::{Overlay, RoomEffect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Origin of a dispatched command for authorization, undo attribution, and audit logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    /// Direct desktop UI interaction.
    Person,
    /// `Ctrl+K` command palette.
    Palette,
    /// Global keyboard shortcut.
    Shortcut,
    /// Local HTTP Lab automation (`lumap --lab`).
    Lab,
    /// Authenticated Phone Remote web UI.
    PhoneRemote,
    /// Open Sound Control UDP message.
    Osc,
    /// Hardware MIDI control message.
    Midi,
    /// Model Context Protocol companion tool call.
    Mcp,
    /// AI Room Assistant approved action.
    Assistant,
    /// IFTTT rule automation engine.
    Rule,
}

impl Actor {
    /// Human-readable actor prefix for audit logs and undo descriptions.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Palette => "Palette",
            Self::Shortcut => "Shortcut",
            Self::Lab => "Lab",
            Self::PhoneRemote => "Remote",
            Self::Osc => "OSC",
            Self::Midi => "MIDI",
            Self::Mcp => "MCP",
            Self::Assistant => "Assistant",
            Self::Rule => "Rule",
        }
    }

    /// True if `self` is permitted to invoke a command requiring `scope`.
    #[must_use]
    pub const fn allows_scope(self, scope: AuthScope) -> bool {
        match scope {
            AuthScope::LocalUi => {
                matches!(
                    self,
                    Self::Person | Self::Palette | Self::Shortcut | Self::Lab
                )
            }
            AuthScope::LabLocal => matches!(
                self,
                Self::Person | Self::Palette | Self::Shortcut | Self::Lab | Self::Assistant
            ),
            AuthScope::PhoneRemote => matches!(
                self,
                Self::Person
                    | Self::Palette
                    | Self::Shortcut
                    | Self::Lab
                    | Self::PhoneRemote
                    | Self::Assistant
            ),
            AuthScope::ExternalControl | AuthScope::Assistant => true,
        }
    }
}

/// Whether a command may execute while Show Mode is locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LivePolicy {
    /// Allowed at any time, including during live Show Mode.
    Allowed,
    /// Allowed in Show Mode only when the wall is not busy with an active show sequence.
    AllowedWhenWallFree,
    /// Refused while live Show Mode is active.
    RefusedLive,
}

/// How a command interacts with Undo/Redo history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UndoMode {
    /// Recorded onto the project undo stack.
    Undoable,
    /// Runtime-only or controller live tweak (not pushed to undo history).
    LiveTransient,
    /// History operation itself (`Undo` / `Redo`).
    HistoryOp,
}

/// Operational impact classification of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// No visible stage change (selection, history navigation, saving).
    ReadOnly,
    /// Reversible state edit on the workspace.
    Safe,
    /// Immediately alters live projector output or active stage mode.
    StageVisible,
    /// Uses physical projector/camera optics (scans, alignment checks).
    HardwareOptical,
    /// Locks/unlocks live show safety or alters structural project layout.
    Destructive,
}

/// Minimum trust boundary required to invoke a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthScope {
    /// Local desktop operator, Palette, Shortcuts, or Lab test harness only.
    LocalUi,
    /// Local operator or authorized AI Assistant.
    LabLocal,
    /// Authenticated Phone Remote session and local actors.
    PhoneRemote,
    /// Live show control buses (OSC, MIDI, MCP, Rules, Remote, Local).
    ExternalControl,
    /// Authorized AI Assistant actions and above.
    Assistant,
}

/// Single source of metadata for every [`Command`] across palette, shortcuts, docs, and APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CommandMeta {
    /// Stable dotted command identifier (e.g. `"show.blackout"`).
    pub id: &'static str,
    /// Short title displayed in menus and the Command Palette.
    pub title: &'static str,
    /// Optional primary shortcut hint.
    pub shortcut: Option<&'static str>,
    /// Plain-English description of this invocation.
    pub says: String,
    /// Default workspace hint (`"Setup"`, `"Map"`, `"Content"`, `"Show"`, or global).
    pub place: Option<&'static str>,
    /// Behavior under live Show Mode lock.
    pub live_policy: LivePolicy,
    /// Human-readable message if refused in Show Mode.
    pub live_refusal: Option<&'static str>,
    /// Undo stack interaction mode.
    pub undo_mode: UndoMode,
    /// Operational risk classification.
    pub risk: Risk,
    /// Minimum authorization scope required.
    pub auth_scope: AuthScope,
    /// True when execution touches cameras, scans, or room imagery.
    pub camera_sensitive: bool,
}

/// Canonical typed command vocabulary routed through `Editor::dispatch`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Change any parameter address (`/show/master`, `/surface/<id>/opacity`, `/lightbar/*`, ...).
    SetParam {
        /// Parameter address path.
        address: String,
        /// Target value.
        value: ParamValue,
    },
    /// Fire a cue by id, or advance to the next cue when `None`.
    GoCue {
        /// Optional cue identifier.
        id: Option<String>,
    },
    /// Stop active cue playback and soundtrack transport.
    StopShow,
    /// Snapshot the current scene into a new named cue.
    StoreCue {
        /// Cue display name.
        name: String,
        /// Crossfade duration in seconds.
        fade_seconds: f64,
    },
    /// Toggle global projector and controller blackout.
    ToggleBlackout,
    /// Flash projector labels on their walls.
    Identify,
    /// Engage or release OBS-style Hold Wall snapshot isolation.
    SetWallHeld {
        /// Whether projector outputs should stay frozen on the last snapshot.
        held: bool,
    },
    /// Publish live canvas edits onto held projector outputs.
    PushToWall,
    /// Lock the show into live Show Mode.
    GoLive,
    /// Exit locked Show Mode back to the editor.
    LeaveLive,
    /// Enable or disable the scheduled Ambient room mode.
    SetAmbientEnabled {
        /// Desired Ambient schedule flag.
        enabled: bool,
    },
    /// Show (`true`) or dismiss (`false`) the Ambient scene immediately.
    ShowAmbient {
        /// Show or dismiss.
        on: bool,
    },
    /// Toggle the Ambient scene on or off the wall.
    ToggleAmbient,
    /// Launch the built-in Room Breaker arcade session.
    PlayRoomBreaker,
    /// Exit the built-in Room Breaker session.
    StopRoomBreaker,
    /// Toggle external Spout Game Mode receiver.
    ToggleGameMode {
        /// Enable or disable external Spout Game Mode.
        enabled: bool,
    },
    /// Apply a built-in room-aware effect across the scanned wall.
    ApplyRoomEffect {
        /// Room effect to apply.
        effect: RoomEffect,
    },
    /// Enable or disable the AI Companion overlay.
    SetCompanionEnabled {
        /// Enable or disable AI Companion.
        enabled: bool,
    },
    /// Trigger an incoming notification event into IFTTT rules.
    DispatchNotification {
        /// Rule notification topic.
        topic: String,
        /// Short notification title.
        title: String,
        /// Notification message body.
        body: String,
    },
    /// Select a mapped surface in the editor.
    SelectSurface {
        /// Surface identifier.
        id: String,
    },
    /// Add a new mapped surface on `output`.
    AddSurface {
        /// Target projector output id.
        output: String,
    },
    /// Rename an existing surface across cues, rules, and ambient pieces.
    RenameSurface {
        /// Existing surface id.
        old: String,
        /// New surface id.
        new: String,
    },
    /// Apply a built-in look onto `surface` (or all surfaces when `None`).
    ApplyLook {
        /// Built-in look name.
        look: String,
        /// Optional target surface id.
        surface: Option<String>,
    },
    /// Show or clear a calibration overlay pattern on `output`.
    SetOverlay {
        /// Target projector output id.
        output: String,
        /// Calibration pattern, or `None` to clear.
        overlay: Option<Overlay>,
    },
    /// Open an output projector window.
    OpenWindow {
        /// Target projector output id.
        output: String,
    },
    /// Close an output projector window.
    CloseWindow {
        /// Target projector output id.
        output: String,
    },
    /// Toggle open projector preview windows in the desktop shell.
    ToggleProjectors,
    /// Undo the most recent undoable edit.
    Undo,
    /// Redo the most recently undone edit.
    Redo,
    /// Save the active show file via the desktop shell.
    Save,
    /// Rescan attached OS displays via the desktop shell.
    RescanDisplays,
    /// Start a structured-light room scan for all projectors.
    ScanAll,
    /// Run a projector alignment drift check.
    AlignCheck,
}

/// Canonical read-only query vocabulary for Lab, Remote, and MCP tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "query", rename_all = "snake_case")]
pub enum Query {
    /// Current editor and show state snapshot.
    State,
    /// Authoritative `StageArbiter` wall-ownership snapshot.
    StageState,
    /// Mapped surfaces and warps.
    Surfaces,
    /// Cue list and active playback transport.
    Cues,
    /// AI Companion legibility zones and safe spots.
    CompanionZones,
    /// Recent AI Companion events since sequence number `since`.
    CompanionEvents {
        /// Only return events with sequence greater than `since`.
        since: Option<u64>,
    },
    /// Recent application log lines.
    Logs {
        /// Maximum line count to return.
        lines: Option<usize>,
    },
    /// Recent dispatched command activity.
    Activity {
        /// Maximum entries to return.
        limit: Option<usize>,
    },
    /// Export the JSON Schema definitions for [`Command`] and [`Query`].
    CommandSchema,
}

/// Transport wrapper attaching actor attribution, dry-run validation, and optional batch id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CommandEnvelope {
    /// Who initiated the command.
    pub actor: Actor,
    /// What operation to execute.
    pub command: Command,
    /// When `true`, validate auth, live policy, and busy guards without mutating state.
    #[serde(default)]
    pub dry_run: bool,
    /// Optional correlation id grouping multiple commands into one batch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
}

impl CommandEnvelope {
    /// Creates a standard (non-dry-run) command envelope for `actor`.
    #[must_use]
    pub fn new(actor: Actor, command: Command) -> Self {
        Self {
            actor,
            command,
            dry_run: false,
            batch_id: None,
        }
    }
}

/// Result returned by `Editor::dispatch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CommandOutcome {
    /// Whether execution succeeded.
    pub ok: bool,
    /// Stable command identifier from [`CommandMeta::id`].
    pub command_id: String,
    /// Plain-English summary of the command.
    pub says: String,
    /// Echoed dry-run flag.
    pub dry_run: bool,
    /// True if workspace/runtime state changed.
    pub changed: bool,
    /// Optional status or deferral detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Broadcast notification emitted on the command event stream for each accepted dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CommandEvent {
    /// Monotonic event sequence number.
    pub seq: u64,
    /// Actor that triggered the command.
    pub actor: Actor,
    /// Stable command id.
    pub command_id: String,
    /// Human-readable action text.
    pub says: String,
    /// Whether camera optics or imagery were involved.
    pub camera_sensitive: bool,
}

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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Setup"),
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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Show"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::PlayRoomBreaker => CommandMeta {
                id: "game.play_room_breaker",
                title: "Play Room Breaker",
                shortcut: None,
                says: "play Room Breaker".into(),
                place: Some("Show"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("Stop the running show to launch Room Breaker."),
                undo_mode: UndoMode::LiveTransient,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::PhoneRemote,
                camera_sensitive: false,
            },
            Self::StopRoomBreaker => CommandMeta {
                id: "game.stop_room_breaker",
                title: "Stop Room Breaker",
                shortcut: Some("Esc"),
                says: "stop Room Breaker".into(),
                place: Some("Show"),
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
                place: Some("Show"),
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
                place: Some("Content"),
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
                place: Some("Show"),
                live_policy: LivePolicy::Allowed,
                live_refusal: None,
                undo_mode: UndoMode::Undoable,
                risk: Risk::StageVisible,
                auth_scope: AuthScope::ExternalControl,
                camera_sensitive: false,
            },
            Self::DispatchNotification { topic, .. } => CommandMeta {
                id: "rules.notify",
                title: "Send notification",
                shortcut: None,
                says: format!("notify topic {topic}"),
                place: Some("Show"),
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
                place: Some("Map"),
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
                place: Some("Map"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::RenameSurface { old, new } => CommandMeta {
                id: "map.rename_surface",
                title: "Rename surface",
                shortcut: None,
                says: format!("rename {old} to {new}"),
                place: Some("Map"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to change the surfaces."),
                undo_mode: UndoMode::Undoable,
                risk: Risk::Safe,
                auth_scope: AuthScope::LocalUi,
                camera_sensitive: false,
            },
            Self::ApplyLook { look, surface } => CommandMeta {
                id: "content.apply_look",
                title: "Apply look",
                shortcut: None,
                says: match surface {
                    Some(s) => format!("apply {look} to {s}"),
                    None => format!("apply {look} everywhere"),
                },
                place: Some("Content"),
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
                place: Some("Setup"),
                live_policy: LivePolicy::AllowedWhenWallFree,
                live_refusal: Some("A show is running: wait for it to end, or leave show mode, to put up a pattern."),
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
                place: Some("Setup"),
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
                place: Some("Setup"),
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
                place: Some("Setup"),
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
                place: Some("Setup"),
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
                place: Some("Setup"),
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

/// JSON Schema document for [`Command`].
#[must_use]
pub fn command_schema_json() -> serde_json::Value {
    let schema = schemars::schema_for!(Command);
    serde_json::to_value(schema).unwrap_or(serde_json::Value::Null)
}

/// JSON Schema document for [`Query`].
#[must_use]
pub fn query_schema_json() -> serde_json::Value {
    let schema = schemars::schema_for!(Query);
    serde_json::to_value(schema).unwrap_or(serde_json::Value::Null)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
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
}
