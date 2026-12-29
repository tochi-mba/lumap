//! Ambient: what the room shows when no show is running.
//!
//! An ambient scene is a list of pieces. A piece puts one source on one mapped surface and owns
//! no geometry of its own: it borrows that surface's warp, masks, crop and level as they are
//! now, so a surface that is fitted again takes its ambient piece with it. Pieces are not
//! surfaces, so nothing a show does to surfaces (a cue fading them out, the show maker stacking
//! layers on them, its Dark cue) can switch the ambient scene off.

use super::BlendMode;
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// The ambient scene of a show and when it plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // each is a switch of its own in the show file
pub struct Ambient {
    /// Whether it plays by itself between shows.
    pub enabled: bool,
    /// Quiet seconds after a show ends (or the last GO) before it comes back.
    pub after_seconds: f64,
    /// Seconds it takes to fade in. It leaves faster, so a GO is never late.
    pub fade_seconds: f64,
    /// Minutes over which changes of day part crossfade (default 5 min; 0 swaps at once).
    #[serde(
        default = "default_part_cross_minutes",
        skip_serializing_if = "is_default_part_cross_minutes"
    )]
    pub part_cross_minutes: f64,
    /// Its own brightness, 0 to 1. The show's master does not touch the ambient scene, so a
    /// show that ends with the master down still gives way to it.
    pub level: f64,
    /// What it shows, in draw order.
    pub pieces: Vec<Piece>,
    /// Whether its pieces' sounds are heard: the room's mute.
    pub sound: bool,
    /// How loud its sounds are, 0 to 1.
    pub sound_level: f64,
    /// Whether day-part brackets follow fixed clock hours or today's real sunrise and sunset.
    #[serde(default)]
    pub sun_schedule: crate::sun::SunSchedule,
    /// Geographic coordinates used when `sun_schedule` is [`crate::sun::SunSchedule::Solar`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<crate::sun::SunLocation>,
    /// Adapt ambient contrast, stroke thickness, floor, peak brightness, and warmth to the
    /// measured room light (`camera black` photo or phone remote light sensor).
    #[serde(default, skip_serializing_if = "is_false")]
    pub adapt_to_room_light: bool,
    /// Cohesive style pack applied across all ambient widgets in this scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_pack: Option<crate::style_pack::StylePack>,
    /// Camera-motion room presence wake/rest/dark configuration.
    #[serde(
        default,
        skip_serializing_if = "crate::presence::PresenceConfig::is_empty"
    )]
    pub presence: crate::presence::PresenceConfig,
    /// Whether lumap may light the wall white, then black, by itself while the scene plays, to
    /// see through the camera that the projector still lights what it lit at its scan. Off until
    /// somebody asks for it: it is bright, and everybody in the room sees it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub check_position: bool,
}

/// The hours of the local day a piece is shown in, each 0 to 24. A room in daylight needs
/// bolder pictures than the same room at dusk or after dark, so a scene can hold a piece for
/// each part of the day and the clock picks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hours {
    /// The hour it comes.
    pub from: f64,
    /// The hour it goes: before `from` when it stays over midnight.
    pub until: f64,
}

impl Hours {
    /// Whether `hour` of the day is inside: from `from` up to, not at, `until`, round
    /// midnight when that is how they are set. The same hour twice is the whole day.
    #[must_use]
    pub fn holds(self, hour: f64) -> bool {
        let wrap = |h: f64| {
            if h.is_finite() {
                h.rem_euclid(24.0)
            } else {
                0.0
            }
        };
        let (hour, from, until) = (wrap(hour), wrap(self.from), wrap(self.until));
        if from < until {
            (from..until).contains(&hour)
        } else {
            from <= until || hour >= from || hour < until
        }
    }

    /// The named part of the day with exactly these hours.
    #[must_use]
    pub fn part(self) -> Option<&'static DayPart> {
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        DAY_PARTS
            .iter()
            .find(|p| same(p.hours.from, self.from) && same(p.hours.until, self.until))
    }

    /// What a menu calls them: the part's name, or the hours themselves (`6:30 to 9:00`).
    #[must_use]
    pub fn label(self) -> String {
        let clock = |h: f64| {
            let minutes = if h.is_finite() {
                (h.rem_euclid(24.0) * 60.0).round()
            } else {
                0.0
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let minutes = minutes as u32 % 1440;
            format!("{}:{:02}", minutes / 60, minutes % 60)
        };
        self.part().map_or_else(
            || format!("{} to {}", clock(self.from), clock(self.until)),
            |p| p.label.to_string(),
        )
    }
}

