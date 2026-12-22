//! Wire state types, outbound commands, and decoded POST payloads for the phone remote.

#[path = "wall_types.rs"]
mod wall_types;

use lumap_core::companion::rights::{may_say_yes, CompanionAsker};
use lumap_core::params::{ParamPatch, ParamValue};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
pub use wall_types::*;

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteState {
    /// Show name.
    pub name: String,
    /// Display names for projector outputs keyed by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub output_names: BTreeMap<String, String>,
    /// Display names for mapped surfaces keyed by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub surface_names: BTreeMap<String, String>,
    /// Whether this show has a room lamp (controller lightbar or room-lamp pad).
    #[serde(default)]
    pub has_lamp: bool,
    /// Live parameters.
    pub params: BTreeMap<String, ParamValue>,
    /// Cues in order.
    pub cues: Vec<RemoteCue>,
    /// Index of the current cue.
    pub current: Option<usize>,
    /// The show is being recorded through the camera.
    #[serde(default)]
    pub recording: bool,
    /// What is on the wall and why, in the words the app itself shows.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wall: String,
    /// The ambient scene, when the show has one.
    #[serde(default)]
    pub ambient: Option<RemoteAmbient>,
    /// Where a running show is, for the page's Pause and position bar; `None` while nothing
    /// runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<RemoteTransport>,
    /// Which cues GO and Back fade to and whether anything runs, so a page never guesses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub go: Option<RemoteGo>,
    /// Live AI Companion snapshot (`lumap.companion.v1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<serde_json::Value>,
    /// Live AI Companion spatial legibility / dead-zone report (`/api/companion/zones`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_zones: Option<serde_json::Value>,
    /// Live AI Companion incremental events feed (`/api/companion/events`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_events: Option<serde_json::Value>,
    /// The ambient scene as the companion's AI sees it (`/api/companion/ambient`): an
    /// [`lumap_core::companion::ambient::AmbientListing`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_ambient: Option<serde_json::Value>,
    /// The room's edges the scans found and whether each is lit, as the library lists them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_edges: Vec<RemoteEdge>,
    /// The room effects on the wall that have a big moment to ask for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<RemoteMoment>,
    /// Live Game Mode snapshot for the phone gamepad view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<RemoteGame>,
    /// Live AI Assistant feed, pending approvals, and session cost for the Phone Remote Ask tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant: Option<serde_json::Value>,
    /// Today's date where the show is (`YYYY-MM-DD`), for a Habit grid check-in sent without
    /// a date. Empty until the app says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub today: String,
    /// Active/dimmed spatial memory pins snapshot (`GET /api/pins`) for room roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_pins: Option<serde_json::Value>,
    /// The port the same page is served on over https, while the secure door is open. The
    /// server fills it in ([`super::RemoteServer::serve_secure`]); what the app publishes is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secure_port: Option<u16>,
    /// Mapped room surfaces with normalised room rects (`[x, y, w, h]`) for the mini room map
    /// and dark-room pointer pad.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_surfaces: Vec<RemoteRoomSurface>,
    /// Unified room wall inventory (pieces, followers, memory pins, wall buttons, companion).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wall_items: Vec<RemoteWallItem>,
    /// Connected phone pointers (up to 4 slots) with live aim coordinates and hover target.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone_pointers: Vec<RemotePhonePointer>,
    /// Phone Cast & Surface Drop conflict rules for `GET /api/cast/rules`.
    #[serde(default, skip)]
    pub cast_rules: lumap_core::cast_rules::CastRulesConfig,
    /// Bedside Nightstand Dock snapshot (`GET /api/dock`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<super::dock::DockState>,
    /// Live Wall Sketchpad & Laser Ink state (`GET /api/sketch`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<serde_json::Value>,
    /// Sketchpad guest-access config (internal server-side check).
    #[serde(default, skip)]
    pub sketch_config: Option<lumap_core::sketchpad::SketchConfig>,
    /// Mini-map Spatial Soundboard snapshot (`GET /api/soundboard`).
    #[serde(default)]
    pub soundboard: super::soundboard::RemoteSoundboardState,
    /// Registered Room Shortcuts (secrets filtered out cleanly in `wire_state`).
    #[serde(default, skip)]
    pub shortcuts: Vec<lumap_core::shortcuts::RoomShortcut>,
    /// True when Private Second Screen keeps personal notes on the owner phone.
    #[serde(default)]
    pub keep_personal_on_phone: bool,
    /// Private owner inbox (only serialized for `Full` / `Room` in `wire_state`).
    #[serde(default, skip)]
    pub private_inbox: Vec<super::second_screen::PrivateInboxNote>,
    /// Scoped per-player secret hands (`/api/game/player/<seat>/private`).
    #[serde(default, skip)]
    pub player_hands: Vec<super::second_screen::PrivateHand>,
    /// Server-only cookie-code -> 1-based player seat map (never serialized on wire).
    #[serde(default, skip)]
    pub seat_map: BTreeMap<String, u8>,
    /// Live screen/window share sources exposed to phones (`id`, `name`, `covered`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<RemoteScreenSummary>,
    /// Transient runtime toggles gating OS pointer and Couch Keyboard input from phones.
    #[serde(default)]
    pub couch_policy: super::trackpad_keyboard::CouchAccessPolicy,
    /// True while screens are auto-locked until the owner sits back down at the computer.
    #[serde(default)]
    pub auto_locked: bool,
    /// Pages and shared windows, for full links ([`super::window_remote`]).
    #[serde(default, skip)]
    pub window: super::window_remote::WindowState,
}

