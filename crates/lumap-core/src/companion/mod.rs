//! Standardized AI Companion system (`lumap.companion.v1`).
//!
//! Lets any external AI assistant (Python, Node, local LLM, OSC/HTTP client) plug into lumap as
//! a spatial room character: upload or pick an avatar face, move across mapped room surfaces,
//! speak with text bubbles (+ optional speech), display structured cards, inspect simulated-wall
//! vs. clean vs. masked camera views, subscribe to room events, and automatically avoid blurry,
//! shadowed, cluttered, unmapped, or user-blocked dead zones.

pub mod ambient;
pub mod attention;
pub mod dev_kit;
pub mod manners;
pub mod memory;
pub mod mood;
pub mod perch;
pub mod places;
pub mod privacy;
pub mod rig;
pub mod rights;
pub mod safe_map;
pub mod sdk;
pub mod turn;
pub mod understand;
pub mod vision;

pub use attention::{
    AttentionInput, AttentionKind, AttentionMode, AttentionOutput, AttentionState, AttentionTarget,
    BlinkClock, PieceWatcher,
};
pub use mood::{
    project_film_playing, CreatureLife, CreatureLifeInput, IdleAct, MoodInput, MoodOutput,
    MoodState,
};
pub use privacy::{strictness_of, strictness_thresholds, PrivacyTier};
pub use rig::{AvatarRig, LayeredRig, SpriteSheetRig};
pub use rights::{
    cents_rounded_up, command_right, command_right_with, companion_command_right,
    local_intent_changes_room, local_intent_guest_answer_only, local_intent_right, may_say_yes,
    spend_right, CompanionAsker, CompanionRight, GuestCooldown, GuestQuestionLimiter, RightContext,
    COST_ASK_ABOVE_CENTS, GUEST_CHANGE_COOLDOWN_SECS, GUEST_QUESTIONS_PER_LINK_PER_MIN,
    GUEST_QUESTIONS_PER_PHONE_PER_MIN,
};
pub use safe_map::{CellState, PlacementResult, SafeMap, SafeSpot, SurfaceShape, SurfaceZoneStats};
pub use sdk::build_companion_sdk;
pub use turn::{CompanionTurn, TurnEffects, TurnState};
pub use vision::{
    CompanionViewMode, CompanionVisionConfig, CompanionVisionPatch, DeadZone, DeadZoneReason,
    ZoneMaskStyle,
};

use serde::{Deserialize, Serialize};

/// Wire / SDK protocol version string advertised by `GET /api/companion` and `/lab/state`.
pub const PROTOCOL_VERSION: &str = "lumap.companion.v1";
/// Reserved live source id registered when Companion Mode is active.
pub const COMPANION_SOURCE_ID: &str = "__companion__";
/// Reserved floating surface id injected on the target projector while active.
pub const COMPANION_SURFACE_ID: &str = "__companion_screen__";
/// Reserved live source id for the separate wide companion speech bubble.
pub const COMPANION_BUBBLE_SOURCE_ID: &str = "__companion_bubble__";
/// Reserved floating surface id injected on the target projector for the wide speech bubble.
pub const COMPANION_BUBBLE_SURFACE_ID: &str = "__companion_bubble_screen__";
/// Grid width of the spatial legibility / dead-zone map.
pub const SAFE_GRID_W: usize = 48;
/// Grid height of the spatial legibility / dead-zone map.
pub const SAFE_GRID_H: usize = 27;

/// Visual preset when no custom face image is uploaded (or as frame around one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarStyle {
    /// Luminous pulsing orb with eye highlights.
    Orb,
    /// Expressive animated face with eyes, eyebrows, and mouth (default).
    #[default]
    Face,
    /// Crisp minimal typographic card and status dot.
    Minimal,
    /// Terminal / retro phosphor assistant frame.
    Retro,
}

impl AvatarStyle {
    /// Every style, in UI order.
    pub const ALL: [Self; 4] = [Self::Face, Self::Orb, Self::Minimal, Self::Retro];

    /// Human label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Face => "Expressive face",
            Self::Orb => "Glowing orb",
            Self::Minimal => "Minimal card",
            Self::Retro => "Retro terminal",
        }
    }

    /// Parses a wire string (`"face"`, `"orb"`, `"minimal"`, `"retro"`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "face" | "expressive" => Some(Self::Face),
            "orb" | "glow" => Some(Self::Orb),
            "minimal" | "card" => Some(Self::Minimal),
            "retro" | "terminal" => Some(Self::Retro),
            _ => None,
        }
    }
}

