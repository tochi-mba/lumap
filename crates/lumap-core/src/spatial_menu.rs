//! Contextual spatial wall menus, modality-adapted layouts, dwell-ring state machine,
//! deterministic menu animations, and interactive bedside/doorway wall action buttons.

use crate::companion::SafeMap;
use crate::memory_pins::{snap_pin_on_safe_map, PinObstacle};
use crate::project::Project;
use crate::rules::RuleAction;
use serde::{Deserialize, Serialize};

#[path = "spatial_menu_engine.rs"]
mod engine;
pub use engine::*;

/// Minimum hand dwell duration in milliseconds.
pub const MIN_HAND_DWELL_MS: u32 = 300;
/// Default hand dwell duration in milliseconds.
pub const DEFAULT_HAND_DWELL_MS: u32 = 700;
/// Maximum hand dwell duration in milliseconds.
pub const MAX_HAND_DWELL_MS: u32 = 2000;
/// Default frame-drop jitter grace period in milliseconds for hand tracking.
pub const DEFAULT_HAND_GRACE_MS: u32 = 150;
/// Maximum configurable frame-drop jitter grace period in milliseconds.
pub const MAX_HAND_GRACE_MS: u32 = 400;
/// Minimum auto-dismiss delay in seconds when the hand leaves view.
pub const MIN_AUTO_DISMISS_SECS: f32 = 1.0;
/// Default auto-dismiss delay in seconds when the hand leaves view.
pub const DEFAULT_AUTO_DISMISS_SECS: f32 = 2.5;
/// Maximum auto-dismiss delay in seconds when the hand leaves view.
pub const MAX_AUTO_DISMISS_SECS: f32 = 6.0;
/// Minimum wall button radial fill duration in milliseconds.
pub const MIN_WALL_BUTTON_DWELL_MS: u32 = 150;
/// Default wall button radial fill confirmation duration in milliseconds.
pub const DEFAULT_WALL_BUTTON_DWELL_MS: u32 = 350;
/// Maximum wall button radial fill duration in milliseconds.
pub const MAX_WALL_BUTTON_DWELL_MS: u32 = 2000;
/// Multiplier applied to dwell time for destructive actions (e.g. Dismiss, Remove).
pub const DESTRUCTIVE_DWELL_MULTIPLIER: f32 = 1.5;
/// Post-click cooldown in milliseconds preventing accidental double-fires.
pub const POST_CLICK_COOLDOWN_MS: u32 = 500;
/// Maximum backing plate opacity (`0.0..=0.85`).
pub const MAX_BACKING_OPACITY: f32 = 0.85;
/// Default backing plate opacity.
pub const DEFAULT_BACKING_OPACITY: f32 = 0.65;
/// Minimum button scale multiplier.
pub const MIN_BUTTON_SCALE: f32 = 0.8;
/// Default button scale multiplier.
pub const DEFAULT_BUTTON_SCALE: f32 = 1.0;
/// Maximum button scale multiplier.
pub const MAX_BUTTON_SCALE: f32 = 1.6;
/// Minimum normalised width for oversized hand-tracking curved tiles.
pub const MIN_HAND_TILE_WIDTH: f32 = 0.11;
/// Normalised wall-corner safety margin (`[0.04..=0.96]`).
pub const WALL_EDGE_MARGIN: f32 = 0.04;

macro_rules! menu_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($(#[$vmeta:meta])* $var:ident => $lbl:expr),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$vmeta])* $var),+
        }
        impl $name {
            /// All variants in UI display order.
            pub const ALL: &'static [Self] = &[$(Self::$var),+];
            /// Plain-English label for UI selectors.
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self { $(Self::$var => $lbl),+ }
            }
            /// True when equal to the default variant.
            #[must_use]
            #[allow(clippy::trivially_copy_pass_by_ref)]
            pub fn is_default(&self) -> bool { *self == Self::default() }
        }
    };
}

menu_enum! {
    /// Preferred input modality for contextual spatial menus.
    pub enum ModalityPreference {
        /// Automatically follow whichever input was active most recently.
        #[default]
        Auto => "Auto",
        /// Lock layout and interaction to camera hand tracking.
        Hand => "Hand",
        /// Lock layout and interaction to gyroscope controller pointer.
        GyroPointer => "Gyro pointer",
        /// Lock layout and interaction to controller stick and face buttons.
        Controller => "Controller",
    }
}