/// Summary of one live screen/window share exposed on the Phone Remote Cover bar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteScreenSummary {
    /// Screen source id.
    pub id: String,
    /// Plain-English display label (`"VLC"`, `"Display 2"`, ...).
    pub name: String,
    /// Whether this screen is currently covered (`Cover`).
    pub covered: bool,
}

/// A running show's place, as the page's Pause button and position bar see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteTransport {
    /// Paused: its cues, its fade and its music stand still (`/cue/resume` lets it go on).
    pub paused: bool,
    /// Seconds into the show.
    pub position: f64,
    /// How long the show lasts, when it ends by itself (the bar's end).
    #[serde(default)]
    pub length: Option<f64>,
}

/// What GO, Back and Stop would do now, as the desktop's own buttons see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteGo {
    /// The cue GO runs: the one a countdown waits for, else the next
    /// ([`lumap_core::cues::CueRunner::next_stop`]); `None` after the last.
    pub next: Option<usize>,
    /// The cue Back fades to ([`lumap_core::cues::CueRunner::back_stop`]): the one before, or the
    /// running one from its start. `None` when there is none.
    pub back: Option<usize>,
    /// Whether there is anything for Stop to stop: a show, a fade or the countdown.
    pub running: bool,
    /// Whole seconds left of the countdown before the show, which GO would skip.
    pub countdown: Option<u32>,
}

/// An edge of the room as the phone remote's Room tab shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteEdge {
    /// The projector whose scan found it.
    pub projector: String,
    /// What to switch it by.
    pub id: String,
    /// What it is called in the library.
    pub name: String,
    /// Whether it is lit.
    pub on: bool,
    /// Lit by a surface a person made: not switched here.
    pub yours: bool,
}

/// A room effect on the wall whose big moment the page can ask for (`/source/<id>/moment`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteMoment {
    /// The source to ask.
    pub id: String,
    /// The effect's name.
    pub name: String,
    /// What will happen on the wall, in a sentence.
    pub says: String,
    /// It is happening now: a press does nothing until it is over.
    pub busy: bool,
}

