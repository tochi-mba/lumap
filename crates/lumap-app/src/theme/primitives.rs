//! Shared studio UI primitives: status pills, action buttons, frames, keycaps, list rows,
//! property rows, and collapsible section cards.

use super::icons::{paint_icon, Icon};
use super::said::{after_an_icon, ICON, LEAD};
use super::switches::section_line;
use super::{
    mono_small, strong_family, INK, LINE, LIVE, MUTED, PANEL, RAISED, SIGNAL, TEXT, TOKENS,
};
use eframe::egui::{self, Color32, CornerRadius, Response, RichText, Stroke, Ui};

/// A section title with a hairline underneath. The text is the
/// widget's accessible name, unchanged, so tests and screen readers see the plain title.
pub fn section_header(ui: &mut Ui, title: &str) -> Response {
    ui.add_space(TOKENS.item_gap);
    let r = ui.add(egui::Label::new(
        RichText::new(title)
            .size(13.0)
            .family(strong_family())
            .color(TEXT),
    ));
    let rect = ui.available_rect_before_wrap();
    let y = ui.cursor().top() + 2.0;
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0, LINE));
    ui.add_space(TOKENS.item_gap);
    r
}

/// Visual weight for [`pill_tone`] and [`interactive_pill`]. Signal and live are the only colours:
/// a warning, a failure and a piece of information carry an icon instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillTone {
    /// Idle or informational readout.
    Neutral,
    /// Active, ready, connected, or ON state (signal lime).
    Signal,
    /// Show mode, recording, blackout, or learning state (live coral).
    Live,
    /// Non-fatal caution, Hold Wall, unsaved, or scan warning (a triangle).
    Warning,
    /// Fatal error or disconnected projector (a crossed circle, a bright edge).
    Danger,
    /// Something to know (an "i").
    Info,
}

fn pill_colors(tone: PillTone) -> (Color32, Color32, Color32) {
    match tone {
        PillTone::Neutral => (MUTED, RAISED, LINE),
        PillTone::Signal => (SIGNAL, SIGNAL.linear_multiply(0.14), SIGNAL),
        PillTone::Live => (LIVE, LIVE.linear_multiply(0.18), LIVE),
        PillTone::Warning => (TEXT, RAISED, MUTED),
        PillTone::Danger => (TEXT, RAISED, TEXT),
        PillTone::Info => (TEXT, RAISED, LINE),
    }
}

/// The icon in front of a pill's words, for the tones that have no colour of their own.
fn pill_icon(tone: PillTone) -> Option<Icon> {
    match tone {
        PillTone::Neutral | PillTone::Signal | PillTone::Live => None,
        PillTone::Warning => Some(Icon::Warning),
        PillTone::Danger => Some(Icon::Error),
        PillTone::Info => Some(Icon::Info),
    }
}

/// The one button in a group that does the main thing: signal fill, ink text.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    primary_button_wide(ui, text, 0.0)
}

/// A [`primary_button`] at least `width` points wide, to line up with the buttons below it.
pub fn primary_button_wide(ui: &mut Ui, text: &str, width: f32) -> Response {
    // Its own edge, as the buttons below it have one: without, it is two points lower.
    let edge = if width > 0.0 { 1.0 } else { 0.0 };
    ui.add(
        egui::Button::new(RichText::new(text).color(INK).family(strong_family()))
            .fill(SIGNAL)
            .stroke(Stroke::new(edge, SIGNAL))
            .min_size(egui::vec2(width, 0.0)),
    )
}

/// The one large [`primary_button`] of a page that asks one thing.
pub fn primary_button_large(ui: &mut Ui, text: &str) -> Response {
    let words = RichText::new(text).size(18.0).color(INK);
    ui.add(
        egui::Button::new(words.family(strong_family()))
            .fill(SIGNAL)
            .stroke(Stroke::new(1.0, SIGNAL))
            .corner_radius(CornerRadius::same(TOKENS.radius_lg))
            .min_size(egui::vec2(180.0, 48.0)),
    )
}

