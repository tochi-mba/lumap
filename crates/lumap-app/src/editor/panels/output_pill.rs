//! Top-bar Output Status Pill and rich Monitor Picker popover.
//!
//! Surfaces unambiguous preview-vs-live state (`Output: Off`, `LIVE: Disp 2`, `PREVIEW WINDOW`,
//! `DISCONNECTED`, `HOLDING WALL`, `BLACKOUT`) plus 1-click wall controls (`Flash the names`,
//! `Test picture`, `Hold Wall`, `Push changes to wall`) and monitor click-to-assign.

use super::super::outputs::waiting_for_monitor;
use super::super::{displays, Editor, MonitorInfo, Selection};
use super::{hint_on_hover, steps::setup, Actions, PanelState};
use crate::theme::{interactive_pill, pill_tone, PillTone, Switch};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::Overlay;
use std::time::Instant;

/// Puts the changes made in private on the held wall.
pub const PUSH: &str = "Send to the wall";
/// Why [`PUSH`] is greyed out.
pub const NOTHING_HELD: &str =
    "Nothing is held. Press Hold the wall first, edit in private, then push the changes here.";

/// High-level state surfaced on the top-bar Output Status Pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputStatus {
    /// Global blackout active across every projector.
    Blackout,
    /// No projector preview or live output windows are open.
    Off,
    /// At least one open projector targets a physical display that is disconnected.
    Disconnected,
    /// Projector outputs are open and frozen via Hold Wall.
    HoldingWall,
    /// At least one open projector is mapped fullscreen onto a connected display.
    LiveFullscreen(String),
    /// A projector window is open on its display and does not fill it.
    NotFullscreen,
    /// Open projector windows are floating preview windows only.
    PreviewWindow,
}

impl OutputStatus {
    /// Visible top-bar badge text.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Blackout => "BLACKOUT".into(),
            Self::Off => "Output: Off".into(),
            Self::Disconnected => "DISCONNECTED".into(),
            Self::HoldingWall => "HOLDING WALL".into(),
            Self::LiveFullscreen(disp) => format!("LIVE: {disp}"),
            Self::NotFullscreen => "NOT FULL SCREEN".into(),
            Self::PreviewWindow => "PREVIEW WINDOW".into(),
        }
    }

    /// Semantic pill tone matching severity and live status.
    #[must_use]
    pub const fn tone(&self) -> PillTone {
        match self {
            Self::Blackout | Self::Disconnected => PillTone::Danger,
            Self::Off => PillTone::Neutral,
            Self::HoldingWall | Self::PreviewWindow | Self::NotFullscreen => PillTone::Warning,
            Self::LiveFullscreen(_) => PillTone::Signal,
        }
    }

    /// Hover hint for the Info View and tooltip.
    #[must_use]
    pub const fn hint(&self) -> &'static str {
        match self {
            Self::Blackout => "Global Blackout is active. Open Output menu to clear.",
            Self::Off => "All projectors are off. Click to open projectors or pick a monitor.",
            Self::Disconnected => {
                "Assigned projector display is unplugged. Reconnect or pick another monitor."
            }
            Self::HoldingWall => {
                "The picture stays still until you choose Send to the wall."
            }
            Self::LiveFullscreen(_) => {
                "Projector is live fullscreen on its display. Click for Hold Wall & monitor routing."
            }
            Self::NotFullscreen => {
                "A projector window does not fill its display. Close it and open it again."
            }
            Self::PreviewWindow => {
                "Floating preview window only (not fullscreen on a projector). Click to assign a display."
            }
        }
    }
}

/// Short display label for the compact top-bar pill (`"Disp 2"` for `\\.\DISPLAY2`).
#[must_use]
pub fn short_display_name(m: &MonitorInfo) -> String {
    if m.name.to_ascii_lowercase().contains("display") {
        let digits: String = m
            .name
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !digits.is_empty() {
            return format!("Disp {digits}");
        }
    }
    m.name.clone()
}

/// Classifies the current output routing and wall status in strict precedence order.
#[must_use]
pub fn classify(editor: &Editor, monitors: &[MonitorInfo]) -> OutputStatus {
    if editor.project.blackout {
        return OutputStatus::Blackout;
    }
    if editor.open_outputs.is_empty() {
        return OutputStatus::Off;
    }
    let any_disconnected = editor.open_outputs.iter().any(|id| {
        editor
            .project
            .output(id)
            .is_some_and(|o| waiting_for_monitor(o, monitors))
    });
    if any_disconnected {
        return OutputStatus::Disconnected;
    }
    if editor.stage.wall_held {
        return OutputStatus::HoldingWall;
    }
    if !editor.windows_not_fullscreen.is_empty() {
        return OutputStatus::NotFullscreen;
    }
    let placed_names: Vec<String> = editor
        .open_outputs
        .iter()
        .filter_map(|id| editor.project.output(id))
        .filter_map(|o| displays::placed_on(o, monitors))
        .map(short_display_name)
        .collect();
    match placed_names.len() {
        0 => OutputStatus::PreviewWindow,
        1 => OutputStatus::LiveFullscreen(placed_names[0].clone()),
        n => OutputStatus::LiveFullscreen(format!("{n} displays")),
    }
}

