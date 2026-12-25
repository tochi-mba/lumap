//! Putting right, on opening, what a show file can hold that the app later trusts.
//!
//! TOML allows `nan` and `inf`, and a hand edit or a half-copied file can hold a number far
//! outside what lumap ever writes. The app would meet it every frame (a NaN bound ends the
//! program at `clamp`), so opening holds each such number to the range a live change is held
//! to, as a live change is: a value that is not a number becomes the field's default, a number
//! outside the range is held to its nearer end, and a plain sentence says so. The file opens either way; nothing is refused.

use super::params::MIN_CROP;
use super::{ColorAdjust, Crop, Project, ProjectError, SourceKind, MAX_GO_GUARD};
use crate::beatmap::{MAX_BPM, MIN_BPM};
use crate::blend::EdgeBlend;
use crate::warp::{BezierMesh, WarpKind};
use std::path::Path;

/// True when `project` has a hand-sign mapping or hand-gesture rule targeting Blackout.
fn has_hand_sign_blackout(project: &Project) -> bool {
    let by_map = project.camera.map.mappings.iter().any(|m| {
        matches!(m.key, crate::cammap::CamKey::Gesture { .. })
            && crate::camlearn::is_blackout(&m.address)
    });
    let by_rule = project.rules.iter().any(|r| {
        matches!(r.trigger, crate::rules::RuleTrigger::HandGesture { .. })
            && r.actions.iter().any(|a| match a {
                crate::rules::RuleAction::Blackout { .. } => true,
                crate::rules::RuleAction::Param { address, .. } => {
                    crate::camlearn::is_blackout(address)
                }
                _ => false,
            })
    });
    by_map || by_rule
}

/// The sentences of one opening, one per repair.
#[derive(Default)]
struct Said(Vec<String>);

impl Said {
    /// Holds `v` to `lo..=hi` the way a live change is held (`clamp`), and puts `default` in
    /// place of a value that is not a number at all.
    fn number(&mut self, what: &str, v: &mut f64, lo: f64, hi: f64, default: f64) {
        if !v.is_finite() {
            self.0.push(format!(
                "{what} was {v} in the file, not a number: it is {default} now."
            ));
            *v = default;
        } else if !(lo..=hi).contains(v) {
            let held = v.clamp(lo, hi);
            self.0.push(format!(
                "{what} was {v} in the file, outside {lo} to {hi}: it is held to {held} now."
            ));
            *v = held;
        }
    }

    /// Puts `default` in place of a value that is not a number at all, leaving every number
    /// as it is: for a time whose range the app keeps where it uses it.
    fn finite(&mut self, what: &str, v: &mut f64, default: f64) {
        if !v.is_finite() {
            self.0.push(format!(
                "{what} was {v} in the file, not a number: it is {default} now."
            ));
            *v = default;
        }
    }
}

/// True for a crop that keeps inside its source and at least [`MIN_CROP`] each way.
fn crop_fits(c: &Crop) -> bool {
    // Room for the rounding of `1 - x` that the inspector itself writes.
    const SLACK: f64 = 1e-9;
    let side = |at: f64, len: f64| {
        at.is_finite()
            && len.is_finite()
            && (0.0..=1.0 - MIN_CROP).contains(&at)
            && len >= MIN_CROP
            && at + len <= 1.0 + SLACK
    };
    side(c.x, c.w) && side(c.y, c.h)
}

impl Project {
    /// [`Project::from_toml`], and what opening put right, a sentence each (see
    /// [`Project::repair`]).
    pub fn from_toml_repaired(text: &str) -> Result<(Self, Vec<String>), ProjectError> {
        let text = super::widget::repair_widget_sources(text);
        let mut doc: toml::Table = toml::from_str(&text)
            .map_err(|e| ProjectError::Parse(crate::private_parts::toml_error_words(&text, &e)))?;
        super::migrate(&mut doc)?;
        let hand_blackout_field_present = doc
            .get("camera")
            .and_then(toml::Value::as_table)
            .is_some_and(|c| c.contains_key("hand_signs_may_blackout"));
        let mut project: Self = doc.try_into().map_err(|e: toml::de::Error| {
            ProjectError::Parse(crate::private_parts::toml_value_error_words(&e))
        })?;
        if !hand_blackout_field_present && has_hand_sign_blackout(&project) {
            project.camera.hand_signs_may_blackout = true;
        }
        project.game.adopt_lamps();
        crate::stand_in::darken(&mut project);
        let said = project.repair();
        Ok((project, said))
    }

