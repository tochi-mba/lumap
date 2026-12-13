//! Step 1, Setup: the projectors. Cards on the left say at a glance where each projector is and
//! what it shows; the inspector on the right sets one up: display, window, picture, edge
//! blending, calibration, and the precise numbers tucked away until wanted.

use super::super::super::{Editor, MonitorInfo, Selection};
use super::super::{param_slider, param_toggle, rename_box, Actions, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::blend::BlendCurve;
use lumap_core::project::{Output, Overlay, Placement};
use std::time::Instant;

/// A display's name as people say it: "Display 2 · 1280×720" for `\\.\DISPLAY2`, the raw name
/// when it has no number.
pub fn display_label(m: &MonitorInfo) -> String {
    let lower = m.name.to_ascii_lowercase();
    let name = if lower.contains("display") {
        let digits: String = m
            .name
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if digits.is_empty() {
            m.name.clone()
        } else {
            format!("Display {digits}")
        }
    } else {
        m.name.clone()
    };
    format!("{name} · {}×{}", m.width, m.height)
}

/// Where a projector is, in words: its display, a custom position, or a floating window.
pub fn placement_label(output: &Output, monitors: &[MonitorInfo]) -> String {
    match &output.placement {
        None => "Floating window".into(),
        Some(p) if p.monitor.is_empty() => format!("Custom position {}, {}", p.x, p.y),
        Some(p) => super::super::super::displays::placed_on(output, monitors)
            .map_or_else(|| format!("{} (not connected)", p.monitor), display_label),
    }
}

/// The left panel in Setup: one card per projector.
pub fn projector_list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    camera: &mut crate::editor::camera::CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::left("lumap-left")
        .default_size((vp_w * 0.22).clamp(165.0, 260.0))
        .size_range(155.0..=(vp_w * 0.36).max(190.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Projectors");
                    if ui
                        .small_button("+ projector")
                        .on_hover_text("Add a projector")
                        .clicked()
                    {
                        editor.add_output();
                    }
                });
                ui.add_space(4.0);
                if editor.project.outputs.is_empty() {
                    crate::theme::empty_state(
                        ui,
                        "No projectors yet",
                        "Plug them in and create one per display, or add one by hand.",
                    );
                }
                let outputs = editor.project.outputs.clone();
                for (index, output) in outputs.iter().enumerate() {
                    card(ui, editor, monitors, index, output);
                    ui.add_space(6.0);
                }
                if monitors.len() > 1 && ui.button("One projector per display").clicked() {
                    actions.create_outputs = true;
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Click a projector to set it up; drag it on the stage to move it.",
                    )
                    .weak()
                    .small(),
                );
                super::camera::card(ui, editor, camera, state, actions);
            });
        });
}

/// One projector's card: colour, name, resolution, display, and what is on.
fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    index: usize,
    output: &Output,
) {
    let selected = editor.selection == Selection::Output(output.id.clone());
    let open = editor.open_outputs.contains(&output.id);
    let inner = egui::Frame::new()
        .fill(if selected {
            crate::theme::RAISED
        } else {
            crate::theme::PANEL
        })
        .stroke(Stroke::new(
            1.0,
            if selected {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            },
        ))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(
                    dot.center(),
                    4.5,
                    super::super::super::handles::output_color(index),
                );
                if ui
                    .selectable_label(
                        selected,
                        RichText::new(&output.id).family(crate::theme::strong_family()),
                    )
                    .clicked()
                {
                    editor.selection = Selection::Output(output.id.clone());
                    editor.extra_selected.clear();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}×{}", output.width, output.height))
                            .weak()
                            .small(),
                    );
                });
            });
            ui.label(
                RichText::new(placement_label(output, monitors))
                    .weak()
                    .small(),
            );
            ui.horizontal_wrapped(|ui| {
                if open {
                    crate::theme::pill_tone(ui, "window open", crate::theme::PillTone::Signal);
                }
                if let Some(o) = output.overlay {
                    crate::theme::pill_tone(ui, o.label(), crate::theme::PillTone::Neutral);
                }
                if !output.enabled {
                    crate::theme::pill_tone(ui, "off in show", crate::theme::PillTone::Warning);
                }
            });
        });
    let card_resp = ui.interact(
        inner.response.rect,
        ui.make_persistent_id(("proj-card", &output.id)),
        Sense::click(),
    );
    card_resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("Select projector {}", output.id),
        )
    });
    if card_resp.clicked() {
        editor.selection = Selection::Output(output.id.clone());
        editor.extra_selected.clear();
    }
}

