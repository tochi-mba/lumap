//! The picked piece, inline under the room canvas: shown or hidden, how it blends, whether it
//! is a backdrop, its place in the stack and on its surface, its sound and where that comes
//! from, the parts of the day it shows in (a 24 hour strip, several at once) and its layers.

use super::super::map::blend_label;
use super::super::media_fit::label as fit_label;
use crate::editor::Editor;
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{BlendMode, Fit, FitMode, Piece, PieceLayer, DAY_PARTS};
use lumap_sources::soundscape::Soundscape;

const BLENDS: [BlendMode; 4] = [
    BlendMode::Normal,
    BlendMode::Add,
    BlendMode::Screen,
    BlendMode::Multiply,
];

/// The accessible name of the strip's part of the day called `label`.
fn day_name(label: &str) -> String {
    format!("Show at {label}")
}

/// A button with its own accessible name.
fn named(ui: &mut egui::Ui, text: &str, name: &str, hint: &str) -> egui::Response {
    let r = ui.small_button(text).on_hover_text(hint);
    let name = name.to_string();
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    r
}

/// Changes the piece called `id`, as one undo step.
fn edit(editor: &mut Editor, id: &str, f: impl FnOnce(&mut Piece)) {
    editor.edit_ambient(|p| {
        if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
            f(piece);
        }
    });
}

/// The inspector of the picked piece; nothing when none is picked.
pub(super) fn show(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(piece) = editor.ambient_picked().cloned() else {
        return;
    };
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(1.0, crate::theme::SIGNAL))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Piece {}", piece.id)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if named(ui, "Done", "Close piece inspector", "Pick no piece").clicked() {
                        editor.ambient_selected = None;
                    }
                });
            });
            look_row(ui, editor, &piece);
            place_row(ui, editor, &piece);
            sound_row(ui, editor, &piece);
            super::sound_place::show(ui, editor, &piece);
            piece_audio_row(ui, editor, &piece);
            day_strip(ui, editor, &piece);
            layers(ui, editor, &piece);
        });
}

/// Shown, backdrop and blend.
fn look_row(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    ui.horizontal_wrapped(|ui| {
        let mut visible = piece.visible;
        let r = ui
            .checkbox(&mut visible, "Piece visible")
            .on_hover_text("Hide it without taking it out (/ambient/piece/<id>/visible).");
        if r.changed() {
            edit(editor, &piece.id, |p| p.visible = visible);
        }
        let address = format!("/ambient/piece/{}/visible", piece.id);
        crate::editor::panels::param_menu::param_menu(
            &r,
            editor,
            &address,
            None,
            crate::editor::panels::param_menu::plain,
        );
        let mut backdrop = piece.backdrop;
        let r = ui
            .checkbox(&mut backdrop, "Piece backdrop")
            .on_hover_text("Clears behind clocks, banners and panels that share its surface.");
        if r.changed() {
            edit(editor, &piece.id, |p| p.backdrop = backdrop);
        }
        let address = format!("/ambient/piece/{}/backdrop", piece.id);
        crate::editor::panels::param_menu::param_menu(
            &r,
            editor,
            &address,
            None,
            crate::editor::panels::param_menu::plain,
        );
        let mut blend = piece.blend_mode;
        egui::ComboBox::from_label("Piece blend")
            .selected_text(blend_label(blend))
            .show_ui(ui, |ui| {
                for mode in BLENDS {
                    ui.selectable_value(&mut blend, mode, blend_label(mode));
                }
            });
        if blend != piece.blend_mode {
            edit(editor, &piece.id, |p| p.blend_mode = blend);
        }
        let mut shape = piece.fit.mode;
        egui::ComboBox::from_label("Piece picture shape")
            .selected_text(fit_label(shape))
            .show_ui(ui, |ui| {
                for mode in FitMode::ALL {
                    ui.selectable_value(&mut shape, mode, fit_label(mode));
                }
            });
        if shape != piece.fit.mode {
            edit(editor, &piece.id, |p| {
                p.fit = Fit {
                    focus: p.fit.focus,
                    ..Fit::of(shape)
                };
            });
        }
    });
}

/// Its place in the stack, and on its surface.
fn place_row(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    ui.horizontal_wrapped(|ui| {
        let id = piece.id.clone();
        if named(
            ui,
            "Bring forward",
            "Bring piece forward",
            "Draw it over the piece above it",
        )
        .clicked()
        {
            editor.ambient_restack(&id, 1);
        }
        if named(
            ui,
            "Send back",
            "Send piece back",
            "Draw it under the piece below it",
        )
        .clicked()
        {
            editor.ambient_restack(&id, -1);
        }
        if piece.zone.is_some()
            && named(
                ui,
                "Whole surface",
                "Piece fills its surface",
                "Let it fill its whole surface again",
            )
            .clicked()
        {
            editor.ambient_set_zone(&id, None, true);
        }
    });
}

