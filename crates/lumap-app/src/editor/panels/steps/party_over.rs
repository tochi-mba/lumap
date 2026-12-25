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
/// The answer that saves the party's show, with what was changed in it, and ends the party.
pub const KEEP_SHOW: &str = "Keep it as a show";

fn asking_id() -> egui::Id {
    egui::Id::unique("lumap-party-over-asking")
}

fn show_id() -> egui::Id {
    egui::Id::unique("lumap-party-over-show")
}

fn told_id() -> egui::Id {
    egui::Id::unique("lumap-party-over-told")
}

/// What was answered about the changes in the party's show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::editor) enum Told {
    /// They were named, and the party is to end without them.
    #[default]
    Drop,
    /// The show is to be saved, and then the party ends.
    Keep,
}

/// Takes what was answered about the changes, once.
pub(in crate::editor) fn take_told(ctx: &egui::Context) -> Option<Told> {
    ctx.data_mut(|d| d.remove_temp(told_id()))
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

/// Says whether a party's show is on, which then ends with the party, and what was `changed` in
/// it that is in no file.
pub(in crate::editor) fn note_show(ctx: &egui::Context, on: bool, changed: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(show_id(), (on, changed)));
}

/// Asks before ending one role's link (`"End this link"`).
pub(super) fn end_link_button(
    ui: &mut egui::Ui,
    role: lumap_control::web::RemoteRole,
    actions: Option<&mut crate::editor::panels::Actions>,
) {
    let ask_id = egui::Id::unique("lumap-end-link-role").with(role.slug());
    let mut asking = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(ask_id).unwrap_or(false));
    if ui
        .button("End this link")
        .on_hover_text("Make this role's old links stop working at once. Asks first.")
        .clicked()
    {
        asking = true;
        ui.ctx().data_mut(|d| d.insert_temp(ask_id, true));
    }
    if !asking {
        return;
    }
    let mut done = false;
    let mut confirm = false;
    egui::Modal::new(egui::Id::unique("lumap-end-link-modal").with(role.slug()))
        .frame(crate::theme::modal_frame())
        .show(ui.ctx(), |ui| {
            ui.heading(format!("End {} link?", role.label()));
            ui.label("Phones using this link will be signed out.");
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    done = true;
                }
                if crate::theme::danger_button(ui, "End link").clicked() {
                    confirm = true;
                    done = true;
                }
            });
        });
    if done {
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(ask_id));
    }
    if confirm {
        if let Some(a) = actions {
            a.rotate_remote_role = Some(role);
        }
    }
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
    let (show, changed) = ctx
        .data(|d| d.get_temp::<(bool, Option<String>)>(show_id()))
        .unwrap_or_default();
    let mut keep_show = false;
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
            if let Some(changed) = &changed {
                ui.label(format!(
                    "Dropped with the party, because it is not saved: {changed}. Keep it as a \
                     show saves the party's show to a file first."
                ));
            }
            ui.label(
                "Every guest and game phone is disconnected at once, also the ones that came in \
                 by the QR codes, and the game's seats and its crowd are emptied. The Guest and \
                 Game QR codes get new links, so printed copies of them stop working. The \
                 owner's link and the Show and Room links stay as they are.",
            );
            ui.colored_label(crate::theme::LIVE, "This cannot be undone.");
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let keep = ui.button(KEEP);
                if ui.memory(|m| m.focused().is_none()) {
                    keep.request_focus();
                }
                if keep.clicked() {
                    answer = Some(false);
                }
                keep_show = changed.is_some()
                    && ui
                        .button(KEEP_SHOW)
                        .on_hover_text("Saves the party's show to a file, then ends the party")
                        .clicked();
                if crate::theme::danger_button(ui, END).clicked() {
                    answer = Some(true);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if keep_show {
        // The app saves it, and ends the party once that is done.
        ctx.data_mut(|d| d.insert_temp(told_id(), Told::Keep));
        forget(ctx);
    } else if let Some(end) = answer {
        if end {
            if changed.is_some() {
                ctx.data_mut(|d| d.insert_temp(told_id(), Told::Drop));
            }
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
