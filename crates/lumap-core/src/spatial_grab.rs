//! Pure grab-and-snap spatial state machine and magnetic wall solver.

#[path = "spatial_grab_audio.rs"]
mod spatial_grab_audio;
use spatial_grab_audio::{clean_opt_path, default_sound_volume, is_default_sound_volume};
pub use spatial_grab_audio::{
    GrabSoundPack, GyroAudioConfig, GyroAudioStyle, SpatialSoundEvent,
    DEFAULT_GYRO_AUDIO_SENSITIVITY, DEFAULT_GYRO_AUDIO_VOLUME, DEFAULT_SOUND_VOLUME,
};

use serde::{Deserialize, Serialize};

/// Default hold duration in milliseconds before a hand pinch acquires a grab lock.
pub const DEFAULT_PINCH_DWELL_MS: u32 = 180;
/// Minimum configurable pinch hold delay (ms).
pub const MIN_PINCH_DWELL_MS: u32 = 50;
/// Maximum configurable pinch hold delay (ms).
pub const MAX_PINCH_DWELL_MS: u32 = 800;
/// Default hysteresis score margin preventing edge flicker between neighbouring walls.
pub const DEFAULT_SNAP_HYSTERESIS: f64 = 0.12;
/// Maximum configurable snap hysteresis margin.
pub const MAX_SNAP_HYSTERESIS: f64 = 0.45;
/// Maximum normalised distance outside a surface rect that still snaps magnetically.
pub const MAX_SNAP_EDGE_DISTANCE: f64 = 0.20;
/// Maximum normalised distance around a tight target rect that still starts a grab.
const TARGET_GRAB_MARGIN: f64 = 0.04;

/// Opt-in configuration for grabbing and snapping followers or widgets across walls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct GrabConfig {
    /// Master opt-in switch (`false` by default so casual room movement never grabs accidentally).
    #[serde(default)]
    pub enabled: bool,
    /// Allow camera hand pinch (`180 ms` dwell) to grab and move items.
    #[serde(default = "default_true")]
    pub hand_pinch: bool,
    /// Allow gyroscope controller pointer + trigger/grab to move items.
    #[serde(default = "default_true")]
    pub controller_gyro: bool,
    /// Allow controller buttons/stick (`L1`/`R1` cycle, stick hop, `South` drop, `East` cancel).
    #[serde(default = "default_true")]
    pub controller_buttons: bool,
    /// Hold duration in milliseconds required before a hand pinch locks onto an item.
    #[serde(default = "default_dwell_ms")]
    pub pinch_dwell_ms: u32,
    /// Hysteresis score margin preventing edge flicker between neighbouring walls.
    #[serde(default = "default_hysteresis")]
    pub snap_hysteresis: f64,
    /// Emit subtle controller haptic pulse when magnetic snap changes surface or drops.
    #[serde(default = "default_true")]
    pub haptic_ticks: bool,
    /// Sound feedback pack played on lock, magnetic snap change, drop, and wall menu events.
    #[serde(default, skip_serializing_if = "GrabSoundPack::is_default")]
    pub sound_pack: GrabSoundPack,
    /// Volume multiplier (`0.0..=1.0`, default `0.75`) for spatial interaction cues.
    #[serde(
        default = "default_sound_volume",
        skip_serializing_if = "is_default_sound_volume"
    )]
    pub sound_volume: f32,
    /// Optional custom audio file path played when acquiring a grab lock (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_grab_sound: Option<String>,
    /// Optional custom audio file path played when magnetic snap switches wall (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_snap_sound: Option<String>,
    /// Optional custom audio file path played when dropping onto a wall (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_drop_sound: Option<String>,
    /// Optional custom audio file path played when cancelling a grab (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_cancel_sound: Option<String>,
    /// Optional custom audio file path played when tapping a wall button (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_wall_button_sound: Option<String>,
    /// Optional custom audio file path played when recalling a saved Atmosphere (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_layout_recall_sound: Option<String>,
    /// Optional custom audio file path played when opening a wall menu (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_menu_open_sound: Option<String>,
    /// Optional custom audio file path played when hovering a menu item (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_menu_hover_sound: Option<String>,
    /// Optional custom audio file path played on hand/gaze dwell ticks (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_dwell_tick_sound: Option<String>,
    /// Optional custom audio file path played on menu selection (`Custom` pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_menu_select_sound: Option<String>,
    /// Live velocity-reactive spatial audio following controller gyroscope aim.
    #[serde(default, skip_serializing_if = "GyroAudioConfig::is_empty")]
    pub gyro_audio: GyroAudioConfig,
}

