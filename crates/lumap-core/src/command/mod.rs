//! Canonical command and query protocol shared by UI buttons, Command Palette, keyboard
//! shortcuts, Lab HTTP, Phone Remote, OSC/MIDI, MCP tools, Assistant, and automation rules.

use crate::companion::ambient::{AmbientRequest, PieceWhat};
use crate::companion::rights::CompanionAsker;
use crate::companion::CompanionMood;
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
    /// AI Companion acting on behalf of whoever asked.
    Companion(CompanionAsker),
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
            Self::Companion(CompanionAsker::Owner) => "Companion",
            Self::Companion(CompanionAsker::Phone) => "Companion (phone)",
            Self::Companion(CompanionAsker::RoomPhone) => "Companion (Room phone)",
            Self::Companion(CompanionAsker::GuestPhone) => "Companion (guest)",
            Self::Companion(CompanionAsker::Voice) => "Companion (voice)",
            Self::Companion(CompanionAsker::OutsideAi) => "Companion (outside AI)",
            Self::Companion(CompanionAsker::CoPilot) => "Companion (Co-Pilot)",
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
                Self::Person
                    | Self::Palette
                    | Self::Shortcut
                    | Self::Lab
                    | Self::Assistant
                    | Self::Companion(
                        CompanionAsker::Owner
                            | CompanionAsker::Phone
                            | CompanionAsker::RoomPhone
                            | CompanionAsker::Voice
                            | CompanionAsker::OutsideAi
                            | CompanionAsker::CoPilot
                    )
            ),
            AuthScope::PhoneRemote => matches!(
                self,
                Self::Person
                    | Self::Palette
                    | Self::Shortcut
                    | Self::Lab
                    | Self::PhoneRemote
                    | Self::Assistant
                    | Self::Companion(_)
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
    /// Default workspace hint (`"Rig"`, `"Design"`, `"Ambient"`, `"Interactive"`, `"Perform"`, or global).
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
    /// Put up a whole atmosphere (by its name, such as "Warm room" or `calm_night`) in place of
    /// the ambient scene, as one undo step. Refused while a show has the room, like any other
    /// change to the ambient scene.
    ApplyAtmosphere {
        /// The atmosphere's name or id, any case.
        preset: String,
    },
    /// Launch the built-in Room Breaker arcade session.
    PlayRoomBreaker,
    /// Stop whichever built-in room game is running.
    StopRoomBreaker,
    /// Play one of the built-in room games on the mapped surfaces (`room_breaker`,
    /// `light_chase`), replacing any built-in game already running.
    PlayRoomGame {
        /// The game's name (`room_breaker`, `light_chase`, or its title), any case.
        game: String,
    },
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
    /// Move the AI Companion on the wall (to normalized `[x, y]`, a named surface/place, or home).
    CompanionMove {
        /// Desired center X (`0..1`) when `surface` is not specified.
        #[serde(default)]
        x: Option<f32>,
        /// Desired center Y (`0..1`) when `surface` is not specified.
        #[serde(default)]
        y: Option<f32>,
        /// Target surface id, name, or nickname (`"home"` moves home).
        #[serde(default)]
        surface: Option<String>,
        /// Optional new `[width, height]` in normalized projector space.
        #[serde(default)]
        size: Option<[f32; 2]>,
        /// Snap immediately without easing.
        #[serde(default)]
        instant: bool,
    },
    /// Set the AI Companion's emotional expression (`neutral`, `happy`, `thinking`, `listening`,
    /// `speaking`, `alert`, `sleepy`).
    CompanionMood {
        /// Target mood expression.
        mood: CompanionMood,
    },
    /// Point the AI Companion's gaze and pointing ray at a surface, piece, pin, or the person (`None`).
    CompanionLookAt {
        /// Optional surface, piece, or pin phrase; `None` looks at the person in the room.
        #[serde(default)]
        target: Option<String>,
    },
    /// Quiet the AI Companion's speech (or wake it back up when `quiet` is `false` or `minutes` is `0`).
    CompanionQuiet {
        /// Minutes to stay quiet (`None` defaults to 60 minutes; `0` wakes up).
        #[serde(default)]
        minutes: Option<u32>,
        /// Set `false` to wake up immediately; `None` or `true` quiets the companion.
        #[serde(default)]
        quiet: Option<bool>,
    },
    /// Show or clear a structured info card beside the AI Companion.
    CompanionCard {
        /// Card headline.
        #[serde(default)]
        title: String,
        /// Card body text.
        #[serde(default)]
        body: String,
        /// Optional bullet points.
        #[serde(default)]
        bullets: Vec<String>,
        /// Optional `0..=1` progress meter.
        #[serde(default)]
        progress: Option<f32>,
        /// Clear the current card instead of showing one.
        #[serde(default)]
        clear: bool,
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
    /// Make a surface on every place a scan found and the show has no surface on yet, in one
    /// undo step. Places the scan would leave out, or a person switched off, stay out.
    MapRoom {
        /// Projector output id; every projector with a scan when absent.
        #[serde(default)]
        projector: Option<String>,
        /// Names of places to leave out as well.
        #[serde(default)]
        leave_out: Vec<String>,
    },
    /// Rename an existing surface across cues, rules, and ambient pieces.
    RenameSurface {
        /// Existing surface id.
        old: String,
        /// New surface id.
        new: String,
    },
    /// Set what the people in the room call a surface ("the shelf"), replacing its nicknames.
    SetSurfaceNicknames {
        /// Surface id.
        surface: String,
        /// Its nicknames; empty clears them.
        nicknames: Vec<String>,
    },
    /// Put something up in the ambient scene: a widget ("clock"), a look, a 3D illusion
    /// ("globe") or a soundscape, on a place named by id, nickname, "surface N" or position
    /// ("the wall in front"). Read the `ambient` query first for the names.
    AmbientAddPiece {
        /// What to put up.
        what: PieceWhat,
        /// Where.
        place: String,
        /// Which part of the place ("middle", "top left", "whole"); widgets find a spot alone.
        #[serde(default)]
        zone: Option<String>,
    },
    /// Take ambient pieces down: by piece id, by what they show ("clock"), or all on a place.
    AmbientRemovePiece {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// Every piece on this place.
        #[serde(default)]
        place: Option<String>,
        /// Take every match instead of asking which.
        #[serde(default)]
        all: bool,
    },
    /// Show something else on an ambient piece, keeping its place.
    AmbientReplacePiece {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows now.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// What to show instead.
        what: PieceWhat,
    },
    /// Move an ambient piece to another place.
    AmbientMovePiece {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// Where to.
        to: String,
        /// Which part of the new place.
        #[serde(default)]
        zone: Option<String>,
    },
    /// Switch an ambient piece on or off, or keep it to parts of the day.
    AmbientSetPiece {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// On or off.
        #[serde(default)]
        visible: Option<bool>,
        /// Day parts ("morning", "evening"); empty is all day.
        #[serde(default)]
        day_parts: Option<Vec<String>>,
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
    /// The ambient scene in plain words: its pieces, the room's surfaces (id, name, nicknames,
    /// number, position, size) and what can be put up.
    Ambient,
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

impl Command {
    /// The ambient-scene request an `ambient_*` command stands for.
    #[must_use]
    pub fn ambient_request(&self) -> Option<AmbientRequest> {
        Some(match self.clone() {
            Self::AmbientAddPiece { what, place, zone } => {
                AmbientRequest::Put { what, place, zone }
            }
            Self::AmbientRemovePiece {
                piece,
                shows,
                place,
                all,
            } => AmbientRequest::Remove {
                piece,
                shows,
                place,
                all,
            },
            Self::AmbientReplacePiece {
                piece,
                shows,
                place,
                what,
            } => AmbientRequest::Replace {
                piece,
                shows,
                place,
                what,
            },
            Self::AmbientMovePiece {
                piece,
                shows,
                place,
                to,
                zone,
            } => AmbientRequest::Move {
                piece,
                shows,
                place,
                to,
                zone,
            },
            Self::AmbientSetPiece {
                piece,
                shows,
                place,
                visible,
                day_parts,
            } => AmbientRequest::Set {
                piece,
                shows,
                place,
                visible,
                day_parts,
            },
            _ => return None,
        })
    }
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

mod catalog;
mod meta;
pub use catalog::{command_examples, query_examples, query_name, variant_name};
pub use meta::{command_schema_json, query_schema_json};

#[cfg(test)]
mod tests;
