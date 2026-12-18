//! Pure layout solver, radial stick deadzone, magnetic hit-testing, circular dwell-ring state
//! machine, and deterministic menu animation state.

use super::{
    clean_f32, GamepadButtonId, GyroMenuAnchor, InputModality, MenuTargetKind,
    SpatialMenuAnimation, SpatialMenuBindings, SpatialMenuConfig, WallButton,
    DEFAULT_AUTO_DISMISS_SECS, DEFAULT_HAND_DWELL_MS, DEFAULT_HAND_GRACE_MS,
    DESTRUCTIVE_DWELL_MULTIPLIER, MIN_HAND_TILE_WIDTH, POST_CLICK_COOLDOWN_MS, WALL_EDGE_MARGIN,
};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Semantic action represented by a menu slice or tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuActionKind {
    /// Snooze a Memory Pin timer by 15 minutes.
    SnoozePin15m,
    /// Enter grab-and-move mode for this item.
    MoveGrab,
    /// Toggle or assign a wake zone on a Memory Pin.
    TogglePinWakeZone,
    /// Mark a Memory Pin done / dismiss it (destructive, uses `1.5x` dwell hold).
    DismissPin,
    /// Pin or unpin a Follower slot in place.
    ToggleFollowerPin,
    /// Move a Follower or Ambient piece onto the next mapped surface.
    NextSurface,
    /// Show or hide an Ambient piece.
    TogglePieceVisibility,
    /// Save the current wall layout as a room atmosphere snapshot.
    SaveAtmosphere,
    /// Fire a Wall Button's configured automation action.
    TriggerWallButton,
    /// Drop a new quick template Memory Pin at this wall spot.
    DropQuickPin,
    /// Toggle Evening Wind-Down.
    ToggleWindDown,
    /// Toggle Focus mode.
    ToggleFocus,
    /// Open the `Arrange...` sub-ring for move/pin/hide/remove actions.
    OpenArrange,
    /// Semantic widget or media control action.
    Widget(crate::widget_controls::WidgetActionKind),
    /// Close the contextual menu without mutating anything.
    Back,
}

/// One context-specific menu option shown in the radial/tile menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuActionItem {
    /// Stable action identifier.
    pub id: String,
    /// Full plain-English label.
    pub label: String,
    /// Compact label for narrow radial slices.
    pub short_label: String,
    /// Semantic action kind.
    pub kind: MenuActionKind,
    /// True for destructive actions (`Done / Dismiss`, `Remove`) requiring `1.5x` dwell safety.
    pub destructive: bool,
    /// Optional controller shortcut button shown as a live glyph hint.
    pub hotkey: Option<GamepadButtonId>,
}

fn item(
    id: &str,
    label: &str,
    short: &str,
    kind: MenuActionKind,
    destructive: bool,
    hotkey: Option<GamepadButtonId>,
) -> MenuActionItem {
    MenuActionItem {
        id: id.into(),
        label: label.into(),
        short_label: short.into(),
        kind,
        destructive,
        hotkey,
    }
}

/// Builds the context-aware list of actions for `target`.
#[must_use]
pub fn actions_for_target(target: &MenuTargetKind, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    match target {
        MenuTargetKind::MemoryPin { .. } => memory_pin_actions(b),
        MenuTargetKind::Follower { pinned, .. } => follower_actions(*pinned, b),
        MenuTargetKind::AmbientPiece { visible, .. } => ambient_piece_actions(*visible, b),
        MenuTargetKind::WallButton { .. } => wall_button_actions(b),
        MenuTargetKind::EmptyWall { .. } => empty_wall_actions(b),
    }
}

fn memory_pin_actions(b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    vec![
        item(
            "snooze_15m",
            "Snooze 15m",
            "Snooze",
            MenuActionKind::SnoozePin15m,
            false,
            Some(b.confirm),
        ),
        item(
            "move_grab",
            "Move / Grab",
            "Move",
            MenuActionKind::MoveGrab,
            false,
            Some(b.grab),
        ),
        item(
            "wake_zone",
            "Wake zone",
            "Zone",
            MenuActionKind::TogglePinWakeZone,
            false,
            None,
        ),
        item(
            "dismiss_pin",
            "Done / Dismiss",
            "Dismiss",
            MenuActionKind::DismissPin,
            true,
            None,
        ),
        item(
            "back",
            "Back",
            "Back",
            MenuActionKind::Back,
            false,
            Some(b.cancel),
        ),
    ]
}

