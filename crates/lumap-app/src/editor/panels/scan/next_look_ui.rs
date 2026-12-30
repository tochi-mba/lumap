//! What a finished scan says about another look, under its facts: one calm line when one was
//! enough, or where to stand next and what it brings, with the button that goes on from there.

use super::next_look_decide::{advise, Advice};
use super::ScanData;
use crate::theme::{self, LINE, RAISED};
use eframe::egui::{self, RichText, Stroke};
use lumap_vision::next_look::{GOOD_ENOUGH, OFFER_TIMEOUT_SECS, TAKE_ONE_MORE_LOOK};
use lumap_vision::next_place::{Place, Stand};
use std::time::{Duration, Instant};

/// Goes to the room map, with the place to stand on it.
pub(super) const SHOW_ME: &str = TAKE_ONE_MORE_LOOK;
/// Scans again, once the camera is turned.
pub(super) const ONCE_MORE: &str = "Scan once more";
/// Goes to where corners are dragged.
pub(super) const BY_HAND: &str = "Set the corners by hand";

/// What the person pressed.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pressed {
    /// Take the look from this place.
    Go(Place),
    /// The camera was turned: scan this projector again.
    Again,
    /// Set the corners by hand.
    ByHand,
}

/// What was drawn, and what the person pressed on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Said {
    /// An offer with a button of its own is on screen.
    pub(super) offers: bool,
    /// The button that was pressed.
    pub(super) pressed: Option<Pressed>,
}

/// The advice on one scan. It takes a moment to work out and only changes with the scan and
/// its names, so it is kept.
#[derive(Debug, Clone)]
struct Kept {
    scan: usize,
    labels: Vec<String>,
    advice: Advice,
    /// The offer was put away (by the person, or after `OFFER_TIMEOUT_SECS`).
    put_away: bool,
    /// When the offer was first shown, for auto-dismiss.
    shown_at: Option<Instant>,
}

/// Draws what `scan` (kept at `key`) says about another look.
pub(super) fn show(ui: &mut egui::Ui, scan: &ScanData, labels: &[String], key: usize) -> Said {
    let id = egui::Id::unique("lumap-next-look");
    let known = ui.ctx().data(|d| d.get_temp::<Kept>(id));
    let mut kept = known
        .filter(|k| k.scan == key && k.labels == labels)
        .unwrap_or_else(|| Kept {
            scan: key,
            labels: labels.to_vec(),
            advice: advise(scan, labels),
            put_away: false,
            shown_at: None,
        });
    let said = draw_at(
        ui,
        &kept.advice,
        &mut kept.put_away,
        &mut kept.shown_at,
        Instant::now(),
    );
    ui.ctx().data_mut(|d| d.insert_temp(id, kept));
    said
}

fn draw_at(
    ui: &mut egui::Ui,
    advice: &Advice,
    put_away: &mut bool,
    shown_at: &mut Option<Instant>,
    now: Instant,
) -> Said {
    let mut said = Said::default();
    if matches!(advice, Advice::Enough { .. }) {
        line(ui, &advice.says(), true);
        return said;
    }
    let timeout = Duration::from_secs(OFFER_TIMEOUT_SECS);
    if !*put_away {
        let since = *shown_at.get_or_insert(now);
        let elapsed = now.saturating_duration_since(since);
        if elapsed >= timeout {
            *put_away = true;
        } else {
            ui.ctx()
                .request_repaint_after(timeout.saturating_sub(elapsed).min(Duration::from_secs(1)));
        }
    }
    if *put_away {
        line(ui, "The scan is kept as it is.", true);
        return said;
    }
    said.offers = true;
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            status_line(ui, &advice.says());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let (label, hint, pressed) = match advice {
                    Advice::Go(place) if matches!(place.stand, Stand::Turn(_)) => (
                        ONCE_MORE,
                        "Turn the camera first. The new scan takes this one's place, and your \
                         surfaces come along.",
                        Pressed::Again,
                    ),
                    Advice::Go(place) => (
                        SHOW_ME,
                        "Opens the walk around the room with this scan as its first look, and \
                         the next place marked on its map.",
                        Pressed::Go(place.clone()),
                    ),
                    _ => (
                        BY_HAND,
                        "Opens Design with the wall photo, where every corner can be dragged.",
                        Pressed::ByHand,
                    ),
                };
                if theme::primary_button(ui, label)
                    .on_hover_text(hint)
                    .clicked()
                {
                    said.pressed = Some(pressed);
                }
                if ui
                    .button(GOOD_ENOUGH)
                    .on_hover_text("Keeps the scan as it is and puts this away.")
                    .clicked()
                {
                    *put_away = true;
                }
            });
        });
    said
}

