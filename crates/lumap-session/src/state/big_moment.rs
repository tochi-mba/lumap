//! *Big moment now*: a room effect, or a look that has one, does the one thing that makes
//! people look up when somebody asks for it, not when its own clock or the music would bring it.
//!
//! Every way to ask comes through here: the buttons in the editor and in a live show, the `E`
//! key, the phone, a controller or a cue list over `/source/<id>/moment` and `/show/moment`,
//! and a rule. It changes nothing of the show, so it leaves no step in Undo and nothing to
//! save. An effect drawn over several projectors is one effect and is asked as one.
//!
//! Asked again while the last one is still running, an effect finishes that first and the
//! press is let go: a button held down, or a message a hundred times a second, gives one
//! moment after another and never a flicker. Two effects asked at nearly the same time take
//! turns ([`APART`]), so that no more than three flashes a second ever reach a wall; asked as
//! one (`/show/moment`) they flash as one. The thread that draws an effect picks its call up
//! through [`crate::room::moments`]; a look is told in its source, by a count that is never
//! saved ([`lumap_core::project::LookTuning::moment_token`]).

use super::Editor;
use lumap_control::web::RemoteMoment;
use lumap_core::cues::Cue;
use lumap_core::params::ParamValue;
use lumap_core::project::{GeneratorKind, Project, SourceKind};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long an effect is left to do its moment before it can be asked again.
pub const LASTS: Duration = Duration::from_secs(3);
/// How long a look takes for its moment: it tells a little story, and is asked again after it.
const LOOK_LASTS: Duration = Duration::from_millis((GeneratorKind::MOMENT_SECONDS * 1000.0) as u64);
/// The least time between the moments of two effects: at most three in any second.
pub const APART: Duration = Duration::from_millis(340);
/// The address that asks every room effect on the wall at once.
pub const EVERY: &str = "/show/moment";

/// The address that asks the room effect `id`.
#[must_use]
pub fn address(id: &str) -> String {
    format!("/source/{id}/moment")
}

/// The address that asks the room effect a rule names: every one on the wall for none.
#[must_use]
pub fn address_of(effect: &str) -> String {
    match effect.trim() {
        "" => EVERY.to_string(),
        id => address(id),
    }
}

/// Whether `address` asks for a big moment.
#[must_use]
pub fn is_moment(address: &str) -> bool {
    address == EVERY || (address.starts_with("/source/") && address.ends_with("/moment"))
}

/// When each room effect was last asked, or is to have its turn, by source id.
#[derive(Debug, Default)]
pub struct Asked {
    at: HashMap<String, Instant>,
    /// The looks waiting for their scheduled turn.
    looks: Vec<(String, GeneratorKind, Instant)>,
    /// What the cue that is fading in asks for, once it stands.
    cued: Vec<String>,
}

impl Asked {
    /// When source `id` was last asked: a little ahead of now while it waits for its turn.
    #[must_use]
    pub fn asked_at(&self, id: &str) -> Option<Instant> {
        self.at.get(id).copied()
    }

    /// Takes what `cue` asks for: it comes when the cue's look stands on the wall, not while
    /// that is still fading in. The cue before it asks for nothing any more.
    pub(super) fn come_with(&mut self, cue: &Cue) {
        self.cued = cue
            .values
            .iter()
            .filter(|(address, value)| is_moment(address) && value.as_bool() == Some(true))
            .map(|(address, _)| address.clone())
            .collect();
    }

    /// The show was stopped: nothing comes of the cue that was fading in.
    pub(super) fn come_with_none(&mut self) {
        self.cued.clear();
    }

    /// Whether one of `ids` still does its moment of `lasts` at `now`, or waits to.
    fn busy(&self, ids: &[String], lasts: Duration, now: Instant) -> bool {
        ids.iter()
            .filter_map(|id| self.at.get(id))
            .any(|at| now < *at + lasts)
    }

    /// The first time from `now` on that is far enough from every other moment.
    fn turn(&self, now: Instant) -> Instant {
        self.at
            .values()
            .max()
            .map_or(now, |last| now.max(*last + APART))
    }
}

/// What the button of one room effect shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// The source that is asked (one of an effect drawn over several projectors).
    pub id: String,
    /// The effect's name, with the source's id where the show has the same effect twice.
    pub name: String,
    /// What will happen on the wall, in a sentence.
    pub says: &'static str,
    /// It is happening now: a press does nothing until it is over.
    pub busy: bool,
    /// Why a press would show nothing on the wall, when it would not.
    pub cannot: Option<&'static str>,
}

/// The sources that are one thing with source `id`: an effect on every projector it is drawn
/// for, or a look by itself.
fn kin(project: &Project, id: &str) -> Vec<String> {
    let family = crate::room::whole::family(project, id);
    if family.is_empty() {
        vec![id.to_string()]
    } else {
        family
    }
}