const fn default_true() -> bool {
    true
}

const fn default_dwell_ms() -> u32 {
    DEFAULT_PINCH_DWELL_MS
}

const fn default_hysteresis() -> f64 {
    DEFAULT_SNAP_HYSTERESIS
}

impl Default for GrabConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            hand_pinch: true,
            controller_gyro: true,
            controller_buttons: true,
            pinch_dwell_ms: default_dwell_ms(),
            snap_hysteresis: default_hysteresis(),
            haptic_ticks: true,
            sound_pack: GrabSoundPack::default(),
            sound_volume: default_sound_volume(),
            custom_grab_sound: None,
            custom_snap_sound: None,
            custom_drop_sound: None,
            custom_cancel_sound: None,
            custom_wall_button_sound: None,
            custom_layout_recall_sound: None,
            custom_menu_open_sound: None,
            custom_menu_hover_sound: None,
            custom_dwell_tick_sound: None,
            custom_menu_select_sound: None,
            gyro_audio: GyroAudioConfig::default(),
        }
    }
}

impl GrabConfig {
    /// True when at default inactive settings.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Returns the custom file path configured for `event`, if any.
    #[must_use]
    pub fn custom_sound_path(&self, event: SpatialSoundEvent) -> Option<&str> {
        match event {
            SpatialSoundEvent::Grab => self.custom_grab_sound.as_deref(),
            SpatialSoundEvent::Snap => self.custom_snap_sound.as_deref(),
            SpatialSoundEvent::Drop => self.custom_drop_sound.as_deref(),
            SpatialSoundEvent::Cancel => self.custom_cancel_sound.as_deref(),
            SpatialSoundEvent::WallButton => self.custom_wall_button_sound.as_deref(),
            SpatialSoundEvent::LayoutRecall => self.custom_layout_recall_sound.as_deref(),
            SpatialSoundEvent::MenuOpen => self.custom_menu_open_sound.as_deref(),
            SpatialSoundEvent::MenuHover => self.custom_menu_hover_sound.as_deref(),
            SpatialSoundEvent::DwellTick => self.custom_dwell_tick_sound.as_deref(),
            SpatialSoundEvent::MenuSelect => self.custom_menu_select_sound.as_deref(),
        }
    }

    /// Sets or clears the custom file path for `event`.
    pub fn set_custom_sound_path(&mut self, event: SpatialSoundEvent, path: Option<&str>) {
        let cleaned = clean_opt_path(path);
        match event {
            SpatialSoundEvent::Grab => self.custom_grab_sound = cleaned,
            SpatialSoundEvent::Snap => self.custom_snap_sound = cleaned,
            SpatialSoundEvent::Drop => self.custom_drop_sound = cleaned,
            SpatialSoundEvent::Cancel => self.custom_cancel_sound = cleaned,
            SpatialSoundEvent::WallButton => self.custom_wall_button_sound = cleaned,
            SpatialSoundEvent::LayoutRecall => self.custom_layout_recall_sound = cleaned,
            SpatialSoundEvent::MenuOpen => self.custom_menu_open_sound = cleaned,
            SpatialSoundEvent::MenuHover => self.custom_menu_hover_sound = cleaned,
            SpatialSoundEvent::DwellTick => self.custom_dwell_tick_sound = cleaned,
            SpatialSoundEvent::MenuSelect => self.custom_menu_select_sound = cleaned,
        }
    }

