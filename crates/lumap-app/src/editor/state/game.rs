//! Game Mode state: Spout receiver lifecycle, built-in Room Breaker arcade game, ambient
//! fallback status, and Stage Kit export.

use super::Editor;
use lumap_core::arcade::{ArcadeHud, ArcadeInput, RoomBreaker};
use lumap_core::game::{
    build_stage_kit, resolve_lamp, GameConfig, LightbarConfig, RumblePulse, GAME_SOURCE_ID,
};
use lumap_core::haptics::DEFAULT_LIGHTBAR_RGB;
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_sources::live_input::gamepad::{GamepadButtons, GamepadState};
use lumap_sources::live_input::{self, Provider};
use lumap_sources::timepiece::WallClock as _;
use lumap_sources::{Frame, FrameSource};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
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

/// Resolution the built-in Room Breaker arcade engine renders at.
const ARCADE_WIDTH: u32 = 960;
/// Height the built-in Room Breaker arcade engine renders at.
const ARCADE_HEIGHT: u32 = 540;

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
    /// True when the built-in Room Breaker game is active.
    pub builtin_active: bool,
}

/// Live [`FrameSource`] rendering [`RoomBreaker`] over pure `#000000` black.
struct ArcadeFrameSource {
    game: Arc<Mutex<RoomBreaker>>,
    rgba: Vec<u8>,
    frame: Option<Arc<Frame>>,
}

