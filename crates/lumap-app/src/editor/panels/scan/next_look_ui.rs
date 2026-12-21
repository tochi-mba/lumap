//! Quiet post-scan UI for "one more look only when it helps".
//!
//! Shows a single calm line when one look was enough. When one extra photo would clearly help,
//! asks once with one signal-coloured button ("Take one more look") and one plain dismissal
//! ("Good enough"), auto-dismisses after 20 seconds without losing the scan, and offers two
//! ways to take the photo: "With this camera" or "With another phone".
//!
//! Nothing takes that photo yet: the buttons only change this card's words. Until the capture is
//! built, `OFFER_ONE_MORE_LOOK` keeps the offer off the screen, so the app never says it is
//! taking a photo it does not take. The calm "One look was enough." lines still show.

use super::next_look_decide::{
    evaluate_scan, FitOutcome, NextLookOffer, OneLookDecision, PROMPT_TIMEOUT_SECS,
};
use super::ScanData;
use crate::theme::{self, LINE, RAISED, SIGNAL};
use eframe::egui::{self, RichText, Stroke};
use std::time::Duration;

/// Which capture path the user chose after accepting one more look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TakeMode {
    /// Hold the scanning camera still in the suggested spot.
    ThisCamera,
    /// Open the plain-HTTP-friendly photo upload door from another phone.
    AnotherPhone,
}

/// Whether the "Take one more look" offer is shown. Off until something projects the tags,
/// takes the photo and fits it (`evaluate_follow_up_fit` has no caller yet).
const OFFER_ONE_MORE_LOOK: bool = false;

/// Ephemeral per-scan state stored in egui temp data so we do not expand `ScanUi`.
#[derive(Debug, Clone)]
struct PromptState {
    /// egui time when this prompt was first shown.
    shown_at: f64,
    /// True after "Good enough" or once the 20-second timeout expires.
    dismissed: bool,
    /// Active follow-up capture mode, if the user chose one.
    taking: Option<TakeMode>,
    /// Result line after a follow-up photo is evaluated.
    outcome: Option<FitOutcome>,
}