menu_enum! {
    /// Visual dark-room SDF Canvas skin for contextual menus and wall buttons.
    pub enum SpatialMenuSkin {
        /// Calm translucent dark glass with subtle cool edge light.
        #[default]
        MinimalGlass => "Minimal glass",
        /// Crisp cyan/violet electric arc outline with soft dark backing.
        NeonArc => "Neon arc",
        /// Warm amber-on-charcoal paper tones ideal for late evenings.
        WarmPaper => "Warm paper",
        /// Crisp retro arcade phosphor borders and punchy highlight tiles.
        ArcadeRetro => "Arcade retro",
        /// High-contrast accessibility outline with clear separation.
        HighContrast => "High contrast",
        /// User-chosen accent RGB tint with configurable backing opacity and scale.
        CustomAccent => "Custom accent",
    }
}

menu_enum! {
    /// Motion style when opening, hovering, or confirming a spatial menu.
    pub enum SpatialMenuAnimation {
        /// Staggered radial spring unfurl.
        #[default]
        Bloom => "Bloom",
        /// Crisp scale bounce with expanding click ripple.
        PopSnap => "Pop snap",
        /// Smooth orbital glide with a rotating highlight arc.
        OrbitSlide => "Orbit slide",
        /// Zero-motion crossfade (also forced by Reduced Motion or Evening Wind-Down).
        FadeCalm => "Fade calm",
    }
}

menu_enum! {
    /// Controller button glyph set displayed on radial slices.
    pub enum ControllerGlyphStyle {
        /// Match connected `PlayStation`, Xbox, or generic controller automatically.
        #[default]
        Auto => "Auto",
        /// Cross, Circle, Square, Triangle, L1, R1.
        PlayStation => "PlayStation",
        /// A, B, X, Y, LB, RB.
        Xbox => "Xbox",
        /// South, East, West, North, L1, R1.
        Generic => "Generic",
    }
}

impl ControllerGlyphStyle {
    /// Resolves `Auto` against the detected hardware style.
    #[must_use]
    pub const fn resolve(self, detected: Self) -> Self {
        match self {
            Self::Auto => match detected {
                Self::Auto => Self::Generic,
                other => other,
            },
            other => other,
        }
    }
}

menu_enum! {
    /// How the gyroscope pointer menu positions itself relative to the target item.
    pub enum GyroMenuAnchor {
        /// Menu smoothly glides and tethers along with where the gyro pointer aims.
        #[default]
        FollowPointer => "Follow pointer",
        /// Menu stays anchored on the target item while gyro pointer laser-aims slices.
        AnchoredToItem => "Anchored to item",
    }
}

menu_enum! {
    /// How camera hand tracking triggers menu items.
    pub enum HandSelectMode {
        /// Hovering fills a circular Dwell Timer Ring (`0% -> 100%`) and confirms cleanly.
        #[default]
        HoverDwell => "Hover dwell",
        /// Hover to focus, pinch or make a fist to confirm immediately.
        PinchOrFist => "Pinch or fist",
        /// Dwell ring fills while hovering, or pinch/fist early to confirm immediately.
        DwellOrPinch => "Dwell or pinch",
    }
}

menu_enum! {
    /// Concrete active input modality driving a spatial menu session.
    pub enum InputModality {
        /// Camera hand tracking (dwell or pinch/fist).
        Hand => "Hand",
        /// Gyroscope controller pointer (`FollowPointer` or `AnchoredToItem`).
        GyroPointer => "Gyro pointer",
        /// Standard gamepad stick/D-pad + glyph buttons.
        #[default]
        Controller => "Controller",
    }
}

/// Resolves the active modality from user preference and the most recent hardware input.
#[must_use]
pub const fn resolve_modality(
    preferred: ModalityPreference,
    last_active: Option<InputModality>,
) -> InputModality {
    match preferred {
        ModalityPreference::Auto => match last_active {
            Some(m) => m,
            None => InputModality::Controller,
        },
        ModalityPreference::Hand => InputModality::Hand,
        ModalityPreference::GyroPointer => InputModality::GyroPointer,
        ModalityPreference::Controller => InputModality::Controller,
    }
}

