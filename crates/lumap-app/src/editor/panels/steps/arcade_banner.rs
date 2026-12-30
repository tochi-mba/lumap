//! The Active Play banner over the canvas while the built-in game has the wall: score and
//! wave, Launch, Pause or Resume, Restart, Mute game sounds and End the game. Going to the Design
//! workspace (the map tools) pauses the game, so a click on the canvas there is never quietly
//! taken by it.

use super::super::super::Editor;
use super::super::shell::Workspace;
use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_core::arcade::GameKind;
use lumap_core::game_restart_hold::{
    decide_escape_in_game_night, NightExitDecision, RestartHoldState, END_NIGHT_LABEL,
    HOLD_TO_RESTART_LABEL, KEEP_PLAYING_LABEL,
};

/// Launches the waiting ball.
pub const LAUNCH: &str = "Launch";
/// Starts the game with those who are in, while the wall asks who plays.
pub const START: &str = "Start the game";
/// Holds the game still.
pub const PAUSE: &str = "Pause game";
/// Lets a paused game go on.
pub const RESUME: &str = "Resume game";
/// Starts again at Wave 1.
pub const RESTART: &str = "Restart";
/// Switches the game's sound effects off and on.
pub const MUTE_SFX: &str = "Mute game sounds";
/// Ends the game and gives the wall back.
pub const EXIT: &str = "End the game";
/// The pill shown while the game is paused.
pub const PAUSED_PILL: &str = "Game paused";

/// The pill shown while the game waits for the players whose controllers (`name`) went away.
#[must_use]
pub fn waiting_pill(name: &str) -> String {
    format!("Waiting for {name}")
}

/// The button that plays on without them.
#[must_use]
pub fn play_without_label(name: &str) -> String {
    format!("Play without {name}")
}

/// What to do about it; `place` is which player of the game the first of them is.
#[must_use]
pub fn waiting_hint(name: &str, place: u8) -> String {
    let or = if place == 1 {
        "press Space to play on with the keys".to_string()
    } else {
        format!("hold Cross (A) on another controller to play without {name}")
    };
    format!("Switch {name} on and the game goes on by itself, or {or}")
}

/// What to do while waiting for a quiet phone.
#[must_use]
pub fn waiting_phone_hint(name: &str) -> String {
    format!(
        "Unlock {name} or reconnect to the Wi-Fi and the game goes on by itself, or press \
         Play without {name}"
    )
}