/// Emits an accessible status line readable by screen readers.
fn status_line(ui: &mut egui::Ui, text: &str, weak: bool) {
    let rich = if weak {
        RichText::new(text).weak().small()
    } else {
        RichText::new(text).small()
    };
    let resp = ui.add(egui::Label::new(rich).wrap());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// Draws the post-scan "one more look" prompt or calm "One look was enough." line.
/// Returns `true` only while the offer card is actively shown with its primary button.
pub(super) fn show(ui: &mut egui::Ui, scan: &ScanData, labels: &[String], scan_key: usize) -> bool {
    let decision = evaluate_scan(scan, labels);
    let now = ui.input(|i| i.time);
    let state_id = egui::Id::unique(("lumap-next-look-prompt", scan_key));
    let mut prompt = ui.ctx().data_mut(|d| {
        d.get_temp::<PromptState>(state_id).unwrap_or(PromptState {
            shown_at: now,
            dismissed: false,
            taking: None,
            outcome: None,
        })
    });

    let showing_offer = draw_decision(ui, &decision, now, &mut prompt);
    ui.ctx().data_mut(|d| d.insert_temp(state_id, prompt));
    showing_offer
}

/// Draws what `decision` asks for; `true` while the offer card is shown.
fn draw_decision(
    ui: &mut egui::Ui,
    decision: &OneLookDecision,
    now: f64,
    prompt: &mut PromptState,
) -> bool {
    if let Some(outcome) = &prompt.outcome {
        status_line(ui, &outcome.message(), false);
        return false;
    }

    let mut showing_offer = false;
    match decision {
        OneLookDecision::Flat | OneLookDecision::GoodEnough | OneLookDecision::NoGain => {
            status_line(ui, &decision.summary_line(), true);
        }
        OneLookDecision::Ask(_) if !OFFER_ONE_MORE_LOOK => {}
        OneLookDecision::Ask(offer) => {
            let elapsed = (now - prompt.shown_at).max(0.0);
            if prompt.taking.is_none() && !prompt.dismissed && elapsed >= PROMPT_TIMEOUT_SECS {
                prompt.dismissed = true;
            }
            if prompt.dismissed {
                status_line(ui, "Scan kept. No extra photo taken.", true);
            } else {
                showing_offer = true;
                draw_offer_card(ui, offer, elapsed, prompt);
            }
        }
    }
    showing_offer
}

#[allow(clippy::too_many_lines)]
fn draw_offer_card(
    ui: &mut egui::Ui,
    offer: &NextLookOffer,
    elapsed_secs: f64,
    prompt: &mut PromptState,
) {
    let remaining = (PROMPT_TIMEOUT_SECS - elapsed_secs).ceil().max(0.0) as u32;
    let detail_tip = match &offer.target_surface {
        Some(name) => format!(
            "{name}: corner doubt about {:.1} px now, estimated {:.1} px after (uncovers {:.0}%, score {:.2}).",
            offer.worst_doubt_px,
            offer.projected_doubt_px,
            offer.uncover_share * 100.0,
            offer.score,
        ),
        None => format!(
            "Corner doubt about {:.1} px now, estimated {:.1} px after (uncovers {:.0}%, score {:.2}).",
            offer.worst_doubt_px,
            offer.projected_doubt_px,
            offer.uncover_share * 100.0,
            offer.score,
        ),
    };

    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(
            1.0,
            if prompt.taking.is_some() {
                SIGNAL
            } else {
                LINE
            },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            status_line(ui, &offer.headline, false);

            match prompt.taking {
                None => {
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let take = theme::named(
                            theme::primary_button(ui, "Take one more look")
                                .on_hover_text(&detail_tip),
                            "Take one more look",
                        );
                        if take.clicked() {
                            prompt.taking = Some(TakeMode::ThisCamera);
                        }
                        let skip = theme::named(
                            ui.button("Good enough")
                                .on_hover_text("Keep the scan as it is and hide this question."),
                            "Good enough, keep this scan",
                        );
                        if skip.clicked() {
                            prompt.dismissed = true;
                        }
                        ui.label(
                            RichText::new(format!("Hides in {remaining} s"))
                                .weak()
                                .small(),
                        );
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::named(
                            ui.small_button("With this camera"),
                            "Take one more look with this camera",
                        )
                        .clicked()
                        {
                            prompt.taking = Some(TakeMode::ThisCamera);
                        }
                        if theme::named(
                            ui.small_button("With another phone"),
                            "Take one more look with another phone",
                        )
                        .clicked()
                        {
                            prompt.taking = Some(TakeMode::AnotherPhone);
                        }
                    });
                }
                Some(TakeMode::ThisCamera) => {
                    ui.add_space(4.0);
                    let dir = offer.view.direction_words();
                    status_line(
                        ui,
                        &format!(
                            "Hold the camera still from {dir} while the wall shows tags. \
                             lumap takes the photo by itself once it sees at least 12 tags."
                        ),
                        true,
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::named(
                            ui.small_button("With another phone"),
                            "Switch to another phone",
                        )
                        .clicked()
                        {
                            prompt.taking = Some(TakeMode::AnotherPhone);
                        }
                        if theme::named(ui.small_button("Cancel"), "Cancel extra photo").clicked() {
                            prompt.taking = None;
                        }
                    });
                }
                Some(TakeMode::AnotherPhone) => {
                    ui.add_space(4.0);
                    let dir = offer.view.direction_words();
                    status_line(
                        ui,
                        &format!(
                            "Open the phone remote link on any phone, stand to {dir}, tap the \
                             camera button, and send one photo. It uploads to /api/photo/upload \
                             over your home network and works on the plain link without the \
                             certificate."
                        ),
                        true,
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::named(
                            ui.small_button("With this camera"),
                            "Switch to this camera",
                        )
                        .clicked()
                        {
                            prompt.taking = Some(TakeMode::ThisCamera);
                        }
                        if theme::named(ui.small_button("Cancel"), "Cancel extra photo").clicked() {
                            prompt.taking = None;
                        }
                    });
                }
            }
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::next_look_decide::CandidateView;
    use super::*;
    use egui_kittest::kittest::Queryable as _;

    fn sample_offer() -> NextLookOffer {
        NextLookOffer {
            view: CandidateView::Left35,
            headline: "One photo from the left would show the side of Box 2 and set its size."
                .into(),
            target_surface: Some("Box 2".into()),
            worst_doubt_px: 3.5,
            projected_doubt_px: 1.1,
            uncover_share: 0.05,
            score: 1.18,
        }
    }

    #[test]
    fn offer_card_shows_single_primary_button_and_dismisses() {
        let offer = sample_offer();
        let prompt = PromptState {
            shown_at: 0.0,
            dismissed: false,
            taking: None,
            outcome: None,
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 220.0))
            .build_ui_state(
                |ui, (off, st): &mut (NextLookOffer, PromptState)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    if !st.dismissed {
                        draw_offer_card(ui, off, 2.0, st);
                    }
                },
                (offer, prompt),
            );
        h.run_steps(2);
        assert!(h.query_by_label("Take one more look").is_some());
        assert!(h
            .query_by_label("Take one more look with this camera")
            .is_some());
        assert!(h
            .query_by_label("Take one more look with another phone")
            .is_some());

        h.get_by_label("Good enough, keep this scan").click();
        h.run_steps(2);
        assert!(h.state().1.dismissed);
    }

    #[test]
    fn no_offer_to_take_a_photo_while_nothing_takes_it() {
        let prompt = PromptState {
            shown_at: 0.0,
            dismissed: false,
            taking: None,
            outcome: None,
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 220.0))
            .build_ui_state(
                |ui, (decision, st): &mut (OneLookDecision, PromptState)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    assert!(!draw_decision(ui, decision, 1.0, st));
                },
                (OneLookDecision::Ask(sample_offer()), prompt),
            );
        h.run_steps(2);
        assert!(h.query_by_label("Take one more look").is_none());
        assert!(h
            .query_by_label("Take one more look with another phone")
            .is_none());
        assert!(h.query_by_label_contains("takes the photo").is_none());
    }

    #[test]
    fn offer_card_switches_between_camera_and_phone_modes() {
        let offer = sample_offer();
        let prompt = PromptState {
            shown_at: 0.0,
            dismissed: false,
            taking: None,
            outcome: None,
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 240.0))
            .build_ui_state(
                |ui, (off, st): &mut (NextLookOffer, PromptState)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    draw_offer_card(ui, off, 1.0, st);
                },
                (offer, prompt),
            );
        h.run_steps(2);
        h.get_by_label("Take one more look with another phone")
            .click();
        h.run_steps(2);
        assert_eq!(h.state().1.taking, Some(TakeMode::AnotherPhone));
        assert!(h.query_by_label("Switch to this camera").is_some());
    }
}