/// The inspector for one projector.
#[allow(clippy::too_many_lines)]
pub fn projector_inspector(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    monitors: &[MonitorInfo],
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        ui.heading(format!("Projector {id}"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button("Identify on the projector")
                .on_hover_text("Flash every projector's name on its wall (I)")
                .clicked()
            {
                editor.identify(Instant::now());
            }
        });
    });
    if rename_box(ui, editor, state, id) {
        return;
    }
    let Some(output) = editor.project.output(id).cloned() else {
        return;
    };

    placement_section(ui, editor, id, &output, monitors, actions);
    let scanned = editor.scans.get(id).is_some();
    colour_and_white_balance_section(ui, editor, id, &output, scanned, state);
    edge_blending_section(ui, editor, id, &output, scanned, actions);

    crate::theme::section_header(ui, "Calibration");
    let mut overlay = output.overlay;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut overlay, None, "Off");
        for k in Overlay::ALL {
            ui.selectable_value(&mut overlay, Some(k), k.label());
        }
    });
    if overlay != output.overlay {
        editor.set_overlay(id, overlay);
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Gamma match")
            .on_hover_text("Grey steps on this projector; match them across the seam with [ and ]")
            .clicked()
        {
            editor.set_overlay(id, Some(Overlay::GreySteps));
        }
        ui.label(
            RichText::new("Overlays never show in show mode.")
                .weak()
                .small(),
        );
    });

    super::setup_checks::section(ui, editor, state, id, scanned, actions);

    ui.add_space(6.0);
    super::super::studio_section(
        ui,
        &format!("setup-precise-{id}"),
        "Precise",
        state.ui_mode,
        |ui| precise(ui, editor, state, id, &output, monitors),
    );

    ui.add_space(10.0);
    if crate::theme::danger_button(ui, "Delete projector").clicked() {
        editor.selection = Selection::Output(id.to_string());
        editor.delete_selection();
    }
}

fn placement_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    output: &Output,
    monitors: &[MonitorInfo],
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Placement");
    let current = placement_label(output, monitors);
    ui.horizontal_wrapped(|ui| {
        let mut choice: Option<Option<&MonitorInfo>> = None;
        egui::ComboBox::from_label("Display")
            .width((ui.available_width() - 120.0).clamp(96.0, 200.0))
            .truncate()
            .selected_text(&current)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(output.placement.is_none(), "Floating window")
                    .clicked()
                {
                    choice = Some(None);
                }
                let matched_idx = super::super::super::displays::placed_on_index(output, monitors)
                    .map(|(idx, _)| idx);
                for (idx, m) in monitors.iter().enumerate() {
                    let on = matched_idx == Some(idx);
                    if ui.selectable_label(on, display_label(m)).clicked() {
                        choice = Some(Some(m));
                    }
                }
            });
        if let Some(target) = choice {
            editor.place_output(id, target);
        }
        if ui
            .small_button("Rescan")
            .on_hover_text("Detect newly plugged-in or switched-on projectors now")
            .clicked()
        {
            actions.rescan_displays = true;
        }
    });
    let on_primary_or_only = super::super::super::displays::placed_on_index(output, monitors)
        .is_some_and(|(idx, _)| idx == 0);
    if on_primary_or_only {
        let msg = if monitors.len() <= 1 {
            "On your only screen — opening fullscreen will cover the editor (Ctrl+Shift+D closes all projectors)."
        } else {
            "On your main screen — choose another display above to project on the wall."
        };
        ui.label(RichText::new(msg).color(crate::theme::LIVE).small());
    }
    ui.horizontal_wrapped(|ui| {
        let open = editor.open_outputs.contains(&id.to_string());
        if ui
            .button(if open { "Close window" } else { "Open window" })
            .clicked()
        {
            editor.toggle_output_window(id);
        }
        param_toggle(
            ui,
            editor,
            "On in show mode",
            &format!("/output/{id}/enabled"),
        );
    });
}