/// Rebindable digital controller button identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamepadButtonId {
    /// South face button (Cross / A).
    #[default]
    South,
    /// East face button (Circle / B).
    East,
    /// West face button (Square / X).
    West,
    /// North face button (Triangle / Y).
    North,
    /// Left shoulder bumper (L1 / LB).
    L1,
    /// Right shoulder bumper (R1 / RB).
    R1,
    /// Left analog trigger (L2 / LT).
    L2,
    /// Right analog trigger (R2 / RT).
    R2,
    /// Left stick click (L3 / LS).
    L3,
    /// Right stick click (R3 / RS).
    R3,
    /// Options / Menu button.
    Options,
    /// Share / View button.
    Share,
    /// D-pad up.
    DpadUp,
    /// D-pad down.
    DpadDown,
    /// D-pad left.
    DpadLeft,
    /// D-pad right.
    DpadRight,
}

impl GamepadButtonId {
    /// All bindable controller buttons.
    pub const ALL: [Self; 16] = [
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::L1,
        Self::R1,
        Self::L2,
        Self::R2,
        Self::L3,
        Self::R3,
        Self::Options,
        Self::Share,
        Self::DpadUp,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
    ];

    const fn meta(self) -> (u16, [&'static str; 3]) {
        match self {
            Self::South => (0x1000, ["Cross", "A", "South"]),
            Self::East => (0x2000, ["Circle", "B", "East"]),
            Self::West => (0x4000, ["Square", "X", "West"]),
            Self::North => (0x8000, ["Triangle", "Y", "North"]),
            Self::L1 => (0x0100, ["L1", "LB", "L1"]),
            Self::R1 => (0x0200, ["R1", "RB", "R1"]),
            Self::L2 => (0, ["L2", "LT", "L2"]),
            Self::R2 => (0, ["R2", "RT", "R2"]),
            Self::L3 => (0x0040, ["L3", "LS", "L3"]),
            Self::R3 => (0x0080, ["R3", "RS", "R3"]),
            Self::Options => (0x0010, ["Options", "Menu", "Start"]),
            Self::Share => (0x0020, ["Share", "View", "Back"]),
            Self::DpadUp => (0x0001, ["D-Up", "D-Up", "D-Up"]),
            Self::DpadDown => (0x0002, ["D-Down", "D-Down", "D-Down"]),
            Self::DpadLeft => (0x0004, ["D-Left", "D-Left", "D-Left"]),
            Self::DpadRight => (0x0008, ["D-Right", "D-Right", "D-Right"]),
        }
    }

    /// Digital bitmask matching `GamepadButtons` (`0` for analog triggers `L2`/`R2`).
    #[must_use]
    pub const fn mask(self) -> u16 {
        self.meta().0
    }

    /// True when this binding refers to an analog trigger (`L2` or `R2`).
    #[must_use]
    pub const fn is_trigger(self) -> bool {
        matches!(self, Self::L2 | Self::R2)
    }

    /// Human-readable glyph string for the active controller style.
    #[must_use]
    pub const fn glyph(
        self,
        style: ControllerGlyphStyle,
        detected: ControllerGlyphStyle,
    ) -> &'static str {
        let names = self.meta().1;
        match style.resolve(detected) {
            ControllerGlyphStyle::PlayStation => names[0],
            ControllerGlyphStyle::Xbox => names[1],
            ControllerGlyphStyle::Auto | ControllerGlyphStyle::Generic => names[2],
        }
    }
}

/// Customizable controller button bindings for the spatial menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpatialMenuBindings {
    /// Open or close the contextual spatial menu on the focused item.
    pub open: GamepadButtonId,
    /// Confirm the highlighted slice or tile.
    pub confirm: GamepadButtonId,
    /// Cancel / close the menu.
    pub cancel: GamepadButtonId,
    /// Quick-grab the focused item to move across walls.
    pub grab: GamepadButtonId,
    /// Drop a quick reminder pin at the aimed spot.
    pub quick_pin: GamepadButtonId,
    /// Step focus to the previous room item.
    pub prev_item: GamepadButtonId,
    /// Step focus to the next room item.
    pub next_item: GamepadButtonId,
}

