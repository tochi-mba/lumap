//! Game Mode state: Spout receiver lifecycle, the built-in room games (Room Breaker, Light
//! Chase; started in `room_games`), ambient fallback status, and Stage Kit export.

use super::game_dev::at_brightness;
use super::room_games::SharedGame;
use super::Editor;
use lumap_core::arcade::{ArcadeHud, ArcadeInput, GameKind, GameSound, MAX_PLAYERS};
use lumap_core::game::{GameConfig, LightbarConfig, RumblePulse, GAME_SOURCE_ID};
use lumap_core::haptics::resolve_lamp_moving;
use lumap_core::haptics::DEFAULT_LIGHTBAR_RGB;
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_sources::live_input::gamepad::{GamepadButtons, GamepadState};
use lumap_sources::live_input::{self, Provider};
use lumap_sources::{Frame, FrameSource};
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct SetGame {
    before: GameConfig,
    after: GameConfig,
}

impl Command<Project> for SetGame {
    fn apply(&self, p: &mut Project) {
        p.game.clone_from(&self.after);
    }
    fn revert(&self, p: &mut Project) {
        p.game.clone_from(&self.before);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(String::from("game"))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after.clone_from(&l.after);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Current lifecycle phase of Game Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    /// Game Mode is switched off.
    Off,
    /// Game Mode is on and waiting for the configured Spout sender to start sending frames.
    Waiting,
    /// Receiving live frames from the game's Spout sender or running the built-in game.
    Live,
    /// Game Mode is on, the Spout sender is offline, and Ambient Mode is covering the wall.
    Fallback,
}

/// Snapshot of Game Mode status for the UI card and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameStanding {
    /// Current phase.
    pub phase: GamePhase,
    /// Configured Spout sender name.
    pub sender: String,
    /// Whether this build includes Spout support.
    pub spout_available: bool,
    /// Last exported Stage Kit directory, if any.
    pub last_export: Option<PathBuf>,
    /// True when a built-in room game is active.
    pub builtin_active: bool,
}

/// Live [`FrameSource`] rendering the running built-in game over pure `#000000` black, at the size the
/// game asks for: as wide for its height as what it is shown on (the stage, or the one surface
/// it was given), so nothing is stretched on a stage of two projectors.
///
/// The game is drawn once for each change in it (a step or a restart), however often the
/// frame is asked for: asked again with nothing changed, the same frame comes back. A changed
/// picture is drawn into the next slot of a 3-slot ring, so it always carries a different
/// `Arc` pointer from the one before (triggering the GPU texture upload) without a heap
/// allocation for every frame after warmup.
pub(super) struct ArcadeFrameSource {
    game: SharedGame,
    pool: [Option<Arc<Frame>>; 3],
    /// The slot holding the newest frame.
    slot: usize,
    /// The game's revision the newest frame was drawn at.
    drawn: Option<u64>,
    /// The room's clutter, where nothing is lit.
    dark: lumap_core::arcade::Dark,
}

impl ArcadeFrameSource {
    pub(super) fn new(game: SharedGame, dark: lumap_core::arcade::Dark) -> Self {
        Self {
            game,
            dark,
            pool: [None, None, None],
            slot: 0,
            drawn: None,
        }
    }
}

impl FrameSource for ArcadeFrameSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        let guard = self.game.lock().unwrap_or_else(PoisonError::into_inner);
        let revision = guard.revision();
        if self.drawn == Some(revision) {
            if let Some(current) = &self.pool[self.slot] {
                return Some(Arc::clone(current));
            }
        }
        let (width, height) = guard.frame_size();
        let needed = (width * height * 4) as usize;
        let idx = (self.slot + 1) % self.pool.len();
        self.slot = idx;
        self.drawn = Some(revision);
        if let Some(arc) = self.pool[idx].as_mut().and_then(Arc::get_mut) {
            if (arc.width, arc.height) == (width, height) && arc.rgba.len() == needed {
                guard.render_rgba(width, height, &mut arc.rgba);
                self.dark.put_out(width, height, &mut arc.rgba);
                drop(guard);
                return self.pool[idx].clone();
            }
        }
        let mut rgba = vec![0u8; needed];
        guard.render_rgba(width, height, &mut rgba);
        self.dark.put_out(width, height, &mut rgba);
        drop(guard);
        let built = Arc::new(Frame {
            width,
            height,
            rgba,
        });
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

