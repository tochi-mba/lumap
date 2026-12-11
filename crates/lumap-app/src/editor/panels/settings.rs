//! The Settings window (Menu ▸ Settings): how lumap itself behaves, kept apart from the show.

use super::{Actions, PanelState};
use crate::settings::Settings;
use crate::update::flow::{Mode, Stage};
use crate::update::{CheckUi, Request};
use eframe::egui::{self, RichText};

/// The setting that reads a scan's unsure places again close up.
pub const CLOSEUPS: &str = "Check unsure places close up after a scan";

/// A consistent one-click update action on the welcome page, status bar and in Settings.
pub fn check_button(ui: &mut egui::Ui, check: &CheckUi, actions: &mut Actions, label: &str) {
    if check.checking && !check.enabled {
        ui.spinner();
        ui.label("Checking…").on_hover_text(&check.detail);
    } else if ui
        .add_enabled(check.enabled, egui::Button::new(label))
        .on_hover_text(&check.detail)
        .clicked()
    {
        actions.update = Some(Request::CheckNow);
    }
}

/// Draws the Settings window while it is open.
pub fn settings_window(
    ctx: &egui::Context,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
    check: &CheckUi,
) {
    if !state.settings_open {
        return;
    }
    let mut open = true;
    let vp = ctx.content_rect();
    let width = (vp.width() - 48.0).clamp(300.0, 440.0);
    let scroll_max_h = (vp.height() - 120.0).clamp(220.0, 760.0);
    let default_pos = egui::pos2(
        vp.left() + ((vp.width() - width) * 0.5).max(16.0),
        vp.top() + 24.0,
    );
    egui::Window::new("Settings")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_pos(default_pos)
        .default_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("lumap-settings-scroll")
                .auto_shrink([false, true])
                .max_height(scroll_max_h)
                .show(ui, |ui| {
                    crate::theme::section_header(ui, "Start");
                    let mut show = !settings.skip_welcome;
                    if ui
                        .checkbox(&mut show, "Show the start page when lumap opens")
                        .changed()
                    {
                        actions.start_page = Some(show);
                    }

                    start_with_the_computer(ui, state);

                    crate::theme::section_header(ui, "Video");
                    ui.label(if state.ffmpeg_ok {
                        format!(
                            "ffmpeg found ({}): video plays.",
                            state.ffmpeg_origin.describe()
                        )
                    } else {
                        "ffmpeg not found: video cannot play. Install it, or point lumap at it below."
                            .to_string()
                    });
                    ui.horizontal(|ui| {
                        let label = ui.label("ffmpeg path");
                        let field_w = (ui.available_width() - 72.0).clamp(110.0, 220.0);
                        let r = ui
                            .add(egui::TextEdit::singleline(&mut state.ffmpeg_path).desired_width(field_w))
                            .labelled_by(label.id);
                        if r.lost_focus() {
                            actions.ffmpeg_path = Some(state.ffmpeg_path.trim().to_string());
                        }
                        let browse = ui.small_button("Browse…");
                        browse.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                "Browse ffmpeg path",
                            )
                        });
                        if browse.clicked() {
                            actions.browse_ffmpeg = true;
                        }
                    });

                    crate::theme::section_header(ui, "Recording");
                    let mut every = state.record.every_show;
                    if ui
                        .checkbox(&mut every, "Record every show through the camera")
                        .on_hover_text("Starts when the show goes live and stops when it ends")
                        .changed()
                    {
                        state.record_every = Some(every);
                    }
                    ui.horizontal(|ui| {
                        let label = ui.label("Recordings folder");
                        let field_w = (ui.available_width() - 72.0).clamp(110.0, 220.0);
                        let r = ui
                            .add(egui::TextEdit::singleline(&mut state.record_folder).desired_width(field_w))
                            .labelled_by(label.id);
                        if r.lost_focus() {
                            state.record_folder_set = Some(state.record_folder.trim().to_string());
                        }
                        let browse = ui.small_button("Browse…");
                        browse.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                "Browse recordings folder",
                            )
                        });
                        if browse.clicked() {
                            actions.browse_recordings = true;
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Empty: a recordings folder beside the show. Video with the show's music.",
                        )
                        .weak()
                        .small(),
                    );

                    crate::theme::section_header(ui, "Scanning");
                    let mut closeups = settings.scan_closeups;
                    if ui
                        .checkbox(&mut closeups, CLOSEUPS)
                        .on_hover_text(
                            "After a scan, the places it is unsure of (glare, daylight, dark corners, \
                             edges, holes) are read again close up and merged in. A few minutes at most.",
                        )
                        .changed()
                    {
                        actions.scan_closeups = Some(closeups);
                    }

                    crate::theme::section_header(ui, "Keeping lumap current");
                    ui.horizontal(|ui| {
                        ui.strong(format!("lumap {}", env!("CARGO_PKG_VERSION")));
                        ui.separator();
                        ui.hyperlink_to("Latest releases", crate::update::offer::RELEASES_PAGE);
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let mut mode = state.update_mode;
                        egui::ComboBox::from_label("Updates")
                            .selected_text(match mode {
                                Mode::Notify => "Notify only",
                                Mode::Download => "Download automatically",
                                Mode::Off => "Off (manual only)",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut mode, Mode::Notify, "Notify only");
                                ui.selectable_value(
                                    &mut mode,
                                    Mode::Download,
                                    "Download automatically",
                                );
                                ui.selectable_value(&mut mode, Mode::Off, "Off (manual only)");
                            });
                        if mode != state.update_mode {
                            state.update_mode = mode;
                            actions.update_mode = Some(mode);
                        }
                    });
                    ui.add_space(2.0);
                    check_button(ui, check, actions, "Check for updates");
                    ui.label(RichText::new(&check.detail).color(crate::theme::MUTED).small());
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new("Power & battery")
                        .default_open(false)
                        .show(ui, |ui| power_section(ui, settings, actions));
                    if let Some(p) = &settings.update.pending {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("lumap {} — update", p.version)).strong());
                        ui.horizontal_wrapped(|ui| {
                            match p.stage {
                                Stage::Available => {
                                    if ui.button("Download update").clicked() {
                                        actions.update = Some(Request::Download);
                                    }
                                }
                                Stage::Downloading => {
                                    ui.spinner();
                                    ui.label("Downloading and verifying securely in the background…");
                                }
                                Stage::Ready => {
                                    ui.label("Downloaded and verified. Install when you are ready.");
                                    if crate::theme::primary_button(ui, "Install and restart").clicked() {
                                        actions.update = Some(Request::Install);
                                    }
                                    if ui.button("Later").clicked() {
                                        actions.update = Some(Request::Later);
                                    }
                                }
                                Stage::Installing => {
                                    ui.label("Starting installer…");
                                }
                            }
                            let page = if p
                                .page_url
                                .starts_with("https://github.com/tochi-mba/lumap/releases/")
                            {
                                p.page_url.as_str()
                            } else {
                                crate::update::offer::RELEASES_PAGE
                            };
                            ui.hyperlink_to("What's new", page);
                        });
                        if !p.notes.is_empty() {
                            ui.collapsing("Release notes", |ui| {
                                ui.label(&p.notes);
                            });
                        }
                    }
                    ui.label(
                        RichText::new("Checks run daily. By default, updates download and verify in the background. You choose when to install and restart. Updates pause during live shows.")
                            .weak()
                            .small(),
                    );
                });
            ui.add_space(8.0);
            if ui.button("Close settings").clicked() {
                state.settings_open = false;
            }
        });
    if !open {
        state.settings_open = false;
    }
}