impl Default for SpatialMenuBindings {
    fn default() -> Self {
        Self {
            open: GamepadButtonId::Options,
            confirm: GamepadButtonId::South,
            cancel: GamepadButtonId::East,
            grab: GamepadButtonId::West,
            quick_pin: GamepadButtonId::North,
            prev_item: GamepadButtonId::L1,
            next_item: GamepadButtonId::R1,
        }
    }
}

impl SpatialMenuBindings {
    /// Restores every controller binding to its default button.
    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }
    /// True when every binding matches the default layout.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Complete user configuration for wall contextual menus and radial controls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpatialMenuConfig {
    /// Opt-in master switch (`false` by default).
    pub enabled: bool,
    /// Preferred modality (`Auto` switches to whichever input moved last).
    pub preferred_modality: ModalityPreference,
    /// Dark-room SDF Canvas skin.
    pub skin: SpatialMenuSkin,
    /// Custom accent RGB (`[r, g, b]`) used when `skin == CustomAccent`.
    pub custom_accent: [u8; 3],
    /// Backing plate darkness/opacity (`0.0..=0.85`).
    pub backing_opacity: f32,
    /// Tile & radial scale multiplier (`0.8..=1.6`).
    pub button_scale: f32,
    /// Motion animation style.
    pub animation: SpatialMenuAnimation,
    /// Force calm crossfade motion (`FadeCalm`).
    pub reduced_motion: bool,
    /// Controller button glyph style (`Auto`, `PlayStation`, `Xbox`, `Generic`).
    pub glyph_style: ControllerGlyphStyle,
    /// Gyro menu positioning (`FollowPointer` vs `AnchoredToItem`).
    pub gyro_anchor: GyroMenuAnchor,
    /// Confirm the highlighted radial slice automatically when releasing the stick.
    pub confirm_on_stick_release: bool,
    /// Analog stick radial deadzone (`0.08..=0.50`, default `0.22`).
    pub stick_deadzone: f32,
    /// Gyro pointer responsiveness multiplier (`0.5..=2.0`, default `1.0`).
    pub gyro_sensitivity: f32,
    /// Hand-tracking selection confirmation mode.
    pub hand_select_mode: HandSelectMode,
    /// Hand dwell ring fill duration (`300..=2000 ms`, default `700`).
    pub hand_dwell_ms: u32,
    /// Hand tracking frame-drop jitter grace (`0..=400 ms`, default `150`).
    pub hand_grace_ms: u32,
    /// Seconds without a hand in view before the menu auto-dismisses (`1.0..=6.0`, default `2.5`).
    pub hand_auto_dismiss_secs: f32,
    /// Emit controller haptic ticks on hover, open, and confirm.
    pub haptics: bool,
    /// Emit subtle sound cues on menu open, hover, confirm, and cancel.
    pub sound_cues: bool,
    /// Customizable controller button bindings.
    #[serde(skip_serializing_if = "SpatialMenuBindings::is_empty")]
    pub bindings: SpatialMenuBindings,
}

impl Default for SpatialMenuConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preferred_modality: ModalityPreference::Auto,
            skin: SpatialMenuSkin::MinimalGlass,
            custom_accent: [96, 178, 255],
            backing_opacity: DEFAULT_BACKING_OPACITY,
            button_scale: DEFAULT_BUTTON_SCALE,
            animation: SpatialMenuAnimation::Bloom,
            reduced_motion: false,
            glyph_style: ControllerGlyphStyle::Auto,
            gyro_anchor: GyroMenuAnchor::FollowPointer,
            confirm_on_stick_release: false,
            stick_deadzone: 0.22,
            gyro_sensitivity: 1.0,
            hand_select_mode: HandSelectMode::HoverDwell,
            hand_dwell_ms: DEFAULT_HAND_DWELL_MS,
            hand_grace_ms: DEFAULT_HAND_GRACE_MS,
            hand_auto_dismiss_secs: DEFAULT_AUTO_DISMISS_SECS,
            haptics: true,
            sound_cues: true,
            bindings: SpatialMenuBindings::default(),
        }
    }
}

pub(crate) fn clean_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

