//! Mote following the room: its pose and mood come from the slow mood of the room
//! ([`MoodState`]: who is there, the hour, the music, being hushed) instead of the show's own.
//!
//! What the room asks for is told to the picture only ([`Editor::tell_last_light`] carries it):
//! the show, its undo history and its file keep the pose and mood they have. A pose or mood set
//! any other way (by hand, a rule, OSC) wins, and Mote stops following until it is switched on
//! again. While a show has the room its cues have Mote. Which Motes follow is not saved.

use super::Editor;
use lumap_core::companion::{MoodInput, MoodState};
use lumap_core::pet::{PetConfig, PetMood, PetPose};
use lumap_core::project::SourceKind;
use std::collections::HashMap;

/// A pose and a mood.
pub type PetLook = (PetPose, PetMood);

/// Seconds Mote keeps a pose and mood before the next, so a mood that hovers between two does
/// not make it fidget. Somebody coming in is greeted at once.
const KEEPS_SECS: f64 = 20.0;

/// Who sets a Mote's pose and mood now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoteSetBy {
    /// The show's own settings, set by hand.
    You,
    /// It follows the room, and a show has the room now.
    Show,
    /// The room's mood; `None` in the moment before the room was first read.
    Room(Option<PetLook>),
}

/// One Mote that follows the room.
#[derive(Debug)]
struct Following {
    /// The pose and mood the show has for it: another one means somebody set it.
    own: PetLook,
    now: MoteSetBy,
    /// When it took the pose and mood it has now.
    since: f64,
}

/// Which Motes follow the room's mood, by source id, and that mood.
#[derive(Debug, Default)]
pub struct MoteMood {
    room: MoodState,
    following: HashMap<String, Following>,
}

fn look_of(pet: &PetConfig) -> PetLook {
    (pet.pose, pet.mood)
}

impl Editor {
    fn pet(&self, id: &str) -> Option<&PetConfig> {
        match &self.project.source(id)?.kind {
            SourceKind::Pet(pet) => Some(pet),
            _ => None,
        }
    }

    /// Lets the room's mood set the pose and mood of the Mote `id`, or stops it.
    pub fn set_mote_follows_room(&mut self, id: &str, on: bool) {
        match self.pet(id).map(look_of).filter(|_| on) {
            Some(own) => {
                self.mote.following.insert(
                    id.to_string(),
                    Following {
                        own,
                        now: MoteSetBy::Room(None),
                        since: 0.0,
                    },
                );
            }
            None => {
                self.mote.following.remove(id);
            }
        }
    }

    /// Who sets the pose and mood of the Mote `id`, as of the last frame.
    #[must_use]
    pub fn mote_set_by(&self, id: &str) -> MoteSetBy {
        self.mote
            .following
            .get(id)
            .map_or(MoteSetBy::You, |f| f.now)
    }

    /// True while a Mote that follows the room is on the wall: one that nobody sees gives no
    /// reason to look through the camera.
    pub(super) fn a_mote_on_the_wall_follows(&self) -> bool {
        self.project
            .surfaces
            .iter()
            .any(|s| s.visible && s.opacity > 0.0 && self.mote.following.contains_key(&s.source))
    }

    /// Reads the room's mood now, and gives each Mote that follows it its pose and mood.
    pub(crate) fn tell_pets(&mut self) -> HashMap<String, PetLook> {
        if self.mote.following.is_empty() {
            return HashMap::new();
        }
        let now = self.sources.time();
        // Calm halves how far the mood swings, for less movement. Mote curled up is the least.
        let room = MoodInput {
            calm: false,
            ..self.room_mood_input(now)
        };
        let show = self.show_has_the_room();
        let mut mote = std::mem::take(&mut self.mote);
        mote.room.tick(now, &room);
        let mood = &mote.room;
        mote.following.retain(|id, f| {
            let Some(own) = self.pet(id).map(look_of) else {
                return false;
            };
            if show {
                (f.own, f.now) = (own, MoteSetBy::Show);
                return true;
            }
            if f.own != own {
                return false;
            }
            let next = (
                mood.suggested_pet_pose(own.0 == PetPose::Walk, &room),
                mood.suggested_pet_mood(),
            );
            let kept = match f.now {
                MoteSetBy::Room(Some(worn)) => {
                    worn == next
                        || ((next.0 == PetPose::Greet) == (worn.0 == PetPose::Greet)
                            && (0.0..KEEPS_SECS).contains(&(now - f.since)))
                }
                _ => false,
            };
            if !kept {
                (f.now, f.since) = (MoteSetBy::Room(Some(next)), now);
            }
            true
        });
        self.mote = mote;
        let following = &self.mote.following;
        following
            .iter()
            .filter_map(|(id, f)| match f.now {
                MoteSetBy::Room(Some(look)) => Some((id.clone(), look)),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "mote_mood_tests.rs"]
mod tests;
