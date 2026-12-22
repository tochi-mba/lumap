//! Per-session room mood, attention, wake/sleep lifecycle, and simulated-evening tests split
//! from `companion_runtime.rs` so every module stays compact (`<= 1000` lines).

use super::super::notify::with_manners;
use super::super::Editor;
use lumap_core::companion::{
    project_film_playing, AttentionMode, AttentionOutput, CompanionMood, CompanionTurn,
    CreatureLife, CreatureLifeInput, MoodInput, MoodOutput,
};
use lumap_core::presence::PresenceState;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

#[derive(Debug, Default)]
pub(super) struct CompanionLife {
    pub(super) engine: CreatureLife,
    pub(super) auto_asleep: bool,
    pub(super) last_activity_seen: Option<Instant>,
    pub(super) last_activity_secs: f64,
    pub(super) last_tell_turn_id: u64,
    pub(super) prev_presence: Option<PresenceState>,
    pub(super) hand_pos: Option<[f32; 2]>,
    pub(super) last_att: AttentionOutput,
    pub(super) last_mood: MoodOutput,
    pub(super) last_calm: bool,
    pub(super) last_film: bool,
}

fn life_store() -> &'static Mutex<HashMap<u64, CompanionLife>> {
    static STORE: OnceLock<Mutex<HashMap<u64, CompanionLife>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn life_with<R>(sid: u64, f: impl FnOnce(&CompanionLife) -> R) -> R {
    let guard = life_store().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = guard.get(&sid) {
        f(entry)
    } else {
        f(&CompanionLife::default())
    }
}

pub(super) fn life_with_mut<R>(sid: u64, f: impl FnOnce(&mut CompanionLife) -> R) -> R {
    let mut guard = life_store().lock().unwrap_or_else(PoisonError::into_inner);
    f(guard.entry(sid).or_default())
}

impl Editor {
    pub(super) fn wake_companion_if_needed(&mut self, now_secs: f64) -> bool {
        let tell_id = self.companion.tell.turns.back().map_or(0, |t| t.id);
        let turn_active = !matches!(self.companion.turn.turn, CompanionTurn::Idle);
        let has_speech = self.companion.speech.is_some();
        let person_seen = self.companion.camera_person.is_some() || self.presence.seeing_someone;
        let presence = self.presence_look();
        let hushed = with_manners(self.session_id, |m| m.is_hushed(now_secs));
        let quiet = self.companion.tell.is_quiet() || hushed;
        let last_act = self.companion.last_activity_at;

        let (spoken_to, should_wake) = life_with_mut(self.session_id, |life| {
            let tell_changed = tell_id != life.last_tell_turn_id;
            let bumped = last_act.is_some() && last_act != life.last_activity_seen;
            let spoken = tell_changed || turn_active || has_speech || bumped;
            if spoken || person_seen {
                life.last_activity_secs = now_secs;
            }
            life.last_tell_turn_id = tell_id;
            life.last_activity_seen = last_act;
            let greeting = presence.state == PresenceState::Greeting;
            let greeting_edge = greeting && life.prev_presence != Some(PresenceState::Greeting);
            life.prev_presence = Some(presence.state);
            let wake_person = life.auto_asleep && (person_seen || greeting) && !quiet;
            let wake = spoken || wake_person || (greeting && !quiet);
            if wake && (greeting_edge || self.companion.mood == CompanionMood::Sleepy) {
                life.engine.mood.trigger_wake_stretch(now_secs);
            }
            (spoken, wake)
        });
        if should_wake && self.companion.mood == CompanionMood::Sleepy {
            let base = self.companion.turn.base_mood;
            self.companion.mood = if base == CompanionMood::Sleepy {
                CompanionMood::Neutral
            } else {
                base
            };
            life_with_mut(self.session_id, |l| l.auto_asleep = false);
        }
        spoken_to
    }

    /// What the slow mood of the room's creatures is read from now, the companion's and Mote's
    /// alike. Whether a film plays depends on the projector, so it is left false here.
    pub(crate) fn room_mood_input(&self, now_secs: f64) -> MoodInput {
        let hour = self
            .scene_hour()
            .map(|h| h as f32)
            .or(Some(self.local_hour() as f32));
        let pulse = self.sources.audio_pulse();
        let quiet = self.companion.tell.is_quiet()
            || with_manners(self.session_id, |m| m.is_hushed(now_secs));
        let calm = self.is_focus_active()
            || self.night_status().active
            || self.companion.tell.focus_mode
            || quiet;
        MoodInput {
            presence: self.presence_look().state,
            hour,
            audio_env: pulse.env,
            beat_hit: pulse.beat_hit,
            known_beat: self.sources.song_place().is_some(),
            talked_to: !matches!(self.companion.turn.turn, CompanionTurn::Idle)
                || self.companion.speech.is_some(),
            hushed: quiet,
            calm,
            film_playing: false,
        }
    }

