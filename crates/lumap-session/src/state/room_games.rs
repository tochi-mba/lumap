//! Which built-in room game plays (Room Breaker, Light Chase, ...: any
//! [`lumap_core::arcade::GameKind`]), started on the mapped surfaces the same way whichever it
//! is; what the controllers of Player 2 and those after do; and the rumble each is to feel.

use super::stage::WallOwner;
use super::Editor;
use lumap_core::arcade::{
    most_players, room_for, Dark, GameKind, Join, Night, OwnGame, PadAim, RoomGame, MAX_PLAYERS,
};
use lumap_core::game::{build_stage_kit, RumblePulse, StageKit, GAME_SOURCE_ID};
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadButtons, GamepadState};
use lumap_sources::{Frame, FrameSource};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// The running built-in game, shared with the frame source that draws it.
pub type SharedGame = Arc<Mutex<Box<dyn RoomGame>>>;

/// Live [`FrameSource`] rendering the running built-in game over pure `#000000` black, with the
/// interactive Crowd bar & cheer edge-glow composited onto the rendered frame.
pub(super) struct ArcadeFrameSource {
    game: SharedGame,
    pool: [Option<Arc<Frame>>; 3],
    slot: usize,
    drawn: Option<(u64, u64)>,
    dark: Dark,
    crowd: Arc<Mutex<super::crowd::CrowdController>>,
}

impl ArcadeFrameSource {
    pub(super) fn new(
        game: SharedGame,
        dark: Dark,
        crowd: Arc<Mutex<super::crowd::CrowdController>>,
    ) -> Self {
        Self {
            game,
            dark,
            crowd,
            pool: [None, None, None],
            slot: 0,
            drawn: None,
        }
    }
}

impl FrameSource for ArcadeFrameSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        let crowd_overlay = self
            .crowd
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wall_overlay();
        let ov_sig = super::crowd::overlay_sig(&crowd_overlay);
        let guard = self.game.lock().unwrap_or_else(PoisonError::into_inner);
        let revision = guard.revision();
        if self.drawn == Some((revision, ov_sig)) {
            if let Some(current) = &self.pool[self.slot] {
                return Some(Arc::clone(current));
            }
        }
        let (width, height) = guard.frame_size();
        let needed = (width * height * 4) as usize;
        let idx = (self.slot + 1) % self.pool.len();
        self.slot = idx;
        self.drawn = Some((revision, ov_sig));
        let reused = self.pool[idx]
            .as_mut()
            .and_then(Arc::get_mut)
            .filter(|a| (a.width, a.height) == (width, height) && a.rgba.len() == needed);
        let built = if let Some(arc) = reused {
            super::crowd::paint_arcade_with_crowd(
                &**guard,
                &mut self.dark,
                &crowd_overlay,
                width,
                height,
                &mut arc.rgba,
            );
            return self.pool[idx].clone();
        } else {
            let mut rgba = vec![0u8; needed];
            super::crowd::paint_arcade_with_crowd(
                &**guard,
                &mut self.dark,
                &crowd_overlay,
                width,
                height,
                &mut rgba,
            );
            Arc::new(Frame {
                width,
                height,
                rgba,
            })
        };
        drop(guard);
        self.pool[idx] = Some(Arc::clone(&built));
        Some(built)
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        false
    }
}

impl Editor {
    /// Starts the built-in game `kind` on the current calibrated room surfaces, at the show's
    /// difficulty, without touching the saved show or its undo history. A game already
    /// running is replaced.
    pub fn start_room_game(&mut self, kind: GameKind) {
        self.start_game_with(kind, None, false);
    }

    /// The room as the built-in games are played in it.
    #[must_use]
    pub fn stage_kit_for_games(&self) -> StageKit {
        let mut kit = if self.project.game_surface().is_some() {
            // The game is the whole of one surface: where the controller and the room's ledges
            // are along the stage is not where they are along the picture.
            let mut kit = build_stage_kit(&self.project);
            kit.controller_location = None;
            kit
        } else if self.game.only_surfaces {
            build_stage_kit(&self.project)
        } else {
            self.stage_kit_for_engines()
        };
        if self.project.game.has_lamps() {
            // A lamp is not where a player stands.
            kit.controller_location = None;
        }
        kit
    }