/// How the companion uses the live room camera when enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowCameraMode {
    /// Stay where placed or commanded by the AI.
    #[default]
    Off,
    /// Move gently toward detected hands, spot, or motion on safe surfaces.
    TowardUser,
    /// Stay beside the user on an adjacent sharp, unshadowed surface.
    BesideUser,
}

impl FollowCameraMode {
    /// Active modes shown in UI menus (deprecated [`Self::TowardUser`] remains parseable only).
    pub const ALL: [Self; 2] = [Self::Off, Self::BesideUser];

    /// Human label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Manual / AI only",
            Self::BesideUser | Self::TowardUser => "Stay beside user (camera)",
        }
    }

    /// Parses a wire string (`"off"`, `"beside_user"`, `"toward_user"`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "manual" | "none" => Some(Self::Off),
            "beside" | "beside_user" => Some(Self::BesideUser),
            "toward" | "toward_user" | "follow" => Some(Self::TowardUser),
            _ => None,
        }
    }
}

/// Emotional expression displayed by the avatar and bubble accent.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CompanionMood {
    /// Calm attentive default.
    #[default]
    Neutral,
    /// Warm smile / bright ring.
    Happy,
    /// Animated thinking dots / subtle orbit.
    Thinking,
    /// Expanded listening ring / ear pulse.
    Listening,
    /// Active talking mouth waveform.
    Speaking,
    /// High-contrast amber/coral alert ring.
    Alert,
    /// Soft dimmed half-closed eyes.
    Sleepy,
}

impl CompanionMood {
    /// Every mood in selector order.
    pub const ALL: [Self; 7] = [
        Self::Neutral,
        Self::Happy,
        Self::Thinking,
        Self::Listening,
        Self::Speaking,
        Self::Alert,
        Self::Sleepy,
    ];

    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Happy => "Happy",
            Self::Thinking => "Thinking",
            Self::Listening => "Listening",
            Self::Speaking => "Speaking",
            Self::Alert => "Alert",
            Self::Sleepy => "Sleepy",
        }
    }

    /// Machine wire slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Happy => "happy",
            Self::Thinking => "thinking",
            Self::Listening => "listening",
            Self::Speaking => "speaking",
            Self::Alert => "alert",
            Self::Sleepy => "sleepy",
        }
    }

    /// Parses a mood string case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "neutral" | "idle" | "calm" => Some(Self::Neutral),
            "happy" | "smile" | "joy" => Some(Self::Happy),
            "thinking" | "think" | "busy" => Some(Self::Thinking),
            "listening" | "listen" => Some(Self::Listening),
            "speaking" | "speak" | "talking" => Some(Self::Speaking),
            "alert" | "warn" | "warning" => Some(Self::Alert),
            "sleepy" | "sleep" | "rest" => Some(Self::Sleepy),
            _ => None,
        }
    }
}

