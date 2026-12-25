//! Looks after a Set up tool left on the wall: who is at the controls, so that a tool nobody is
//! using any more comes off (`tool_stage.rs` in the session has the rest).

use super::panels::shell::Toast;
use super::LumapApp;
use eframe::egui;
use std::time::{Duration, Instant};

/// A hand this recent is somebody at the controls now.
const HERE_NOW: Duration = Duration::from_secs(1);

/// Whether a person did any of `events`: the mouse, the keys, a touch, a screen reader. A window
/// that opens, closes or loses the focus is nobody.
pub(super) fn by_hand(events: &[egui::Event]) -> bool {
    use egui::Event;
    events.iter().any(|event| {
        matches!(
            event,
            Event::PointerMoved(_)
                | Event::PointerButton { .. }
                | Event::MouseWheel { .. }
                | Event::Touch { .. }
                | Event::Zoom(_)
                | Event::Key { .. }
                | Event::Text(_)
                | Event::Ime(_)
                | Event::Paste(_)
                | Event::Copy
                | Event::Cut
                | Event::AccessKitActionRequest(_)
        )
    })
}

impl LumapApp {
    /// Takes the tool off once nobody has been at the controls for long enough, and says so
    /// again to whoever comes back. The lab's own clicks and keys are not a person's.
    pub(crate) fn tick_tool(&mut self, ctx: &egui::Context, now: Instant) {
        let pad = self.editor.game.gamepad_state.buttons.0 != 0;
        let hand = if pad {
            Some(now)
        } else {
            let this_frame = ctx.input(|i| by_hand(&i.raw.events)).then_some(now);
            self.lab.person_at(this_frame)
        };
        self.editor.tick_tool_stage(now, hand);
        if hand.is_some_and(|at| now.saturating_duration_since(at) < HERE_NOW) {
            if let Some(text) = self.editor.take_tool_note() {
                self.panels.toasts.push(Toast { text, born: now });
            }
        }
    }
}