    /// [`Project::load`], and what opening put right, a sentence each.
    pub fn load_repaired(path: &Path) -> Result<(Self, Vec<String>), ProjectError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml_repaired(&text)
    }

    /// Holds every number the app trusts to its range and frees your own ids from the made
    /// show's prefix; returns a sentence per change. A project that needs nothing is unchanged.
    pub fn repair(&mut self) -> Vec<String> {
        let mut said = Said::default();
        said.number("The show's brightness", &mut self.master, 0.0, 1.0, 1.0);
        said.number("The music's volume", &mut self.music_volume, 0.0, 1.0, 1.0);
        let guard = &mut self.go_guard;
        said.number("The GO guard", guard, 0.0, MAX_GO_GUARD, 0.0);
        for s in &mut self.surfaces {
            repair_surface(s, &mut said);
        }
        repair_outputs(&mut self.outputs, &mut said);
        repair_sources(&mut self.sources, &mut said);
        for (name, v, lo, hi, default) in self.companion.numbers_mut() {
            let mut wide = f64::from(*v);
            let what = format!("The companion's {name}");
            said.number(
                &what,
                &mut wide,
                f64::from(lo),
                f64::from(hi),
                f64::from(default),
            );
            #[allow(clippy::cast_possible_truncation)] // in range, held there, or the default
            let back = wide as f32;
            *v = back;
        }
        let mut presence_defaults = crate::presence::PresenceConfig::default();
        let defaults = presence_defaults.numbers_mut().map(|n| *n.1);
        let presence = self.ambient.presence.numbers_mut();
        for ((name, v, lo, hi), default) in presence.into_iter().zip(defaults) {
            let what = format!("Room presence's {name}");
            said.number(&what, v, lo, hi, default);
        }
        let night = self.night_mode.sanitised();
        if night != self.night_mode {
            said.0.push(
                "Night mode had a number outside its range in the file: it is back inside.".into(),
            );
            self.night_mode = night;
        }
        repair_ambient(&mut self.ambient, &mut said);
        repair_cues(&mut self.cues, &mut said);
        repair_soundtrack(&mut self.soundtrack, &mut said);
        for song in &mut self.beatmap.songs {
            repair_song(song, &mut said);
        }
        said.0.extend(super::repair_walk::not_numbers_left(self));
        said.0.extend(crate::autoshow::free_own_ids(self));
        said.0
    }
}

/// A surface's levels and crop, its warp, its corners in its picture, its masks, pins and the
/// places it was made from: a shape with a point that is not a place is put back whole, never
/// half-mended.
fn repair_surface(s: &mut super::Surface, said: &mut Said) {
    let id = s.id.clone();
    let what = format!("Surface {id}'s opacity");
    said.number(&what, &mut s.opacity, 0.0, 1.0, 1.0);
    let what = format!("Surface {id}'s level");
    said.number(&what, &mut s.level, 0.0, 1.0, 1.0);
    if !crop_fits(&s.crop) {
        said.0.push(format!(
            "Surface {id}'s crop went outside its picture in the file: it shows the \
             whole picture now."
        ));
        s.crop = Crop::default();
    }
    let what = format!("Surface {id}'s focus across");
    said.number(&what, &mut s.fit.focus.x, 0.0, 1.0, super::fit::FOCUS.x);
    let what = format!("Surface {id}'s focus down");
    said.number(&what, &mut s.fit.focus.y, 0.0, 1.0, super::fit::FOCUS.y);
    let what = format!("How far surface {id}'s picture was between two fits");
    said.number(&what, &mut s.fit.toward_next, 0.0, 1.0, 0.0);
    repair_warp(&id, &mut s.warp, said);
    if s.source_quad.is_some_and(|q| !all_places(&q)) {
        said.0.push(format!(
            "Surface {id}'s corners in its picture were not all places in the file: it shows \
             its crop now."
        ));
        s.source_quad = None;
    }
    let masks = std::mem::take(&mut s.masks);
    for (n, mut mask) in (1..).zip(masks) {
        if !all_places(&mask.points) {
            said.0.push(format!(
                "Mask {n} of surface {id} had a point that was not a place in the file: that \
                 mask is taken off."
            ));
            continue;
        }
        let what = format!("The soft edge of mask {n} of surface {id}");
        said.finite(&what, &mut mask.feather, 0.0);
        s.masks.push(mask);
    }
    let before = s.pins.len();
    s.pins.retain(|pin| pin.at.is_finite());
    if s.pins.len() != before {
        said.0.push(format!(
            "Surface {id} had a named point that was not a place in the file: it is left out \
             now."
        ));
    }
    if s.made_from
        .as_ref()
        .is_some_and(|m| !all_places(&m.corners))
    {
        said.0.push(format!(
            "Surface {id}'s corners from the scan were not all places in the file: it is \
             no longer tied to the scanned face now."
        ));
        s.made_from = None;
    }
    if s.guessed.as_ref().is_some_and(|g| !all_places(&g.corners)) {
        said.0.push(format!(
            "Surface {id}'s guessed corners were not all places in the file: it no longer says \
             that its shape is a guess."
        ));
        s.guessed = None;
    }
    let anchor_bad = |a: &super::FaceAnchor| !all_places(&a.camera_quad) || !a.area.is_finite();
    if s.face_anchor.as_ref().is_some_and(anchor_bad) {
        said.0.push(format!(
            "Surface {id}'s place in the camera was not a place in the file: it is left out now."
        ));
        s.face_anchor = None;
    }
}

