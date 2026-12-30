//! Unified assistant pill (`"Claude is working here"`) with Pause/Resume, End, and the list of
//! connected MCP assistants with what each may do and a Revoke button.
//!
//! Designed so both the editor shell and Show Mode can mount the exact same pill.

use super::activity::LabUiState;
use eframe::egui::{self, RichText, Stroke};
use lumap_control::web::RemoteServer;
use std::time::{Duration, Instant};

/// Action requested by clicking a control inside the assistant pill popover.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PillAction {
    /// No control clicked this frame.
    #[default]
    None,
    /// Toggle pause on both lab automation and MCP mutations.
    TogglePause,
    /// End the active assistant session: pause mutations and stop running lab tasks.
    End,
    /// Revoke the given connected MCP assistant's key immediately.
    RevokeAssistant(String),
}

/// Display name used in the unified assistant pill (`"Claude"` by default).
#[must_use]
pub fn assistant_name(lab: &LabUiState) -> &str {
    match lab.client_name.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() && !name.eq_ignore_ascii_case("lab") => name,
        _ => "Claude",
    }
}

/// Unified pill label: `"Claude is working here"`, `"Claude is paused"`, or `"Claude"`.
#[must_use]
pub fn pill_text(lab: &LabUiState, mcp_paused: bool, now: Instant) -> String {
    let who = assistant_name(lab);
    if lab.paused || mcp_paused {
        format!("{who} is paused")
    } else if lab.is_working(now) {
        format!("{who} is working here")
    } else {
        who.to_string()
    }
}

/// Stops any running lab batch/long task and pauses future mutations until resumed.
pub fn end_lab(lab: &mut LabUiState) {
    lab.paused = true;
    lab.stop_requested = true;
    lab.upcoming = None;
    lab.popover_open = false;
}

/// Applies a [`PillAction`] to `lab` and an optional running [`RemoteServer`].
pub fn apply_action(action: &PillAction, lab: &mut LabUiState, remote: Option<&RemoteServer>) {
    match action {
        PillAction::None => {}
        PillAction::TogglePause => {
            let currently_paused = lab.paused || remote.is_some_and(RemoteServer::mcp_paused);
            let next = !currently_paused;
            lab.paused = next;
            if let Some(server) = remote {
                server.set_mcp_paused(next);
            }
        }
        PillAction::End => {
            end_lab(lab);
            if let Some(server) = remote {
                server.set_mcp_paused(true);
            }
        }
        PillAction::RevokeAssistant(id) => {
            if let Some(server) = remote {
                if let Err(err) = server.revoke_mcp_assistant(id) {
                    log::warn!("failed to revoke MCP assistant {id}: {err}");
                }
            }
        }
    }
}

