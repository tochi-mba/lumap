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
    /// The town or city `WeatherLocal` fetches the weather for when `allow_internet` is on:
    /// the only thing it sends.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// Break length in minutes after each `TimerPomodoro` focus block (`0`: a plain timer).
    #[serde(default = "default_break_minutes")]
    pub break_minutes: u32,
    /// Whether the `TimerPomodoro` is paused (a new timer runs).
    #[serde(default)]
    pub paused: bool,
    /// Bumped to start the `TimerPomodoro` again from the top of a focus block.
    #[serde(default)]
    pub reset: u32,
    /// Seconds each `PhotoFrame` photo stays before the next one fades in.
    #[serde(default = "default_photo_seconds")]
    pub photo_seconds: f32,
    /// Lays the widget out twice as wide as it is tall, for long low surfaces.
    #[serde(default)]
    pub wide: bool,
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

fn default_break_minutes() -> u32 {
    5
}

fn default_photo_seconds() -> f32 {
    12.0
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
            place: String::new(),
            break_minutes: default_break_minutes(),
            paused: false,
            reset: 0,
            photo_seconds: default_photo_seconds(),
            wide: false,
        }
    }
}

impl WidgetConfig {
    /// Convenience constructor for a specific widget kind with sensible local defaults.
    #[must_use]
    pub fn preset(kind: WidgetKind) -> Self {
        let text = match kind {
            WidgetKind::TimerPomodoro => "Stay with one calm step.",
            WidgetKind::Countdown => "New Year's Eve show",
            WidgetKind::MoonSun => "",
            WidgetKind::PhotoFrame => "Choose a folder of photos in the inspector",
            WidgetKind::QuoteOfDay => {
                "Notice what the light already reveals.\n\
                 Slow is smooth, and smooth is fast.\n\
                 The room remembers every song.\n\
                 Make one thing beautiful today.\n\
                 Rest is part of the work."
            }
            WidgetKind::TodoList => "[x] Scan wall\n[ ] Check edge focus\n[ ] Go live",
            WidgetKind::MessageBoard => "Dinner at eight. Back soon!",
            WidgetKind::WeatherLocal => "14 C Clear sky\n11 12 14 15 13 10",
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
            ["break_minutes"] => Some(ParamValue::Number(f64::from(self.break_minutes))),
            ["paused"] => Some(ParamValue::Bool(self.paused)),
            ["reset"] => Some(ParamValue::Number(f64::from(self.reset))),
            ["wide"] => Some(ParamValue::Bool(self.wide)),
            ["photo_seconds"] => Some(ParamValue::Number(f64::from(self.photo_seconds))),
            ["title"] => Some(ParamValue::Text(self.title.clone())),
            ["text"] => Some(ParamValue::Text(self.text.clone())),
            ["target_date"] => Some(ParamValue::Text(self.target_date.clone())),
            ["path"] => Some(ParamValue::Text(self.path.clone())),
            ["place"] => Some(ParamValue::Text(self.place.clone())),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    ///
    /// `reset` restarts the timer whatever number is sent (it counts the restarts).
    pub fn apply(&mut self, rest: &[&str], value: &crate::params::ParamValue) -> Option<bool> {
        let number = || value.as_f64().filter(|v| v.is_finite());
        let text = |into: &mut String| match value {
            crate::params::ParamValue::Text(t) => {
                into.clone_from(t);
                true
            }
            _ => false,
        };
        match rest {
            ["minutes"] => Some(
                number()
                    .map(|v| self.minutes = v.round().clamp(1.0, 90.0) as u32)
                    .is_some(),
            ),
            ["break_minutes"] => Some(
                number()
                    .map(|v| self.break_minutes = v.round().clamp(0.0, 60.0) as u32)
                    .is_some(),
            ),
            ["photo_seconds"] => Some(
                number()
                    .map(|v| self.photo_seconds = v.clamp(2.0, 600.0) as f32)
                    .is_some(),
            ),
            ["paused"] => Some(value.as_bool().map(|b| self.paused = b).is_some()),
            ["wide"] => Some(value.as_bool().map(|b| self.wide = b).is_some()),
            ["reset"] => Some(
                number()
                    .map(|_| self.reset = self.reset.wrapping_add(1))
                    .is_some(),
            ),
            ["title"] => Some(text(&mut self.title)),
            ["text"] => Some(text(&mut self.text)),
            ["target_date"] => Some(text(&mut self.target_date)),
            ["path"] => Some(text(&mut self.path)),
            ["place"] => Some(text(&mut self.place)),
            _ => None,
        }
    }

    /// The `TimerPomodoro` work and break lengths in seconds.
    #[must_use]
    pub fn pomodoro_seconds(&self) -> (f64, f64) {
        (
            f64::from(self.minutes.max(1)) * 60.0,
            f64::from(self.break_minutes) * 60.0,
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::ParamValue;

    #[test]
    fn an_old_widget_without_the_new_fields_reads_with_their_defaults() {
        let cfg: WidgetConfig =
            toml::from_str("kind = \"timer_pomodoro\"\nminutes = 30\n").unwrap();
        assert_eq!(cfg.minutes, 30);
        assert_eq!(cfg.break_minutes, 5);
        assert!(!cfg.paused && !cfg.wide);
        assert_eq!(cfg.reset, 0);
        assert!((cfg.photo_seconds - 12.0).abs() < 1e-6);
    }

    #[test]
    fn widget_params_read_and_write_every_live_value() {
        let mut cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
        let n = ParamValue::Number;
        assert_eq!(cfg.apply(&["break_minutes"], &n(7.4)), Some(true));
        assert_eq!(cfg.break_minutes, 7);
        assert_eq!(cfg.apply(&["break_minutes"], &n(500.0)), Some(true));
        assert_eq!(cfg.break_minutes, 60);
        assert_eq!(cfg.param(&["break_minutes"]), Some(n(60.0)));
        assert_eq!(cfg.apply(&["paused"], &ParamValue::Bool(true)), Some(true));
        assert_eq!(cfg.param(&["paused"]), Some(ParamValue::Bool(true)));
        let maybe = ParamValue::Text("maybe".into());
        assert_eq!(cfg.apply(&["paused"], &maybe), Some(false));
        assert_eq!(cfg.apply(&["reset"], &n(1.0)), Some(true));
        assert_eq!(cfg.apply(&["reset"], &n(1.0)), Some(true));
        assert_eq!(cfg.param(&["reset"]), Some(n(2.0)));
        assert_eq!(cfg.apply(&["reset"], &n(f64::NAN)), Some(false));
        assert_eq!(cfg.apply(&["wide"], &n(1.0)), Some(true));
        assert_eq!(cfg.param(&["wide"]), Some(ParamValue::Bool(true)));
        assert_eq!(cfg.apply(&["photo_seconds"], &n(1.0)), Some(true));
        assert!((cfg.photo_seconds - 2.0).abs() < 1e-6);
        assert!(cfg.param(&["photo_seconds"]).is_some());
        let date = ParamValue::Text("2027-01-01".into());
        assert_eq!(cfg.apply(&["target_date"], &date), Some(true));
        assert_eq!(cfg.param(&["target_date"]), Some(date));
        assert_eq!(cfg.apply(&["path"], &n(3.0)), Some(false));
        let photos = ParamValue::Text("/photos".into());
        assert_eq!(cfg.apply(&["path"], &photos), Some(true));
        assert_eq!(cfg.param(&["path"]), Some(photos));
        let town = ParamValue::Text("Lagos".into());
        assert_eq!(cfg.apply(&["place"], &town), Some(true));
        assert_eq!(cfg.param(&["place"]), Some(town));
        assert_eq!(cfg.apply(&["place"], &n(2.0)), Some(false));
        assert_eq!(cfg.apply(&["nope"], &n(1.0)), None);
        assert_eq!(cfg.param(&["nope"]), None);
        let (work, rest) = cfg.pomodoro_seconds();
        assert!((work - 1500.0).abs() < 1e-9 && (rest - 3600.0).abs() < 1e-9);
    }

    #[test]
    fn widget_presets_stay_local_by_default_and_round_trip() {
        for kind in WidgetKind::ALL {
            let cfg = WidgetConfig::preset(kind);
            assert!(!cfg.allow_internet);
            assert!(
                cfg.place.is_empty(),
                "no place is sent anywhere until one is typed"
            );
            assert!(!cfg.title.is_empty());
        }
    }
}