fn follower_actions(pinned: bool, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    vec![
        item(
            "toggle_pin",
            if pinned { "Unpin" } else { "Pin here" },
            if pinned { "Unpin" } else { "Pin" },
            MenuActionKind::ToggleFollowerPin,
            false,
            Some(b.confirm),
        ),
        item(
            "move_grab",
            "Grab & Move",
            "Grab",
            MenuActionKind::MoveGrab,
            false,
            Some(b.grab),
        ),
        item(
            "next_surface",
            "Next Surface",
            "Next wall",
            MenuActionKind::NextSurface,
            false,
            Some(b.next_item),
        ),
        item(
            "save_atmosphere",
            "Save Atmosphere",
            "Save",
            MenuActionKind::SaveAtmosphere,
            false,
            None,
        ),
        item(
            "back",
            "Back",
            "Back",
            MenuActionKind::Back,
            false,
            Some(b.cancel),
        ),
    ]
}

fn ambient_piece_actions(visible: bool, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    vec![
        item(
            "move_grab",
            "Grab & Move",
            "Grab",
            MenuActionKind::MoveGrab,
            false,
            Some(b.grab),
        ),
        item(
            "next_surface",
            "Next Surface",
            "Next wall",
            MenuActionKind::NextSurface,
            false,
            Some(b.next_item),
        ),
        item(
            "toggle_vis",
            if visible { "Hide piece" } else { "Show piece" },
            if visible { "Hide" } else { "Show" },
            MenuActionKind::TogglePieceVisibility,
            false,
            None,
        ),
        item(
            "save_atmosphere",
            "Save Atmosphere",
            "Save",
            MenuActionKind::SaveAtmosphere,
            false,
            None,
        ),
        item(
            "back",
            "Back",
            "Back",
            MenuActionKind::Back,
            false,
            Some(b.cancel),
        ),
    ]
}

fn wall_button_actions(b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    vec![
        item(
            "trigger_btn",
            "Press button",
            "Press",
            MenuActionKind::TriggerWallButton,
            false,
            Some(b.confirm),
        ),
        item(
            "move_grab",
            "Move / Grab",
            "Move",
            MenuActionKind::MoveGrab,
            false,
            Some(b.grab),
        ),
        item(
            "toggle_wind_down",
            "Evening wind-down",
            "Wind-down",
            MenuActionKind::ToggleWindDown,
            false,
            None,
        ),
        item(
            "back",
            "Back",
            "Back",
            MenuActionKind::Back,
            false,
            Some(b.cancel),
        ),
    ]
}

fn empty_wall_actions(b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
    vec![
        item(
            "quick_pin",
            "Quick pin note",
            "Quick pin",
            MenuActionKind::DropQuickPin,
            false,
            Some(b.quick_pin),
        ),
        item(
            "toggle_wind_down",
            "Evening wind-down",
            "Wind-down",
            MenuActionKind::ToggleWindDown,
            false,
            None,
        ),
        item(
            "toggle_focus",
            "Toggle Focus",
            "Focus",
            MenuActionKind::ToggleFocus,
            false,
            None,
        ),
        item(
            "save_atmosphere",
            "Save Atmosphere",
            "Save",
            MenuActionKind::SaveAtmosphere,
            false,
            None,
        ),
        item(
            "back",
            "Back",
            "Back",
            MenuActionKind::Back,
            false,
            Some(b.cancel),
        ),
    ]
}

/// Visual layout style chosen for the active [`InputModality`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuLayoutMode {
    /// Compact multi-slice ring with controller button glyph hints.
    GamepadRadial,
    /// Gyro pointer ring (`FollowPointer` with tether, or `AnchoredToItem`).
    GyroFollowMenu,
    /// Oversized (`>= 0.11` wide) spaced curved tiles for webcam hand tracking.
    HandBigButtons,
}