    /// Starts `kind`, or the game that the `own` rules say; when it `asks`, with the question who
    /// plays on the wall before it ([`Join`]).
    pub(super) fn start_game_with(&mut self, kind: GameKind, own: Option<&OwnGame>, asks: bool) {
        self.request_stage_owner(super::stage::StageTarget::Arcade, kind.title());
        let kit = self.stage_kit_for_games();
        // Which games a party picks is different every evening.
        let luck = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |t| t.as_secs());
        let difficulty = self.project.game.difficulty;
        let mode = self.game.night;
        let night = match own {
            Some(rules) => Night::own(rules, &kit, difficulty, mode, luck),
            None => Night::new(kind, &kit, difficulty, mode, luck),
        };
        self.game.own_running = None;
        let game: Box<dyn RoomGame> = if asks {
            Box::new(Join::new(Box::new(night), &kit))
        } else {
            Box::new(night)
        };
        let arcade: SharedGame = Arc::new(Mutex::new(game));
        self.game.arcade = Some(Arc::clone(&arcade));
        self.game.last_tick = Some(Instant::now());
        self.game.ticks = 0;
        self.game.queued_input = None;
        self.game.paused = false;
        self.game.shared_control = super::game_input::SharedControl::default();
        self.new_players();
        self.reset_crowd();
        self.reset_phone_seats(kind, self.sources.time());
        self.game.release_focus = true;
        self.game.pointer_x = None;
        self.game.pointer_y = None;
        self.game.phone_height = super::game_input::PhoneHeight::default();
        self.game.camera_pointed = None;
        self.game.camera_lamp = super::game_input::SeenLight::default();
        self.game.last_manual_input = None;
        self.game.bound_sender = None;
        let crowd = self.session_crowd_controller();
        self.sources.insert(
            GAME_SOURCE_ID.to_string(),
            Box::new(ArcadeFrameSource::new(arcade, Dark::of(&kit), crowd)),
        );
        self.poll_game_source();
        self.invalidate_frame_scenes();
        self.status = if asks {
            let title = own.map_or(kind.title(), |rules| rules.name.as_str());
            format!("{title}: who plays? Press any button on a controller, or Space")
        } else {
            format!("{} live on stage: {}", kind.title(), kind.how_to_play())
        };
        if let Some(notice) = self.builtin_game_notice() {
            self.status = format!("{} ({notice})", self.status);
        }
    }

    /// What the running game says about the surfaces it is played on: too few of them, or more
    /// than it can use. `None` when they are simply the room's.
    #[must_use]
    pub fn builtin_game_notice(&self) -> Option<String> {
        let game = self.game.arcade.as_ref()?;
        game.lock().unwrap_or_else(PoisonError::into_inner).notice()
    }

    /// Starts the built-in game named `name` (`room_breaker`, `Light Chase`, ...). Returns
    /// false, and starts nothing, for a name that is neither a built-in game nor one of the
    /// show's own.
    pub fn start_room_game_named(&mut self, name: &str) -> bool {
        match GameKind::parse(name) {
            Some(kind) => {
                self.start_room_game(kind);
                true
            }
            None => self.start_own_game_named(name),
        }
    }

    /// Which built-in game is running, if one is.
    #[must_use]
    pub fn builtin_game_kind(&self) -> Option<GameKind> {
        self.game
            .arcade
            .as_ref()
            .map(|g| g.lock().unwrap_or_else(PoisonError::into_inner).kind())
    }

    /// The running built-in game's name ("Room Breaker" when none runs).
    #[must_use]
    pub fn builtin_game_title(&self) -> &'static str {
        self.builtin_game_kind().unwrap_or_default().title()
    }

    /// What has the wall now, in words: a built-in game by its own name.
    #[must_use]
    pub fn wall_owner_title(&self) -> &'static str {
        match self.stage_state().owner {
            WallOwner::Arcade => self.builtin_game_title(),
            other => other.label(),
        }
    }

    /// How many can play on the show's surfaces without standing on each other: advice, nobody
    /// is turned away.
    #[must_use]
    pub fn room_for_players(&self) -> u8 {
        room_for(&build_stage_kit(&self.project))
    }

    /// How many the running built-in game takes; no limit of its own while none runs.
    pub(super) fn most_in_game(&self) -> u8 {
        self.builtin_game_kind().map_or(u8::MAX, most_players)
    }

    /// What Player 2 and each one after does in this step, Player 2 first: the controller in
    /// that place, when somebody plays with it. One that is only switched on is nobody: it
    /// plays from its first press after the game opened until it is gone
    /// ([`super::game_players`]). While the game finds out whether it is gone, its player
    /// stands still.
    pub(super) fn player_aims(&mut self) -> [Option<PadAim>; MAX_PLAYERS - 1] {
        let most = self.most_in_game();
        let deadzone = f32::from(self.project.game.stick_deadzone) / 100.0;
        let roster = &self.game.pads;
        let players = &mut self.game.players;
        let mut aims = [None; MAX_PLAYERS - 1];
        let at = |place: u8| usize::from(place).checked_sub(2);
        for place in players.empty_places(roster) {
            if let Some(aim) = at(place).and_then(|n| aims.get_mut(n)) {
                *aim = Some(PadAim::default());
            }
        }
        for (place, pad) in roster.players(most) {
            let Some(aim) = at(place).and_then(|n| aims.get_mut(n)) else {
                continue;
            };
            if !pad.state.connected {
                continue;
            }
            if let Some(launch) = players.pressed(place, pad) {
                *aim = Some(aim_of(&pad.state, deadzone, launch));
            }
        }
        aims
    }

    /// Lets the controller of `player` (0 is Player 1) feel `pulse`, scaled and gated like all
    /// game rumble. `false` when there is none in that place or it cannot.
    pub(super) fn player_rumble(&mut self, player: usize, pulse: RumblePulse) -> bool {
        let players = self.game.pads.players(self.most_in_game());
        let mut there = players.into_iter();
        let there = there.find(|(place, _)| usize::from(*place) == player + 1);
        let Some(id) = there.map(|(_, pad)| pad.id.clone()) else {
            return false;
        };
        self.trigger_pad_rumble(&id, pulse)
    }
}

