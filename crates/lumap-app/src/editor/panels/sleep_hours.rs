//! One-shot *When do you sleep?* modal opened the first time *Keep the room running* is turned on.
//!
//! Shown on the laptop only, never on the projector. Every field carries an accessible name.

use super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::last_light::ClockTime;
use lumap_session::sleep_hours::{self, SleepHours};

/// Heading of the one-shot sleep-hours question.
pub const TITLE: &str = "When do you sleep?";
/// Button that saves the chosen sleep hours across wind-down, quiet hours, and Last Light.
pub const SAVE: &str = "Save sleep hours";
/// Button that closes the question without changing any setting.
pub const LATER: &str = "Not now";

/// Editable draft state for the *When do you sleep?* modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SleepHoursDialog {
    /// Sleep start hour (`0..=23`).
    pub from_hour: u8,
    /// Sleep start minute (`0..=59`).
    pub from_minute: u8,
    /// Wake hour (`0..=23`).
    pub to_hour: u8,
    /// Wake minute (`0..=59`).
    pub to_minute: u8,
    /// Minutes of stillness before auto-sleep (`0` leaves it unchanged).
    pub sleep_after_minutes: u32,
}

impl Default for SleepHoursDialog {
    fn default() -> Self {
        let d = SleepHours::default();
        Self {
            from_hour: d.from.hour,
            from_minute: d.from.minute,
            to_hour: d.to.hour,
            to_minute: d.to.minute,
            sleep_after_minutes: d.sleep_after_minutes,
        }
    }
}

impl SleepHoursDialog {
    fn answer(&self) -> SleepHours {
        SleepHours {
            from: ClockTime::new(self.from_hour, self.from_minute),
            to: ClockTime::new(self.to_hour, self.to_minute),
            sleep_after_minutes: self.sleep_after_minutes,
        }
    }
}

/// Renders the *When do you sleep?* modal while `ask` is `Some`.
pub fn sheet(ctx: &egui::Context, editor: &mut Editor, ask: &mut Option<SleepHoursDialog>) {
    let Some(dialog) = ask.as_mut() else {
        return;
    };
    let vp = ctx.content_rect();
    let max_w = (vp.width() - 48.0).clamp(280.0, 440.0);
    let max_scroll_h = (vp.height() - 180.0).clamp(120.0, 360.0);
    let mut save = false;
    let mut dismiss = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-when-do-you-sleep"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(TITLE);
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("lumap-sleep-hours-scroll")
                .auto_shrink([false, true])
                .max_height(max_scroll_h)
                .show(ui, |ui| {
                    ui.label(
                        "One answer sets wind-down, quiet hours, and Last Light bedtime together. \
                         Earlier times already turned on stay as they are.",
                    );
                    ui.add_space(8.0);
                    time_row(
                        ui,
                        "Sleep from",
                        "Sleep start hour",
                        "Sleep start minute",
                        &mut dialog.from_hour,
                        &mut dialog.from_minute,
                    );
                    ui.add_space(4.0);
                    time_row(
                        ui,
                        "Wake at",
                        "Wake hour",
                        "Wake minute",
                        &mut dialog.to_hour,
                        &mut dialog.to_minute,
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let lbl = ui.label("Sleep after no movement");
                        let drag = egui::DragValue::new(&mut dialog.sleep_after_minutes)
                            .range(0..=240)
                            .suffix(" min");
                        ui.add(drag).labelled_by(lbl.id);
                    });
                    let ans = dialog.answer();
                    if let Some(note) = sleep_hours::rounding_note(ans.from, ans.to) {
                        ui.add_space(4.0);
                        ui.label(RichText::new(note).small().weak());
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Last Light keeps its own wake time (never made brighter by itself).",
                        )
                        .small()
                        .weak(),
                    );
                });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::primary_button(ui, SAVE).clicked() {
                    save = true;
                }
                if ui.button(LATER).clicked() {
                    dismiss = true;
                }
            });
        });
    if save {
        let answer = dialog.answer();
        sleep_hours::apply(editor, answer);
        *ask = None;
    } else if dismiss || modal.should_close() {
        sleep_hours::dismiss(editor);
        *ask = None;
    }
}