/// Persisted AI Companion configuration under `[companion]` in `.lumap.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompanionConfig {
    /// Whether the companion overlay is enabled.
    pub enabled: bool,
    /// Display name shown on bubbles and in the API.
    pub name: String,
    /// Target projector id (empty picks the first enabled output).
    pub projector: String,
    /// Uploaded face image path (PNG/JPEG, empty uses procedural animated face).
    pub avatar_path: String,
    /// Optional multi-frame sprite-sheet or layered animation rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_rig: Option<AvatarRig>,
    /// Procedural / frame style.
    pub avatar_style: AvatarStyle,
    /// Accent colour in normalised RGBA (`0..=1`).
    pub accent: [f32; 4],
    /// Floating screen `[width, height]` in normalised projector coordinates (`0.08..=0.65`).
    pub screen_size: [f32; 2],
    /// Home rest anchor `[x, y]` in normalised projector coordinates (`0..=1`).
    pub home: [f32; 2],
    /// Movement easing speed (screens/sec multiplier).
    pub move_speed: f32,
    /// Automatically mark areas sharper-than-blur threshold only (block blurry regions).
    pub auto_avoid_blur: bool,
    /// Maximum allowed projector blur radius (px) before a cell counts as a blurry dead zone.
    pub max_blur_px: f32,
    /// Automatically avoid occluded / shadowed areas using scan white/black contrast.
    pub auto_avoid_shadows: bool,
    /// Minimum light transmission (`0..=1`) required for a region to be legible.
    pub min_light: f32,
    /// Automatically avoid keep-dark clutter regions extracted from the room scan.
    #[serde(default = "default_true_flag")]
    pub auto_avoid_clutter: bool,
    /// Prefer staying inside mapped surface boundaries when surfaces exist.
    pub stay_on_mapped_surfaces: bool,
    /// Automatically hide the companion while a cue show is actively playing.
    #[serde(default = "default_true_flag")]
    pub pause_during_show: bool,
    /// Seconds of inactivity before transitioning mood to `Sleepy` (`0` disables).
    #[serde(default)]
    pub idle_sleep_seconds: f32,
    /// Gently enlarge speech bubble text on softer surfaces (`legibility < 0.75`).
    #[serde(default = "default_true_flag")]
    pub adaptive_text_scale: bool,
    /// Enlarge speech words extra for viewers standing further back from the wall.
    #[serde(default)]
    pub far_away: bool,
    /// Camera-driven follow behaviour.
    pub follow_camera: FollowCameraMode,
    /// Also speak text aloud using OS text-to-speech when `say` arrives.
    pub speak_audio: bool,
    /// Pan companion speech in stereo/surround to follow where its avatar stands on the wall.
    #[serde(default = "default_true_flag", skip_serializing_if = "is_true_flag")]
    pub spatial_voice: bool,
    /// User-defined keep-out rectangles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dead_zones: Vec<DeadZone>,
    /// Granular vision & masking configuration for what the AI sees.
    #[serde(default)]
    pub vision: CompanionVisionConfig,
    /// When non-empty, only these mapped surfaces are usable by the companion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_surfaces: Vec<String>,
    /// Mapped surfaces explicitly off-limits for the companion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_surfaces: Vec<String>,
    /// Privacy guard: allow external AI agents to request `LiveCamera` frames.
    #[serde(default)]
    pub allow_camera_view: bool,
    /// Allow external HTTP/Lab requests to pass temporary per-request vision overrides.
    #[serde(default = "default_true_flag")]
    pub allow_ai_vision_override: bool,
    /// Whether the companion's AI may change the ambient scene (`POST /api/companion/ambient`,
    /// the MCP `companion_ambient_change` tool). On by default: every change is one undo step
    /// and nothing changes while a show has the room.
    #[serde(default = "default_true_flag")]
    pub allow_ambient_edits: bool,
    /// Allow the companion to create new wall pieces, cues, or notes (always asks first).
    #[serde(default)]
    pub allow_make_things: bool,
    /// Allow the companion to answer guests in the room (never lets guests change room settings).
    #[serde(default)]
    pub allow_speak_to_guests: bool,
    /// Persisted *Go away* / *Turn companion off* state so staying hidden survives a restart.
    #[serde(default)]
    pub hidden_until_called: bool,
    /// Optional local microphone wake-word & speech-to-text forwarding settings.
    #[serde(default)]
    pub mic: CompanionMicConfig,
}

/// Optional local microphone wake-word and STT forwarding configuration (`companion-voice-mic-stt`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionMicConfig {
    /// Forward local microphone transcripts as `UserSpeech` companion events.
    pub enabled: bool,
    /// Case-insensitive wake-word prefix when `push_to_talk` is false (empty accepts all speech).
    pub wake_word: String,
    /// When true, capture only while push-to-talk is held and pass every utterance.
    pub push_to_talk: bool,
    /// Temporary mute suppressing transcript forwarding cleanly.
    pub muted: bool,
}

impl Default for CompanionMicConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            wake_word: "nova".into(),
            push_to_talk: true,
            muted: false,
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true_flag(v: &bool) -> bool {
    *v
}

const fn default_true_flag() -> bool {
    true
}

impl Default for CompanionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            name: "Nova".into(),
            projector: String::new(),
            avatar_path: String::new(),
            avatar_rig: None,
            avatar_style: AvatarStyle::Face,
            accent: [0.35, 0.90, 1.0, 1.0],
            screen_size: [0.24, 0.24],
            home: [0.5, 0.45],
            move_speed: 1.6,
            auto_avoid_blur: true,
            max_blur_px: 12.0,
            auto_avoid_shadows: true,
            min_light: 0.35,
            auto_avoid_clutter: true,
            stay_on_mapped_surfaces: true,
            pause_during_show: true,
            idle_sleep_seconds: 0.0,
            adaptive_text_scale: true,
            far_away: false,
            follow_camera: FollowCameraMode::Off,
            speak_audio: true,
            spatial_voice: true,
            dead_zones: Vec::new(),
            vision: CompanionVisionConfig::default(),
            allowed_surfaces: Vec::new(),
            blocked_surfaces: Vec::new(),
            allow_camera_view: false,
            allow_ai_vision_override: true,
            allow_ambient_edits: true,
            allow_make_things: false,
            allow_speak_to_guests: false,
            hidden_until_called: false,
            mic: CompanionMicConfig::default(),
        }
    }
}