impl Editor {
    /// What to show for the big moment of source `id` at `now`: `None` when it is neither a
    /// room effect nor a look, or one that has no such moment.
    #[must_use]
    pub fn moment(&self, id: &str, now: Instant) -> Option<Moment> {
        let source = self.project.source(id)?;
        let (label, says, speed, lasts) = asked_of(&source.kind)?;
        let mut kin = crate::room::whole::family(&self.project, id);
        if kin.is_empty() {
            // A look is drawn by its one source.
            kin.push(id.to_string());
        }
        let twice = self.project.sources.iter().any(|s| {
            !kin.contains(&s.id) && asked_of(&s.kind).is_some_and(|(other, ..)| other == label)
        });
        let cannot = if self.project.blackout {
            Some("The wall is blacked out. End the blackout first.")
        } else if !kin.iter().any(|id| self.shows_on_a_wall(id)) {
            Some("Nothing on the wall shows this effect now. Show it on a surface first.")
        } else if !(speed.is_finite() && speed > 0.0) {
            Some("The effect stands still at speed 0. Raise its speed first.")
        } else {
            None
        };
        Some(Moment {
            id: id.to_string(),
            name: moment_name(label, id, twice),
            says,
            busy: self.moments.busy(&kin, lasts, now),
            cannot,
        })
    }

    /// The big moments that can be asked for on the wall now, in the show's order: one for
    /// each room effect and each look that shows and has one.
    #[must_use]
    pub fn moments_on_the_wall(&self, now: Instant) -> Vec<Moment> {
        let mut done: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for s in &self.project.sources {
            if done.contains(&s.id) {
                continue;
            }
            done.extend(kin(&self.project, &s.id));
            out.extend(self.moment(&s.id, now).filter(|m| m.cannot.is_none()));
        }
        out
    }

    /// [`Self::moments_on_the_wall`] for the phone remote.
    pub(super) fn remote_moments(&self) -> Vec<RemoteMoment> {
        self.moments_on_the_wall(Instant::now())
            .into_iter()
            .map(|m| RemoteMoment {
                id: m.id,
                name: m.name,
                says: m.says.to_string(),
                busy: m.busy,
            })
            .collect()
    }

    /// Asks source `id` for its big moment at `now`. True when it is on its way, false when it
    /// still does the last one. Fails with a sentence when nothing would be seen.
    pub fn call_moment(&mut self, id: &str, now: Instant) -> Result<bool, String> {
        let Some(moment) = self.moment(id, now) else {
            return Err(match self.project.source(id).map(|s| &s.kind) {
                Some(SourceKind::Room { effect, .. }) => {
                    format!("{} has no big moment to ask for.", effect.label())
                }
                Some(SourceKind::Generator { pattern, .. }) => {
                    format!("{} has no big moment to ask for.", pattern.label())
                }
                Some(_) => format!("{id} is not a room effect or a look, so it has no big moment."),
                None => format!("There is no content called {id}."),
            });
        };
        if let Some(why) = moment.cannot {
            return Err(why.to_string());
        }
        if !moment.busy {
            let at = self.moments.turn(now);
            self.put_moment(id, at);
            self.tick_look_moments(now);
        }
        Ok(!moment.busy)
    }

    /// Asks every room effect on the wall for its big moment, all at the same instant. True
    /// when one is on its way, false when all of them still do their last. Fails with a
    /// sentence when no effect on the wall has one.
    pub fn call_every_moment(&mut self, now: Instant) -> Result<bool, String> {
        let on_the_wall = self.moments_on_the_wall(now);
        if on_the_wall.is_empty() {
            return Err(if self.project.blackout {
                "The wall is blacked out. End the blackout first.".into()
            } else {
                "Nothing on the wall has a big moment to ask for.".into()
            });
        }
        let at = self.moments.turn(now);
        let ready: Vec<String> = on_the_wall
            .into_iter()
            .filter(|m| !m.busy)
            .map(|m| m.id)
            .collect();
        for id in &ready {
            self.put_moment(id, at);
        }
        self.tick_look_moments(now);
        Ok(!ready.is_empty())
    }

    /// A press of a button or a key at this computer: asks source `id`, or every effect on the
    /// wall without one, and says on the status line what came of it.
    pub fn press_moment(&mut self, id: Option<&str>, now: Instant) {
        let asked = match id {
            Some(id) => self.call_moment(id, now),
            None => self.call_every_moment(now),
        };
        self.status = match asked {
            Ok(true) => "The big moment is on its way.".into(),
            Ok(false) => "The last big moment is still running. Ask again when it is over.".into(),
            Err(why) => why,
        };
    }

    /// Asks for what the cue that has just faded in asks for.
    pub(super) fn call_cued_moments(&mut self) {
        for address in std::mem::take(&mut self.moments.cued) {
            let segs: Vec<&str> = address.split('/').skip(1).collect();
            self.moment_control(&segs, &ParamValue::Bool(true));
        }
    }

    /// Whether cue `index` brings the big moment of every effect on the wall.
    #[must_use]
    pub fn cue_brings_moment(&self, index: usize) -> bool {
        let cue = self.project.cues.get(index);
        cue.and_then(|c| c.values.get(EVERY))
            .is_some_and(|v| v.as_bool() == Some(true))
    }