/// Settings ▸ Keep the room running: the open show goes live when the computer starts.
fn start_with_the_computer(ui: &mut egui::Ui, state: &mut PanelState) {
    let view = &state.start_up;
    let Some(system) = view.system else {
        return;
    };
    crate::theme::section_header(ui, "Keep the room running");
    let mut on = view.this_show;
    let label = format!("Keep the room running (start with {system})");
    ui.horizontal(|ui| {
        let r = ui.add_enabled(
            view.saved && !view.busy,
            egui::Checkbox::new(&mut on, label.as_str()),
        );
        if r.changed() {
            state.start_up_set = Some(on);
        }
        if view.busy {
            ui.spinner();
        }
    });
    let note = if !view.saved {
        "Save the show first: it starts from its file.".to_string()
    } else if view.other {
        format!("{system} starts lumap with another show (or the last one opened). Tick this to start this one instead.")
    } else {
        "It goes live by itself after a restart: the ambient scene, every projector on its display, the camera when it answers. Changes made live to the projectors are saved to the show.".to_string()
    };
    ui.label(RichText::new(note).weak().small());
    if let Some(problem) = &view.problem {
        ui.label(RichText::new(problem).color(crate::theme::LIVE).small());
    }
}

/// Settings ▸ Power & battery: Energy Saver / battery dimming and frame pacing.
fn power_section(ui: &mut egui::Ui, settings: &Settings, actions: &mut Actions) {
    let mut p = settings.power.clone();
    let before = p.clone();
    let mut mode = p.mode;
    egui::ComboBox::from_label("Power mode")
        .selected_text(mode.label())
        .show_ui(ui, |ui| {
            for candidate in crate::settings::PowerMode::ALL {
                ui.selectable_value(&mut mode, candidate, candidate.label());
            }
        });
    p.mode = mode;

    ui.horizontal(|ui| {
        let lbl = ui.label("Low laptop battery threshold");
        ui.add(egui::Slider::new(&mut p.low_battery_percent, 5..=60).suffix("%"))
            .labelled_by(lbl.id);
    });
    ui.checkbox(
        &mut p.dim_controller_on_energy_saver,
        "Dim controller lightbar on Windows Energy Saver or low laptop battery",
    );
    ui.checkbox(
        &mut p.dim_controller_on_pad_low_battery,
        "Dim controller lightbar & trim rumble when controller battery is low",
    );
    ui.horizontal(|ui| {
        let lbl = ui.label("Eco controller lightbar level");
        ui.add(egui::Slider::new(&mut p.controller_dim_percent, 0..=100).suffix("%"))
            .labelled_by(lbl.id);
    });
    ui.checkbox(
        &mut p.cap_fps_in_energy_saver,
        "Cap editor preview at 30 fps while Eco mode is active",
    );
    ui.checkbox(
        &mut p.pause_heavy_previews,
        "Pause heavy background previews (blur & web PNG) in Eco mode",
    );
    ui.checkbox(
        &mut p.dim_ambient_on_energy_saver,
        "Dim room Ambient level while Eco mode is active",
    );
    if p.dim_ambient_on_energy_saver {
        ui.horizontal(|ui| {
            let lbl = ui.label("Eco ambient brightness");
            ui.add(egui::Slider::new(&mut p.ambient_dim_percent, 10..=100).suffix("%"))
                .labelled_by(lbl.id);
        });
    }
    if p != before {
        actions.power_settings = Some(p);
    }
}