/// True when every point is a place (both coordinates numbers).
fn all_places(points: &[crate::geom::Vec2]) -> bool {
    points.iter().all(|p| p.is_finite())
}

/// A warp with a point that is not a place: a corner-pin covers the whole output again and a
/// mesh lies flat across it with its patches kept.
fn repair_warp(id: &str, warp: &mut WarpKind, said: &mut Said) {
    let fresh = match warp {
        WarpKind::Quad(q) if !all_places(&q.corners) => {
            said.0.push(format!(
                "Surface {id}'s corners were not all places in the file: it covers the whole \
                 output now."
            ));
            WarpKind::default()
        }
        WarpKind::Bezier(b) if !all_places(&b.control_points) => {
            said.0.push(format!(
                "Surface {id}'s mesh points were not all places in the file: its mesh lies flat \
                 across the whole output now."
            ));
            BezierMesh::flat(b.cols, b.rows).map_or_else(|_| WarpKind::default(), WarpKind::Bezier)
        }
        _ => return,
    };
    *warp = fresh;
}

/// An output's blend widths and gamma and its colour: each that is not a number is the
/// neutral value a new output has.
fn repair_outputs(outputs: &mut [super::Output], said: &mut Said) {
    for o in outputs {
        let id = o.id.clone();
        let b = &mut o.blend;
        let edges = [
            ("left", &mut b.left),
            ("right", &mut b.right),
            ("top", &mut b.top),
            ("bottom", &mut b.bottom),
        ];
        for (side, edge) in edges {
            let what = format!("Output {id}'s {side} blend width");
            said.finite(&what, &mut edge.width, 0.0);
        }
        let what = format!("Output {id}'s blend gamma");
        said.finite(&what, &mut b.gamma, EdgeBlend::none().gamma);
        let c = &mut o.color;
        let d = ColorAdjust::default();
        let parts = [
            ("brightness", &mut c.brightness, d.brightness),
            ("contrast", &mut c.contrast, d.contrast),
            ("gamma", &mut c.gamma, d.gamma),
            ("sharpening", &mut c.sharpen, d.sharpen),
        ];
        for (name, v, neutral) in parts {
            said.finite(&format!("Output {id}'s {name}"), v, neutral);
        }
        for ((name, g), neutral) in ["red", "green", "blue"].iter().zip(&mut c.gain).zip(d.gain) {
            said.finite(&format!("Output {id}'s {name} gain"), g, neutral);
        }
    }
}

/// A video's or a sequence's speed, and a sequence's frames a second.
fn repair_sources(sources: &mut [super::Source], said: &mut Said) {
    for s in sources {
        let id = &s.id;
        let (fps, playback) = match &mut s.kind {
            SourceKind::Video { playback, .. } => (None, playback),
            SourceKind::Sequence { fps, playback, .. } => (Some(fps), playback),
            _ => continue,
        };
        let neutral = super::Playback::default().speed;
        said.finite(
            &format!("Source {id}'s speed"),
            &mut playback.speed,
            neutral,
        );
        if let Some(fps) = fps {
            let what = format!("The frames a second of source {id}");
            said.finite(&what, fps, super::default_fps());
        }
    }
}