/// The ambient scene (what the room shows between shows) as the page sees it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteAmbient {
    /// Some of it is on the wall.
    pub showing: bool,
    /// Held on the wall (`true`) rather than leaving on show activity.
    #[serde(default)]
    pub held: bool,
    /// Automatically shows between shows when idle.
    #[serde(default)]
    pub enabled: bool,
    /// Ambient master level (`0.0..=1.0`).
    #[serde(default)]
    pub level: f64,
    /// Seconds until it comes back by itself, while it waits.
    pub next_in: Option<f64>,
    /// True when at least one ambient piece carries a sound.
    #[serde(default)]
    pub has_sound: bool,
    /// Room-wide ambient sound enable flag (`true` = audible, `false` = muted).
    #[serde(default)]
    pub sound: bool,
    /// Room-wide ambient sound volume (`0.0..=1.0`).
    #[serde(default)]
    pub sound_level: f64,
    /// Latest measured room luminance (`0.0..=1.0`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_light_luma: Option<f32>,
    /// Active ambient style pack across widgets (`None` = default widget colours).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_pack: Option<lumap_core::style_pack::StylePack>,
    /// The presence badge's word (`active`, `greeting`, `resting`, `dark`) while presence
    /// runs the room; `None` when presence is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_state: Option<String>,
    /// True when the camera view is too dark or unavailable to judge presence.
    #[serde(default)]
    pub cannot_see: bool,
    /// True when presence or another live sign sees someone in the room right now.
    #[serde(default)]
    pub seeing_someone: bool,
    /// A manual override holds: automation (presence, the clock, the rules) is paused until
    /// Resume Auto (`/ambient/resume`).
    #[serde(default, rename = "override")]
    pub override_on: bool,
    /// What the room switch says about the override, while it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_line: Option<String>,
    /// True when Evening wind-down is actively warming or dimming walls right now.
    #[serde(default)]
    pub night_active: bool,
    /// Evening wind-down phase badge (`"Off"`, `"Scheduled"`, `"Active"`, `"Asleep"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub night_phase: Option<String>,
    /// True when follower slots exist in this room.
    #[serde(default)]
    pub has_followers: bool,
    /// True when follower slots are globally pinned in place.
    #[serde(default)]
    pub followers_pinned: bool,
    /// True when Room grab-and-snap is enabled.
    #[serde(default)]
    pub grab_enabled: bool,
    /// Plain-English live status of Room grab-and-snap when enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grab_status: Option<String>,
    /// True when Focus / Do Not Disturb mode is active in Ambient Room Mode.
    #[serde(default)]
    pub focus_active: bool,
    /// *Friends are here* is on, until the time these words say: only names go on the wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friends: Option<String>,
    /// Saved custom Ambient Atmosphere presets (`(id, name)`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_atmospheres: Vec<(String, String)>,
}

/// Live Game Mode state published to the phone remote for touch gamepad control.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteGame {
    /// True while Game Mode is active.
    pub active: bool,
    /// True when running the built-in Room Breaker game (false = external Spout game over OSC).
    pub builtin: bool,
    /// Built-in Room Breaker score.
    pub score: u32,
    /// Built-in Room Breaker lives left.
    pub lives: u8,
    /// Current wave.
    pub wave: u32,
    /// Waiting to launch the ball.
    pub waiting_launch: bool,
    /// True once all lives are exhausted.
    pub game_over: bool,
    /// How hard Room Breaker plays (`/game/difficulty`), so every phone shows the same choice.
    #[serde(default)]
    pub difficulty: lumap_core::arcade::Difficulty,
    /// The built-in game's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Its score, clock or lives and where it is, in one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// Its cursor goes up and down as well as across.
    #[serde(default)]
    pub up_and_down: bool,
    /// Touch control layout expected by the active game (`"paddle"`, `"stick"`, `"tap"`).
    #[serde(default)]
    pub pad_kind: lumap_core::arcade::lobby_seat::PadKind,
    /// Connected per-phone seats with host status and colour.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<lumap_core::arcade::lobby_seat::PhoneSeatInfo>,
    /// Number of overflow phones in the interactive Crowd (`> 8` seats).
    #[serde(default)]
    pub crowd_count: usize,
    /// Optional Wi-Fi diagnostic hint after 20 seconds with zero joined phones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_hint: Option<String>,
    /// Live interactive Crowd voting & cheering state for phones watching or overflowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crowd: Option<super::crowd::RemoteCrowdState>,
}

/// A cue as the page sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteCue {
    /// Id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Fade seconds.
    pub fade: f64,
}

/// Sends a tracked phone tap's outcome (`ok` or refusal sentence) back to that phone's SSE
/// stream as `event: done`.
#[derive(Clone)]
pub struct ActionReply {
    /// Action id chosen by the phone.
    pub id: String,
    stream: Option<String>,
    hub: Arc<super::stream::Hub>,
}

impl ActionReply {
    pub(super) fn new(hub: Arc<super::stream::Hub>, stream: Option<String>, id: String) -> Self {
        Self { id, stream, hub }
    }

