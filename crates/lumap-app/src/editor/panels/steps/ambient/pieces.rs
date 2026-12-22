//! The pieces of the ambient scene, one card each: what it shows and how bright on the first
//! line, when it shows and what can be done with it on the second, and a Customize drawer
//! (its style, whether it is a backdrop, its sound) that stays folded until asked for.

use super::super::ambient_sections::{piece_sound_drawer, SoundEdit};
use super::{shows, ALL_DAY};
use crate::editor::panels::Actions;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, RichText};
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{Ambient, DayPart, Hours, Piece, DAY_PARTS};
use lumap_core::style_pack::StylePack;
use lumap_core::sun::{format_hour, SunSchedule};

/// Where the open or folded state of a piece's Customize drawer is kept.
pub(in crate::editor) fn drawer_id(piece: &str) -> egui::Id {
    egui::Id::unique(("lumap-ambient-customize", piece))
}

/// What the cards asked for this frame, applied once the list is drawn.
#[derive(Default)]
struct Edits {
    remove: Option<String>,
    settings: Option<String>,
    dim: Option<(String, f64)>,
    commit_dim: bool,
    backdrop: Option<(String, bool)>,
    hours: Option<(String, Option<Hours>)>,
    #[allow(clippy::option_option)] // nothing asked, or the sound to set (none: silent)
    sound: Option<(String, Option<PieceSound>)>,
    #[allow(clippy::option_option)] // nothing asked, or the style to set (none: the scene's)
    pack: Option<(String, Option<StylePack>)>,
}

/// Every piece of the scene, in draw order.
pub(super) fn list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &Ambient,
    today_sun: Option<lumap_core::sun::SunTimes>,
    actions: &mut Actions,
) {
    let parts = a.effective_day_parts(today_sun);
    let mut edits = Edits::default();
    for piece in &a.pieces {
        egui::Frame::new()
            .fill(crate::theme::RAISED)
            .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let label = name_and_brightness(ui, editor, piece, &mut edits);
                super::piece_menu::attach(&label, editor, &piece.id);
                if let Some(zone) = piece.zone {
                    ui.label(
                        RichText::new(format!(
                            "Zone {:.0}% x {:.0}% at {:.0}% left, {:.0}% down",
                            zone.w * 100.0,
                            zone.h * 100.0,
                            zone.x * 100.0,
                            zone.y * 100.0,
                        ))
                        .weak()
                        .small(),
                    );
                }
                let label_id = label.id;
                let open = when_and_actions(ui, a, piece, &parts, label_id, &mut edits);
                if let Some(findings) = editor.ambient_lint.get(&piece.id) {
                    for f in findings {
                        crate::theme::fault(ui, RichText::new(&f.message).small())
                            .on_hover_text(format!("Check: {}", f.code));
                    }
                }
                if open {
                    customize_drawer(ui, piece, actions, &mut edits);
                }
            });
    }
    edits.apply(editor);
}

/// The first line: what the piece is, and how bright it shines. Returns the name, which
/// carries the piece's right-click menu.
fn name_and_brightness(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    piece: &Piece,
    edits: &mut Edits,
) -> egui::Response {
    let name = format!("{}: {}", piece.surface, shows(editor, &piece.source));
    ui.horizontal(|ui| {
        // The name keeps clear of the brightness slider laid out after it from the right: given
        // the whole row, a long name ran under the slider, which then took the clicks (and
        // right-clicks) aimed at the name.
        let slider = ui.spacing().slider_width + ui.spacing().interact_size.x + 24.0;
        let room = (ui.available_width() - slider).max(40.0);
        let slider_name = format!("{name} brightness");
        let label = ui
            .scope(|ui| {
                ui.set_max_width(room);
                ui.add(
                    egui::Label::new(name)
                        .truncate()
                        .sense(egui::Sense::click()),
                )
            })
            .inner
            .on_hover_text(format!("Piece {}. Right-click for more.", piece.id));
        let mut pct = (piece.opacity * 100.0).round();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = ui
                .add(
                    egui::Slider::new(&mut pct, 0.0..=100.0)
                        .fixed_decimals(0)
                        .suffix("%"),
                )
                .on_hover_text("How bright this piece shines onto its surface");
            r.widget_info(|| egui::WidgetInfo::slider(true, pct, &slider_name));
            crate::editor::panels::param_menu::param_menu(
                &r,
                editor,
                &format!("/ambient/piece/{}/opacity", piece.id),
                Some((0.0, 1.0)),
                crate::editor::panels::steps::surface_values::percent_text,
            );
            if crate::editor::panels::param_menu::moved(&r) {
                edits.dim = Some((piece.id.clone(), (pct / 100.0).clamp(0.0, 1.0)));
            }
            if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
                edits.commit_dim = true;
            }
        });
        label
    })
    .inner
}

/// What the day-part menu shows for a piece's hours.
fn hours_text(when: Option<Hours>, a: &Ambient, parts: &[DayPart; 8]) -> String {
    match (when, a.sun_schedule) {
        (None, _) => ALL_DAY.to_string(),
        (Some(h), SunSchedule::Solar) => match h.part() {
            Some(p) => {
                let eff = parts
                    .iter()
                    .find(|e| e.name == p.name)
                    .map_or(h, |e| e.hours);
                format!(
                    "{} ({}-{})",
                    p.label,
                    format_hour(eff.from),
                    format_hour(eff.until)
                )
            }
            None => h.label(),
        },
        (Some(h), SunSchedule::Fixed) => h.label(),
    }
}

