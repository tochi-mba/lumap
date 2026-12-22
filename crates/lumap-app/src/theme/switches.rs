//! Switches and choices: what is on or picked looks different from what is off by its shape,
//! not only by its colour, and what is off still looks like something to press.
//!
//! `egui`'s own `selectable_label` and `toggle_value` draw no frame while off, so on a panel
//! they read as plain text. Use [`toggle`] and [`choice`] there; keep `egui`'s in drop-downs.

use super::{strong_family, INK, LINE, MUTED, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, Atom, Color32, Response, RichText, Stroke, Ui, Widget};

/// The side of the mark before the words, in points.
const MARK: f32 = 11.0;

/// The least height of a switch: a finger or an unsteady mouse still hits it.
pub const TARGET: f32 = 24.0;

/// The mark before the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// A box, with a tick in it when on.
    Box,
    /// A ring, with a dot in it when picked.
    Ring,
}

/// A framed button that shows whether it is on, with a mark before its words. For
/// `ui.add_enabled`; everywhere else [`toggle`] and [`choice`] are shorter.
pub struct Switch {
    on: bool,
    text: String,
    mark: Mark,
    words: Color32,
}

impl Switch {
    /// Something that is on or off, called `text` in both states.
    pub fn toggle(on: bool, text: impl Into<String>) -> Self {
        Self {
            on,
            text: text.into(),
            mark: Mark::Box,
            words: TEXT,
        }
    }

    /// One of several, of which one is picked.
    pub fn choice(picked: bool, text: impl Into<String>) -> Self {
        Self {
            on: picked,
            text: text.into(),
            mark: Mark::Ring,
            words: TEXT,
        }
    }

    /// Writes the words in `colour`, for a line that is also a key to a picture.
    pub fn words(mut self, colour: Color32) -> Self {
        self.words = colour;
        self
    }
}

fn paint_mark(painter: &egui::Painter, rect: egui::Rect, mark: Mark, on: bool) {
    let c = rect.center();
    match (mark, on) {
        (Mark::Box, false) => {
            painter.rect_stroke(rect, 3.0, Stroke::new(1.2, MUTED), egui::StrokeKind::Inside);
        }
        (Mark::Box, true) => {
            painter.rect_filled(rect, 3.0, SIGNAL);
            let tick = vec![
                c + egui::vec2(-3.0, 0.2),
                c + egui::vec2(-0.8, 2.4),
                c + egui::vec2(3.2, -2.4),
            ];
            painter.line(tick, Stroke::new(1.7, INK));
        }
        (Mark::Ring, false) => {
            painter.circle_stroke(c, MARK / 2.0 - 0.6, Stroke::new(1.2, MUTED));
        }
        (Mark::Ring, true) => {
            painter.circle_stroke(c, MARK / 2.0 - 0.6, Stroke::new(1.2, SIGNAL));
            painter.circle_filled(c, 3.0, SIGNAL);
        }
    }
}

impl Widget for Switch {
    fn ui(self, ui: &mut Ui) -> Response {
        let Self {
            on,
            text,
            mark,
            words,
        } = self;
        let enabled = ui.is_enabled();
        let sign = Atom::paint(egui::Vec2::splat(MARK), move |ui: &Ui, args| {
            paint_mark(ui.painter(), args.rect, mark, on);
        });
        let (fill, line) = if on {
            (SIGNAL.linear_multiply(0.14), SIGNAL.linear_multiply(0.6))
        } else {
            (RAISED, LINE)
        };
        // The colour of the words is the same in both states, so the width is too.
        let words = RichText::new(text.clone()).color(if enabled { words } else { MUTED });
        let r = ui.add(
            egui::Button::new((sign, words))
                .fill(fill)
                .stroke(Stroke::new(1.0, line))
                .min_size(egui::vec2(0.0, TARGET)),
        );
        // The keyboard is shown by the ring every widget has (`focus.rs`).
        if r.hovered() {
            ui.painter().rect_stroke(
                r.rect,
                4.0,
                Stroke::new(1.0, if on { SIGNAL } else { MUTED }),
                egui::StrokeKind::Inside,
            );
        }
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &text));
        r
    }
}

/// A switch that turns `on` over when pressed; the same press turns it off again.
/// `Response::changed` says when. Its words name the thing, not the next press.
pub fn toggle(ui: &mut Ui, on: &mut bool, text: impl Into<String>) -> Response {
    let mut r = ui.add(Switch::toggle(*on, text));
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r
}

/// One of several choices that stand side by side.
pub fn choice(ui: &mut Ui, picked: bool, text: impl Into<String>) -> Response {
    ui.add(Switch::choice(picked, text))
}

/// Gives a control its full name for a screen reader, while the eye reads the short word on
/// it: "Remove" on every row, and "Remove sofa" to whoever hears it. The full name begins with
/// the word on the control, so voice control finds it by what is seen. What kind of control it
/// is and whether it is on stay as they were.
pub fn named(response: Response, full_name: &str) -> Response {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_label(full_name));
    response
}

