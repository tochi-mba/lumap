//! Declarative semantic widget & media control deck (`WidgetControlDeck`),
//! modality-specific action mapping, customizable per-widget control preferences,
//! phone JSON DTOs, and calm 1.5 s on-wall transport HUD state.

#[path = "widget_controls_deck.rs"]
mod deck;

use crate::project::{Project, SourceKind, WidgetKind};
use crate::spatial_menu::{
    GamepadButtonId, MenuActionItem, MenuActionKind, MenuTargetKind, SpatialMenuBindings,
};
pub use deck::{deck_for_item, deck_for_kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Duration (seconds) the calm on-wall transport HUD pill remains visible.
pub const WALL_HUD_DURATION_SECS: f32 = 1.5;
/// Maximum primary action slices placed around the radial ring before `Arrange...`.
pub const MAX_RADIAL_PRIMARY_SLICES: usize = 6;
/// `Project::extra` key storing customized per-widget control ordering.
pub const WIDGET_CONTROL_PREFS_EXTRA_KEY: &str = "widget_control_prefs";

/// Semantic widget or piece category driving tailored control decks.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum WidgetControlKind {
    /// Video / sequence playback piece.
    Video,
    /// Now Playing audio visualization widget.
    NowPlaying,
    /// Analog or digital clock with horology chimes.
    Clock,
    /// Countdown or Pomodoro timer widget.
    TimerPomodoro,
    /// Photo frame or slideshow piece.
    PhotoFrame,
    /// Shared message board, todo list, or quote widget.
    MessageBoard,
    /// Local weather, agenda, moon/sun, habit grid, or status tiles.
    WeatherCalendar,
    /// Cast or pinned web link viewer.
    WebLink,
    /// Wall-anchored spatial memory pin.
    MemoryPin,
    /// Interactive wall action button.
    WallButton,
    /// AI Companion screen / follower slot.
    Companion,
    /// Fallback generic ambient piece or visual look.
    #[default]
    GenericPiece,
}

impl WidgetControlKind {
    /// Canonical list of all semantic widget control categories.
    pub const ALL: [Self; 12] = [
        Self::Video,
        Self::NowPlaying,
        Self::Clock,
        Self::TimerPomodoro,
        Self::PhotoFrame,
        Self::MessageBoard,
        Self::WeatherCalendar,
        Self::WebLink,
        Self::MemoryPin,
        Self::WallButton,
        Self::Companion,
        Self::GenericPiece,
    ];

    /// Human-readable category label.
    #[must_use]
    pub fn label(self) -> &'static str {
        let s = "Video|Now Playing|Clock|Timer & Pomodoro|Photo Frame|Message Board|Weather & Calendar|Web Link|Memory Pin|Wall Button|Companion|Ambient Piece";
        s.split('|').nth(self as usize).unwrap_or("Ambient Piece")
    }

    /// Maps a `WidgetKind` to its semantic control deck category.
    #[must_use]
    pub const fn from_widget_kind(kind: WidgetKind) -> Self {
        match kind {
            WidgetKind::TimerPomodoro | WidgetKind::Countdown => Self::TimerPomodoro,
            WidgetKind::PhotoFrame => Self::PhotoFrame,
            WidgetKind::MessageBoard | WidgetKind::TodoList | WidgetKind::QuoteOfDay => {
                Self::MessageBoard
            }
            WidgetKind::WeatherLocal
            | WidgetKind::DayAgenda
            | WidgetKind::MoonSun
            | WidgetKind::HabitGrid
            | WidgetKind::StatusTiles => Self::WeatherCalendar,
            _ => Self::GenericPiece,
        }
    }

    /// Maps a `SourceKind` to its semantic control deck category.
    #[must_use]
    pub const fn from_source_kind(kind: &SourceKind) -> Self {
        match kind {
            SourceKind::Video { .. } | SourceKind::Sequence { .. } => Self::Video,
            SourceKind::NowPlaying(_) => Self::NowPlaying,
            SourceKind::Clock { .. } => Self::Clock,
            SourceKind::Image { .. } => Self::PhotoFrame,
            SourceKind::Widget(w) => Self::from_widget_kind(w.kind),
            _ => Self::GenericPiece,
        }
    }
}

