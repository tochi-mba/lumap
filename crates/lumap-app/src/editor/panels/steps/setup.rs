//! Step 1, Setup: the projectors. Cards on the left say at a glance where each projector is and
//! what it shows; the inspector on the right sets one up: display, window, picture, edge
//! blending, calibration, and the precise numbers tucked away until wanted.

use super::super::super::{Editor, MonitorInfo, Selection};
use super::super::missing::{self, Step, Want};
use super::super::{param_slider, param_toggle, rename_box, Actions, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke};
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

/// The left panel in Setup: the scan of the room, one card per projector, and the camera's.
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
                super::camera::scan_card(ui, editor, camera, state, actions);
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

    super::setup_checks::section(
        ui,
        state,
        id,
        scanned,
        super::camera::wall_taken(editor),
        actions,
    );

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

/// Puts `pattern` on a projector in place of whatever is up there: another test pattern, a Set
/// up tool (which blacks out every other projector, so it comes off wherever it is), or a
/// picture a wall check or the lab left behind. Choosing what is already on changes nothing in
/// the project, so it leaves nothing to undo.
pub(super) fn choose_pattern(editor: &mut Editor, id: &str, pattern: Option<Overlay>) {
    if pattern.is_some() || editor.tool_up().is_some_and(|up| up.projector == id) {
        editor.exit_tool_stage();
    }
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
                    let label = if editor.screens.displays.is_virtual(&m.name) {
                        format!("{} (virtual)", display_label(m))
                    } else {
                        display_label(m)
                    };
                    if ui.selectable_label(on, label).clicked() {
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
                if !scanned {
                    let wants = vec![Want::MeasureWhite(id.to_string())];
                    let step = Step::Scan(id.to_string());
                    missing::row(ui, editor, step, "measure its white", wants);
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
    scanned: bool,
    actions: &mut Actions,
) {
    super::setup_blend::edge_blending_section(ui, editor, id, output, scanned, actions);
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
        use lumap_session::state::tool_stage::ToolKind;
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
        // A Set up tool on the left would keep the right one's pattern off the wall.
        let grid = ToolKind::Pattern(lumap_core::project::TestPattern::Grid);
        assert!(e.enter_tool_stage("left", grid));
        choose_pattern(&mut e, "right", None);
        assert!(
            e.tool_stage_active(),
            "Off on another projector is not for it"
        );
        choose_pattern(&mut e, "right", Some(Overlay::Checker));
        assert!(!e.tool_stage_active() && e.scan_pattern.is_none());
    }
}
