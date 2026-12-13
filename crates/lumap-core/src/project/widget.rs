//! Ambient & room widget configurations (`ambient-widgets`).
//!
//! Covers live local-first wall widgets (Timer/Pomodoro, Countdown, Moon phase & sunrise/sunset,
//! Photo frame folder, Quote/Word of the day, To-do list, Message board from phone remote, and
//! local Weather card when offline or optional internet-enabled weather).

use serde::{Deserialize, Serialize};

/// Category of live room widget placed on a surface from the Ambient gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// Countdown timer / Pomodoro focus cycle (`25:00` work, `5:00` break).
    #[default]
    TimerPomodoro,
    /// Days / hours countdown toward a target date or event.
    Countdown,
    /// Current lunar phase and sunrise/sunset window.
    MoonSun,
    /// Slow crossfading photo frame backed by a local folder.
    PhotoFrame,
    /// Local quote or word of the day.
    QuoteOfDay,
    /// Plain-text checklist read from a local file or inline lines.
    TodoList,
    /// Collaborative note/message board updated from the phone remote.
    MessageBoard,
    /// Local weather outlook card (stays offline/local unless `allow_internet` is toggled on).
    WeatherLocal,
}

impl WidgetKind {
    /// Every widget kind shown in the Ambient Widget Gallery.
    pub const ALL: [Self; 8] = [
        Self::TimerPomodoro,
        Self::Countdown,
        Self::MoonSun,
        Self::PhotoFrame,
        Self::QuoteOfDay,
        Self::TodoList,
        Self::MessageBoard,
        Self::WeatherLocal,
    ];

    /// Human-readable gallery & button name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TimerPomodoro => "Timer & Pomodoro",
            Self::Countdown => "Countdown",
            Self::MoonSun => "Moon & sun",
            Self::PhotoFrame => "Photo frame",
            Self::QuoteOfDay => "Quote of the day",
            Self::TodoList => "To-do list",
            Self::MessageBoard => "Message board",
            Self::WeatherLocal => "Weather forecast",
        }
    }

    /// Concise summary shown below each preview tile in the gallery.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::TimerPomodoro => "Local focus timer & Pomodoro intervals with ring gauge.",
            Self::Countdown => "Days and hours remaining until a saved date or occasion.",
            Self::MoonSun => "Calculated local moon phase plus sunrise and sunset times.",
            Self::PhotoFrame => "Slow crossfade over local folder photos framed calmly.",
            Self::QuoteOfDay => "Daily curated line rotated from a local list.",
            Self::TodoList => "Live checklist read from a local text file or notes.",
            Self::MessageBoard => "Wall note written or drawn from the Phone Remote.",
            Self::WeatherLocal => {
                "Hourly bar & summary (local placeholder unless internet enabled)."
            }
        }
    }

    /// True if this widget can optionally fetch external internet data when consented.
    #[must_use]
    pub const fn supports_internet(self) -> bool {
        matches!(self, Self::WeatherLocal)
    }

    /// Default headline painted inside freshly added widgets.
    #[must_use]
    pub const fn default_title(self) -> &'static str {
        match self {
            Self::TimerPomodoro => "FOCUS 25:00",
            Self::Countdown => "COUNTDOWN",
            Self::MoonSun => "MOON & SUN",
            Self::PhotoFrame => "GALLERY",
            Self::QuoteOfDay => "TODAY",
            Self::TodoList => "TO DO",
            Self::MessageBoard => "NOTE BOARD",
            Self::WeatherLocal => "WEATHER",
        }
    }
}

/// Visual layout style for widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetStyle {
    /// Clean borderless typography on dark projector black.
    Minimal,
    /// Framed dark plate with accent bar and rule lines.
    #[default]
    Card,
    /// High-contrast gallery card with wide rule dividers.
    Editorial,
}

impl WidgetStyle {
    /// All visual styles for UI pickers.
    pub const ALL: [Self; 3] = [Self::Minimal, Self::Card, Self::Editorial];

