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
    /// The hour of the local day (0 to 24) at which pieces marked `morning` take over.
    pub morning_from: f64,
    /// The hour at which pieces marked `day` take over.
    pub day_from: f64,
    /// The hour at which pieces marked `evening` take over.
    pub evening_from: f64,
    /// The hour at which pieces marked `night` take over.
    pub night_from: f64,
    /// What it shows, in draw order.
    pub pieces: Vec<Piece>,
}

/// The part of the day a piece is shown in. A room in daylight needs bolder pictures than the
/// same room at dusk or after dark, so a scene can hold one for each and the clock picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// Whatever the hour.
    #[default]
    Always,
    /// From `morning_from` to `day_from`.
    Morning,
    /// From `day_from` to `evening_from`.
    Day,
    /// From `evening_from` to `night_from`.
    Evening,
    /// From `night_from` to `morning_from`.
    Night,
}

impl When {
    /// Every choice, in menu order.
    pub const ALL: [Self; 5] = [
        Self::Always,
        Self::Morning,
        Self::Day,
        Self::Evening,
        Self::Night,
    ];

    /// The four parts of the day, in the order they come.
    pub const PARTS: [Self; 4] = [Self::Morning, Self::Day, Self::Evening, Self::Night];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "All day",
            Self::Morning => "Morning",
            Self::Day => "Day",
            Self::Evening => "Evening",
            Self::Night => "Night",
        }
    }

    /// The name in files, addresses and the lab.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Morning => "morning",
            Self::Day => "day",
            Self::Evening => "evening",
            Self::Night => "night",
        }
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
    fn is_always(&self) -> bool {
        *self == Self::Always
    }

    /// Whether a piece marked so is shown in `part` of the day; `None` when the hour is not
    /// asked about, and then every piece counts.
    #[must_use]
    pub fn shows(self, part: Option<Self>) -> bool {
        self == Self::Always || part.is_none_or(|p| p == self)
    }
}

impl Default for Ambient {
    fn default() -> Self {
        Self {
            enabled: false,
            after_seconds: 20.0,
            fade_seconds: 3.0,
            level: 1.0,
            morning_from: 6.0,
            day_from: 10.0,
            evening_from: 17.0,
            night_from: 21.0,
            pieces: Vec::new(),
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
    /// The part of the day it is shown in.
    #[serde(default, skip_serializing_if = "When::is_always")]
    pub when: When,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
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
            when: When::Always,
        }
    }
}

impl Ambient {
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

    /// The hour at which a part of the day begins.
    #[must_use]
    pub fn begins(&self, part: When) -> Option<f64> {
        match part {
            When::Always => None,
            When::Morning => Some(self.morning_from),
            When::Day => Some(self.day_from),
            When::Evening => Some(self.evening_from),
            When::Night => Some(self.night_from),
        }
    }

    fn begins_mut(&mut self, part: When) -> Option<&mut f64> {
        match part {
            When::Always => None,
            When::Morning => Some(&mut self.morning_from),
            When::Day => Some(&mut self.day_from),
            When::Evening => Some(&mut self.evening_from),
            When::Night => Some(&mut self.night_from),
        }
    }

    /// The part of the day `hour` (0 to 24, local) falls in: the one that began last, going
    /// back round midnight when none has begun yet today. Two parts set to the same hour leave
    /// the earlier one no time at all.
    #[must_use]
    pub fn part_at(&self, hour: f64) -> When {
        let wrap = |h: f64| {
            if h.is_finite() {
                h.rem_euclid(24.0)
            } else {
                0.0
            }
        };
        let hour = wrap(hour);
        let since = |part: When| (hour - wrap(self.begins(part).unwrap_or(0.0))).rem_euclid(24.0);
        let mut best = When::Morning;
        for part in When::PARTS {
            if since(part) <= since(best) {
                best = part;
            }
        }
        best
    }