/// Its sound: none, a built-in soundscape, or the file it already has.
fn sound_row(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    let now = piece.sound.as_ref().map(|s| Soundscape::of(&s.path));
    let text = match now {
        None => "Silent".to_string(),
        Some(Some(scape)) => scape.label().to_string(),
        Some(None) => "Its own file".to_string(),
    };
    let mut chosen = None;
    egui::ComboBox::from_label("Piece sound")
        .selected_text(text)
        .show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), "Silent").clicked() {
                chosen = Some(None);
            }
            for scape in Soundscape::ALL {
                if ui
                    .selectable_label(now == Some(Some(scape)), scape.label())
                    .clicked()
                {
                    chosen = Some(Some(scape));
                }
            }
        });
    if let Some(scape) = chosen {
        let old = piece.sound.clone();
        edit(editor, &piece.id, |p| {
            p.sound = scape.map(|s| PieceSound {
                path: s.path(),
                ..old.unwrap_or_else(|| PieceSound::new(s.path()))
            });
        });
    }
}

fn piece_audio_row(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    let mut cfg = piece.audio.clone();
    let is_timer = editor.project.source(&piece.source).is_some_and(|s| {
        matches!(
            s.kind,
            lumap_core::project::SourceKind::Widget(ref w)
                if matches!(
                    w.kind,
                    lumap_core::project::WidgetKind::TimerPomodoro
                        | lumap_core::project::WidgetKind::Countdown
                )
        )
    });
    let res = super::piece_audio::piece_audio_section(ui, &piece.id, &mut cfg, is_timer);
    if res.changed {
        let next = cfg.clone();
        let pid = piece.id.clone();
        editor.edit_ambient_live(res.discrete, move |p| {
            if let Some(target) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
                target.audio = next;
            }
        });
    }
    if let Some(preview) = res.preview {
        let kind = match preview {
            super::piece_audio::PieceAudioPreview::Tick => {
                crate::editor::state::room_audio::PiecePreviewKind::Tick
            }
            super::piece_audio::PieceAudioPreview::Minute => {
                crate::editor::state::room_audio::PiecePreviewKind::Minute
            }
            super::piece_audio::PieceAudioPreview::Chime => {
                crate::editor::state::room_audio::PiecePreviewKind::Chime
            }
        };
        editor.preview_piece_audio(Some(&piece.surface), &cfg, kind);
    }
}

/// The parts of the day it shows in, on a strip of the 24 hours: click parts to add or take
/// them out; none or every one is all day.
fn day_strip(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    let parts = editor
        .project
        .ambient
        .effective_day_parts(editor.today_sun());
    let all_day = piece.spans().is_empty();
    ui.horizontal(|ui| {
        ui.label(RichText::new("When").weak().small());
        let r = ui
            .selectable_label(all_day, "All day")
            .on_hover_text("Shown whatever the hour");
        r.widget_info(move || {
            egui::WidgetInfo::selected(egui::Role::Button, true, all_day, "Piece all day")
        });
        if r.clicked() && !all_day {
            edit(editor, &piece.id, |p| p.set_spans(&[]));
        }
    });
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::hover());
    let x = |hour: f64| rect.min.x + (hour / 24.0) as f32 * rect.width();
    let painter = ui.painter_at(rect.expand(1.0));
    let mut toggled = None;
    for (i, (fixed, eff)) in DAY_PARTS.iter().zip(parts.iter()).enumerate() {
        let (from, until) = (eff.hours.from, eff.hours.until);
        let spans = if from <= until {
            vec![(from, until)]
        } else {
            vec![(from, 24.0), (0.0, until)]
        };
        let on = piece.in_part(fixed);
        for (k, (a, b)) in spans.into_iter().enumerate() {
            let cell = egui::Rect::from_x_y_ranges(x(a)..=x(b), rect.y_range());
            let r = ui.interact(
                cell,
                ui.scope_id().with(("lumap-day-strip", i, k)),
                Sense::click(),
            );
            let name = if k == 0 {
                day_name(fixed.label)
            } else {
                format!("{} after midnight", day_name(fixed.label))
            };
            r.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Button, true, on, name.clone())
            });
            let r = r.on_hover_text(format!(
                "{}: {} to {}",
                fixed.label,
                lumap_core::sun::format_hour(from),
                lumap_core::sun::format_hour(until)
            ));
            if r.clicked() {
                toggled = Some(i);
            }
            let fill = if on {
                crate::theme::SIGNAL.gamma_multiply(0.7)
            } else {
                crate::theme::PANEL
            };
            painter.rect_filled(cell.shrink(0.5), 2.0, fill);
            painter.rect_stroke(
                cell.shrink(0.5),
                2.0,
                Stroke::new(1.0, crate::theme::LINE),
                egui::StrokeKind::Inside,
            );
            if k == 0 && cell.width() > 26.0 {
                painter.text(
                    cell.center(),
                    egui::Align2::CENTER_CENTER,
                    &fixed.label[..fixed.label.len().min(4)],
                    egui::FontId::proportional(9.0),
                    crate::theme::TEXT,
                );
            }
        }
    }
    if let Some(i) = toggled {
        edit(editor, &piece.id, |p| p.toggle_part(&DAY_PARTS[i]));
    }
}

