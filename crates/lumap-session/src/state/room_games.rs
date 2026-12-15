//! Which built-in room game plays (Room Breaker, Light Chase, ...: any
//! [`lumap_core::arcade::GameKind`]), started on the mapped surfaces the same way whichever it
//! is; Player 2's pad for the games two race in; and the rumble that pad is to feel.

use super::game::ArcadeFrameSource;
use super::Editor;
use lumap_core::arcade::{most_players, Dark, GameKind, Night, OwnGame, PadAim, RoomGame};
use lumap_core::game::{build_stage_kit, RumblePulse, GAME_SOURCE_ID};
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadButtons};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// The running built-in game, shared with the frame source that draws it.
pub type SharedGame = Arc<Mutex<Box<dyn RoomGame>>>;

impl Editor {
    /// Starts the built-in game `kind` on the current calibrated room surfaces, at the show's
    /// difficulty, without touching the saved show or its undo history. A game already
    /// running is replaced.
    pub fn start_room_game(&mut self, kind: GameKind) {
        self.start_game_with(kind, None);
    }

    /// Starts `kind`, or the game that the `own` rules say.
    pub(super) fn start_game_with(&mut self, kind: GameKind, own: Option<&OwnGame>) {
        self.request_stage_owner(super::stage::StageTarget::Arcade, kind.title());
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
        let arcade: SharedGame = Arc::new(Mutex::new(Box::new(night)));
        self.game.arcade = Some(Arc::clone(&arcade));
        self.game.last_tick = Some(Instant::now());
        self.game.ticks = 0;
        self.game.queued_input = None;
        self.game.paused = false;
        self.new_players();
        self.game.release_focus = true;
        self.game.pointer_x = None;
        self.game.pointer_y = None;
        self.game.phone_height = super::game_input::PhoneHeight::default();
        self.game.camera_pointed = None;
        self.game.camera_lamp = super::game_input::SeenLight::default();
        self.game.last_manual_input = None;
        self.game.bound_sender = None;
        self.game.prev_south_p2 = false;
        self.sources.insert(
            GAME_SOURCE_ID.to_string(),
            Box::new(ArcadeFrameSource::new(arcade, Dark::of(&kit))),
        );
        self.poll_game_source();
        self.invalidate_frame_scenes();
        self.status = format!("{} live on stage: {}", kind.title(), kind.how_to_play());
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

    /// Player 2's controller for this step, when a pad sits in that seat and somebody plays
    /// with it: its stick (with the show's deadzone; the D-pad pushes it all the way) and a
    /// fresh press of Cross / A. A pad that is only switched on is nobody: it plays from its
    /// first press after the game opened until it is gone ([`super::game_players`]). While the
    /// game finds out whether it is gone, its player stands still.
    pub(super) fn player2_aim(&mut self) -> Option<PadAim> {
        if self
            .builtin_game_kind()
            .is_some_and(|k| most_players(k) < 2)
        {
            return None;
        }
        let roster = &self.game.pads;
        let players = &mut self.game.players;
        let Some(pad) = roster.second_player().filter(|p| p.state.connected) else {
            self.game.prev_south_p2 = false;
            return players.second_is_missing(roster).then(PadAim::default);
        };
        if !players.join(pad) {
            return None;
        }
        let pad = pad.state;
        let dz = f32::from(self.project.game.stick_deadzone) / 100.0;
        let south = pad.buttons.has(GamepadButtons::SOUTH);
        let launch = south && !self.game.prev_south_p2;
        self.game.prev_south_p2 = south;
        let held = |b: u16| f32::from(u8::from(pad.buttons.has(b)));
        let dpad_x = held(GamepadButtons::DPAD_RIGHT) - held(GamepadButtons::DPAD_LEFT);
        let dpad_y = held(GamepadButtons::DPAD_UP) - held(GamepadButtons::DPAD_DOWN);
        let pick = |dpad: f32, stick: f32| if dpad == 0.0 { stick } else { dpad };
        Some(PadAim {
            axis_x: pick(dpad_x, apply_deadzone(pad.left_x, dz)),
            axis_y: pick(dpad_y, apply_deadzone(pad.left_y, dz)),
            launch,
        })
    }

    /// Lets Player 2's pad feel `pulse` (scaled and gated like all game rumble). Nothing when
    /// no pad sits in that seat.
    pub(super) fn second_player_rumble(&mut self, pulse: RumblePulse) -> bool {
        let roster = &self.game.pads;
        let Some(id) = roster.second_player().map(|p| p.id.clone()) else {
            return false;
        };
        self.trigger_pad_rumble(&id, pulse)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::arcade::ArcadeInput;
    use lumap_core::haptics::ControllerRole;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };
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
        assert_eq!(e.player2_aim(), None, "no pads, no Player 2");
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(e.player2_aim(), None, "one pad is Player 1 alone");
        assert!(!e.second_player_rumble(RumblePulse::TAP));

        assert!(e.bind_pad_role(&id(0x20), ControllerRole::Player2));
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, 0)]);
        assert_eq!(e.player2_aim(), None, "switched on is not playing");
        let south = GamepadButtons::SOUTH;
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, south)]);
        let aim = e.player2_aim().unwrap();
        assert!(aim.axis_x > 0.5, "{aim:?}");
        assert!(aim.launch, "a fresh press");
        assert!(
            !e.player2_aim().unwrap().launch,
            "held is not pressed again"
        );

        // The D-pad pushes all the way.
        let up_left = GamepadButtons::DPAD_UP | GamepadButtons::DPAD_LEFT;
        e.set_pads(&[device(0, 0x10, 0.0, 0), device(1, 0x20, 0.9, up_left)]);
        let aim = e.player2_aim().unwrap();
        assert!((aim.axis_x + 1.0).abs() < 1e-6 && (aim.axis_y - 1.0).abs() < 1e-6);
        assert!(!aim.launch);

        // Its rumble goes to that pad.
        assert!(e.second_player_rumble(RumblePulse::BRICK));
        let buzzes = |e: &Editor, mac: u8| {
            let live = e.game.pads.live.get(&id(mac)).unwrap();
            live.rumble.is_some()
        };
        assert!(buzzes(&e, 0x20) && !buzzes(&e, 0x10));
        assert!(e.game.pads.clip.is_none(), "a clip that plays is not cut");
        e.project.game.vibration = false;
        assert!(!e.second_player_rumble(RumblePulse::BRICK), "vibration off");

        // The game hears it: Player 2 joins Light Chase.
        e.start_room_game(GameKind::LightChase);
        e.tick_builtin_game(Instant::now(), ArcadeInput::default());
        assert_eq!(e.builtin_game_hud().unwrap().rival_score, Some(0));

        // Gone, it stands still for a moment, then it is forgotten: no round is on.
        e.set_pads(&[device(0, 0x10, 0.0, 0)]);
        assert_eq!(e.player2_aim(), Some(PadAim::default()));
        e.tick_builtin_game(Instant::now(), ArcadeInput::default());
        assert_eq!(e.player2_aim(), None);
        assert!(!e.game.prev_south_p2);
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
        assert!(e.player2_aim().is_some());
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
        assert_eq!(e.player2_aim(), None, "nobody holds it");
    }

    #[test]
    fn a_scanned_room_is_the_level_until_told_otherwise() {
        use lumap_core::geom::Vec2;
        use lumap_vision::room_features::{FeatureKind, RoomFeature};
        let quad = |x0: f64, y0: f64, x1: f64, y1: f64| {
            [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Vec2::new(x, y))
        };
        let feature = |kind: FeatureKind, outline: [Vec2; 4]| RoomFeature {
            id: format!("{}-1", kind.name()),
            kind,
            outline: outline.to_vec(),
            normal: [0.0, -1.0],
            keep_dark: kind == FeatureKind::Clutter,
            score: 0.6,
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