impl CompanionConfig {
    /// True when untouched (omitted from `.lumap.toml`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Every number of the settings as `(name, value, lowest, highest, default)`: the one list
    /// the settings panel and opening a show file both hold these numbers to.
    pub fn numbers_mut(&mut self) -> [(&'static str, &mut f32, f32, f32, f32); 8] {
        let [width, height] = &mut self.screen_size;
        let [home_x, home_y] = &mut self.home;
        [
            ("screen width", width, 0.08, 0.65, 0.24),
            ("screen height", height, 0.08, 0.65, 0.24),
            ("blur limit", &mut self.max_blur_px, 2.0, 64.0, 12.0),
            ("least light", &mut self.min_light, 0.05, 0.90, 0.35),
            ("speed", &mut self.move_speed, 0.2, 6.0, 1.6),
            ("home across", home_x, 0.05, 0.95, 0.5),
            ("home down", home_y, 0.05, 0.95, 0.45),
            (
                "sleep after",
                &mut self.idle_sleep_seconds,
                0.0,
                3600.0,
                0.0,
            ),
        ]
    }

    /// Generates an unused dead-zone id derived from `prefix`.
    #[must_use]
    pub fn fresh_dead_zone_id(&self, prefix: &str) -> String {
        let base: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let base = if base.is_empty() {
            "zone".to_string()
        } else {
            base
        };
        if !self.dead_zones.iter().any(|z| z.id == base) {
            return base;
        }
        for i in 2..=self.dead_zones.len() + 3 {
            let candidate = format!("{base}-{i}");
            if !self.dead_zones.iter().any(|z| z.id == candidate) {
                return candidate;
            }
        }
        base
    }
}

/// `v` when it is a number, else `fallback`: a bound made from it never turns NaN, which would
/// end the program at the next `clamp`.
pub(crate) fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// Ephemeral speech bubble currently shown by the companion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeechBubble {
    /// Spoken text.
    pub text: String,
    /// True while audio/lip-sync is actively animating.
    pub speaking: bool,
    /// Creation timestamp (seconds).
    pub started_at: f64,
    /// Expiration timestamp (seconds).
    pub expires_at: f64,
}

/// Optional structured card rendered beneath or beside the companion face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CompanionCard {
    /// Card headline.
    pub title: String,
    /// Body text.
    pub body: String,
    /// Optional bullet points (up to 4 drawn).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bullets: Vec<String>,
    /// Optional `0.0..=1.0` progress meter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
}

/// Event kind emitted into the companion's reactive event feed (`GET /api/companion/events`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionEventKind {
    /// Camera tracking began seeing a hand/spot/person in the room.
    PersonEntered,
    /// Camera tracking stopped seeing a person in the room.
    PersonLeft,
    /// Requested companion placement was clamped out of a dead zone.
    PlacementClamped,
    /// A notification arrived through lumap's automation / webhook bus.
    Notification,
    /// Active speech bubble finished playing/displaying.
    SpeechFinished,
    /// Companion vision configuration changed.
    VisionChanged,
    /// Local microphone STT captured an utterance (wake-word or push-to-talk).
    UserSpeech,
    /// The ambient scene was changed by the companion's AI (or refused when applied).
    AmbientChanged,
    /// The person typed something to the companion in lumap ("Tell the companion"). `data`
    /// carries `text` and `answered_by` (`outside_ai`, `copilot` or `nobody`): an outside AI
    /// answers only the messages marked `outside_ai`, so nobody answers twice.
    UserMessage,
}