/// True when `m` is the monitor currently hosting the editor window.
#[must_use]
pub fn is_editor_monitor(
    m: &MonitorInfo,
    idx: usize,
    total: usize,
    editor_monitor: Option<&str>,
) -> bool {
    match editor_monitor {
        Some(name) if !name.is_empty() => m.name.eq_ignore_ascii_case(name),
        _ => idx == 0 && total > 1,
    }
}

/// Picks which projector id a monitor click should assign (`Selection::Output`, else first
/// unplaced projector, else first projector).
#[must_use]
pub fn target_output_for_assignment(editor: &Editor, monitors: &[MonitorInfo]) -> Option<String> {
    if let Selection::Output(id) = &editor.selection {
        if editor.project.output(id).is_some() {
            return Some(id.clone());
        }
    }
    editor
        .project
        .outputs
        .iter()
        .find(|o| displays::placed_on(o, monitors).is_none())
        .or_else(|| editor.project.outputs.first())
        .map(|o| o.id.clone())
}

/// Renders the top-bar Output Status Pill and the Monitor Picker popover.
pub fn pill_and_popover(
    ui: &mut egui::Ui,
    vp_w: f32,
    editor: &mut Editor,
    state: &mut PanelState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    actions: &mut Actions,
) {
    let status = classify(editor, monitors);
    let label = status.label();
    let compact = if let OutputStatus::LiveFullscreen(display) = &status {
        if display.chars().count() > 18 {
            format!("LIVE: {}...", display.chars().take(15).collect::<String>())
        } else {
            label.clone()
        }
    } else {
        label.clone()
    };
    let pill_r = interactive_pill(ui, &compact, status.tone())
        .on_hover_text(format!("{label}\n{}", status.hint()));
    hint_on_hover(&mut state.info_hint, &pill_r, status.hint());
    if pill_r.clicked() {
        state.output_popover_open = !state.output_popover_open;
    }
    super::param_menu::output_pill_menu(&pill_r, editor, actions);

    if !state.output_popover_open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.output_popover_open = false;
        return;
    }
    popover_area(
        ui.ctx(),
        pill_r.rect,
        vp_w,
        editor,
        state,
        monitors,
        editor_monitor,
        actions,
    );
}

#[allow(clippy::too_many_arguments)]
fn popover_area(
    ctx: &egui::Context,
    anchor: egui::Rect,
    vp_w: f32,
    editor: &mut Editor,
    state: &mut PanelState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    actions: &mut Actions,
) {
    let max_w = (vp_w - 32.0).clamp(280.0, 420.0);
    let pos = egui::pos2(
        (anchor.right() - max_w).clamp(12.0, (vp_w - max_w - 12.0).max(12.0)),
        anchor.bottom() + 6.0,
    );
    egui::Area::new(egui::Id::NULL.with("lumap-output-popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            crate::theme::modal_frame().show(ui, |ui| {
                ui.set_width(max_w);
                popover_header(ui, editor, state);
                ui.add_space(6.0);
                popover_wall_actions(ui, editor, state, actions);
                ui.separator();
                popover_monitor_list(ui, editor, monitors, editor_monitor, actions);
                ui.separator();
                if ui.small_button("Open Stage view").clicked() {
                    actions.open_stage_view = true;
                    state.output_popover_open = false;
                }
            });
        });
}

fn popover_header(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState) {
    ui.horizontal(|ui| {
        ui.strong("Output & Wall Routing");
        pill_tone(
            ui,
            &format!("Wall: {}", editor.wall_owner_title()),
            PillTone::Neutral,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = ui.small_button("Close");
            close.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Close output menu")
            });
            if close.clicked() {
                state.output_popover_open = false;
            }
        });
    });
}

fn popover_wall_actions(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let open = !editor.open_outputs.is_empty();
    let held = editor.stage.wall_held;
    let blackout = editor.project.blackout;
    let test_card_on = editor
        .project
        .outputs
        .iter()
        .any(|o| o.overlay == Some(Overlay::Grid));

    ui.horizontal_wrapped(|ui| {
        let primary_clicked = if open {
            crate::theme::danger_button(ui, "Close projectors").clicked()
        } else {
            crate::theme::primary_button(ui, "Show on wall").clicked()
        };
        if primary_clicked {
            actions.toggle_projectors = true;
        }
        if ui
            .button("Rescan displays")
            .on_hover_text("Detect newly connected displays or projectors now")
            .clicked()
        {
            actions.rescan_displays = true;
        }
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("Flash the names")
            .on_hover_text("Flash each projector's name on its wall (I)")
            .clicked()
        {
            editor.identify(Instant::now());
        }
        if ui
            .add(Switch::toggle(test_card_on, "Test picture"))
            .on_hover_text("A grid on every projector, to line them up")
            .clicked()
        {
            let next = (!test_card_on).then_some(Overlay::Grid);
            let ids: Vec<String> = editor
                .project
                .outputs
                .iter()
                .map(|o| o.id.clone())
                .collect();
            for id in ids {
                editor.set_overlay(&id, next);
            }
        }
        if ui
            .button(super::param_menu::hold_label(held))
            .on_hover_text("Guests keep seeing this picture while you change things. Press again to let the wall follow you")
            .clicked()
        {
            editor.set_wall_held(!held);
        }
        if ui
            .add_enabled(held, egui::Button::new(PUSH).small())
            .on_hover_text("Puts your changes on the wall at once, and holds it there again")
            .on_disabled_hover_text(NOTHING_HELD)
            .clicked()
        {
            editor.push_to_wall();
        }
        blackout_button(ui, editor, blackout);
        if ui
            .add(Switch::toggle(state.wall_sim_open, "Simulated wall"))
            .on_hover_text("A small window that shows your wall without a projector (Ctrl+Shift+M)")
            .clicked()
        {
            actions.toggle_wall_sim = true;
            state.output_popover_open = false;
        }
    });
}

