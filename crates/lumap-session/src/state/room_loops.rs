//! The wall loops follow the show and the room. Which loops sound, and how loud, is worked
//! out from two things: the show's placed loops (with the sounds its pieces offer them) and the
//! room's audio environment (show mode, sleep, wind-down, Focus, the room's volume). Every frame
//! [`Editor::keep_wall_loops_in_step`] compares those with what the voices were last set from,
//! and sets them again only when one has changed. So going live, a show ending, the room going
//! to sleep, undo and redo, and a show taken in by the playlist, the demo or a saved spot are
//! all heard the same way, without a call at each of them.

use super::{with_audio_rt, with_audio_rt_mut, Editor};
use crate::state::soundboard::SOUNDBOARD_LOOPS_KEY;
use lumap_core::project::Project;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// What a show's wall loop voices were last set from.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallLoopsKey {
    /// The show's placed loops, as saved.
    loops: Option<toml::Value>,
    /// The custom sounds its pieces offer the loops.
    sounds: u64,
    /// The room's part of every loop's level ([`Editor::wall_loops_gain`]).
    gain: u32,
}

/// The custom sounds the show's pieces offer the soundboard, folded into a number.
fn custom_sounds(project: &Project) -> u64 {
    let mut h = DefaultHasher::new();
    for sound in project
        .ambient
        .pieces
        .iter()
        .filter_map(|p| p.sound.as_ref())
    {
        sound.path.hash(&mut h);
    }
    h.finish()
}

impl Editor {
    /// The room's part of a wall loop's level: the audio environment (0 while a show has the
    /// room or the room sleeps, lower in the wind-down, 0 in Focus) times the room's volume (0
    /// when its sound is off).
    pub(crate) fn wall_loops_gain(&self) -> f32 {
        let env = self.effective_audio_env().room_gain_scale(true);
        let master = if self.project.ambient.sound {
            (self.project.ambient.sound_level as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        env * master
    }

    fn wall_loops_key(&self) -> WallLoopsKey {
        WallLoopsKey {
            loops: self.project.extra.get(SOUNDBOARD_LOOPS_KEY).cloned(),
            sounds: custom_sounds(&self.project),
            gain: self.wall_loops_gain().to_bits(),
        }
    }

    /// Whether the voices were last set from what the show and the room are now. Copies
    /// nothing: it runs every frame.
    fn wall_loops_in_step(&self) -> bool {
        let loops = self.project.extra.get(SOUNDBOARD_LOOPS_KEY);
        let sounds = custom_sounds(&self.project);
        let gain = self.wall_loops_gain().to_bits();
        with_audio_rt(self.session_id, |rt| {
            rt.loops_synced_to
                .as_ref()
                .is_some_and(|k| k.loops.as_ref() == loops && k.sounds == sounds && k.gain == gain)
        })
    }

    /// Remembers that the voices were set from what the show and the room are now.
    pub(crate) fn note_wall_loops_synced(&self) {
        let key = self.wall_loops_key();
        with_audio_rt_mut(self.session_id, |rt| rt.loops_synced_to = Some(key));
    }

    /// Sets the wall loop voices again when the show's loops or the room's audio environment
    /// changed since they were last set. The frame calls it (from `tick_ambient`).
    pub(crate) fn keep_wall_loops_in_step(&mut self) {
        if !self.wall_loops_in_step() {
            self.sync_soundboard_audio();
        }
    }
}
