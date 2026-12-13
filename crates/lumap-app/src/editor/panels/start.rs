//! The start page: what lumap shows before a show is open, or from Menu ▸ Home.

use super::super::MonitorInfo;
use super::{Actions, PanelState};
use crate::settings::Settings;
use crate::update::flow::Banner;
use crate::update::CheckUi;
use eframe::egui::{self, RichText};

/// Inputs for rendering the start page.
pub struct StartPageCtx<'a> {
    /// Detected connected monitors / projectors.
    pub monitors: &'a [MonitorInfo],
    /// Persisted application settings (recent shows, etc.).
    pub settings: &'a Settings,
    /// Path or label of the currently open show, if any.
    pub current_show: Option<&'a str>,
    /// UI state of the background update check.
    pub check: &'a CheckUi,
    /// Banner state for available updates.
    pub banner: &'a Banner,
}

/// Draws the start page over the whole window.
pub fn start_page(
    ui: &mut egui::Ui,
    ctx: &StartPageCtx<'_>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let StartPageCtx {
        monitors,
        settings,
        current_show,
        check,
        banner,
    } = *ctx;
    let saved_mappings = state.saved_mappings.clone();
    let vp_w = ui.ctx().content_rect().width();
    let pad = if vp_w < 700.0 { 16 } else { 32 };
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::same(pad)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(ui.available_width().min(720.0));
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        header(ui);
                        ui.add_space(20.0);
                        start_card(ui, monitors, current_show, actions);
                        if !saved_mappings.is_empty() {
                            ui.add_space(16.0);
                            spots_card(ui, &saved_mappings, actions);
                        }
                        ui.add_space(16.0);
                        recent_card(ui, settings, actions);
                        ui.add_space(16.0);
                        card(ui, |ui| super::looks::welcome_row(ui, actions));
                        ui.add_space(16.0);
                        if *banner != Banner::None {
                            card(ui, |ui| {
                                crate::theme::section_header(ui, "App update");
                                ui.horizontal_wrapped(|ui| {
                                    super::update_banner(ui, banner, actions);
                                });
                                ui.label(
                                    RichText::new(
                                        "Downloads are verified. You decide when to install.",
                                    )
                                    .weak()
                                    .small(),
                                );
                            });
                            ui.add_space(16.0);
                        }
                        footer(ui, settings, state, actions, check);
                    });
                });
            });
        });
}

fn header(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("REX TECHNOLOGIES")
            .size(11.0)
            .family(crate::theme::strong_family())
            .color(crate::theme::SIGNAL),
    );
    ui.label(
        RichText::new("Welcome to lumap")
            .size(34.0)
            .family(crate::theme::strong_family()),
    );
    ui.label(
        RichText::new(
            "Map light onto walls, objects and stages with one projector or many across five \
             workspaces: Rig, Design, Ambient, Interactive, and Perform.",
        )
        .weak(),
    );
}

/// A rounded panel on the ink page.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(crate::theme::PANEL)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn start_card(
    ui: &mut egui::Ui,
    monitors: &[MonitorInfo],
    current_show: Option<&str>,
    actions: &mut Actions,
) {
    card(ui, |ui| {
        if let Some(name) = current_show {
            if crate::theme::primary_button(ui, &format!("Continue editing {name}")).clicked() {
                actions.leave_home = true;
            }
            ui.add_space(10.0);
        }

        new_empty_room_section(ui, monitors, current_show.is_none(), actions);

        ui.add_space(10.0);
        crate::theme::section_header(ui, "2. Explore Demo");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Start from the demo").clicked() {
                actions.load_demo = Some(2);
            }
            if ui.button("1-Projector Demo").clicked() {
                actions.load_demo = Some(1);
            }
        });

        ui.add_space(10.0);
        crate::theme::section_header(ui, "3. Open / Recent / Saved Room Spot");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open a show…").clicked() {
                actions.open = true;
            }
            if ui.button("Add media…").clicked() {
                actions.add_media = true;
                actions.leave_home = true;
            }
        });

        ui.add_space(10.0);
        quick_launch_row(ui, actions);
    });
}

fn new_empty_room_section(
    ui: &mut egui::Ui,
    monitors: &[MonitorInfo],
    highlight_create: bool,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "1. New Empty Room");
    let extra = monitors.len().saturating_sub(1);
    if extra > 0 {
        ui.label(
            RichText::new(format!(
                "{} displays detected — create one projector per extra display or start blank.",
                monitors.len()
            ))
            .weak()
            .small(),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let btn = if highlight_create {
                crate::theme::primary_button(ui, &format!("Create {extra} projector(s)"))
            } else {
                ui.button(format!("Create {extra} projector(s)"))
            };
            if btn.clicked() {
                actions.create_outputs = true;
            }
            if ui.button("New Empty Room").clicked() {
                actions.new_blank = true;
            }
            if ui.small_button("Rescan displays").clicked() {
                actions.rescan_displays = true;
            }
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(
                    "Only one display found. Plug in a projector and click Rescan, or start blank now.",
                )
                .weak()
                .small(),
            );
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("New Empty Room").clicked() {
                actions.new_blank = true;
            }
            if ui.small_button("Rescan displays").clicked() {
                actions.rescan_displays = true;
            }
        });
    }
}

