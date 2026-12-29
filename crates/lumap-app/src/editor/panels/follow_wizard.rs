//! GUI alert banner (`"The projector was bumped. Put the picture back?"`, with *Put it back*,
//! *Choose new places* and *Leave it where it is*) and modal `"Redesign ambient layout"` wizard
//! for `ambient-follows-projector`, and the question about something that stays in a
//! projector's light (*Scan again* / *It stays there*).

use super::{Actions, PanelState};
use eframe::egui::{self, RichText};

/// Renders the moved-projector floating notice banner and optional Redesign wizard dialog.
pub fn overlay(ctx: &egui::Context, state: &mut PanelState, actions: &mut Actions) {
    let Some(alert) = &mut state.moved_alert else {
        if let Some(notice) = &state.light_notice {
            light_notice_banner(ctx, notice, actions);
        }
        return;
    };

    if alert.wizard_open {
        redesign_wizard_dialog(ctx, alert, actions);
        return;
    }

    moved_alert_banner(ctx, alert, actions);
}

/// Asks about a light that no longer lands as it was scanned, which lumap cannot put right.
/// What *Scan again* does.
pub(crate) const LIGHT_SCAN: &str = "Scan again: a minute or two of patterns on the wall, \
     longer in daylight. Your pieces then fit the room as it is now.";
/// What *It stays there* does.
pub(crate) const LIGHT_STAYS: &str = "It stays there: nothing moves, and lumap stops asking until \
     this projector is scanned again.";

fn light_notice_banner(
    ctx: &egui::Context,
    notice: &crate::editor::follow::LightNotice,
    actions: &mut Actions,
) {
    let max_w = (ctx.content_rect().width() - 32.0).clamp(200.0, 560.0);
    egui::Area::new(egui::Id::unique("lumap-light-notice"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 54.0))
        .show(ctx, |ui| {
            crate::theme::toast_frame(true).show(ui, |ui| {
                ui.set_max_width(max_w);
                ui.add(egui::Label::new(&notice.say).wrap());
                for what in [LIGHT_SCAN, LIGHT_STAYS] {
                    let what = RichText::new(what).small().color(crate::theme::MUTED);
                    ui.add(egui::Label::new(what).wrap());
                }
                ui.horizontal(|ui| {
                    if crate::theme::primary_button(ui, "Scan again")
                        .on_hover_text(format!(
                            "Scan {} now, so that your pieces fit the room as it is",
                            notice.projector
                        ))
                        .clicked()
                    {
                        actions.light_scan_again = true;
                        actions.scan = Some((
                            crate::editor::scan::Kind::Full,
                            Some(notice.projector.clone()),
                        ));
                    }
                    if ui
                        .button("It stays there")
                        .on_hover_text(
                            "Leave everything where it is. lumap stops checking this projector \
                             by itself until you scan it again.",
                        )
                        .clicked()
                    {
                        actions.light_stays = true;
                    }
                });
            });
        });
}

fn redesign_wizard_dialog(
    ctx: &egui::Context,
    alert: &mut crate::editor::follow::MovedAlert,
    actions: &mut Actions,
) {
    let mut open = true;
    let vp = ctx.content_rect();
    let max_w = (vp.width() - 32.0).clamp(200.0, 520.0);
    let max_scroll_h = (vp.height() - 180.0).clamp(120.0, 420.0);
    egui::Window::new("Redesign ambient layout")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(max_w)
        .max_width(max_w)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(format!(
                "Projector `{}` moved {:.0} px. New places for what was on it:",
                alert.projector, alert.px
            ));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("lumap-follow-wizard-scroll")
                .auto_shrink([false, true])
                .max_height(max_scroll_h)
                .show(ui, |ui| {
                    if alert.proposals.is_empty() {
                        ui.label(
                            RichText::new("The last scan found no surface to move to. Scan the room again in Rig, then choose new places.")
                                .weak()
                                .small(),
                        );
                    } else {
                        for prop in &alert.proposals {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&prop.piece_id).strong());
                                ui.label("->");
                                ui.label(&prop.target_face);
                                ui.label(RichText::new(&prop.words).weak().small());
                            });
                        }
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !alert.proposals.is_empty()
                    && crate::theme::primary_button(ui, "Apply redesign").clicked()
                {
                    actions.follow_apply_redesign = true;
                }
                if ui
                    .button("Hand to lab")
                    .on_hover_text("Copy a status note and leave layout ready for the AI lab")
                    .clicked()
                {
                    actions.follow_hand_to_lab = true;
                }
                if ui.button("Cancel").clicked() {
                    actions.follow_close_wizard = true;
                }
            });
        });
    if !open {
        actions.follow_close_wizard = true;
    }
}

fn moved_alert_banner(
    ctx: &egui::Context,
    alert: &crate::editor::follow::MovedAlert,
    actions: &mut Actions,
) {
    let max_w = (ctx.content_rect().width() - 32.0).max(200.0);
    egui::Area::new(egui::Id::unique("lumap-projector-moved-alert"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 54.0))
        .show(ctx, |ui| {
            crate::theme::toast_frame(true).show(ui, |ui| {
                ui.set_max_width(max_w);
                ui.horizontal_wrapped(|ui| {
                    crate::theme::pill_tone(ui, "Bumped", crate::theme::PillTone::Live);
                    ui.label(crate::editor::put_back::BUMPED);
                    ui.label(
                        RichText::new(format!("{} shifted {:.0} px", alert.projector, alert.px))
                            .color(crate::theme::MUTED),
                    );
                    if !alert.stopped_pieces.is_empty() {
                        ui.label(
                            RichText::new(lumap_core::bumped_pieces::waiting_bar_line(
                                &alert.projector,
                            ))
                            .color(crate::theme::MUTED),
                        );
                    }
                    let back = crate::theme::primary_button(ui, crate::editor::put_back::PUT_BACK)
                        .on_hover_text(crate::editor::put_back::PUT_BACK_HOW);
                    let name =
                        format!("{}: {}", crate::editor::put_back::PUT_BACK, alert.projector);
                    if crate::theme::named(back, &name).clicked() {
                        actions.follow_refit = true;
                    }
                    if ui
                        .small_button("Choose new places")
                        .on_hover_text(
                            "Open the wizard to re-place fallen pieces onto nearby faces",
                        )
                        .clicked()
                    {
                        actions.follow_open_wizard = true;
                    }
                    if ui
                        .small_button(lumap_core::bumped_pieces::LEAVE_IT_LABEL)
                        .on_hover_text(
                            "Dismiss this alert, leave surfaces where they are, and show the \
                             pieces it hid again",
                        )
                        .clicked()
                    {
                        actions.follow_ignore = true;
                    }
                });
            });
        });
}
