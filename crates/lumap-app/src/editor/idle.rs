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

/// The pointer went from one place in the window to another this frame. A window that opens
/// under a resting pointer hears of its place and no more, which is nobody.
pub(super) fn pointer_moved(i: &egui::InputState) -> bool {
    i.pointer.delta() != egui::Vec2::ZERO
}

impl LumapApp {
    /// Somebody used lumap's window: a sleeping room wakes, and its stillness is counted
    /// again. The lab's own clicks are a program's. (The projector windows say so themselves, in
    /// `outputs.rs`.)
    pub(super) fn note_person_at_the_computer(&mut self, ctx: &egui::Context) {
        let lab = super::lab::plugin::is_the_lab(ctx);
        if ctx.input(somebody_used) {
            if lab {
                self.editor.controls_touched();
            } else {
                self.editor.person_touched();
            }
        } else if !lab && ctx.input(pointer_moved) {
            self.editor.person_moved();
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