/// Where `pad` steers: its stick, with the show's deadzone, or the D-pad, which pushes all the
/// way.
fn aim_of(pad: &GamepadState, deadzone: f32, launch: bool) -> PadAim {
    let held = |b: u16| f32::from(u8::from(pad.buttons.has(b)));
    let dpad_x = held(GamepadButtons::DPAD_RIGHT) - held(GamepadButtons::DPAD_LEFT);
    let dpad_y = held(GamepadButtons::DPAD_UP) - held(GamepadButtons::DPAD_DOWN);
    let pick = |dpad: f32, stick: f32| if dpad == 0.0 { stick } else { dpad };
    PadAim {
        axis_x: pick(dpad_x, apply_deadzone(pad.left_x, deadzone)),
        axis_y: pick(dpad_y, apply_deadzone(pad.left_y, deadzone)),
        launch,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::arcade::ArcadeInput;
    use lumap_core::haptics::ControllerRole;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{ControllerDevice, ControllerKey, GamepadSource};
    use std::time::Duration;

    fn device(slot: u8, mac: u8, left_x: f32, buttons: u16) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
            slot,
            rumble_slot: Some(slot),
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::Ds4Udp,
                left_x,
                buttons: GamepadButtons(buttons),
                ..GamepadState::default()
            },
        }
    }

    /// What Player 2 does now.
    fn second(e: &mut Editor) -> Option<PadAim> {
        e.player_aims()[0]
    }

    fn id(mac: u8) -> String {
        ControllerKey::Mac([mac, 0, 0, 0, 0, 1]).id()
    }

    #[test]
    fn light_chase_starts_plays_restarts_and_stops_like_room_breaker() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.builtin_game_kind(), None);
        assert_eq!(e.builtin_game_title(), "Room Breaker");
        e.start_room_game(GameKind::LightChase);
        assert!(e.builtin_game_active());
        assert_eq!(e.builtin_game_kind(), Some(GameKind::LightChase));
        assert_eq!(e.builtin_game_title(), "Light Chase");
        assert_eq!(e.wall_owner_title(), "Light Chase");
        assert!(
            e.status.starts_with("Light Chase live on stage"),
            "{}",
            e.status
        );
        assert!(
            e.sources.frame(GAME_SOURCE_ID).is_some(),
            "drawn on the stage"
        );
        assert!(!e.dirty, "a game leaves the show untouched");
        let hud = e.builtin_game_hud().unwrap();
        assert_eq!(hud.game, GameKind::LightChase);
        assert!(hud.waiting_launch);

        let t0 = Instant::now();
        e.launch_builtin_game();
        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert!(
            !e.builtin_game_hud().unwrap().waiting_launch,
            "the round runs"
        );
        assert_eq!(e.game.ticks, 1);

        e.restart_builtin_game();
        assert_eq!(e.status, "Light Chase restarted");
        assert!(e.builtin_game_hud().unwrap().waiting_launch);

        // Another game replaces it.
        e.start_builtin_game();
        assert_eq!(e.builtin_game_kind(), Some(GameKind::RoomBreaker));
        assert!(e.start_room_game_named("light chase"));
        assert_eq!(e.builtin_game_kind(), Some(GameKind::LightChase));
        assert!(!e.start_room_game_named("pong"));
        assert_eq!(e.builtin_game_kind(), Some(GameKind::LightChase));

        e.stop_builtin_game();
        assert_eq!(e.status, "Light Chase stopped");
        assert!(!e.builtin_game_active());
    }

    #[test]
    fn the_shows_difficulty_plays_in_every_game() {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.difficulty = lumap_core::arcade::Difficulty::Arcade;
        e.start_room_game(GameKind::LightChase);
        let playing = e.game.arcade.as_ref().unwrap().lock().unwrap().difficulty();
        assert_eq!(playing, lumap_core::arcade::Difficulty::Arcade);
    }

    #[test]
    fn player_two_is_the_pad_in_the_second_seat() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(second(&mut e), None, "no pads, no Player 2");
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(second(&mut e), None, "one pad is Player 1 alone");
        assert!(!e.player_rumble(1, RumblePulse::TAP));

        assert!(e.bind_pad_role(&id(0x20), ControllerRole::Player2));
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, 0)]);
        assert_eq!(second(&mut e), None, "switched on is not playing");
        let south = GamepadButtons::SOUTH;
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, south)]);
        let aim = second(&mut e).unwrap();
        assert!(aim.axis_x > 0.5, "{aim:?}");
        assert!(aim.launch, "a fresh press");
        assert!(!second(&mut e).unwrap().launch, "held is not pressed again");

        // The D-pad pushes all the way.
        let up_left = GamepadButtons::DPAD_UP | GamepadButtons::DPAD_LEFT;
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, up_left)]);
        let aim = second(&mut e).unwrap();
        assert!((aim.axis_x + 1.0).abs() < 1e-6 && (aim.axis_y - 1.0).abs() < 1e-6);
        assert!(!aim.launch);

        // Its rumble goes to that pad.
        assert!(e.player_rumble(1, RumblePulse::BRICK));
        let buzzes = |e: &Editor, mac: u8| {
            let live = e.game.pads.live.get(&id(mac)).unwrap();
            live.rumble.is_some()
        };
        assert!(buzzes(&e, 0x20) && !buzzes(&e, 0x10));
        assert!(e.game.pads.clip.is_none(), "a clip that plays is not cut");
        e.project.game.vibration = false;
        assert!(!e.player_rumble(1, RumblePulse::BRICK), "vibration off");

        // The game hears it: Player 2 joins Light Chase.
        e.start_room_game(GameKind::LightChase);
        e.tick_builtin_game(Instant::now(), ArcadeInput::default());
        assert_eq!(e.builtin_game_hud().unwrap().rival_score, Some(0));

        // Gone, it stands still for a moment, then it is forgotten: no round is on.
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(second(&mut e), Some(PadAim::default()));
        e.tick_builtin_game(Instant::now(), ArcadeInput::default());
        assert_eq!(second(&mut e), None);
    }

    #[test]
    fn everybody_who_pressed_plays_in_their_own_place() {
        let mut e = Editor::new(demo_project(), None);
        let right = GamepadButtons::DPAD_RIGHT;
        let south = GamepadButtons::SOUTH;
        let mut five: Vec<_> = (0..5).map(|n| device(n, 0x10 + n, 0.0, 0)).collect();
        e.set_pads(&five);
        assert_eq!(e.player_aims(), [None; MAX_PLAYERS - 1], "only switched on");
        for (n, buttons) in [(1, south), (2, right), (4, south | right)] {
            five[n].state.buttons = GamepadButtons(buttons);
        }
        e.set_pads(&five);
        let aims = e.player_aims();
        let sees = aims.map(|aim| aim.map(|a| (a.axis_x > 0.5, a.launch)));
        assert_eq!(sees[0], Some((false, true)), "Player 2 launches");
        assert_eq!(sees[1], Some((true, false)), "Player 3 goes right");
        assert_eq!(sees[2], None, "Player 4 never touched theirs");
        assert_eq!(sees[3], Some((true, true)));
        assert_eq!(sees[4..], [None; 3]);
        assert!(e.player_aims()[0].is_some_and(|a| !a.launch), "still held");

        // Each feels their own.
        assert!(e.player_rumble(4, RumblePulse::BRICK));
        let buzzes = |e: &Editor, mac: u8| {
            let live = e.game.pads.live.get(&id(mac)).unwrap();
            live.rumble.is_some()
        };
        assert!(buzzes(&e, 0x14) && !buzzes(&e, 0x11));
        assert!(!e.player_rumble(5, RumblePulse::BRICK), "nobody is there");
    }

    #[test]
    fn the_wall_names_the_buttons_of_what_was_last_pressed() {
        use lumap_core::arcade::Held;
        let mut e = Editor::new(demo_project(), None);
        let idle = ArcadeInput::default();
        assert_eq!(e.who_holds(&idle), Held::Keys);
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(e.who_holds(&idle), Held::Pad);
        e.game.phone_launch = true;
        assert_eq!(e.who_holds(&idle), Held::Phone);
        e.game.phone_launch = false;
        assert_eq!(e.who_holds(&idle), Held::Phone, "nothing else was used");
        let stick = ArcadeInput {
            axis_x: 1.0,
            ..idle
        };
        assert_eq!(e.who_holds(&stick), Held::Pad);
        let space = ArcadeInput {
            launch: true,
            ..idle
        };
        assert_eq!(e.who_holds(&space), Held::Keys);
        assert_eq!(e.who_holds(&idle), Held::Keys, "nothing since");
        // The same press, from the controller this time.
        e.set_pads(&[device(0, 0x10, 0.0, GamepadButtons::SOUTH)]);
        assert_eq!(e.who_holds(&space), Held::Pad);
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(e.who_holds(&idle), Held::Pad);
    }

    #[test]
    fn pass_it_on_passes_between_a_controller_and_a_phone_seat_both_ways() {
        use super::super::player_seats::PhoneGamePacket;
        use lumap_core::arcade::Held;

        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::PassItOn);
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        let t0 = Instant::now();
        let idle = ArcadeInput::default();
        let tap = |seq| PhoneGamePacket {
            launch: true,
            seq: Some(seq),
            ..PhoneGamePacket::default()
        };

        // Controller is connected and starts as holder.
        e.tick_builtin_game(t0, idle);
        assert_eq!(e.who_holds(&idle), Held::Pad);

        // Phone seat taps to take it: holder passes from Pad to Phone and stays there while idle.
        let t1 = t0 + Duration::from_millis(20);
        assert!(e
            .apply_phone_seat_input("phone-a", false, tap(1), t1, 1.0)
            .unwrap());
        e.tick_builtin_game(t1, idle);
        assert_eq!(e.who_holds(&idle), Held::Phone);
        e.tick_builtin_game(t0 + Duration::from_millis(40), idle);
        assert_eq!(e.who_holds(&idle), Held::Phone);

        // Controller presses to take it back: holder passes from Phone back to Pad.
        let t2 = t0 + Duration::from_millis(60);
        e.set_pads(&[device(0, 0x10, 0.0, GamepadButtons::SOUTH)]);
        e.tick_builtin_game(t2, idle);
        assert_eq!(e.who_holds(&idle), Held::Pad);

        // A pre-marked merged phone-seat frame (seats 2..=8) switches Pad -> Phone directly.
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        let merged = ArcadeInput {
            held: Held::Phone,
            ..idle
        };
        assert_eq!(e.who_holds(&merged), Held::Phone);

        // Controller presses again, then phone seat 1 taps to pass back from Pad to Phone.
        let t3 = t0 + Duration::from_millis(80);
        e.set_pads(&[device(0, 0x10, 0.0, GamepadButtons::SOUTH)]);
        e.tick_builtin_game(t3, idle);
        assert_eq!(e.who_holds(&idle), Held::Pad);
        let t4 = t0 + Duration::from_millis(100);
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert!(e
            .apply_phone_seat_input("phone-a", false, tap(2), t4, 2.0)
            .unwrap());
        e.tick_builtin_game(t4, idle);
        assert_eq!(e.who_holds(&idle), Held::Phone);
    }

    #[test]
    fn five_controllers_have_five_scores_and_an_idle_one_has_none() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let mut six: Vec<_> = (0..6).map(|n| device(n, 0x10 + n, 0.0, 0)).collect();
        e.set_pads(&six);
        let t0 = Instant::now();
        e.tick_builtin_game(t0, ArcadeInput::default());
        for pad in &mut six[1..5] {
            pad.state.buttons = GamepadButtons(GamepadButtons::SOUTH);
        }
        e.set_pads(&six);
        for step in 1..4 {
            let now = t0 + Duration::from_millis(20 * step);
            e.tick_builtin_game(now, ArcadeInput::default());
        }
        let hud = e.builtin_game_hud().unwrap();
        assert_eq!(hud.scores.iter().flatten().count(), 5, "{hud:?}");
    }

    #[test]
    fn cool_wall_shows_the_heat_under_player_one_on_the_light_bar() {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.lightbar.reactive = true;
        e.start_room_game(GameKind::CoolWall);
        let t0 = Instant::now();
        let press = ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        };
        e.tick_builtin_game(t0, press);
        // Over the demo's smallest surface, wherever it is: it heats under the player.
        let kit = build_stage_kit(&e.project);
        let size = |b: [f32; 4]| b[2] * b[3];
        let [x, y, w, h] = kit
            .surfaces
            .iter()
            .map(|s| s.bounds)
            .min_by(|a, b| size(*a).total_cmp(&size(*b)))
            .unwrap();
        let mut seen = Vec::new();
        for k in 1..400 {
            let there = ArcadeInput {
                pointer_x: Some(x + w * 0.5),
                pointer_y: Some(y + h * 0.5),
                ..ArcadeInput::default()
            };
            e.tick_builtin_game(t0 + Duration::from_millis(k * 40), there);
            if let Some((rgb, _)) = e.game.game_reactive_rgb {
                seen.push(rgb);
            }
        }
        assert_eq!(e.game.lamp_owner, "Game");
        assert!(
            seen.iter().any(|c| c[0] == 255 && c[1] < 80 && c[2] < 40),
            "red under the player: {seen:?}"
        );
    }

    #[test]
    fn a_spare_pad_that_is_only_on_takes_no_turns() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.bind_pad_role(&id(0x20), ControllerRole::Player2));
        let spare = |buttons| [device(0, 0x10, 0.0, 0), device(1, 0x20, 0.0, buttons)];
        // Pressed in an earlier game: the next one asks again.
        e.set_pads(&spare(GamepadButtons::SOUTH));
        assert!(second(&mut e).is_some());
        e.set_pads(&spare(0));
        e.start_room_game(GameKind::MoteFetch);
        let press = ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        };
        let t0 = Instant::now();
        let mut thrown = 0;
        for k in 1..1200 {
            let waiting = e.builtin_game_hud().unwrap().waiting_launch;
            let input = if waiting {
                press
            } else {
                ArcadeInput::default()
            };
            e.tick_builtin_game(t0 + Duration::from_millis(k * 40), input);
            thrown = e.builtin_game_hud().unwrap().wave;
        }
        assert!(thrown > 1, "Player 1 throws every time: {thrown}");
        assert_eq!(second(&mut e), None, "nobody holds it");
    }

    #[test]
    fn a_scanned_room_is_the_level_until_told_otherwise() {
        use lumap_core::geom::Vec2;
        use lumap_vision::room_features::{FeatureKind, RoomFeature};
        let quad = |x0: f64, y0: f64, x1: f64, y1: f64| {
            [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Vec2::new(x, y))
        };
        let feature = |kind: FeatureKind, outline: [Vec2; 4]| RoomFeature {
            score: 0.6,
            ..RoomFeature::from_outline(&format!("{}-1", kind.name()), kind, outline.to_vec())
        };
        let mut e = Editor::new(demo_project(), None);
        e.project.surfaces.clear();
        let mut scan = crate::scan::leaning_scan("left");
        scan.features = vec![
            feature(FeatureKind::Ledge, quad(0.1, 0.5, 0.9, 0.51)),
            feature(FeatureKind::Clutter, quad(0.0, 0.0, 1.0, 1.0)),
        ];
        e.scans.put(scan);
        e.start_room_game(GameKind::MoteFetch);
        let notice = e.builtin_game_notice().unwrap();
        assert!(notice.contains("ledges"), "{notice}");
        // The projector's whole picture is clutter here, so the game lights nothing on it.
        let lit = |e: &Editor| {
            let frame = e.sources.frame(GAME_SOURCE_ID).unwrap();
            let w = frame.width as usize;
            let left = |i: usize| i % w < w / 3;
            let pixels = frame.rgba.chunks_exact(4).enumerate();
            pixels.filter(|(i, p)| left(*i) && p[0] > 30).count()
        };
        assert_eq!(lit(&e), 0);

        e.game.only_surfaces = true;
        e.start_room_game(GameKind::MoteFetch);
        assert!(!e.builtin_game_notice().unwrap().contains("ledges"));
        assert!(lit(&e) > 0);
    }

    #[test]
    fn every_game_starts_by_name_and_says_when_the_room_is_small() {
        let mut e = Editor::new(demo_project(), None);
        e.project.surfaces.truncate(1);
        for kind in GameKind::ALL {
            assert!(e.start_room_game_named(kind.title()), "{kind:?}");
            assert_eq!(e.builtin_game_kind(), Some(kind));
            assert!(e.builtin_game_hud().unwrap().waiting_launch);
            let t0 = Instant::now();
            let press = ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            };
            e.tick_builtin_game(t0 + Duration::from_millis(16), press);
            assert!(e.status.contains(kind.how_to_play()), "{}", e.status);
            if let Some(notice) = e.builtin_game_notice() {
                assert!(e.status.contains(&notice), "{}", e.status);
            }
        }
        e.start_room_game(GameKind::EchoTheRoom);
        assert!(e.status.contains("split into 3 places"), "{}", e.status);
        e.stop_builtin_game();
        assert_eq!(e.builtin_game_notice(), None);
    }
}