/// A primary button that dims cleanly to a raised neutral fill when `enabled` is false, and
/// says `why_not` when the pointer rests on it then.
pub fn primary_button_enabled(ui: &mut Ui, enabled: bool, text: &str, why_not: &str) -> Response {
    let btn = if enabled {
        egui::Button::new(RichText::new(text).color(INK).family(strong_family()))
            .fill(SIGNAL)
            .stroke(Stroke::NONE)
    } else {
        egui::Button::new(RichText::new(text).color(MUTED).family(strong_family()))
            .fill(RAISED)
            .stroke(Stroke::new(1.0, LINE))
    };
    ui.add_enabled(enabled, btn).on_disabled_hover_text(why_not)
}

/// A button that removes something or stops the show: live outline, live words.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(danger(text))
}

/// A [`danger_button`] for a row or a card, as low as egui's `small_button`.
pub fn danger_button_small(ui: &mut Ui, text: &str) -> Response {
    ui.add(danger(text).small())
}

/// The [`danger_button`] itself, for a place that sizes it. One that cannot be pressed now is
/// `ui.add_enabled(can, danger(..))`: egui dims it.
pub fn danger(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(LIVE).family(strong_family()))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, LIVE))
}

/// Shared panel card frame.
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(TOKENS.radius_md))
        .inner_margin(egui::Margin::same(TOKENS.card_padding))
}

/// Shared modal surface frame.
pub fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(TOKENS.radius_lg))
        .inner_margin(egui::Margin::same(TOKENS.modal_padding))
}

/// A small status chip styled by [`PillTone`].
pub fn pill_tone(ui: &mut Ui, text: &str, tone: PillTone) -> Response {
    // Where little of the row is left it still takes the room its words need: squeezed, it
    // would stand a letter to a line. Only one longer than a whole row goes on to the next.
    let most = ui.max_rect().width().max(PILL_ROOM);
    sized_pill(ui, text, tone, most, egui::TextWrapMode::Wrap)
}

/// Points a pill may always take, however little of its row is left.
const PILL_ROOM: f32 = 160.0;

/// A pill at most `most` points wide, whose text wraps or is cut short when it needs more.
fn sized_pill(
    ui: &mut Ui,
    text: &str,
    tone: PillTone,
    most: f32,
    longer: egui::TextWrapMode,
) -> Response {
    const ROUND: egui::Vec2 = egui::Vec2::new(9.0, 3.0);
    let (fg, bg, line) = pill_colors(tone);
    let icon = pill_icon(tone);
    let lead = if icon.is_some() { LEAD } else { 0.0 };
    let words = RichText::new(text).small().color(fg);
    let words = egui::WidgetText::from(after_an_icon(ui, words, lead));
    let room = (most - 2.0 * ROUND.x).max(0.0);
    let galley = words.into_galley(ui, Some(longer), room, egui::TextStyle::Small);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + 2.0 * ROUND, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            CornerRadius::same(TOKENS.radius_pill),
            bg,
            Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        let elided = galley.elided;
        if let Some(icon) = icon {
            let first_line = galley.size().y.min(16.0);
            let middle = rect.min + ROUND + egui::vec2(ICON / 2.0, first_line / 2.0);
            let at = egui::Rect::from_center_size(middle, egui::Vec2::splat(ICON));
            paint_icon(ui.painter(), at, icon, fg);
        }
        ui.painter().galley(rect.min + ROUND, galley, fg);
        if elided {
            return response.on_hover_text(text);
        }
    }
    response
}

/// A small status chip. `live` paints it in the live colour (show mode, blackout, learning).
pub fn pill(ui: &mut Ui, text: &str, live: bool) -> Response {
    pill_tone(
        ui,
        text,
        if live {
            PillTone::Live
        } else {
            PillTone::Neutral
        },
    )
}

/// Clickable status pill styled with [`PillTone`].
pub fn interactive_pill(ui: &mut Ui, text: &str, tone: PillTone) -> Response {
    let (fg, bg, line) = pill_colors(tone);
    let words = RichText::new(text).small().color(fg);
    let pill = match pill_icon(tone) {
        Some(icon) => {
            let sign = egui::Atom::paint(egui::Vec2::splat(ICON), move |ui, args| {
                paint_icon(ui.painter(), args.rect, icon, fg);
            });
            egui::Button::new((sign, words))
        }
        None => egui::Button::new(words),
    };
    ui.add(
        pill.fill(bg)
            .stroke(Stroke::new(1.0, line))
            .corner_radius(CornerRadius::same(TOKENS.radius_pill)),
    )
}