    /// Sends `event: done` with `Ok(())` or the refusal reason `Err(why)`.
    pub fn finish(self, result: Result<(), String>) {
        self.hub.send_done(self.stream.as_deref(), &self.id, result);
    }
}

impl std::fmt::Debug for ActionReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionReply")
            .field("id", &self.id)
            .field("stream", &self.stream)
            .finish_non_exhaustive()
    }
}

impl PartialEq for ActionReply {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.stream == other.stream
    }
}

/// Something the page asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteCommand {
    /// Set a parameter.
    Param(ParamPatch),
    /// GO a cue by id, or the next one when `None`.
    CueGo(Option<String>),
    /// GO or Back as a phone's button named it: it runs only while that is still what it would
    /// do, so a press on an old name runs nothing.
    CueExpect {
        /// Back instead of GO.
        back: bool,
        /// The id of the cue on the button.
        expect: String,
        /// Whether the button said that it skips the countdown.
        skips: bool,
    },
    /// Stop the running cue fade / self-running list.
    CueStop,
    /// A projector was bumped: light the dots, take the two photos and put the picture back
    /// on the room (`POST /api/put-back`). Never under Blackout or while a show runs.
    PutBack,
    /// Incoming notification webhook for IFTTT rules.
    Notify {
        /// Topic/category (`"alert"`, `"doorbell"`, …).
        topic: String,
        /// Short headline.
        title: String,
        /// Optional message detail.
        body: String,
        /// Optional RGB colour accent.
        color: Option<[u8; 3]>,
        /// Somebody typed it on the phone for the wall; else a program sent it, and it shows
        /// what was picked for its topic.
        written: bool,
    },
    /// AI Companion control command (`lumap.companion.v1`).
    Companion(lumap_core::companion::CompanionCommand),
    /// A change to the ambient scene from the companion's AI, its names already made exact
    /// against the published listing (`POST /api/companion/ambient`).
    CompanionAmbient(lumap_core::companion::ambient::AmbientOp),
    /// Unified natural-language message sent to the companion (`POST /api/companion/tell`).
    CompanionTell(String),
    /// A message to the companion from a page that shows the question it waits on, with the
    /// question that was on that page (`POST /api/companion/tell` with `question`): a yes or a
    /// no in it answers that question and never a newer one. Anything else in it is an ordinary
    /// `CompanionTell`.
    CompanionAnswer {
        /// The id of the question on the page, `0` when it showed none.
        question: u64,
        /// What was said.
        text: String,
    },
    /// A companion request with who asked it, so the companion's rights
    /// (`lumap_core::companion::rights`) treat it as that person: the phone remote wraps every
    /// `Companion`, `CompanionTell`, `CompanionAnswer` and `AssistantApprove` it accepts in this, and a paired
    /// phone's ambient change (see `RemoteRole::asked`). A companion request without it is an
    /// outside AI's, and a bare `AssistantApprove` is never taken.
    Asked {
        /// Who asked: an owner or room phone, a guest's phone, or an outside AI (a full or room
        /// token with no paired phone).
        asker: lumap_core::companion::rights::CompanionAsker,
        /// Which remembered phone asked, so each paired guest has their own one change in 20
        /// seconds; `None` for a link no phone was paired with (such guests share one 20 s).
        who: Option<String>,
        /// The companion request.
        command: Box<RemoteCommand>,
    },
    /// Silence/hush the companion cleanly from the phone remote (`POST /api/companion/hush`).
    CompanionHush,
    /// Toggle Ambient Focus / Do Not Disturb mode (`POST /api/ambient/focus`).
    SetFocus(bool),
    /// Recall a saved custom Ambient Atmosphere by id (`POST /api/ambient/atmospheres/recall`).
    RecallAtmosphere(String),
    /// Trigger an inbound Smart Home / webhook automation rule (`POST /api/hook/<id>`).
    InboundHook {
        /// Hook id from the URL path.
        hook_id: String,
        /// Secret supplied in `X-Webhook-Secret`, `Authorization: Bearer`, or `?secret=`.
        secret: Option<String>,
        /// Raw JSON payload body (or `"{}"`).
        payload_json: String,
    },
    /// Pin a spatial memory note onto a surface from the Phone Remote (`POST /api/pins`).
    MemoryPinAdd {
        /// Target surface id or room place name.
        surface: String,
        /// Note text.
        text: String,
        /// Optional wake zone id.
        zone: Option<String>,
        /// Optional timer duration in minutes.
        timer_minutes: Option<u32>,
    },
    /// Dismiss a spatial memory pin from the Phone Remote (`POST /api/pins/dismiss`).
    MemoryPinDismiss {
        /// Pin id to dismiss.
        id: String,
    },
    /// Phone Remote Gamepad touch controller input.
    GameInput {
        /// Horizontal paddle velocity steer (`-1.0..=1.0`).
        steer: Option<f32>,
        /// Normalised horizontal touch position (`0.0..=1.0`).
        pointer_x: Option<f32>,
        /// Fire / launch button press.
        launch: bool,
        /// Restart wave / game button press.
        restart: bool,
        /// Vertical steer (`-1.0..=1.0`, positive up), for a cursor that goes anywhere.
        steer_y: Option<f32>,
        /// Normalised vertical touch position (`0.0..=1.0`, down the stage).
        pointer_y: Option<f32>,
        /// Random in-memory per-phone seat cookie code, when assigned via `/api/game/join`.
        seat_id: Option<String>,
        /// Monotonic packet sequence counter so out-of-order packets never win.
        seq: Option<u64>,
        /// Lightweight keep-alive ping (`true` = heartbeat only).
        heartbeat: bool,
        /// `true` when sent from a `Full` role link (host authority fallback).
        is_full: bool,
    },
    /// Ambient room illuminance reading from the phone remote light sensor (lux).
    RoomLightLux(f32),
    /// Set or clear the ambient style pack from the phone remote.
    AmbientStylePack(Option<lumap_core::style_pack::StylePack>),
    /// Light an edge of the room a scan found, or take its light off (`POST /api/room/edge`).
    RoomEdge {
        /// The projector whose scan found it.
        projector: String,
        /// Its id in the list ([`RemoteEdge::id`]).
        id: String,
        /// On or off.
        on: bool,
    },
    /// Ask the Claude room assistant from the Phone Remote (`POST /remote/ask`).
    AssistantAsk(String),
    /// Approve (`true`) or Skip/Deny (`false`) a pending assistant approval from the Phone Remote.
    AssistantApprove {
        /// Pending approval request id.
        id: String,
        /// `true` to approve, `false` to skip/deny.
        allow: bool,
    },
    /// Stop the running assistant run from the Phone Remote.
    AssistantStop,
    /// Undo every change the assistant's last run made (`POST /remote/assistant/undo`).
    AssistantUndo,
    /// A canonical command from an MCP client (`show` / `studio` profiles), run through the
    /// command bus as the MCP actor so its scope and live-show policy apply.
    Bus(lumap_core::command::Command),
    /// A canonical command from an MCP client whose execution outcome is awaited and returned
    /// to the caller (`ok` or `isError: true` with the refusal sentence).
    BusCall(crate::mcp_tools::BusRequest),
    /// An MCP client's `lumap_preview`: try the command without running it and answer with the
    /// dry-run verdict, the diff and the ghost outlines.
    Preview(crate::mcp_preview::PreviewRequest),
    /// A phone remote command carrying an action id whose outcome must be reported back on
    /// that phone's event stream (`event: done`).
    Tracked {
        /// The command to execute.
        command: Box<RemoteCommand>,
        /// Sends `event: done` to the originating SSE stream.
        reply: ActionReply,
    },
    /// Coalesced phone gyro/touchpad pointer packet (`POST /api/pointer/phone`).
    PhonePointer(PhonePointerInput),
    /// Contextual action from the Phone Remote "On the Wall" item menu (`POST /api/wall/item/action`).
    WallItemAction(WallItemAction),
    /// Save the live room layout as a custom Ambient Atmosphere (`POST /api/ambient/atmospheres/save`).
    SaveAtmosphere {
        /// Human-friendly atmosphere name.
        name: String,
    },
    /// Phone Cast, Aim-and-Flick, Keep/Undo, or Surface Drop Rules mutation (`/api/cast*`).
    Cast(super::cast::CastRouteAction),
    /// Bedside Nightstand Dock mutation (`/api/dock/*`).
    Dock(super::dock::DockAction),
    /// Apply sampled 3-colour phone camera palette (`/api/room/palette`).
    RoomPalette(super::palette::ValidatedPalette),
    /// Live Wall Sketchpad & Laser Ink mutation (`/api/sketch/*`).
    Sketch(super::sketchpad::SketchRouteAction),
    /// Mini-map Spatial Soundboard mutation (`/api/soundboard/*`).
    Soundboard(super::soundboard::SoundboardCommand),
    /// Scoped NFC / Home-Screen Shortcut trigger or builder mutation (`/go/<id>`, `/api/shortcuts*`).
    Shortcut(super::soundboard::ShortcutRouteAction),
    /// Assign or refresh a phone player seat (`POST /api/game/join`).
    GameJoin {
        /// Random in-memory cookie seat code.
        seat_id: String,
        /// True when the phone uses the `Full` owner link.
        is_full: bool,
    },
    /// Toggle Private Second Screen personal notification routing.
    SetKeepPersonalOnPhone(bool),
    /// Clear Private Second Screen owner inbox notes (`POST /api/second-screen/clear`).
    ClearPrivateInbox,
    /// Screen cover/uncover, OS trackpad, or Couch Keyboard/Clipboard command.
    TrackpadKeyboard(super::trackpad_keyboard::TrackpadKeyboardCommand),
    /// A page on a surface, or a shared window worked from the phone (`/api/page/*`,
    /// `/api/window/*`).
    Window(super::window_remote::WindowRequest),
    /// Walk-the-Room 3-step calibration command (`/api/room-walk/*`).
    RoomWalk(super::room_walk::RoomWalkAction),
    /// Interactive Crowd voting, cheering, or Watch toggle command (`/api/game/crowd/*`).
    Crowd(super::crowd::CrowdRouteAction),
    /// A command sent with a Guest or Game link's token, stamped with the **Party's over**
    /// count it belongs to: the count the page was given (its event stream's first `party`),
    /// never newer than the count its link was checked under. The web route wraps every
    /// command of such a link in this, at the one place a request's commands are queued; the
    /// session drops one stamped before the last **Party's over**, before it looks at what it
    /// asks, so a tap queued just before it (a join, a move, a sketch stroke, a vote) does
    /// nothing for a guest who has been sent home. The owner's links are never wrapped.
    OfParty {
        /// The **Party's over** count the command belongs to.
        party: u64,
        /// The command.
        command: Box<RemoteCommand>,
    },
}

