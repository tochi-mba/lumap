//! What the updater is told about the moment.
//!
//! The updater does nothing during a show or with a projector window open. A room that is
//! always on is always live with its window open, so it would never hear of an update. While
//! the ambient scene has been on the wall, untouched, for [`QUIET`], nobody is performing: the
//! updater may look for an update and fetch it then. Installing still always asks, and it is
//! refused while show mode is on or a projector window is open, idle or not, because it closes
//! lumap.

use super::LumapApp;
use crate::update::flow::Moment;
use eframe::egui;
use std::time::Instant;

/// How long the ambient scene has to have been on, untouched, before the updater may work.
pub const QUIET: f64 = 600.0;

/// A click, a key or the wheel this frame: somebody is at the window. Asked before the keys are
/// handled, since a handled key is taken out of the frame.
pub(super) fn somebody_used(i: &egui::InputState) -> bool {
    i.events.iter().any(|e| {
        matches!(
            e,
            egui::Event::PointerButton { pressed: true, .. }
                | egui::Event::Key { pressed: true, .. }
                | egui::Event::MouseWheel { .. }
        )
    })
}

/// A real pointer move, click, touch, key press or wheel event this frame: somebody is at the
/// window controls. Synthetic repaints and programmatic actions produce none of these.
pub(super) fn pointer_or_key(i: &egui::InputState) -> bool {
    i.events.iter().any(|e| {
        matches!(
            e,
            egui::Event::PointerMoved(_)
                | egui::Event::PointerButton { pressed: true, .. }
                | egui::Event::Key { pressed: true, .. }
                | egui::Event::MouseWheel { .. }
                | egui::Event::Touch { .. }
        )
    })
}

impl LumapApp {
    /// Somebody used lumap's window: a sleeping or absence-dimmed room wakes to the hour's
    /// level, and its stillness is counted again. (The projector windows say so themselves, in
    /// `outputs.rs`.)
    pub(super) fn note_person_at_the_computer(&mut self, ctx: &egui::Context) {
        if ctx.input(pointer_or_key) {
            self.editor.window_touched();
        }
    }

    /// True while the room only idles: the ambient scene on and untouched for [`QUIET`], and
    /// nothing being recorded.
    pub(super) fn room_idles(&self) -> bool {
        !self.record.active() && self.editor.ambient_untouched_for() >= QUIET
    }

    /// The moment as the updater should see it: the plain facts (a party is a show, also with
    /// the editor unlocked: installing would end it), and whether the room only
    /// idles (which lets it look and fetch, never install).
    pub(super) fn update_moment(&self, now: Instant) -> Moment {
        self.updater.moment(
            self.on_air() || self.editor.party_on(),
            !self.editor.open_outputs.is_empty(),
            self.room_idles(),
            now,
        )
    }
}
