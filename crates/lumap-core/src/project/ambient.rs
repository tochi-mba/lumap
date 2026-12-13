//! Ambient: what the room shows when no show is running.
//!
//! An ambient scene is a list of pieces. A piece puts one source on one mapped surface and owns
//! no geometry of its own: it borrows that surface's warp, masks, crop and level as they are
//! now, so a surface that is fitted again takes its ambient piece with it. Pieces are not
//! surfaces, so nothing a show does to surfaces (a cue fading them out, the show maker stacking
//! layers on them, its Dark cue) can switch the ambient scene off.

use super::{is_valid_id, BlendMode, Issue, Project, Surface};
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The ambient scene of a show and when it plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ambient {
    /// Whether it plays by itself between shows.
    pub enabled: bool,
    /// Quiet seconds after a show ends (or the last GO) before it comes back.
    pub after_seconds: f64,
    /// Seconds it takes to fade in. It leaves faster, so a GO is never late.
    pub fade_seconds: f64,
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
            level: 1.0,
            pieces: Vec::new(),
            sound: true,
            sound_level: 0.8,
            sun_schedule: crate::sun::SunSchedule::default(),
            location: None,
            adapt_to_room_light: false,
            style_pack: None,
            presence: crate::presence::PresenceConfig::default(),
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
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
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
        }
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
            (Some(hours), Some(hour)) => crate::sun::resolve_hours(hours, solar_parts).holds(hour),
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

    /// Seconds the scene takes to leave when a show starts.
    pub fn leave_seconds(&self) -> f64 {
        self.fade_seconds.clamp(0.0, FASTEST_LEAVE)
    }

    /// Reads `/ambient/...`.
    pub(super) fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        use ParamValue::{Bool, Number};
        match rest {
            ["enabled"] => Some(Bool(self.enabled)),
            ["level"] => Some(Number(self.level)),
            ["sound"] => Some(Bool(self.sound)),
            ["sound_level"] => Some(Number(self.sound_level)),
            ["style_pack"] => Some(ParamValue::Text(
                self.style_pack
                    .map_or_else(String::new, |p| p.name().to_string()),
            )),
            ["piece", id, "opacity"] => self.piece(id).map(|p| Number(p.opacity)),
            ["piece", id, "visible"] => self.piece(id).map(|p| Bool(p.visible)),
            ["piece", id, "backdrop"] => self.piece(id).map(|p| Bool(p.backdrop)),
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
            ["level"] => Some(num().map(|v| self.level = v.clamp(0.0, 1.0)).is_some()),
            ["sound"] => Some(value.as_bool().map(|v| self.sound = v).is_some()),
            ["sound_level"] => Some(
                num()
                    .map(|v| self.sound_level = v.clamp(0.0, 1.0))
                    .is_some(),
            ),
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
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A renamed surface keeps its pieces.
    pub(super) fn surface_renamed(&mut self, old: &str, new: &str) {
        for p in self.pieces.iter_mut().filter(|p| p.surface == old) {
            p.surface = new.to_string();
        }
    }

    /// A renamed source keeps its pieces and layers.
    pub(super) fn source_renamed(&mut self, old: &str, new: &str) {
        for p in &mut self.pieces {
            if p.source == old {
                p.source = new.to_string();
            }
            for layer in &mut p.layers {
                if layer.source == old {
                    layer.source = new.to_string();
                }
            }
        }
    }
}

impl Project {
    /// The pieces that can be drawn now: visible, not fully transparent, on a surface and
    /// with a source that both exist, on an output that is switched on.
    pub fn ambient_pieces(&self) -> Vec<(&Piece, &Surface)> {
        self.ambient_pieces_at(None)
    }

    /// [`Self::ambient_pieces`] at one hour of the day (0 to 24), or `None` for every piece
    /// whatever its hours.
    pub fn ambient_pieces_at(&self, hour: Option<f64>) -> Vec<(&Piece, &Surface)> {
        self.ambient_pieces_at_with_sun(hour, None)
    }

