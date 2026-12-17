//! Step 1, Setup: the projectors. Cards on the left say at a glance where each projector is and
//! what it shows; the inspector on the right sets one up: display, window, picture, edge
//! blending, calibration, and the precise numbers tucked away until wanted.

use super::super::super::{Editor, MonitorInfo, Selection};
use super::super::{param_slider, param_toggle, rename_box, Actions, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::blend::BlendCurve;
use lumap_core::project::{Output, Overlay, Placement};
use lumap_core::words::count;
use std::time::Instant;

/// A display's name as people say it: "Display 2 · 1280×720" for `\\.\DISPLAY2`, the raw name
/// when it has no number.
pub fn display_label(m: &MonitorInfo) -> String {
    format!("{} · {}×{}", display_name(m), m.width, m.height)
}

/// A display's name in plain words: "Display 2" for Windows' `\\.\DISPLAY2`.
pub fn display_name(m: &MonitorInfo) -> String {
    let lower = m.name.to_ascii_lowercase();
    if lower.contains("display") {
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
    }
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
                    crate::theme::keycap(ui, &editor.project.outputs.len().to_string());
                    if ui.small_button("Add a projector").clicked() {
                        editor.add_output();
                    }
                });
                ui.add_space(4.0);
                if editor.project.outputs.is_empty() {
                    crate::theme::empty_state(
                        ui,
                        "No projectors yet",
                        "Plug them in and press Use every display, or add one by hand.",
                    );
                }
                let outputs = editor.project.outputs.clone();
                for (index, output) in outputs.iter().enumerate() {
                    let menu = card(ui, editor, monitors, index, output);
                    super::rig_menus::projector_card(
                        &menu, editor, monitors, state, actions, &output.id,
                    );
                    ui.add_space(6.0);
                }
                if monitors.len() > 1 && ui.button("Use every display").clicked() {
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

/// One projector's card: colour, name, resolution, display, and what is on. Returns the
/// card's own response, for its right-click menu.
fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    index: usize,
    output: &Output,
) -> egui::Response {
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
            let disconnected = output
                .placement
                .as_ref()
                .is_some_and(|p| !p.monitor.is_empty())
                && super::super::super::displays::placed_on(output, monitors).is_none();
            let tone = if disconnected {
                crate::theme::WARNING
            } else {
                crate::theme::MUTED
            };
            ui.label(
                RichText::new(placement_label(output, monitors))
                    .small()
                    .color(tone),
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
    card_resp
}

/// The inspector for one projector.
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
                .button("Flash the names")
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
    calibration_section(ui, editor, id, &output);

    super::setup_checks::section(ui, state, id, scanned, actions);

    ui.add_space(6.0);
    super::super::studio_section(
        ui,
        &format!("setup-precise-{id}"),
        "Precise",
        state.ui_mode,
        |ui| precise(ui, editor, state, id, &output, monitors),
    );

    ui.add_space(10.0);
    if crate::theme::danger_button(ui, &delete_words(editor, id)).clicked() {
        editor.selection = Selection::Output(id.to_string());
        editor.delete_selection();
    }
}

/// What the button that deletes projector `id` says: what goes with it is in the words.
pub fn delete_words(editor: &Editor, id: &str) -> String {
    match editor.project.surfaces_for_output(id).len() {
        0 => format!("Delete {id}"),
        n => format!("Delete {id} and its {}", count(n, "surface")),
    }
}

/// Every test pattern, in the order the picker lists them.
pub(super) const TEST_PATTERNS: [Overlay; 7] = [
    Overlay::Grid,
    Overlay::Crosshair,
    Overlay::Bars,
    Overlay::GreySteps,
    Overlay::BlendCheck,
    Overlay::Checker,
    Overlay::Black,
];

/// What the picker calls a choice: the pattern's own name, or Off for none.
pub(super) fn pattern_label(pattern: Option<Overlay>) -> &'static str {
    pattern.map_or("Off", Overlay::label)
}