fn colour_and_white_balance_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    output: &Output,
    scanned: bool,
    state: &mut PanelState,
) {
    let default_colour = output.color.gain.iter().all(|v| (*v - 1.0).abs() < 1e-4)
        && (output.color.brightness - 1.0).abs() < 1e-4
        && (output.color.contrast - 1.0).abs() < 1e-4
        && (output.color.gamma - 1.0).abs() < 1e-4
        && output.color.sharpen <= 1e-4;
    let unit_gain = output.color.gain.iter().all(|v| (*v - 1.0).abs() < 1e-4);
    ui.add_space(4.0);
    crate::theme::SectionCollapsingHeader::new(("setup-colour-wb", id), "Colour & white balance")
        .default_open(state.ui_mode.is_studio())
        .status_pill(
            if default_colour { "Default" } else { "Tuned" },
            if default_colour {
                crate::theme::PillTone::Neutral
            } else {
                crate::theme::PillTone::Signal
            },
        )
        .show(ui, |ui| {
            for (label, key, range) in [
                ("Brightness", "brightness", 0.0..=2.0),
                ("Contrast", "contrast", 0.0..=2.0),
                ("Gamma", "gamma", 0.5..=2.5),
                ("Sharpness", "sharpen", 0.0..=1.0),
                ("Red gain", "gain/r", 0.0..=2.0),
                ("Green gain", "gain/g", 0.0..=2.0),
                ("Blue gain", "gain/b", 0.0..=2.0),
            ] {
                param_slider(ui, editor, label, &format!("/output/{id}/{key}"), range);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(scanned, egui::Button::new("Measure from white photo"))
                    .on_hover_text(
                        "Sample the scan's white-lit wall photo in linear light (subtracting ambient black & masking to lit footprint) to balance R/G/B gain",
                    )
                    .on_disabled_hover_text("Scan this projector first to measure a white photo")
                    .clicked()
                {
                    if let Err(err) = editor.measure_output_color_gain(id) {
                        state.error = Some(err);
                    }
                }
                if !unit_gain && ui.button("Reset colour").clicked() {
                    let owned_id = id.to_string();
                    editor.edit(move |p| {
                        if let Some(o) = p.output_mut(&owned_id) {
                            o.color.gain = [1.0, 1.0, 1.0];
                        }
                    });
                }
            });
            ui.label(
                RichText::new(
                    "Sharpness crisps up a projector a little out of focus. Focus the lens first.",
                )
                .weak()
                .small(),
            );
        });
}

fn edge_blending_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    output: &Output,
    _scanned: bool,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Edge blending");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Suggest blends")
            .on_hover_text(
                "Set blend widths from overlapping projectors or 12% facing seams on adjacent displays",
            )
            .clicked()
        {
            editor.suggest_blends();
        }
        if editor.scans.ready().len() >= 2
            && ui
                .button("Use measured blends")
                .on_hover_text("Set blend widths from where scanned projectors actually overlap")
                .clicked()
        {
            actions.measured_blends = true;
        }
    });
    for (label, edge) in [
        ("Left", "left"),
        ("Right", "right"),
        ("Top", "top"),
        ("Bottom", "bottom"),
    ] {
        ui.horizontal_wrapped(|ui| {
            param_slider(
                ui,
                editor,
                label,
                &format!("/output/{id}/blend/{edge}/width"),
                0.0..=0.5,
            );
            let now = match edge {
                "left" => output.blend.left.curve,
                "right" => output.blend.right.curve,
                "top" => output.blend.top.curve,
                _ => output.blend.bottom.curve,
            };
            let mut curve = now;
            egui::ComboBox::from_id_salt(("curve", id, edge))
                .selected_text(curve.label())
                .show_ui(ui, |ui| {
                    for c in BlendCurve::ALL {
                        ui.selectable_value(&mut curve, c, c.label());
                    }
                })
                .response
                .widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::ComboBox,
                        true,
                        format!("Blend curve {edge}"),
                    );
                    info.current_text_value = Some(now.label().to_string());
                    info
                });
            if curve != now {
                let id = id.to_string();
                editor.edit(move |p| {
                    if let Some(o) = p.output_mut(&id) {
                        match edge {
                            "left" => o.blend.left.curve = curve,
                            "right" => o.blend.right.curve = curve,
                            "top" => o.blend.top.curve = curve,
                            _ => o.blend.bottom.curve = curve,
                        }
                    }
                });
            }
        });
    }
    param_slider(
        ui,
        editor,
        "Blend gamma",
        &format!("/output/{id}/blend/gamma"),
        1.0..=3.0,
    );
    blend_curve_preview(ui, &output.blend);
}