    /// Returns a copy with timing, volume, hysteresis, and audio paths clamped to valid bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let hyst = if self.snap_hysteresis.is_finite() {
            self.snap_hysteresis.clamp(0.0, MAX_SNAP_HYSTERESIS)
        } else {
            DEFAULT_SNAP_HYSTERESIS
        };
        let sound_volume = if self.sound_volume.is_finite() {
            self.sound_volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_SOUND_VOLUME
        };
        Self {
            enabled: self.enabled,
            hand_pinch: self.hand_pinch,
            controller_gyro: self.controller_gyro,
            controller_buttons: self.controller_buttons,
            pinch_dwell_ms: self
                .pinch_dwell_ms
                .clamp(MIN_PINCH_DWELL_MS, MAX_PINCH_DWELL_MS),
            snap_hysteresis: hyst,
            haptic_ticks: self.haptic_ticks,
            sound_pack: self.sound_pack,
            sound_volume,
            custom_grab_sound: clean_opt_path(self.custom_grab_sound.as_deref()),
            custom_snap_sound: clean_opt_path(self.custom_snap_sound.as_deref()),
            custom_drop_sound: clean_opt_path(self.custom_drop_sound.as_deref()),
            custom_cancel_sound: clean_opt_path(self.custom_cancel_sound.as_deref()),
            custom_wall_button_sound: clean_opt_path(self.custom_wall_button_sound.as_deref()),
            custom_layout_recall_sound: clean_opt_path(self.custom_layout_recall_sound.as_deref()),
            custom_menu_open_sound: clean_opt_path(self.custom_menu_open_sound.as_deref()),
            custom_menu_hover_sound: clean_opt_path(self.custom_menu_hover_sound.as_deref()),
            custom_dwell_tick_sound: clean_opt_path(self.custom_dwell_tick_sound.as_deref()),
            custom_menu_select_sound: clean_opt_path(self.custom_menu_select_sound.as_deref()),
            gyro_audio: self.gyro_audio.sanitised(),
        }
    }
}

/// An item in the room that can be grabbed and moved onto another wall.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GrabTarget {
    /// A named logical follower slot (`FollowerConfig::slots[..].id`).
    Follower(String),
    /// A persistent ambient piece/widget (`Ambient::pieces[..].id`).
    AmbientPiece(String),
}

impl GrabTarget {
    /// Identifier of the underlying follower slot or ambient piece.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Follower(id) | Self::AmbientPiece(id) => id,
        }
    }

    /// Short plain-English noun for UI pills and status lines.
    #[must_use]
    pub const fn kind_label(&self) -> &'static str {
        match self {
            Self::Follower(_) => "follower",
            Self::AmbientPiece(_) => "widget",
        }
    }
}

/// A grabbable item currently placed on a surface in the room.
#[derive(Debug, Clone, PartialEq)]
pub struct GrabTargetEntry {
    /// Target identifier (`Follower` or `AmbientPiece`).
    pub target: GrabTarget,
    /// Plain-English display name shown in UI status pills.
    pub label: String,
    /// Surface id where this item currently resides.
    pub surface_id: String,
    /// Optional sub-rectangle `[x, y, w, h]` in normalised room coordinates (e.g. zoned piece).
    pub bounds: Option<[f64; 4]>,
}

/// A mapped wall/surface candidate considered by the magnetic snap solver.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapCandidate {
    /// Surface identifier.
    pub surface_id: String,
    /// Normalised bounding rectangle `[x, y, w, h]` in room space (`0..=1`).
    pub rect: [f64; 4],
    /// Legibility / clutter-avoidance score from `SafeMap` in `0.0..=1.0` (`1.0` = sharp & clear).
    pub safe_score: f64,
}

impl SnapCandidate {
    /// Geometric centre `[cx, cy]` of this candidate surface rectangle.
    #[must_use]
    pub fn center(&self) -> [f64; 2] {
        [
            self.rect[0] + self.rect[2].max(0.0) * 0.5,
            self.rect[1] + self.rect[3].max(0.0) * 0.5,
        ]
    }

    /// True when `pt` lies inside `[x, y, w, h]`.
    #[must_use]
    pub fn contains(&self, pt: [f64; 2]) -> bool {
        rect_contains(self.rect, pt, 0.0)
    }

    /// Euclidean distance from `pt` to the nearest point on `rect` (`0.0` when inside).
    #[must_use]
    pub fn edge_distance(&self, pt: [f64; 2]) -> f64 {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return f64::INFINITY;
        }
        let x0 = self.rect[0];
        let y0 = self.rect[1];
        let x1 = x0 + self.rect[2].max(0.0);
        let y1 = y0 + self.rect[3].max(0.0);
        let dx = (x0 - pt[0]).max(pt[0] - x1).max(0.0);
        let dy = (y0 - pt[1]).max(pt[1] - y1).max(0.0);
        dx.hypot(dy)
    }

    /// Euclidean distance from `pt` to this candidate's centre.
    #[must_use]
    pub fn center_distance(&self, pt: [f64; 2]) -> f64 {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return f64::INFINITY;
        }
        let c = self.center();
        (pt[0] - c[0]).hypot(pt[1] - c[1])
    }
}