/// One structured event item readable by polling `/api/companion/events?since=<seq>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanionEvent {
    /// Strictly increasing sequence number starting at 1.
    pub seq: u64,
    /// Event category.
    pub kind: CompanionEventKind,
    /// Session timestamp (seconds) when recorded.
    pub at_s: f64,
    /// Human-readable summary.
    pub message: String,
    /// Optional normalised `[x, y]` coordinate tied to the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 2]>,
    /// Optional structured payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Command sent to the AI Companion from the HTTP API, OSC, UI, or `/lab/act`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum CompanionCommand {
    /// Move the companion screen (clamped automatically out of dead zones).
    Move {
        /// Desired center X (`0..1`) when `surface` is not specified.
        x: Option<f32>,
        /// Desired center Y (`0..1`) when `surface` is not specified.
        y: Option<f32>,
        /// Target mapped surface id (moves to its cleanest spot when set).
        surface: Option<String>,
        /// Optional new `[width, height]` in normalised projector space.
        size: Option<[f32; 2]>,
        /// Snap immediately without easing.
        instant: bool,
    },
    /// Show a speech bubble and optionally speak aloud via OS speech synthesis.
    Say {
        /// Text to display/speak (empty clears speech).
        text: String,
        /// Optional mood override while speaking.
        mood: Option<CompanionMood>,
        /// Display duration in seconds (`None` = auto based on word length).
        duration: Option<f64>,
        /// Speak aloud via OS speech synthesis (`None` follows config `speak_audio`).
        speak: Option<bool>,
    },
    /// Display or clear a structured card beneath/beside the companion avatar.
    Card {
        /// Headline.
        title: String,
        /// Body text.
        body: String,
        /// Bullet items.
        bullets: Vec<String>,
        /// Optional progress `0..=1`.
        progress: Option<f32>,
        /// Clear the current card instead of showing one.
        clear: bool,
    },
    /// Set emotional expression mood.
    SetMood(CompanionMood),
    /// Set uploaded face image path (empty restores procedural avatar).
    SetAvatar(String),
    /// Set or clear an animated sprite-sheet or layered avatar rig.
    SetAvatarRig(Option<AvatarRig>),
    /// Turn Companion Mode on or off.
    SetEnabled(bool),
    /// Add a keep-out dead zone.
    AddDeadZone {
        /// Human label.
        label: String,
        /// Normalised `[x, y, width, height]`.
        rect: [f32; 4],
        /// Keep-out reason.
        reason: DeadZoneReason,
    },
    /// Remove a dead zone by id.
    RemoveDeadZone(String),
    /// Remove all user-created dead zones.
    ClearDeadZones,
    /// Update granular AI vision & masking preferences.
    SetVision(Box<CompanionVisionPatch>),
    /// Update surface allow/block policy for the AI companion.
    SetSurfacePolicy {
        /// Replace `allowed_surfaces` when `Some`.
        allow: Option<Vec<String>>,
        /// Replace `blocked_surfaces` when `Some`.
        block: Option<Vec<String>>,
        /// Clear both `allowed_surfaces` and `blocked_surfaces` when `true`.
        clear: bool,
    },
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn vision_patch_surface_policy_and_zone_stats_work_together() {
        let mut cfg = CompanionConfig::default();
        cfg.vision.apply_patch(&CompanionVisionPatch {
            mode: Some(CompanionViewMode::SplitCompare),
            mask_blurry_zones: Some(true),
            mask_fill: Some(ZoneMaskStyle::Transparent),
            width: Some(120),
            height: Some(2000),
            ..Default::default()
        });
        assert_eq!(cfg.vision.mode, CompanionViewMode::SplitCompare);
        assert!(cfg.vision.mask_blurry_zones);
        assert_eq!(cfg.vision.mask_fill, ZoneMaskStyle::Transparent);
        assert_eq!((cfg.vision.width, cfg.vision.height), (160, 1080));

        cfg.allowed_surfaces = vec!["door".into()];
        let surfaces = vec![
            ("door".into(), [0.0, 0.0, 0.5, 1.0]),
            ("lamp".into(), [0.5, 0.0, 0.5, 1.0]),
        ];
        let blur = vec![Some(2.0), Some(20.0), Some(2.0), Some(2.0)];
        let light = vec![1.0, 1.0, 1.0, 1.0];
        let map = SafeMap::build(&cfg, &surfaces, Some((4, 1, &blur)), Some((4, 1, &light)));

        let stats = map.surface_stats(&cfg, &surfaces);
        assert_eq!(stats.len(), 2);
        assert!(stats[0].allowed && stats[0].blur_cells > 0);
        assert!(!stats[1].allowed && stats[1].clear_cells == 0);
        assert!(!map.excluded_rects(CellState::AutoBlur).is_empty());

        let toml_text = toml::to_string(&cfg).unwrap();
        let round_trip: CompanionConfig = toml::from_str(&toml_text).unwrap();
        assert_eq!(round_trip, cfg);
    }
}