fn blend_curve_preview(ui: &mut egui::Ui, blend: &lumap_core::blend::EdgeBlend) {
    let active_curve = [blend.right, blend.left, blend.bottom, blend.top]
        .into_iter()
        .find(|e| e.width > 0.0)
        .map_or(blend.right.curve, |e| e.curve);
    let gamma = blend.gamma.clamp(0.5, 4.0);
    let inv_gamma = 1.0 / gamma;
    let w = ui.available_width().clamp(120.0, 260.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 52.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, crate::theme::INK);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    let plot = rect.shrink2(egui::vec2(6.0, 6.0));
    let steps = 24usize;
    let mut pts_a = Vec::with_capacity(steps + 1);
    let mut pts_b = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let fa = active_curve.eval(1.0 - t).powf(inv_gamma) as f32;
        let fb = active_curve.eval(t).powf(inv_gamma) as f32;
        let x = plot.min.x + plot.width() * t as f32;
        pts_a.push(egui::pos2(
            x,
            plot.max.y - plot.height() * fa.clamp(0.0, 1.0),
        ));
        pts_b.push(egui::pos2(
            x,
            plot.max.y - plot.height() * fb.clamp(0.0, 1.0),
        ));
    }
    p.line_segment(
        [plot.left_top(), plot.right_top()],
        Stroke::new(1.0, crate::theme::LINE),
    );
    p.add(egui::Shape::line(
        pts_a,
        Stroke::new(1.5, crate::theme::SIGNAL),
    ));
    p.add(egui::Shape::line(
        pts_b,
        Stroke::new(1.5, crate::theme::INFO),
    ));
    ui.label(
        RichText::new(format!(
            "Seam curve: {} · γ {:.2} (A+B = 1.0 linear)",
            active_curve.label(),
            gamma
        ))
        .weak()
        .small(),
    );
}

/// Size and position in pixels, for when dragging is not exact enough.
fn precise(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    output: &Output,
    _monitors: &[MonitorInfo],
) {
    ui.horizontal(|ui| {
        // The size being typed or dragged lives in the panel state until the edit ends, so a
        // drag accumulates and one undo step covers it.
        let (mut w, mut h) = match &state.size_edit {
            Some((sid, w, h)) if sid == id => (*w, *h),
            _ => (output.width, output.height),
        };
        let lw = ui.label("Width");
        let rw = ui
            .add(egui::DragValue::new(&mut w).range(1..=16384).suffix(" px"))
            .labelled_by(lw.id);
        let lh = ui.label("Height");
        let rh = ui
            .add(egui::DragValue::new(&mut h).range(1..=16384).suffix(" px"))
            .labelled_by(lh.id);
        if rw.changed() || rh.changed() {
            state.size_edit = Some((id.to_string(), w, h));
        }
        let done = rw.lost_focus() || rh.lost_focus() || rw.drag_stopped() || rh.drag_stopped();
        if done {
            state.size_edit = None;
        }
        if done && (w, h) != (output.width, output.height) {
            let id = id.to_string();
            editor.edit(move |p| {
                if let Some(o) = p.output_mut(&id) {
                    o.width = w;
                    o.height = h;
                }
            });
        }
    });
    if let Some(p) = &output.placement {
        ui.label(
            RichText::new(format!("Placed at {}, {} on the desktop", p.x, p.y))
                .weak()
                .small(),
        );
    } else {
        ui.label(
            RichText::new("Floating: the window opens where you drag it.")
                .weak()
                .small(),
        );
        if let Some((x, y)) = editor.window_positions.get(id).copied() {
            if ui.button("Use current window position").clicked() {
                let placement = Placement {
                    monitor: String::new(),
                    x: x.round() as i32,
                    y: y.round() as i32,
                };
                let id = id.to_string();
                editor.edit(move |p| {
                    if let Some(o) = p.output_mut(&id) {
                        o.placement = Some(placement);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x: 1920,
            y: 0,
            width: 1280,
            height: 720,
            scale: 1.0,
        }
    }

    #[test]
    fn displays_and_placements_read_in_plain_words() {
        assert_eq!(
            display_label(&monitor(r"\\.\DISPLAY2")),
            "Display 2 · 1280×720"
        );
        assert_eq!(display_label(&monitor("HDMI-A-1")), "HDMI-A-1 · 1280×720");
        assert_eq!(display_label(&monitor("eDP-1")), "eDP-1 · 1280×720");
        assert_eq!(display_label(&monitor("Projector")), "Projector · 1280×720");
        let monitors = [monitor("DISPLAY2")];
        let mut o = lumap_core::project::demo_project().outputs[0].clone();
        o.placement = None;
        assert_eq!(placement_label(&o, &monitors), "Floating window");
        o.placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        assert_eq!(placement_label(&o, &monitors), "Display 2 · 1280×720");
        o.placement = Some(Placement {
            monitor: "DISPLAY9".into(),
            x: 0,
            y: 0,
        });
        assert_eq!(placement_label(&o, &monitors), "DISPLAY9 (not connected)");
        o.placement = Some(Placement {
            monitor: String::new(),
            x: 10,
            y: 20,
        });
        assert_eq!(placement_label(&o, &monitors), "Custom position 10, 20");
    }
}
