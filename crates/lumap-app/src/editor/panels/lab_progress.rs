//! Floating Lab long-task progress card (with `"Stop"`), and the note that the camera is kept
//! open (with `"Let it go"`) or turned off (with its switch), rendered above corner toasts and
//! never in Show Mode.

use super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use std::time::{Duration, Instant};

/// Draws active long-task progress cards and camera hold/busy pills above corner toasts.
pub fn overlay(ctx: &egui::Context, state: &mut PanelState, actions: &mut Actions, now: Instant) {
    let progress = state.lab.progress.clone();
    // The list under the mark "Camera off" has the switch too: one of them is enough.
    let off = state.camera_busy && !state.camera_use.open;
    let hold_left = state
        .camera_hold
        .and_then(|until| until.checked_duration_since(now));
    if progress.is_none() && !off && hold_left.is_none() {
        return;
    }

    let max_w = (ctx.content_rect().width() - 32.0).clamp(220.0, 420.0);
    egui::Area::new(egui::Id::unique("lumap-lab-progress"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -108.0))
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            if let Some(p) = &progress {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(crate::theme::SIGNAL));
                        ui.label(RichText::new(&p.title).strong().color(crate::theme::SIGNAL));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::danger_button(ui, "Stop").clicked() {
                                state.lab.stop_requested = true;
                            }
                        });
                    });
                    let detail = match p.eta_seconds {
                        Some(secs) => format!("{} · ~{secs} s left", p.step_label),
                        None => p.step_label.clone(),
                    };
                    ui.label(RichText::new(detail).weak().small());
                });
                ui.add_space(6.0);
            }
            if off {
                crate::theme::toast_frame(true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::pill_tone(
                            ui,
                            "The camera is off",
                            crate::theme::PillTone::Warning,
                        );
                        ui.label(
                            RichText::new("lumap uses no camera until you turn it on again.")
                                .weak()
                                .small(),
                        );
                        super::camera_pill::switch(ui, true, actions);
                    });
                });
            } else if let Some(rem) = hold_left {
                let mins = (rem.as_secs_f64() / 60.0).ceil().max(1.0) as u64;
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::pill_tone(
                            ui,
                            &format!("Camera kept open · {mins} min"),
                            crate::theme::PillTone::Signal,
                        );
                        if ui.small_button("Let it go").clicked() {
                            actions.camera_release_hold = true;
                        }
                    });
                });
            }
        });
    if progress.is_some() || hold_left.is_some() {
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