impl RemoteCommand {
    /// The command itself, without the **Party's over** stamp a guest's carries
    /// ([`RemoteCommand::OfParty`]).
    #[must_use]
    pub fn without_party(&self) -> &Self {
        match self {
            Self::OfParty { command, .. } => command,
            other => other,
        }
    }

    /// True for what a person may do and a program may not, or not as much: *Friends are here*
    /// and words typed for the wall. [`super::RemoteRole::asked`] names the person who sent
    /// one; one left bare counts as a program's.
    #[must_use]
    pub fn needs_a_person(&self) -> bool {
        match self {
            Self::Param(patch) => patch.address.to_string() == "/ambient/friends",
            Self::Notify {
                written: true,
                color: None,
                ..
            } => true,
            _ => false,
        }
    }

    /// Why `asker` may not send this at all, when they may not: only a person ends *Friends are
    /// here*. The session asks [`friends_refusal`] again.
    pub(in crate::web) fn refused_to(&self, asker: CompanionAsker) -> Option<&'static str> {
        match self {
            Self::Param(patch) if self.needs_a_person() => friends_refusal(&patch.value, asker),
            _ => None,
        }
    }
}

/// What a link that may be a program is told when it ends *Friends are here*.
pub const ERR_FRIENDS_FROM_A_LINK: &str = "Only a person can end Friends are here, and this link \
     may be a program. End it on the computer, or on a phone lumap knows by name: open an \
     invitation on it, or type a PIN made for it under This phone.";