/// Input modality driving a grab-and-snap session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GrabInputMode {
    /// Camera hand-cursor pinch with `pinch_dwell_ms` dwell before lock.
    HandPinch,
    /// Gyroscope controller pointer + trigger/grab hold.
    ControllerGyro,
    /// Standard controller `L1`/`R1` target cycle + stick/D-pad directional hop + `South`/`East`.
    ControllerButtons,
}

impl GrabInputMode {
    /// Plain-English label for UI badges and tooltips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HandPinch => "Hand pinch",
            Self::ControllerGyro => "Controller gyro pointer",
            Self::ControllerButtons => "Controller stick / buttons",
        }
    }
}

/// Dwell progress before a hand pinch acquires a grab lock.
#[derive(Debug, Clone, PartialEq)]
pub struct AcquireProgress {
    /// Target currently under the hand cursor while pinching.
    pub target: GrabTarget,
    /// Surface the target currently sits on.
    pub surface_id: String,
    /// Elapsed continuous pinch duration in milliseconds.
    pub elapsed_ms: u32,
    /// Required dwell duration in milliseconds (`GrabConfig::pinch_dwell_ms`).
    pub required_ms: u32,
    /// Normalised dwell progress (`0.0..=1.0`).
    pub fraction: f64,
}

/// Active lifecycle phase of the grab-and-snap state machine.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum GrabPhase {
    /// Idle with no pointer acquiring or item held.
    #[default]
    Idle,
    /// Auto-paused because a live Cue show or built-in wall game has the room.
    PausedForShow,
    /// Hand pinch is dwelling continuously over an item before acquiring lock.
    Acquiring(AcquireProgress),
    /// Actively holding an item and magnetically snapping across candidate walls.
    Holding {
        /// Grabbed follower or ambient piece.
        target: GrabTarget,
        /// Wall where the item started before this grab.
        origin_surface: String,
        /// Currently magnetically snapped target wall (`None` when pointing off all walls).
        snapped_surface: Option<String>,
        /// Active room pointer `[x, y]` if driven by hand or gyro pointer.
        pointer: Option<[f64; 2]>,
        /// Input modality holding this grab.
        mode: GrabInputMode,
    },
}

/// Why an in-flight grab was cancelled and returned to its original surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    /// User pressed `East` (Circle / B) or cancelled explicitly.
    UserCancelled,
    /// Released while pointing off any valid wall (`None` candidate).
    ReleasedOffWall,
    /// Auto-paused because a live Cue show or built-in wall game became active.
    ShowOrGameActive,
    /// Grabbing was turned off while an item was held.
    Disabled,
}

/// Discrete transitions emitted by [`GrabRuntime::step`] for haptics and session commits.
#[derive(Debug, Clone, PartialEq)]
pub enum GrabEvent {
    /// Grab lock acquired on `target` starting from `origin_surface`.
    Locked {
        /// Grabbed item.
        target: GrabTarget,
        /// Wall the item started on.
        origin_surface: String,
        /// Input mode that acquired the grab.
        mode: GrabInputMode,
    },
    /// Magnetic snap target changed between walls (triggers subtle light haptic tick).
    SnapChanged {
        /// Previous snapped wall (`None` if previously off-wall).
        from: Option<String>,
        /// New snapped wall (`None` if moved off all walls).
        to: Option<String>,
    },
    /// Grab released onto `to_surface` (triggers soft drop thud and commits move/pin).
    Dropped {
        /// Grabbed item.
        target: GrabTarget,
        /// Wall the item started on.
        from_surface: String,
        /// Destination wall confirmed on drop.
        to_surface: String,
        /// Input mode that completed the drop.
        mode: GrabInputMode,
    },
    /// Grab cancelled; item glides smoothly back to `origin_surface` with no project mutation.
    Cancelled {
        /// Grabbed item.
        target: GrabTarget,
        /// Original wall before the cancelled grab.
        origin_surface: String,
        /// Why it cancelled.
        reason: CancelReason,
    },
}

/// Edge-triggered and directional controller inputs for non-gyro grab-and-snap.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PadGrabInput {
    /// Rising edge of `L1` / `LB` (cycle to previous movable item).
    pub prev_item: bool,
    /// Rising edge of `R1` / `RB` (cycle to next movable item).
    pub next_item: bool,
    /// Rising edge / throttled step of directional hop `[dx, dy]` (`+x` right, `+y` down).
    pub hop_dir: Option<[f64; 2]>,
    /// Rising edge of `South` (Cross / A) to confirm and drop onto the snapped wall.
    pub confirm_drop: bool,
    /// Rising edge of `East` (Circle / B) to cancel and glide back to the origin wall.
    pub cancel: bool,
}

