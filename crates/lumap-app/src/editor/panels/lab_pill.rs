//! Top-bar Lab status pill (`Lab` / `Lab working` / `Lab paused`) and its activity popover
//! with Pause / Resume control and recent history.

use super::PanelState;
use eframe::egui::{self, RichText, Stroke};
use std::time::{Duration, Instant};

/// Computes a stable minimum pill width covering `samples`.
pub(crate) fn stable_pill_width_for(ui: &egui::Ui, samples: &[String]) -> f32 {
    let text_w = samples
        .iter()
        .map(|s| {
            egui::WidgetText::from(RichText::new(s).small().strong())
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Small,
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    text_w + 2.0 * ui.spacing().button_padding.x
}

/// Computes a stable minimum pill width covering idle, working, and paused labels.
fn stable_pill_width(ui: &egui::Ui, who: &str) -> f32 {
    let samples = [
        who.to_owned(),
        format!("● {who} working"),
        format!("{who} paused"),
    ];
    stable_pill_width_for(ui, &samples)
}

/// Renders the top-bar Lab pill (using `SIGNAL` tone) and, when clicked open, the activity
/// popover with Pause/Resume and the last 50 recorded lab entries.
#[allow(clippy::too_many_lines)]
pub fn pill_and_popover(ui: &mut egui::Ui, state: &mut PanelState, now: Instant) {
    if !state.lab.active {
        return;
    }
    let working = state.lab.is_working(now);
    let paused = state.lab.paused;
    if working {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
    let label = state.lab.pill_label(now);
    let text = if working && !paused {
        format!("● {label}")
    } else {
        label.clone()
    };
    let fill = if paused {
        crate::theme::LIVE.linear_multiply(0.18)
    } else if working {
        crate::theme::SIGNAL.linear_multiply(0.24)
    } else {
        crate::theme::SIGNAL.linear_multiply(0.12)
    };
    let stroke_color = if paused {
        crate::theme::LIVE
    } else {
        crate::theme::SIGNAL
    };
    let min_w = stable_pill_width(ui, state.lab.display_name());
    let btn = egui::Button::new(RichText::new(text).small().strong().color(if paused {
        crate::theme::LIVE
    } else {
        crate::theme::SIGNAL
    }))
    .fill(fill)
    .stroke(Stroke::new(1.0, stroke_color))
    .min_size(egui::vec2(min_w, 0.0));

    let resp = ui
        .add(btn)
        .on_hover_text("Automation status & history. Click to view or pause/resume the lab.");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let btn_rect = resp.rect;
    if resp.clicked() {
        state.lab.popover_open = !state.lab.popover_open;
    }

    if !state.lab.popover_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let max_w = (ctx.content_rect().width() - 32.0).clamp(260.0, 420.0);
    let pos = egui::pos2(
        (btn_rect.right() - max_w).max(16.0),
        btn_rect.bottom() + 6.0,
    );
    let area = egui::Area::new(egui::Id::unique("lumap-lab-popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            crate::theme::modal_frame().show(ui, |ui| {
                ui.set_width(max_w);
                ui.horizontal(|ui| {
                    ui.heading(format!("{} activity", state.lab.display_name()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close").clicked() {
                            state.lab.popover_open = false;
                        }
                        if state.lab.paused {
                            if crate::theme::primary_button(ui, "Resume").clicked() {
                                state.lab.paused = false;
                            }
                        } else if crate::theme::danger_button(ui, "Pause the lab").clicked() {
                            state.lab.paused = true;
                        }
                    });
                });
                if state.lab.paused {
                    ui.label(
                        RichText::new("Paused: Claude can look, but not change anything.")
                            .small()
                            .color(crate::theme::LIVE),
                    );
                }
                if let Some(upcoming) = &state.lab.upcoming {
                    ui.label(
                        RichText::new(upcoming)
                            .small()
                            .strong()
                            .color(crate::theme::SIGNAL),
                    );
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Pace").weak().small());
                    for pace in [
                        lumap_control::lab::Pace::Instant,
                        lumap_control::lab::Pace::Watch,
                        lumap_control::lab::Pace::Slow,
                    ] {
                        if crate::theme::choice(ui, state.lab.pace == pace, pace.label()).clicked()
                        {
                            state.lab.pace = pace;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                if state.lab.entries.is_empty() {
                    ui.label(
                        RichText::new("No lab activity recorded yet.")
                            .weak()
                            .small(),
                    );
                } else {
                    let max_h = (ctx.content_rect().height() - 160.0).clamp(120.0, 320.0);
                    egui::ScrollArea::vertical()
                        .id_salt("lumap-lab-activity-scroll")
                        .max_height(max_h)
                        .show(ui, |ui| {
                            for entry in state.lab.entries.iter().rev() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(&entry.time).monospace().weak().small());
                                    ui.label(
                                        RichText::new(format!("{}:", entry.who))
                                            .strong()
                                            .small()
                                            .color(crate::theme::SIGNAL),
                                    );
                                    ui.label(RichText::new(&entry.summary).small());
                                    if !entry.ok {
                                        let err = entry.error.as_deref().unwrap_or("failed");
                                        ui.label(
                                            RichText::new(format!("({err})"))
                                                .small()
                                                .color(crate::theme::LIVE),
                                        );
                                    }
                                });
                            }
                        });
                }
            });
        });
    let _ = area;
}