    /// Like [`Self::ambient_pieces_at`], resolving named day-part brackets against `today` when
    /// `self.ambient.sun_schedule` is [`crate::sun::SunSchedule::Solar`].
    pub fn ambient_pieces_at_with_sun(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> Vec<(&Piece, &Surface)> {
        let parts = match (self.ambient.sun_schedule, today) {
            (crate::sun::SunSchedule::Solar, Some(sun)) => Some(crate::sun::day_parts_for_sun(sun)),
            _ => None,
        };
        self.ambient
            .pieces
            .iter()
            .filter(|p| p.visible && p.opacity > 0.0 && p.shows_at_with_sun(hour, parts.as_ref()))
            .filter_map(|p| Some((p, self.surface(&p.surface)?)))
            .filter(|(p, s)| {
                self.source(&p.source).is_some()
                    && self.output(&s.output).is_some_and(|o| o.enabled)
            })
            .collect()
    }

    /// True when the ambient scene would put light on the wall: there is something to draw
    /// and its level is above zero. An ambient scene that cannot is never shown, so the room
    /// is not left black with "ambient" on.
    pub fn ambient_drawable(&self) -> bool {
        self.ambient_drawable_at(None)
    }

    /// [`Self::ambient_drawable`] at one hour of the day.
    pub fn ambient_drawable_at(&self, hour: Option<f64>) -> bool {
        self.ambient_drawable_at_with_sun(hour, None)
    }

    /// [`Self::ambient_drawable_at`] resolving named day parts against `today`.
    pub fn ambient_drawable_at_with_sun(
        &self,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> bool {
        self.ambient.level > 0.0 && !self.ambient_pieces_at_with_sun(hour, today).is_empty()
    }

    /// The show as it is drawn with the ambient scene mixed in by `mix` (0 = the show alone,
    /// 1 = the ambient scene alone). The show's surfaces fade out by `1 - mix`; each piece is
    /// drawn as a copy of its surface with the piece's source, opacity and blend, above
    /// everything, faded in by `mix`; the master moves towards 1 by `mix`, because the ambient
    /// scene has its own level. Blackout is left as it is: it always wins.
    ///
    /// Cues, MIDI, the camera and the music are left out of the copy; it is only for drawing.
    #[must_use]
    pub fn with_ambient(&self, mix: f64) -> Self {
        self.with_ambient_at(mix, None)
    }

    /// [`Self::with_ambient`] with only the pieces shown at one hour of the day.
    #[must_use]
    pub fn with_ambient_at(&self, mix: f64, hour: Option<f64>) -> Self {
        self.with_ambient_at_with_sun(mix, hour, None)
    }

    /// [`Self::with_ambient_at`] resolving named day-part brackets against `today` when supplied.
    #[must_use]
    pub fn with_ambient_at_with_sun(
        &self,
        mix: f64,
        hour: Option<f64>,
        today: Option<crate::sun::SunTimes>,
    ) -> Self {
        let mix = if mix.is_finite() {
            mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut surfaces: Vec<Surface> = self
            .surfaces
            .iter()
            .map(|s| Surface {
                opacity: s.opacity * (1.0 - mix),
                ..s.clone()
            })
            .collect();
        let top = self.surfaces.iter().map(|s| s.z).max().unwrap_or(0);
        let mut next_z = top.saturating_add(1);
        let active = self.ambient_pieces_at_with_sun(hour, today);
        for &(piece, on) in &active {
            let mut masks = on.masks.clone();
            if piece.backdrop {
                masks.extend(backdrop_clear_masks(self, &active, piece, on));
            }
            surfaces.push(Surface {
                id: format!("ambient-piece-{}", piece.id),
                source: piece.source.clone(),
                z: next_z,
                visible: true,
                opacity: piece.opacity.clamp(0.0, 1.0) * mix,
                level: (on.level * self.ambient.level).clamp(0.0, 1.0),
                blend_mode: piece.blend_mode,
                locked: true,
                masks: masks.clone(),
                ..on.clone()
            });
            next_z = next_z.saturating_add(1);
            for layer in &piece.layers {
                if !layer.visible || layer.opacity <= 0.0 || self.source(&layer.source).is_none() {
                    continue;
                }
                surfaces.push(Surface {
                    id: format!("ambient-piece-{}-layer-{}", piece.id, layer.id),
                    source: layer.source.clone(),
                    z: next_z,
                    visible: true,
                    opacity: (piece.opacity * layer.opacity).clamp(0.0, 1.0) * mix,
                    level: (on.level * self.ambient.level).clamp(0.0, 1.0),
                    blend_mode: layer.blend_mode,
                    locked: true,
                    masks: masks.clone(),
                    ..on.clone()
                });
                next_z = next_z.saturating_add(1);
            }
        }
        Self {
            schema_version: self.schema_version,
            name: self.name.clone(),
            blackout: self.blackout,
            master: self.master + (1.0 - self.master) * mix,
            sources: self.sources.clone(),
            outputs: self.outputs.clone(),
            surfaces,
            ..Self::default()
        }
    }

    /// Takes out the pieces whose surface or source is gone, and the sources made for a piece
    /// (ids starting [`OWN_SOURCE`]) that nothing shows any more. Call it in the same edit that
    /// deletes a surface or replaces a piece, so nothing is left dangling. Returns how many
    /// pieces and sources went.
    pub fn tidy_ambient(&mut self) -> usize {
        let before = self.ambient.pieces.len() + self.sources.len();
        let surfaces: HashSet<&str> = self.surfaces.iter().map(|s| s.id.as_str()).collect();
        let sources: HashSet<&str> = self.sources.iter().map(|s| s.id.as_str()).collect();
        let keep: Vec<bool> = self
            .ambient
            .pieces
            .iter()
            .map(|p| surfaces.contains(p.surface.as_str()) && sources.contains(p.source.as_str()))
            .collect();
        let mut keep = keep.into_iter();
        self.ambient.pieces.retain(|_| keep.next().unwrap_or(true));
        for p in &mut self.ambient.pieces {
            p.layers.retain(|l| sources.contains(l.source.as_str()));
        }
        let used: HashSet<String> = self
            .surfaces
            .iter()
            .map(|s| s.source.clone())
            .chain(self.ambient.pieces.iter().flat_map(|p| {
                std::iter::once(p.source.clone()).chain(p.layers.iter().map(|l| l.source.clone()))
            }))
            .collect();
        self.sources
            .retain(|s| !s.id.starts_with(OWN_SOURCE) || used.contains(&s.id));
        before - self.ambient.pieces.len() - self.sources.len()
    }

    /// True when a piece shows this source.
    pub fn ambient_uses_source(&self, id: &str) -> bool {
        self.ambient
            .pieces
            .iter()
            .any(|p| p.source == id || p.layers.iter().any(|l| l.source == id))
    }

    /// Ambient findings. A piece whose surface or source is gone is only a warning: it is
    /// skipped when drawing, and a show must never be refused because of its ambient scene.
    pub(super) fn validate_ambient(&self, issues: &mut Vec<Issue>) {
        let a = &self.ambient;
        let mut seen = HashSet::new();
        for p in &a.pieces {
            if !is_valid_id(&p.id) {
                issues.push(Issue::err(format!(
                    "ambient piece id {:?} must match [A-Za-z0-9_-]+",
                    p.id
                )));
            }
            if !seen.insert(p.id.as_str()) {
                issues.push(Issue::err(format!("duplicate ambient piece id {:?}", p.id)));
            }
            if self.surface(&p.surface).is_none() {
                issues.push(Issue::warn(format!(
                    "ambient piece {:?} sits on unknown surface {:?} and is not shown",
                    p.id, p.surface
                )));
            }
            if self.source(&p.source).is_none() {
                issues.push(Issue::warn(format!(
                    "ambient piece {:?} shows unknown source {:?} and is not shown",
                    p.id, p.source
                )));
            }
            if !p.opacity.is_finite() {
                issues.push(Issue::err(format!(
                    "ambient piece {:?} opacity is not a finite number",
                    p.id
                )));
            }
            let mut layer_ids = HashSet::new();
            for layer in &p.layers {
                if !is_valid_id(&layer.id) {
                    issues.push(Issue::err(format!(
                        "ambient piece {:?} layer id {:?} must match [A-Za-z0-9_-]+",
                        p.id, layer.id
                    )));
                }
                if !layer_ids.insert(layer.id.as_str()) {
                    issues.push(Issue::err(format!(
                        "duplicate layer id {:?} in ambient piece {:?}",
                        layer.id, p.id
                    )));
                }
                if !layer.opacity.is_finite() {
                    issues.push(Issue::err(format!(
                        "ambient piece {:?} layer {:?} opacity is not a finite number",
                        p.id, layer.id
                    )));
                }
                if self.source(&layer.source).is_none() {
                    issues.push(Issue::warn(format!(
                        "ambient piece {:?} layer {:?} shows unknown source {:?} and is not shown",
                        p.id, layer.id, layer.source
                    )));
                }
            }
        }
        for (name, v) in [
            ("after_seconds", a.after_seconds),
            ("fade_seconds", a.fade_seconds),
            ("level", a.level),
        ] {
            if !v.is_finite() || v < 0.0 {
                issues.push(Issue::err(format!(
                    "ambient {name} must be a finite number, zero or more"
                )));
            }
        }
        if a.enabled && !self.ambient_drawable() {
            issues.push(Issue::warn(
                "the ambient scene is switched on but has nothing it can show",
            ));
        }
    }
}

/// Feathered margin subtracted around every text-bearing piece's footprint when drawing a
/// backdrop piece, so overlays, banners, and clocks stay readable regardless of piece order.
const BACKDROP_CLEAR_PAD: f64 = 0.025;
const BACKDROP_CLEAR_FEATHER: f64 = 0.03;

fn warp_outer_quad(warp: &crate::warp::WarpKind) -> crate::warp::Quad {
    match warp {
        crate::warp::WarpKind::Quad(q) => *q,
        crate::warp::WarpKind::Bezier(m) => m.outer_quad(),
    }
}

fn backdrop_clear_masks(
    project: &Project,
    active: &[(&Piece, &Surface)],
    bg_piece: &Piece,
    bg_surface: &Surface,
) -> Vec<crate::mask::Mask> {
    let Ok(bg_h) = warp_outer_quad(&bg_surface.warp).homography() else {
        return Vec::new();
    };
    let mut masks = Vec::new();
    for &(other_piece, other_surface) in active {
        if other_piece.id == bg_piece.id || other_surface.output != bg_surface.output {
            continue;
        }
        let is_text = project
            .source(&other_piece.source)
            .is_some_and(|s| s.kind.is_text_bearing());
        if !is_text {
            continue;
        }
        let corners = warp_outer_quad(&other_surface.warp).corners;
        let mut u = [crate::geom::Vec2::ZERO; 4];
        let mut ok = true;
        for (idx, c) in corners.into_iter().enumerate() {
            match bg_h.unmap(c) {
                Some(mapped) if mapped.is_finite() => u[idx] = mapped,
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        let hx = ((u[1] - u[0]) + (u[2] - u[3])).scale(0.5);
        let ux = if hx.length() > 1e-9 {
            hx.scale(1.0 / hx.length())
        } else {
            crate::geom::Vec2::new(1.0, 0.0)
        };
        let vy = ((u[3] - u[0]) + (u[2] - u[1])).scale(0.5);
        let uy = if vy.length() > 1e-9 {
            vy.scale(1.0 / vy.length())
        } else {
            crate::geom::Vec2::new(0.0, 1.0)
        };
        let pad_x = ux.scale(BACKDROP_CLEAR_PAD);
        let pad_y = uy.scale(BACKDROP_CLEAR_PAD);
        let points = vec![
            u[0] - pad_x - pad_y,
            u[1] + pad_x - pad_y,
            u[2] + pad_x + pad_y,
            u[3] - pad_x + pad_y,
        ];
        let lo = -BACKDROP_CLEAR_FEATHER;
        let hi = 1.0 + BACKDROP_CLEAR_FEATHER;
        let all_left = points.iter().all(|p| p.x < lo);
        let all_right = points.iter().all(|p| p.x > hi);
        let all_above = points.iter().all(|p| p.y < lo);
        let all_below = points.iter().all(|p| p.y > hi);
        if all_left || all_right || all_above || all_below {
            continue;
        }
        masks.push(crate::mask::Mask {
            points,
            feather: BACKDROP_CLEAR_FEATHER,
            subtract: true,
        });
    }
    masks
}

#[cfg(test)]
#[path = "ambient_tests.rs"]
mod tests;