/// Per-frame snapshot of room inputs fed into [`GrabRuntime::step`].
#[derive(Debug, Clone, Copy, Default)]
pub struct GrabFrameInput {
    /// Elapsed frame time in milliseconds (used to accumulate hand-pinch dwell).
    pub dt_ms: u32,
    /// True while `show_mode`, Cue playback, or a wall game is active.
    pub blocked_by_show_or_game: bool,
    /// Active hand cursor `[x, y]` in normalised room space and whether pinch is held.
    pub hand: Option<([f64; 2], bool)>,
    /// Active gyroscope controller pointer `[x, y]` in normalised room space and trigger held.
    pub gyro: Option<([f64; 2], bool)>,
    /// Standard controller button/stick edges for non-gyro fallback.
    pub pad: PadGrabInput,
}

/// Pure grab-and-snap state machine tracked across frames.
#[derive(Debug, Clone, Default)]
pub struct GrabRuntime {
    /// Current lifecycle phase.
    pub phase: GrabPhase,
    /// Index of the most recently selected target when cycling with `L1` / `R1`.
    cycle_index: Option<usize>,
    /// Pending hand-pinch dwell candidate `(target, surface_id, elapsed_ms)`.
    pending_pinch: Option<(GrabTarget, String, u32)>,
}

impl GrabRuntime {
    /// Creates an idle runtime.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn reset_idle(&mut self) {
        self.pending_pinch = None;
        self.phase = GrabPhase::Idle;
    }

    /// Advances the grab-and-snap state machine by one frame and returns discrete events.
    pub fn step(
        &mut self,
        input: &GrabFrameInput,
        config: &GrabConfig,
        candidates: &[SnapCandidate],
        targets: &[GrabTargetEntry],
    ) -> Vec<GrabEvent> {
        let cfg = config.sanitised();
        let mut events = Vec::new();
        if !cfg.enabled {
            self.cancel_active(&mut events, CancelReason::Disabled);
            self.reset_idle();
            return events;
        }
        if input.blocked_by_show_or_game {
            self.cancel_active(&mut events, CancelReason::ShowOrGameActive);
            self.pending_pinch = None;
            self.phase = GrabPhase::PausedForShow;
            return events;
        }
        if matches!(self.phase, GrabPhase::PausedForShow) {
            self.phase = GrabPhase::Idle;
        }
        if let GrabPhase::Holding { mode, .. } = &self.phase {
            let mode = *mode;
            if mode_allowed(mode, &cfg) {
                self.step_holding(mode, input, &cfg, candidates, targets, &mut events);
            } else {
                self.cancel_active(&mut events, CancelReason::Disabled);
            }
            return events;
        }
        if cfg.controller_gyro {
            if let Some((pt, true)) = input.gyro {
                if let Some(entry) = find_target_at(pt, targets, candidates) {
                    self.pending_pinch = None;
                    let m = GrabInputMode::ControllerGyro;
                    self.acquire_lock(
                        entry,
                        Some(pt),
                        m,
                        candidates,
                        cfg.snap_hysteresis,
                        &mut events,
                    );
                    return events;
                }
            }
        }
        if cfg.controller_buttons && (input.pad.next_item || input.pad.prev_item) {
            if let Some(entry) = self
                .advance_cycle_index(input.pad.next_item, targets.len())
                .and_then(|idx| targets.get(idx))
            {
                self.pending_pinch = None;
                let m = GrabInputMode::ControllerButtons;
                self.acquire_lock(entry, None, m, candidates, cfg.snap_hysteresis, &mut events);
                return events;
            }
        }
        if cfg.hand_pinch {
            self.step_hand_acquire(input, &cfg, candidates, targets, &mut events);
        } else {
            self.reset_idle();
        }
        events
    }

    fn cancel_active(&mut self, events: &mut Vec<GrabEvent>, reason: CancelReason) {
        if let GrabPhase::Holding {
            target,
            origin_surface,
            ..
        } = std::mem::replace(&mut self.phase, GrabPhase::Idle)
        {
            events.push(GrabEvent::Cancelled {
                target,
                origin_surface,
                reason,
            });
        }
    }

    fn acquire_lock(
        &mut self,
        entry: &GrabTargetEntry,
        pointer: Option<[f64; 2]>,
        mode: GrabInputMode,
        candidates: &[SnapCandidate],
        hysteresis: f64,
        events: &mut Vec<GrabEvent>,
    ) {
        let has_origin = candidates.iter().any(|c| c.surface_id == entry.surface_id);
        let initial_snap = pointer
            .and_then(|pt| solve_magnetic_snap(pt, candidates, Some(&entry.surface_id), hysteresis))
            .or_else(|| has_origin.then(|| entry.surface_id.clone()));
        let origin_surface = entry.surface_id.clone();
        let target = entry.target.clone();
        self.phase = GrabPhase::Holding {
            target: target.clone(),
            origin_surface: origin_surface.clone(),
            snapped_surface: initial_snap,
            pointer,
            mode,
        };
        events.push(GrabEvent::Locked {
            target,
            origin_surface,
            mode,
        });
    }

    fn step_hand_acquire(
        &mut self,
        input: &GrabFrameInput,
        cfg: &GrabConfig,
        candidates: &[SnapCandidate],
        targets: &[GrabTargetEntry],
        events: &mut Vec<GrabEvent>,
    ) {
        let Some((pt, true)) = input.hand else {
            return self.reset_idle();
        };
        let Some(entry) = find_target_at(pt, targets, candidates) else {
            return self.reset_idle();
        };
        let required_ms = cfg.pinch_dwell_ms;
        let prev_ms = self
            .pending_pinch
            .as_ref()
            .filter(|(t, s, _)| *t == entry.target && *s == entry.surface_id)
            .map_or(0, |(_, _, ms)| *ms);
        let elapsed_ms = prev_ms.saturating_add(input.dt_ms);
        if elapsed_ms >= required_ms {
            self.pending_pinch = None;
            let mode = GrabInputMode::HandPinch;
            self.acquire_lock(
                entry,
                Some(pt),
                mode,
                candidates,
                cfg.snap_hysteresis,
                events,
            );
            return;
        }
        self.pending_pinch = Some((entry.target.clone(), entry.surface_id.clone(), elapsed_ms));
        let fraction = if required_ms == 0 {
            1.0
        } else {
            (f64::from(elapsed_ms) / f64::from(required_ms)).clamp(0.0, 1.0)
        };
        self.phase = GrabPhase::Acquiring(AcquireProgress {
            target: entry.target.clone(),
            surface_id: entry.surface_id.clone(),
            elapsed_ms,
            required_ms,
            fraction,
        });
    }

    fn step_holding(
        &mut self,
        mode: GrabInputMode,
        input: &GrabFrameInput,
        cfg: &GrabConfig,
        candidates: &[SnapCandidate],
        targets: &[GrabTargetEntry],
        events: &mut Vec<GrabEvent>,
    ) {
        if input.pad.cancel {
            self.cancel_active(events, CancelReason::UserCancelled);
            return;
        }
        match mode {
            GrabInputMode::HandPinch | GrabInputMode::ControllerGyro => {
                self.step_pointer_hold(mode, input, cfg, candidates, events);
            }
            GrabInputMode::ControllerButtons => {
                self.step_button_hold(input, cfg, candidates, targets, events);
            }
        }
    }

    fn step_pointer_hold(
        &mut self,
        mode: GrabInputMode,
        input: &GrabFrameInput,
        cfg: &GrabConfig,
        candidates: &[SnapCandidate],
        events: &mut Vec<GrabEvent>,
    ) {
        let reading = match mode {
            GrabInputMode::HandPinch => input.hand,
            GrabInputMode::ControllerGyro => input.gyro,
            GrabInputMode::ControllerButtons => None,
        };
        let (pt_opt, held) = match reading {
            Some((pt, down)) => (Some(pt), down),
            None => (None, false),
        };
        if let Some(pt) = pt_opt {
            let next_snap = match &self.phase {
                GrabPhase::Holding {
                    snapped_surface, ..
                } => solve_magnetic_snap(
                    pt,
                    candidates,
                    snapped_surface.as_deref(),
                    cfg.snap_hysteresis,
                ),
                _ => None,
            };
            self.update_snap(Some(pt), next_snap, events);
        }
        if !held {
            self.release_holding(mode, events);
        }
    }

    fn update_snap(
        &mut self,
        new_pointer: Option<[f64; 2]>,
        next_snap: Option<String>,
        events: &mut Vec<GrabEvent>,
    ) {
        if let GrabPhase::Holding {
            snapped_surface,
            pointer,
            ..
        } = &mut self.phase
        {
            if let Some(pt) = new_pointer {
                *pointer = Some(pt);
            }
            if *snapped_surface != next_snap {
                let prev = std::mem::replace(snapped_surface, next_snap.clone());
                events.push(GrabEvent::SnapChanged {
                    from: prev,
                    to: next_snap,
                });
            }
        }
    }

    fn step_button_hold(
        &mut self,
        input: &GrabFrameInput,
        cfg: &GrabConfig,
        candidates: &[SnapCandidate],
        targets: &[GrabTargetEntry],
        events: &mut Vec<GrabEvent>,
    ) {
        if input.pad.confirm_drop {
            self.release_holding(GrabInputMode::ControllerButtons, events);
            return;
        }
        if (input.pad.next_item || input.pad.prev_item) && !targets.is_empty() {
            if let Some(entry) = self
                .advance_cycle_index(input.pad.next_item, targets.len())
                .and_then(|idx| targets.get(idx))
            {
                self.cancel_active(events, CancelReason::UserCancelled);
                let mode = GrabInputMode::ControllerButtons;
                self.acquire_lock(entry, None, mode, candidates, cfg.snap_hysteresis, events);
                return;
            }
        }
        if let Some(dir) = input.pad.hop_dir {
            let next_snap = match &self.phase {
                GrabPhase::Holding {
                    origin_surface,
                    snapped_surface,
                    ..
                } => {
                    let anchor = snapped_surface
                        .as_deref()
                        .unwrap_or(origin_surface.as_str());
                    hop_surface_in_direction(anchor, dir, candidates)
                }
                _ => None,
            };
            if next_snap.is_some() {
                self.update_snap(None, next_snap, events);
            }
        }
    }

    fn release_holding(&mut self, mode: GrabInputMode, events: &mut Vec<GrabEvent>) {
        if let GrabPhase::Holding {
            target,
            origin_surface,
            snapped_surface,
            ..
        } = std::mem::replace(&mut self.phase, GrabPhase::Idle)
        {
            if let Some(to_surface) = snapped_surface {
                events.push(GrabEvent::Dropped {
                    target,
                    from_surface: origin_surface,
                    to_surface,
                    mode,
                });
            } else {
                events.push(GrabEvent::Cancelled {
                    target,
                    origin_surface,
                    reason: CancelReason::ReleasedOffWall,
                });
            }
        }
    }

    fn advance_cycle_index(&mut self, forward: bool, len: usize) -> Option<usize> {
        if len == 0 {
            self.cycle_index = None;
            return None;
        }
        let next = match (self.cycle_index, forward) {
            (None, true) => 0,
            (None, false) => len - 1,
            (Some(i), true) => (i + 1) % len,
            (Some(i), false) => (i + len - 1) % len,
        };
        self.cycle_index = Some(next);
        Some(next)
    }
}

