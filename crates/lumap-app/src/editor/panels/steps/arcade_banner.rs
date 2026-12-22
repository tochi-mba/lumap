//! The Active Play banner over the canvas while the built-in game has the wall: score and
//! wave, Launch, Pause or Resume, Restart, Mute SFX and Exit to wall. Going to the Design
//! workspace (the map tools) pauses the game, so a click on the canvas there is never quietly
//! taken by it.

use super::super::super::Editor;
use super::super::shell::Workspace;
use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_core::arcade::GameKind;

/// Launches the waiting ball.
pub const LAUNCH: &str = "Launch";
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
/// The pill shown while the game stands still for a blackout.
pub const DARK_PILL: &str = "Game waits for the light";
/// What the bar and the canvas say then.
pub const DARK_NOTE: &str =
    "Blackout holds the game still. It goes on by itself 3 seconds after the light is back.";
/// How long *Restart* is held to start again without being asked, in seconds.
const RESTART_HOLD: f64 = 1.0;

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

/// Draws the banner's game part inside the wall mode bar, for workspace `ws`.
pub fn show(ui: &mut egui::Ui, editor: &mut Editor, ws: Workspace) {
    pause_on_entering_design(ui, editor, ws);
    let paused = editor.builtin_game_paused();
    crate::theme::pill_tone(ui, editor.builtin_game_title(), PillTone::Signal);
    let away = editor.waiting_for_players().cloned();
    let phones = editor.waiting_for_phones().cloned();
    let dark = editor.game_waits_for_light();
    let missing = away.as_ref().map(|a| a.name.clone());
    let missing = missing.or_else(|| phones.as_ref().map(|p| p.name()));
    if let Some(name) = &missing {
        crate::theme::pill_tone(ui, &waiting_pill(name), PillTone::Warning);
    } else if paused {
        crate::theme::pill_tone(ui, PAUSED_PILL, PillTone::Warning);
    }
    if dark {
        crate::theme::pill_tone(ui, DARK_PILL, PillTone::Warning);
    }
    let Some(hud) = editor.builtin_game_hud() else {
        return;
    };
    let breaker = hud.game == GameKind::RoomBreaker;
    let (score, details) = if breaker {
        (
            format!("Score: {}", hud.score),
            format!("Wave: {} | {} lives", hud.wave, hud.lives),
        )
    } else {
        (hud.headline(), hud.details().join(" | "))
    };
    ui.label(
        RichText::new(score)
            .family(crate::theme::strong_family())
            .color(crate::theme::SIGNAL),
    );
    ui.label(RichText::new(details).small());
    if hud.waiting_launch && !paused && !dark {
        let launch = crate::theme::primary_button(ui, LAUNCH)
            .on_hover_text("Launch the ball, or start the round's clock (Space or Enter)");
        if launch.clicked() {
            editor.launch_builtin_game();
            editor.game.release_focus = true;
        }
    }
    if let Some(name) = &missing {
        if crate::theme::primary_button(ui, &play_without_label(name))
            .on_hover_text("The game goes on with those who are here")
            .clicked()
        {
            if away.is_some() {
                editor.play_on_without();
            } else {
                editor.play_on_without_phones();
            }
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
        .on_hover_text("Hold the game still (Options or Start on a player's controller)")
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
    let hint = match &away {
        Some(away) if away.is_back() => away.words(),
        Some(away) => waiting_hint(&away.name, away.place),
        None if phones.is_some() => phones.map(|p| p.words()).unwrap_or_default(),
        None if dark && !paused => DARK_NOTE.into(),
        None if paused => "Paused: Resume game to play on, or Exit to wall to edit surfaces".into(),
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

/// The button that starts the game again; true when it is to. With a score to lose it is held
/// for [`RESTART_HOLD`], or clicked and the question answered, which the keyboard and a screen
/// reader can do too.
pub(super) fn restart(ui: &mut egui::Ui, label: &str, scored: bool) -> bool {
    if !scored {
        return ui
            .small_button(label)
            .on_hover_text("Start again")
            .clicked();
    }
    let mut confirmed = false;
    let menu = ui.menu_button(label, |ui| {
        ui.label("Starting again clears this score.");
        if ui.button("Clear the score and restart").clicked() {
            confirmed = true;
            ui.close();
        }
        if ui.button("Keep playing").clicked() {
            ui.close();
        }
    });
    let button = menu
        .response
        .on_hover_text("Hold for a second to start again, or click and answer");
    confirmed || held_long(ui, &button)
}

/// True once in a press on `button`: when it has been held for [`RESTART_HOLD`].
fn held_long(ui: &egui::Ui, button: &egui::Response) -> bool {
    let id = button.id.with("held-since");
    if !button.is_pointer_button_down_on() {
        ui.data_mut(|d| d.remove::<f64>(id));
        return false;
    }
    ui.ctx().request_repaint();
    let now = ui.input(|i| i.time);
    let since = ui.data_mut(|d| *d.get_temp_mut_or(id, now));
    let long = now - since >= RESTART_HOLD;
    if long {
        ui.data_mut(|d| d.insert_temp(id, f64::INFINITY));
    }
    long
}

/// Pauses the game once when the editor turns to the Design workspace, where the canvas is for
/// the map tools. Resuming there plays on: it is the arrival that pauses, not being there.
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