/// Geometric layout of a single menu slice or curved tile in normalised `0..1` space.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuTileLayout {
    /// Zero-based index inside [`MenuLayout::tiles`].
    pub index: usize,
    /// Action bound to this slice or tile.
    pub action: MenuActionItem,
    /// Normalised `[x, y]` centre of the slice/tile (`[0.04..=0.96]`).
    pub center: [f32; 2],
    /// Normalised `[half_w, half_h]` footprint (`half_w >= 0.055` in `HandBigButtons`).
    pub half_size: [f32; 2],
    /// Angle around `menu_center` (radians, `0` = right, `-FRAC_PI_2` = top).
    pub angle_rad: f32,
    /// Angular width of this slice (radians).
    pub arc_span_rad: f32,
    /// True for radial ring slices; false for spaced hand tiles.
    pub is_radial_slice: bool,
}

/// Complete computed geometry for one contextual wall menu frame.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuLayout {
    /// Active layout mode.
    pub mode: MenuLayoutMode,
    /// Normalised `[x, y]` center of the menu ring/cluster (clamped within `[0.04..=0.96]`).
    pub menu_center: [f32; 2],
    /// Normalised `[x, y]` anchor of the selected wall item.
    pub item_anchor: [f32; 2],
    /// Optional `(item_anchor, menu_center)` beam when `FollowPointer` is active.
    pub tether: Option<([f32; 2], [f32; 2])>,
    /// Normalised ring radius.
    pub radius: f32,
    /// True when a wall edge or corner caused clamping or inward arc flipping.
    pub flipped_inward: bool,
    /// Positioned menu slices/tiles.
    pub tiles: Vec<MenuTileLayout>,
}

/// Inputs required to compute a deterministic [`MenuLayout`].
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutInput<'a> {
    /// Target item or empty wall spot.
    pub target: &'a MenuTargetKind,
    /// Active input modality.
    pub modality: InputModality,
    /// User spatial menu configuration.
    pub config: &'a SpatialMenuConfig,
    /// Current pointer coordinates in `[0..1]`, if using Hand or `GyroPointer`.
    pub pointer_pos: Option<[f32; 2]>,
    /// Previous frame's menu center for smooth `FollowPointer` gliding.
    pub prev_menu_center: Option<[f32; 2]>,
    /// Smoothing factor (`0.0..=1.0`, e.g. `0.35`) used by `FollowPointer`.
    pub follow_lerp: f32,
}

fn clamp_anchor(pt: [f32; 2], pad: f32) -> ([f32; 2], bool) {
    let min_v = pad.clamp(WALL_EDGE_MARGIN, 0.45);
    let raw_x = if pt[0].is_finite() { pt[0] } else { 0.5 };
    let raw_y = if pt[1].is_finite() { pt[1] } else { 0.5 };
    let cx = raw_x.clamp(min_v, 1.0 - min_v);
    let cy = raw_y.clamp(min_v, 1.0 - min_v);
    (
        [cx, cy],
        (cx - raw_x).abs() > 1e-5 || (cy - raw_y).abs() > 1e-5,
    )
}

/// Computes the modality-adapted menu layout with wall-edge clamping and inward arc flipping.
#[must_use]
pub fn compute_menu_layout(input: &LayoutInput<'_>) -> MenuLayout {
    let cfg = input.config.sanitised();
    let actions = actions_for_target(input.target, &cfg.bindings);
    compute_menu_layout_for_actions(input, actions)
}

