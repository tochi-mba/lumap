//! How a locked surface looks in the inspector and the menus: a padlock with the word, and the
//! controls of its shape and place greyed out with the reason.

use crate::theme::icons::{paint_icon, Icon};
use eframe::egui::{self, RichText};
use lumap_core::project::Surface;
use lumap_session::state::lock::LOCKED;

/// What a lock holds and what it leaves free.
pub(super) const NOTE: &str = "Its shape, place and layer stay as they are. Press L to unlock it. \
     Its content, opacity and level can still change, and cues play on it.";

/// Draws `add` greyed out, with the reason on hover, while the surface is locked.
pub(super) fn unless_locked<R>(
    ui: &mut egui::Ui,
    locked: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let drawn = ui.add_enabled_ui(!locked, add);
    drawn.response.on_disabled_hover_text(LOCKED);
    drawn.inner
}

/// On the card of a locked surface: a padlock, the word, and what it means.
pub(super) fn note(ui: &mut egui::Ui, surface: &Surface) {
    if !surface.locked {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        paint_icon(ui.painter(), rect, Icon::Lock, crate::theme::TEXT);
        crate::theme::pill(ui, "Locked", false).on_hover_text(NOTE);
        ui.label(RichText::new("Press L to unlock it.").weak().small());
    });
}
