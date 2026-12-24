//! What a pet looks like, in its settings card: a row of kinds as small pictures, the parts
//! that fit the kind, its colours, its name and *Surprise me*. Every choice is one step to
//! undo.

use super::super::super::Editor;
use super::super::param_menu::moved;
use super::pet_pictures;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};
use lumap_core::pet::{
    PetConfig, PetEars, PetEyes, PetHat, PetKind, PetLook, PetMade, PetNeck, PetPattern, PetTail,
    NAME_MAX, SIZES,
};

/// The button that makes a whole new pet.
pub const SURPRISE: &str = "Surprise me";
/// The field for its name.
pub const NAME: &str = "Pet name";
/// Its second colour.
pub const SECOND: &str = "Second colour";
/// The colour of its light.
pub const GLOW: &str = "Glow colour";
/// Gives every part and colour back to the kind.
pub const PLAIN: &str = "Back to plain";

/// What the look section changed: whether anything, whether it is a whole step of its own,
/// whether typing its name has ended, and the controls whose drags end a step.
#[derive(Default)]
pub struct Changes {
    pub changed: bool,
    pub discrete: bool,
    pub named: bool,
    pub dragged: Vec<egui::Response>,
}

impl Changes {
    fn step(&mut self, on: bool) {
        self.changed |= on;
        self.discrete |= on;
    }
}

/// The accessible name of `kind`'s picture.
#[must_use]
pub fn kind_label(kind: PetKind) -> String {
    format!("Make it {}", a_kind(kind))
}

/// The whole section. Changes `cfg`; the caller puts it into the show.
pub fn look_controls(ui: &mut egui::Ui, editor: &mut Editor, cfg: &mut PetConfig) -> Changes {
    let mut out = Changes::default();
    if cfg.look.is_none() {
        ui.label(
            RichText::new(
                "This is the first Mote, as your show has always had it. Pick a kind to make it \
                 one of the new pets; Undo brings it back.",
            )
            .weak()
            .small(),
        );
    }
    out.step(kinds(ui, cfg));
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, SURPRISE)
            .on_hover_text("A whole new pet: kind, colours, clothes and a name. Undo goes back.")
            .clicked()
        {
            cfg.surprise(seed(ui));
            out.step(true);
            editor.status = format!(
                "Meet {}, {}. Undo brings back the one before.",
                cfg.called(),
                a_kind(cfg.look.as_ref().map_or(PetKind::Mote, |l| l.kind))
            );
        }
        if cfg.look.is_some()
            && ui
                .button(PLAIN)
                .on_hover_text(
                    "Its kind's own parts and colours, and nothing worn. Keeps its name.",
                )
                .clicked()
        {
            back_to_plain(cfg);
            out.step(true);
        }
    });
    if let Some(look) = &mut cfg.look {
        name(ui, look, &mut out);
        parts(ui, look, &mut out);
        body(ui, look, &mut out);
        second_colours(ui, look, &mut out);
    }
    if cfg.look.is_some() {
        size(ui, cfg, &mut out);
    }
    out
}

/// "a cat", "an owl".
#[must_use]
pub fn a_kind(kind: PetKind) -> String {
    let name = kind.label().to_lowercase();
    let vowel = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    match kind {
        PetKind::Mote => "a Mote".into(),
        _ if vowel => format!("an {name}"),
        _ => format!("a {name}"),
    }
}

/// A different number at every press.
fn seed(ui: &egui::Ui) -> u64 {
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    clock ^ ui.input(|i| i.time).to_bits()
}

fn back_to_plain(cfg: &mut PetConfig) {
    if let Some(look) = &mut cfg.look {
        let name = std::mem::take(&mut look.name);
        *look = PetLook {
            name,
            ..PetLook::of(look.kind)
        };
        cfg.color[..3].copy_from_slice(&look.kind.colour());
    }
}

/// The kinds as pictures. The one it is, and the one pointed at, move.
fn kinds(ui: &mut egui::Ui, cfg: &mut PetConfig) -> bool {
    let is = cfg.look.as_ref().map(|l| l.kind);
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for kind in PetKind::ALL.iter().copied() {
            let on = is == Some(kind);
            let (rect, r) = ui.allocate_exact_size(Vec2::new(58.0, 70.0), Sense::click());
            let r = r.on_hover_text(kind_label(kind));
            r.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, on, kind_label(kind))
            });
            if r.clicked() && !on {
                picked = Some(kind);
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let hot = r.hovered() || r.has_focus();
            let painter = ui.painter();
            painter.rect_filled(rect, 6.0, Color32::BLACK);
            let img = egui::Rect::from_min_size(rect.min + Vec2::splat(3.0), Vec2::splat(52.0));
            pet_pictures::paint(painter, img, &PetConfig::of_kind(kind), on || hot);
            painter.text(
                egui::pos2(rect.center().x, rect.bottom() - 3.0),
                egui::Align2::CENTER_BOTTOM,
                kind.label(),
                egui::FontId::proportional(10.5),
                if on {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::TEXT
                },
            );
            let edge = if on || hot {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            };
            painter.rect_stroke(
                rect,
                6.0,
                Stroke::new(if on { 2.0 } else { 1.0 }, edge),
                egui::StrokeKind::Inside,
            );
        }
    });
    if let Some(kind) = picked {
        cfg.set_kind(kind);
    }
    picked.is_some()
}