    pub(super) fn tick_companion_life(&self, now_secs: f64, out_id: Option<&str>) {
        let room = self.room_mood_input(now_secs);
        let owner = self.stage_state().owner;
        let film_playing = project_film_playing(
            &self.project,
            out_id,
            owner == super::super::stage::WallOwner::Show,
            owner == super::super::stage::WallOwner::Ambient,
            self.show_paused(),
        );
        let own_words_pos = (self.companion.speech.is_some() || self.companion.card.is_some())
            .then(|| {
                out_id.and_then(|id| self.companion_bubble_rect(id)).map_or(
                    [
                        self.companion.position[0],
                        (self.companion.position[1] - 0.14).max(0.08),
                    ],
                    |r| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5],
                )
            });
        let game_ball = self.game.arcade.as_ref().and_then(|g| {
            let guard = g.lock().ok()?;
            let hud = guard.hud();
            (!hud.waiting_launch && !hud.game_over).then_some([guard.paddle_x(), 0.52])
        });
        let mode = if self.companion.mood == CompanionMood::Sleepy {
            AttentionMode::Sleeping
        } else if matches!(self.companion.turn.turn, CompanionTurn::Thinking { .. }) {
            AttentionMode::Thinking
        } else if matches!(
            self.companion.turn.turn,
            CompanionTurn::Listening | CompanionTurn::Heard { .. }
        ) {
            AttentionMode::Listening
        } else {
            AttentionMode::Normal
        };
        let speaker_pos = self
            .companion
            .turn
            .speaker_pos
            .or(self.companion.camera_person)
            .or(self.companion.last_person_pos);
        let (self_pos, person_pos) = (self.companion.position, self.companion.camera_person);
        life_with_mut(self.session_id, |life| {
            let (mood_out, att_out) = life.engine.tick(
                now_secs,
                &self.project,
                out_id,
                &CreatureLifeInput {
                    self_pos,
                    mode,
                    presence: room.presence,
                    hour: room.hour,
                    audio_env: room.audio_env,
                    beat_hit: room.beat_hit,
                    known_beat: room.known_beat,
                    talked_to: room.talked_to,
                    hushed: room.hushed,
                    calm: room.calm,
                    film_playing,
                    speaker_pos,
                    hand_pos: life.hand_pos,
                    game_ball,
                    person_pos,
                    own_words_pos,
                },
            );
            (life.last_mood, life.last_att) = (mood_out, att_out);
            (life.last_calm, life.last_film) = (room.calm, film_playing);
        });
    }

    pub(super) fn life_render_look(&self) -> LifeRenderLook {
        let (att, mood, calm, film_playing) = life_with(self.session_id, |l| {
            (l.last_att, l.last_mood, l.last_calm, l.last_film)
        });
        let look_dir = self
            .companion
            .turn_effects
            .gaze_target
            .map_or(att.look_dir, |p| {
                [
                    ((p[0] - self.companion.position[0]) * 4.0).clamp(-1.0, 1.0),
                    ((p[1] - self.companion.position[1]) * 4.0).clamp(-1.0, 1.0),
                ]
            });
        let tile_h = self.companion.screen_size[1].max(0.18);
        let jolt_y = -att.jolt * 0.004;
        let motion_offset = [
            (mood.sway[0] / tile_h).clamp(-0.020, 0.020),
            ((mood.sway[1] + mood.posture_y + jolt_y) / tile_h).clamp(-0.018, 0.018),
        ];
        LifeRenderLook {
            look_dir,
            motion_offset,
            warmth: mood.warmth,
            blinking: att.blinking,
            beat_nod: mood.beat_nod,
            posture: (mood.posture + att.jolt * 0.4).clamp(-1.0, 1.0),
            calm,
            film_playing,
        }
    }
}

pub(super) struct LifeRenderLook {
    pub(super) look_dir: [f32; 2],
    pub(super) motion_offset: [f32; 2],
    pub(super) warmth: f32,
    pub(super) blinking: bool,
    pub(super) beat_nod: f32,
    pub(super) posture: f32,
    pub(super) calm: bool,
    pub(super) film_playing: bool,
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::ambient_presence::PresenceReading;
    use crate::state::companion_tell::TellFrom;
    use lumap_core::companion::CompanionCommand;
    use lumap_core::project::{
        demo_project, ClockFace, Piece, Playback, Source, SourceKind, OWN_SOURCE,
    };
    use std::time::Duration;

