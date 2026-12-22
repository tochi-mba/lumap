//! **Party's over** asks once before it acts: it disconnects every guest and game phone,
//! empties the game's seats and makes the printed Guest and Game QR codes dead, and none of
//! that comes back. The question is the app's own: a sheet over the window, the safe answer
//! focused, the one that ends the party in the live colour.

use super::{push_known_phone_action, KnownPhonesUiAction};
use eframe::egui;

/// The button on the Known phones card, which asks.
pub const PARTY_OVER: &str = "Party's over";
/// The answer that ends the party.
pub const END: &str = "End the party";
/// The answer that leaves everyone in, and what Escape does.
pub const KEEP: &str = "Not yet";

fn asking_id() -> egui::Id {
    egui::Id::unique("lumap-party-over-asking")
}

fn show_id() -> egui::Id {
    egui::Id::unique("lumap-party-over-show")
}

/// Asks whether to end the party.
pub(in crate::editor) fn ask(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(asking_id(), true));
}

/// True while it is asked.
pub(in crate::editor) fn asking(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(asking_id()).unwrap_or(false))
}

/// Takes the question away with nothing done.
pub(in crate::editor) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<bool>(asking_id()));
}

/// Says whether a party's show is on, which then ends with the party.
pub(in crate::editor) fn note_show(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(show_id(), on));
}

/// The **Party's over** button, and the question it opens.
pub(super) fn button(ui: &mut egui::Ui) {
    let asked = ui.button(PARTY_OVER).on_hover_text(
        "Disconnect every guest and game phone right now, also those that came in by the QR \
         code, and give the Guest and Game QR codes new links. Asks first.",
    );
    if asked.clicked() {
        ask(ui.ctx());
    }
    sheet(ui.ctx());
}

/// The question, while it is asked. **End the party** queues
/// [`KnownPhonesUiAction::PartyOver`]; **Not yet**, Escape or a click outside leave it. The
/// card and the party's own line both draw it: the first of them in a frame does.
pub(in crate::editor) fn sheet(ctx: &egui::Context) {
    if !asking(ctx) {
        return;
    }
    let drawn = egui::Id::unique("lumap-party-over-drawn");
    let pass = ctx.cumulative_pass_nr();
    if ctx.data(|d| d.get_temp::<u64>(drawn)) == Some(pass) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(drawn, pass));
    let show = ctx.data(|d| d.get_temp::<bool>(show_id()).unwrap_or(false));
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("lumap-party-over"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading("End the party now?");
            ui.add_space(4.0);
            if show {
                ui.label(
                    "The party's show and its music stop, and what you had open comes back as \
                     it was.",
                );
            }
            ui.label(
                "Every guest and game phone is disconnected at once, also the ones that came in \
                 by the QR codes, and the game's seats and its crowd are emptied. The Guest and \
                 Game QR codes get new links, so printed copies of them stop working. The \
                 owner's link and the Show and Room links stay as they are.",
            );
            ui.colored_label(crate::theme::LIVE, "This cannot be undone.");
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(KEEP);
                if ui.memory(|m| m.focused().is_none()) {
                    keep.request_focus();
                }
                if keep.clicked() {
                    answer = Some(false);
                }
                if crate::theme::danger_button(ui, END).clicked() {
                    answer = Some(true);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if let Some(end) = answer {
        if end {
            push_known_phone_action(ctx, KnownPhonesUiAction::PartyOver);
        }
        forget(ctx);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::take_known_phones_actions;
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn partys_over_asks_first_and_only_end_the_party_ends_it() {
        let mut applied = false;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if !applied {
                crate::theme::apply(ui.ctx());
                applied = true;
            }
            button(ui);
        });
        h.run_steps(2);
        assert!(h.query_by_label(END).is_none(), "nothing is asked yet");

        // One click only asks.
        h.get_by_label(PARTY_OVER).click();
        h.run_steps(2);
        assert!(take_known_phones_actions(&h.ctx).is_empty());
        assert!(h.query_by_label("End the party now?").is_some());

        // Not yet: nothing happens and the question goes.
        h.get_by_label(KEEP).click();
        h.run_steps(2);
        assert!(take_known_phones_actions(&h.ctx).is_empty());
        assert!(h.query_by_label(END).is_none());

        // Escape leaves it too.
        h.get_by_label(PARTY_OVER).click();
        h.run_steps(2);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(take_known_phones_actions(&h.ctx).is_empty());
        assert!(h.query_by_label(END).is_none());

        // End the party: once.
        h.get_by_label(PARTY_OVER).click();
        h.run_steps(2);
        h.get_by_label(END).click();
        h.run_steps(2);
        assert_eq!(
            take_known_phones_actions(&h.ctx),
            vec![KnownPhonesUiAction::PartyOver]
        );
        assert!(h.query_by_label(END).is_none(), "the question has gone");
    }
}