/// Computes the modality-adapted menu layout using an explicit semantic action slice list.
#[must_use]
pub fn compute_menu_layout_for_actions(
    input: &LayoutInput<'_>,
    actions: Vec<MenuActionItem>,
) -> MenuLayout {
    let cfg = input.config.sanitised();
    let scale = cfg.button_scale;
    let item_anchor = clamp_anchor(input.target.anchor(), WALL_EDGE_MARGIN).0;
    let arc_span = TAU / actions.len().max(1) as f32;
    let mode = match input.modality {
        InputModality::Controller => MenuLayoutMode::GamepadRadial,
        InputModality::GyroPointer => MenuLayoutMode::GyroFollowMenu,
        InputModality::Hand => MenuLayoutMode::HandBigButtons,
    };
    let (radius, half_size, desired_center, has_tether, is_radial) = match mode {
        MenuLayoutMode::GamepadRadial => (
            (0.14 * scale).clamp(0.10, 0.24),
            [(0.062 * scale).clamp(0.045, 0.11), 0.042 * scale],
            item_anchor,
            false,
            true,
        ),
        MenuLayoutMode::GyroFollowMenu => {
            let (desired, tether) = match cfg.gyro_anchor {
                GyroMenuAnchor::FollowPointer => {
                    let aim = input.pointer_pos.unwrap_or(item_anchor);
                    let prev = input.prev_menu_center.unwrap_or(item_anchor);
                    let alpha = clean_f32(input.follow_lerp, 0.05, 1.0, 0.30);
                    (
                        [
                            prev[0] + (aim[0] - prev[0]) * alpha,
                            prev[1] + (aim[1] - prev[1]) * alpha,
                        ],
                        true,
                    )
                }
                GyroMenuAnchor::AnchoredToItem => (item_anchor, false),
            };
            (
                (0.145 * scale).clamp(0.11, 0.25),
                [(0.064 * scale).clamp(0.045, 0.11), 0.044 * scale],
                desired,
                tether,
                true,
            )
        }
        MenuLayoutMode::HandBigButtons => (
            (0.19 * scale).clamp(0.16, 0.28),
            [
                (MIN_HAND_TILE_WIDTH.max(0.125) * scale).max(0.125) * 0.5,
                (0.088 * scale).max(0.076) * 0.5,
            ],
            item_anchor,
            false,
            false,
        ),
    };
    let (menu_center, flipped_inward) = clamp_anchor(
        desired_center,
        WALL_EDGE_MARGIN + radius + half_size[0].max(half_size[1]),
    );
    let start_angle = if mode == MenuLayoutMode::GamepadRadial || !flipped_inward {
        -FRAC_PI_2
    } else {
        let (dx, dy) = (0.5 - item_anchor[0], 0.5 - item_anchor[1]);
        if dx.hypot(dy) < 0.02 {
            (0.5 - menu_center[1]).atan2(0.5 - menu_center[0])
        } else {
            dy.atan2(dx)
        }
    };
    let min_x = WALL_EDGE_MARGIN + half_size[0].min(0.12);
    let min_y = WALL_EDGE_MARGIN + half_size[1].min(0.12);
    let n = actions.len().max(1);
    let tiles = actions
        .into_iter()
        .enumerate()
        .map(|(i, action)| {
            let angle = start_angle + (i as f32) * (TAU / n as f32);
            MenuTileLayout {
                index: i,
                action,
                half_size,
                angle_rad: angle,
                arc_span_rad: arc_span,
                is_radial_slice: is_radial,
                center: [
                    (menu_center[0] + radius * angle.cos()).clamp(min_x, 1.0 - min_x),
                    (menu_center[1] + radius * angle.sin()).clamp(min_y, 1.0 - min_y),
                ],
            }
        })
        .collect();
    MenuLayout {
        mode,
        menu_center,
        item_anchor,
        tether: has_tether.then_some((item_anchor, menu_center)),
        radius,
        flipped_inward,
        tiles,
    }
}

/// Converts raw gamepad stick `(left_x, left_y)` (`+y` up) into screen/canvas direction (`+y` down).
#[must_use]
pub const fn gamepad_stick_to_screen(lx: f32, ly: f32) -> [f32; 2] {
    [lx, -ly]
}

