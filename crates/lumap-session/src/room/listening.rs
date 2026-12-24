//! What is happening in the room, for its effects: the sound, the room's colour, and every
//! lamp standing in it with its own trigger.

use super::{signals, LiveSignals, Runtime};
use crate::Editor;
use lumap_core::game::ControllerLocation;
use lumap_vision::room_fx::{ChristmasClock, Lamp, Lamps};
use std::time::Instant;

/// The beat of the song the jukebox is heard playing, at clock time `now` of the room's
/// ear, when the show maker listened to it; `None` while no listened song is heard, so the
/// ear guesses from the level. The jukebox says where a song is only once its sound has been
/// heard and the cues put in step with it, so a song that starts late never beats early.
fn song_beat(editor: &Editor, now: f64) -> Option<signals::KnownBeat> {
    let (track, into) = editor.jukebox.heard_place()?;
    let path = &editor.project.soundtrack.tracks.get(track)?.path;
    let song = editor.project.beatmap.song(path)?;
    signals::known_beat(song, into, now)
}

impl Runtime {
    /// What is happening in the room at `now` for every room source, all but which lamps stand
    /// on each one's projector ([`Self::lamps_on`]) and the Simulated Wall's pointer: the sound
    /// (the louder of the songs and the ambient sound), the triggers and the room's colour.
    pub(super) fn listen(&mut self, editor: &Editor, now: Instant) -> LiveSignals {
        let secs = now
            .saturating_duration_since(*self.born.get_or_insert(now))
            .as_secs_f64();
        let own_level = [editor.jukebox.levels(), editor.ambient_sound.levels()]
            .into_iter()
            .flatten()
            .map(|[l, r]| l.max(r))
            .fold(0.0, f32::max);
        let (level, known) = if own_level >= 0.01 {
            (own_level, song_beat(editor, secs))
        } else if let Some(snap) = editor.last_outside.live_ear {
            let known = (snap.known && snap.place.bpm > 0.0).then(|| {
                let period = 60.0 / snap.place.bpm;
                signals::KnownBeat {
                    beat_at: secs - f64::from(snap.beat_phase) * period,
                    bpm: snap.place.bpm as f32,
                    in_bar: (snap.place.beats.max(0.0).floor() as u64 % 4) as u8,
                    beats: snap.place.beats,
                    bar_energy: Some(snap.bar_energy),
                }
            });
            (snap.peak, known)
        } else if let Some(outside_lvl) = editor.last_outside.level {
            (outside_lvl, None)
        } else {
            (own_level, None)
        };
        self.ear.hear(level, secs);
        self.ear.know(known);
        let date = editor.show_hour().date;
        let mut out = LiveSignals {
            clock: Some(ChristmasClock {
                date,
                // The time it really is: an hour held on the wall holds no midnight back.
                seconds: editor.local_hour() * 3600.0,
            }),
            quiet: editor.is_quiet(),
            room_rgb: editor.game.active_lightbar.map(|c| f32::from(c) / 255.0),
            ..LiveSignals::default()
        };
        self.ear.fill(&mut out, secs);
        // Each lamp has its own trigger (with none chosen, Player 1's: see `state::lamps`).
        let lamps = editor.room_lamps();
        self.triggers
            .retain(|id, _| lamps.iter().any(|l| l.id == *id));
        self.lamps.clear();
        for lamp in lamps {
            let trigger = self.triggers.entry(lamp.id.clone()).or_default();
            trigger.feel(editor.lamp_trigger(&lamp.id, now), secs);
            let (pulse, held) = trigger.now(secs);
            out.trigger_pulse = out.trigger_pulse.max(pulse);
            out.trigger_held = out.trigger_held.max(held);
            // Its place, or where its controller points while it has none.
            let Some(place) = lamp.at else {
                continue;
            };
            let standing = Lamp {
                number: u8::try_from(lamp.number.saturating_sub(1)).unwrap_or(u8::MAX),
                rgb: lamp.rgb.map(|c| f32::from(c) / 255.0),
                trigger: pulse,
                held,
                ..Lamp::default()
            };
            self.lamps.push((standing, place));
        }
        out
    }

    /// The lamps standing on `projector`'s picture, as they were when the room was last
    /// listened to.
    pub(super) fn lamps_on(&self, projector: &str) -> Lamps {
        let on = |(lamp, place): &(Lamp, ControllerLocation)| {
            let at =
                signals::controller_on(place.projector.as_deref(), place.projector_pos, projector);
            at.map(|pos| Lamp { pos, ..*lamp })
        };
        self.lamps.iter().filter_map(on).collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_hour_held_on_the_wall_does_not_hide_the_real_midnight() {
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        e.fixed_clock_secs = Some(5.0);
        e.hold_hour(Some(20.0));
        assert!((e.show_hour().seconds - 72_000.0).abs() < 1.0, "held");
        let heard = Runtime::default().listen(&e, Instant::now());
        assert!((heard.clock.unwrap().seconds - 5.0).abs() < 0.01);
    }
}