/// Its layers: each shown or hidden, how strong, how it blends, its place; and one to add.
fn layers(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece) {
    ui.label(RichText::new("Layers").weak().small());
    for layer in &piece.layers {
        layer_row(ui, editor, piece, layer);
    }
    let mut add = None;
    egui::ComboBox::from_label("Add layer")
        .selected_text("A look over it")
        .show_ui(ui, |ui| {
            for look in lumap_core::looks::LOOKS {
                if ui.selectable_label(false, look.name).clicked() {
                    add = Some(look.name);
                }
            }
        });
    if let Some(look) = add {
        if let Err(why) = editor.ambient_add_layer(&piece.id, look) {
            editor.status = why;
        }
    }
}

fn layer_row(ui: &mut egui::Ui, editor: &mut Editor, piece: &Piece, layer: &PieceLayer) {
    let (id, lid) = (piece.id.clone(), layer.id.clone());
    let set = |editor: &mut Editor, commit: bool, f: &dyn Fn(&mut PieceLayer)| {
        editor.edit_ambient_live(commit, |p| {
            if let Some(l) = p
                .ambient
                .pieces
                .iter_mut()
                .find(|p| p.id == id)
                .and_then(|p| p.layers.iter_mut().find(|l| l.id == lid))
            {
                f(l);
            }
        });
    };
    ui.horizontal_wrapped(|ui| {
        let mut visible = layer.visible;
        let r = ui.checkbox(&mut visible, &layer.id);
        let name = format!("Layer {} visible", layer.id);
        r.widget_info(move || {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, visible, name.clone())
        });
        if r.changed() {
            set(editor, true, &|l| l.visible = visible);
        }
        let mut pct = (layer.opacity * 100.0).round();
        let s = ui
            .add(
                egui::Slider::new(&mut pct, 0.0..=100.0)
                    .suffix("%")
                    .fixed_decimals(0),
            )
            .labelled_by(r.id)
            .on_hover_text("How strong this layer is over the piece");
        crate::editor::panels::param_menu::param_menu(
            &s,
            editor,
            &format!("/ambient/piece/{}/layer/{}/opacity", piece.id, layer.id),
            Some((0.0, 1.0)),
            crate::editor::panels::steps::surface_values::percent_text,
        );
        if crate::editor::panels::param_menu::moved(&s) {
            set(editor, false, &|l| {
                l.opacity = (pct / 100.0).clamp(0.0, 1.0);
            });
        }
        if s.drag_stopped() || (s.changed() && !s.dragged()) {
            editor.commit();
        }
        let mut blend = layer.blend_mode;
        egui::ComboBox::from_id_salt(("lumap-layer-blend", &layer.id))
            .selected_text(blend_label(blend))
            .show_ui(ui, |ui| {
                for mode in BLENDS {
                    ui.selectable_value(&mut blend, mode, blend_label(mode));
                }
            })
            .response
            .labelled_by(r.id);
        if blend != layer.blend_mode {
            set(editor, true, &|l| l.blend_mode = blend);
        }
        let lid = layer.id.clone();
        if named(
            ui,
            "Up",
            &format!("Layer {lid} up"),
            "Draw it over the layer above",
        )
        .clicked()
        {
            editor.ambient_restack_layer(&piece.id, &lid, 1);
        }
        if named(
            ui,
            "Down",
            &format!("Layer {lid} down"),
            "Draw it under the layer below",
        )
        .clicked()
        {
            editor.ambient_restack_layer(&piece.id, &lid, -1);
        }
        if named(
            ui,
            "Remove",
            &format!("Remove layer {lid}"),
            "Take this layer off",
        )
        .clicked()
        {
            editor.ambient_remove_layer(&piece.id, &lid);
        }
    });
}