/// What a link that may be a program is told when it sends words for the wall while friends are
/// here.
pub const ERR_WORDS_FROM_A_LINK: &str = "Friends are here, so these words stay off the wall: this \
     link may be a program. Send them from a phone lumap knows by name: open an invitation on it, \
     or type a PIN made for it under This phone.";

/// Why `asker` may not set *Friends are here* to `value`, if they may not. Anybody may turn it
/// on; anything else could end it, which only a person may do.
#[must_use]
pub fn friends_refusal(value: &ParamValue, asker: CompanionAsker) -> Option<&'static str> {
    (value.as_bool() != Some(true) && !may_say_yes(asker)).then_some(ERR_FRIENDS_FROM_A_LINK)
}

#[derive(Debug, Deserialize)]
pub(in crate::web) struct LightBody {
    pub(in crate::web) lux: f32,
}

/// The body of `POST /api/room/edge`.
#[derive(Debug, Deserialize)]
pub(in crate::web) struct RoomEdgeBody {
    pub(in crate::web) projector: String,
    pub(in crate::web) id: String,
    pub(in crate::web) on: bool,
}

#[derive(Debug, Deserialize)]
pub(in crate::web) struct StylePackBody {
    pub(in crate::web) pack: Option<String>,
}

impl StylePackBody {
    pub(in crate::web) fn resolve(
        &self,
    ) -> Result<Option<lumap_core::style_pack::StylePack>, &'static str> {
        match self.pack.as_deref().map(str::trim) {
            None | Some("" | "none") => Ok(None),
            Some(name) => lumap_core::style_pack::StylePack::parse(name)
                .map(Some)
                .ok_or("unknown style pack"),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct GameInputBody {
    pub(in crate::web) steer: Option<f32>,
    pub(in crate::web) pointer_x: Option<f32>,
    pub(in crate::web) launch: bool,
    pub(in crate::web) restart: bool,
    pub(in crate::web) steer_y: Option<f32>,
    pub(in crate::web) pointer_y: Option<f32>,
    pub(in crate::web) seq: Option<u64>,
    pub(in crate::web) heartbeat: bool,
}

impl GameInputBody {
    pub(in crate::web) fn validate(&self) -> Result<(), String> {
        if self.steer.is_some_and(|s| !s.is_finite()) {
            return Err("steer must be a finite number".into());
        }
        if self.pointer_x.is_some_and(|p| !p.is_finite()) {
            return Err("pointer_x must be a finite number".into());
        }
        if self.steer_y.is_some_and(|s| !s.is_finite()) {
            return Err("steer_y must be a finite number".into());
        }
        if self.pointer_y.is_some_and(|p| !p.is_finite()) {
            return Err("pointer_y must be a finite number".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub(in crate::web) struct ParamBody {
    pub(in crate::web) address: String,
    pub(in crate::web) value: ParamValue,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct CueBody {
    pub(in crate::web) id: Option<String>,
    /// The cue the button named ([`RemoteCommand::CueExpect`]); left out by an older page.
    pub(in crate::web) expect: Option<String>,
    pub(in crate::web) skips: bool,
}

impl CueBody {
    /// GO: a cue by id, the one the button named, or whatever is next.
    pub(in crate::web) fn go(self) -> RemoteCommand {
        match (self.id, self.expect) {
            (None, Some(expect)) => RemoteCommand::CueExpect {
                back: false,
                expect,
                skips: self.skips,
            },
            (id, _) => RemoteCommand::CueGo(id),
        }
    }
}

/// The body of `POST /api/cue/back`, which always names its cue: a script that does not care
/// which one it is sets `/cue/back`.
#[derive(Debug, Deserialize)]
pub(in crate::web) struct BackBody {
    pub(in crate::web) expect: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct NotifyBody {
    pub(in crate::web) topic: String,
    pub(in crate::web) title: String,
    pub(in crate::web) body: String,
    pub(in crate::web) color: Option<[u8; 3]>,
    /// The phone page's own form: somebody typed this for the wall.
    pub(in crate::web) written: bool,
}

impl NotifyBody {
    pub(in crate::web) fn valid(&self) -> bool {
        !(self.topic.trim().is_empty()
            && self.title.trim().is_empty()
            && self.body.trim().is_empty())
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct PairBody {
    pub(in crate::web) pin: Option<String>,
    pub(in crate::web) token: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct MemoryPinAddBody {
    pub(in crate::web) surface: String,
    pub(in crate::web) text: String,
    pub(in crate::web) zone: Option<String>,
    pub(in crate::web) timer_minutes: Option<u32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct MemoryPinDismissBody {
    pub(in crate::web) id: String,
}