/// Typed semantic action executed on a widget, media source, or room item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "action", content = "arg", rename_all = "snake_case")]
pub enum WidgetActionKind {
    /// Toggle play/pause on media or slideshow.
    TogglePlayPause,
    /// Seek media relative to the current timestamp (seconds).
    SeekRelative(i32),
    /// Jump to previous track or photo slide.
    PrevTrackOrSlide,
    /// Jump to next track or photo slide.
    NextTrackOrSlide,
    /// Adjust volume by a relative percentage delta.
    VolumeDelta(i8),
    /// Set volume explicitly (`0..=100`).
    SetVolume(u8),
    /// Mute or unmute audio output.
    ToggleMute,
    /// Toggle seamless media loop playback.
    ToggleLoop,
    /// Start or pause a timer widget.
    TimerStartPause,
    /// Extend a running timer by `minutes`.
    TimerAddMinutes(u16),
    /// Reset the timer counter.
    TimerReset,
    /// Mute or unmute horology chimes on this piece.
    ChimeMuteToggle,
    /// Cycle through the available clock audio presets.
    CycleAudioPreset,
    /// Ring a test chime localized on this piece's wall.
    TestChimeOnWall,
    /// Toggle 12-hour vs 24-hour clock format.
    ToggleClock24h,
    /// Cycle photo frame fit or slide interval.
    PhotoFitToggle,
    /// Open inline editing for a message board.
    QuickEditText,
    /// Clear message board text.
    ClearBoard,
    /// Refresh weather or agenda data.
    RefreshData,
    /// Toggle compact vs detailed widget layout.
    ToggleCompactDetailed,
    /// Reload cast or linked content.
    ReloadContent,
    /// Scroll a scrollable link or feed.
    ScrollStep(i8),
    /// Zoom linked content in or out.
    ZoomDelta(i8),
    /// Trigger an interactive wall action button.
    TriggerWallButton,
    /// Snooze a memory pin reminder by 15 minutes.
    SnoozePin15m,
    /// Toggle wake-zone gating on a memory pin.
    TogglePinWakeZone,
    /// Save the current room layout as an Atmosphere.
    SaveAtmosphere,
    /// Drop a quick memory pin at the aimed surface point.
    DropQuickPin,
    /// Toggle Evening Wind-Down mode.
    ToggleWindDown,
    /// Toggle Focus / Do Not Disturb mode.
    ToggleFocus,
    /// Enter Grab & Move mode for repositioning the item.
    GrabMove,
    /// Move the item onto the next mapped surface.
    MoveToWall,
    /// Toggle pinning on a surface.
    PinToggle,
    /// Show or hide the item on the wall.
    ShowHide,
    /// Remove the item from the ambient room.
    Remove,
    /// Open the spatial menu's secondary Arrange ring.
    OpenArrange,
    /// Return to the primary spatial menu ring.
    Back,
}