const fn mode_allowed(mode: GrabInputMode, cfg: &GrabConfig) -> bool {
    match mode {
        GrabInputMode::HandPinch => cfg.hand_pinch,
        GrabInputMode::ControllerGyro => cfg.controller_gyro,
        GrabInputMode::ControllerButtons => cfg.controller_buttons,
    }
}

fn rect_contains(rect: [f64; 4], pt: [f64; 2], margin: f64) -> bool {
    if !pt[0].is_finite() || !pt[1].is_finite() {
        return false;
    }
    let x0 = rect[0] - margin;
    let y0 = rect[1] - margin;
    let x1 = rect[0] + rect[2].max(0.0) + margin;
    let y1 = rect[1] + rect[3].max(0.0) + margin;
    pt[0] >= x0 && pt[0] <= x1 && pt[1] >= y0 && pt[1] <= y1
}

/// Finds the best grabbable item under `pt` (preferring tighter sub-bounds and closer centres).
#[must_use]
pub fn find_target_at<'a>(
    pt: [f64; 2],
    targets: &'a [GrabTargetEntry],
    candidates: &[SnapCandidate],
) -> Option<&'a GrabTargetEntry> {
    if !pt[0].is_finite() || !pt[1].is_finite() {
        return None;
    }
    let mut best: Option<(f64, f64, &'a GrabTargetEntry)> = None;
    for entry in targets {
        let rect = entry.bounds.or_else(|| {
            candidates
                .iter()
                .find(|c| c.surface_id == entry.surface_id)
                .map(|c| c.rect)
        });
        let Some(r) = rect else {
            continue;
        };
        let margin = if entry.bounds.is_some() {
            TARGET_GRAB_MARGIN
        } else {
            0.015
        };
        if !rect_contains(r, pt, margin) {
            continue;
        }
        let area = r[2].max(0.0) * r[3].max(0.0);
        let cx = r[0] + r[2].max(0.0) * 0.5;
        let cy = r[1] + r[3].max(0.0) * 0.5;
        let dist = (pt[0] - cx).hypot(pt[1] - cy);
        let replace = best
            .as_ref()
            .is_none_or(|(ba, bd, _)| (area, dist) < (*ba, *bd));
        if replace {
            best = Some((area, dist, entry));
        }
    }
    best.map(|(_, _, entry)| entry)
}