/// Says of a field that what is typed in it is a secret, also while it is shown: the lab reads
/// no text of such a field (`lab::plugin::widgets`).
pub fn secret(response: Response) -> Response {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::PasswordInput);
    });
    response
}

/// A "..." that opens a menu: the way to it for who does not right-click, or uses the keyboard.
/// Heard as "More for `what`".
pub fn more(ui: &mut Ui, what: &str, menu: impl FnOnce(&mut Ui)) -> Response {
    let opened = ui.menu_button("...", menu);
    named(opened.response, &format!("More for {what}"))
}

/// Tells a screen reader whether what this control switches is on: for an icon that shows it.
pub fn says_on(response: &Response, on: bool) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_toggled(egui::accesskit::Toggled::from(on));
    });
}

/// Tells a screen reader whether what this control folds is open.
pub fn expands(response: &Response, open: bool) {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
}

/// The line that opens and closes a section: an arrow and the title, all of it to press.
pub fn section_line(ui: &mut Ui, title: &str, open: bool) -> Response {
    let arrow = Atom::paint(egui::Vec2::splat(12.0), move |ui: &Ui, args| {
        let icon = if open {
            super::icons::Icon::ChevronDown
        } else {
            super::icons::Icon::ChevronRight
        };
        super::icons::paint_icon(ui.painter(), args.rect, icon, MUTED);
    });
    let words = RichText::new(title).family(strong_family()).color(TEXT);
    let r = ui
        .add(
            egui::Button::new((arrow, words))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .truncate()
                .min_size(egui::vec2(0.0, TARGET)),
        )
        .on_hover_text(if open { "Fold away" } else { "Open" });
    expands(&r, open);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;

    #[derive(Default)]
    struct Seen {
        on: bool,
        changes: usize,
        picked: usize,
        removed: usize,
    }

    fn harness() -> Harness<'static, Seen> {
        Harness::builder()
            .with_size(egui::vec2(420.0, 120.0))
            .build_ui_state(
                |ui, seen: &mut Seen| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        super::super::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        if toggle(ui, &mut seen.on, "Snap").changed() {
                            seen.changes += 1;
                        }
                        for (i, text) in ["Cues", "Layers"].into_iter().enumerate() {
                            if choice(ui, seen.picked == i, text).clicked() {
                                seen.picked = i;
                            }
                        }
                        ui.add_enabled(false, Switch::toggle(true, "Hands"))
                            .on_disabled_hover_text("This test switch is fixed on");
                        for thing in ["door", "shelf"] {
                            let name = format!("Remove {thing}");
                            if named(ui.small_button("Remove"), &name).clicked() {
                                seen.removed += 1;
                            }
                        }
                    });
                },
                Seen::default(),
            )
    }

    fn is_on(h: &Harness<'static, Seen>, name: &str) -> bool {
        use egui::accesskit::Toggled;
        match h.get_by_label(name).accesskit_node().toggled() {
            Some(Toggled::True) => true,
            Some(Toggled::False) => false,
            other => panic!("{name} does not say whether it is on: {other:?}"),
        }
    }

    #[test]
    fn the_press_that_turns_a_switch_on_turns_it_off_and_it_stays_where_it_is() {
        let mut h = harness();
        h.run_steps(3);
        let off = h.get_by_label("Snap").rect();
        assert!(off.height() >= TARGET, "{off:?}");
        assert!(!is_on(&h, "Snap"));
        h.get_by_label("Snap").click();
        h.run_steps(3);
        assert!(h.state().on && is_on(&h, "Snap"));
        assert_eq!(
            h.get_by_label("Snap").rect(),
            off,
            "on or off, the same place"
        );
        h.get_by_label("Snap").click();
        h.run_steps(3);
        assert!(!h.state().on && !is_on(&h, "Snap"));
        assert_eq!(h.state().changes, 2);
    }

    #[test]
    fn a_switch_turns_over_from_the_keyboard() {
        let mut h = harness();
        h.run_steps(3);
        h.get_by_label("Snap").focus();
        h.run_steps(2);
        h.key_press(egui::Key::Space);
        h.run_steps(3);
        assert!(h.state().on);
    }

    #[test]
    fn one_of_several_is_picked_and_the_others_say_they_are_not() {
        let mut h = harness();
        h.run_steps(3);
        assert!(is_on(&h, "Cues") && !is_on(&h, "Layers"));
        h.get_by_label("Layers").click();
        h.run_steps(3);
        assert!(!is_on(&h, "Cues") && is_on(&h, "Layers"));
    }

    #[test]
    fn a_greyed_switch_still_says_it_is_on() {
        let mut h = harness();
        h.run_steps(3);
        assert!(is_on(&h, "Hands"));
        assert!(h.get_by_label("Hands").accesskit_node().is_disabled());
    }

    #[test]
    fn rows_with_the_same_word_have_names_of_their_own() {
        let mut h = harness();
        h.run_steps(3);
        assert!(h.query_by_label("Remove").is_none());
        h.get_by_label("Remove shelf").click();
        h.run_steps(3);
        assert_eq!(h.state().removed, 1);
        h.get_by_label("Remove door");
    }
}