fn time_row(
    ui: &mut egui::Ui,
    caption: &str,
    hour_name: &str,
    minute_name: &str,
    hour: &mut u8,
    minute: &mut u8,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(caption);
        let hr = ui.add(
            egui::DragValue::new(hour)
                .range(0..=23)
                .custom_formatter(|v, _| format!("{:02}", v.round())),
        );
        hr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, hour_name));
        ui.label(":");
        let mn = ui.add(
            egui::DragValue::new(minute)
                .range(0..=59)
                .custom_formatter(|v, _| format!("{:02}", v.round())),
        );
        mn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, minute_name));
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;
    use lumap_core::last_light::{Bedtime, LastLightConfig};
    use lumap_core::project::demo_project;

    fn run_modal(
        editor: Editor,
        ask: Option<SleepHoursDialog>,
    ) -> Harness<'static, (Editor, Option<SleepHoursDialog>)> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(683.0, 384.0))
            .build_ui_state(
                |ui, (editor, ask): &mut (Editor, Option<SleepHoursDialog>)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let ctx = ui.ctx().clone();
                    sheet(&ctx, editor, ask);
                },
                (editor, ask),
            );
        h.run_steps(3);
        h
    }

    #[test]
    fn answering_the_question_sets_all_three_and_fits_small_laptop() {
        let mut h = run_modal(
            Editor::new(demo_project(), None),
            Some(SleepHoursDialog::default()),
        );
        let r = h.get_by_label(SAVE).rect();
        assert!(
            r.max.x <= 683.5 && r.max.y <= 384.5,
            "Save button clipped: {r:?}"
        );
        h.get_by_label(SAVE).click();
        h.run_steps(3);
        let (editor, ask) = h.state();
        assert!(ask.is_none());
        assert!(sleep_hours::was_asked(&editor.project));
        assert!(editor.project.night_mode.schedule_enabled);
        assert_eq!(editor.project.night_mode.start_hour, 23);
        assert_eq!(editor.project.night_mode.end_hour, 7);
        assert_eq!(
            editor.project.night_mode.sleep_after_minutes,
            sleep_hours::DEFAULT_STILLNESS_MINUTES
        );
        assert_eq!(editor.quiet_hours().from, ClockTime::new(23, 0));
        assert_eq!(editor.quiet_hours().to, ClockTime::new(7, 0));
        let last = LastLightConfig::from_project_extra(&editor.project);
        assert_eq!(last.bedtime, Bedtime::Clock(ClockTime::new(23, 0)));
        assert_eq!(last.wake_me, None);
    }

    #[test]
    fn answering_23_keeps_an_earlier_21_schedule() {
        let mut editor = Editor::new(demo_project(), None);
        editor.edit_night_mode("Early schedule", |n| {
            n.schedule_enabled = true;
            n.start_hour = 21;
            n.end_hour = 7;
        });
        let mut h = run_modal(editor, Some(SleepHoursDialog::default()));
        h.get_by_label(SAVE).click();
        h.run_steps(3);
        let (editor, ask) = h.state();
        assert!(ask.is_none());
        assert_eq!(editor.project.night_mode.start_hour, 21);
        assert_eq!(editor.project.night_mode.end_hour, 7);
    }

    #[test]
    fn closing_the_question_leaves_everything_unchanged_and_does_not_reopen() {
        let editor = Editor::new(demo_project(), None);
        let before_night = editor.project.night_mode.clone();
        let before_last = LastLightConfig::from_project_extra(&editor.project);
        let mut h = run_modal(editor, Some(SleepHoursDialog::default()));
        h.get_by_label(LATER).click();
        h.run_steps(3);
        let (editor, ask) = h.state();
        assert!(ask.is_none());
        assert!(sleep_hours::was_asked(&editor.project));
        assert_eq!(editor.project.night_mode, before_night);
        assert_eq!(
            LastLightConfig::from_project_extra(&editor.project),
            before_last
        );
    }
}
