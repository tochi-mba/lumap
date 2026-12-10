//! Game Mode state: Spout receiver lifecycle, built-in Room Breaker arcade game, ambient
//! fallback status, and Stage Kit export.

use super::Editor;
use lumap_core::arcade::{ArcadeHud, ArcadeInput, RoomBreaker};
use lumap_core::game::{
    analyze_game_frame, build_stage_kit, resolve_lamp, stage_layout_fingerprint, FrameDiagnostics,
    GameConfig, LightbarConfig, RumblePulse, GAME_SOURCE_ID,
};
use lumap_core::haptics::DEFAULT_LIGHTBAR_RGB;
use lumap_core::params::ParamValue;
use lumap_sources::live_input::gamepad::{GamepadButtons, GamepadState};
use lumap_sources::live_input::{self, Provider};
use lumap_sources::timepiece::WallClock as _;
use lumap_sources::{Frame, FrameSource};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Resolution the built-in Room Breaker arcade engine renders at.
const ARCADE_WIDTH: u32 = 1280;
/// Height the built-in Room Breaker arcade engine renders at.
const ARCADE_HEIGHT: u32 = 720;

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
}

impl ArcadeFrameSource {
    fn new(game: Arc<Mutex<RoomBreaker>>) -> Self {
        Self {
            game,
            rgba: vec![0u8; (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize],
        }
    }
}

impl FrameSource for ArcadeFrameSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        let guard = self.game.lock().unwrap_or_else(PoisonError::into_inner);
        guard.render_rgba(ARCADE_WIDTH, ARCADE_HEIGHT, &mut self.rgba);
        drop(guard);
        Some(Arc::new(Frame {
            width: ARCADE_WIDTH,
            height: ARCADE_HEIGHT,
            rgba: self.rgba.clone(),
        }))
    }

    fn is_live(&self) -> bool {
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
    /// Last HID lightbar `(rgb, flash_on, flash_off)` pushed per slot (`0..=3`) and broadcast (`4`).
    pub last_sent_lightbar: [Option<([u8; 3], u8, u8)>; 5],
    /// Timestamp of the last HID lightbar write (for 20 Hz Bluetooth rate limiting).
    pub last_lightbar_sent_at: Option<Instant>,
    /// Live snapshot of a running/failed optical controller location scan.
    pub beacon_view: Option<crate::editor::scan::beacon::BeaconView>,
    /// Summary of the most recent multi-controller beacon probe (`total`, found, out-of-view).
    pub beacon_summary: Option<crate::editor::scan::beacon::BeaconSummary>,
    /// Short manual white-LED identify flash `(hid_index, expiry)` triggered from the UI.
    pub identify_flash: Option<(u8, Instant)>,
    /// Live incoming game frame health metrics (resolution match, border bleed, FPS).
    pub diagnostics: Option<FrameDiagnostics>,
    /// Raw `Arc<Frame>` pointer observed on the previous diagnostics sample to count unique frames.
    pub last_frame_ptr: usize,
    /// Arrival timestamps of recent distinct game frames within a 1-second rolling window.
    pub frame_times: std::collections::VecDeque<Instant>,
    /// Layout fingerprint last written to `project.game.stage_sync_dir`.
    pub last_synced_fingerprint: Option<u64>,
    /// Timestamp of the last Stage Kit auto-sync attempt (used to debounce drags).
    pub last_sync_at: Option<Instant>,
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
            last_sent_lightbar: [None; 5],
            last_lightbar_sent_at: None,
            beacon_view: None,
            beacon_summary: None,
            identify_flash: None,
            diagnostics: None,
            last_frame_ptr: 0,
            frame_times: std::collections::VecDeque::new(),
            last_synced_fingerprint: None,
            last_sync_at: None,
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
            } else if cfg.fallback_to_ambient && self.project.ambient_drawable_at(self.ambient_time)
            {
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

    /// Opens placed, enabled projector windows when no projector window is open yet so Game Mode
    /// appears on the wall right away instead of leaving desktop wallpaper behind.
    fn ensure_game_outputs_open(&mut self) {
        if self.open_outputs.is_empty() && !self.show_mode {
            self.open_outputs = self
                .project
                .outputs
                .iter()
                .filter(|o| o.enabled && o.placement.is_some())
                .map(|o| o.id.clone())
                .collect();
        }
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
        self.ensure_game_outputs_open();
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

    /// Advances the built-in Room Breaker simulation with keyboard + optional camera/gamepad input.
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
        let eval = resolve_lamp(
            self.project.blackout,
            reactive,
            self.ambient_mix() as f32,
            self.local_hour(),
            time_s,
            &self.project.game.lightbar,
        );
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
        if self.project.blackout || !self.project.game.vibration {
            return;
        }
        let scaled = pulse.scaled(self.project.game.vibration_percent);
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

    /// Flashes one connected Sony HID controller bright white briefly + haptic tap to identify it.
    pub fn identify_controller(&mut self, hid_index: u8) {
        self.game.identify_flash = Some((hid_index, Instant::now() + Duration::from_millis(380)));
        self.trigger_rumble(RumblePulse::TAP);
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
            self.ensure_game_outputs_open();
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
        let changed = self.edit(|p| {
            f(&mut p.game);
            p.game.spout_sender = p.game.spout_sender.trim().to_string();
            p.game.osc_host = p.game.osc_host.trim().to_string();
            if p.game.osc_host.is_empty() {
                p.game.osc_host = lumap_core::game::DEFAULT_OSC_HOST.to_string();
            }
        });
        if self.project.game.enabled {
            self.sync_game_source();
        }
        changed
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

    /// Exports `stage.json`, `stage_template.png`, and `stage_mask.png` into `dir`.
    pub fn export_stage_kit(&mut self, dir: &Path) -> anyhow::Result<PathBuf> {
        let kit = crate::cli::write_stage_kit(&self.project, dir)?;
        let out = dir.to_path_buf();
        self.game.last_export = Some(out.clone());
        self.status = format!(
            "Exported Stage Kit (stage.json, stage_template.png, stage_mask.png · {}x{}, {} surface(s)) to {}",
            kit.canvas_width,
            kit.canvas_height,
            kit.surfaces.len(),
            out.display()
        );
        Ok(out)
    }

    /// Measures incoming Spout/built-in game resolution, border bleed, and live FPS.
    pub fn sample_game_diagnostics(&mut self, now: Instant) {
        if !self.project.game.enabled {
            self.game.diagnostics = None;
            self.game.last_frame_ptr = 0;
            self.game.frame_times.clear();
            return;
        }
        let Some(frame) = self
            .sources
            .frame(GAME_SOURCE_ID)
            .filter(|_| self.sources.standby(GAME_SOURCE_ID).is_none())
        else {
            self.game.diagnostics = None;
            return;
        };
        let ptr = Arc::as_ptr(&frame) as usize;
        if ptr != self.game.last_frame_ptr {
            self.game.last_frame_ptr = ptr;
            self.game.frame_times.push_back(now);
        }
        while self
            .game
            .frame_times
            .front()
            .is_some_and(|&t| now.saturating_duration_since(t) > Duration::from_secs(1))
        {
            self.game.frame_times.pop_front();
        }
        let fps = self.game.frame_times.len() as f32;
        let kit = build_stage_kit(&self.project);
        let expected = if self.builtin_game_active() {
            (ARCADE_WIDTH, ARCADE_HEIGHT)
        } else {
            (kit.canvas_width, kit.canvas_height)
        };
        self.game.diagnostics = Some(analyze_game_frame(
            frame.width,
            frame.height,
            &frame.rgba,
            expected,
            fps,
        ));
    }

    /// Links (or clears) an external Stage Kit sync folder so layout edits auto-export live.
    pub fn set_stage_sync_dir(&mut self, dir: Option<PathBuf>) {
        let next = dir
            .as_deref()
            .map(|p| p.display().to_string())
            .filter(|s| !s.trim().is_empty());
        self.game_settings(|g| g.stage_sync_dir = next);
        self.game.last_synced_fingerprint = None;
        self.game.last_sync_at = None;
        if let Some(path) = dir {
            if let Err(e) = self.export_stage_kit(&path) {
                log::warn!("initial stage sync export failed: {e}");
                self.status = format!("Stage auto-sync failed: {e}");
            } else {
                let kit = build_stage_kit(&self.project);
                self.game.last_synced_fingerprint = Some(stage_layout_fingerprint(&kit));
                self.game.last_sync_at = Some(Instant::now());
            }
        } else {
            self.status = "Stage Kit auto-sync folder unlinked".to_string();
        }
    }

    /// Re-exports `stage.json`, `stage_template.png`, and `stage_mask.png` to
    /// `project.game.stage_sync_dir` whenever calibrated surfaces change (debounced to 350 ms).
    /// Returns `true` when an updated Stage Kit was written.
    pub fn sync_stage_kit_if_needed(&mut self, now: Instant) -> bool {
        let Some(dir) = self
            .project
            .game
            .stage_sync_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
        else {
            return false;
        };
        let kit = build_stage_kit(&self.project);
        let fp = stage_layout_fingerprint(&kit);
        if self.game.last_synced_fingerprint == Some(fp) {
            return false;
        }
        if self
            .game
            .last_sync_at
            .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(350))
        {
            return false;
        }
        self.game.last_sync_at = Some(now);
        match crate::cli::write_stage_kit(&self.project, &dir) {
            Ok(_) => {
                self.game.last_synced_fingerprint = Some(fp);
                self.game.last_export = Some(dir);
                true
            }
            Err(e) => {
                log::warn!("stage kit auto-sync failed: {e}");
                false
            }
        }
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
    fn export_stage_kit_writes_json_template_and_mask_png() {
        let mut e = Editor::new(demo_project(), None);
        let dir = tempfile::tempdir().unwrap();
        let out = e.export_stage_kit(dir.path()).unwrap();
        assert_eq!(out, dir.path());
        assert!(dir.path().join("stage.json").is_file());
        assert!(dir.path().join("stage_template.png").is_file());
        assert!(dir.path().join("stage_mask.png").is_file());
        assert_eq!(e.game_standing().last_export.as_deref(), Some(dir.path()));
    }

    #[test]
    fn starting_game_auto_opens_only_placed_enabled_outputs() {
        let mut p = demo_project();
        p.outputs[0].placement = Some(lumap_core::project::Placement {
            monitor: String::new(),
            x: 1920,
            y: 0,
        });
        p.outputs[1].placement = None;
        let mut e = Editor::new(p, None);
        assert!(e.open_outputs.is_empty());
        e.start_builtin_game();
        assert_eq!(e.open_outputs, vec!["left".to_string()]);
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
    fn sample_game_diagnostics_and_stage_sync_track_live_changes() {
        let mut e = Editor::new(demo_project(), None);
        e.toggle_game_mode(true);
        // Simulate external Spout frame with wrong size and bright skybox border.
        let sky = Arc::new(Frame::solid(640, 360, [80, 120, 200, 255]));
        e.sources
            .insert(GAME_SOURCE_ID.to_string(), Box::new(StaticSource(sky)));
        e.sources.poll();
        let t0 = Instant::now();
        e.sample_game_diagnostics(t0);
        let diag = e.game.diagnostics.unwrap();
        assert!(!diag.resolution_matches);
        assert!(diag.edge_bleed_warning);

        let dir = tempfile::tempdir().unwrap();
        e.set_stage_sync_dir(Some(dir.path().to_path_buf()));
        let after_link = Instant::now();
        assert!(!e.sync_stage_kit_if_needed(after_link + Duration::from_secs(1)));

        // Moving a surface invalidates the fingerprint and triggers a fresh sync.
        let sid = e.project.surfaces[0].id.clone();
        let mut w = e.project.surfaces[0].warp.clone();
        if let lumap_core::warp::WarpKind::Quad(ref mut q) = w {
            q.corners[0].x += 0.05;
        }
        e.set_warp(&sid, w);
        assert!(e.sync_stage_kit_if_needed(after_link + Duration::from_secs(2)));
        assert!(dir.path().join("stage.json").is_file());
        assert!(dir.path().join("stage_mask.png").is_file());
    }
}