/// Compact monospace shortcut keycap badge (`RAISED` fill, `LINE` border).
pub fn keycap(ui: &mut Ui, shortcut: &str) -> Response {
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(TOKENS.radius_sm))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| ui.label(mono_small(shortcut).color(TEXT)))
        .inner
}

/// Selectable studio list row with optional vector icon, trailing monospace meta, and badge pill.
#[allow(dead_code)]
pub struct ListItem<'a> {
    label: &'a str,
    selected: bool,
    icon: Option<Icon>,
    badge: Option<(&'a str, PillTone)>,
    mono_meta: Option<&'a str>,
}

#[allow(dead_code)]
impl<'a> ListItem<'a> {
    /// Creates a new row with `label`.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            selected: false,
            icon: None,
            badge: None,
            mono_meta: None,
        }
    }

    /// Marks the row active / selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Prepends a monochrome vector icon tinted by selection state.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Appends a right-aligned [`PillTone`] badge.
    pub fn badge(mut self, text: &'a str, tone: PillTone) -> Self {
        self.badge = Some((text, tone));
        self
    }

    /// Appends right-aligned monospace metadata before any badge.
    pub fn mono_meta(mut self, text: &'a str) -> Self {
        self.mono_meta = Some(text);
        self
    }

    /// Draws the row and returns a clickable [`Response`] carrying `label` as its accessible name.
    pub fn show(self, ui: &mut Ui) -> Response {
        let fill = if self.selected {
            SIGNAL.linear_multiply(0.14)
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if self.selected {
            Stroke::new(1.0, SIGNAL.linear_multiply(0.45))
        } else {
            Stroke::NONE
        };
        let desired_w = ui.available_width().max(80.0);
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(desired_w, TOKENS.row_height),
            egui::Sense::click(),
        );
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.selected, self.label)
        });
        if ui.is_rect_visible(rect) {
            let bg = if resp.hovered() && !self.selected {
                RAISED
            } else {
                fill
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(TOKENS.radius_sm),
                bg,
                stroke,
                egui::StrokeKind::Inside,
            );
            let inner = rect.shrink2(egui::vec2(8.0, 2.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    if let Some(ic) = self.icon {
                        let (_, ic_rect) =
                            ui.allocate_space(egui::vec2(14.0, inner.height().min(14.0)));
                        paint_icon(
                            ui.painter(),
                            ic_rect,
                            ic,
                            if self.selected { SIGNAL } else { MUTED },
                        );
                    }
                    let font = if self.selected {
                        egui::FontId::new(13.0, strong_family())
                    } else {
                        egui::FontId::new(13.0, egui::FontFamily::Proportional)
                    };
                    let galley = ui
                        .painter()
                        .layout_no_wrap(self.label.to_owned(), font, TEXT);
                    let (_, txt_rect) = ui.allocate_space(galley.size());
                    ui.painter().galley(
                        egui::pos2(txt_rect.left(), inner.center().y - galley.size().y * 0.5),
                        galley,
                        TEXT,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((b_txt, tone)) = self.badge {
                            pill_tone(ui, b_txt, tone);
                        }
                        if let Some(meta) = self.mono_meta {
                            ui.label(mono_small(meta).color(MUTED));
                        }
                    });
                });
            });
        }
        resp
    }
}

/// Two-column inspector row (`muted label` on the left, caller control on the right).
#[allow(dead_code)]
pub struct PropertyContent<'a> {
    label: &'a str,
    label_width: f32,
}

#[allow(dead_code)]
impl<'a> PropertyContent<'a> {
    /// Creates a property row with default `96px` label column.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            label_width: 96.0,
        }
    }

    /// Overrides the fixed minimum width for the left label column.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    /// Draws the label column and invokes `add_contents` for the right-hand value widget.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        ui.horizontal(|ui| {
            ui.set_min_height(TOKENS.row_height);
            ui.add_sized(
                egui::vec2(
                    self.label_width.min(ui.available_width() * 0.45),
                    TOKENS.row_height,
                ),
                egui::Label::new(RichText::new(self.label).small().color(MUTED)),
            );
            add_contents(ui)
        })
        .inner
    }
}

/// Collapsible section card with vector chevron toggle, bold title, optional right status pill,
/// and persisted open state in egui temporary memory.
pub struct SectionCollapsingHeader<'a, S> {
    id_salt: S,
    title: &'a str,
    default_open: bool,
    status: Option<(&'a str, PillTone)>,
}