    #[test]
    #[allow(clippy::too_many_lines, clippy::float_cmp)]
    fn simulated_evening_wakes_on_speech_and_greeting_looks_at_new_clock_and_restores_say_mood() {
        let mut e = Editor::new(demo_project(), None);
        e.companion_settings(|c| {
            c.enabled = true;
            c.idle_sleep_seconds = 5.0;
        });
        e.project.ambient.presence.enabled = true;
        e.project.ambient.presence.wake_secs = 0.0;
        e.project.ambient.presence.rest_after_secs = 20.0;
        e.project.ambient.presence.dark_after_secs = 40.0;
        let t0 = Instant::now();
        e.tick_companion(t0, 0.0, None);

        // Say with Happy mood restores Neutral when speech ends (moods never stick).
        e.apply_companion_command(CompanionCommand::Say {
            text: "Good evening!".into(),
            mood: Some(CompanionMood::Happy),
            duration: Some(1.0),
            speak: Some(false),
        });
        assert_eq!(e.companion.mood, CompanionMood::Happy);
        e.tick_companion(t0 + Duration::from_secs(2), 2.0, None);
        assert_eq!(e.companion.mood, CompanionMood::Neutral);

        // Idle sleep sets Sleepy, then typed message wakes immediately.
        e.tick_companion(t0 + Duration::from_secs(8), 8.0, None);
        assert_eq!(e.companion.mood, CompanionMood::Sleepy);
        assert!(e
            .tell_companion("what time is it", TellFrom::Lumap)
            .is_some());
        e.tick_companion(t0 + Duration::from_secs(9), 9.0, None);
        assert_ne!(
            e.companion.mood,
            CompanionMood::Sleepy,
            "never asleep when spoken to"
        );

        // Room rests -> Greeting wakes with stretch.
        e.feed_presence(
            10.0,
            Some(PresenceReading {
                motion: 0.0,
                at: None,
            }),
        );
        e.feed_presence(
            35.0,
            Some(PresenceReading {
                motion: 0.0,
                at: None,
            }),
        );
        e.tick_companion(t0 + Duration::from_secs(35), 35.0, None);
        assert_eq!(e.companion.mood, CompanionMood::Sleepy);
        e.feed_presence(
            36.0,
            Some(PresenceReading {
                motion: 0.5,
                at: Some([0.3, 0.5]),
            }),
        );
        assert_eq!(e.presence_state(), PresenceState::Greeting);
        e.tick_companion(t0 + Duration::from_secs(37), 36.1, None);
        assert_ne!(e.companion.mood, CompanionMood::Sleepy);
        assert!(life_with(e.session_id, |l| l.last_mood.wake_stretch > 0.1));

        // Put up a clock on the right and companion turns to look within 0.5 s.
        let sid = e.project.surfaces[0].id.clone();
        e.project.sources.push(Source {
            id: format!("{OWN_SOURCE}clock-test"),
            kind: SourceKind::Clock {
                face: ClockFace::Digital,
                seconds: false,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: true,
            },
        });
        let mut clock = Piece::new("clock-test", &sid, &format!("{OWN_SOURCE}clock-test"));
        clock.zone = Some(lumap_core::ambient::zones::Zone {
            x: 0.80,
            y: 0.10,
            w: 0.18,
            h: 0.15,
        });
        e.project.ambient.pieces.push(clock);
        e.companion.position = [0.2, 0.5];
        for step in 1..=6 {
            e.tick_companion(
                t0 + Duration::from_millis(36_100 + step * 60),
                36.1 + step as f64 * 0.06,
                None,
            );
        }
        let render = e.companion.shared.lock().unwrap().clone();
        assert!(
            render.look_dir[0] > 0.5,
            "expected companion to look right at new clock: {render:?}"
        );

        // Film playback suppresses flicker and idle motion cleanly.
        let surf_src = e.project.surfaces[0].source.clone();
        if let Some(s) = e.project.sources.iter_mut().find(|s| s.id == surf_src) {
            s.kind = SourceKind::Video {
                path: "movie.mp4".into(),
                playback: Playback::default(),
            };
        }
        e.tick_companion(t0 + Duration::from_secs(38), 38.0, None);
        let film_render = e.companion.shared.lock().unwrap().clone();
        assert!(film_render.film_playing);
        assert_eq!(film_render.motion_offset, [0.0, 0.0]);
        assert_eq!(film_render.beat_nod, 0.0);
    }
}