    /// Makes cue `index` bring the big moment of every effect on the wall, or not: one step in
    /// Undo.
    pub fn set_cue_brings_moment(&mut self, index: usize, on: bool) -> bool {
        self.edit_named("Big moment with a cue", move |p| {
            if let Some(cue) = p.cues.get_mut(index) {
                if on {
                    cue.values.insert(EVERY.into(), ParamValue::Bool(true));
                } else {
                    cue.values.remove(EVERY);
                }
            }
        })
    }

    /// Gives source `id`, on every projector it is drawn for, its moment at `at`.
    fn put_moment(&mut self, id: &str, at: Instant) {
        let project = &self.project;
        // Sources that have gone take their times with them.
        self.moments.at.retain(|id, _| project.source(id).is_some());
        for id in kin(project, id) {
            self.moments.at.insert(id, at);
        }
        if let Some(SourceKind::Generator { pattern, .. }) = project.source(id).map(|s| &s.kind) {
            if pattern.moment().is_some() {
                self.moments.looks.push((id.to_string(), *pattern, at));
            }
        }
        self.remote_dirty = true;
    }

    /// Gives each look its moment at the time reserved for it.
    pub fn tick_look_moments(&mut self, now: Instant) {
        let mut changed = false;
        for (id, scheduled, at) in std::mem::take(&mut self.moments.looks) {
            if !self.project.blackout && at > now {
                self.moments.looks.push((id, scheduled, at));
                continue;
            }
            if self.project.blackout || now >= at + LOOK_LASTS || !self.shows_on_a_wall(&id) {
                self.moments.at.remove(&id);
                continue;
            }
            if let Some(SourceKind::Generator {
                pattern,
                speed,
                own,
                ..
            }) = self
                .project
                .sources
                .iter_mut()
                .find(|source| source.id == id)
                .map(|source| &mut source.kind)
            {
                if *pattern == scheduled && speed.is_finite() && *speed > 0.0 {
                    own.moment_token = own.moment_token.wrapping_add(1);
                    changed = true;
                    continue;
                }
            }
            self.moments.at.remove(&id);
        }
        if changed {
            self.sync_live_sources();
        }
    }

    /// Handles `/source/<id>/moment` and `/show/moment`; `None` for any other address. A
    /// button's letting go (0) is heard and does nothing. A refusal is said on the status line
    /// and kept for the sender's reply.
    pub(super) fn moment_control(&mut self, segs: &[&str], value: &ParamValue) -> Option<bool> {
        let id = match segs {
            ["show", "moment"] => None,
            ["source", id, "moment"] => Some(*id),
            _ => return None,
        };
        if value.as_bool() == Some(false) {
            return Some(true);
        }
        let now = Instant::now();
        let asked = match id {
            Some(id) => self.call_moment(id, now),
            None => self.call_every_moment(now),
        };
        if let Err(why) = asked {
            let to = id.map_or_else(|| EVERY.to_string(), address);
            self.status.clone_from(&why);
            self.game.dev.said_no = Some((to, why));
            return Some(false);
        }
        Some(true)
    }

    /// Whether anything may show source `id` on a wall now: a surface that is not hidden, the
    /// ambient scene, a room view or something that follows people about.
    pub(crate) fn shows_on_a_wall(&self, id: &str) -> bool {
        let p = &self.project;
        let on_a_surface = p.surfaces.iter().any(|s| {
            s.source == id
                && s.visible
                && s.opacity > 0.0
                && p.output(&s.output).is_some_and(|o| o.enabled)
        });
        let in_the_scene = || {
            self.ambient.showing()
                && p.ambient.pieces.iter().any(|piece| {
                    piece.visible
                        && (piece.source == id
                            || piece.layers.iter().any(|l| l.visible && l.source == id))
                })
        };
        let elsewhere = || {
            p.followers.slots.iter().any(|slot| slot.source == id)
                || p.sources
                    .iter()
                    .any(|s| matches!(&s.kind, SourceKind::RoomView { content } if content == id))
        };
        on_a_surface || in_the_scene() || elsewhere()
    }
}

/// What has a big moment: its name, what will happen, and the speed it runs at. A room effect
/// that has one, and the look that is sung to.
fn asked_of(kind: &SourceKind) -> Option<(&'static str, &'static str, f32, Duration)> {
    match kind {
        SourceKind::Room { effect, speed, .. } => {
            Some((effect.label(), effect.moment()?, *speed, LASTS))
        }
        SourceKind::Generator { pattern, speed, .. } if crate::room_ear::listens(kind) => Some((
            pattern.label(),
            "Every grain leaps up at once and falls back into the pattern.",
            *speed,
            LASTS,
        )),
        SourceKind::Generator { pattern, speed, .. } => {
            Some((pattern.label(), pattern.moment()?, *speed, LOOK_LASTS))
        }
        _ => None,
    }
}

/// What a button calls the effect named `label`, drawn by source `id`.
fn moment_name(label: &str, id: &str, twice: bool) -> String {
    if twice {
        format!("{label} ({id})")
    } else {
        label.to_string()
    }
}

#[cfg(test)]
#[path = "big_moment_tests.rs"]
mod tests;