impl WidgetActionKind {
    pub(crate) fn meta(self) -> (String, &'static str) {
        let (id, ic) = match self {
            Self::SeekRelative(v) => {
                return (
                    format!("seek_{v}"),
                    if v < 0 { "seek_back" } else { "seek_fwd" },
                )
            }
            Self::VolumeDelta(v) => {
                return (
                    format!("vol_{v}"),
                    if v < 0 { "vol_down" } else { "vol_up" },
                )
            }
            Self::SetVolume(v) => return (format!("set_vol_{v}"), "vol_up"),
            Self::TimerAddMinutes(m) => return (format!("timer_add_{m}m"), "plus5"),
            Self::ScrollStep(v) => {
                return (format!("scroll_{v}"), if v < 0 { "up" } else { "down" })
            }
            Self::ZoomDelta(v) => {
                return (
                    format!("zoom_{v}"),
                    if v < 0 { "zoom_out" } else { "zoom_in" },
                )
            }
            Self::TogglePlayPause => ("toggle_play_pause", "play"),
            Self::PrevTrackOrSlide => ("prev_track", "prev"),
            Self::NextTrackOrSlide => ("next_track", "next"),
            Self::ToggleMute => ("toggle_mute", "mute"),
            Self::ToggleLoop => ("toggle_loop", "loop"),
            Self::TimerStartPause => ("timer_start_pause", "play"),
            Self::TimerReset => ("timer_reset", "reset"),
            Self::ChimeMuteToggle => ("chime_mute", "chime_mute"),
            Self::CycleAudioPreset => ("cycle_audio_preset", "preset"),
            Self::TestChimeOnWall => ("test_chime", "bell"),
            Self::ToggleClock24h => ("toggle_24h", "clock"),
            Self::PhotoFitToggle => ("photo_fit", "fit"),
            Self::QuickEditText => ("quick_edit", "edit"),
            Self::ClearBoard => ("clear_board", "clear"),
            Self::RefreshData => ("refresh_data", "refresh"),
            Self::ToggleCompactDetailed => ("toggle_compact", "layout"),
            Self::ReloadContent => ("reload_content", "refresh"),
            Self::TriggerWallButton => ("trigger_wall_button", "press"),
            Self::SnoozePin15m => ("snooze_15m", "snooze"),
            Self::TogglePinWakeZone => ("toggle_wake_zone", "zone"),
            Self::SaveAtmosphere => ("save_atmosphere", "save"),
            Self::DropQuickPin => ("drop_quick_pin", "pin"),
            Self::ToggleWindDown => ("toggle_wind_down", "moon"),
            Self::ToggleFocus => ("toggle_focus", "focus"),
            Self::GrabMove => ("grab_move", "grab"),
            Self::MoveToWall => ("move_to_wall", "wall"),
            Self::PinToggle => ("pin_toggle", "pin"),
            Self::ShowHide => ("show_hide", "eye"),
            Self::Remove => ("remove", "trash"),
            Self::OpenArrange => ("open_arrange", "arrange"),
            Self::Back => ("back", "arrange"),
        };
        (id.to_string(), ic)
    }

    /// Stable action identifier used in user preference ordering and Phone Remote messages.
    #[must_use]
    pub fn stable_id(self) -> String {
        self.meta().0
    }

    /// Parses a wire `stable_id` string (from Phone Remote / JSON) back into a typed action.
    #[must_use]
    pub fn from_stable_id(raw: &str) -> Option<Self> {
        let s = raw.trim().to_ascii_lowercase();
        if let Some(n) = s.strip_prefix("seek_").and_then(|v| v.parse::<i32>().ok()) {
            return Some(Self::SeekRelative(n));
        }
        if let Some(n) = s.strip_prefix("vol_").and_then(|v| v.parse::<i8>().ok()) {
            return Some(Self::VolumeDelta(n));
        }
        if let Some(n) = s
            .strip_prefix("set_vol_")
            .and_then(|v| v.parse::<u8>().ok())
        {
            return Some(Self::SetVolume(n.min(100)));
        }
        if let Some(n) = s
            .strip_prefix("timer_add_")
            .and_then(|v| v.strip_suffix('m'))
            .and_then(|v| v.parse::<u16>().ok())
        {
            return Some(Self::TimerAddMinutes(n));
        }
        if let Some(n) = s.strip_prefix("scroll_").and_then(|v| v.parse::<i8>().ok()) {
            return Some(Self::ScrollStep(n));
        }
        if let Some(n) = s.strip_prefix("zoom_").and_then(|v| v.parse::<i8>().ok()) {
            return Some(Self::ZoomDelta(n));
        }
        Some(match s.as_str() {
            "toggle_play_pause" => Self::TogglePlayPause,
            "prev_track" => Self::PrevTrackOrSlide,
            "next_track" => Self::NextTrackOrSlide,
            "toggle_mute" => Self::ToggleMute,
            "toggle_loop" => Self::ToggleLoop,
            "timer_start_pause" => Self::TimerStartPause,
            "timer_reset" => Self::TimerReset,
            "chime_mute" => Self::ChimeMuteToggle,
            "cycle_audio_preset" => Self::CycleAudioPreset,
            "test_chime" => Self::TestChimeOnWall,
            "toggle_24h" => Self::ToggleClock24h,
            "photo_fit" => Self::PhotoFitToggle,
            "quick_edit" => Self::QuickEditText,
            "clear_board" => Self::ClearBoard,
            "refresh_data" => Self::RefreshData,
            "toggle_compact" => Self::ToggleCompactDetailed,
            "reload_content" => Self::ReloadContent,
            "trigger_wall_button" => Self::TriggerWallButton,
            "snooze_15m" => Self::SnoozePin15m,
            "toggle_wake_zone" => Self::TogglePinWakeZone,
            "save_atmosphere" => Self::SaveAtmosphere,
            "drop_quick_pin" => Self::DropQuickPin,
            "toggle_wind_down" => Self::ToggleWindDown,
            "toggle_focus" => Self::ToggleFocus,
            "grab_move" => Self::GrabMove,
            "move_to_wall" => Self::MoveToWall,
            "pin_toggle" => Self::PinToggle,
            "show_hide" => Self::ShowHide,
            "remove" => Self::Remove,
            "open_arrange" => Self::OpenArrange,
            "back" => Self::Back,
            _ => return None,
        })
    }