    /// True when any piece is marked for the day or the night, so the hour matters.
    #[must_use]
    pub fn follows_the_clock(&self) -> bool {
        self.pieces.iter().any(|p| p.when != When::Always)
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
            [hour] if hour.ends_with("_from") => When::PARTS
                .into_iter()
                .find(|p| hour.strip_suffix("_from") == Some(p.name()))
                .and_then(|p| self.begins(p))
                .map(Number),
            ["piece", id, "opacity"] => self.piece(id).map(|p| Number(p.opacity)),
            ["piece", id, "visible"] => self.piece(id).map(|p| Bool(p.visible)),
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
            [hour] if hour.ends_with("_from") => {
                let part = When::PARTS
                    .into_iter()
                    .find(|p| hour.strip_suffix("_from") == Some(p.name()))?;
                let slot = self.begins_mut(part)?;
                Some(num().map(|v| *slot = v.rem_euclid(24.0)).is_some())
            }
            ["piece", id, what] => {
                let p = self.pieces.iter_mut().find(|p| p.id == *id)?;
                match *what {
                    "opacity" => Some(num().map(|v| p.opacity = v.clamp(0.0, 1.0)).is_some()),
                    "visible" => Some(value.as_bool().map(|v| p.visible = v).is_some()),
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

    /// A renamed source keeps its pieces.
    pub(super) fn source_renamed(&mut self, old: &str, new: &str) {
        for p in self.pieces.iter_mut().filter(|p| p.source == old) {
            p.source = new.to_string();
        }
    }
}

impl Project {
    /// The pieces that can be drawn now: visible, not fully transparent, on a surface and
    /// with a source that both exist, on an output that is switched on.
    pub fn ambient_pieces(&self) -> Vec<(&Piece, &Surface)> {
        self.ambient_pieces_at(None)
    }

    /// [`Self::ambient_pieces`] at one part of the day: `Some(true)` at night, `Some(false)` by
    /// day, `None` for every piece whatever its hours.
    pub fn ambient_pieces_at(&self, part: Option<When>) -> Vec<(&Piece, &Surface)> {
        self.ambient
            .pieces
            .iter()
            .filter(|p| p.visible && p.opacity > 0.0 && p.when.shows(part))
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

    /// [`Self::ambient_drawable`] at one part of the day.
    pub fn ambient_drawable_at(&self, part: Option<When>) -> bool {
        self.ambient.level > 0.0 && !self.ambient_pieces_at(part).is_empty()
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

    /// [`Self::with_ambient`] with only the pieces of one part of the day.
    #[must_use]
    pub fn with_ambient_at(&self, mix: f64, part: Option<When>) -> Self {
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
        for (i, (piece, on)) in self.ambient_pieces_at(part).into_iter().enumerate() {
            surfaces.push(Surface {
                id: format!("ambient-piece-{}", piece.id),
                source: piece.source.clone(),
                z: top
                    .saturating_add(1)
                    .saturating_add(i32::try_from(i).unwrap_or(i32::MAX)),
                visible: true,
                opacity: piece.opacity.clamp(0.0, 1.0) * mix,
                level: (on.level * self.ambient.level).clamp(0.0, 1.0),
                blend_mode: piece.blend_mode,
                locked: true,
                ..on.clone()
            });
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
        let used: HashSet<String> = self
            .surfaces
            .iter()
            .map(|s| s.source.clone())
            .chain(self.ambient.pieces.iter().map(|p| p.source.clone()))
            .collect();
        self.sources
            .retain(|s| !s.id.starts_with(OWN_SOURCE) || used.contains(&s.id));
        before - self.ambient.pieces.len() - self.sources.len()
    }

    /// True when a piece shows this source.
    pub fn ambient_uses_source(&self, id: &str) -> bool {
        self.ambient.pieces.iter().any(|p| p.source == id)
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

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::demo_project;

    fn with_pieces() -> Project {
        let mut p = demo_project();
        let (a, b) = (p.surfaces[0].id.clone(), p.surfaces[1].id.clone());
        let src = p.sources[0].id.clone();
        p.ambient.enabled = true;
        p.ambient.put(Piece::new("one", &a, &src));
        p.ambient.put(Piece::new("two", &b, &src));
        p
    }

    fn patch(address: &str, value: ParamValue) -> ParamPatch {
        ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value,
        }
    }

    #[test]
    fn an_untouched_ambient_scene_is_left_out_of_the_file() {
        let p = demo_project();
        assert!(p.ambient.is_empty());
        assert!(!p.to_toml().unwrap().contains("ambient"));
    }

    #[test]
    fn it_survives_the_file() {
        let mut p = with_pieces();
        p.ambient.level = 0.6;
        p.ambient.pieces[1].blend_mode = BlendMode::Add;
        p.ambient.pieces[1].opacity = 0.5;
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(back.ambient, p.ambient);
    }

    #[test]
    fn a_file_names_only_what_it_changes() {
        let text = format!(
            "{}\n[ambient]\nenabled = true\n[[ambient.pieces]]\nid = \"c\"\nsurface = \"s\"\nsource = \"x\"\n",
            demo_project().to_toml().unwrap()
        );
        let p = Project::from_toml(&text).unwrap();
        assert!(p.ambient.enabled);
        assert_eq!(p.ambient.after_seconds, 20.0);
        assert_eq!(p.ambient.fade_seconds, 3.0);
        assert_eq!(p.ambient.level, 1.0);
        assert_eq!(p.ambient.pieces[0], Piece::new("c", "s", "x"));
    }

    #[test]
    fn putting_a_piece_leaves_the_others_as_they_were() {
        let mut p = with_pieces();
        let before = p.ambient.pieces[0].clone();
        let src = p.sources[1].id.clone();
        let on = p.surfaces[1].id.clone();
        assert!(!p.ambient.put(Piece::new("three", &on, &src)));
        assert_eq!(p.ambient.pieces.len(), 3);
        // the same id replaces in place
        let mut again = Piece::new("two", &on, &src);
        again.opacity = 0.25;
        assert!(p.ambient.put(again.clone()));
        assert_eq!(p.ambient.pieces.len(), 3);
        assert_eq!(p.ambient.pieces[1], again);
        assert_eq!(p.ambient.pieces[0], before);
        assert!(p.ambient.remove("two"));
        assert!(!p.ambient.remove("two"));
        assert_eq!(p.ambient.pieces[0], before);
    }

    #[test]
    fn fresh_ids_do_not_collide() {
        let mut a = Ambient::default();
        assert_eq!(a.fresh_id("lamp clock!"), "lampclock");
        assert_eq!(a.fresh_id("!!"), "piece");
        a.put(Piece::new("clock", "s", "x"));
        a.put(Piece::new("clock-2", "s", "x"));
        assert_eq!(a.fresh_id("clock"), "clock-3");
    }

    #[test]
    fn it_leaves_quickly_however_slowly_it_arrives() {
        let mut a = Ambient::default();
        assert_eq!(a.leave_seconds(), FASTEST_LEAVE);
        a.fade_seconds = 0.2;
        assert_eq!(a.leave_seconds(), 0.2);
        a.fade_seconds = -1.0;
        assert_eq!(a.leave_seconds(), 0.0);
    }

    #[test]
    fn addresses_read_and_write() {
        let mut p = with_pieces();
        for (address, value) in [
            ("/ambient/enabled", ParamValue::Bool(false)),
            ("/ambient/level", ParamValue::Number(0.4)),
            ("/ambient/piece/one/opacity", ParamValue::Number(0.3)),
            ("/ambient/piece/one/visible", ParamValue::Bool(false)),
        ] {
            p.apply_patch(&patch(address, value.clone())).unwrap();
            assert_eq!(
                p.get_param(&ParamAddress::parse(address).unwrap()),
                Some(value),
                "{address}"
            );
        }
        // clamped, and the other piece untouched
        p.apply_patch(&patch("/ambient/level", ParamValue::Number(7.0)))
            .unwrap();
        assert_eq!(p.ambient.level, 1.0);
        assert_eq!(p.ambient.pieces[1].opacity, 1.0);
    }

    #[test]
    fn bad_addresses_and_values_are_refused() {
        let mut p = with_pieces();
        let before = p.clone();
        for (address, value) in [
            ("/ambient/nothing", ParamValue::Bool(true)),
            ("/ambient/piece/missing/opacity", ParamValue::Number(1.0)),
            ("/ambient/piece/one/colour", ParamValue::Number(1.0)),
            ("/ambient/level", ParamValue::Text("loud".into())),
            ("/ambient/enabled", ParamValue::Text("maybe".into())),
            ("/ambient/level", ParamValue::Number(f64::NAN)),
            (
                "/ambient/piece/one/opacity",
                ParamValue::Number(f64::INFINITY),
            ),
        ] {
            assert!(p.apply_patch(&patch(address, value)).is_err(), "{address}");
        }
        assert_eq!(p, before);
        assert_eq!(
            p.get_param(&ParamAddress::parse("/ambient/piece/missing/opacity").unwrap()),
            None
        );
        assert_eq!(
            p.get_param(&ParamAddress::parse("/ambient/piece/one/colour").unwrap()),
            None
        );
    }

    #[test]
    fn cues_never_store_the_ambient_scene() {
        let p = with_pieces();
        assert!(crate::cues::live_addresses(&p)
            .iter()
            .all(|a| !a.starts_with("/ambient")));
    }

    #[test]
    fn only_pieces_that_can_be_drawn_count() {
        let mut p = with_pieces();
        assert_eq!(p.ambient_pieces().len(), 2);
        assert!(p.ambient_drawable());
        p.ambient.pieces[0].visible = false;
        p.ambient.pieces[1].opacity = 0.0;
        assert!(!p.ambient_drawable());
        p.ambient.pieces[0].visible = true;
        p.ambient.pieces[0].surface = "gone".into();
        assert!(!p.ambient_drawable());
        p.ambient.pieces[0].surface = p.surfaces[0].id.clone();
        p.ambient.pieces[0].source = "gone".into();
        assert!(!p.ambient_drawable());
        p.ambient.pieces[0].source = p.sources[0].id.clone();
        assert!(p.ambient_drawable());
        p.ambient.level = 0.0;
        assert!(!p.ambient_drawable());
        p.ambient.level = 1.0;
        let out = p.surfaces[0].output.clone();
        p.output_mut(&out).unwrap().enabled = false;
        p.ambient.pieces[1].surface = p.surfaces[0].id.clone();
        p.ambient.pieces[1].opacity = 1.0;
        assert!(!p.ambient_drawable(), "an output that is off shows nothing");
    }

    #[test]
    fn the_mix_fades_the_show_out_and_the_pieces_in() {
        let mut p = with_pieces();
        p.master = 0.0; // a show that ended with the master down
        p.ambient.level = 0.5;
        p.surfaces[0].level = 0.8;
        p.ambient.pieces[0].opacity = 0.6;
        p.ambient.pieces[0].blend_mode = BlendMode::Screen;
        let n = p.surfaces.len();

        let off = p.with_ambient(0.0);
        assert_eq!(off.master, 0.0);
        assert_eq!(off.surfaces[0].opacity, p.surfaces[0].opacity);
        assert!(off.surfaces[n..].iter().all(|s| s.opacity == 0.0));

        let on = p.with_ambient(1.0);
        assert_eq!(on.master, 1.0);
        assert!(on.surfaces[..n].iter().all(|s| s.opacity == 0.0));
        let piece = &on.surfaces[n];
        assert_eq!(piece.opacity, 0.6);
        assert_eq!(piece.blend_mode, BlendMode::Screen);
        assert_eq!(piece.source, p.ambient.pieces[0].source);
        assert_eq!(piece.warp, p.surfaces[0].warp, "the surface's own shape");
        assert_eq!(piece.masks, p.surfaces[0].masks);
        assert_eq!(piece.output, p.surfaces[0].output);
        assert!(
            (piece.level - 0.4).abs() < 1e-12,
            "surface level x ambient level"
        );
        assert!(on.surfaces[n..]
            .iter()
            .all(|s| s.z > p.surfaces.iter().map(|s| s.z).max().unwrap()));
        assert!(on.surfaces[n + 1].z > piece.z, "pieces keep their order");
        assert!(on.is_valid(), "{:?}", on.validate());

        let half = p.with_ambient(0.5);
        assert_eq!(half.master, 0.5);
        assert_eq!(half.surfaces[0].opacity, p.surfaces[0].opacity * 0.5);
        assert_eq!(half.surfaces[n].opacity, 0.3);
        assert!(half.cues.is_empty() && half.ambient.is_empty());
    }

    #[test]
    fn blackout_stays_and_a_wild_mix_is_tamed() {
        let mut p = with_pieces();
        p.blackout = true;
        assert!(p.with_ambient(1.0).blackout);
        assert_eq!(p.with_ambient(f64::NAN).master, p.master);
        assert_eq!(p.with_ambient(9.0).master, 1.0);
        assert_eq!(
            p.with_ambient(-3.0).surfaces[0].opacity,
            p.surfaces[0].opacity
        );
    }

    #[test]
    fn renaming_keeps_the_pieces() {
        let mut p = with_pieces();
        let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        p.rename_surface(&surface, "front-door").unwrap();
        p.rename_source(&source, "glow").unwrap();
        assert_eq!(p.ambient.pieces[0].surface, "front-door");
        assert!(p.ambient.pieces.iter().all(|x| x.source == "glow"));
        assert_eq!(p.ambient_pieces().len(), 2);
    }

    #[test]
    fn tidying_drops_what_is_broken_and_only_that() {
        use crate::project::{Source, SourceKind};
        let mut p = with_pieces();
        let own = |id: &str| Source {
            id: id.into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        };
        p.sources.push(own("ambient-clock"));
        p.sources.push(own("ambient-orphan"));
        p.sources.push(own("ambient-on-a-surface"));
        p.sources.push(own("spare"));
        p.surfaces[0].source = "ambient-on-a-surface".into();
        let on = p.surfaces[1].id.clone();
        p.ambient.put(Piece::new("clock", &on, "ambient-clock"));
        assert!(p.ambient_uses_source("ambient-clock"));
        assert!(!p.ambient_uses_source("spare"));
        let sound = p.clone();
        assert_eq!(p.tidy_ambient(), 1, "only the orphan");
        assert!(p.source("ambient-orphan").is_none());
        assert_eq!(p.ambient, sound.ambient);
        assert!(p.source("spare").is_some(), "the show's own sources stay");
        assert!(p.source("ambient-on-a-surface").is_some());
        // the surface under two pieces is deleted: they go, and the clock's own source with it
        p.surfaces.retain(|s| s.id != on);
        assert_eq!(p.tidy_ambient(), 3);
        assert_eq!(p.ambient.pieces.len(), 1);
        assert_eq!(p.ambient.pieces[0].id, "one");
        assert!(p.source("ambient-clock").is_none());
        assert_eq!(p.tidy_ambient(), 0);
        assert!(p.validate().is_empty(), "{:?}", p.validate());
    }

    #[test]
    fn validation_warns_about_broken_pieces_and_refuses_bad_ones() {
        let mut p = with_pieces();
        assert!(p.validate().is_empty(), "{:?}", p.validate());
        p.ambient.pieces[0].surface = "gone".into();
        p.ambient.pieces[1].source = "gone".into();
        let issues = p.validate();
        assert!(p.is_valid(), "a broken piece never blocks the show");
        let text: Vec<String> = issues.iter().map(ToString::to_string).collect();
        assert!(
            text.iter().any(|t| t.contains("unknown surface \"gone\"")),
            "{text:?}"
        );
        assert!(
            text.iter().any(|t| t.contains("unknown source \"gone\"")),
            "{text:?}"
        );
        assert!(
            text.iter().any(|t| t.contains("nothing it can show")),
            "{text:?}"
        );

        let mut p = with_pieces();
        p.ambient.pieces[1].id = "one".into();
        assert!(!p.is_valid());
        let mut p = with_pieces();
        p.ambient.pieces[0].id = "no spaces".into();
        assert!(!p.is_valid());
        let mut p = with_pieces();
        p.ambient.pieces[0].opacity = f64::NAN;
        assert!(!p.is_valid());
        for set in [
            (|a: &mut Ambient| a.after_seconds = -1.0) as fn(&mut Ambient),
            |a| a.fade_seconds = f64::NAN,
            |a| a.level = f64::INFINITY,
        ] {
            let mut p = with_pieces();
            set(&mut p.ambient);
            assert!(!p.is_valid());
        }
    }

    #[test]
    fn the_clock_picks_the_part_of_the_day() {
        let a = Ambient::default();
        for (hour, part) in [
            (6.0, When::Morning),
            (9.99, When::Morning),
            (10.0, When::Day),
            (16.5, When::Day),
            (17.0, When::Evening),
            (20.99, When::Evening),
            (21.0, When::Night),
            (0.0, When::Night),
            (5.99, When::Night),
            (24.0 + 12.0, When::Day),
            (f64::NAN, When::Night),
        ] {
            assert_eq!(a.part_at(hour), part, "{hour}");
        }
        // Hours in any order still give each part the time from its own hour to the next.
        let odd = Ambient {
            morning_from: 22.0,
            day_from: 2.0,
            evening_from: 2.0,
            night_from: 12.0,
            ..Ambient::default()
        };
        assert_eq!(odd.part_at(23.0), When::Morning);
        assert_eq!(odd.part_at(1.0), When::Morning);
        assert_eq!(
            odd.part_at(3.0),
            When::Evening,
            "day has no time of its own"
        );
        assert_eq!(odd.part_at(13.0), When::Night);
        assert_eq!(a.begins(When::Always), None);

        assert!(When::Always.shows(None) && When::Always.shows(Some(When::Night)));
        assert!(When::Day.shows(None) && When::Day.shows(Some(When::Day)));
        assert!(!When::Day.shows(Some(When::Evening)) && !When::Night.shows(Some(When::Morning)));
        let mut labels: Vec<&str> = When::ALL.iter().map(|w| w.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 5);
        assert_eq!(
            When::PARTS.map(When::name),
            ["morning", "day", "evening", "night"]
        );
        assert_eq!(When::Always.name(), "always");
    }

    #[test]
    fn a_scene_holds_a_piece_for_each_part_of_the_day() {
        let mut p = demo_project();
        let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        assert!(!p.ambient.follows_the_clock());
        for part in When::PARTS {
            p.ambient.put(Piece {
                when: part,
                ..Piece::new(part.name(), &surface, &source)
            });
        }
        assert!(p.ambient.follows_the_clock());
        let ids = |p: &Project, part| -> Vec<String> {
            p.ambient_pieces_at(part)
                .iter()
                .map(|(piece, _)| piece.id.clone())
                .collect()
        };
        assert_eq!(ids(&p, None), ["morning", "day", "evening", "night"]);
        assert_eq!(ids(&p, Some(When::Evening)), ["evening"]);
        assert!(p.ambient_drawable_at(Some(When::Night)));
        let drawn = p.with_ambient_at(1.0, Some(When::Night));
        assert!(drawn.surface("ambient-piece-night").is_some());
        assert!(drawn.surface("ambient-piece-day").is_none());
        // Nothing for the morning: then there is nothing to draw, and ambient is not shown black.
        p.ambient.remove("morning");
        assert!(!p.ambient_drawable_at(Some(When::Morning)) && p.ambient_drawable());

        // The hours are parameters; a piece's part of the day is saved only when it is set.
        let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());
        p.apply_patch(&patch("/ambient/night_from", ParamValue::Number(21.5)))
            .unwrap();
        assert_eq!(
            get(&p, "/ambient/night_from"),
            Some(ParamValue::Number(21.5))
        );
        p.apply_patch(&patch("/ambient/morning_from", ParamValue::Number(30.0)))
            .unwrap();
        assert_eq!(
            get(&p, "/ambient/morning_from"),
            Some(ParamValue::Number(6.0))
        );
        assert_eq!(
            get(&p, "/ambient/evening_from"),
            Some(ParamValue::Number(17.0))
        );
        assert_eq!(get(&p, "/ambient/always_from"), None);
        let text = p.to_toml().unwrap();
        assert!(text.contains("when = \"night\""), "{text}");
        for piece in &mut p.ambient.pieces {
            piece.when = When::Always;
        }
        assert!(!p.to_toml().unwrap().contains("when ="));
    }
}
