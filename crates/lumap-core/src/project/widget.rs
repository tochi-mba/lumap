//! Ambient & room widget configurations (`ambient-widgets`).
//!
//! Covers live local-first wall widgets (Timer/Pomodoro, Countdown, Moon phase & sunrise/sunset,
//! Photo frame folder, Quote/Word of the day, To-do list, Message board from phone remote, and
//! local Weather card when offline or optional internet-enabled weather), and the room and
//! studio widgets: Audio scope, Habit grid, Day agenda, System HUD, Status tiles, Breath pacer
//! and Kinetic lyrics. None of the room and studio widgets reaches the internet.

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
    /// Music visualiser moving with the beat bus: a vinyl platter, a radial spectrum, an
    /// oscilloscope ribbon or VU meters (`mode`).
    AudioScope,
    /// A twelve-week streak calendar of check-ins (`checkins`).
    HabitGrid,
    /// Today's timeline read from a local `.ics` file or typed `HH:MM-HH:MM Title` lines.
    DayAgenda,
    /// Arc gauges and sparklines for this computer's CPU, memory, graphics and disk.
    SystemHud,
    /// A grid of status badges pushed from Home Assistant, a webhook or OSC (one per line).
    StatusTiles,
    /// A breathing guide: a petal that opens and closes on a box, 4-7-8 or coherent rhythm.
    BreathPacer,
    /// Lyrics from a local `.lrc` file in time with the track playing, or timed lines.
    KineticType,
}

impl WidgetKind {
    /// Every widget kind shown in the Ambient Widget Gallery.
    pub const ALL: [Self; 15] = [
        Self::TimerPomodoro,
        Self::Countdown,
        Self::MoonSun,
        Self::PhotoFrame,
        Self::QuoteOfDay,
        Self::TodoList,
        Self::MessageBoard,
        Self::WeatherLocal,
        Self::AudioScope,
        Self::HabitGrid,
        Self::DayAgenda,
        Self::SystemHud,
        Self::StatusTiles,
        Self::BreathPacer,
        Self::KineticType,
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
            Self::AudioScope => "Audio scope",
            Self::HabitGrid => "Habit grid",
            Self::DayAgenda => "Day agenda",
            Self::SystemHud => "System HUD",
            Self::StatusTiles => "Status tiles",
            Self::BreathPacer => "Breath pacer",
            Self::KineticType => "Kinetic lyrics",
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
            Self::AudioScope => "Vinyl platter, radial spectrum, scope or VU moving with music.",
            Self::HabitGrid => "Twelve weeks of check-ins as a dot calendar with your streak.",
            Self::DayAgenda => "Today's timeline from a local .ics file, with what is next.",
            Self::SystemHud => "Arc gauges and sparklines for this PC's CPU, memory and disk.",
            Self::StatusTiles => "Badges set from Home Assistant, a webhook or OSC.",
            Self::BreathPacer => "A petal opening and closing to box, 4-7-8 or calm breathing.",
            Self::KineticType => "Lyrics from a local .lrc file in time with the song.",
        }
    }

    /// The looks a kind can be drawn in (`WidgetConfig::mode`); empty when it has one look.
    #[must_use]
    pub const fn modes(self) -> &'static [&'static str] {
        match self {
            Self::AudioScope => &["vinyl", "radial", "oscilloscope", "vu"],
            Self::BreathPacer => &["box", "478", "coherent"],
            Self::StatusTiles => &["3x2", "2x3"],
            _ => &[],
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
            Self::AudioScope => "LISTEN",
            Self::HabitGrid => "MOVE EVERY DAY",
            Self::DayAgenda => "MY DAY",
            Self::SystemHud => "SYSTEM",
            Self::StatusTiles => "HOME",
            Self::BreathPacer => "BREATHE",
            Self::KineticType => "LYRICS",
        }
    }
}

/// The words for a widget mode in pickers (see [`WidgetKind::modes`]).
#[must_use]
pub fn mode_label(mode: &str) -> &str {
    match mode {
        "vinyl" => "Vinyl platter",
        "radial" => "Radial spectrum",
        "oscilloscope" => "Oscilloscope ribbon",
        "vu" => "VU meters",
        "box" => "Box 4-4-4-4",
        "478" => "4-7-8",
        "coherent" => "Coherent 5.5-5.5",
        "3x2" => "3 x 2 tiles",
        "2x3" => "2 x 3 tiles",
        other => other,
    }
}