fn clean_safe_score(raw: f64) -> f64 {
    if raw.is_finite() {
        raw.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// Scores a single [`SnapCandidate`] for pointer `pt`; returns `None` when outside magnetic range.
#[must_use]
pub fn score_snap_candidate(pt: [f64; 2], candidate: &SnapCandidate) -> Option<f64> {
    let edge = candidate.edge_distance(pt);
    if !edge.is_finite() || edge > MAX_SNAP_EDGE_DISTANCE {
        return None;
    }
    let base = 1.0 - (edge / MAX_SNAP_EDGE_DISTANCE);
    let center_dist = candidate.center_distance(pt);
    Some(base - 0.45 * center_dist + 0.20 * clean_safe_score(candidate.safe_score))
}

/// Solves which surface `pt` magnetically snaps onto, applying `hysteresis` to `current_snap`
/// so borders between neighbouring walls never flicker back and forth.
#[must_use]
pub fn solve_magnetic_snap(
    pt: [f64; 2],
    candidates: &[SnapCandidate],
    current_snap: Option<&str>,
    hysteresis: f64,
) -> Option<String> {
    if !pt[0].is_finite() || !pt[1].is_finite() || candidates.is_empty() {
        return None;
    }
    let margin = if hysteresis.is_finite() {
        hysteresis.clamp(0.0, MAX_SNAP_HYSTERESIS)
    } else {
        DEFAULT_SNAP_HYSTERESIS
    };
    let mut best: Option<(f64, &str)> = None;
    let mut current_score: Option<f64> = None;

    for cand in candidates {
        let Some(score) = score_snap_candidate(pt, cand) else {
            continue;
        };
        if current_snap.is_some_and(|cur| cur == cand.surface_id) {
            current_score = Some(score);
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, cand.surface_id.as_str()));
        }
    }

    let (best_score, best_id) = best?;
    if let (Some(cur_id), Some(cur_s)) = (current_snap, current_score) {
        if cur_id != best_id && best_score <= cur_s + margin {
            return Some(cur_id.to_string());
        }
    }
    Some(best_id.to_string())
}