    /// True if this action deletes content or clears text.
    #[must_use]
    pub const fn is_destructive(self) -> bool {
        matches!(self, Self::Remove | Self::ClearBoard)
    }

    /// Converts this semantic widget action into a radial spatial-menu item kind.
    #[must_use]
    pub const fn to_menu_action_kind(self) -> MenuActionKind {
        match self {
            Self::GrabMove => MenuActionKind::MoveGrab,
            Self::MoveToWall => MenuActionKind::NextSurface,
            Self::ShowHide => MenuActionKind::TogglePieceVisibility,
            Self::SnoozePin15m => MenuActionKind::SnoozePin15m,
            Self::TogglePinWakeZone => MenuActionKind::TogglePinWakeZone,
            Self::SaveAtmosphere => MenuActionKind::SaveAtmosphere,
            Self::DropQuickPin => MenuActionKind::DropQuickPin,
            Self::ToggleWindDown => MenuActionKind::ToggleWindDown,
            Self::ToggleFocus => MenuActionKind::ToggleFocus,
            Self::TriggerWallButton => MenuActionKind::TriggerWallButton,
            Self::OpenArrange => MenuActionKind::OpenArrange,
            Self::Back => MenuActionKind::Back,
            other => MenuActionKind::Widget(other),
        }
    }
}

/// Live state reflected into control labels (`Play` <-> `Pause`, `Mute` <-> `Unmute`, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct WidgetControlState {
    /// True when playback or slideshow is active.
    pub playing: bool,
    /// True when sound is muted.
    pub muted: bool,
    /// Current sound volume percentage (`0..=100`).
    pub volume_pct: u8,
    /// True when seamless looping is enabled.
    pub looping: bool,
    /// True when clock/timer chimes are muted.
    pub chime_muted: bool,
    /// Human-readable label of the current clock audio preset.
    pub audio_preset_label: String,
    /// True when clock displays 24-hour time.
    pub hours24: bool,
    /// True when countdown or Pomodoro timer is running.
    pub timer_running: bool,
    /// True when a compact layout variant is active.
    pub compact: bool,
    /// True when the item is pinned to its surface.
    pub pinned: bool,
    /// True when visible on the wall.
    pub visible: bool,
    /// Zoom percentage for linked web or visual content.
    pub zoom_pct: u16,
    /// Optional playback elapsed position (seconds).
    pub position_secs: Option<f64>,
    /// Optional playback total duration (seconds).
    pub duration_secs: Option<f64>,
    /// Optional secondary status subtitle.
    pub subtitle: Option<String>,
}

impl Default for WidgetControlState {
    fn default() -> Self {
        Self {
            playing: true,
            muted: false,
            volume_pct: 75,
            looping: true,
            chime_muted: false,
            audio_preset_label: "Silent".into(),
            hours24: true,
            timer_running: true,
            compact: false,
            pinned: false,
            visible: true,
            zoom_pct: 100,
            position_secs: None,
            duration_secs: None,
            subtitle: None,
        }
    }
}