impl ArcadeFrameSource {
    fn new(game: Arc<Mutex<RoomBreaker>>) -> Self {
        Self {
            game,
            rgba: vec![0u8; (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize],
            frame: None,
        }
    }
}

impl FrameSource for ArcadeFrameSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        let needed = (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize;
        let guard = self.game.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(arc) = self.frame.as_mut().and_then(Arc::get_mut) {
            if (arc.width, arc.height) == (ARCADE_WIDTH, ARCADE_HEIGHT) && arc.rgba.len() == needed
            {
                guard.render_rgba(ARCADE_WIDTH, ARCADE_HEIGHT, &mut arc.rgba);
                drop(guard);
                return self.frame.clone();
            }
        }
        if self.rgba.len() != needed {
            self.rgba.resize(needed, 0);
        }
        guard.render_rgba(ARCADE_WIDTH, ARCADE_HEIGHT, &mut self.rgba);
        drop(guard);
        let built = Arc::new(Frame {
            width: ARCADE_WIDTH,
            height: ARCADE_HEIGHT,
            rgba: std::mem::take(&mut self.rgba),
        });
        self.frame = Some(Arc::clone(&built));
        Some(built)
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

/// Runtime Game Mode bookkeeping held on [`Editor`].
#[derive(Debug)]
pub struct GameRuntime {
    /// Sender name currently bound to [`GAME_SOURCE_ID`] in `Editor::sources`.
    pub bound_sender: Option<String>,
    /// Last directory a Stage Kit was exported to.
    pub last_export: Option<PathBuf>,
    /// Number of vision OSC packets sent in Game Mode.
    pub osc_sent: u64,
    /// Active built-in Room Breaker game instance.
    pub arcade: Option<Arc<Mutex<RoomBreaker>>>,
    /// Last pointer X (0..=1) from camera spot/hand tracking.
    pub pointer_x: Option<f32>,
    /// Timestamp of the last built-in game simulation step.
    pub last_tick: Option<Instant>,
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
    /// Last HID lightbar `(rgb, flash_on, flash_off)` pushed to the live gamepad hub.
    pub last_sent_lightbar: Option<([u8; 3], u8, u8)>,
    /// Timestamp of the last HID lightbar write (for 20 Hz Bluetooth rate limiting).
    pub last_lightbar_sent_at: Option<Instant>,
    /// Live snapshot of a running/failed optical controller location scan.
    pub beacon_view: Option<crate::editor::scan::beacon::BeaconView>,
    /// Phone remote touch gamepad steer (`-1.0..=1.0`).
    pub phone_steer: f32,
    /// Phone remote touch pad horizontal target (`0.0..=1.0`).
    pub phone_pointer_x: Option<f32>,
    /// Expiry instant for active phone gamepad steer/pointer input.
    pub phone_input_until: Option<Instant>,
    /// Pending one-shot launch press from the phone remote gamepad.
    pub phone_launch: bool,
    /// Pending one-shot restart press from the phone remote gamepad.
    pub phone_restart: bool,
    /// Queued OSC `(address, floats)` messages from phone gamepad inputs.
    pub pending_game_osc: Vec<(String, Vec<f32>)>,
}

impl Default for GameRuntime {
    fn default() -> Self {
        Self {
            bound_sender: None,
            last_export: None,
            osc_sent: 0,
            arcade: None,
            pointer_x: None,
            last_tick: None,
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
            last_sent_lightbar: None,
            last_lightbar_sent_at: None,
            beacon_view: None,
            phone_steer: 0.0,
            phone_pointer_x: None,
            phone_input_until: None,
            phone_launch: false,
            phone_restart: false,
            pending_game_osc: Vec::new(),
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
        let phase = if !cfg.enabled {
            GamePhase::Off
        } else if builtin_active {
            GamePhase::Live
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
        self.project.game.enabled && self.game.arcade.is_some()
    }

    /// HUD snapshot for the built-in Room Breaker game, if active.
    #[must_use]
    pub fn builtin_game_hud(&self) -> Option<ArcadeHud> {
        self.game
            .arcade
            .as_ref()
            .map(|g| g.lock().unwrap_or_else(PoisonError::into_inner).hud())
    }

    /// Starts the built-in Room Breaker game mapped to the current calibrated room surfaces.
    pub fn start_builtin_game(&mut self) {
        let kit = build_stage_kit(&self.project);
        let arcade = Arc::new(Mutex::new(RoomBreaker::from_stage_kit(&kit)));
        self.game.arcade = Some(Arc::clone(&arcade));
        self.game.last_tick = Some(Instant::now());
        self.game.pointer_x = None;
        self.game.bound_sender = None;
        self.edit(|p| p.game.enabled = true);
        self.sources.insert(
            GAME_SOURCE_ID.to_string(),
            Box::new(ArcadeFrameSource::new(arcade)),
        );
        self.sources.poll();
        self.status =
            "Room Breaker live on stage: Space to launch, A/D or Arrows to steer".to_string();
    }

    /// Stops the built-in Room Breaker game and disables Game Mode.
    pub fn stop_builtin_game(&mut self) {
        self.game.arcade = None;
        self.game.last_tick = None;
        self.game.pointer_x = None;
        self.game.bound_sender = None;
        self.game.game_reactive_rgb = None;
        self.trigger_rumble(RumblePulse::STOP);
        self.edit(|p| p.game.enabled = false);
        self.status = "Room Breaker stopped".to_string();
    }

    /// Restarts the built-in Room Breaker game cleanly at Wave 1.
    pub fn restart_builtin_game(&mut self) {
        if let Some(arcade) = &self.game.arcade {
            arcade
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .restart();
            self.sources.poll();
            self.status = "Room Breaker restarted".to_string();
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
        if !self.project.game.enabled {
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

    /// Advances the built-in Room Breaker simulation with keyboard + optional camera/gamepad/phone input.
    pub fn tick_builtin_game(&mut self, now: Instant, mut input: ArcadeInput) {
        let Some(arcade) = &self.game.arcade else {
            return;
        };
        let dt = self
            .game
            .last_tick
            .map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f32())
            .clamp(0.001, 0.05);
        self.game.last_tick = Some(now);
        if self.game.phone_input_until.is_none_or(|until| now > until) {
            self.game.phone_steer = 0.0;
            self.game.phone_pointer_x = None;
            self.game.phone_input_until = None;
        } else {
            if input.axis_x.abs() < f32::EPSILON {
                input.axis_x = self.game.phone_steer;
            }
            if input.pointer_x.is_none() {
                input.pointer_x = self.game.phone_pointer_x;
            }
        }
        if std::mem::take(&mut self.game.phone_launch) {
            input.launch = true;
        }
        if std::mem::take(&mut self.game.phone_restart) {
            input.restart = true;
        }
        if input.pointer_x.is_none() {
            input.pointer_x = self.game.pointer_x;
        }
        let (pulse, hud) = {
            let mut guard = arcade.lock().unwrap_or_else(PoisonError::into_inner);
            guard.step(dt, input);
            (guard.take_rumble(), guard.hud())
        };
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

    /// Current local clock hour (`0.0..24.0`), honouring test overrides (`ambient_hour`).
    #[must_use]
    pub fn local_hour(&self) -> f64 {
        self.ambient_hour
            .unwrap_or_else(|| lumap_sources::timepiece::wall_clock().seconds_of_day() / 3600.0)
    }

    /// Resolves the live Room Lamp colour, blink state, and owner for this frame.
    pub fn eval_lamp(&mut self, time_s: f64) -> ([u8; 3], u8, u8) {
        let now = Instant::now();
        if !self.project.blackout {
            if let Some((rgb, blink, until)) = self.rules.notice_lightbar {
                if now < until {
                    let scale = f32::from(self.project.game.lightbar.brightness.min(100)) / 100.0;
                    let lit = [
                        (f32::from(rgb[0]) * scale).round().clamp(0.0, 255.0) as u8,
                        (f32::from(rgb[1]) * scale).round().clamp(0.0, 255.0) as u8,
                        (f32::from(rgb[2]) * scale).round().clamp(0.0, 255.0) as u8,
                    ];
                    let (on, off) = if blink { (22, 22) } else { (0, 0) };
                    self.game.active_lightbar = lit;
                    self.game.active_flash = (on, off);
                    self.game.lamp_owner = "Notification";
                    return (lit, on, off);
                }
                self.rules.notice_lightbar = None;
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
        #[allow(clippy::cast_possible_truncation)]
        let raw_eval = resolve_lamp(
            self.project.blackout,
            reactive,
            self.ambient_mix() as f32,
            self.local_hour(),
            time_s,
            &self.project.game.lightbar,
        );
        let eval = lumap_core::haptics::apply_power_dim(raw_eval, self.power.controller_dim);
        self.game.active_lightbar = eval.rgb;
        self.game.active_flash = (eval.flash_on, eval.flash_off);
        self.game.lamp_owner = eval.owner;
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

    /// Handles `/game/lightbar` from OSC, the phone remote, or Unity (`LumapHaptics.cs`).
    /// Accepts `"off"`, preset name, `"#RRGGBB"`, `"r,g,b"`, or `"r,g,b,on,off"`.
    pub fn game_lightbar_control(&mut self, value: &ParamValue) -> bool {
        let parsed = match value {
            ParamValue::Bool(false) => Some(([0, 0, 0], 0, 0)),
            ParamValue::Bool(true) => Some((self.project.game.lightbar.rgb, 0, 0)),
            ParamValue::Number(v) => {
                if *v <= 0.0 {
                    Some(([0, 0, 0], 0, 0))
                } else {
                    Some((self.project.game.lightbar.rgb, 0, 0))
                }
            }
            ParamValue::Text(spec) => LightbarConfig::parse_spec(spec),
        };
        let Some((rgb, on, off)) = parsed else {
            return false;
        };
        self.game_settings(|g| {
            g.lightbar.rgb = rgb;
            g.lightbar.flash_on = on;
            g.lightbar.flash_off = off;
        });
        self.set_lightbar(rgb, on, off);
        true
    }

    /// Handles `/game/rumble` from OSC, the phone remote, or Unity (`LumapHaptics.cs`).
    /// Accepts `Bool(false)` / `0` to stop, `Number(0..=1)` for symmetric pulse,
    /// or `Text("tap" | "brick" | "portal" | "door" | "heavy" | "heartbeat" | "max" | "stop" | "l,r,ms[,hz]")`.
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
            ParamValue::Text(spec) => RumblePulse::parse_spec(spec),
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
        let dz = f32::from(self.project.game.stick_deadzone) / 100.0;
        let lx = if pad.left_x.abs() <= dz {
            0.0
        } else if dz > 0.0 && dz < 0.99 {
            pad.left_x.signum() * ((pad.left_x.abs() - dz) / (1.0 - dz)).clamp(0.0, 1.0)
        } else {
            pad.left_x
        };
        if lx.abs() > input.axis_x.abs() {
            input.axis_x = lx;
        }
        input.launch |= south && !self.game.prev_south;
        input.restart |= start && !self.game.prev_start;
        if let Some((tx, _)) = pad.touch {
            input.pointer_x = Some(tx);
        }
        self.game.prev_south = south;
        self.game.prev_start = start;
    }

    /// Switches Game Mode on or off and binds the Spout receiver when enabled.
    pub fn toggle_game_mode(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.game.arcade = None;
            self.game.last_tick = None;
            self.game.game_reactive_rgb = None;
            self.trigger_rumble(RumblePulse::STOP);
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

    /// Exports `stage.json` and `stage_template.png` into `dir`.
    pub fn export_stage_kit(&mut self, dir: &Path) -> anyhow::Result<PathBuf> {
        let kit = crate::cli::write_stage_kit(&self.project, dir)?;
        let out = dir.to_path_buf();
        self.game.last_export = Some(out.clone());
        self.status = format!(
            "Exported Stage Kit ({}x{}, {} surface(s)) to {}",
            kit.canvas_width,
            kit.canvas_height,
            kit.surfaces.len(),
            out.display()
        );
        Ok(out)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Piece};
    use lumap_sources::{Frame, StaticSource};
    use std::sync::Arc;

    #[test]
    fn game_standing_transitions_off_waiting_fallback_live() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.game_standing().phase, GamePhase::Off);

        e.toggle_game_mode(true);
        assert_eq!(e.game_standing().phase, GamePhase::Waiting);

        // With an ambient piece present and fallback enabled, offline Spout falls back to ambient.
        let sid = e.project.surfaces[0].id.clone();
        let src = e.project.sources[0].id.clone();
        e.edit_ambient(|p| {
            p.ambient.put(Piece::new("bg", &sid, &src));
        });
        assert_eq!(e.game_standing().phase, GamePhase::Fallback);

        // Once frames arrive on GAME_SOURCE_ID, Game Mode goes Live.
        e.sources.insert(
            GAME_SOURCE_ID.to_string(),
            Box::new(StaticSource(Arc::new(Frame::solid(4, 4, [255, 0, 0, 255])))),
        );
        e.sources.poll();
        assert_eq!(e.game_standing().phase, GamePhase::Live);

        e.toggle_game_mode(false);
        assert_eq!(e.game_standing().phase, GamePhase::Off);
    }

    #[test]
    fn builtin_room_breaker_starts_ticks_restarts_and_stops() {
        let mut e = Editor::new(demo_project(), None);
        e.start_builtin_game();
        assert!(e.builtin_game_active());
        assert_eq!(e.game_standing().phase, GamePhase::Live);
        assert!(e.builtin_game_hud().unwrap().waiting_launch);

        e.tick_builtin_game(
            Instant::now(),
            ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
        );
        assert!(!e.builtin_game_hud().unwrap().waiting_launch);

        e.restart_builtin_game();
        assert!(e.builtin_game_hud().unwrap().waiting_launch);

        e.stop_builtin_game();
        assert!(!e.builtin_game_active());
        assert_eq!(e.game_standing().phase, GamePhase::Off);
    }

    #[test]
    fn export_stage_kit_writes_json_and_template_png() {
        let mut e = Editor::new(demo_project(), None);
        let dir = tempfile::tempdir().unwrap();
        let out = e.export_stage_kit(dir.path()).unwrap();
        assert_eq!(out, dir.path());
        assert!(dir.path().join("stage.json").is_file());
        assert!(dir.path().join("stage_template.png").is_file());
        assert_eq!(e.game_standing().last_export.as_deref(), Some(dir.path()));
    }

    #[test]
    fn trigger_rumble_scales_and_respects_toggle_and_blackout() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.game_rumble_control(&ParamValue::Text("portal".into())));
        let pulse = e.game.pending_rumble.take().unwrap();
        assert_eq!(pulse, RumblePulse::PORTAL);

        e.game_settings(|g| g.vibration_percent = 50);
        assert!(e.game_rumble_control(&ParamValue::Number(0.8)));
        let half = e.game.pending_rumble.take().unwrap();
        assert!((half.left - 0.4).abs() < 0.01);

        e.game_settings(|g| g.vibration = false);
        assert!(e.game_rumble_control(&ParamValue::Text("heavy".into())));
        assert!(e.game.pending_rumble.is_none());

        e.game_settings(|g| g.vibration = true);
        e.edit(|p| p.blackout = true);
        assert!(e.game_rumble_control(&ParamValue::Text("brick".into())));
        assert!(e.game.pending_rumble.is_none());

        assert!(e.game_rumble_control(&ParamValue::Text("stop".into())));
        assert!(e.game.pending_rumble.unwrap().is_stop());

        e.edit(|p| p.blackout = false);
        assert!(e.game_rumble_control(&ParamValue::Text("0.5, 0.9, 300, 12".into())));
        let mod_p = e.game.pending_rumble.take().unwrap();
        assert!((mod_p.rate_hz - 12.0).abs() < 0.01);

        assert!(e.game_lightbar_control(&ParamValue::Text("cyan".into())));
        assert_eq!(e.game.active_lightbar, [56, 189, 248]);
        assert_eq!(e.game.pending_lightbar.take(), Some(([56, 189, 248], 0, 0)));
        assert!(e.game_lightbar_control(&ParamValue::Text("10, 20, 30, 15, 20".into())));
        assert_eq!(e.project.game.lightbar.flash_on, 15);
        assert_eq!(e.project.game.lightbar.flash_off, 20);
    }

    #[test]
    fn phone_gamepad_drives_builtin_game_and_queues_osc() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        assert!(!e.apply_phone_gamepad(Some(0.5), None, true, false, t0));

        e.start_builtin_game();
        assert!(e.builtin_game_hud().unwrap().waiting_launch);
        assert!(e.apply_phone_gamepad(None, Some(0.8), true, false, t0));
        assert_eq!(e.game.pending_game_osc.len(), 2);
        assert_eq!(e.game.pending_game_osc[0].0, "/lumap/gamepad/pointer");
        assert_eq!(e.game.pending_game_osc[1].0, "/lumap/gamepad/launch");

        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert!(!e.builtin_game_hud().unwrap().waiting_launch);

        // Restart over phone parks back on waiting_launch and queues OSC restart.
        assert!(e.apply_phone_gamepad(None, None, false, true, t0 + Duration::from_millis(32)));
        assert!(e.builtin_game_hud().unwrap().waiting_launch);
        assert!(e
            .game
            .pending_game_osc
            .iter()
            .any(|(addr, _)| addr == "/lumap/gamepad/restart"));
    }

    #[test]
    fn arcade_frame_source_never_emits_empty_buffer_while_previous_frame_held() {
        let mut e = Editor::new(demo_project(), None);
        e.start_builtin_game();
        let arcade = Arc::clone(e.game.arcade.as_ref().unwrap());
        let mut src = ArcadeFrameSource::new(arcade);

        let f1 = src.frame(0.0).unwrap();
        let f2 = src.frame(0.016).unwrap();
        assert_eq!(f1.width, ARCADE_WIDTH);
        assert_eq!(f1.height, ARCADE_HEIGHT);
        assert_eq!(f1.rgba.len(), (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize);
        assert_eq!(f2.width, ARCADE_WIDTH);
        assert_eq!(f2.height, ARCADE_HEIGHT);
        assert_eq!(f2.rgba.len(), (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize);
    }
}