/// A part of the day with a name, to pick hours by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayPart {
    /// The name in the lab and in scripts.
    pub name: &'static str,
    /// The name shown in menus.
    pub label: &'static str,
    /// Its hours.
    pub hours: Hours,
}

const fn part(name: &'static str, label: &'static str, from: f64, until: f64) -> DayPart {
    DayPart {
        name,
        label,
        hours: Hours { from, until },
    }
}

/// The day in eight parts that follow one another without a gap.
pub const DAY_PARTS: [DayPart; 8] = [
    part("dawn", "Dawn", 5.0, 7.0),
    part("morning", "Morning", 7.0, 10.0),
    part("midday", "Midday", 10.0, 13.0),
    part("afternoon", "Afternoon", 13.0, 16.0),
    part("golden", "Golden hour", 16.0, 18.0),
    part("dusk", "Dusk", 18.0, 20.0),
    part("evening", "Evening", 20.0, 23.0),
    part("night", "Night", 23.0, 5.0),
];

/// The part of the day called `name` within a custom slice of eight parts.
#[must_use]
pub fn day_part_at<'a>(parts: &'a [DayPart; 8], name: &str) -> Option<&'a DayPart> {
    parts.iter().find(|p| p.name == name)
}

/// The part of the day called `name`.
#[must_use]
pub fn day_part(name: &str) -> Option<&'static DayPart> {
    DAY_PARTS.iter().find(|p| p.name == name)
}

impl Default for Ambient {
    fn default() -> Self {
        Self {
            enabled: false,
            after_seconds: 20.0,
            fade_seconds: 3.0,
            part_cross_minutes: default_part_cross_minutes(),
            level: 1.0,
            pieces: Vec::new(),
            sound: true,
            sound_level: 0.8,
            sun_schedule: crate::sun::SunSchedule::default(),
            location: None,
            adapt_to_room_light: false,
            style_pack: None,
            presence: crate::presence::PresenceConfig::default(),
            check_position: false,
        }
    }
}

/// One individually addressable sub-layer inside a [`Piece`], rendered in list order above
/// the piece's base source on the same mapped surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PieceLayer {
    /// Unique layer id inside the parent piece.
    pub id: String,
    /// Source rendered for this layer.
    pub source: String,
    /// Layer opacity in `0.0..=1.0`, multiplied by the parent piece opacity.
    #[serde(default = "one")]
    pub opacity: f64,
    /// Compositing mode for this layer.
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Whether this layer is drawn.
    #[serde(default = "yes")]
    pub visible: bool,
}

impl PieceLayer {
    /// Visible opaque layer with normal blending.
    pub fn new(id: &str, source: &str) -> Self {
        Self {
            id: id.to_string(),
            source: source.to_string(),
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            visible: true,
        }
    }
}

/// How an ambient piece responds when a person stands in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeoplePolicy {
    /// Fades out and shows on the nearest free spot, then returns when home is clear.
    StepAside,
    /// Stays in place regardless of people or shadows.
    Stay,
    /// Welcomes shadows without stepping aside.
    ShadowsWelcome,
}

impl PeoplePolicy {
    /// All choices in inspector display order.
    pub const ALL: [Self; 3] = [Self::StepAside, Self::Stay, Self::ShadowsWelcome];

    /// Default policy for a source kind: readable pieces step aside; mapped looks and effects
    /// stay put.
    #[must_use]
    pub const fn default_for(kind: &super::SourceKind) -> Self {
        if kind.is_text_bearing() {
            Self::StepAside
        } else {
            Self::Stay
        }
    }

    /// Plain-English label shown in the piece inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StepAside => "Steps aside when somebody stands in front",
            Self::Stay => "Stays put",
            Self::ShadowsWelcome => "Shadows are welcome",
        }
    }
}