/// A line a screen reader can read.
fn line(ui: &mut egui::Ui, text: &str, weak: bool) {
    let rich = RichText::new(text).small();
    let rich = if weak { rich.weak() } else { rich };
    let shown = ui.add(egui::Label::new(rich).wrap());
    shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// An offer line exposed as a polite live status message for screen readers.
fn status_line(ui: &mut egui::Ui, text: &str) {
    let shown = ui.add(egui::Label::new(RichText::new(text).small()).wrap());
    let spoken = text.to_owned();
    ui.ctx().accesskit_node_builder(shown.id, |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(spoken);
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;

    /// The card for `advice`, and what was last pressed on it.
    fn card(
        advice: Advice,
    ) -> Harness<'static, (Advice, bool, Option<Instant>, Instant, Option<Pressed>)> {
        let t0 = Instant::now();
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 240.0))
            .build_ui_state(
                |ui,
                 (advice, put_away, shown_at, now, pressed): &mut (
                    Advice,
                    bool,
                    Option<Instant>,
                    Instant,
                    Option<Pressed>,
                )| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let said = draw_at(ui, advice, put_away, shown_at, *now);
                    if said.pressed.is_some() {
                        *pressed = said.pressed;
                    }
                },
                (advice, false, None, t0, None),
            );
        h.run_steps(2);
        h
    }

    fn place(stand: Stand) -> Place {
        Place {
            stand,
            angle: Some(-35.0),
            steps: 2,
            brings: "the shelf's left side".into(),
            share: 0.04,
        }
    }

    #[test]
    fn the_offer_goes_to_the_place_it_names_and_can_be_put_away() {
        let mut h = card(Advice::Go(place(Stand::Left)));
        assert!(h
            .query_by_label(
                "Stand about two big steps to the left of where the camera stood, facing the \
                 wall. That brings the shelf's left side into view."
            )
            .is_some());
        h.get_by_label(SHOW_ME).click();
        h.run_steps(2);
        assert_eq!(h.state().4, Some(Pressed::Go(place(Stand::Left))));
        h.get_by_label(GOOD_ENOUGH).click();
        h.run_steps(2);
        assert!(h.query_by_label(SHOW_ME).is_none());
        assert!(h.query_by_label("The scan is kept as it is.").is_some());
    }

    #[test]
    fn a_camera_that_cut_the_light_off_is_turned_and_scans_again() {
        let mut h = card(Advice::Go(place(Stand::Turn("up"))));
        h.get_by_label(ONCE_MORE).click();
        h.run_steps(2);
        assert_eq!(h.state().4, Some(Pressed::Again));
    }

    #[test]
    fn what_no_photo_would_help_offers_the_way_by_hand_and_enough_offers_nothing() {
        let why = "The edges of Box are not sure, and another photo would not make them surer.";
        let mut h = card(Advice::ByHand(why.into()));
        assert!(h.query_by_label(why).is_some());
        assert!(h.query_by_label(SHOW_ME).is_none());
        h.get_by_label(BY_HAND).click();
        h.run_steps(2);
        assert_eq!(h.state().4, Some(Pressed::ByHand));

        let h = card(Advice::Enough { flat: false });
        assert!(h.query_by_label("One look was enough.").is_some());
        assert!(h.query_by_label(GOOD_ENOUGH).is_none());
    }

    #[test]
    fn an_ignored_offer_goes_away_after_twenty_seconds() {
        let mut h = card(Advice::Go(place(Stand::Left)));
        let t0 = h.state().3;
        assert!(h.query_by_label(SHOW_ME).is_some());

        h.state_mut().3 = t0 + Duration::from_secs(OFFER_TIMEOUT_SECS - 1);
        h.run_steps(2);
        assert!(h.query_by_label(SHOW_ME).is_some());

        h.state_mut().3 = t0 + Duration::from_secs(OFFER_TIMEOUT_SECS);
        h.run_steps(2);
        assert!(h.query_by_label(SHOW_ME).is_none());
        assert!(h.query_by_label("The scan is kept as it is.").is_some());
    }
}