/// One semantic control entry inside a [`WidgetControlDeck`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct WidgetControlAction {
    /// Stable action slug.
    pub id: String,
    /// Full display label.
    pub label: String,
    /// Compact label for radial slices and small chips.
    pub short_label: String,
    /// Semantic icon identifier.
    pub icon: String,
    /// Typed action variant.
    pub kind: WidgetActionKind,
    /// True for the primary hero control (`Play`/`Pause`/`Start`).
    pub primary: bool,
    /// True when the action is destructive (`Remove` / `Clear`).
    pub destructive: bool,
    /// True when the toggle state is currently active.
    pub active: bool,
    /// True when this belongs in the secondary `Arrange` group.
    pub arrange_only: bool,
    /// Optional controller shortcut button.
    pub hotkey: Option<GamepadButtonId>,
}

/// Complete capability deck for one room item across Phone, Controller, Gyro, and Hand modalities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetControlDeck {
    /// Item identifier.
    pub item_id: String,
    /// Display title of the item.
    pub title: String,
    /// Assigned surface identifier.
    pub surface_id: String,
    /// Semantic widget/source category.
    pub kind: WidgetControlKind,
    /// Human-readable category label.
    pub kind_label: String,
    /// Current item live state snapshot.
    pub state: WidgetControlState,
    /// Primary content controls shown in the top ring / Phone hero section.
    pub primary_actions: Vec<WidgetControlAction>,
    /// Arrangement/layout controls shown in the `Arrange` submenu.
    pub arrange_actions: Vec<WidgetControlAction>,
    /// True when Phone Remote should render a continuous volume slider.
    pub supports_volume_slider: bool,
    /// True when Phone Remote should render a scrub/seek bar.
    pub supports_seek_bar: bool,
    /// Optional quick preset chips for this widget category.
    pub preset_chips: Vec<String>,
}

/// Phone Remote JSON DTO alias for [`WidgetControlDeck`].
pub type PhoneWidgetDeckDto = WidgetControlDeck;

impl WidgetControlDeck {
    /// Builds a [`WidgetControlDeck`] for an explicit [`WidgetControlKind`].
    #[must_use]
    pub fn for_kind(
        kind: WidgetControlKind,
        item_id: impl Into<String>,
        title: impl Into<String>,
        surface_id: impl Into<String>,
        state: WidgetControlState,
        prefs: &WidgetControlPrefs,
    ) -> Self {
        deck_for_kind(kind, item_id, title, surface_id, state, prefs)
    }

    /// Builds a [`WidgetControlDeck`] inferred from an optional [`SourceKind`].
    #[must_use]
    pub fn from_source_kind(
        source_kind: Option<&SourceKind>,
        item_id: impl Into<String>,
        title: impl Into<String>,
        surface_id: impl Into<String>,
        state: WidgetControlState,
        prefs: &WidgetControlPrefs,
    ) -> Self {
        let k = source_kind.map_or(
            WidgetControlKind::GenericPiece,
            WidgetControlKind::from_source_kind,
        );
        deck_for_kind(k, item_id, title, surface_id, state, prefs)
    }

    /// Primary radial menu items capped for controller thumb navigation.
    #[must_use]
    pub fn radial_primary_slices(&self, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
        let cap = MAX_RADIAL_PRIMARY_SLICES - usize::from(!self.arrange_actions.is_empty());
        self.map_primary(cap, b, true, "Arrange...")
    }

    /// Secondary Arrange submenu slices plus Back.
    #[must_use]
    pub fn arrange_slices(&self, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
        let hk = |a: &WidgetControlAction| match a.kind {
            WidgetActionKind::GrabMove => Some(b.grab),
            WidgetActionKind::MoveToWall => Some(b.next_item),
            _ => a.hotkey,
        };
        let mut out: Vec<_> = self
            .arrange_actions
            .iter()
            .take(5)
            .map(|a| to_menu_item(a, hk(a)))
            .collect();
        out.push(MenuActionItem {
            id: "back".into(),
            label: "Back".into(),
            short_label: "Back".into(),
            kind: MenuActionKind::Back,
            destructive: false,
            hotkey: Some(b.cancel),
        });
        out
    }

    /// Large dwell-friendly button items for hand gesture menus.
    #[must_use]
    pub fn hand_big_tiles(&self, b: &SpatialMenuBindings) -> Vec<MenuActionItem> {
        self.map_primary(5, b, false, "Arrange")
    }

