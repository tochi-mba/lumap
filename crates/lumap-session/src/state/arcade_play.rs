//! Playing the built-in game from the editor: steering it with the pointer on the canvas,
//! pausing it while the map tools are out, its sound effects' mute and volume, the editor's
//! focus let go of when it starts, and giving the wall back when it ends.

use super::stage::StageTarget;
use super::Editor;
use lumap_core::arcade::ArcadeInput;
use std::time::Instant;

#[path = "game_pause.rs"]
pub mod game_pause;

impl Editor {
    /// Whether the running built-in game is held still.
    #[must_use]
    pub fn builtin_game_paused(&self) -> bool {
        self.builtin_game_active() && self.game.paused
    }

    /// Holds the running built-in game still, or lets it go on. With no game running it does
    /// nothing. A blackout holds the game still and refuses to resume until blackout lifts.
    /// Resuming while waiting for a quiet phone gives that phone's seat back at once so the
    /// resume sticks.
    pub fn pause_builtin_game(&mut self, paused: bool) {
        if !self.builtin_game_active() {
            return;
        }
        if !paused && self.project.blackout {
            self.game.paused = true;
            self.status = format!("{} stays paused during blackout", self.builtin_game_title());
            return;
        }
        if !paused
            && self
                .waiting_for_players()
                .is_some_and(super::game_players::AwayPlayers::is_phone)
        {
            self.clear_game_pause_actor();
            self.play_on_without();
            return;
        }
        let waited = paused && self.stop_waiting();
        let took_over = paused && self.owner_takes_phone_pause();
        if self.game.paused == paused && !waited && !took_over {
            return;
        }
        self.clear_game_pause_actor();
        self.game.paused = paused;
        if paused {
            self.status = format!(
                "{} paused: Resume game to play on, or Exit to wall",
                self.builtin_game_title()
            );
        } else {
            self.game.release_focus = true;
            self.status = format!("{} resumed", self.builtin_game_title());
        }
    }

    /// Steers the running game's paddle (or cursor, which also goes up and down) to where the
    /// pointer is on the editor's canvas, which shows output `output_id`: `norm` is the point
    /// in that output, 0 to 1 across and down.
    /// `launch` launches a waiting ball as well. It is handed to the frame's one step of the
    /// game, not a step of its own. Returns whether it steered: not with no game running, a
    /// paused one, or a point off the one surface the game is played on.
    pub fn steer_builtin_game_from_canvas(
        &mut self,
        output_id: &str,
        norm: [f64; 2],
        launch: bool,
        now: Instant,
    ) -> bool {
        if !self.builtin_game_active() || self.game.paused {
            return false;
        }
        let Some([x, y]) = lumap_core::game::game_picture_point(&self.project, output_id, norm)
        else {
            return false;
        };
        self.game.last_manual_input = Some(now);
        self.queue_game_input(ArcadeInput {
            launch,
            pointer_x: Some(x),
            pointer_y: Some(y),
            ..ArcadeInput::default()
        });
        true
    }

    /// Whether the projector windows carry the editing handles now: asked for, and nothing is
    /// being played or shown on the wall that a handle would sit on top of.
    #[must_use]
    pub fn edit_on_wall_active(&self) -> bool {
        self.edit_on_wall && !self.show_mode && !self.builtin_game_active()
    }

    /// Ends the built-in game and gives the wall back to what it showed before through the
    /// stage's one owner: the mapped surfaces, or the external game when Game Mode (Spout) is
    /// switched on.
    pub fn exit_arcade_to_wall(&mut self) {
        if !self.builtin_game_active() {
            return;
        }
        if self.project.game.enabled {
            self.stop_builtin_game();
            return;
        }
        let title = self.builtin_game_title();
        self.request_stage_owner(StageTarget::Show, "Exit to wall");
        self.status = format!("{title} closed: the wall shows your surfaces again");
    }

    /// Switches the built-in game's sound effects off or on.
    pub fn set_game_sfx_muted(&mut self, muted: bool) {
        self.game.sfx_muted = muted;
        self.status = if muted {
            "Game sound effects muted".into()
        } else {
            "Game sound effects on".into()
        };
    }

