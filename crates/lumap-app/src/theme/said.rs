//! What a message means, said with an icon and with words, never with a colour of its own.
//!
//! Signal and live are lumap's only colours. A warning, a failure and a piece of information are
//! in the body text's colour with an icon in front, and a screen reader hears what the icon says
//! as the message's description. Its name stays the words themselves.

use super::icons::{paint_icon, Icon};
use super::{strong_family, MUTED, RAISED, SIGNAL, TEXT, TOKENS};
use eframe::egui::{
    self, text::LayoutJob, Color32, FontSelection, Label, Response, RichText, Stroke, Ui,
};

/// The side of the icon in front of a message, in points.
pub(super) const ICON: f32 = 12.0;
/// From the start of the icon to the start of the words, in points.
pub(super) const LEAD: f32 = 17.0;

/// What a [`notice`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// How a thing stands, with nothing to do about it.
    Plain,
    /// What is chosen, or a heading: no icon, the signal colour on its edge.
    Chosen,
    /// Something was done.
    Done,
    /// Something to know before going on.
    Careful,
    /// Something could not be done.
    Wrong,
}

impl Notice {
    fn sign(self) -> Option<(Icon, &'static str)> {
        match self {
            Self::Plain | Self::Chosen => None,
            Self::Done => Some((Icon::Check, "Done")),
            Self::Careful => Some((Icon::Warning, "Careful")),
            Self::Wrong => Some((Icon::Error, "Could not")),
        }
    }

    fn edge(self) -> Color32 {
        match self {
            Self::Chosen | Self::Done => SIGNAL,
            Self::Plain | Self::Careful => MUTED,
            Self::Wrong => TEXT,
        }
    }
}

/// `words` with `lead` points free in front of them, for an icon to be painted there.
pub(super) fn after_an_icon(ui: &Ui, words: RichText, lead: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let align = ui.text_valign();
    words.append_to(&mut job, ui.style(), FontSelection::Default, align);
    if let Some(first) = job.sections.first_mut() {
        first.leading_space = lead;
    }
    job
}

/// `words` as a label behind the icon of `how`.
fn said(ui: &mut Ui, words: RichText, how: Notice) -> Response {
    let words = words.color(TEXT);
    let Some((icon, means)) = how.sign() else {
        return ui.label(words);
    };
    // A label in a wrapped row sets its own first indent, so there the icon is a thing before it.
    let row = ui.layout();
    let (response, at) = if row.main_dir() == egui::Direction::LeftToRight && row.main_wrap() {
        let (at, _) = ui.allocate_exact_size(egui::Vec2::splat(ICON), egui::Sense::hover());
        (ui.label(words), at)
    } else {
        let job = after_an_icon(ui, words, LEAD);
        let response = ui.add(Label::new(job));
        let first_line = response.rect.height().min(16.0);
        let top = response.rect.top() + (first_line - ICON) / 2.0;
        let at = egui::Rect::from_min_size(
            egui::pos2(response.rect.left(), top),
            egui::Vec2::splat(ICON),
        );
        (response, at)
    };
    paint_icon(ui.painter(), at, icon, TEXT);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(means));
    response
}

/// Words that warn, behind the caution triangle.
pub fn caution(ui: &mut Ui, words: impl Into<RichText>) -> Response {
    said(ui, words.into(), Notice::Careful)
}

/// Words that say what went wrong, behind the crossed circle.
pub fn fault(ui: &mut Ui, words: impl Into<RichText>) -> Response {
    said(ui, words.into(), Notice::Wrong)
}

/// A message in a box of its own: an icon for what it is, then its words.
pub fn notice(ui: &mut Ui, label: &str, how: Notice) -> Response {
    let r = egui::Frame::new()
        .fill(RAISED)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .corner_radius(TOKENS.radius_sm)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            said(ui, RichText::new(label).family(strong_family()), how);
        })
        .response;
    ui.painter().vline(
        r.rect.left() + 1.5,
        r.rect.shrink(3.0).y_range(),
        Stroke::new(3.0, how.edge()),
    );
    r
}

#[cfg(test)]
mod tests {
    use super::super::apply;
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;

    fn shown(add: impl Fn(&mut Ui) + 'static) -> Harness<'static> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(420.0, 300.0))
            .build_ui(move |ui| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                add(ui);
            });
        h.run_steps(3);
        h
    }

    /// Whether the outline of the caution triangle is drawn in `within`.
    fn triangle(h: &Harness<'_>, within: egui::Rect) -> bool {
        fn in_shape(shape: &egui::Shape, within: egui::Rect) -> bool {
            match shape {
                egui::Shape::Path(p) => {
                    p.closed
                        && p.points.len() == 3
                        && p.points.iter().all(|at| within.contains(*at))
                }
                egui::Shape::Vec(all) => all.iter().any(|s| in_shape(s, within)),
                _ => false,
            }
        }
        let shapes = &h.output().shapes;
        shapes.iter().any(|s| in_shape(&s.shape, within))
    }

    #[test]
    fn a_message_keeps_its_words_as_its_name_and_says_what_it_is() {
        let h = shown(|ui| {
            notice(ui, "Two scans were moved", Notice::Done);
            notice(ui, "The file is open elsewhere", Notice::Wrong);
            notice(ui, "Surface door", Notice::Chosen);
            caution(ui, "The camera was turned");
        });
        for (words, means) in [
            ("Two scans were moved", Some("Done")),
            ("The file is open elsewhere", Some("Could not")),
            ("Surface door", None),
            ("The camera was turned", Some("Careful")),
        ] {
            let node = h.get_by_label(words);
            let says = node.accesskit_node().description();
            assert_eq!(says.as_deref(), means, "{words}");
        }
    }

    #[test]
    fn the_icon_stands_in_front_of_the_words_in_a_column_and_in_a_wrapped_row() {
        let h = shown(|ui| {
            caution(ui, "In a column");
            ui.add_space(30.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Before it");
                caution(ui, "In a row");
            });
        });
        let column = h.get_by_label("In a column").rect();
        assert!(triangle(&h, column), "{column:?}");
        let row = h.get_by_label("In a row").rect();
        let (before, gap) = (h.get_by_label("Before it").rect(), ICON);
        assert!(row.left() >= before.right() + gap, "{before:?} {row:?}");
        let between = egui::Rect::from_min_max(
            egui::pos2(before.right(), row.top() - 4.0),
            egui::pos2(row.left(), row.bottom() + 4.0),
        );
        assert!(triangle(&h, between), "{between:?}");
    }
}