/// Selects a radial slice index from a stick vector in screen space (`+y` down) with deadzone
/// and angular magnetic stickiness (`~0.18 rad`) around `current`.
#[must_use]
pub fn select_radial_slice_stick(
    stick_screen: [f32; 2],
    deadzone: f32,
    slice_count: usize,
    current: Option<usize>,
) -> Option<usize> {
    if slice_count == 0
        || !stick_screen[0].is_finite()
        || !stick_screen[1].is_finite()
        || !deadzone.is_finite()
    {
        return None;
    }
    if stick_screen[0].hypot(stick_screen[1]) < deadzone.clamp(0.05, 0.85) {
        return None;
    }
    select_angle_with_stickiness(
        stick_screen[1].atan2(stick_screen[0]),
        -FRAC_PI_2,
        slice_count,
        current,
        0.18,
    )
}

fn angular_distance(a: f32, b: f32) -> f32 {
    let diff = (a - b).rem_euclid(TAU);
    if diff > PI {
        TAU - diff
    } else {
        diff
    }
}

fn select_angle_with_stickiness(
    angle: f32,
    start_angle: f32,
    slice_count: usize,
    current: Option<usize>,
    sticky_rad: f32,
) -> Option<usize> {
    if slice_count == 0 {
        return None;
    }
    let step = TAU / slice_count as f32;
    if let Some(cur) = current.filter(|&c| c < slice_count) {
        if angular_distance(angle, start_angle + cur as f32 * step)
            <= step * 0.5 + sticky_rad.max(0.0)
        {
            return Some(cur);
        }
    }
    (0..slice_count).min_by(|&a, &b| {
        angular_distance(angle, start_angle + a as f32 * step)
            .total_cmp(&angular_distance(angle, start_angle + b as f32 * step))
    })
}

/// Hit-tests `pointer` (`0..=1`) against [`MenuLayout::tiles`] with magnetic anti-tremor stickiness.
#[must_use]
pub fn hit_test_menu_layout(
    layout: &MenuLayout,
    pointer: [f32; 2],
    current_hover: Option<usize>,
) -> Option<usize> {
    if layout.tiles.is_empty() || !pointer[0].is_finite() || !pointer[1].is_finite() {
        return None;
    }
    let in_tile = |t: &MenuTileLayout, m: f32| {
        (pointer[0] - t.center[0]).abs() <= t.half_size[0] + m
            && (pointer[1] - t.center[1]).abs() <= t.half_size[1] + m
    };
    if let Some(cur) = current_hover.and_then(|i| layout.tiles.get(i)) {
        let m = if layout.mode == MenuLayoutMode::HandBigButtons {
            0.014
        } else {
            0.012
        };
        if in_tile(cur, m) {
            return Some(cur.index);
        }
    }
    if let Some(hit) = layout.tiles.iter().find(|t| in_tile(t, 0.0)) {
        return Some(hit.index);
    }
    if layout.mode == MenuLayoutMode::HandBigButtons {
        return None;
    }
    let (dx, dy) = (
        pointer[0] - layout.menu_center[0],
        pointer[1] - layout.menu_center[1],
    );
    let dist = dx.hypot(dy);
    if dist < layout.radius * 0.25 || dist > layout.radius * 1.95 {
        return None;
    }
    select_angle_with_stickiness(
        dy.atan2(dx),
        layout.tiles[0].angle_rad,
        layout.tiles.len(),
        current_hover,
        0.16,
    )
}

/// Unified hit-test across interactive [`WallButton`]s mapped onto `[x, y, w, h]` surface rects.
#[must_use]
pub fn hit_test_wall_buttons(
    buttons: &[WallButton],
    surface_rects: &[(String, [f32; 4])],
    pointer: [f32; 2],
    hit_radius: f32,
) -> Option<usize> {
    if !pointer[0].is_finite() || !pointer[1].is_finite() {
        return None;
    }
    let radius = hit_radius.clamp(0.03, 0.20);
    let mut best: Option<(usize, f32)> = None;
    for (idx, btn) in buttons.iter().enumerate() {
        if !btn.enabled {
            continue;
        }
        let rect = surface_rects
            .iter()
            .find(|(sid, _)| sid == &btn.surface_id)
            .map_or([0.0, 0.0, 1.0, 1.0], |(_, r)| *r);
        let bx = rect[0] + btn.anchor[0].clamp(0.0, 1.0) * rect[2].max(0.01);
        let by = rect[1] + btn.anchor[1].clamp(0.0, 1.0) * rect[3].max(0.01);
        let dist = (pointer[0] - bx).hypot(pointer[1] - by);
        if dist <= radius && best.is_none_or(|(_, d)| dist < d) {
            best = Some((idx, dist));
        }
    }
    best.map(|(i, _)| i)
}