/// Runtime Game Mode bookkeeping held on [`Editor`].
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct GameRuntime {
    /// Sender name currently bound to [`GAME_SOURCE_ID`] in `Editor::sources`.
    pub bound_sender: Option<String>,
    /// Last directory a Stage Kit was exported to.
    pub last_export: Option<PathBuf>,
    /// Number of vision OSC packets sent in Game Mode.
    pub osc_sent: u64,
    /// The running built-in game (Room Breaker, Light Chase).
    pub arcade: Option<SharedGame>,
    /// Last pointer X (0..=1) from camera spot/hand tracking.
    pub pointer_x: Option<f32>,
    /// Last pointer Y (0..=1, down the stage) from the same, for games whose cursor goes
    /// anywhere on the wall.
    pub pointer_y: Option<f32>,
    /// When the camera last saw what points there: an old place is forgotten.
    pub camera_pointed: Option<Instant>,
    /// Whether the light the camera sees plays, or is only a lamp in the room.
    pub(super) camera_lamp: super::game_input::SeenLight,
    /// How late the camera's picture is, when that has been measured.
    pub camera_lag: Option<Duration>,
    /// The player chose to steer with the camera: a hand or a light it sees points. Off until
    /// asked for, so a game never opens the camera by itself.
    pub camera_plays: bool,
    /// Built-in games use the mapped surfaces only, not the ledges and the clutter the room
    /// scan found.
    pub only_surfaces: bool,
    /// How the rounds count from the next game that is started.
    pub night: lumap_core::arcade::NightMode,
    /// Which of the show's own games plays, when one does.
    pub own_running: Option<usize>,
    /// The best scores of this computer.
    pub scores: super::game_scores::GameScores,
    /// Last timestamp manual input (keyboard, gamepad, or phone) controlled the paddle.
    pub last_manual_input: Option<Instant>,
    /// Timestamp of the last built-in game simulation step.
    pub last_tick: Option<Instant>,
    /// How many simulation steps the running built-in game has been given: one a frame.
    pub ticks: u64,
    /// Input handed over since the last step by anything but the frame's own tick (a
    /// projector window's keys, the wall view's pointer, a Launch button), for the next step.
    pub queued_input: Option<ArcadeInput>,
    /// Latest polled controller state (`DS4Windows` / `XInput`) for UI & game control.
    pub gamepad_state: GamepadState,
    /// Previous frame's South (Cross / A) state for rising-edge Launch detection.
    pub prev_south: bool,
    /// Previous frame's Options (Start) state for rising-edge Restart detection.
    pub prev_start: bool,
    /// Queued controller rumble pulse waiting to be flushed to the live gamepad hub.
    pub pending_rumble: Option<RumblePulse>,
    /// UI indicator expiry while controller rumble motors are active.
    pub rumble_flash_until: Option<Instant>,
    /// Last active `(left, right)` motor strengths for independent grip vibration UI arcs.
    pub active_rumble_motors: (f32, f32),
    /// Queued `DualShock` 4 lightbar `(rgb, flash_on, flash_off)` update waiting to flush.
    pub pending_lightbar: Option<([u8; 3], u8, u8)>,
    /// Active lightbar RGB shown on the controller graphic & sent to hardware.
    pub active_lightbar: [u8; 3],
    /// Active lightbar `(flash_on, flash_off)` duty cycle.
    pub active_flash: (u8, u8),
    /// Granular Controller Lab heavy motor slider (`0.0..=1.0`).
    pub custom_left: f32,
    /// Granular Controller Lab light motor slider (`0.0..=1.0`).
    pub custom_right: f32,
    /// Granular Controller Lab duration slider in ms (`50..=4000`).
    pub custom_ms: u32,
    /// Granular Controller Lab pulse speed slider in Hz (`0.0..=30.0`, `0.0` = solid).
    pub custom_hz: f32,
    /// Human-readable active Room Lamp owner (`Show Cue`, `Ambient`, `Manual`, `Game`, `Blackout`).
    pub lamp_owner: &'static str,
    /// Temporary reactive game-hit colour override `(rgb, expiry)` that yields when finished.
    pub game_reactive_rgb: Option<([u8; 3], Instant)>,
    /// Live snapshot of a running/failed optical controller location scan.
    pub beacon_view: Option<crate::scan::beacon::BeaconView>,
    /// Phone remote touch gamepad steer (`-1.0..=1.0`).
    pub phone_steer: f32,
    /// Phone remote touch pad horizontal target (`0.0..=1.0`).
    pub phone_pointer_x: Option<f32>,
    /// The phone's up and down: its stick (positive up) and its pointer (down the stage).
    pub phone_height: super::game_input::PhoneHeight,
    /// Expiry instant for active phone gamepad steer/pointer input.
    pub phone_input_until: Option<Instant>,
    /// Pending one-shot launch press from the phone remote gamepad.
    pub phone_launch: bool,
    /// Pending one-shot restart press from the phone remote gamepad.
    pub phone_restart: bool,
    /// Queued OSC `(address, floats)` messages from phone gamepad inputs.
    pub pending_game_osc: Vec<(String, Vec<f32>)>,
    /// What a game in an engine was last told, and when it last answered.
    pub osc_told: super::game_osc::GameOsc,
    /// Queued retro sound events emitted by the running game for [`super::super::game_sfx::GameSfxPlayer`].
    pub pending_sfx: Vec<GameSound>,
    /// Every connected controller, its role, and the rumble and clip queued for each.
    pub pads: super::pads::PadRoster,
    /// Where each pad's sticks rest, the centring under way and the drift watch.
    pub sticks: super::stick_rest::StickCare,
    /// The running built-in game is held still (switching to the map tools pauses it).
    pub paused: bool,
    /// Who plays the running built-in game, and the one it waits for.
    pub players: super::game_players::GamePlayers,
    /// Whether the keyboard and pad have split into separate seats.
    pub(super) shared_control: super::game_input::SharedControl,
    /// The built-in game's sound effects are switched off (apart from the blackout's mute).
    pub sfx_muted: bool,
    /// The games have a quiet pulse of their own while no music plays.
    pub pulse: bool,
    /// How loud the built-in game's sound effects play, 0 to 1.
    pub sfx_volume: f32,
    /// Where the built-in game's sound effects play: the room's speakers or the controller's.
    pub sfx_route: lumap_sources::game_sfx::SfxRoute,
    /// What the sound player says about the controller route (still looking, the speaker it
    /// plays on, or none found), shown under the choice.
    pub sfx_route_note: Option<String>,
    /// The editor's keyboard focus is to be let go of at the next frame, so Space and the
    /// arrows reach the game rather than the button or field that had it.
    pub release_focus: bool,
    /// The game-developer side: the game's light bar, the OSC monitor, the feed meter and
    /// `stage.json` auto-sync.
    pub dev: super::game_dev::GameDev,
    /// The room lamp's music glow and paced breath between frames.
    pub glow: super::lamp_glow::LampGlow,
}