/// One source on one mapped surface, shown while the ambient scene is up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Unique among the pieces.
    pub id: String,
    /// The surface whose place it takes.
    pub surface: String,
    /// The source it shows.
    pub source: String,
    /// Opacity in `[0,1]`.
    #[serde(default = "one")]
    pub opacity: f64,
    /// Compositing mode.
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Shown at all.
    #[serde(default = "yes")]
    pub visible: bool,
    /// The hours of the day it is shown in; all day without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<Hours>,
    /// The sound it makes while it is up, heard from where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<super::ambient_sound::PieceSound>,
    /// True when this piece acts as an ambient backdrop that automatically dims behind
    /// text-bearing pieces (`Clock`, `Notifications`, `DeviceStatus`, `NowPlaying`) on the same
    /// output, regardless of draw order.
    #[serde(default, skip_serializing_if = "is_false")]
    pub backdrop: bool,
    /// Per-piece style pack override (`None` inherits the scene style pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_pack: Option<crate::style_pack::StylePack>,
    /// Optional stacked sub-layers with independent live opacity and blend mode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<PieceLayer>,
    /// The part of its surface it keeps to; the whole surface without. Several pieces share
    /// one surface this way (a clock and a status line on a wall mapped as one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<crate::ambient::zones::Zone>,
    /// How a picture that is not its place's shape sits there. Stretched when the file does
    /// not say.
    #[serde(default, skip_serializing_if = "super::Fit::is_default")]
    pub fit: super::Fit,
    /// More hours it is shown in, besides `hours`: a piece for the morning and the evening.
    /// They count only when `hours` is set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_hours: Vec<Hours>,
    /// Synced clock ticks, minute detents, interval/hour chimes, and event audio for this piece.
    #[serde(
        default,
        skip_serializing_if = "crate::piece_audio::PieceAudioConfig::is_empty"
    )]
    pub audio: crate::piece_audio::PieceAudioConfig,
    /// How this piece responds when someone stands in front (`None` uses
    /// [`PeoplePolicy::default_for`] the source kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people_policy: Option<PeoplePolicy>,
}

fn one() -> f64 {
    1.0
}