impl<'a, S: std::hash::Hash + std::fmt::Debug> SectionCollapsingHeader<'a, S> {
    /// Creates a collapsible section card keyed by `id_salt`.
    pub fn new(id_salt: S, title: &'a str) -> Self {
        Self {
            id_salt,
            title,
            default_open: true,
            status: None,
        }
    }

    /// Sets initial open state when no user toggle has been recorded yet.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Adds a right-aligned [`PillTone`] badge to the card header.
    pub fn status_pill(mut self, text: &'a str, tone: PillTone) -> Self {
        self.status = Some((text, tone));
        self
    }

    /// Renders the card and reveals `body` when open. The whole title opens and folds it, goes by
    /// the title's name and says which it is now. Returns its [`Response`].
    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> Response {
        let id = ui.make_persistent_id(self.id_salt);
        let mut open = ui
            .data_mut(|d| d.get_temp::<bool>(id))
            .unwrap_or(self.default_open);
        let toggle_resp = card_frame()
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let resp = ui
                    .horizontal(|ui| {
                        let Some((status_txt, tone)) = self.status else {
                            return section_line(ui, self.title, open);
                        };
                        // The pill first, then the title in the room that is left.
                        let half = ui.available_width() / 2.0;
                        let from_the_right = egui::Layout::right_to_left(egui::Align::Center);
                        ui.with_layout(from_the_right, |ui| {
                            let cut = egui::TextWrapMode::Truncate;
                            sized_pill(ui, status_txt, tone, half, cut);
                            let from_the_left = egui::Layout::left_to_right(egui::Align::Center);
                            ui.with_layout(from_the_left, |ui| section_line(ui, self.title, open))
                                .inner
                        })
                        .inner
                    })
                    .inner;
                if resp.clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(id, open));
                }
                if open {
                    ui.add_space(4.0);
                    body(ui);
                }
                resp
            })
            .inner;
        ui.add_space(TOKENS.section_gap);
        toggle_resp
    }
}

/// Top-bar workspace pill (`Rig`, `Design`, `Ambient`, `Interactive`, `Perform`). The active
/// workspace takes signal fill; a configured workspace that is not active carries a small
/// painted signal tick inside its fixed right padding.
pub fn workspace_tab(ui: &mut Ui, label: &str, current: bool, done: bool) -> Response {
    let fg = if current { SIGNAL } else { TEXT };
    let r = ui
        .scope(|ui| {
            let pad = if ui.ctx().content_rect().width() < 960.0 {
                11.0
            } else {
                13.0
            };
            ui.spacing_mut().button_padding = egui::vec2(pad, 3.0);
            ui.add(
                egui::Button::new(RichText::new(label).color(fg).family(strong_family()))
                    .frame_when_inactive(false)
                    .corner_radius(CornerRadius::same(TOKENS.radius_sm))
                    .min_size(egui::vec2(0.0, 24.0)),
            )
        })
        .inner;
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, label));
    if current {
        ui.painter().hline(
            r.rect.shrink(5.0).x_range(),
            r.rect.bottom() + 1.0,
            Stroke::new(2.0, SIGNAL),
        );
    }
    if done {
        r.ctx
            .accesskit_node_builder(r.id, |node| node.set_description("Set up"));
    }
    if done && !current {
        // Painted inside the tab's fixed right padding so switching tabs never shifts widths.
        let c = egui::pos2(r.rect.right() - 5.5, r.rect.center().y);
        let tick = [
            c + egui::vec2(-2.4, 0.0),
            c + egui::vec2(-0.6, 1.8),
            c + egui::vec2(2.6, -1.8),
        ];
        ui.painter().line(tick.to_vec(), Stroke::new(1.6, SIGNAL));
    }
    r
}

/// A short message in the corner. An error has a bright edge; what it is, its "Error" pill says.
pub fn toast_frame(error: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, if error { TEXT } else { LINE }))
        .corner_radius(CornerRadius::same(TOKENS.radius_md))
        .inner_margin(egui::Margin::symmetric(14, 10))
}

/// What an empty list says: a title in text and a hint in muted.
pub fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    ui.add_space(TOKENS.section_gap);
    ui.label(RichText::new(title).family(strong_family()));
    ui.label(RichText::new(hint).weak().small());
    ui.add_space(TOKENS.section_gap);
}