impl Default for GameRuntime {
    fn default() -> Self {
        Self {
            bound_sender: None,
            last_export: None,
            osc_sent: 0,
            arcade: None,
            pointer_x: None,
            pointer_y: None,
            camera_pointed: None,
            camera_lamp: super::game_input::SeenLight::default(),
            camera_lag: None,
            camera_plays: false,
            only_surfaces: false,
            night: lumap_core::arcade::NightMode::Single,
            own_running: None,
            scores: super::game_scores::GameScores::default(),
            last_manual_input: None,
            last_tick: None,
            ticks: 0,
            queued_input: None,
            gamepad_state: GamepadState::default(),
            prev_south: false,
            prev_start: false,
            pending_rumble: None,
            rumble_flash_until: None,
            active_rumble_motors: (0.0, 0.0),
            pending_lightbar: None,
            active_lightbar: DEFAULT_LIGHTBAR_RGB,
            active_flash: (0, 0),
            custom_left: 1.0,
            custom_right: 1.0,
            custom_ms: 450,
            custom_hz: 0.0,
            lamp_owner: "Show Cue",
            game_reactive_rgb: None,
            beacon_view: None,
            phone_steer: 0.0,
            phone_pointer_x: None,
            phone_height: super::game_input::PhoneHeight::default(),
            phone_input_until: None,
            phone_launch: false,
            phone_restart: false,
            pending_game_osc: Vec::new(),
            osc_told: super::game_osc::GameOsc::default(),
            pending_sfx: Vec::new(),
            pads: super::pads::PadRoster::default(),
            sticks: super::stick_rest::StickCare::default(),
            paused: false,
            players: super::game_players::GamePlayers::default(),
            shared_control: super::game_input::SharedControl::default(),
            sfx_muted: false,
            pulse: true,
            #[allow(clippy::cast_possible_truncation)]
            sfx_volume: lumap_sources::game_sfx::DEFAULT_SFX_VOLUME as f32,
            sfx_route: lumap_sources::game_sfx::SfxRoute::default(),
            sfx_route_note: None,
            release_focus: false,
            dev: super::game_dev::GameDev::default(),
            glow: super::lamp_glow::LampGlow::default(),
        }
    }
}

impl Editor {
    /// Current Game Mode standing for this frame.
    #[must_use]
    pub fn game_standing(&self) -> GameStanding {
        let cfg = &self.project.game;
        let spout_available = Provider::Spout.available();
        let builtin_active = self.builtin_game_active();
        let phase = if builtin_active {
            GamePhase::Live
        } else if !cfg.enabled {
            GamePhase::Off
        } else {
            let live = self.sources.frame(GAME_SOURCE_ID).is_some()
                && self.sources.standby(GAME_SOURCE_ID).is_none();
            if live {
                GamePhase::Live
            } else if cfg.fallback_to_ambient && self.current_ambient_drawable() {
                GamePhase::Fallback
            } else {
                GamePhase::Waiting
            }
        };
        GameStanding {
            phase,
            sender: cfg.spout_sender.clone(),
            spout_available,
            last_export: self.game.last_export.clone(),
            builtin_active,
        }
    }