/// Identifies which pointing device currently owns the dwell/menu lock so dual inputs do not fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputOwner {
    /// Active modality.
    pub modality: InputModality,
    /// Device or player seat index (`0` for primary hand/pad/laser).
    pub device_id: u8,
}

/// Timing parameters for [`DwellTimer`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DwellConfig {
    /// Base hover dwell fill duration in milliseconds.
    pub dwell_ms: u32,
    /// Frame-drop jitter grace period in milliseconds (`150` by default).
    pub grace_ms: u32,
    /// Post-click cooldown in milliseconds (`500` by default).
    pub cooldown_ms: u32,
    /// Seconds with no hand in view before auto-dismiss (`2.5` by default).
    pub auto_dismiss_secs: f32,
    /// Multiplier for destructive actions (`1.5` by default).
    pub destructive_multiplier: f32,
}

impl Default for DwellConfig {
    fn default() -> Self {
        Self {
            dwell_ms: DEFAULT_HAND_DWELL_MS,
            grace_ms: DEFAULT_HAND_GRACE_MS,
            cooldown_ms: POST_CLICK_COOLDOWN_MS,
            auto_dismiss_secs: DEFAULT_AUTO_DISMISS_SECS,
            destructive_multiplier: DESTRUCTIVE_DWELL_MULTIPLIER,
        }
    }
}

/// Per-frame input fed into [`DwellTimer::step`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DwellStepInput {
    /// Elapsed milliseconds since previous step.
    pub dt_ms: u32,
    /// Index of currently hovered item/tile (`None` if pointer left or frame dropped).
    pub hovered_index: Option<usize>,
    /// True when the hovered item is destructive (`1.5x` dwell safety).
    pub hovered_destructive: bool,
    /// True when pinch/fist/trigger/button requests immediate confirm on `hovered_index`.
    pub instant_confirm: bool,
    /// True while the pointing hand/device is present in view.
    pub hand_present: bool,
    /// Optional input owner claiming this frame.
    pub owner: Option<InputOwner>,
}

/// Output produced by [`DwellTimer::step`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DwellStepOutput {
    /// Index currently showing dwell progress (`Some` during hover or grace decay).
    pub active_index: Option<usize>,
    /// Normalised circular fill progress (`0.0..=1.0`).
    pub progress: f32,
    /// True when the active target uses the destructive `1.5x` safety multiplier.
    pub destructive: bool,
    /// Index fired on this frame (`Some` at most once per click/dwell completion).
    pub triggered_index: Option<usize>,
    /// Remaining post-click cooldown in milliseconds.
    pub cooldown_remaining_ms: u32,
    /// True once `hand_present == false` exceeded `auto_dismiss_secs`.
    pub auto_dismissed: bool,
    /// True while holding/decaying through the frame-drop jitter grace period.
    pub in_grace: bool,
}

/// Unified dwell-ring state machine with jitter grace, destructive safety, anti-double-click
/// cooldown, away auto-dismiss, and dual-input owner lock.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DwellTimer {
    owner: Option<InputOwner>,
    target_index: Option<usize>,
    elapsed_ms: f32,
    grace_remaining_ms: f32,
    cooldown_ms: f32,
    away_secs: f32,
    destructive: bool,
}

impl DwellTimer {
    /// Creates an idle [`DwellTimer`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all active dwell, grace, and away timers (preserves post-click cooldown if active).
    pub fn clear_hover(&mut self) {
        self.owner = None;
        self.target_index = None;
        self.elapsed_ms = 0.0;
        self.grace_remaining_ms = 0.0;
        self.destructive = false;
    }

    /// Current locked input owner, if any.
    #[must_use]
    pub const fn owner(&self) -> Option<InputOwner> {
        self.owner
    }