/// Computes a stable minimum pill width covering idle, working, and paused labels.
fn stable_pill_width(ui: &egui::Ui, who: &str) -> f32 {
    let samples = [
        who.to_owned(),
        format!("● {who} is working here"),
        format!("{who} is paused"),
    ];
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

/// Renders the unified assistant pill and popover (reachable in Show Mode too).
/// Callers apply the returned [`PillAction`] (or pass directly to [`apply_action`]).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn pill_and_popover(
    ui: &mut egui::Ui,
    lab: &mut LabUiState,
    remote: Option<&RemoteServer>,
    now: Instant,
) -> PillAction {
    let assistants = remote.map(RemoteServer::mcp_assistants).unwrap_or_default();
    let mcp_paused = remote.is_some_and(RemoteServer::mcp_paused);
    if !lab.active && assistants.is_empty() {
        return PillAction::None;
    }
    let working = lab.is_working(now);
    let paused = lab.paused || mcp_paused;
    if working {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
    let label = pill_text(lab, mcp_paused, now);
    let button_text = if working && !paused {
        format!("● {label}")
    } else {
        label.clone()
    };
    let tone = if paused {
        crate::theme::LIVE
    } else {
        crate::theme::SIGNAL
    };
    let fill = tone.linear_multiply(if working && !paused { 0.24 } else { 0.14 });
    let min_w = stable_pill_width(ui, assistant_name(lab));
    let btn = egui::Button::new(RichText::new(button_text).small().strong().color(tone))
        .fill(fill)
        .stroke(Stroke::new(1.0, tone))
        .min_size(egui::vec2(min_w, 0.0));
    let resp = ui
        .add(btn)
        .on_hover_text("Assistant activity. Click to pause, end, or revoke access.");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let btn_rect = resp.rect;
    if resp.clicked() {
        lab.popover_open = !lab.popover_open;
    }
    if !lab.popover_open {
        return PillAction::None;
    }

    let mut action = PillAction::None;
    let ctx = ui.ctx().clone();
    let max_w = (ctx.content_rect().width() - 32.0).clamp(280.0, 440.0);
    let pos = egui::pos2(
        (btn_rect.right() - max_w).max(16.0),
        btn_rect.bottom() + 6.0,
    );
    egui::Area::new(egui::Id::unique("lumap-assistant-pill-popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            crate::theme::modal_frame().show(ui, |ui| {
                ui.set_width(max_w);
                ui.horizontal(|ui| {
                    ui.heading(pill_text(lab, mcp_paused, now));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close").clicked() {
                            lab.popover_open = false;
                        }
                        if crate::theme::danger_button(ui, "End").clicked() {
                            action = PillAction::End;
                        }
                        let pause_lbl = if paused { "Resume" } else { "Pause" };
                        if paused {
                            if crate::theme::primary_button(ui, pause_lbl).clicked() {
                                action = PillAction::TogglePause;
                            }
                        } else if ui.button(pause_lbl).clicked() {
                            action = PillAction::TogglePause;
                        }
                    });
                });
                if paused {
                    ui.label(
                        RichText::new("Paused: assistant can look, but not change anything.")
                            .small()
                            .color(crate::theme::LIVE),
                    );
                }
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new("Connected assistants").strong().small());
                if assistants.is_empty() {
                    ui.label(
                        RichText::new("No MCP assistants connected right now.")
                            .weak()
                            .small(),
                    );
                } else {
                    for assistant in &assistants {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&assistant.client).strong().small());
                                ui.label(RichText::new(assistant.may_do).weak().small());
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let btn = crate::theme::danger_button(ui, "Revoke");
                                    let a11y = format!(
                                        "Revoke {} ({})",
                                        assistant.client,
                                        assistant.profile.as_str()
                                    );
                                    if crate::theme::named(btn, &a11y).clicked() {
                                        action = PillAction::RevokeAssistant(assistant.id.clone());
                                    }
                                },
                            );
                        });
                    }
                }
            });
        });
    action
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pill_text_uses_consistent_claude_is_working_here_copy() {
        let now = Instant::now();
        let mut lab = LabUiState {
            active: true,
            busy: true,
            ..LabUiState::default()
        };
        assert_eq!(pill_text(&lab, false, now), "Claude is working here");
        assert_eq!(pill_text(&lab, true, now), "Claude is paused");

        lab.paused = true;
        assert_eq!(pill_text(&lab, false, now), "Claude is paused");

        lab.paused = false;
        lab.busy = false;
        assert_eq!(pill_text(&lab, false, now), "Claude");
    }

    #[test]
    fn apply_action_pauses_ends_and_revokes() {
        let server = RemoteServer::bind(0).unwrap();
        let mut lab = LabUiState {
            active: true,
            busy: true,
            popover_open: true,
            ..LabUiState::default()
        };

        apply_action(&PillAction::TogglePause, &mut lab, Some(&server));
        assert!(lab.paused && server.mcp_paused());

        apply_action(&PillAction::TogglePause, &mut lab, Some(&server));
        assert!(!lab.paused && !server.mcp_paused());

        // When only MCP is paused and lab is not, TogglePause must resume both.
        server.set_mcp_paused(true);
        assert!(!lab.paused && server.mcp_paused());
        apply_action(&PillAction::TogglePause, &mut lab, Some(&server));
        assert!(!lab.paused && !server.mcp_paused());

        apply_action(&PillAction::End, &mut lab, Some(&server));
        assert!(lab.paused && lab.stop_requested && !lab.popover_open && server.mcp_paused());
    }
}