/// Picks the neighbouring mapped surface in directional vector `dir` (`[dx, dy]`) from `current_id`.
#[must_use]
pub fn hop_surface_in_direction(
    current_id: &str,
    dir: [f64; 2],
    candidates: &[SnapCandidate],
) -> Option<String> {
    let mag = dir[0].hypot(dir[1]);
    if !mag.is_finite() || mag <= 1e-6 || candidates.len() < 2 {
        return None;
    }
    let ux = dir[0] / mag;
    let uy = dir[1] / mag;
    let origin = candidates
        .iter()
        .find(|c| c.surface_id == current_id)
        .map_or([0.5, 0.5], SnapCandidate::center);

    let mut best: Option<(f64, &str)> = None;
    for cand in candidates {
        if cand.surface_id == current_id {
            continue;
        }
        let c = cand.center();
        let dx = c[0] - origin[0];
        let dy = c[1] - origin[1];
        let dist = dx.hypot(dy);
        if dist <= 1e-6 {
            continue;
        }
        let dot = (dx * ux + dy * uy) / dist;
        if dot <= 0.25 {
            continue;
        }
        let cost = dist / (dot * dot) - clean_safe_score(cand.safe_score) * 0.05;
        if best.is_none_or(|(bc, _)| cost < bc) {
            best = Some((cost, cand.surface_id.as_str()));
        }
    }
    best.map(|(_, id)| id.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "spatial_grab_tests.rs"]
mod tests;
