//! The controller's motion: a shake of the show remote fires the rules' "Controller shaken"
//! ([`lumap_core::rules::RuleTrigger::GamepadShake`]), and with `/game/tilt` on, tilting a
//! pad sideways steers the game like its left stick.
//!
//! Only pads that report motion count: a `DualSense` or `DualShock` 4 over `DS4Windows` UDP or
//! read straight over HID. An Xbox (`XInput`) pad has no motion sensors.

use super::Editor;
use lumap_core::arcade::ArcadeInput;
use lumap_core::rules::shake::ShakeDetector;
use lumap_core::rules::RuleEvent;
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadState};
use std::time::Instant;

#[path = "pad_pointer_state.rs"]
mod pointer_state;

pub(crate) use pointer_state::{first_pen, PadPaintCanvases};
pub use pointer_state::{PadPointerEntry, PadPointerHub, PadPointerView};

/// The shake watch and the clock it is read on.
#[derive(Debug, Clone, Default)]
pub struct PadMotion {
    /// The detector on the show remote's accelerometer.
    pub shake: ShakeDetector,
    /// When the watch started (its readings are timed from here).
    epoch: Option<Instant>,
    /// How many shakes were told (the controller card may show it).
    pub shakes: u32,
    /// When the most recent shake was detected.
    pub last_shake: Option<Instant>,
    /// Gyroscope pointers for all connected motion-capable controllers.
    pub pointers: PadPointerHub,
}

/// The tilt left alone around level, as a share of full tilt.
pub const TILT_DEADZONE: f32 = 0.12;

impl Editor {
    /// Feeds the show remote's accelerometer to the shake watch and fires the shake rules on a
    /// shake, and updates every connected controller's gyro pointer. Called by
    /// [`Editor::set_pads_at`] every frame.
    pub fn watch_shake(&mut self, now: Instant) {
        self.update_pad_pointers(now);
        let pad = self.remote_pad();
        let busy = self.builtin_game_active();
        let m = &mut self.game.pads.motion;
        if !pad.connected || !pad.motion || busy {
            m.shake.reset();
            return;
        }
        let epoch = *m.epoch.get_or_insert(now);
        let t = now.saturating_duration_since(epoch).as_secs_f64();
        if m.shake.feed(t, pad.accel) {
            m.shakes = m.shakes.saturating_add(1);
            m.last_shake = Some(now);
            let at = self.sources.time();
            self.dispatch_rule_event(RuleEvent::GamepadShake, at);
        }
    }

    /// With `/game/tilt` on, tilting the pad sideways pushes the game's stick axis (the
    /// further of the stick and the tilt wins). Nothing for a pad with no motion.
    pub fn apply_tilt(&self, pad: &GamepadState, input: &mut ArcadeInput) {
        if !self.project.game.tilt_steer || !pad.connected {
            return;
        }
        let Some(tilt) = pad.tilt_x() else {
            return;
        };
        let x = apply_deadzone(tilt, TILT_DEADZONE);
        if x.abs() > input.axis_x.abs() {
            input.axis_x = x;
        }
    }
}

#[cfg(test)]
#[path = "pad_motion_tests.rs"]
mod tests;