/// A button that is called by its piece, so two pieces never share a name.
fn named_button(ui: &mut egui::Ui, text: &str, piece: &str, hint: &str) -> egui::Response {
    let r = ui.small_button(text).on_hover_text(hint);
    let name = format!("{text} {piece}");
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    r
}

/// The second line: the part of the day, Customize, Settings and Remove. Returns whether the
/// Customize drawer is open.
fn when_and_actions(
    ui: &mut egui::Ui,
    a: &Ambient,
    piece: &Piece,
    parts: &[DayPart; 8],
    label_id: egui::Id,
    edits: &mut Edits,
) -> bool {
    let open_id = drawer_id(&piece.id);
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        // A daylit room wants bolder pictures than the same room after dark.
        let mut when = piece.hours;
        egui::ComboBox::from_id_salt(("ambient-when", &piece.id))
            .selected_text(hours_text(when, a, parts))
            .width(118.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut when, None, ALL_DAY);
                for (part, eff) in DAY_PARTS.iter().zip(parts.iter()) {
                    let text = if a.sun_schedule == SunSchedule::Solar {
                        format!(
                            "{} ({}-{})",
                            part.label,
                            format_hour(eff.hours.from),
                            format_hour(eff.hours.until)
                        )
                    } else {
                        part.label.to_string()
                    };
                    ui.selectable_value(&mut when, Some(part.hours), text);
                }
            })
            .response
            .on_hover_text("The part of the day this piece shows in.")
            .labelled_by(label_id);
        if when != piece.hours {
            edits.hours = Some((piece.id.clone(), when));
        }
        ui.push_id(&piece.id, |ui| {
            let customize = ui
                .selectable_label(open, "Customize")
                .on_hover_text("This piece's style, backdrop dimming and sound");
            let name = format!("Customize {}", piece.id);
            customize.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Button, true, open, name.clone())
            });
            if customize.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(open_id, open));
            }
            if named_button(
                ui,
                "Settings",
                &piece.id,
                "What this piece shows: its face, colours and options, in the panel on the right",
            )
            .clicked()
            {
                edits.settings = Some(piece.source.clone());
            }
            let off = crate::theme::danger_button_small(ui, "Remove")
                .on_hover_text("Take this piece out. The others stay as they are.");
            if crate::theme::named(off, &format!("Remove {}", piece.id)).clicked() {
                edits.remove = Some(piece.id.clone());
            }
        });
    });
    open
}

/// The drawer under a piece: its own style, whether it dims behind text, and its sound.
fn customize_drawer(ui: &mut egui::Ui, piece: &Piece, actions: &mut Actions, edits: &mut Edits) {
    ui.add_space(2.0);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let mut pack = piece.style_pack;
        let label = ui.label(RichText::new("Piece style").weak().small());
        egui::ComboBox::from_id_salt(("ambient-piece-pack", &piece.id))
            .selected_text(pack.map_or("Scene", StylePack::label))
            .width(96.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pack, None, "Scene");
                for sp in StylePack::ALL {
                    ui.selectable_value(&mut pack, Some(sp), sp.label());
                }
            })
            .response
            .on_hover_text("Scene follows the style pack of the whole ambient scene.")
            .labelled_by(label.id);
        if pack != piece.style_pack {
            edits.pack = Some((piece.id.clone(), pack));
        }
        ui.push_id(&piece.id, |ui| {
            let backdrop = ui
                .selectable_label(piece.backdrop, "Backdrop")
                .on_hover_text("Dim this piece automatically behind clocks, banners, and panels");
            let name = format!("Backdrop {}", piece.id);
            let on = piece.backdrop;
            backdrop.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Button, true, on, name.clone())
            });
            if backdrop.clicked() {
                edits.backdrop = Some((piece.id.clone(), !piece.backdrop));
            }
        });
    });
    ui.label(RichText::new("Sound").weak().small());
    match piece_sound_drawer(ui, piece, actions) {
        SoundEdit::Unchanged => {}
        SoundEdit::Cleared => edits.sound = Some((piece.id.clone(), None)),
        SoundEdit::Set(sound) => edits.sound = Some((piece.id.clone(), Some(sound))),
    }
}

/// Changes one piece of the scene, as one undo step.
fn edit_piece(editor: &mut Editor, id: &str, f: impl FnOnce(&mut Piece)) {
    editor.edit_ambient(|p| {
        if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
            f(piece);
        }
    });
}

impl Edits {
    fn apply(self, editor: &mut Editor) {
        if let Some(source) = self.settings {
            // The right-hand panel shows a selected source's settings in this workspace.
            editor.selection = Selection::Source(source);
            editor.extra_selected.clear();
        }
        if let Some((id, opacity)) = self.dim {
            editor.edit_ambient_live(false, |p| {
                if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                    piece.opacity = opacity;
                }
            });
        }
        if self.commit_dim {
            editor.commit();
        }
        if let Some((id, when)) = self.hours {
            edit_piece(editor, &id, |piece| piece.hours = when);
        }
        if let Some((id, backdrop)) = self.backdrop {
            edit_piece(editor, &id, |piece| piece.backdrop = backdrop);
        }
        if let Some((id, sound)) = self.sound {
            edit_piece(editor, &id, |piece| piece.sound = sound);
        }
        if let Some((id, pack)) = self.pack {
            edit_piece(editor, &id, |piece| piece.style_pack = pack);
        }
        if let Some(id) = self.remove {
            editor.ambient_remove(&id);
        }
    }
}
