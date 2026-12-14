//! The Show step's recording card: start and stop the film of the show, "record every show",
//! and how the last recording went.

use super::super::super::record::{Ask, Blocked, Phase, View};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};

/// Free disk space for a person: `1.4 GB`, `350 MB`.
pub fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

/// What the card says under its button while nothing is recording and nothing has been.
const WHAT: &str = "Films the wall through the camera into a video file beside the show. \
                    The show's music is added when it stops.";

/// The card, in the Show step's left panel.
#[allow(clippy::too_many_lines)]
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    let view: View = state.record.clone();
    let view = &view;
    let key = ui.make_persistent_id("lumap-record-card-open");
    let mut details_open =
        view.active() || ui.data_mut(|d| d.get_temp::<bool>(key).unwrap_or(true));
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Recording")
                .family(crate::theme::strong_family())
                .color(crate::theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let toggle = ui
                .small_button(if details_open { "v" } else { ">" })
                .on_hover_text(if details_open {
                    "Collapse recording details"
                } else {
                    "Expand recording details"
                });
            toggle.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Toggle recording details")
            });
            if toggle.clicked() {
                details_open = !details_open;
                ui.data_mut(|d| d.insert_temp(key, details_open));
            }
            if let Some(pill) = view.pill() {
                crate::theme::pill(ui, &pill, true);
            }
        });
    });
    ui.horizontal_wrapped(|ui| match view.phase {
        Phase::Off => {
            let button = ui
                .add_enabled(view.blocked.is_none(), egui::Button::new("Record the show"))
                .on_hover_text("Films the wall through the camera (R)")
                .on_disabled_hover_text(
                    view.blocked
                        .map_or("Recording cannot start right now.", Blocked::text),
                );
            if button.clicked() {
                editor.record_ask = Some(Ask::Start);
            }
        }
        Phase::Waiting | Phase::Recording => {
            if crate::theme::danger_button(ui, "Stop recording")
                .on_hover_text("Finishes the video file (R)")
                .clicked()
            {
                editor.record_ask = Some(Ask::Stop);
            }
        }
        Phase::Finishing => {
            ui.spinner();
            ui.add_enabled(false, egui::Button::new("Finishing the recording"))
                .on_disabled_hover_text(
                    "The video file is being finished. Recording can start again in a moment.",
                );
        }
    });
    if !details_open {
        return;
    }
    if let Some(free) = view.low_space {
        ui.colored_label(
            crate::theme::LIVE,
            format!(
                "The disk is filling up: {} left. The recording stops before it is full.",
                megabytes(free)
            ),
        );
    }
    let mut every = view.every_show;
    if ui
        .checkbox(&mut every, "Record every show")
        .on_hover_text("Starts when the show goes live and stops when it ends")
        .changed()
    {
        state.record_every = Some(every);
    }
    if view.active() {
        if view.phase == Phase::Waiting {
            ui.label(
                RichText::new(format!(
                    "{}; recording starts automatically when a picture arrives.",
                    crate::editor::lab::warm::WAKE_PHONE
                ))
                .color(crate::theme::SIGNAL)
                .small(),
            );
        }
        if let Some(name) = view.file.as_ref().and_then(|f| f.file_name()) {
            ui.label(RichText::new(name.to_string_lossy()).weak().small());
        }
        return;
    }
    if let Some(why) = view.blocked {
        ui.label(RichText::new(why.text()).weak().small());
    }
    let Some(last) = &view.last else {
        ui.label(RichText::new(WHAT).weak().small());
        return;
    };
    if last.files.iter().any(|f| state.cut.deleted.contains(f)) {
        ui.label(RichText::new("The last take was deleted.").weak().small());
        return;
    }
    let line = ui.add(
        egui::Label::new(RichText::new(last.summary()).weak().small()).sense(egui::Sense::click()),
    );
    if let Some(file) = last.files.last() {
        let show = super::super::super::record::files::clean_name(&editor.project.name);
        line.context_menu(|ui| {
            super::music_menus::take(ui, actions, file, &show, &mut state.cut.delete);
        });
    }
    if let Some(folder) = last.files.last().and_then(|f| f.parent()) {
        let folder = folder.display().to_string();
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Open recordings folder")
                .on_hover_text(&folder)
                .clicked()
            {
                actions.open_folder = Some(std::path::PathBuf::from(&folder));
            }
            if ui
                .small_button("Copy recordings folder")
                .on_hover_text(&folder)
                .clicked()
            {
                ui.ctx().copy_text(folder.clone());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::megabytes;

    #[test]
    fn disk_space_reads_in_megabytes_then_gigabytes() {
        assert_eq!(megabytes(350 * 1024 * 1024), "350 MB");
        assert_eq!(megabytes(1024 * 1024 * 1024 * 3 / 2), "1.5 GB");
        assert_eq!(megabytes(0), "0 MB");
    }
}