/// Puts `pattern` on a projector in place of whatever is up there: another test pattern, or a
/// picture a wall check or the lab left behind. Choosing what is already on changes nothing in
/// the project, so it leaves nothing to undo.
pub(super) fn choose_pattern(editor: &mut Editor, id: &str, pattern: Option<Overlay>) {
    if matches!(&editor.scan_pattern, Some((on, _)) if on == id) {
        editor.scan_pattern = None;
    }
    if editor
        .project
        .output(id)
        .is_some_and(|o| o.overlay != pattern)
    {
        editor.set_overlay(id, pattern);
    }
}

/// Why the test pattern controls are greyed out in show mode.
pub(super) const NO_PATTERN_IN_SHOW: &str =
    "Test patterns never show in show mode. Leave show mode to put one up.";

/// Calibration: the one test pattern picker and the gamma match shortcut. The picker holds
/// what used to be two lists, the calibration chips here and a "Test pattern" menu under Wall
/// checks, which set the same thing under different names.
fn calibration_section(ui: &mut egui::Ui, editor: &mut Editor, id: &str, output: &Output) {
    crate::theme::section_header(ui, "Calibration");
    let usable = !editor.show_mode;
    let matching = output.overlay == Some(Overlay::GreySteps);
    let mut chosen: Option<Option<Overlay>> = None;
    ui.horizontal_wrapped(|ui| {
        let picker = ui
            .add_enabled_ui(usable, |ui| {
                egui::ComboBox::from_label("Test pattern")
                    .selected_text(pattern_label(output.overlay))
                    .show_ui(ui, |ui| {
                        for choice in std::iter::once(None).chain(TEST_PATTERNS.map(Some)) {
                            if ui
                                .selectable_label(output.overlay == choice, pattern_label(choice))
                                .clicked()
                            {
                                chosen = Some(choice);
                            }
                        }
                    })
                    .response
            })
            .inner
            .on_hover_text(
                "A full-screen pattern on this projector, for aiming it, focusing it and \
                 matching it to its neighbour. Off takes it away.",
            )
            .on_disabled_hover_text(NO_PATTERN_IN_SHOW);
        // The name on the control's own node as well as through the label beside it: the lab
        // looks a control up by the name on its node when it points at what it is doing.
        ui.ctx()
            .accesskit_node_builder(picker.id, |node| node.set_label("Test pattern"));
        if ui
            .add_enabled(
                usable,
                crate::theme::Switch::toggle(matching, "Match the greys"),
            )
            .on_hover_text(
                "Grey steps on this projector; match them across the seam with Alt+[ and Alt+]. \
                 Press again to take them away",
            )
            .on_disabled_hover_text(NO_PATTERN_IN_SHOW)
            .clicked()
        {
            chosen = Some((!matching).then_some(Overlay::GreySteps));
        }
    });
    if let Some(pattern) = chosen {
        choose_pattern(editor, id, pattern);
    }
    if let Some(pattern) = output.overlay.filter(|_| usable) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} is on this projector.", pattern.label())).small());
            if ui.small_button("Take it away").clicked() {
                choose_pattern(editor, id, None);
            }
        });
    } else {
        ui.label(
            RichText::new("A test pattern stays up until you take it away. It never shows live.")
                .weak()
                .small(),
        );
    }
    let window_open = editor.open_outputs.iter().any(|open| open == id);
    if usable && output.overlay.is_some() && !window_open {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(
                    "This projector's window is closed, so the pattern is not on the wall yet.",
                )
                .weak()
                .small(),
            );
            if ui
                .small_button("Open its window")
                .on_hover_text("Puts the pattern on the wall")
                .clicked()
            {
                editor.toggle_output_window(id);
            }
        });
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
            .small_button("Look for displays again")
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
            "On your only screen - opening fullscreen will cover the editor (Ctrl+Shift+D closes all projectors)."
        } else {
            "On your main screen - choose another display above to project on the wall."
        };
        ui.label(RichText::new(msg).color(crate::theme::LIVE).small());
    }
    ui.horizontal_wrapped(|ui| {
        let open = editor.open_outputs.contains(&id.to_string());
        if ui
            .button(if open {
                "Turn this projector off"
            } else {
                "Turn this projector on"
            })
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
        && output.color.sharpen <= 1e-4
        && !output.color.linear_light;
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
                // Named for what it resets: the three gains, and nothing else in this section.
                if !unit_gain
                    && ui
                        .button("Reset white balance")
                        .on_hover_text(
                            "Set the red, green and blue gain back to 1.00. Brightness, contrast, \
                             gamma and sharpness stay as they are.",
                        )
                        .clicked()
                {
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
            param_toggle(
                ui,
                editor,
                "Mix in linear light",
                &format!("/output/{id}/linear_light"),
            );
            ui.label(
                RichText::new(
                    "Layers add up as light does: crossfades do not dip and colours stay clean. \
                     See-through layers come out brighter and soft edges on black a little \
                     harder, so look at the wall after switching it.",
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
    // A blend is between two projectors. With one there is nothing to suggest, and the section
    // starts folded away; it is still there for softening an edge of the picture.
    let several = editor.project.outputs.len() > 1;
    let in_use = shown_edge(&output.blend).is_some();
    ui.add_space(4.0);
    crate::theme::SectionCollapsingHeader::new(("setup-edge-blend", id), "Edge blending")
        .default_open(several)
        .status_pill(
            if in_use { "In use" } else { "Not used" },
            if in_use {
                crate::theme::PillTone::Signal
            } else {
                crate::theme::PillTone::Neutral
            },
        )
        .show(ui, |ui| {
            if several {
                blend_suggestions(ui, editor, actions);
            } else {
                ui.label(
                    RichText::new(
                        "Blending fades two overlapping projectors into each other. With one \
                         projector, a width here only softens that edge of the picture.",
                    )
                    .weak()
                    .small(),
                );
            }
            blend_edge_rows(ui, editor, id, output);
            param_slider(
                ui,
                editor,
                "Blend gamma",
                &format!("/output/{id}/blend/gamma"),
                1.0..=3.0,
            );
            blend_curve_preview(ui, &output.blend);
        });
}

/// The two buttons that set blend widths for every projector at once.
fn blend_suggestions(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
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
}

/// One row per edge: how wide its blend is and which curve it fades along.
fn blend_edge_rows(ui: &mut egui::Ui, editor: &mut Editor, id: &str, output: &Output) {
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
}

/// The edge whose curve the blend graph draws: the first one that is blended, looking right,
/// left, bottom, top.
fn shown_edge(blend: &lumap_core::blend::EdgeBlend) -> Option<(&'static str, BlendCurve)> {
    [
        ("right", blend.right),
        ("left", blend.left),
        ("bottom", blend.bottom),
        ("top", blend.top),
    ]
    .into_iter()
    .find(|(_, edge)| edge.width > 0.0)
    .map(|(name, edge)| (name, edge.curve))
}

/// The sentence under the blend graph: what its two lines are, then the curve and the gamma
/// that drew them. `edge` is the blended edge it shows, if any edge is blended.
fn blend_caption(edge: Option<&str>, curve: BlendCurve, gamma: f64) -> String {
    let settings = format!("Curve: {}. Blend gamma: {gamma:.2}.", curve.label());
    match edge {
        Some(edge) => format!(
            "Across the overlap on the {edge} edge this projector fades out while its neighbour \
             fades in, so together they stay as bright as one projector. {settings}"
        ),
        None => format!(
            "No edge is blended yet. Give an edge a width and this projector fades out across \
             it like this, while its neighbour fades in. {settings}"
        ),
    }
}

/// One line of the blend graph's legend: a stroke in the line's colour, and what the line is.
fn legend_entry(ui: &mut egui::Ui, colour: egui::Color32, text: &str) {
    ui.horizontal(|ui| {
        let (swatch, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), Sense::hover());
        ui.painter().line_segment(
            [swatch.left_center(), swatch.right_center()],
            Stroke::new(2.0, colour),
        );
        ui.label(RichText::new(text).small());
    });
}

/// The blend graph: how brightly this projector and its neighbour shine across the overlap,
/// with a legend for the two lines, both ends named, and a caption in plain words.
fn blend_curve_preview(ui: &mut egui::Ui, blend: &lumap_core::blend::EdgeBlend) {
    let shown = shown_edge(blend);
    let active_curve = shown.map_or(blend.right.curve, |(_, curve)| curve);
    let gamma = blend.gamma.clamp(0.5, 4.0);
    let inv_gamma = 1.0 / gamma;
    legend_entry(ui, crate::theme::SIGNAL, "This projector, fading out");
    legend_entry(ui, crate::theme::INFO, "Its neighbour, fading in");
    let w = ui.available_width().clamp(120.0, 260.0);
    let (rect, graph) = ui.allocate_exact_size(egui::vec2(w, 68.0), Sense::hover());
    graph.on_hover_text(
        "How brightly each projector shines across the strip where the two overlap. The line \
         along the top is full brightness.",
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, crate::theme::INK);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    // The bottom strip of the frame names the two ends of the graph.
    let plot = egui::Rect::from_min_max(
        rect.min + egui::vec2(6.0, 6.0),
        rect.max - egui::vec2(6.0, 20.0),
    );
    for (at, anchor, text) in [
        (
            egui::pos2(plot.min.x, rect.max.y - 5.0),
            egui::Align2::LEFT_BOTTOM,
            "overlap starts",
        ),
        (
            egui::pos2(plot.max.x, rect.max.y - 5.0),
            egui::Align2::RIGHT_BOTTOM,
            "picture edge",
        ),
    ] {
        p.text(
            at,
            anchor,
            text,
            egui::FontId::proportional(9.5),
            crate::theme::MUTED,
        );
    }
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
        RichText::new(blend_caption(
            shown.map(|(edge, _)| edge),
            active_curve,
            gamma,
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

    #[test]
    fn the_test_pattern_picker_lists_off_and_every_pattern_once() {
        assert_eq!(pattern_label(None), "Off");
        let names: Vec<&str> = TEST_PATTERNS
            .iter()
            .map(|p| pattern_label(Some(*p)))
            .collect();
        assert_eq!(
            names,
            [
                "Grid",
                "Crosshair",
                "Colour bars",
                "Grey steps",
                "Blend check (white)",
                "Checker",
                "Black"
            ]
        );
        // The chips' five and the three the old menu added (its White is the blend check).
        for chip in Overlay::ALL {
            assert!(TEST_PATTERNS.contains(&chip), "{chip:?}");
        }
        assert!(TEST_PATTERNS.contains(&Overlay::Checker));
        assert!(TEST_PATTERNS.contains(&Overlay::Black));
    }

    #[test]
    fn choosing_a_pattern_replaces_a_picture_left_on_that_projector_only() {
        let frame = std::sync::Arc::new(lumap_sources::Frame::solid(4, 4, [255, 255, 255, 255]));
        let on_left = |e: &Editor| e.project.output("left").map(|o| o.overlay);
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        e.scan_pattern = Some(("right".into(), std::sync::Arc::clone(&frame)));
        choose_pattern(&mut e, "left", Some(Overlay::Checker));
        assert_eq!(on_left(&e), Some(Some(Overlay::Checker)));
        assert!(e.scan_pattern.is_some(), "another projector's stays");
        e.scan_pattern = Some(("left".into(), frame));
        choose_pattern(&mut e, "left", None);
        assert_eq!(on_left(&e), Some(None));
        assert!(e.scan_pattern.is_none());
    }

    #[test]
    fn the_blend_graph_says_what_it_shows_in_plain_words() {
        let mut blend = lumap_core::blend::EdgeBlend::none();
        assert_eq!(shown_edge(&blend), None);
        assert_eq!(
            blend_caption(None, BlendCurve::Smooth, 2.2),
            "No edge is blended yet. Give an edge a width and this projector fades out across \
             it like this, while its neighbour fades in. Curve: Smooth. Blend gamma: 2.20."
        );
        blend.top.width = 0.1;
        blend.top.curve = BlendCurve::Linear;
        assert_eq!(shown_edge(&blend), Some(("top", BlendCurve::Linear)));
        // The right edge is looked at first.
        blend.right.width = 0.12;
        blend.right.curve = BlendCurve::Cosine;
        assert_eq!(shown_edge(&blend), Some(("right", BlendCurve::Cosine)));
        assert_eq!(
            blend_caption(Some("right"), BlendCurve::Cosine, 1.8),
            "Across the overlap on the right edge this projector fades out while its neighbour \
             fades in, so together they stay as bright as one projector. Curve: Soft. Blend \
             gamma: 1.80."
        );
    }
}