    /// Advances the dwell state machine by `input.dt_ms`.
    pub fn step(&mut self, input: DwellStepInput, cfg: &DwellConfig) -> DwellStepOutput {
        let dt = input.dt_ms.min(1000) as f32;
        if self.cooldown_ms > 0.0 {
            self.cooldown_ms = (self.cooldown_ms - dt).max(0.0);
        }
        self.away_secs = if input.hand_present {
            0.0
        } else {
            self.away_secs + dt / 1000.0
        };
        let auto_dismissed =
            !input.hand_present && self.away_secs >= cfg.auto_dismiss_secs.max(0.2);

        if let (Some(locked), Some(incoming)) = (self.owner, input.owner) {
            if locked != incoming && (self.target_index.is_some() || self.cooldown_ms > 0.0) {
                let req = Self::required_ms(cfg, self.destructive);
                return DwellStepOutput {
                    active_index: self.target_index,
                    progress: (self.elapsed_ms / req).clamp(0.0, 1.0),
                    destructive: self.destructive,
                    triggered_index: None,
                    cooldown_remaining_ms: self.cooldown_ms.round() as u32,
                    auto_dismissed,
                    in_grace: self.grace_remaining_ms > 0.0,
                };
            }
        }
        if self.cooldown_ms > 0.0 {
            return DwellStepOutput {
                cooldown_remaining_ms: self.cooldown_ms.round() as u32,
                auto_dismissed,
                ..Default::default()
            };
        }
        let (mut triggered_index, mut in_grace) = (None, false);
        if let Some(idx) = input.hovered_index {
            if self.owner.is_none() {
                self.owner = input.owner;
            }
            if self.target_index != Some(idx) {
                self.target_index = Some(idx);
                self.elapsed_ms = 0.0;
            }
            self.destructive = input.hovered_destructive;
            self.grace_remaining_ms = cfg.grace_ms as f32;
            self.elapsed_ms += dt;
            if input.instant_confirm || self.elapsed_ms >= Self::required_ms(cfg, self.destructive)
            {
                triggered_index = Some(idx);
                self.elapsed_ms = 0.0;
                self.grace_remaining_ms = 0.0;
                self.target_index = None;
                self.destructive = false;
                self.cooldown_ms = cfg.cooldown_ms as f32;
            }
        } else if self.target_index.is_some() {
            in_grace = true;
            if self.grace_remaining_ms > 0.0 {
                self.grace_remaining_ms = (self.grace_remaining_ms - dt).max(0.0);
            } else {
                self.elapsed_ms = (self.elapsed_ms - dt * 1.5).max(0.0);
                if self.elapsed_ms <= 0.0 {
                    self.clear_hover();
                    in_grace = false;
                }
            }
        } else {
            self.owner = None;
        }
        let req = Self::required_ms(cfg, self.destructive);
        DwellStepOutput {
            active_index: self.target_index,
            progress: if self.target_index.is_some() {
                (self.elapsed_ms / req).clamp(0.0, 1.0)
            } else {
                0.0
            },
            destructive: self.destructive,
            triggered_index,
            cooldown_remaining_ms: self.cooldown_ms.round() as u32,
            auto_dismissed,
            in_grace,
        }
    }

    fn required_ms(cfg: &DwellConfig, destructive: bool) -> f32 {
        let base = cfg.dwell_ms.max(1) as f32;
        if destructive {
            base * cfg.destructive_multiplier.max(1.0)
        } else {
            base
        }
    }
}

/// Deterministic animation state for contextual menus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuAnimState {
    /// Whether the menu is currently opening/visible (`true`) or closing (`false`).
    pub open: bool,
    /// Cumulative animation clock in seconds.
    pub t: f32,
    /// Normalised open progress (`0.0..=1.0`).
    pub open_progress: f32,
    /// Active hover scale (`1.0..=1.18`).
    pub hover_scale: f32,
    /// Decaying click ripple (`0.0..=1.0`).
    pub click_ripple: f32,
    /// Rotating highlight arc angle in radians (used by `OrbitSlide`).
    pub orbit_angle: f32,
    /// Effective animation after Reduced Motion / Evening Wind-Down fallback.
    pub effective_animation: SpatialMenuAnimation,
}