/// The ambient scene's times, levels, pieces and zones (its presence numbers are done with the
/// rest of the room's).
fn repair_ambient(a: &mut super::Ambient, said: &mut Said) {
    let d = super::Ambient::default();
    said.finite(
        "The ambient scene's wait",
        &mut a.after_seconds,
        d.after_seconds,
    );
    said.finite(
        "The ambient scene's fade",
        &mut a.fade_seconds,
        d.fade_seconds,
    );
    let cross = &mut a.part_cross_minutes;
    said.number(
        "The ambient scene's day-part crossfade",
        cross,
        0.0,
        60.0,
        d.part_cross_minutes,
    );
    said.number(
        "The ambient scene's brightness",
        &mut a.level,
        0.0,
        1.0,
        d.level,
    );
    let loud = &mut a.sound_level;
    said.number("The ambient scene's volume", loud, 0.0, 1.0, d.sound_level);
    for piece in &mut a.pieces {
        let id = piece.id.clone();
        let what = format!("Ambient piece {id}'s opacity");
        said.number(&what, &mut piece.opacity, 0.0, 1.0, 1.0);
        for layer in &mut piece.layers {
            let what = format!("Layer {} of ambient piece {id}'s opacity", layer.id);
            said.number(&what, &mut layer.opacity, 0.0, 1.0, 1.0);
        }
        let Some(z) = piece.zone else { continue };
        if ![z.x, z.y, z.w, z.h].iter().all(|v| v.is_finite()) {
            said.0.push(format!(
                "Ambient piece {id}'s zone was not a place in the file: it takes the whole \
                 surface now."
            ));
            piece.zone = Some(crate::ambient::zones::Zone::new(z.x, z.y, z.w, z.h));
        }
    }
}

/// A cue's fade and follow time: a fade that is not a number is a cut, and a follow time that
/// is not a number waits for GO.
fn repair_cues(cues: &mut [crate::cues::Cue], said: &mut Said) {
    for cue in cues {
        let what = format!("Cue {}'s fade", cue.id);
        said.finite(&what, &mut cue.fade_seconds, 0.0);
        if cue.follow_seconds.is_some_and(|w| !w.is_finite()) {
            said.0.push(format!(
                "Cue {}'s follow time was not a number in the file: it waits for GO now.",
                cue.id
            ));
            cue.follow_seconds = None;
        }
    }
}

/// The music's crossfade, length and song lengths.
fn repair_soundtrack(s: &mut crate::soundtrack::Soundtrack, said: &mut Said) {
    said.finite("The music's crossfade", &mut s.crossfade, 0.0);
    if s.length.is_some_and(|l| !l.is_finite()) {
        said.0.push(
            "The music's length was not a number in the file: it plays to the end now.".into(),
        );
        s.length = None;
    }
    for track in &mut s.tracks {
        let what = format!("The length of {}", track.path);
        said.finite(&what, &mut track.seconds, 0.0);
    }
}

/// A song's tempo, bar and beat times as listening could have heard them.
fn repair_song(song: &mut crate::beatmap::SongBeat, said: &mut Said) {
    let path = song.path.clone();
    if song.bpm != 0.0 && !(song.bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&song.bpm)) {
        said.0.push(format!(
            "The tempo of {path} was {bpm} in the file: it has no tempo now (listen again).",
            bpm = song.bpm
        ));
        song.bpm = 0.0;
    }
    let fine = |t: &f64| t.is_finite() && *t >= 0.0;
    if !song.bars.iter().all(fine) || !song.beats.iter().all(fine) {
        said.0.push(format!(
            "Some bar or beat times of {path} were not times in the file: they are left out."
        ));
        let energy = std::mem::take(&mut song.energy);
        let kept: Vec<(f64, f64)> = song
            .bars
            .iter()
            .copied()
            .zip(energy.into_iter().chain(std::iter::repeat(0.0)))
            .filter(|(t, _)| fine(t))
            .collect();
        (song.bars, song.energy) = kept.into_iter().unzip();
        song.beats.retain(fine);
    }
    let loud = |e: &f64| e.is_finite() && (0.0..=1.0).contains(e);
    if !song.energy.iter().all(loud) {
        said.0.push(format!(
            "Some bars of {path} had a loudness outside 0 to 1 in the file: they are quiet now."
        ));
        for e in song.energy.iter_mut().filter(|e| !loud(e)) {
            *e = 0.0;
        }
    }
    if !crate::song_parts::plausible(&song.parts) {
        said.0.push(format!(
            "The parts of {path} were not in order in the file: they are left out (listen again)."
        ));
        song.parts.clear();
        song.moved_cuts.clear();
    }
    song.moved_cuts
        .retain(|c| c.heard.is_finite() && c.to.is_finite() && c.heard >= 0.0 && c.to >= 0.0);
    song.loudness = song.loudness.filter(|l| l.is_finite());
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "repair_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "repair_shape_tests.rs"]
mod shape_tests;