fn blackout_button(ui: &mut egui::Ui, editor: &mut Editor, blackout: bool) {
    let bo_label = if blackout {
        "End blackout"
    } else {
        "Blackout wall"
    };
    let bo_text = RichText::new(bo_label).color(if blackout {
        crate::theme::INK
    } else {
        crate::theme::DANGER_FG
    });
    let bo_btn = if blackout {
        egui::Button::new(bo_text)
            .fill(crate::theme::DANGER)
            .stroke(Stroke::NONE)
            .small()
    } else {
        egui::Button::new(bo_text)
            .fill(crate::theme::RAISED)
            .stroke(Stroke::new(1.0, crate::theme::DANGER))
            .small()
    };
    if ui
        .add(bo_btn)
        .on_hover_text("Every projector black at once (B). Press again for the picture")
        .clicked()
    {
        let now = editor.sources.time();
        editor.toggle_blackout(now);
    }
}

/// What the button that puts projector `id` on a display says.
fn show_here(id: &str) -> String {
    format!("Show {id} here")
}

fn popover_monitor_list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    actions: &mut Actions,
) {
    let target = target_output_for_assignment(editor, monitors);
    if let Some(tid) = &target {
        ui.label(
            RichText::new(format!("Displays, for projector {tid}"))
                .small()
                .color(crate::theme::MUTED),
        );
    } else {
        ui.label(
            RichText::new("Displays (add a projector first)")
                .small()
                .color(crate::theme::MUTED),
        );
    }
    ui.add_space(4.0);

    for (idx, m) in monitors.iter().enumerate() {
        let assigned: Vec<String> = editor
            .project
            .outputs
            .iter()
            .filter(|o| displays::placed_on(o, monitors).is_some_and(|pm| pm.name == m.name))
            .map(|o| o.id.clone())
            .collect();
        let any_live = assigned
            .iter()
            .any(|id| editor.open_outputs.iter().any(|open| open == id));
        let is_ed = is_editor_monitor(m, idx, monitors.len(), editor_monitor);
        let dpi_pct = (m.scale * 100.0).round() as u32;

        crate::theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(setup::display_label(m));
                let press = target
                    .as_ref()
                    .map_or_else(|| "Make a projector for it".into(), |id| show_here(id));
                let response = crate::theme::named(
                    ui.small_button(press.as_str()),
                    &format!("{press}: {}", setup::display_label(m)),
                );
                if response
                    .on_hover_text("The whole of this display becomes the projector's picture")
                    .clicked()
                {
                    if let Some(tid) = &target {
                        editor.place_output(tid, Some(m));
                        editor.selection = Selection::Output(tid.clone());
                        if !editor.open_outputs.is_empty() && !editor.open_outputs.contains(tid) {
                            editor.open_outputs.push(tid.clone());
                        }
                    } else {
                        actions.create_outputs = true;
                    }
                }
                if is_ed {
                    pill_tone(ui, "Editor", PillTone::Neutral);
                }
                if dpi_pct != 100 {
                    pill_tone(ui, &format!("{dpi_pct}%"), PillTone::Neutral);
                }
                if any_live {
                    pill_tone(ui, "Live", PillTone::Signal);
                } else if !assigned.is_empty() {
                    pill_tone(
                        ui,
                        &format!("Assigned: {}", assigned.join(", ")),
                        PillTone::Neutral,
                    );
                }
            });
        });
    }

    for o in &editor.project.outputs {
        if waiting_for_monitor(o, monitors) {
            if let Some(p) = &o.placement {
                ui.label(
                    RichText::new(format!("{}: {} is disconnected", o.id, p.monitor))
                        .small()
                        .color(crate::theme::DANGER_FG),
                );
            }
        } else if o.placement.is_none() && editor.open_outputs.contains(&o.id) {
            ui.label(
                RichText::new(format!(
                    "{}: floating preview window (pick a display above)",
                    o.id
                ))
                .small()
                .color(crate::theme::WARNING),
            );
        }
    }
    let _ = Stroke::NONE;
}