impl SpatialMenuConfig {
    /// True when every field is at its default inactive state.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Returns a copy with all numeric bounds clamped and non-finite floats repaired.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            backing_opacity: clean_f32(
                self.backing_opacity,
                0.0,
                MAX_BACKING_OPACITY,
                DEFAULT_BACKING_OPACITY,
            ),
            button_scale: clean_f32(
                self.button_scale,
                MIN_BUTTON_SCALE,
                MAX_BUTTON_SCALE,
                DEFAULT_BUTTON_SCALE,
            ),
            stick_deadzone: clean_f32(self.stick_deadzone, 0.08, 0.50, 0.22),
            gyro_sensitivity: clean_f32(self.gyro_sensitivity, 0.5, 2.0, 1.0),
            hand_dwell_ms: self
                .hand_dwell_ms
                .clamp(MIN_HAND_DWELL_MS, MAX_HAND_DWELL_MS),
            hand_grace_ms: self.hand_grace_ms.min(MAX_HAND_GRACE_MS),
            hand_auto_dismiss_secs: clean_f32(
                self.hand_auto_dismiss_secs,
                MIN_AUTO_DISMISS_SECS,
                MAX_AUTO_DISMISS_SECS,
                DEFAULT_AUTO_DISMISS_SECS,
            ),
            ..self.clone()
        }
    }

    /// Resets skin, animation, timing, and controller bindings to defaults while preserving `enabled`.
    pub fn reset_defaults(&mut self) {
        let enabled = self.enabled;
        *self = Self {
            enabled,
            ..Self::default()
        };
    }

    /// Effective animation after honouring `reduced_motion` and Evening Wind-Down calm mode.
    #[must_use]
    pub const fn effective_animation(&self, night_calm: bool) -> SpatialMenuAnimation {
        if self.reduced_motion || night_calm {
            SpatialMenuAnimation::FadeCalm
        } else {
            self.animation
        }
    }
}

menu_enum! {
    /// Icon badge drawn on an interactive bedside or doorway [`WallButton`].
    pub enum WallButtonIcon {
        /// Overhead / room lighting toggle.
        #[default]
        Light => "Light",
        /// Evening wind-down / sleep moon.
        Moon => "Moon",
        /// Pin follower or note here.
        Pin => "Pin",
        /// Cue GO / play action.
        Play => "Play",
        /// Music / soundtrack control.
        Music => "Music",
        /// Power / blackout toggle.
        Power => "Power",
        /// Atmosphere / favourite preset.
        Star => "Star",
        /// Notification / chime / webhook alert.
        Bell => "Bell",
    }
}

impl WallButtonIcon {
    /// Short ASCII badge glyph rendered on the SDF canvas button.
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Light => "*",
            Self::Moon => "C",
            Self::Pin => "+",
            Self::Play => ">",
            Self::Music => "M",
            Self::Power => "O",
            Self::Star => "#",
            Self::Bell => "!",
        }
    }
}

/// Interactive Ambient wall button placed on a surface and fired via unified dwell hit-testing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallButton {
    /// Unique button identifier.
    pub id: String,
    /// Short human-readable label drawn on the button.
    pub label: String,
    /// Mapped surface id where this button sits.
    pub surface_id: String,
    /// Normalised `[u, v]` anchor on the surface (`0.04..=0.96`).
    pub anchor: [f32; 2],
    /// Icon badge drawn beside the label.
    pub icon: WallButtonIcon,
    /// Automation action executed when triggered.
    pub action: RuleAction,
    /// Radial dwell confirmation duration in milliseconds (default `350 ms`).
    pub dwell_ms: u32,
    /// Whether this button is active and hit-testable on the wall.
    pub enabled: bool,
}

impl Default for WallButton {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: "Wall button".into(),
            surface_id: String::new(),
            anchor: [0.5, 0.5],
            icon: WallButtonIcon::Light,
            action: RuleAction::Ambient { on: true },
            dwell_ms: DEFAULT_WALL_BUTTON_DWELL_MS,
            enabled: true,
        }
    }
}