/// Draws the banner's game part inside the wall mode bar, for workspace `ws`.
pub fn show(ui: &mut egui::Ui, editor: &mut Editor, ws: Workspace) {
    pause_on_entering_design(ui, editor, ws);
    let paused = editor.builtin_game_paused();
    crate::theme::pill_tone(ui, editor.builtin_game_title(), PillTone::Signal);
    let away = editor.waiting_for_players().cloned();
    if let Some(away) = &away {
        crate::theme::pill_tone(ui, &waiting_pill(&away.name), PillTone::Warning);
    } else if paused {
        let pill = editor.game_paused_by().map_or_else(
            || PAUSED_PILL.to_string(),
            |who| format!("Game paused by {who}"),
        );
        crate::theme::pill_tone(ui, &pill, PillTone::Warning);
    }
    let Some(hud) = editor.builtin_game_hud() else {
        return;
    };
    let breaker = hud.game == GameKind::RoomBreaker;
    let (score, details) = if let Some(join) = hud.joining {
        ("Who plays?".into(), join.words())
    } else if breaker {
        (
            format!("Score: {}", hud.score),
            format!("Wave: {} | {} lives", hud.wave, hud.lives),
        )
    } else {
        (hud.headline(), hud.details().join(" | "))
    };
    // Action buttons sit ahead of the live score readout so holding Restart never shifts.
    if hud.waiting_launch && !paused {
        launch_button(ui, editor, hud.joining.is_some());
    }
    if let Some(away) = &away {
        if crate::theme::primary_button(ui, &play_without_label(&away.name))
            .on_hover_text("The game goes on with those who are here")
            .clicked()
        {
            editor.play_on_without();
        }
    } else if paused {
        if crate::theme::primary_button(ui, RESUME)
            .on_hover_text("Play on from where the game was paused")
            .clicked()
        {
            editor.pause_builtin_game(false);
        }
    } else if ui
        .small_button(PAUSE)
        .on_hover_text("Hold the ball and the paddle still")
        .clicked()
    {
        editor.pause_builtin_game(true);
    }
    if restart(ui, RESTART, hud.score > 0) {
        editor.restart_builtin_game();
    }
    let mut sounds = !editor.game.sfx_muted;
    if ui
        .toggle_value(&mut sounds, MUTE_SFX)
        .on_hover_text("Switch the game's sound effects off or on (blackout mutes them too)")
        .changed()
    {
        editor.set_game_sfx_muted(!sounds);
    }
    if crate::theme::danger_button(ui, EXIT)
        .on_hover_text("End the game and give the wall back to your surfaces (Esc)")
        .clicked()
    {
        editor.exit_arcade_to_wall();
        return;
    }
    ui.end_row();
    ui.label(RichText::new(score).monospace().color(crate::theme::SIGNAL));
    ui.label(RichText::new(details).monospace().small());
    let hint = match &away {
        Some(away) if away.is_back() => away.words(),
        Some(away) if away.is_phone() => waiting_phone_hint(&away.name),
        Some(away) => waiting_hint(&away.name, away.place),
        None if editor.game_held_for_blackout() => {
            "Blackout is on: the game clock is held still until blackout lifts".into()
        }
        None if paused => {
            "Paused: Options (Start) or Resume game to play on, hold Share (Back) to end".into()
        }
        None if breaker => {
            "Space/Enter launch | A/D, Arrows or drag on the canvas to steer | Esc stop".into()
        }
        None => {
            "Space/Enter or a click presses | WASD, Arrows or drag on the canvas to move | Esc \
                 stop"
                .into()
        }
    };
    // On a line of its own: after the buttons it would break in the middle of a key.
    ui.end_row();
    ui.label(RichText::new(hint).weak().small());
}

fn launch_button(ui: &mut egui::Ui, editor: &mut Editor, joining: bool) {
    let (label, hover) = if joining {
        (
            START,
            "Start with those who are in, without waiting for the others",
        )
    } else {
        (
            LAUNCH,
            "Launch the ball, or start the round's clock (Space or Enter)",
        )
    };
    let launch = crate::theme::primary_button(ui, label).on_hover_text(hover);
    if launch.clicked() {
        editor.launch_builtin_game();
        editor.game.release_focus = true;
    }
}

/// Requires a continuous 1.5 s hold before restarting (even when the score is 0, per D3).
pub(super) fn restart(ui: &mut egui::Ui, label: &str, scored: bool) -> bool {
    let id = ui.make_persistent_id(("lumap-restart-hold", label));
    let mut hold = ui
        .data(|d| d.get_temp::<RestartHoldState>(id))
        .unwrap_or_default();
    let hover = if scored {
        "Hold for 1.5 s to clear the score and restart (or hold Options / Start on a controller)"
    } else {
        "Hold for 1.5 s to restart (or hold Options / Start on a controller)"
    };
    let resp = ui
        .add(
            egui::Button::new(label)
                .small()
                .sense(egui::Sense::click_and_drag()),
        )
        .on_hover_text(hover);
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_description(HOLD_TO_RESTART_LABEL);
    });
    let holding = resp.is_pointer_button_down_on();
    let dt = f64::from(ui.input(|i| i.unstable_dt));
    let triggered = hold.update(holding, dt);
    if hold.is_holding() {
        let frac = hold.progress() as f32;
        let rect = resp.rect;
        let fill_rect =
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height()));
        ui.painter().rect_filled(
            fill_rect,
            egui::CornerRadius::same(4),
            crate::theme::SIGNAL.gamma_multiply(0.35),
        );
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, hold));
    triggered
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EndNightAsk {
    rounds_counted: u32,
    prompt: String,
}

fn end_night_ask_key() -> egui::Id {
    egui::Id::unique("lumap-end-night-ask")
}

fn end_night_focus_key() -> egui::Id {
    egui::Id::unique("lumap-end-night-focus")
}