    fn map_primary(
        &self,
        cap: usize,
        b: &SpatialMenuBindings,
        hk: bool,
        arr: &str,
    ) -> Vec<MenuActionItem> {
        use WidgetActionKind as W;
        let mut out: Vec<_> = self
            .primary_actions
            .iter()
            .take(cap)
            .enumerate()
            .map(|(i, a)| {
                let h = if hk {
                    a.hotkey.or(match (i, a.kind) {
                        (0, _) => Some(b.confirm),
                        (
                            _,
                            W::PrevTrackOrSlide
                            | W::SeekRelative(i32::MIN..=-1)
                            | W::VolumeDelta(i8::MIN..=-1),
                        ) => Some(b.prev_item),
                        (
                            _,
                            W::NextTrackOrSlide
                            | W::SeekRelative(1..=i32::MAX)
                            | W::VolumeDelta(1..=i8::MAX),
                        ) => Some(b.next_item),
                        _ => None,
                    })
                } else {
                    None
                };
                to_menu_item(a, h)
            })
            .collect();
        if !self.arrange_actions.is_empty() {
            out.push(MenuActionItem {
                id: "open_arrange".into(),
                label: arr.into(),
                short_label: "Arrange".into(),
                kind: MenuActionKind::OpenArrange,
                destructive: false,
                hotkey: Some(b.grab),
            });
        }
        out
    }

    /// Clones this deck as a Phone Remote JSON DTO.
    #[must_use]
    pub fn to_phone_dto(&self) -> PhoneWidgetDeckDto {
        self.clone()
    }
}