impl WallButton {
    /// Returns a copy with anchor and dwell timing clamped to safe bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            id: self.id.trim().to_string(),
            label: self.label.trim().to_string(),
            surface_id: self.surface_id.trim().to_string(),
            anchor: [
                clean_f32(
                    self.anchor[0],
                    WALL_EDGE_MARGIN,
                    1.0 - WALL_EDGE_MARGIN,
                    0.5,
                ),
                clean_f32(
                    self.anchor[1],
                    WALL_EDGE_MARGIN,
                    1.0 - WALL_EDGE_MARGIN,
                    0.5,
                ),
            ],
            icon: self.icon,
            action: self.action.clone(),
            dwell_ms: self
                .dwell_ms
                .clamp(MIN_WALL_BUTTON_DWELL_MS, MAX_WALL_BUTTON_DWELL_MS),
            enabled: self.enabled,
        }
    }

    /// Nudges this button's anchor clear of light switches, doorknobs, shadows, and clutter via `SafeMap`.
    #[must_use]
    pub fn snap_with_safe_map(
        &self,
        map: &SafeMap,
        obstacles: &[PinObstacle],
    ) -> ([f32; 2], bool, Option<String>) {
        let target_surface =
            (!self.surface_id.trim().is_empty()).then_some(self.surface_id.as_str());
        let res = snap_pin_on_safe_map(map, self.anchor, [0.12, 0.12], target_surface, obstacles);
        (
            [
                res.position[0].clamp(WALL_EDGE_MARGIN, 1.0 - WALL_EDGE_MARGIN),
                res.position[1].clamp(WALL_EDGE_MARGIN, 1.0 - WALL_EDGE_MARGIN),
            ],
            res.nudged,
            res.reason,
        )
    }
}

/// Collection of interactive wall buttons and shared anti-bounce cooldown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallButtonsConfig {
    /// Configured wall action buttons.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<WallButton>,
    /// Anti-bounce cooldown in milliseconds after any button fires (`150..=3000 ms`, default `500`).
    pub cooldown_ms: u32,
}

impl Default for WallButtonsConfig {
    fn default() -> Self {
        Self {
            buttons: Vec::new(),
            cooldown_ms: POST_CLICK_COOLDOWN_MS,
        }
    }
}

impl WallButtonsConfig {
    /// True when no buttons are configured and cooldown is at default.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty() && self.cooldown_ms == POST_CLICK_COOLDOWN_MS
    }

    /// Generates a unique slug id derived from `hint`.
    #[must_use]
    pub fn fresh_id(&self, hint: &str) -> String {
        let mut slug = String::new();
        let mut prev_dash = true;
        for ch in hint.chars().take(40) {
            if ch.is_ascii_alphanumeric() {
                slug.push(ch.to_ascii_lowercase());
                prev_dash = false;
                if slug.len() >= 24 {
                    break;
                }
            } else if !prev_dash {
                slug.push('-');
                prev_dash = true;
            }
        }
        let base = slug.trim_matches('-');
        let base = if base.is_empty() { "button" } else { base };
        if !self.buttons.iter().any(|b| b.id == base) {
            return base.to_string();
        }
        for i in 2..=self.buttons.len() + 3 {
            let cand = format!("{base}-{i}");
            if !self.buttons.iter().any(|b| b.id == cand) {
                return cand;
            }
        }
        format!("{base}-new")
    }

    /// Finds a button by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&WallButton> {
        self.buttons.iter().find(|b| b.id == id)
    }

    /// Finds a mutable button by id.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut WallButton> {
        self.buttons.iter_mut().find(|b| b.id == id)
    }

    /// Returns a copy with all buttons and cooldown clamped to safe bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            buttons: self.buttons.iter().map(WallButton::sanitised).collect(),
            cooldown_ms: self.cooldown_ms.clamp(150, 3000),
        }
    }
}