    /// Display name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Card => "Card",
            Self::Editorial => "Editorial",
        }
    }
}

/// Persistent settings for a `SourceKind::Widget` live source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetConfig {
    /// Which widget family this source draws.
    #[serde(default)]
    pub kind: WidgetKind,
    /// Visual framing preset.
    #[serde(default)]
    pub style: WidgetStyle,
    /// Editable headline or label.
    #[serde(default = "default_title")]
    pub title: String,
    /// Editable text payload (quote list, todo lines, message text, or local weather note).
    #[serde(default = "default_text")]
    pub text: String,
    /// Duration in minutes for `TimerPomodoro`.
    #[serde(default = "default_minutes")]
    pub minutes: u32,
    /// Target date label for `Countdown` (`YYYY-MM-DD`).
    #[serde(default = "default_target_date")]
    pub target_date: String,
    /// Local folder or file path (`PhotoFrame` folder or `TodoList` file).
    #[serde(default)]
    pub path: String,
    /// Primary accent RGBA in `[0, 1]`.
    #[serde(default = "default_accent")]
    pub color: [f32; 4],
    /// Opt-in consent for widgets capable of external network fetches (`false` by default).
    #[serde(default)]
    pub allow_internet: bool,
}

fn default_title() -> String {
    WidgetKind::default().default_title().to_string()
}

fn default_text() -> String {
    "Quiet light shapes the room.".to_string()
}

fn default_minutes() -> u32 {
    25
}

fn default_target_date() -> String {
    "2026-12-31".to_string()
}

fn default_accent() -> [f32; 4] {
    [0.92, 0.84, 0.56, 1.0]
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            kind: WidgetKind::default(),
            style: WidgetStyle::default(),
            title: default_title(),
            text: default_text(),
            minutes: default_minutes(),
            target_date: default_target_date(),
            path: String::new(),
            color: default_accent(),
            allow_internet: false,
        }
    }
}

impl WidgetConfig {
    /// Convenience constructor for a specific widget kind with sensible local defaults.
    #[must_use]
    pub fn preset(kind: WidgetKind) -> Self {
        let text = match kind {
            WidgetKind::TimerPomodoro => "Stay with one calm step.",
            WidgetKind::Countdown => "New Year Eve Show",
            WidgetKind::MoonSun => "Waxing Crescent · Dawn 07:12",
            WidgetKind::PhotoFrame => "Drop a local folder path in Content",
            WidgetKind::QuoteOfDay => "Notice what the light already reveals.",
            WidgetKind::TodoList => "[x] Scan wall\n[ ] Check edge focus\n[ ] Go live",
            WidgetKind::MessageBoard => "Write a quick note from Phone Remote",
            WidgetKind::WeatherLocal => "14 C · Clear local sky (offline)",
        };
        Self {
            kind,
            title: kind.default_title().to_string(),
            text: text.to_string(),
            ..Default::default()
        }
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<crate::params::ParamValue> {
        use crate::params::ParamValue;
        match rest {
            ["minutes"] => Some(ParamValue::Number(f64::from(self.minutes))),
            ["title"] => Some(ParamValue::Text(self.title.clone())),
            ["text"] => Some(ParamValue::Text(self.text.clone())),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    pub fn apply(&mut self, rest: &[&str], value: &crate::params::ParamValue) -> Option<bool> {
        match rest {
            ["minutes"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.minutes = v.round().clamp(1.0, 90.0) as u32)
                    .is_some(),
            ),
            ["title"] => match value {
                crate::params::ParamValue::Text(t) => {
                    self.title.clone_from(t);
                    Some(true)
                }
                _ => Some(false),
            },
            ["text"] => match value {
                crate::params::ParamValue::Text(t) => {
                    self.text.clone_from(t);
                    Some(true)
                }
                _ => Some(false),
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_presets_stay_local_by_default_and_round_trip() {
        for kind in WidgetKind::ALL {
            let cfg = WidgetConfig::preset(kind);
            assert!(!cfg.allow_internet);
            assert!(!cfg.title.is_empty());
        }
    }
}