    /// Sets how loud the built-in game's sound effects play, 0 to 1 (held to that range; a
    /// value that is no number is ignored).
    pub fn set_game_sfx_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.game.sfx_volume = volume.clamp(0.0, 1.0);
        }
    }

    /// Chooses where the built-in game's sound effects play: the room's speakers, or the
    /// speaker of a controller plugged in by USB.
    pub fn set_game_sfx_route(&mut self, route: lumap_sources::game_sfx::SfxRoute) {
        if route == self.game.sfx_route {
            return;
        }
        self.game.sfx_route = route;
        self.status = format!("Game sounds: {}", route.label());
    }

    /// Whether the editor's keyboard focus is to be let go of this frame, so the game's keys
    /// reach it; asking clears it.
    pub fn take_focus_release(&mut self) -> bool {
        std::mem::take(&mut self.game.release_focus)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::stage::WallOwner;
    use lumap_core::project::demo_project;
    use std::time::Duration;

    #[test]
    fn a_pointer_on_the_canvas_steers_the_paddle_at_the_frames_one_step() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        assert!(!e.steer_builtin_game_from_canvas("left", [0.5, 0.5], false, t0));
        e.start_builtin_game();

        // The middle of the left projector is a quarter of the way along the stage.
        assert!(e.steer_builtin_game_from_canvas("left", [0.5, 0.5], true, t0));
        let queued = e.game.queued_input.unwrap();
        assert!((queued.pointer_x.unwrap() - 0.25).abs() < 1e-6);
        assert!(
            (queued.pointer_y.unwrap() - 0.5).abs() < 1e-6,
            "and how far down"
        );
        assert!(queued.launch);
        assert_eq!(e.game.last_manual_input, Some(t0));
        assert_eq!(e.game.ticks, 0, "not a step of its own");
        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert!(e.game.queued_input.is_none());
        assert!(!e.builtin_game_hud().unwrap().waiting_launch);

        // With the game on one surface, a point on the other projector steers nothing.
        e.stop_builtin_game();
        e.project.game.surface_id = Some("wall-left".into());
        e.start_builtin_game();
        assert!(!e.steer_builtin_game_from_canvas("right", [0.5, 0.5], false, t0));
        assert!(e.steer_builtin_game_from_canvas("left", [0.5, 0.5], false, t0));
    }

    #[test]
    fn a_paused_game_stands_still_and_ignores_what_was_queued() {
        let mut e = Editor::new(demo_project(), None);
        e.pause_builtin_game(true);
        assert!(!e.builtin_game_paused(), "no game, nothing to pause");
        e.start_builtin_game();
        assert!(
            e.take_focus_release(),
            "starting lets go of the editor's focus"
        );
        assert!(!e.take_focus_release());

        e.pause_builtin_game(true);
        assert!(e.builtin_game_paused());
        let t0 = Instant::now();
        assert!(!e.steer_builtin_game_from_canvas("left", [0.5, 0.5], true, t0));
        e.launch_builtin_game();
        e.tick_builtin_game(t0, ArcadeInput::default());
        assert_eq!(e.game.ticks, 0);
        assert!(e.builtin_game_hud().unwrap().waiting_launch);
        assert!(e.game.queued_input.is_none());

        e.pause_builtin_game(false);
        assert!(!e.builtin_game_paused());
        assert!(e.take_focus_release(), "going on lets go of the focus too");
        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert_eq!(e.game.ticks, 1);

        // A restart plays on, and a stopped game is not paused when it starts again.
        e.pause_builtin_game(true);
        e.restart_builtin_game();
        assert!(!e.builtin_game_paused());
        assert!(e.take_focus_release());
        e.pause_builtin_game(true);
        e.stop_builtin_game();
        e.start_builtin_game();
        assert!(!e.builtin_game_paused());
    }

    #[test]
    fn no_handles_are_on_the_wall_while_the_game_plays() {
        let mut e = Editor::new(demo_project(), None);
        e.edit_on_wall = true;
        assert!(e.edit_on_wall_active());
        e.start_builtin_game();
        assert!(!e.edit_on_wall_active());
        assert!(e.edit_on_wall, "the preference itself is kept");
        e.exit_arcade_to_wall();
        assert!(e.edit_on_wall_active());
    }

    #[test]
    fn exit_to_wall_gives_the_wall_back_through_the_stage() {
        let mut e = Editor::new(demo_project(), None);
        e.exit_arcade_to_wall();
        assert!(e.stage.last_switch.is_none(), "nothing to exit");
        e.start_builtin_game();
        assert_eq!(e.stage_state().owner, WallOwner::Arcade);
        e.exit_arcade_to_wall();
        assert!(!e.builtin_game_active());
        assert_eq!(e.stage_state().owner, WallOwner::Show);
        let switch = e.stage.last_switch.clone().unwrap();
        assert_eq!(
            (switch.from, switch.to),
            (WallOwner::Arcade, WallOwner::Show)
        );
        assert!(!e.dirty, "a transient game leaves the show untouched");
    }

    #[test]
    fn the_games_sound_effects_have_their_own_mute_and_volume() {
        use lumap_sources::game_sfx::SfxRoute;
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.game.sfx_muted);
        e.set_game_sfx_muted(true);
        assert!(e.game.sfx_muted);
        e.set_game_sfx_volume(0.4);
        assert!((e.game.sfx_volume - 0.4).abs() < 1e-6);
        e.set_game_sfx_volume(3.0);
        assert!((e.game.sfx_volume - 1.0).abs() < 1e-6);
        e.set_game_sfx_volume(f32::NAN);
        assert!((e.game.sfx_volume - 1.0).abs() < 1e-6);
        assert_eq!(e.game.sfx_route, SfxRoute::RoomSpeakers);
        e.set_game_sfx_route(SfxRoute::Controller);
        assert_eq!(e.game.sfx_route, SfxRoute::Controller);
        assert_eq!(e.status, "Game sounds: Controller (USB only)");
        e.status.clear();
        e.set_game_sfx_route(SfxRoute::Controller);
        assert!(e.status.is_empty(), "choosing it again says nothing");
    }
}