impl Default for MenuAnimState {
    fn default() -> Self {
        Self {
            open: false,
            t: 0.0,
            open_progress: 0.0,
            hover_scale: 1.0,
            click_ripple: 0.0,
            orbit_angle: -FRAC_PI_2,
            effective_animation: SpatialMenuAnimation::Bloom,
        }
    }
}

/// Per-frame inputs for advancing [`MenuAnimState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuAnimInput {
    /// Configured opening animation preset.
    pub style: SpatialMenuAnimation,
    /// Force `FadeCalm` (for Reduced Motion or Evening Wind-Down calm mode).
    pub calm: bool,
    /// Whether any menu slice or tile is currently hovered.
    pub hovered: bool,
    /// Whether a click/select impulse just fired this frame.
    pub clicked: bool,
}

impl MenuAnimState {
    /// Advances deterministic animation state by `dt` seconds, falling back to `FadeCalm`
    /// when `input.calm` (Reduced Motion or Evening Wind-Down) is active.
    pub fn advance(&mut self, dt: f32, input: MenuAnimInput) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        self.t += dt;
        self.effective_animation = if input.calm {
            SpatialMenuAnimation::FadeCalm
        } else {
            input.style
        };
        let target_open = if self.open { 1.0 } else { 0.0 };
        let open_rate = match self.effective_animation {
            SpatialMenuAnimation::PopSnap => 9.0,
            SpatialMenuAnimation::Bloom => 5.5,
            SpatialMenuAnimation::OrbitSlide => 6.0,
            SpatialMenuAnimation::FadeCalm => 4.0,
        };
        self.open_progress += (target_open - self.open_progress) * (dt * open_rate).clamp(0.0, 1.0);
        if (target_open - self.open_progress).abs() < 0.002 {
            self.open_progress = target_open;
        }
        if self.effective_animation == SpatialMenuAnimation::FadeCalm {
            self.hover_scale = 1.0;
            self.click_ripple = 0.0;
            return;
        }
        let target_hover = match (input.hovered, self.effective_animation) {
            (true, SpatialMenuAnimation::PopSnap) => 1.14,
            (true, _) => 1.08,
            (false, _) => 1.0,
        };
        self.hover_scale += (target_hover - self.hover_scale) * (dt * 12.0).clamp(0.0, 1.0);
        self.click_ripple = if input.clicked {
            1.0
        } else {
            (self.click_ripple - dt * 2.8).max(0.0)
        };
        if self.effective_animation == SpatialMenuAnimation::OrbitSlide {
            self.orbit_angle = (self.orbit_angle + dt * 1.6).rem_euclid(TAU);
        }
    }

    /// Per-tile staggered reveal factor (`0.0..=1.0`) for [`SpatialMenuAnimation::Bloom`].
    #[must_use]
    pub fn tile_reveal(&self, index: usize, total: usize) -> f32 {
        if self.effective_animation != SpatialMenuAnimation::Bloom || total <= 1 {
            return self.open_progress.clamp(0.0, 1.0);
        }
        let stagger = 0.35 * (index as f32 / (total - 1) as f32);
        ((self.open_progress - stagger) / (1.0 - stagger)).clamp(0.0, 1.0)
    }

    /// Scale multiplier including `PopSnap` overshoot curve.
    #[must_use]
    pub fn tile_scale(&self, is_hovered: bool) -> f32 {
        let base = match self.effective_animation {
            SpatialMenuAnimation::PopSnap => {
                let p = self.open_progress.clamp(0.0, 1.0);
                p + 0.14 * (p * PI).sin()
            }
            SpatialMenuAnimation::FadeCalm => 1.0,
            SpatialMenuAnimation::Bloom | SpatialMenuAnimation::OrbitSlide => {
                0.85 + 0.15 * self.open_progress.clamp(0.0, 1.0)
            }
        };
        if is_hovered {
            base * self.hover_scale
        } else {
            base
        }
    }
}