fn default_part_cross_minutes() -> f64 {
    5.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_part_cross_minutes(v: &f64) -> bool {
    (*v - 5.0).abs() < 1e-9
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// Every blend mode with the name it has in a show file and over OSC.
const BLEND_NAMES: [(BlendMode, &str); 4] = [
    (BlendMode::Normal, "normal"),
    (BlendMode::Add, "add"),
    (BlendMode::Multiply, "multiply"),
    (BlendMode::Screen, "screen"),
];

fn blend_name(mode: BlendMode) -> &'static str {
    BLEND_NAMES
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or("normal", |(_, name)| name)
}

fn blend_named(value: &ParamValue) -> Option<BlendMode> {
    let ParamValue::Text(text) = value else {
        return None;
    };
    BLEND_NAMES
        .iter()
        .find(|(_, name)| name.eq_ignore_ascii_case(text.trim()))
        .map(|(mode, _)| *mode)
}

/// Whether these hours are exactly this named part of the day.
fn is_part(hours: Hours, part: &DayPart) -> bool {
    hours.part().is_some_and(|p| p.name == part.name)
}

/// The start of the id of a source made for one piece (a clock put on the lamp). Such a source
/// goes when its piece goes; any other source a piece shows is the show's own and stays.
pub const OWN_SOURCE: &str = "ambient-";

/// How long the ambient scene takes to leave at most: a GO must never wait for it.
pub const FASTEST_LEAVE: f64 = 1.0;

impl Piece {
    /// A piece showing `source` on `surface`, fully opaque.
    pub fn new(id: &str, surface: &str, source: &str) -> Self {
        Self {
            id: id.to_string(),
            surface: surface.to_string(),
            source: source.to_string(),
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            visible: true,
            hours: None,
            sound: None,
            backdrop: false,
            style_pack: None,
            layers: Vec::new(),
            zone: None,
            fit: super::Fit::default(),
            more_hours: Vec::new(),
            audio: crate::piece_audio::PieceAudioConfig::default(),
            people_policy: None,
        }
    }

    /// Effective people policy for this piece given its source kind.
    #[must_use]
    pub const fn effective_people_policy(&self, kind: &super::SourceKind) -> PeoplePolicy {
        match self.people_policy {
            Some(p) => p,
            None => PeoplePolicy::default_for(kind),
        }
    }

    /// Every stretch of the day it is shown in; none when it is shown all day.
    #[must_use]
    pub fn spans(&self) -> Vec<Hours> {
        let more = self
            .hours
            .iter()
            .flat_map(|_| self.more_hours.iter().copied());
        self.hours.into_iter().chain(more).collect()
    }

    /// Sets the stretches of the day it is shown in; none means all day.
    pub fn set_spans(&mut self, spans: &[Hours]) {
        self.hours = spans.first().copied();
        self.more_hours = spans.iter().skip(1).copied().collect();
    }

    /// Whether it is set to show in this named part of the day (a piece shown all day is in
    /// none by name).
    #[must_use]
    pub fn in_part(&self, part: &DayPart) -> bool {
        self.spans().iter().any(|h| is_part(*h, part))
    }

    /// Adds this named part of the day to the ones it shows in, or takes it out. With every
    /// part chosen, or none left, it shows all day. Hours written by hand that are no named
    /// part are kept.
    pub fn toggle_part(&mut self, part: &DayPart) {
        let mut spans = self.spans();
        if self.in_part(part) {
            spans.retain(|h| !is_part(*h, part));
        } else {
            spans.push(part.hours);
        }
        if DAY_PARTS
            .iter()
            .all(|p| spans.iter().any(|h| is_part(*h, p)))
        {
            spans.clear();
        }
        self.set_spans(&spans);
    }

    /// Whether it is shown at `hour` of the day; `None` when the hour is not asked about,
    /// and then every piece counts.
    #[must_use]
    pub fn shows_at(&self, hour: Option<f64>) -> bool {
        self.shows_at_with_sun(hour, None)
    }

    /// Like [`Self::shows_at`], resolving named day-part brackets against `solar_parts` when
    /// supplied (fixed hours otherwise).
    #[must_use]
    pub fn shows_at_with_sun(&self, hour: Option<f64>, solar_parts: Option<&[DayPart; 8]>) -> bool {
        match (self.hours, hour) {
            (Some(_), Some(hour)) => self
                .spans()
                .into_iter()
                .any(|hours| crate::sun::resolve_hours(hours, solar_parts).holds(hour)),
            _ => true,
        }
    }
}

impl Ambient {
    /// Returns the eight effective day parts for today: solar brackets when `sun_schedule` is
    /// [`crate::sun::SunSchedule::Solar`] and `today` is `Some`, otherwise [`DAY_PARTS`].
    #[must_use]
    pub fn effective_day_parts(&self, today: Option<crate::sun::SunTimes>) -> [DayPart; 8] {
        match (self.sun_schedule, today) {
            (crate::sun::SunSchedule::Solar, Some(sun)) => crate::sun::day_parts_for_sun(sun),
            _ => DAY_PARTS,
        }
    }
    /// Nothing set up: left out of saved project files.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Finds a piece by id.
    pub fn piece(&self, id: &str) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.id == id)
    }

    /// Adds a piece, or replaces the piece with the same id where it stands, so every other
    /// piece keeps its place and its settings. Returns true when it replaced one.
    pub fn put(&mut self, piece: Piece) -> bool {
        if let Some(old) = self.pieces.iter_mut().find(|p| p.id == piece.id) {
            *old = piece;
            return true;
        }
        self.pieces.push(piece);
        false
    }

    /// Takes a piece out. Returns false when there was none with that id.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.pieces.len();
        self.pieces.retain(|p| p.id != id);
        self.pieces.len() != before
    }

    /// A free piece id derived from `prefix` (`prefix`, `prefix-2`, ...).
    pub fn fresh_id(&self, prefix: &str) -> String {
        let base: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let base = if base.is_empty() {
            "piece".to_string()
        } else {
            base
        };
        if self.piece(&base).is_none() {
            return base;
        }
        (2..self.pieces.len() + 3)
            .map(|n| format!("{base}-{n}"))
            .find(|id| self.piece(id).is_none())
            .unwrap_or(base)
    }

    /// True when any piece has hours of its own, so the time of day matters.
    #[must_use]
    pub fn follows_the_clock(&self) -> bool {
        self.pieces.iter().any(|p| p.hours.is_some())
    }

    /// Seconds the scene takes to leave when a show starts: always a number from 0 to
    /// [`FASTEST_LEAVE`], even for a fade that is not one.
    pub fn leave_seconds(&self) -> f64 {
        if self.fade_seconds.is_finite() {
            self.fade_seconds.clamp(0.0, FASTEST_LEAVE)
        } else {
            FASTEST_LEAVE
        }
    }

    /// Reads `/ambient/...`.
    pub(super) fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        use ParamValue::{Bool, Number};
        match rest {
            ["enabled"] => Some(Bool(self.enabled)),
            ["part_cross_minutes"] => Some(Number(self.part_cross_minutes)),
            ["level"] => Some(Number(self.level)),
            ["sound"] => Some(Bool(self.sound)),
            ["sound_level"] => Some(Number(self.sound_level)),
            ["check_position"] => Some(Bool(self.check_position)),
            ["presence", what] => self.presence.param(what),
            ["style_pack"] => Some(ParamValue::Text(
                self.style_pack
                    .map_or_else(String::new, |p| p.name().to_string()),
            )),
            ["piece", id, "opacity"] => self.piece(id).map(|p| Number(p.opacity)),
            ["piece", id, "visible"] => self.piece(id).map(|p| Bool(p.visible)),
            ["piece", id, "backdrop"] => self.piece(id).map(|p| Bool(p.backdrop)),
            ["piece", id, "blend"] => self
                .piece(id)
                .map(|p| ParamValue::Text(blend_name(p.blend_mode).to_string())),
            ["piece", id, "style_pack"] => self.piece(id).map(|p| {
                ParamValue::Text(
                    p.style_pack
                        .map_or_else(String::new, |sp| sp.name().to_string()),
                )
            }),
            ["piece", id, "layer", lid, what] => {
                let layer = self
                    .piece(id)
                    .and_then(|p| p.layers.iter().find(|l| l.id == *lid))?;
                match *what {
                    "opacity" => Some(Number(layer.opacity)),
                    "visible" => Some(Bool(layer.visible)),
                    "blend" => Some(ParamValue::Text(blend_name(layer.blend_mode).to_string())),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Writes `/ambient/...`. `None`: no such address. `Some(false)`: the value has the wrong
    /// type or is not a finite number.
    pub(super) fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let num = || value.as_f64().filter(|v| v.is_finite());
        match rest {
            ["enabled"] => Some(value.as_bool().map(|v| self.enabled = v).is_some()),
            ["part_cross_minutes"] => Some(
                num()
                    .map(|v| self.part_cross_minutes = v.clamp(0.0, 60.0))
                    .is_some(),
            ),
            ["level"] => Some(num().map(|v| self.level = v.clamp(0.0, 1.0)).is_some()),
            ["sound"] => Some(value.as_bool().map(|v| self.sound = v).is_some()),
            ["sound_level"] => Some(
                num()
                    .map(|v| self.sound_level = v.clamp(0.0, 1.0))
                    .is_some(),
            ),
            ["presence", what] => self.presence.apply(what, value),
            ["check_position"] => Some(value.as_bool().map(|v| self.check_position = v).is_some()),
            ["style_pack"] => match value {
                ParamValue::Text(t) => {
                    let trimmed = t.trim();
                    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
                        self.style_pack = None;
                        Some(true)
                    } else if let Some(pack) = crate::style_pack::StylePack::parse(trimmed) {
                        self.style_pack = Some(pack);
                        Some(true)
                    } else {
                        Some(false)
                    }
                }
                _ => Some(false),
            },
            ["piece", id, what] => {
                let p = self.pieces.iter_mut().find(|p| p.id == *id)?;
                match *what {
                    "opacity" => Some(num().map(|v| p.opacity = v.clamp(0.0, 1.0)).is_some()),
                    "visible" => Some(value.as_bool().map(|v| p.visible = v).is_some()),
                    "backdrop" => Some(value.as_bool().map(|v| p.backdrop = v).is_some()),
                    "blend" => Some(blend_named(value).map(|b| p.blend_mode = b).is_some()),
                    "style_pack" => match value {
                        ParamValue::Text(t) => {
                            let trimmed = t.trim();
                            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
                                p.style_pack = None;
                                Some(true)
                            } else if let Some(pack) = crate::style_pack::StylePack::parse(trimmed)
                            {
                                p.style_pack = Some(pack);
                                Some(true)
                            } else {
                                Some(false)
                            }
                        }
                        _ => Some(false),
                    },
                    _ => None,
                }
            }
            ["piece", id, "layer", lid, what] => {
                let layer = self
                    .pieces
                    .iter_mut()
                    .find(|p| p.id == *id)
                    .and_then(|p| p.layers.iter_mut().find(|l| l.id == *lid))?;
                match *what {
                    "opacity" => Some(num().map(|v| layer.opacity = v.clamp(0.0, 1.0)).is_some()),
                    "visible" => Some(value.as_bool().map(|v| layer.visible = v).is_some()),
                    "blend" => Some(blend_named(value).map(|b| layer.blend_mode = b).is_some()),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "ambient_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ambient_zone_tests.rs"]
mod zone_tests;