    /// True while the built-in Room Breaker game is active.
    #[must_use]
    pub fn builtin_game_active(&self) -> bool {
        self.game.arcade.is_some()
    }

    /// HUD snapshot for the built-in Room Breaker game, if active.
    #[must_use]
    pub fn builtin_game_hud(&self) -> Option<ArcadeHud> {
        self.game
            .arcade
            .as_ref()
            .map(|g| g.lock().unwrap_or_else(PoisonError::into_inner).hud())
    }

    /// Starts the built-in Room Breaker game mapped to the current calibrated room surfaces
    /// without mutating saved project config or Undo history (see
    /// [`Self::start_room_game`] for the other games).
    pub fn start_builtin_game(&mut self) {
        self.start_room_game(GameKind::RoomBreaker);
    }

    pub(super) fn stop_builtin_game_runtime(&mut self) {
        self.game.arcade = None;
        self.game.shared_control = super::game_input::SharedControl::default();
        self.new_players();
        self.game.last_tick = None;
        self.game.queued_input = None;
        self.game.paused = false;
        self.game.pointer_x = None;
        self.game.pointer_y = None;
        self.game.camera_pointed = None;
        self.game.camera_lamp = super::game_input::SeenLight::default();
        self.game.last_manual_input = None;
        self.game.bound_sender = None;
        self.game.game_reactive_rgb = None;
        self.sources.remove_source(GAME_SOURCE_ID);
        self.trigger_rumble(RumblePulse::STOP);
        self.invalidate_frame_scenes();
    }

    /// Stops the built-in game cleanly without mutating project config or Undo.
    pub fn stop_builtin_game(&mut self) {
        let title = self.builtin_game_title();
        self.stop_builtin_game_runtime();
        if self.project.game.enabled {
            self.sync_game_source();
        }
        self.status = format!("{title} stopped");
    }

    /// Refreshes only [`GAME_SOURCE_ID`] in `self.sources` without polling unrelated sources.
    pub fn poll_game_source(&mut self) {
        self.sources.poll_one(GAME_SOURCE_ID);
    }

