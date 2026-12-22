//! The Settings window (Menu ▸ Settings): how lumap itself behaves, kept apart from the show.

use super::{Actions, PanelState};
use crate::settings::Settings;
use crate::update::flow::{Mode, Stage};
use crate::update::offer::Version;
use crate::update::{CheckUi, Request};
use eframe::egui::{self, RichText};

#[path = "settings_claude.rs"]
pub mod settings_claude;
#[path = "speakers_card.rs"]
pub mod speakers_card;

/// The setting that reads a scan's unsure places again close up.
pub const CLOSEUPS: &str = "Check unsure places close up after a scan";
/// The checkbox that holds large areas of white on every projector.
pub(crate) const HOLD_WHITE: &str = "Soften large areas of white";
/// The checkbox that has the camera checked before a scan.
pub const PROVE_CAMERA: &str = "Check that the camera sees the wall before a scan";
/// The checkbox that has a webcam's focus and exposure held during a scan.
pub const SET_CAMERA: &str = "Let lumap set the camera for a scan";

/// Why "Keep the room running" is greyed out for a show with no file.
pub const START_UP_NEEDS_A_FILE: &str =
    "Save the show first: lumap reopens the saved file when the computer starts.";

/// A consistent one-click update action on the welcome page, status bar and in Settings.
pub fn check_button(ui: &mut egui::Ui, check: &CheckUi, actions: &mut Actions, label: &str) {
    if check.checking && !check.enabled {
        ui.spinner();
        ui.label("Checking…").on_hover_text(&check.detail);
    } else if ui
        .add_enabled(check.enabled, egui::Button::new(label))
        .on_hover_text(&check.detail)
        .on_disabled_hover_text(&check.detail)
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
    let scroll_max_h = (vp.height() - 150.0).clamp(200.0, 720.0);
    let default_pos = egui::pos2(
        vp.left() + ((vp.width() - width) * 0.5).max(16.0),
        vp.top() + 24.0,
    );
    egui::Window::new("Settings")
        .frame(crate::theme::modal_frame())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_pos(default_pos)
        .default_width(width)
        .default_height(scroll_max_h + 72.0)
        .max_width(width)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("lumap-settings-scroll")
                .auto_shrink([false, true])
                .min_scrolled_height(scroll_max_h)
                .max_height(scroll_max_h)
                .show(ui, |ui| {
                    settings_body(ui, state, settings, actions, check);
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

/// How large the editor's text is: a choice of three, in the settings and on the start page.
pub(super) fn text_size(ui: &mut egui::Ui, settings: &Settings, actions: &mut Actions) {
    egui::ComboBox::from_label("Text size")
        .width(84.0)
        .selected_text(settings.text_size.label())
        .show_ui(ui, |ui| {
            for size in crate::settings::TextSize::ALL {
                if ui
                    .selectable_label(settings.text_size == size, size.label())
                    .clicked()
                {
                    actions.set_text_size = Some(size);
                }
            }
        });
}

#[allow(clippy::too_many_lines)]
fn settings_body(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
    check: &CheckUi,
) {
    crate::theme::section_header(ui, "Start");
    let mut show = !settings.skip_welcome;
    if ui
        .checkbox(&mut show, "Show the start page when lumap opens")
        .changed()
    {
        actions.start_page = Some(show);
    }

    start_with_the_computer(ui, state);

    crate::theme::section_header(ui, "Live shows");
    let mut allow_close = settings.allow_close_during_show;
    if ui
        .checkbox(&mut allow_close, "Allow closing while a show is running")
        .changed()
    {
        actions.allow_close_during_show = Some(allow_close);
    }
    ui.label(
        RichText::new("When off, lumap asks before closing during a live show.")
            .weak()
            .small(),
    );

    crate::theme::section_header(ui, "Reading");
    text_size(ui, settings, actions);
    let mut spacious = settings.comfortable;
    let mut still = settings.reduce_motion;
    ui.horizontal_wrapped(|ui| {
        ui.label("Row spacing");
        ui.selectable_value(&mut spacious, false, "Compact");
        ui.selectable_value(&mut spacious, true, "Comfortable");
    });
    ui.checkbox(&mut still, "Reduce motion").on_hover_text(
        "Pause moving library previews and interface transitions. Playback continues.",
    );
    if (spacious, still) != (settings.comfortable, settings.reduce_motion) {
        actions.appearance = Some((spacious, still));
    }
    ui.label(
        RichText::new("For lumap's own windows. The picture on the wall stays as it is.")
            .weak()
            .small(),
    );

    crate::theme::section_header(ui, "Light on the wall");
    let mut hold = !settings.full_white;
    if ui.checkbox(&mut hold, HOLD_WHITE).changed() {
        actions.full_white = Some(!hold);
    }
    ui.label(
        RichText::new(
            "A wall that is all white is shown at about 80 %, which is easier on the eyes. Untick \
             it for a big or bright room. Flashes are always held to three a second.",
        )
        .weak()
        .small(),
    );

    crate::theme::section_header(ui, "Video");
    ui.label(if state.ffmpeg_ok {
        format!(
            "ffmpeg found ({}): video plays.",
            state.ffmpeg_origin.describe()
        )
    } else {
        "ffmpeg not found: video cannot play. Install it, or point lumap at it below.".to_string()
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
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Browse ffmpeg path")
        });
        if browse.clicked() {
            actions.browse_ffmpeg = true;
        }
    });

    speakers_card::speakers_section(ui, state, settings, actions);

    crate::theme::section_header(ui, "Recording");
    super::steps::record::policy(ui, state, "Record shows through the camera");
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
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Browse recordings folder")
        });
        if browse.clicked() {
            actions.browse_recordings = true;
        }
    });
    ui.label(
        RichText::new("Empty: a recordings folder beside the show. Video with the show's music.")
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

    let mut prove = settings.prove_camera;
    if ui
        .checkbox(&mut prove, PROVE_CAMERA)
        .on_hover_text(
            "The projector shows large squares that swap for about 7 seconds, and the scan starts \
             when lumap has found them in the camera's picture. A camera that saw all of it and \
             has not moved is not checked again.",
        )
        .changed()
    {
        actions.prove_camera = Some(prove);
    }

    let mut set = settings.set_camera_for_scan;
    if ui
        .checkbox(&mut set, SET_CAMERA)
        .on_hover_text(
            "Before the stripes, lumap finds the focus and exposure that suit the wall and holds \
             them, which takes about 15 seconds. The camera gets its own settings back when the \
             scan ends. This works with webcams on Windows; other cameras choose for themselves.",
        )
        .changed()
    {
        actions.set_camera_for_scan = Some(set);
    }

    crate::theme::section_header(ui, "Keeping lumap current");
    let ctx = ui.ctx().clone();
    let show_mode = state.live_show_active || super::dialogs::help_topics::is_show_mode(&ctx);
    let outputs_open = super::dialogs::help_topics::has_open_outputs(&ctx);
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("lumap {}", env!("CARGO_PKG_VERSION")));
        ui.separator();
        super::dialogs::help_topics::external_url_button(
            ui,
            "Latest releases",
            crate::update::offer::RELEASES_PAGE,
            show_mode,
            outputs_open,
        );
        if let Some(running) = Version::running() {
            ui.separator();
            super::dialogs::help_topics::external_url_button(
                ui,
                "What's new in this version",
                &running.whats_new(),
                show_mode,
                outputs_open,
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        super::dialogs::help_topics::help_link_button(
            ui,
            "Documentation",
            "Documentation",
            super::dialogs::help_topics::DOCUMENTATION_TARGET,
            show_mode,
            outputs_open,
        );
        super::dialogs::help_topics::external_url_button(
            ui,
            "Newer docs online",
            &format!("{}docs.html", super::dialogs::help_topics::DOCS_SITE_ROOT),
            show_mode,
            outputs_open,
        );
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
                ui.selectable_value(&mut mode, Mode::Download, "Download automatically");
                ui.selectable_value(&mut mode, Mode::Off, "Off (manual only)");
            });
        if mode != state.update_mode {
            state.update_mode = mode;
            actions.update_mode = Some(mode);
        }
    });
    ui.add_space(2.0);
    check_button(ui, check, actions, "Check for updates");
    ui.label(
        RichText::new(&check.detail)
            .color(crate::theme::MUTED)
            .small(),
    );
    ui.add_space(6.0);
    egui::CollapsingHeader::new("Power & battery")
        .default_open(false)
        .show(ui, |ui| power_section(ui, settings, actions));
    ui.add_space(6.0);
    settings_claude::section(ui, state, settings, actions);
    if let Some(p) = &settings.update.pending {
        ui.add_space(6.0);
        ui.label(RichText::new(format!("lumap {} - update", p.version)).strong());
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
                    // Installing closes lumap: greyed out during a show or with a projector
                    // open, saying why. The updater refuses it then as well.
                    let install = match check.install_refused.as_deref() {
                        None => crate::theme::primary_button(ui, "Install and restart"),
                        Some(why) => ui
                            .add_enabled(false, egui::Button::new("Install and restart"))
                            .on_disabled_hover_text(why),
                    };
                    if install.clicked() {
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
            let page = Version::parse(&p.version).map_or_else(
                || crate::update::offer::RELEASES_PAGE.to_string(),
                Version::whats_new,
            );
            super::dialogs::help_topics::external_url_button(
                ui,
                "What's new",
                &page,
                show_mode,
                outputs_open,
            );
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
        let r = ui
            .add_enabled(
                view.saved && !view.busy,
                egui::Checkbox::new(&mut on, label.as_str()),
            )
            .on_disabled_hover_text(if view.busy {
                "Working on it: this takes a moment."
            } else {
                START_UP_NEEDS_A_FILE
            });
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
        ui.label(
            RichText::new(problem)
                .color(crate::theme::DANGER_FG)
                .small(),
        );
    }
}

/// What each power mode does, in plain words, under the Power mode choice.
#[must_use]
pub fn power_mode_note(mode: crate::settings::PowerMode) -> &'static str {
    use crate::settings::PowerMode;
    match mode {
        PowerMode::Auto => {
            "Saves power by itself when Windows Energy Saver is on or a battery runs low: the \
             options below take effect only then."
        }
        PowerMode::AlwaysOn => {
            "Always saves power, even plugged in: the options below are always in effect."
        }
        PowerMode::Off => {
            "Never saves power: full speed and full controller light, even on a low battery."
        }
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
                ui.selectable_value(&mut mode, candidate, candidate.label())
                    .on_hover_text(power_mode_note(candidate));
            }
        })
        .response
        .on_hover_text("When lumap saves power: the choices below say what it does then");
    p.mode = mode;
    ui.label(RichText::new(power_mode_note(mode)).weak().small());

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