fn name(ui: &mut egui::Ui, look: &mut PetLook, out: &mut Changes) {
    ui.horizontal(|ui| {
        let label = ui.label(NAME);
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut look.name)
                    .char_limit(NAME_MAX)
                    .hint_text("Give it a name")
                    .desired_width(150.0),
            )
            .labelled_by(label.id);
        if r.changed() {
            look.name = PetLook::clean_name(&look.name);
            out.changed = true;
        }
        // Leaving the field ends the step, so a whole name is one Undo.
        out.named = r.lost_focus();
    });
}

/// A list of `offered` choices called `title`; left out when there is nothing to choose.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    title: &str,
    now: T,
    offered: &[T],
    label: impl Fn(T) -> &'static str,
) -> Option<T> {
    if offered.len() < 2 {
        return None;
    }
    let mut picked = None;
    egui::ComboBox::from_label(title)
        .selected_text(label(now))
        .show_ui(ui, |ui| {
            for c in offered.iter().copied() {
                if ui.selectable_label(c == now, label(c)).clicked() && c != now {
                    picked = Some(c);
                }
            }
        });
    picked
}

fn parts(ui: &mut egui::Ui, look: &mut PetLook, out: &mut Changes) {
    let kind = look.kind;
    let is = look.build([1.0; 4]);
    if let Some(c) = choice(ui, "Ears or horns", is.ears, kind.ears(), PetEars::label) {
        look.ears = Some(c);
        out.step(true);
    }
    if let Some(c) = choice(ui, "Tail", is.tail, kind.tails(), PetTail::label) {
        look.tail = Some(c);
        out.step(true);
    }
    if let Some(c) = choice(ui, "Eyes", is.eyes, PetEyes::ALL, PetEyes::label) {
        look.eyes = Some(c);
        out.step(true);
    }
    if let Some(c) = choice(
        ui,
        "Pet pattern",
        is.pattern,
        PetPattern::ALL,
        PetPattern::label,
    ) {
        look.pattern = Some(c);
        out.step(true);
    }
    let made = |m: PetMade| {
        if m == PetMade::Fur {
            kind.covering()
        } else {
            m.label()
        }
    };
    if let Some(c) = choice(ui, "Made of", is.made_of, PetMade::ALL, made) {
        look.made_of = c;
        out.step(true);
    }
    if let Some(c) = choice(ui, "Hat", is.hat, PetHat::ALL, PetHat::label) {
        look.hat = c;
        out.step(true);
    }
    if let Some(c) = choice(ui, "Round its neck", is.neck, kind.necks(), PetNeck::label) {
        look.neck = c;
        out.step(true);
    }
    let glasses = ui.checkbox(&mut look.glasses, "Glasses").changed();
    out.step(glasses);
}

fn body(ui: &mut egui::Ui, look: &mut PetLook, out: &mut Changes) {
    let r = ui
        .add(
            egui::Slider::new(&mut look.body, 0.0..=1.0)
                .show_value(false)
                .text("Round to long"),
        )
        .on_hover_text("Its body, from a round one on the left to a long one on the right.");
    out.changed |= moved(&r);
    out.dragged.push(r);
}

fn second_colours(ui: &mut egui::Ui, look: &mut PetLook, out: &mut Changes) {
    let is = look.build([1.0; 4]);
    for (title, now, slot) in [
        (SECOND, is.second, &mut look.second),
        (GLOW, is.glow, &mut look.glow),
    ] {
        let mut c = now;
        let r = ui
            .horizontal(|ui| {
                let label = ui.label(title);
                ui.color_edit_button_rgb(&mut c).labelled_by(label.id)
            })
            .inner;
        if r.changed() {
            *slot = Some(c);
            out.changed = true;
        }
        out.dragged.push(r);
    }
}

/// Sizes by name; the *Scale* slider below sets any size between.
fn size(ui: &mut egui::Ui, cfg: &mut PetConfig, out: &mut Changes) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Size");
        ui.spacing_mut().item_spacing.x = 4.0;
        for (name, scale) in SIZES {
            let on = (cfg.scale - scale).abs() < 1e-3;
            if ui.selectable_label(on, name).clicked() && !on {
                cfg.scale = scale;
                out.step(true);
            }
        }
    });
}
