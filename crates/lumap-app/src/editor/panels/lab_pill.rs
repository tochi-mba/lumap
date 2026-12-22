//! The pill for other programs at work here (`Claude` / `Claude is working here` / `Claude
//! paused`), in the top bar and on a live show's lock bar, and its popover with Pause / Resume
//! and recent history.

use super::super::lab::plugin::refuse_the_lab;
use super::super::Editor;
use super::PanelState;
use eframe::egui::{self, RichText, Stroke};
use std::time::{Duration, Instant};

/// Stops every other program within one step; they can still look.
pub const PAUSE: &str = "Pause other programs";

/// Renders the pill (using `SIGNAL` tone) and, when clicked open, the activity
/// popover with Pause/Resume and the last 50 recorded lab entries.
#[allow(clippy::too_many_lines)]
pub fn pill_and_popover(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    now: Instant,
) {
    let paused = editor.outside_paused();
    if !state.lab.seen() && !paused {
        return;
    }
    let working = state.lab.is_working(now);
    if working {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
    let label = state.lab.pill_label(now, paused);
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
    let btn = egui::Button::new(RichText::new(text).small().strong().color(if paused {
        crate::theme::LIVE
    } else {
        crate::theme::SIGNAL
    }))
    .fill(fill)
    .stroke(Stroke::new(1.0, stroke_color));

    let resp = ui.add(btn).on_hover_text(
        "What other programs did here. Click to see it, pause them or let them go on.",
    );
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
                        if paused {
                            // Only a person lets them go on.
                            if crate::theme::primary_button(ui, "Resume").clicked()
                                && !refuse_the_lab(ui.ctx())
                            {
                                editor.pause_outside(false);
                            }
                        } else if crate::theme::danger_button(ui, PAUSE)
                            .on_hover_text(
                                "Stops the lab and any AI connected over the network before \
                                 their next step. They can still look.",
                            )
                            .clicked()
                        {
                            editor.pause_outside(true);
                        }
                    });
                });
                if paused {
                    ui.label(
                        RichText::new("Paused: other programs can look, but not change anything.")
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
                    ui.label(RichText::new("Nothing was asked for yet.").weak().small());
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