/// The most badges a `StatusTiles` widget shows (`/source/<id>/tile/0` to `/tile/5`).
pub const MAX_TILES: usize = 6;
/// The most check-in days a `HabitGrid` keeps (the oldest go first).
pub const MAX_CHECKINS: usize = 400;

/// Whether `text` is a calendar date `YYYY-MM-DD` that exists.
#[must_use]
pub fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    let shaped = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !shaped {
        return false;
    }
    let num =
        |r: std::ops::Range<usize>| b[r].iter().fold(0u32, |n, c| n * 10 + u32::from(c - b'0'));
    let (y, m, d) = (num(0..4), num(5..7), num(8..10));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// Whether `rest` (what follows `/source/<id>/`) is a widget setting that names a file, a
/// folder or a place the computer asks the internet about: `path` (the *Photo frame* folder,
/// the *To-do list*, *Day agenda* or *Kinetic lyrics* file) and `place` (the town the *Weather
/// forecast* sends to Open-Meteo). No parameter change sets them, whoever sends it: a phone,
/// OSC, MIDI, a cue, a rule, an assistant, MCP and the lab's `set_param` are all refused. They
/// are set in the inspector, by opening a show file, or by the lab adding a whole source that
/// already names its file (the lab has the owner's power, as opening a show does).
#[must_use]
pub fn owner_only(rest: &[&str]) -> bool {
    matches!(rest, ["path" | "place"])
}

/// Whether `address` is `/source/<id>/path` or `/source/<id>/place` (see [`owner_only`]).
#[must_use]
pub fn owner_only_address(address: &str) -> bool {
    let segs: Vec<&str> = address.trim_start_matches('/').split('/').collect();
    match segs.as_slice() {
        ["source", id, rest @ ..] => !id.is_empty() && owner_only(rest),
        _ => false,
    }
}

/// The sentence said when a live change to `address` (an [`owner_only_address`]) is refused.
#[must_use]
pub fn owner_only_refusal(address: &str) -> String {
    format!(
        "{address} names a file, a folder or a place, so no parameter change sets it, from a \
         phone, OSC, MIDI, a cue, a rule, an assistant or the lab: set it in the widget's \
         inspector at the computer."
    )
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

/// `text` (a show or room file) with the widget sources that lumap up to 0.14.0 wrote with two
/// `kind` keys (`kind = "widget"`, then the widget's own) made readable: the second becomes
/// `widget`. Any other text comes back as it is.
#[must_use]
pub fn repair_widget_sources(text: &str) -> std::borrow::Cow<'_, str> {
    const TAG: &str = "kind = \"widget\"";
    if !text.contains(TAG) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut after_tag = false;
    for line in text.split_inclusive('\n') {
        match line.strip_prefix("kind = ").filter(|_| after_tag) {
            Some(value) => {
                out.push_str("widget = ");
                out.push_str(value);
            }
            None => out.push_str(line),
        }
        after_tag = line.trim_end() == TAG;
    }
    out.into()
}

/// Persistent settings for a `SourceKind::Widget` live source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetConfig {
    /// Which widget family this source draws. Written as `widget`: a source writes its own
    /// `kind` into the same table, and two keys of one name make a file that cannot be read.
    #[serde(default, rename = "widget", alias = "kind")]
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
    /// Which look of its kind the widget draws (one of [`WidgetKind::modes`]; empty or unknown
    /// is the first).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mode: String,
    /// The brightest the widget is ever drawn, `0.05..=1` of its usual peak.
    #[serde(default = "default_peak")]
    pub peak: f32,
    /// The days a `HabitGrid` was checked in on (`YYYY-MM-DD`, sorted, at most
    /// [`MAX_CHECKINS`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checkins: Vec<String>,
}

