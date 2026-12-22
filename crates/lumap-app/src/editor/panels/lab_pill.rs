//! Top-bar Lab status pill (`Lab` / `Lab working` / `Lab paused`) and its activity popover
//! with Pause / Resume control and recent history.

use super::steps::companion_connect::profile_name;
use super::PanelState;
use crate::editor::lab::activity::LabUiState;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use eframe::egui::{self, RichText, Stroke};
use std::time::{Duration, Instant};

/// What Pause leaves alone, and how to stop that.
pub const PHONES_GO_ON: &str =
    "Phones and their links are not paused. To stop them, press Stop remote on the Phone remote \
     card (Perform, Control), or Remove beside a phone there.";

/// The pill in a line of its own at the top, for the screens without a top bar: home and first
/// light. Nothing while no program has worked here.
pub fn strip(ui: &mut egui::Ui, state: &mut PanelState, now: Instant) {
    if !state.lab.shown() {
        return;
    }
    egui::Panel::top("lumap-lab-strip")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_and_popover(ui, state, now);
                });
            });
        });
}

/// Renders the top-bar Lab pill (using `SIGNAL` tone) and, when clicked open, the activity
/// popover with Pause/Resume and the last 50 recorded lab entries.
#[allow(clippy::too_many_lines)]
pub fn pill_and_popover(ui: &mut egui::Ui, state: &mut PanelState, now: Instant) {
    if !state.lab.shown() {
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
    let btn = egui::Button::new(RichText::new(text).small().strong().color(if paused {
        crate::theme::LIVE
    } else {
        crate::theme::SIGNAL
    }))
    .fill(fill)
    .stroke(Stroke::new(1.0, stroke_color));

    let resp = ui.add(btn).on_hover_text(format!(
        "A program works here: the lab, an AI app over MCP or the Co-Pilot. Click to see what it \
         did, or to pause it. {PHONES_GO_ON}"
    ));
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
                            // Only a person at this computer lets the programs go on.
                            if crate::theme::primary_button(ui, "Resume").clicked()
                                && !refuse_all_but_a_person(ui.ctx())
                            {
                                state.lab.paused = false;
                            }
                        } else if crate::theme::danger_button(ui, "Pause the lab").clicked() {
                            state.lab.paused = true;
                        }
                    });
                });
                if state.lab.paused {
                    ui.label(
                        RichText::new(
                            "Paused: programs, AI apps and the Co-Pilot can read the show, but \
                             not change it, use the wall or take a photo. What waited was dropped.",
                        )
                        .small()
                        .color(crate::theme::LIVE),
                    );
                    if let Some(why) = state.lab.paused_why {
                        ui.label(RichText::new(why).small().color(crate::theme::LIVE));
                    }
                    ui.label(RichText::new(PHONES_GO_ON).weak().small());
                }
                ai_keys(ui, &mut state.lab, false);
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

/// The keys AI apps come in with over MCP, each with what it lets them do, when it was last used
/// and a button that ends it: `all` of them, or only those in use.
pub fn ai_keys(ui: &mut egui::Ui, lab: &mut LabUiState, all: bool) {
    for seen in lab.mcp.iter().filter(|m| all || m.used.is_some()) {
        let name = profile_name(seen.profile);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{name}: {}", last_used(seen.used))).small());
            let button = ui.small_button("Revoke key").on_hover_text(
                "Whoever has this key is refused from now on, and a new one is made.",
            );
            if crate::theme::named(button, &format!("Revoke key for {name}")).clicked() {
                lab.revoke = Some(seen.profile);
            }
        });
    }
}

/// When an AI app last used a key, in words.
fn last_used(used: Option<Instant>) -> String {
    match used.map(|at| at.elapsed().as_secs() / 60) {
        None => "no AI app has used this key since the server was turned on".into(),
        Some(0) => "an AI app used this key just now".into(),
        Some(minutes) => format!("an AI app used this key {minutes} min ago"),
    }
}