/// What room item or spot a contextual wall menu was opened on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MenuTargetKind {
    /// A spatial memory pin on a wall.
    MemoryPin {
        /// Pin id.
        id: String,
        /// Short note title.
        title: String,
        /// Surface id.
        surface_id: String,
        /// Normalised `[x, y]` anchor.
        anchor: [f32; 2],
        /// True when the pin carries a countdown timer.
        has_timer: bool,
    },
    /// A follower screen slot.
    Follower {
        /// Slot id.
        id: String,
        /// Display name.
        name: String,
        /// Current surface id.
        surface_id: String,
        /// Normalised `[x, y]` anchor.
        anchor: [f32; 2],
        /// True when currently pinned in place.
        pinned: bool,
    },
    /// An ambient piece or widget.
    AmbientPiece {
        /// Piece id.
        id: String,
        /// Human-readable label.
        label: String,
        /// Surface id.
        surface_id: String,
        /// Normalised `[x, y]` anchor.
        anchor: [f32; 2],
        /// True when currently visible.
        visible: bool,
    },
    /// An interactive wall action button.
    WallButton {
        /// Button id.
        id: String,
        /// Button label.
        label: String,
        /// Surface id.
        surface_id: String,
        /// Normalised `[x, y]` anchor.
        anchor: [f32; 2],
    },
    /// An empty spot on a mapped wall.
    EmptyWall {
        /// Surface id.
        surface_id: String,
        /// Normalised `[x, y]` anchor.
        anchor: [f32; 2],
    },
}

impl MenuTargetKind {
    /// Normalised `[x, y]` anchor of this target.
    #[must_use]
    pub const fn anchor(&self) -> [f32; 2] {
        match self {
            Self::MemoryPin { anchor, .. }
            | Self::Follower { anchor, .. }
            | Self::AmbientPiece { anchor, .. }
            | Self::WallButton { anchor, .. }
            | Self::EmptyWall { anchor, .. } => *anchor,
        }
    }
    /// Surface id where this target sits.
    #[must_use]
    pub fn surface_id(&self) -> &str {
        match self {
            Self::MemoryPin { surface_id, .. }
            | Self::Follower { surface_id, .. }
            | Self::AmbientPiece { surface_id, .. }
            | Self::WallButton { surface_id, .. }
            | Self::EmptyWall { surface_id, .. } => surface_id,
        }
    }
    /// Human-readable title shown at the hub of the contextual menu.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::MemoryPin { title, .. } => title,
            Self::Follower { name, .. } => name,
            Self::AmbientPiece { label, .. } | Self::WallButton { label, .. } => label,
            Self::EmptyWall { surface_id, .. } => surface_id,
        }
    }
    /// Underlying item identifier, or `None` for an empty wall spot.
    #[must_use]
    pub fn item_id(&self) -> Option<&str> {
        match self {
            Self::MemoryPin { id, .. }
            | Self::Follower { id, .. }
            | Self::AmbientPiece { id, .. }
            | Self::WallButton { id, .. } => Some(id),
            Self::EmptyWall { .. } => None,
        }
    }
}

/// Key under `Project::extra` for persisted contextual wall menu settings (no schema bump).
pub const SPATIAL_MENU_EXTRA_KEY: &str = "spatial_menu";
/// Key under `Project::extra` for persisted interactive wall action buttons (no schema bump).
pub const WALL_BUTTONS_EXTRA_KEY: &str = "wall_buttons";

/// Reads [`SpatialMenuConfig`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_spatial_menu_config(project: &Project) -> SpatialMenuConfig {
    project
        .extra
        .get(SPATIAL_MENU_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<SpatialMenuConfig>().ok())
        .map(|c| c.sanitised())
        .unwrap_or_default()
}

/// Persists `cfg` into `project.extra`, omitting the key when empty/default.
pub fn write_spatial_menu_config(project: &mut Project, cfg: &SpatialMenuConfig) {
    let clean = cfg.sanitised();
    if clean.is_empty() {
        project.extra.remove(SPATIAL_MENU_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(SPATIAL_MENU_EXTRA_KEY.into(), v);
    }
}

/// Reads [`WallButtonsConfig`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_wall_buttons_config(project: &Project) -> WallButtonsConfig {
    project
        .extra
        .get(WALL_BUTTONS_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<WallButtonsConfig>().ok())
        .map(|c| c.sanitised())
        .unwrap_or_default()
}

/// Persists `cfg` into `project.extra`, omitting the key when empty/default.
pub fn write_wall_buttons_config(project: &mut Project, cfg: &WallButtonsConfig) {
    let clean = cfg.sanitised();
    if clean.is_empty() {
        project.extra.remove(WALL_BUTTONS_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(WALL_BUTTONS_EXTRA_KEY.into(), v);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "spatial_menu_tests.rs"]
mod tests;