fn default_peak() -> f32 {
    1.0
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
            mode: String::new(),
            peak: default_peak(),
            checkins: Vec::new(),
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
            WidgetKind::MoonSun | WidgetKind::SystemHud => "",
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
            WidgetKind::AudioScope => "Side A",
            WidgetKind::HabitGrid => "Twenty minutes of movement",
            WidgetKind::DayAgenda => {
                "07:30-08:00 Breakfast\n09:00-12:00 Studio session\n13:00-14:00 Lunch\n\
                 18:30-20:00 Show\n21:00-22:00 Wind down"
            }
            WidgetKind::StatusTiles => {
                "Front door: Locked\nLiving room: 21 C\nWasher: Done\nGarage: Closed\n\
                 Plants: Water today\nNAS: Online"
            }
            WidgetKind::BreathPacer => "Breathe with the light",
            WidgetKind::KineticType => {
                "[00:00.00]Light finds the wall\n[00:04.00]Slow and bright\n\
                 [00:08.00]The room breathes in\n[00:12.00]And the song goes on"
            }
        };
        Self {
            kind,
            title: kind.default_title().to_string(),
            text: text.to_string(),
            mode: kind
                .modes()
                .first()
                .map(|m| (*m).to_string())
                .unwrap_or_default(),
            ..Default::default()
        }
    }

    /// The look this widget draws: its `mode` when that is one of its kind's, else the first
    /// (empty for a kind with one look).
    #[must_use]
    pub fn mode_name(&self) -> &'static str {
        let modes = self.kind.modes();
        modes
            .iter()
            .find(|m| **m == self.mode.trim())
            .or_else(|| modes.first())
            .copied()
            .unwrap_or("")
    }

    /// The badge lines of a `StatusTiles` widget: its text's lines, at most [`MAX_TILES`].
    #[must_use]
    pub fn tile(&self, i: usize) -> Option<&str> {
        (i < MAX_TILES).then(|| self.text.lines().nth(i).unwrap_or(""))
    }

    /// Sets badge `i` (its text's line `i`, the lines before it made if missing).
    fn set_tile(&mut self, i: usize, value: &str) -> bool {
        if i >= MAX_TILES || value.contains('\n') {
            return false;
        }
        let mut lines: Vec<String> = self.text.lines().map(str::to_string).collect();
        if lines.len() <= i {
            lines.resize(i + 1, String::new());
        }
        lines[i] = value.trim().to_string();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        self.text = lines.join("\n");
        true
    }

    /// Records a check-in on `date` (`YYYY-MM-DD`); a date starting with `-` takes that day's
    /// check-in away. Keeps the days sorted and the newest [`MAX_CHECKINS`].
    fn check_in(&mut self, date: &str) -> bool {
        let date = date.trim();
        let (remove, day) = match date.strip_prefix('-') {
            Some(d) => (true, d.trim()),
            None => (false, date),
        };
        if !is_date(day) {
            return false;
        }
        if remove {
            self.checkins.retain(|d| d != day);
        } else if !self.checkins.iter().any(|d| d == day) {
            self.checkins.push(day.to_string());
            self.checkins.sort();
            let extra = self.checkins.len().saturating_sub(MAX_CHECKINS);
            self.checkins.drain(..extra);
        }
        true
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
            ["mode"] => Some(ParamValue::Text(self.mode_name().to_string())),
            ["peak"] => Some(ParamValue::Number(f64::from(self.peak))),
            ["color"] => Some(ParamValue::Text(super::device::hex(self.color))),
            ["tile", i] => i
                .parse::<usize>()
                .ok()
                .and_then(|i| self.tile(i))
                .map(|t| ParamValue::Text(t.to_string())),
            ["checkin"] => Some(ParamValue::Text(
                self.checkins.last().cloned().unwrap_or_default(),
            )),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    ///
    /// `reset` restarts the timer whatever number is sent (it counts the restarts). `path` and
    /// `place` are not live values ([`owner_only`]): they answer `None` here, and
    /// `Project::apply_patch` refuses them with `ProjectError::OwnerOnly`.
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
            ["mode"] => Some(self.apply_mode(value)),
            ["peak"] => Some(
                number()
                    .map(|v| self.peak = v.clamp(0.05, 1.0) as f32)
                    .is_some(),
            ),
            ["color"] => Some(match value {
                crate::params::ParamValue::Text(t) => {
                    super::device::from_hex(t).map(|c| self.color = c).is_some()
                }
                _ => false,
            }),
            ["tile", i] => {
                let i = i.parse::<usize>().ok().filter(|i| *i < MAX_TILES)?;
                Some(match value {
                    crate::params::ParamValue::Text(t) => self.set_tile(i, t),
                    _ => false,
                })
            }
            ["checkin"] => Some(match value {
                crate::params::ParamValue::Text(t) => self.check_in(t),
                _ => false,
            }),
            _ => None,
        }
    }

    /// Sets the look by name, or by its place in [`WidgetKind::modes`] when a number comes
    /// (a MIDI fader or an OSC int). A kind with one look refuses every mode.
    fn apply_mode(&mut self, value: &crate::params::ParamValue) -> bool {
        let modes = self.kind.modes();
        let picked = match value {
            crate::params::ParamValue::Text(t) => {
                modes.iter().find(|m| m.eq_ignore_ascii_case(t.trim()))
            }
            other => other
                .as_f64()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .and_then(|v| modes.get(v.round() as usize)),
        };
        picked.map(|m| self.mode = (*m).to_string()).is_some()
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
        // A file, a folder or a place is not a live value: it is read, never written.
        let photos = ParamValue::Text("/photos".into());
        assert_eq!(cfg.apply(&["path"], &photos), None);
        assert_eq!(cfg.param(&["path"]), Some(ParamValue::Text(String::new())));
        let town = ParamValue::Text("Lagos".into());
        assert_eq!(cfg.apply(&["place"], &town), None);
        assert!(cfg.path.is_empty() && cfg.place.is_empty());
        assert!(owner_only(&["path"]) && owner_only(&["place"]) && !owner_only(&["text"]));
        assert!(owner_only_address("/source/todo/path"));
        assert!(owner_only_address("/source/weather/place"));
        assert!(!owner_only_address("/source/todo/text"));
        assert!(!owner_only_address("/surface/path/place"));
        assert!(!owner_only_address("/source//path"));
        assert!(owner_only_refusal("/source/todo/path").starts_with("/source/todo/path names"));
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
            assert!(!kind.label().is_empty() && !kind.description().is_empty());
            assert_eq!(cfg.mode_name(), kind.modes().first().copied().unwrap_or(""));
            let back: WidgetConfig = toml::from_str(&toml::to_string(&cfg).unwrap()).unwrap();
            assert_eq!(back, cfg, "{kind:?}");
        }
        // Only the weather can reach the internet.
        let online: Vec<WidgetKind> = WidgetKind::ALL
            .into_iter()
            .filter(|k| k.supports_internet())
            .collect();
        assert_eq!(online, vec![WidgetKind::WeatherLocal]);
    }

    #[test]
    fn an_old_widget_reads_with_no_mode_full_peak_and_no_check_ins() {
        let cfg: WidgetConfig = toml::from_str("kind = \"audio_scope\"\n").unwrap();
        assert_eq!(cfg.kind, WidgetKind::AudioScope);
        assert!(cfg.mode.is_empty() && cfg.checkins.is_empty());
        assert!((cfg.peak - 1.0).abs() < 1e-6);
        assert_eq!(cfg.mode_name(), "vinyl");
        // Nothing new is written for a widget that does not use it.
        let plain = toml::to_string(&WidgetConfig::preset(WidgetKind::QuoteOfDay)).unwrap();
        assert!(
            !plain.contains("mode") && !plain.contains("checkins"),
            "{plain}"
        );
    }

    #[test]
    fn modes_peak_and_colour_are_live_values() {
        let n = ParamValue::Number;
        let t = |s: &str| ParamValue::Text(s.into());
        let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
        assert_eq!(cfg.param(&["mode"]), Some(t("vinyl")));
        assert_eq!(cfg.apply(&["mode"], &t("Radial")), Some(true));
        assert_eq!(cfg.param(&["mode"]), Some(t("radial")));
        assert_eq!(cfg.apply(&["mode"], &n(3.0)), Some(true));
        assert_eq!(cfg.mode, "vu");
        assert_eq!(cfg.apply(&["mode"], &n(9.0)), Some(false));
        assert_eq!(cfg.apply(&["mode"], &t("disco")), Some(false));
        assert_eq!(cfg.mode, "vu");
        // A mode left from another kind draws the first of this one's.
        cfg.kind = WidgetKind::BreathPacer;
        assert_eq!(cfg.mode_name(), "box");
        let mut quote = WidgetConfig::preset(WidgetKind::QuoteOfDay);
        assert_eq!(quote.apply(&["mode"], &t("vinyl")), Some(false));
        assert_eq!(quote.param(&["mode"]), Some(t("")));
        assert_eq!(quote.apply(&["peak"], &n(0.0)), Some(true));
        assert!((quote.peak - 0.05).abs() < 1e-6);
        assert_eq!(quote.apply(&["peak"], &n(0.5)), Some(true));
        assert_eq!(quote.param(&["peak"]), Some(n(0.5)));
        assert_eq!(quote.apply(&["peak"], &n(f64::INFINITY)), Some(false));
        assert_eq!(quote.apply(&["color"], &t("#ff8000")), Some(true));
        assert_eq!(quote.param(&["color"]), Some(t("#ff8000")));
        assert!((quote.color[1] - 128.0 / 255.0).abs() < 1e-3);
        assert_eq!(quote.apply(&["color"], &t("orange")), Some(false));
        assert_eq!(quote.apply(&["color"], &n(1.0)), Some(false));
    }

    #[test]
    fn tiles_are_set_one_line_at_a_time() {
        let t = |s: &str| ParamValue::Text(s.into());
        let mut cfg = WidgetConfig::preset(WidgetKind::StatusTiles);
        assert_eq!(cfg.param(&["tile", "0"]), Some(t("Front door: Locked")));
        assert_eq!(
            cfg.apply(&["tile", "0"], &t(" Front door: Open ")),
            Some(true)
        );
        assert_eq!(cfg.param(&["tile", "0"]), Some(t("Front door: Open")));
        assert_eq!(cfg.text.lines().count(), 6, "the other badges stay");
        let mut empty = WidgetConfig::preset(WidgetKind::StatusTiles);
        empty.text.clear();
        assert_eq!(empty.param(&["tile", "4"]), Some(t("")));
        assert_eq!(empty.apply(&["tile", "2"], &t("Oven: On")), Some(true));
        assert_eq!(empty.text, "\n\nOven: On");
        assert_eq!(empty.apply(&["tile", "2"], &t("")), Some(true));
        assert_eq!(empty.text, "", "blank badges at the end go");
        assert_eq!(empty.apply(&["tile", "1"], &t("two\nlines")), Some(false));
        assert_eq!(
            empty.apply(&["tile", "1"], &ParamValue::Number(1.0)),
            Some(false)
        );
        assert_eq!(empty.apply(&["tile", "6"], &t("x")), None);
        assert_eq!(empty.apply(&["tile", "x"], &t("x")), None);
        assert_eq!(empty.param(&["tile", "6"]), None);
    }

    #[test]
    fn check_ins_are_dates_kept_sorted_and_capped() {
        let t = |s: &str| ParamValue::Text(s.into());
        let mut cfg = WidgetConfig::preset(WidgetKind::HabitGrid);
        assert_eq!(cfg.param(&["checkin"]), Some(t("")));
        assert_eq!(cfg.apply(&["checkin"], &t("2026-12-14")), Some(true));
        assert_eq!(cfg.apply(&["checkin"], &t("2026-12-12")), Some(true));
        assert_eq!(cfg.apply(&["checkin"], &t("2026-12-14")), Some(true));
        assert_eq!(cfg.checkins, vec!["2026-12-12", "2026-12-14"]);
        assert_eq!(cfg.param(&["checkin"]), Some(t("2026-12-14")));
        assert_eq!(cfg.apply(&["checkin"], &t("-2026-12-14")), Some(true));
        assert_eq!(cfg.checkins, vec!["2026-12-12"]);
        for bad in [
            "2026-02-30",
            "26-12-14",
            "2026-13-01",
            "+026-12-14",
            "today",
        ] {
            assert_eq!(cfg.apply(&["checkin"], &t(bad)), Some(false), "{bad}");
        }
        assert_eq!(
            cfg.apply(&["checkin"], &ParamValue::Bool(true)),
            Some(false)
        );
        assert!(is_date("2024-02-29") && !is_date("2023-02-29") && !is_date("2000-00-10"));
        for day in 0..(MAX_CHECKINS + 5) {
            let date = format!(
                "{}-{:02}-{:02}",
                2000 + day / 300,
                1 + day / 28 % 12,
                1 + day % 28
            );
            cfg.check_in(&date);
        }
        assert_eq!(cfg.checkins.len(), MAX_CHECKINS);
        assert!(cfg.checkins.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(mode_label("478"), "4-7-8");
        assert_eq!(mode_label("other"), "other");
    }
}