    /// Launches a waiting Room Breaker ball (e.g. from a canvas click or UI button) at the
    /// frame's next step: a button does not step the game a second time in its frame.
    pub fn launch_builtin_game(&mut self) {
        self.queue_game_input(ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        });
    }

    /// Leaves Game Mode cleanly when the user applies normal room effects, looks, or content
    /// in Step 3 so the applied content is immediately visible on the canvas and projectors.
    pub fn exit_game_mode_for_content(&mut self, next_label: &str) -> bool {
        if !self.project.game.enabled && self.game.arcade.is_none() {
            return false;
        }
        if self.game.arcade.is_some() {
            self.stop_builtin_game_runtime();
        }
        if self.project.game.enabled {
            self.toggle_game_mode(false);
        }
        self.invalidate_frame_scenes();
        let _ = next_label;
        true
    }

    /// Yields any full-wall mode override (Game Mode or active Ambient preview) before applying
    /// new look/effect content so the user immediately sees what they just clicked.
    pub fn yield_stage_for_content(&mut self, label: &str) {
        self.request_stage_owner(super::stage::StageTarget::Show, label);
    }

    /// Restarts the built-in game cleanly (Room Breaker at Wave 1, the others' round).
    pub fn restart_builtin_game(&mut self) {
        let title = self.builtin_game_title();
        if let Some(arcade) = &self.game.arcade {
            arcade
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .restart();
            self.game.paused = false;
            self.game.shared_control = super::game_input::SharedControl::default();
            self.game.release_focus = true;
            self.poll_game_source();
            self.invalidate_frame_scenes();
            self.status = format!("{title} restarted");
        }
    }

    /// Applies touch gamepad input from the phone remote to both the built-in game and the
    /// external OSC outbound queue when Game Mode is enabled.
    pub fn apply_phone_gamepad(
        &mut self,
        steer: Option<f32>,
        pointer_x: Option<f32>,
        launch: bool,
        restart: bool,
        now: Instant,
    ) -> bool {
        if !self.project.game.enabled && !self.builtin_game_active() {
            return false;
        }
        let hold = Duration::from_millis(600);
        if let Some(s) = steer {
            let clamped = s.clamp(-1.0, 1.0);
            self.game.phone_steer = clamped;
            self.game.phone_input_until = Some(now + hold);
            self.game
                .pending_game_osc
                .push(("/lumap/gamepad/steer".into(), vec![clamped]));
        }
        if let Some(px) = pointer_x {
            let clamped = px.clamp(0.0, 1.0);
            self.game.phone_pointer_x = Some(clamped);
            self.game.phone_input_until = Some(now + hold);
            self.game
                .pending_game_osc
                .push(("/lumap/gamepad/pointer".into(), vec![clamped]));
        }
        if launch {
            self.game.phone_launch = true;
            self.game
                .pending_game_osc
                .push(("/lumap/gamepad/launch".into(), vec![1.0]));
        }
        if restart {
            if self.builtin_game_active() {
                self.restart_builtin_game();
            } else {
                self.game.phone_restart = true;
            }
            self.game
                .pending_game_osc
                .push(("/lumap/gamepad/restart".into(), vec![1.0]));
        }
        true
    }

    /// Advances the built-in Room Breaker simulation by the time since its last step, with
    /// keyboard + optional camera/gamepad/phone input and whatever was handed to
    /// [`Self::queue_game_input`] since then.
    ///
    /// This is the game's one step of a frame: call it once a frame, from one place. Anything
    /// else with input for the game queues it.
    pub fn tick_builtin_game(&mut self, now: Instant, input: ArcadeInput) {
        let Some(arcade) = self.game.arcade.clone() else {
            return;
        };
        self.mind_the_players(now, input.launch || self.game.phone_launch);
        let dt = self
            .game
            .last_tick
            .map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f32())
            .clamp(0.001, 0.05);
        self.game.last_tick = Some(now);
        if self.game.paused {
            // Held still: nothing queued while paused is played when it goes on.
            self.game.queued_input = None;
            self.game.phone_launch = false;
            self.game.phone_restart = false;
            return;
        }
        self.game.ticks += 1;
        let mut input = match self.game.queued_input.take() {
            Some(queued) => super::game_input::merged(queued, input),
            None => input,
        };
        self.phone_steers(now, &mut input);
        input.held = self.who_holds(&input);
        if std::mem::take(&mut self.game.phone_launch) {
            input.launch = true;
        }
        if std::mem::take(&mut self.game.phone_restart) {
            input.restart = true;
        }
        if input.restart {
            self.game.shared_control = super::game_input::SharedControl::default();
        }
        let aims = self.player_aims();
        if input.player2.is_some() {
            for (place, aim) in input.more.iter_mut().zip(aims) {
                *place = aim;
            }
        } else {
            input.player2 = aims[0];
            input.more.copy_from_slice(&aims[1..]);
        }
        self.camera_steers(now, &mut input);
        input.beat = input.beat.or_else(|| self.beat_for_game());
        input.quiet = !self.game.pulse || self.jukebox.playing();
        let (pulse, others, hud, light, mut sfx, lights) = {
            let mut guard = arcade.lock().unwrap_or_else(PoisonError::into_inner);
            // A difficulty changed while it plays (the picker, OSC, undo) starts it again.
            guard.set_difficulty(self.project.game.difficulty);
            guard.step(dt, input);
            (
                guard.take_rumble(),
                std::array::from_fn::<_, { MAX_PLAYERS - 1 }, _>(|p| {
                    guard.take_player_rumble(p + 1)
                }),
                guard.hud(),
                guard.light(0),
                guard.take_sounds(),
                std::array::from_fn(|p| guard.light(p + 1)),
            )
        };
        self.game.players.lights = lights;
        for (p, pulse) in others.into_iter().enumerate() {
            if let Some(pulse) = pulse {
                self.player_rumble(p + 1, pulse);
            }
        }
        if sfx.iter().any(|s| s.sfx.is_big()) && !self.game.sfx_muted {
            self.jukebox.dip();
        }
        if !sfx.is_empty() {
            let space = 32usize.saturating_sub(self.game.pending_sfx.len());
            sfx.truncate(space);
            self.game.pending_sfx.extend(sfx);
        }
        self.game.scores.watch(&hud, self.project.game.difficulty);
        self.game_feedback(now, pulse, hud, light);
        self.poll_game_source();
    }

    /// What a step of the built-in game is felt and seen as on the controller: the rumble it
    /// asked for, and the lightbar's colour: the one the game gives (`light`), else one for the
    /// rumble or for the state the game is in.
    fn game_feedback(
        &mut self,
        now: Instant,
        pulse: Option<RumblePulse>,
        hud: ArcadeHud,
        light: Option<[u8; 3]>,
    ) {
        if let Some(rgb) = light {
            if let Some(pulse) = pulse {
                self.trigger_rumble(pulse);
            }
            if self.project.game.lightbar.reactive && !self.project.blackout {
                self.game.game_reactive_rgb = Some((rgb, now + Duration::from_millis(250)));
                self.game.lamp_owner = "Game";
                if self.game.active_lightbar != rgb {
                    self.set_lightbar(rgb, 0, 0);
                }
            }
            return;
        }
        if let Some(pulse) = pulse {
            self.trigger_rumble(pulse);
            if self.project.game.lightbar.reactive && !self.project.blackout {
                let rgb = if pulse == RumblePulse::LIFE_LOST {
                    [239, 68, 68]
                } else if pulse == RumblePulse::PORTAL {
                    [168, 85, 247]
                } else if pulse == RumblePulse::DOOR_BREACH {
                    [250, 204, 21]
                } else if pulse == RumblePulse::BRICK {
                    [56, 189, 248]
                } else {
                    self.project.game.lightbar.rgb
                };
                self.game.game_reactive_rgb = Some((rgb, now + Duration::from_millis(1400)));
                self.game.lamp_owner = "Game";
                self.set_lightbar(rgb, 0, 0);
            }
        } else if self.project.game.lightbar.reactive && !self.project.blackout && hud.door_unlocked
        {
            self.game.game_reactive_rgb = Some(([250, 204, 21], now + Duration::from_millis(250)));
            self.game.lamp_owner = "Game";
            if self.game.active_lightbar != [250, 204, 21] {
                self.set_lightbar([250, 204, 21], 0, 0);
            }
        } else if self.project.game.lightbar.reactive
            && !self.project.blackout
            && hud.waiting_launch
        {
            self.game.game_reactive_rgb = Some(([235, 235, 245], now + Duration::from_millis(250)));
            self.game.lamp_owner = "Game";
            if self.game.active_lightbar != [235, 235, 245] {
                self.set_lightbar([235, 235, 245], 0, 0);
            }
        }
    }

    /// Drains queued retro sound events emitted by [`Self::tick_builtin_game`].
    pub fn take_game_sfx(&mut self) -> Vec<GameSound> {
        std::mem::take(&mut self.game.pending_sfx)
    }

    /// The hour the controller lamp's Solar Sun glow reads: the local hour, moved so the glow's
    /// sunrise and sunset fall on today's real ones when the ambient schedule follows the sun.
    #[must_use]
    pub fn lamp_hour(&self) -> f64 {
        lumap_core::haptics::solar_lamp_hour(self.local_hour(), self.today_sun())
    }

    /// How far the Light Bridge is from running: a lamp on, then located in a beam. With
    /// several lamps, the one that is furthest along counts.
    #[must_use]
    pub fn light_bridge_readiness(&self) -> lumap_core::game::BridgeReadiness {
        use lumap_core::game::BridgeReadiness;
        let lamps = self.room_lamps();
        let each = || {
            lamps
                .iter()
                .map(|l| BridgeReadiness::of(l.here, l.place.as_ref()))
        };
        each()
            .find(BridgeReadiness::is_ready)
            .or_else(|| each().find(|r| *r == BridgeReadiness::OutsideBeam))
            .or_else(|| each().find(|r| *r == BridgeReadiness::NotLocated))
            .unwrap_or(BridgeReadiness::ControllerOff)
    }

    /// Resolves the live Room Lamp colour, blink state, and owner for this frame.
    pub fn eval_lamp(&mut self, time_s: f64) -> ([u8; 3], u8, u8) {
        self.flash_on_tile_alert();
        let now = Instant::now();
        if !self.project.blackout {
            if let Some((rgb, blink, until)) = self.rules.notice_lightbar {
                if now < until {
                    let lit = at_brightness(rgb, self.project.game.lightbar.brightness);
                    let (on, off) = if blink { (22, 22) } else { (0, 0) };
                    self.game.active_lightbar = lit;
                    self.game.active_flash = (on, off);
                    self.game.lamp_owner = "Notification";
                    return (lit, on, off);
                }
                self.rules.notice_lightbar = None;
            }
            // A running game's own light bar, over the show's lamp but never saved into it.
            if let Some((rgb, on, off)) = self.game.dev.osc_lightbar {
                let lit = at_brightness(rgb, self.project.game.lightbar.brightness);
                self.game.active_lightbar = lit;
                self.game.active_flash = (on, off);
                self.game.lamp_owner = "Game";
                return (lit, on, off);
            }
        }
        let reactive = self
            .game
            .game_reactive_rgb
            .filter(|&(_, until)| now < until)
            .map(|(rgb, _)| rgb);
        if reactive.is_none() {
            self.game.game_reactive_rgb = None;
        }
        let lamp = lumap_core::haptics::gate_light_bridge(
            self.project.game.lightbar,
            self.light_bridge_readiness().is_ready(),
        );
        let motion = lumap_core::haptics::LampMotion {
            glow: self.lamp_glow(time_s),
            pace: self.wall_breath_pace(),
        };
        #[allow(clippy::cast_possible_truncation)]
        let raw_eval = resolve_lamp_moving(
            self.project.blackout,
            reactive,
            self.ambient_mix() as f32,
            self.lamp_hour(),
            time_s,
            motion,
            &lamp,
        );
        let eval = lumap_core::haptics::apply_power_dim(raw_eval, self.room_dim());
        self.game.active_lightbar = eval.rgb;
        self.game.active_flash = (eval.flash_on, eval.flash_off);
        self.game.lamp_owner = eval.owner;
        self.breathe_with_lamp(time_s, eval.owner);
        (eval.rgb, eval.flash_on, eval.flash_off)
    }

    /// Queues a controller rumble pulse (scaled by `project.game.vibration_percent`),
    /// respecting blackout and the vibration enable toggle.
    pub fn trigger_rumble(&mut self, pulse: RumblePulse) {
        if pulse.is_stop() {
            self.game.pending_rumble = Some(RumblePulse::STOP);
            self.game.rumble_flash_until = None;
            self.game.active_rumble_motors = (0.0, 0.0);
            return;
        }
        if self.project.blackout || !self.project.game.vibration || self.power.rumble_scale <= 0.01
        {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pct = (f32::from(self.project.game.vibration_percent) * self.power.rumble_scale)
            .round()
            .clamp(0.0, 100.0) as u8;
        let scaled = pulse.scaled(pct);
        if scaled.is_stop() {
            return;
        }
        self.game.pending_rumble = Some(match self.game.pending_rumble {
            Some(prev) if !prev.is_stop() => prev.merge(scaled),
            _ => scaled,
        });
        self.game.active_rumble_motors = (scaled.left, scaled.right);
        let flash = Duration::from_millis(u64::from(scaled.duration_ms.max(80)));
        self.game.rumble_flash_until = Some(Instant::now() + flash);
    }

    /// Queues a `DualShock` 4 lightbar RGB & hardware blink update (honouring blackout).
    pub fn set_lightbar(&mut self, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        let (target_rgb, on, off) = if self.project.blackout {
            ([0, 0, 0], 0, 0)
        } else {
            (rgb, flash_on, flash_off)
        };
        self.game.active_lightbar = target_rgb;
        self.game.active_flash = (on, off);
        self.game.pending_lightbar = Some((target_rgb, on, off));
    }

    /// Handles `/game/lightbar` from OSC, the phone remote, or Unity (`LumapHaptics.cs`): the
    /// light bar the game holds while it runs, over the Room Lamp but never saved into the
    /// show or its undo history. A preset name (`"black"` for dark), `"#RRGGBB"`, `"r,g,b"` or
    /// `"r,g,b,on,off"` holds a colour; `"off"`, `"release"`, `false` or `0` gives the light
    /// back to the Room Lamp.
    pub fn game_lightbar_control(&mut self, value: &ParamValue) -> bool {
        let lamp = match value {
            ParamValue::Bool(on) => on.then_some((self.project.game.lightbar.rgb, 0, 0)),
            ParamValue::Number(v) if !v.is_finite() => return false,
            ParamValue::Number(v) => (*v > 0.0).then_some((self.project.game.lightbar.rgb, 0, 0)),
            ParamValue::Text(spec) => match spec.trim().to_ascii_lowercase().as_str() {
                "" | "off" | "release" | "room" => None,
                _ => match LightbarConfig::parse_spec(spec) {
                    Some(lamp) => Some(lamp),
                    None => return false,
                },
            },
        };
        self.set_game_osc_lightbar(lamp);
        true
    }

    /// Handles `/game/rumble` from OSC, the phone remote, or Unity (`LumapHaptics.cs`).
    /// Accepts `Bool(false)` / `0` to stop, `Number(0..=1)` for symmetric pulse,
    /// or `Text("tap" | "brick" | "portal" | "door" | "heavy" | "heartbeat" | "max" | "stop" | "l,r,ms[,hz]")`,
    /// or `Text("clip:<name>")` to play a haptic clip on Player 1: one
    /// saved with the show, else a preset ([`lumap_core::haptics::CLIP_PRESETS`]).
    #[allow(clippy::cast_possible_truncation)]
    pub fn game_rumble_control(&mut self, value: &ParamValue) -> bool {
        let pulse = match value {
            ParamValue::Bool(false) => Some(RumblePulse::STOP),
            ParamValue::Bool(true) => Some(RumblePulse::MAX),
            ParamValue::Number(v) => {
                if *v <= 0.0 {
                    Some(RumblePulse::STOP)
                } else {
                    let amp = v.clamp(0.0, 1.0) as f32;
                    Some(RumblePulse::new(amp, amp, 220))
                }
            }
            ParamValue::Text(spec) => {
                if let Some(name) = spec.trim().strip_prefix("clip:") {
                    // The show's own clips first: one saved under a preset's name replaces it.
                    let clip = self
                        .project
                        .game
                        .saved_clip(name)
                        .cloned()
                        .or_else(|| lumap_core::haptics::HapticClip::preset(name.trim()));
                    return clip.is_some_and(|clip| {
                        self.play_haptic_clip(clip, super::pads::PadTarget::Player);
                        true
                    });
                }
                RumblePulse::parse_spec(spec)
            }
        };
        let Some(pulse) = pulse else {
            return false;
        };
        self.trigger_rumble(pulse);
        true
    }

    /// Merges live [`GamepadState`] (`DS4Windows` / `XInput`) into `input` using rising-edge
    /// triggers for Launch (Cross / A) and Restart (Options / Start) plus configurable deadzone.
    pub fn apply_gamepad(&mut self, pad: GamepadState, input: &mut ArcadeInput) {
        self.game.gamepad_state = pad;
        if !pad.connected {
            self.game.prev_south = false;
            self.game.prev_start = false;
            return;
        }
        let south = pad.buttons.has(GamepadButtons::SOUTH);
        let start = pad.buttons.has(GamepadButtons::OPTIONS);
        input.left |= pad.buttons.has(GamepadButtons::DPAD_LEFT);
        input.right |= pad.buttons.has(GamepadButtons::DPAD_RIGHT);
        input.up |= pad.buttons.has(GamepadButtons::DPAD_UP);
        input.down |= pad.buttons.has(GamepadButtons::DPAD_DOWN);
        // Sticks come centred on their measured rest (`set_pads`): this is the one deadzone.
        let dz = f32::from(self.project.game.stick_deadzone) / 100.0;
        let lx = live_input::gamepad::apply_deadzone(pad.left_x, dz);
        if lx.abs() > input.axis_x.abs() {
            input.axis_x = lx;
        }
        let ly = live_input::gamepad::apply_deadzone(pad.left_y, dz);
        if ly.abs() > input.axis_y.abs() {
            input.axis_y = ly;
        }
        input.launch |= south && !self.game.prev_south;
        input.restart |= start && !self.game.prev_start;
        if let Some((tx, ty)) = pad.touch {
            input.pointer_x = Some(tx);
            input.pointer_y = Some(ty);
        }
        self.game.prev_south = south;
        self.game.prev_start = start;
    }

    /// Switches Game Mode on or off and binds the Spout receiver when enabled.
    pub fn toggle_game_mode(&mut self, enabled: bool) -> bool {
        if enabled {
            self.request_stage_owner(super::stage::StageTarget::SpoutGame, "Game Mode (Spout)");
        } else {
            self.stop_builtin_game_runtime();
            // The game is gone: its light bar goes back to the Room Lamp.
            self.game.dev.osc_lightbar = None;
            self.game.dev.feed.reset();
        }
        let changed = self.game_settings(|g| g.enabled = enabled);
        if enabled {
            self.sync_game_source();
            self.status = format!(
                "Game Mode on: waiting for Spout sender {:?}",
                self.project.game.spout_sender
            );
        } else if changed {
            self.status = "Game Mode off".to_string();
        }
        changed
    }

    /// Updates Game Mode settings in one undoable edit and rebinds the Spout receiver if needed.
    pub fn game_settings(&mut self, f: impl FnOnce(&mut GameConfig)) -> bool {
        self.game_settings_live(true, f)
    }

    /// Updates Game Mode settings, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`].
    pub fn game_settings_live(&mut self, commit: bool, f: impl FnOnce(&mut GameConfig)) -> bool {
        if self.show_mode {
            return false;
        }
        let before = self.project.game.clone();
        let mut after = before.clone();
        f(&mut after);
        after.spout_sender = after.spout_sender.trim().to_string();
        after.osc_host = after.osc_host.trim().to_string();
        if after.osc_host.is_empty() {
            after.osc_host = lumap_core::game::DEFAULT_OSC_HOST.to_string();
        }
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        self.history.push_named(
            &mut self.project,
            "Edit game settings",
            Box::new(SetGame { before, after }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        if self.project.game.enabled {
            self.sync_game_source();
        }
        true
    }

    /// Ensures [`GAME_SOURCE_ID`] is opened in `self.sources` for the configured Spout sender
    /// (unless the built-in Room Breaker game is currently owning that slot).
    pub fn sync_game_source(&mut self) {
        if !self.project.game.enabled {
            return;
        }
        if self.game.arcade.is_some() && self.sources.contains(GAME_SOURCE_ID) {
            return;
        }
        let sender = self.project.game.spout_sender.clone();
        if self.game.bound_sender.as_deref() == Some(sender.as_str())
            && self.sources.contains(GAME_SOURCE_ID)
        {
            return;
        }
        match live_input::open(GAME_SOURCE_ID, Provider::Spout, &sender) {
            Ok(src) => {
                self.sources.insert(GAME_SOURCE_ID.to_string(), src);
                self.game.bound_sender = Some(sender);
            }
            Err(e) => {
                log::debug!("game spout receiver unavailable: {e}");
                self.game.bound_sender = Some(sender);
            }
        }
    }
}

#[cfg(test)]
#[path = "game_tests.rs"]
mod tests;
