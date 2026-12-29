//! Top-bar Output Status Pill and rich Monitor Picker popover.
//!
//! Surfaces unambiguous preview-vs-live state (`Output: Off`, `LIVE: Disp 2`, `PREVIEW WINDOW`,
//! `DISCONNECTED`, `HOLDING WALL`, `BLACKOUT`) plus 1-click wall controls (`Flash the names`,
//! `Test picture`, `Hold Wall`, `Push changes to wall`) and monitor click-to-assign.

use super::super::canvas::PressPreview;
use super::super::outputs::waiting_for_monitor;
use super::super::{displays, Editor, MonitorInfo, Selection};
use super::missing::{self, Step};
use super::{hint_on_hover, steps::setup, Actions, PanelState};
use crate::theme::{interactive_pill, pill_tone, PillTone, Switch};
use eframe::egui::{self, RichText};
use lumap_core::geom::Vec2;
use lumap_core::project::Overlay;
use std::time::Instant;

/// Puts the changes made in private on the held wall.
pub const PUSH: &str = "Send to the wall";
/// Why [`PUSH`] is greyed out.
pub const NOTHING_HELD: &str =
    "Nothing is held. Press Hold the wall first, edit in private, then send the changes here.";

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

    /// Plain-language reading of the wall status for tooltips and accessibility copy.
    #[must_use]
    pub fn plain_label(&self) -> String {
        match self {
            Self::Blackout => "Wall: black".into(),
            Self::Off => "Wall: off".into(),
            Self::Disconnected => "Wall: unplugged".into(),
            Self::HoldingWall => "Wall: held".into(),
            Self::LiveFullscreen(disp) => format!("Wall: on ({disp})"),
            Self::NotFullscreen => "Wall: not full screen".into(),
            Self::PreviewWindow => "Wall: preview".into(),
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
            Self::Blackout => {
                "Every projector is black. Press End blackout in the top bar (or B) to light the wall again."
            }
            Self::Off => "All projectors are off. Click to open projectors or pick a monitor.",
            Self::Disconnected => {
                "Assigned projector display is unplugged. Reconnect or pick another monitor."
            }
            Self::HoldingWall => {
                "The picture stays still until you choose Send to the wall."
            }
            Self::LiveFullscreen(_) => {
                "Projector is live fullscreen on its display. Click for Hold the wall & monitor routing."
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
    let plain = status.plain_label();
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
        .on_hover_text(format!("{plain}\n{label}\n{}", status.hint()));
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
    let test_card_on = editor
        .project
        .outputs
        .iter()
        .any(|o| o.overlay == Some(Overlay::Grid));

    ui.horizontal_wrapped(|ui| {
        let primary_clicked = if open {
            crate::theme::danger_button(ui, "Turn the wall off")
                .on_hover_text("Close every projector window")
                .clicked()
        } else {
            crate::theme::primary_button(ui, "Turn the wall on")
                .on_hover_text("Open every projector window on its display")
                .clicked()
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
        let test_r = super::with_term_description(
            ui.add(Switch::toggle(test_card_on, "Test picture")),
            "Test picture",
        );
        if let Some(first) = editor.project.outputs.first() {
            full_frame_preview(&first.id, "Test picture").point(&test_r);
        }
        if test_r.clicked() {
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
        if super::with_term_description(
            ui.button(super::param_menu::hold_label(held)),
            super::param_menu::hold_label(held),
        )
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
        if super::with_term_extra(
            ui.add(Switch::toggle(state.wall_sim_open, "Practice wall")),
            "Practice wall",
            "Shortcut: Ctrl+Shift+M.",
        )
        .clicked()
        {
            actions.toggle_wall_sim = true;
            state.output_popover_open = false;
        }
    });
    ui.add_space(4.0);
    super::steps::patterns::card_row(ui, editor);
}

fn full_frame_preview(output: &str, words: &str) -> PressPreview {
    PressPreview {
        output: output.to_string(),
        outline: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        words: words.to_string(),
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
        ui.label(RichText::new("Displays").small().color(crate::theme::MUTED));
        missing::row(ui, editor, Step::AddProjector, "use a display", Vec::new());
    }
    ui.add_space(4.0);

    for (idx, m) in monitors.iter().enumerate() {
        popover_monitor_row(
            ui,
            editor,
            monitors,
            idx,
            m,
            editor_monitor,
            target.as_deref(),
            actions,
        );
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
}

#[allow(clippy::too_many_arguments)]
fn popover_monitor_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    idx: usize,
    m: &MonitorInfo,
    editor_monitor: Option<&str>,
    target: Option<&str>,
    actions: &mut Actions,
) {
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
            let display_name = setup::display_label(m);
            ui.label(&display_name);
            let press = target.map_or_else(|| "Make a projector for it".into(), show_here);
            let assign = crate::editor::stage::assignment_target(editor, monitors);
            let hint = crate::editor::stage::click_to_move_projector_here(
                assign.as_ref().map(|(id, placed)| (id.as_str(), *placed)),
            );
            let response = crate::theme::named(
                ui.small_button(press.as_str()),
                &format!("{press}: {display_name}"),
            )
            .on_hover_text(format!(
                "{hint}. The whole of this display becomes the projector's picture."
            ));
            if response.hovered() || response.has_focus() {
                crate::editor::stage::flash_display_on_hover(ui.ctx(), &m.name);
                if let Some(tid) = target {
                    full_frame_preview(tid, &format!("{tid} -> {display_name}")).point(&response);
                }
            }
            if response.clicked() {
                if let Some(tid) = target {
                    editor.place_output(tid, Some(m));
                    editor.selection = Selection::Output(tid.to_string());
                    if !editor.open_outputs.is_empty()
                        && !editor.open_outputs.iter().any(|id| id == tid)
                    {
                        editor.open_outputs.push(tid.to_string());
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

/// Title of the non-blocking card asking whether to light the wall when reopening a recent show.
pub(crate) const PUT_ON_WALL_TITLE: &str = "Put it on the wall?";
/// Primary button on the recent-show wall offer card.
pub(crate) const YES_LIGHT_WALL: &str = "Yes, light the wall";
/// Dismiss button on the recent-show wall offer card.
pub(crate) const OFFER_NOT_NOW: &str = "Not now";
/// Plain message when no external projector display is connected.
pub(crate) const NO_PROJECTOR_PLUGGED_IN: &str = "No projector is plugged in";
/// Button to re-scan displays from the recent-show wall offer card.
pub(crate) const LOOK_AGAIN: &str = "Look again";

fn recent_wall_dismissed_id() -> egui::Id {
    egui::Id::NULL.with("lumap-recent-wall-dismissed")
}

/// True when the user already answered **Not now** for `path` during this sitting.
pub(super) fn recent_wall_dismissed(ctx: &egui::Context, path: &std::path::Path) -> bool {
    ctx.data(|d| {
        d.get_temp::<Vec<std::path::PathBuf>>(recent_wall_dismissed_id())
            .is_some_and(|list| list.iter().any(|p| p == path))
    })
}

fn mark_recent_wall_dismissed(ctx: &egui::Context, path: &std::path::Path) {
    ctx.data_mut(|d| {
        let mut list = d
            .get_temp::<Vec<std::path::PathBuf>>(recent_wall_dismissed_id())
            .unwrap_or_default();
        if !list.iter().any(|p| p == path) {
            list.push(path.to_path_buf());
        }
        d.insert_temp(recent_wall_dismissed_id(), list);
    });
}

/// Non-blocking card shown when opening a recent show, asking whether to light the wall.
/// Returns `true` once answered so the caller clears the pending offer.
pub(super) fn recent_wall_offer_card(
    ui: &mut egui::Ui,
    path: &std::path::Path,
    has_projector: bool,
    actions: &mut Actions,
) -> bool {
    let show = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut done = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        crate::theme::section_header(ui, PUT_ON_WALL_TITLE);
        if has_projector {
            ui.label(
                RichText::new(format!("{show} is ready. Open its projector window now?")).small(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let yes = crate::theme::primary_button_enabled(ui, true, YES_LIGHT_WALL, "");
                yes.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, YES_LIGHT_WALL)
                });
                if yes.clicked() {
                    actions.open_path = Some(path.to_path_buf());
                    actions.open_placed_outputs = true;
                    done = true;
                }
                let no = ui.button(OFFER_NOT_NOW);
                no.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, OFFER_NOT_NOW)
                });
                if no.clicked() {
                    mark_recent_wall_dismissed(ui.ctx(), path);
                    actions.open_path = Some(path.to_path_buf());
                    done = true;
                }
            });
        } else {
            ui.label(
                RichText::new(NO_PROJECTOR_PLUGGED_IN)
                    .color(crate::theme::WARNING)
                    .small(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let look = ui.button(LOOK_AGAIN);
                look.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, LOOK_AGAIN)
                });
                if look.clicked() {
                    actions.rescan_displays = true;
                }
                let no = ui.button(OFFER_NOT_NOW);
                no.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, OFFER_NOT_NOW)
                });
                if no.clicked() {
                    mark_recent_wall_dismissed(ui.ctx(), path);
                    actions.open_path = Some(path.to_path_buf());
                    done = true;
                }
            });
        }
    });
    done
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ghost_overlay::PreviewRequest;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    struct PopoverRig {
        editor: Editor,
        state: PanelState,
        monitors: Vec<MonitorInfo>,
        actions: Actions,
        seen_preview: Option<PreviewRequest>,
    }

    #[test]
    fn popover_has_unified_labels_no_duplicate_blackout_and_hover_preview_on_displays() {
        let state = PanelState {
            output_popover_open: true,
            ..PanelState::default()
        };
        let rig = PopoverRig {
            editor: Editor::new(demo_project(), None),
            state,
            monitors: vec![
                MonitorInfo {
                    name: r"\\.\DISPLAY1".into(),
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    scale: 1.0,
                },
                MonitorInfo {
                    name: r"\\.\DISPLAY2".into(),
                    x: 1920,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    scale: 1.0,
                },
            ],
            actions: Actions::default(),
            seen_preview: None,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1024.0, 640.0))
            .build_ui_state(
                |ui, r: &mut PopoverRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    pill_and_popover(
                        ui,
                        1024.0,
                        &mut r.editor,
                        &mut r.state,
                        &r.monitors,
                        Some(r"\\.\DISPLAY1"),
                        &mut r.actions,
                    );
                    r.seen_preview = PreviewRequest::take(ui.ctx());
                },
                rig,
            );
        h.run_steps(3);

        assert!(h.query_by_label("Turn the wall on").is_some());
        assert!(h.query_by_label("Flash the names").is_some());
        assert!(h.query_by_label("Test picture").is_some());
        assert!(h.query_by_label("Test cards, on projector left").is_some());
        for card in lumap_sources::cards::Card::ALL {
            assert!(h.query_by_label(card.question()).is_some(), "{card:?}");
        }
        assert!(h.query_by_label("Hold the wall").is_some());
        assert!(h.query_by_label(PUSH).is_some());
        assert!(h.query_by_label("Practice wall").is_some());
        // No duplicate blackout inside the displays popover.
        assert!(h.query_by_label("Blackout").is_none());
        assert!(h.query_by_label("Blackout wall").is_none());
        assert!(h.query_by_label("End blackout").is_none());

        // Hold the wall is a plain button (no toggle state), switching text to Let it follow again.
        assert!(h
            .get_by_label("Hold the wall")
            .accesskit_node()
            .toggled()
            .is_none());
        h.get_by_label("Hold the wall").click();
        h.run_steps(2);
        assert!(h.state().editor.stage.wall_held);
        assert!(h.query_by_label("Let it follow again").is_some());

        // Focus/hover on a display's "Show <id> here" button sets a frame-scoped PressPreview.
        let Some(show_btn) = h.query_all_by_label_contains("Show left here:").next() else {
            panic!("display assignment button");
        };
        show_btn.focus();
        h.run_steps(2);
        let Some(req) = h.state().seen_preview.clone() else {
            panic!("display button focus sets preview");
        };
        assert_eq!(req.preview.output, "left");
    }

    #[test]
    fn plain_labels_describe_every_output_status_without_jargon() {
        assert_eq!(OutputStatus::Off.plain_label(), "Wall: off");
        assert_eq!(
            OutputStatus::LiveFullscreen("Disp 2".into()).plain_label(),
            "Wall: on (Disp 2)"
        );
        assert_eq!(OutputStatus::Blackout.plain_label(), "Wall: black");
        assert_eq!(OutputStatus::Disconnected.plain_label(), "Wall: unplugged");
        assert_eq!(OutputStatus::HoldingWall.plain_label(), "Wall: held");
        assert_eq!(
            OutputStatus::NotFullscreen.plain_label(),
            "Wall: not full screen"
        );
        assert_eq!(OutputStatus::PreviewWindow.plain_label(), "Wall: preview");
    }
}
