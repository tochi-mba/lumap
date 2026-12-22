//! The invite links on the Known phones card: make one for the remote picked above, copy it,
//! and close it. A link that has ended (its time, **Close this link** or **Party's over**) is
//! no longer listed, so nobody copies a dead one.

use super::{push_known_phone_action, KnownPhonesUiAction, KnownPhonesUiState};
use crate::editor::web_page_ui::refuse_all_but_a_person;
use eframe::egui::{self, RichText};
use lumap_control::web::RemoteRole;

/// Makes a link for the remote picked above.
pub const MAKE: &str = "Make an invite link";
const COPY: &str = "Copy invite link";
/// Ends one link; the phones it let in stay.
pub const CLOSE: &str = "Close this link";

/// One open invitation, as the card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteRow {
    /// The invitation's id, which **Close this link** names.
    pub id: String,
    /// What a phone that opens it may do.
    pub role: RemoteRole,
    /// How long it stays open, in words ("open for 9 more minutes").
    pub left: String,
    /// The address to send.
    pub link: String,
}

/// How long an invitation that ends at `expires` (`None`: when it is closed) has at `now`.
#[must_use]
pub fn left_in_words(expires: Option<u64>, now: u64) -> String {
    match expires.map(|at| at.saturating_sub(now)) {
        None => "open until you close it".into(),
        Some(secs) if secs < 60 => "open for less than a minute".into(),
        Some(secs) => format!(
            "open for {}",
            lumap_core::words::count(usize::try_from(secs / 60).unwrap_or(usize::MAX), "minute")
        ),
    }
}

fn copied_id() -> egui::Id {
    egui::Id::unique("lumap-invite-copied")
}

/// **Make an invite link** for `role`.
pub(super) fn make_button(ui: &mut egui::Ui, role: RemoteRole) {
    let then = if lumap_control::web::phones::PhoneStore::requires_approval(role) {
        "The phone shows two digits; you press Allow beside the same two here."
    } else {
        "It lets in every phone it is sent on to, until it ends."
    };
    let made = ui.button(MAKE).on_hover_text(format!(
        "Makes a link to send to a phone on this Wi-Fi. It is let in as {} and remembered. {then}",
        role.label()
    ));
    if made.clicked() && !refuse_all_but_a_person(ui.ctx()) {
        push_known_phone_action(ui.ctx(), KnownPhonesUiAction::MakeInvite(role));
    }
}

/// The links that are open now.
pub(super) fn rows(ui: &mut egui::Ui, snap: &KnownPhonesUiState) {
    let copied = ui.ctx().data(|d| d.get_temp::<String>(copied_id()));
    for row in &snap.invites {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} link", row.role.label())).small());
            ui.label(RichText::new(&row.left).weak().small());
            let copy = crate::theme::named(
                ui.small_button(COPY)
                    .on_hover_text("Copies the link, to send to the phone in a message."),
                &format!("{COPY}, {}, {}", row.role.label(), row.left),
            );
            if copy.clicked() {
                ui.ctx().copy_text(row.link.clone());
                ui.ctx()
                    .data_mut(|d| d.insert_temp(copied_id(), row.id.clone()));
            }
            let close = crate::theme::named(
                ui.small_button(CLOSE).on_hover_text(
                    "Lets no more phones in by this link. The phones that came in by it stay.",
                ),
                &format!("{CLOSE}, {}, {}", row.role.label(), row.left),
            );
            if close.clicked() {
                push_known_phone_action(ui.ctx(), KnownPhonesUiAction::CloseInvite(row.id.clone()));
            }
            if copied.as_deref() == Some(row.id.as_str()) {
                ui.label(
                    RichText::new("Copied. Send it to the phone.")
                        .weak()
                        .small(),
                );
            }
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{known_phones_card, set_known_phones_ui, take_known_phones_actions};
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn a_link_is_made_for_the_picked_remote_copied_and_closed() {
        let mut applied = false;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if !applied {
                crate::theme::apply(ui.ctx());
                applied = true;
            }
            known_phones_card(ui, RemoteRole::Room);
        });
        h.run_steps(2);
        assert!(
            h.query_by_label_contains(COPY).is_none(),
            "no link, nothing to copy"
        );
        h.get_by_label(MAKE).click();
        h.run_steps(1);
        assert_eq!(
            take_known_phones_actions(&h.ctx),
            [KnownPhonesUiAction::MakeInvite(RemoteRole::Room)]
        );

        set_known_phones_ui(
            &h.ctx,
            KnownPhonesUiState {
                invites: vec![InviteRow {
                    id: "inv-3".into(),
                    role: RemoteRole::Room,
                    left: left_in_words(Some(700), 160),
                    link: "http://192.0.2.7:9000/?invite=made-up".into(),
                }],
                ..KnownPhonesUiState::default()
            },
        );
        h.run_steps(2);
        assert!(h.query_by_label("open for 9 minutes").is_some());
        h.get_by_label_contains(COPY).click();
        h.run_steps(2);
        assert!(h.query_by_label("Copied. Send it to the phone.").is_some());
        h.get_by_label_contains(CLOSE).click();
        h.run_steps(1);
        assert_eq!(
            take_known_phones_actions(&h.ctx),
            [KnownPhonesUiAction::CloseInvite("inv-3".into())]
        );
    }

    #[test]
    fn how_long_a_link_stays_open_is_said_in_words() {
        assert_eq!(left_in_words(None, 5), "open until you close it");
        assert_eq!(left_in_words(Some(100), 50), "open for less than a minute");
        assert_eq!(left_in_words(Some(110), 50), "open for 1 minute");
        assert_eq!(left_in_words(Some(650), 50), "open for 10 minutes");
    }
}
