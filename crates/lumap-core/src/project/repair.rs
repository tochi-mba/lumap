//! Putting right, on opening, what a show file can hold that the app later trusts.
//!
//! TOML allows `nan` and `inf`, and a hand edit or a half-copied file can hold a number far
//! outside what lumap ever writes. The app would meet it every frame (a NaN bound ends the
//! program at `clamp`), so opening holds each such number to the range a live change is held
//! to, as a live change is: a value that is not a number becomes the field's default, a number
//! outside the range is held to its nearer end, and a plain sentence says so. The file opens either way; nothing is refused.

use super::params::MIN_CROP;
use super::{Crop, Project, ProjectError, MAX_GO_GUARD};
use crate::beatmap::{MAX_BPM, MIN_BPM};
use std::path::Path;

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
        let mut doc: toml::Table =
            toml::from_str(&text).map_err(|e| ProjectError::Parse(e.to_string()))?;
        super::migrate(&mut doc)?;
        let mut project: Self = doc
            .try_into()
            .map_err(|e: toml::de::Error| ProjectError::Parse(e.to_string()))?;
        project.game.adopt_lamps();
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
            let id = &s.id;
            said.number(
                &format!("Surface {id}'s opacity"),
                &mut s.opacity,
                0.0,
                1.0,
                1.0,
            );
            said.number(
                &format!("Surface {id}'s level"),
                &mut s.level,
                0.0,
                1.0,
                1.0,
            );
            if !crop_fits(&s.crop) {
                said.0.push(format!(
                    "Surface {id}'s crop went outside its picture in the file: it shows the \
                     whole picture now."
                ));
                s.crop = Crop::default();
            }
        }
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
        for song in &mut self.beatmap.songs {
            repair_song(song, &mut said);
        }
        said.0.extend(crate::autoshow::free_own_ids(self));
        said.0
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
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "repair_tests.rs"]
mod tests;