/// Builds a [`WidgetControlDeck`] directly from a [`Project`] and [`MenuTargetKind`].
#[must_use]
pub fn deck_for_menu_target(
    project: &Project,
    target: &MenuTargetKind,
    prefs: &WidgetControlPrefs,
) -> Option<WidgetControlDeck> {
    let (id, title, surf) = (target.item_id()?, target.title(), target.surface_id());
    let (k, st) = match target {
        MenuTargetKind::AmbientPiece { visible, .. } => {
            let (st, src) = state_from_project_piece(project, id, *visible);
            let k = src.as_ref().map_or(
                WidgetControlKind::GenericPiece,
                WidgetControlKind::from_source_kind,
            );
            (k, st)
        }
        MenuTargetKind::Follower { pinned, .. } => {
            let vol = (project.ambient.sound_level * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            let st = WidgetControlState {
                pinned: *pinned,
                volume_pct: vol,
                muted: !project.ambient.sound,
                ..Default::default()
            };
            (WidgetControlKind::Companion, st)
        }
        MenuTargetKind::MemoryPin { .. } => {
            (WidgetControlKind::MemoryPin, WidgetControlState::default())
        }
        MenuTargetKind::WallButton { .. } => {
            (WidgetControlKind::WallButton, WidgetControlState::default())
        }
        MenuTargetKind::EmptyWall { .. } => return None,
    };
    Some(deck_for_kind(k, id, title, surf, st, prefs))
}

/// Builds live [`WidgetControlState`] from a `Project` ambient piece and its underlying source.
#[must_use]
pub fn state_from_project_piece(
    project: &Project,
    piece_id: &str,
    visible: bool,
) -> (WidgetControlState, Option<SourceKind>) {
    let mut st = WidgetControlState {
        visible,
        volume_pct: (project.ambient.sound_level * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8,
        muted: !project.ambient.sound,
        ..Default::default()
    };
    let Some(piece) = project.ambient.piece(piece_id) else {
        return (st, None);
    };
    st.chime_muted = !piece.audio.enabled;
    st.audio_preset_label = piece.audio.preset.label().into();
    let src = project.source(&piece.source).map(|s| s.kind.clone());
    if let Some(kind) = &src {
        if let Some(pb) = kind.playback() {
            (st.playing, st.looping) = (!pb.paused, pb.looping);
        }
        if let SourceKind::Clock { hours24, .. } = kind {
            st.hours24 = *hours24;
        } else if let SourceKind::Widget(w) = kind {
            (st.timer_running, st.playing, st.compact) = (!w.paused, !w.paused, w.wide);
        }
    }
    (st, src)
}

/// Applies pure project-level widget/media/ambient state mutations, returning an optional HUD label.
pub fn apply_project_widget_action(
    project: &mut Project,
    piece_id: Option<&str>,
    action: WidgetActionKind,
) -> Option<String> {
    use crate::piece_audio::PieceAudioPreset;
    let yn = |c, a: &str, b: &str| Some(if c { a } else { b }.into());
    match action {
        WidgetActionKind::VolumeDelta(d) => {
            let pct = (project.ambient.sound_level * 100.0 + f64::from(d)).clamp(0.0, 100.0);
            project.ambient.sound_level = pct / 100.0;
            return Some(format!("Vol {}%", pct.round() as u8));
        }
        WidgetActionKind::SetVolume(v) => {
            project.ambient.sound_level = f64::from(v.min(100)) / 100.0;
            return Some(format!("Vol {}%", v.min(100)));
        }
        WidgetActionKind::ToggleMute => {
            project.ambient.sound = !project.ambient.sound;
            return yn(project.ambient.sound, "Unmuted", "Muted");
        }
        _ => {}
    }
    let pid = piece_id?;
    let idx = project.ambient.pieces.iter().position(|p| p.id == pid)?;
    let src_id = project.ambient.pieces[idx].source.clone();
    match action {
        WidgetActionKind::ChimeMuteToggle => {
            let a = &mut project.ambient.pieces[idx].audio;
            a.enabled = !a.enabled;
            yn(a.enabled, "Chimes on", "Chimes muted")
        }
        WidgetActionKind::CycleAudioPreset => {
            let all = PieceAudioPreset::ALL;
            let cur = project.ambient.pieces[idx].audio.preset;
            let next = all[(all.iter().position(|&p| p == cur).unwrap_or(0) + 1) % (all.len() - 1)];
            project.ambient.pieces[idx].audio.apply_preset(next);
            Some(format!("Chime: {}", next.label()))
        }
        WidgetActionKind::ShowHide => {
            let pc = &mut project.ambient.pieces[idx];
            pc.visible = !pc.visible;
            yn(pc.visible, "Shown", "Hidden")
        }
        WidgetActionKind::Remove => {
            project.ambient.remove(pid);
            Some("Removed".into())
        }
        _ => project
            .sources
            .iter_mut()
            .find(|s| s.id == src_id)
            .and_then(|s| apply_source_widget_action(&mut s.kind, action)),
    }
}

fn apply_source_widget_action(kind: &mut SourceKind, action: WidgetActionKind) -> Option<String> {
    use WidgetActionKind as W;
    let yn = |c, a: &str, b: &str| Some(if c { a } else { b }.into());
    match (kind, action) {
        (k, W::TogglePlayPause | W::ToggleLoop) if k.playback().is_some() => {
            let pb = k.playback_mut()?;
            if action == W::TogglePlayPause {
                pb.paused = !pb.paused;
                yn(pb.paused, "|| Paused", "> Playing")
            } else {
                pb.looping = !pb.looping;
                yn(pb.looping, "Loop: On", "Loop: Off")
            }
        }
        (SourceKind::Clock { hours24, .. }, W::ToggleClock24h) => {
            *hours24 = !*hours24;
            yn(*hours24, "24h clock", "12h clock")
        }
        (SourceKind::Widget(w), W::TogglePlayPause | W::TimerStartPause) => {
            w.paused = !w.paused;
            yn(w.paused, "|| Paused", "> Running")
        }
        (SourceKind::Widget(w), W::TimerAddMinutes(m)) => {
            w.minutes = (w.minutes + u32::from(m)).clamp(1, 90);
            Some(format!("+{m}m ({}m)", w.minutes))
        }
        (SourceKind::Widget(w), W::TimerReset) => {
            w.reset = w.reset.wrapping_add(1);
            Some("Timer reset".into())
        }
        (SourceKind::Widget(w), W::ToggleCompactDetailed) => {
            w.wide = !w.wide;
            yn(w.wide, "Compact view", "Detailed view")
        }
        (SourceKind::Widget(w), W::ClearBoard) => {
            w.text.clear();
            Some("Board cleared".into())
        }
        _ => None,
    }
}

fn to_menu_item(a: &WidgetControlAction, hotkey: Option<GamepadButtonId>) -> MenuActionItem {
    MenuActionItem {
        id: a.id.clone(),
        label: a.label.clone(),
        short_label: a.short_label.clone(),
        kind: a.kind.to_menu_action_kind(),
        destructive: a.destructive,
        hotkey,
    }
}

/// Customizable per-widget primary-ring action order (zero `SCHEMA_VERSION` bump).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetControlPrefs {
    /// Custom action id order keyed by [`WidgetControlKind`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub primary_order: BTreeMap<WidgetControlKind, Vec<String>>,
}

impl WidgetControlPrefs {
    /// True when no custom action ordering is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.primary_order.is_empty()
    }

    /// Deduplicates and caps custom action lists per widget category.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let mut out = BTreeMap::new();
        for (k, list) in &self.primary_order {
            let mut clean = Vec::new();
            for t in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                if !clean.iter().any(|x: &String| x == t) && clean.len() < MAX_RADIAL_PRIMARY_SLICES
                {
                    clean.push(t.into());
                }
            }
            if !clean.is_empty() {
                out.insert(*k, clean);
            }
        }
        Self { primary_order: out }
    }

    /// Sets or clears the primary action order for `kind`.
    pub fn set_primary_actions(&mut self, kind: WidgetControlKind, ids: Vec<String>) {
        if ids.is_empty() {
            self.primary_order.remove(&kind);
        } else {
            self.primary_order.insert(kind, ids);
            *self = self.sanitised();
        }
    }
}