fn quick_launch_row(ui: &mut egui::Ui, actions: &mut Actions) {
    crate::theme::section_header(ui, "Quick launch");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Play Room Breaker")
            .on_hover_text("Jump straight into Interactive workspace and play on your stage")
            .clicked()
        {
            actions.quick_play_game = true;
        }
        if ui
            .button("Set up Ambient room")
            .on_hover_text("Open 1-click Ambient presets and between-shows wall widgets")
            .clicked()
        {
            actions.quick_open_ambient = true;
        }
        if ui
            .button("Snow on wall")
            .on_hover_text("Open the editor and drop Snow that settles on your projector")
            .clicked()
        {
            actions.quick_room_effect = Some(lumap_core::project::RoomEffect::Snow);
        }
        if ui
            .button("Scan my room")
            .on_hover_text("Go to Setup and scan the room with your camera")
            .clicked()
        {
            actions.quick_scan_room = true;
        }
    });
}

fn spots_card(
    ui: &mut egui::Ui,
    saved_mappings: &[crate::mappings::SavedMapping],
    actions: &mut Actions,
) {
    let all_key = ui.make_persistent_id("lumap-welcome-spots-all");
    card(ui, |ui| {
        let mut show_all: bool = ui.data(|d| d.get_temp(all_key)).unwrap_or(false);
        crate::theme::section_header(ui, "Start from a saved spot");
        ui.label(
            RichText::new("Recall a mapped room & projector calibration into a fresh show.")
                .weak()
                .small(),
        );
        ui.add_space(6.0);
        let limit = if show_all { saved_mappings.len() } else { 6 };
        for m in saved_mappings.iter().take(limit) {
            ui.horizontal(|ui| {
                let label = if m.has_scan {
                    format!("{} ({}p · {}s + scan)", m.name, m.outputs, m.surfaces)
                } else {
                    format!("{} ({}p · {}s)", m.name, m.outputs, m.surfaces)
                };
                let mut b = ui.button(label);
                if !m.note.is_empty() {
                    b = b.on_hover_text(&m.note);
                }
                if b.clicked() {
                    actions.start_from_mapping = Some(m.path.clone());
                }
                if !m.note.is_empty() {
                    ui.label(RichText::new(&m.note).weak().small());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del = ui
                        .small_button("×")
                        .on_hover_text(format!("Remove saved spot {}", m.name));
                    let lbl = format!("Remove saved spot {}", m.name);
                    del.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, lbl.clone())
                    });
                    if del.clicked() {
                        actions.delete_mapping = Some(m.slug.clone());
                    }
                });
            });
        }
        if saved_mappings.len() > 6
            && ui
                .small_button(if show_all {
                    "Show fewer spots".to_string()
                } else {
                    format!("Show all spots ({})", saved_mappings.len())
                })
                .clicked()
        {
            show_all = !show_all;
            ui.data_mut(|d| d.insert_temp(all_key, show_all));
        }
    });
}

fn recent_card(ui: &mut egui::Ui, settings: &Settings, actions: &mut Actions) {
    let recent = super::shell::cached_existing_recent(ui.ctx(), settings);
    if recent.is_empty() {
        return;
    }
    let all_key = ui.make_persistent_id("lumap-welcome-recent-all");
    card(ui, |ui| {
        let mut show_all: bool = ui.data(|d| d.get_temp(all_key)).unwrap_or(false);
        crate::theme::section_header(ui, "Recent shows");
        let limit = if show_all { recent.len() } else { 6 };
        for p in recent.iter().take(limit) {
            let name = p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            ui.horizontal(|ui| {
                if ui.button(&name).clicked() {
                    actions.open_path = Some(p.clone());
                }
                if let Some(dir) = p.parent() {
                    ui.label(RichText::new(dir.display().to_string()).weak().small());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del = ui
                        .small_button("×")
                        .on_hover_text(format!("Remove {name} from recent shows"));
                    let lbl = format!("Remove recent {name}");
                    del.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, lbl.clone())
                    });
                    if del.clicked() {
                        actions.remove_recent = Some(p.clone());
                    }
                });
            });
        }
        if recent.len() > 6
            && ui
                .small_button(if show_all {
                    "Show fewer recent shows".to_string()
                } else {
                    format!("Show all recent shows ({})", recent.len())
                })
                .clicked()
        {
            show_all = !show_all;
            ui.data_mut(|d| d.insert_temp(all_key, show_all));
        }
    });
}

fn footer(
    ui: &mut egui::Ui,
    settings: &Settings,
    state: &mut PanelState,
    actions: &mut Actions,
    check: &CheckUi,
) {
    ui.horizontal_wrapped(|ui| {
        let mut show = !settings.skip_welcome;
        if ui
            .checkbox(&mut show, "Show this page when lumap opens")
            .changed()
        {
            actions.start_page = Some(show);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            super::settings::check_button(ui, check, actions, "Check for updates");
            if ui.small_button("Settings…").clicked() {
                state.settings_open = true;
            }
            if ui.small_button("Shortcuts").clicked() {
                state.help = true;
            }
            ui.label(
                RichText::new(concat!("lumap ", env!("CARGO_PKG_VERSION")))
                    .weak()
                    .small(),
            );
        });
    });
    if check.checking
        || check.detail.contains("up to date")
        || check.detail.contains("Couldn't check")
    {
        ui.label(RichText::new(&check.detail).weak().small());
    }
}