/// Returns the pending laptop-only game-night exit prompt, if open.
pub(crate) fn end_night_ask(ctx: &egui::Context) -> Option<(u32, String)> {
    ctx.data(|d| {
        d.get_temp::<EndNightAsk>(end_night_ask_key())
            .map(|a| (a.rounds_counted, a.prompt))
    })
}

/// Opens the laptop-only confirmation asking before ending a game night with counted rounds.
pub(crate) fn ask_end_night(ctx: &egui::Context, rounds_counted: u32, prompt: String) {
    ctx.data_mut(|d| {
        d.insert_temp(
            end_night_ask_key(),
            EndNightAsk {
                rounds_counted,
                prompt,
            },
        );
        d.insert_temp(end_night_focus_key(), false);
    });
}

/// Closes the game-night exit confirmation without ending the night.
pub(crate) fn cancel_end_night_ask(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<EndNightAsk>(end_night_ask_key());
        d.remove::<bool>(end_night_focus_key());
    });
}

/// How many rounds of the active game night have already been counted.
pub(crate) fn rounds_counted_in_night(editor: &Editor) -> u32 {
    let Some(hud) = editor.builtin_game_hud() else {
        return 0;
    };
    let Some(night) = hud.night else {
        return 0;
    };
    if night.over {
        return 0;
    }
    if hud.game_over || night.next.is_some() {
        night.round
    } else {
        night.round.saturating_sub(1)
    }
}

/// Handles `Escape` during a built-in game: ends immediately unless a game night already has
/// counted rounds, in which case it asks on the laptop only.
pub(crate) fn request_escape_game(ctx: &egui::Context, editor: &mut Editor) {
    match decide_escape_in_game_night(rounds_counted_in_night(editor)) {
        NightExitDecision::EndNow => editor.stop_builtin_game(),
        NightExitDecision::AskOnLaptop {
            rounds_counted,
            prompt,
            ..
        } => ask_end_night(ctx, rounds_counted, prompt),
    }
}

/// Renders the laptop-only game-night exit confirmation (never called on projector viewports).
pub(crate) fn show_end_night_ask(ctx: &egui::Context, editor: &mut Editor) {
    let Some((_, prompt)) = end_night_ask(ctx) else {
        return;
    };
    let focused = ctx.data(|d| d.get_temp::<bool>(end_night_focus_key()).unwrap_or(false));
    let mut confirm = false;
    let mut cancel = false;
    let modal = egui::Modal::new(end_night_ask_key())
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
            ui.set_max_width(max_w);
            ui.heading("End game night?");
            ui.add_space(4.0);
            ui.label(RichText::new(prompt).color(crate::theme::TEXT));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Blackout (B) always works while this question is open.")
                    .weak()
                    .small(),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(KEEP_PLAYING_LABEL);
                if !focused {
                    keep.request_focus();
                    ctx.data_mut(|d| d.insert_temp(end_night_focus_key(), true));
                }
                if keep.clicked() {
                    cancel = true;
                }
                if crate::theme::danger_button(ui, END_NIGHT_LABEL).clicked() {
                    confirm = true;
                }
            });
        });
    if confirm {
        cancel_end_night_ask(ctx);
        editor.stop_builtin_game();
    } else if cancel || modal.should_close() {
        cancel_end_night_ask(ctx);
    }
}

fn pause_on_entering_design(ui: &egui::Ui, editor: &mut Editor, ws: Workspace) {
    let id = egui::Id::unique("lumap-arcade-banner-workspace");
    let before: Option<Workspace> = ui.data(|d| d.get_temp(id));
    ui.data_mut(|d| d.insert_temp(id, ws));
    if entered_design(before, ws) && !editor.show_mode {
        editor.pause_builtin_game(true);
    }
}

/// Whether the workspace just turned to Design from another one.
fn entered_design(before: Option<Workspace>, now: Workspace) -> bool {
    now == Workspace::Design && before.is_some_and(|b| b != Workspace::Design)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_arriving_in_design_pauses() {
        assert!(entered_design(
            Some(Workspace::Interactive),
            Workspace::Design
        ));
        assert!(!entered_design(Some(Workspace::Design), Workspace::Design));
        assert!(!entered_design(None, Workspace::Design));
        assert!(!entered_design(Some(Workspace::Design), Workspace::Perform));
    }
}