/// Reads customized widget control preferences from `project.extra`.
#[must_use]
pub fn read_widget_control_prefs(project: &Project) -> WidgetControlPrefs {
    project
        .extra
        .get(WIDGET_CONTROL_PREFS_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<WidgetControlPrefs>().ok())
        .map_or_else(Default::default, |c| c.sanitised())
}

/// Writes or clears customized widget control preferences in `project.extra`.
pub fn write_widget_control_prefs(project: &mut Project, prefs: &WidgetControlPrefs) {
    let clean = prefs.sanitised();
    if clean.is_empty() {
        project.extra.remove(WIDGET_CONTROL_PREFS_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project
            .extra
            .insert(WIDGET_CONTROL_PREFS_EXTRA_KEY.into(), v);
    }
}

/// Calm, translucent 1.5 s on-wall status pill shown on the acted-upon surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallTransportHud {
    /// Target surface id displaying the pill.
    pub surface_id: String,
    /// Primary pill text (`"> Playing"`, `"Vol 72%"`, ...).
    pub label: String,
    /// Optional secondary status subtitle.
    pub sublabel: Option<String>,
    /// Remaining display duration (seconds).
    pub remaining_secs: f32,
    /// Total display duration (seconds).
    pub total_secs: f32,
    /// True when Evening Wind-Down softens HUD intensity.
    pub night_calm: bool,
    /// True when Focus / DND softens HUD intensity.
    pub focus_softened: bool,
}

impl WallTransportHud {
    /// Starts a 1.5 s on-wall HUD pill on `surface_id`.
    #[must_use]
    pub fn trigger(
        surface_id: impl Into<String>,
        label: impl Into<String>,
        sublabel: Option<String>,
        night_calm: bool,
        focus_softened: bool,
    ) -> Self {
        let s = WALL_HUD_DURATION_SECS;
        Self {
            surface_id: surface_id.into(),
            label: label.into(),
            sublabel,
            remaining_secs: s,
            total_secs: s,
            night_calm,
            focus_softened,
        }
    }

    /// Advances the pill timer by `dt_s` and returns whether it remains visible.
    pub fn step(&mut self, dt_s: f32) -> bool {
        self.remaining_secs =
            (self.remaining_secs - if dt_s.is_finite() { dt_s.max(0.0) } else { 0.0 }).max(0.0);
        self.remaining_secs > 0.0
    }

    /// Computes normalized opacity accounting for fade-out, Night Calm, and Focus softening.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        if self.remaining_secs <= 0.0 || self.total_secs <= 0.0 {
            return 0.0;
        }
        let fade = ((self.remaining_secs / self.total_secs).clamp(0.0, 1.0) * 3.0).min(1.0);
        let f = if self.focus_softened { 0.62 } else { 1.0 };
        let n = if self.night_calm { 0.68 } else { 1.0 };
        (fade * f * n).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
#[path = "widget_controls_tests.rs"]
mod tests;
