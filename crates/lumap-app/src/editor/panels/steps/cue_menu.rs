//! Right-click menus on Perform's cue list: a cue card (GO it, a quick fade, whether the show
//! waits after it, duplicate, update, move, delete) and the empty list (store the live look, or
//! make a show). Their items are named apart from the buttons on the selected card, which can be
//! on screen with them.

use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText};

/// Sends the cue with GO.
pub const GO: &str = "GO this cue";
/// Tries another look on just this cue/moment.
pub const REMIX: &str = "Remix look";
/// The submenu of quick fades.
pub const QUICK_FADE: &str = "Quick fade";
/// Makes the show wait for GO after the cue or not, as "Then go on by itself" does unticked.
pub const WAIT: &str = "Wait here for GO";
/// Makes the room effects do their big moment when the cue stands, or not.
pub const MOMENT: &str = "Big moment with this cue";
/// Copies the cue to just after it.
pub const DUPLICATE: &str = "Duplicate this cue";
/// Overwrites the cue with the live look, as "Save what is on now into this cue" does.
pub const UPDATE: &str = "Save what is on now into this cue";
/// Moves the cue up the list.
pub const MOVE_UP: &str = "Move up";
/// Moves it down.
pub const MOVE_DOWN: &str = "Move down";
/// Why the first cue does not move up.
const FIRST: &str = "It is the first cue already.";
/// Why the last one does not move down.
const LAST: &str = "It is the last cue already.";
/// Deletes the cue, as "Delete cue" does.
pub const DELETE: &str = "Delete this cue";
/// Stores the live look as the first cue, as "Keep this look as a new cue" does.
pub const CAPTURE: &str = "Keep this look as a new cue";
/// Makes a whole show, as the show maker's button does.
pub const MAKE: &str = "Make a show by itself";

/// The quick fades: seconds.
pub const FADES: [f64; 4] = [0.0, 1.0, 2.0, 5.0];

/// What a quick fade is called in the submenu: "Cut (0 s)", "Fade over 2 s".
#[must_use]
pub fn fade_item(seconds: f64) -> String {
    if seconds <= 0.0 {
        "Cut (0 s)".to_string()
    } else {
        format!("Fade over {seconds:.0} s")
    }
}

/// Moves cue `i` one place up or down, as one undo step, and says so. A list that runs itself
/// has said at what time the cue plays now, which is kept.
fn shift(editor: &mut Editor, i: usize, up: bool) -> bool {
    let Some(name) = editor
        .project
        .cues
        .get(i)
        .map(|c| super::show::title(c).to_string())
    else {
        return false;
    };
    editor.status.clear();
    let moved = editor.move_cue(i, if up { -1 } else { 1 });
    if !moved {
        editor.status = if up { FIRST } else { LAST }.into();
    } else if !editor.status.starts_with("Moved ") {
        editor.status = format!("Moved {name} {}", if up { "up" } else { "down" });
    }
    moved
}

/// Alt+Up and Alt+Down on `name`, the title of cue `i`, while it has the keyboard: the way to
/// reorder without dragging. The keyboard goes with the cue, so the keys can be pressed again.
pub fn move_keys(ui: &egui::Ui, editor: &mut Editor, name: &egui::Response, i: usize) {
    let follow = egui::Id::unique("cue-moved-by-key");
    if ui.data(|d| d.get_temp::<usize>(follow)) == Some(i) {
        ui.data_mut(|d| d.remove::<usize>(follow));
        name.request_focus();
    }
    if !name.has_focus() {
        return;
    }
    let (up, down) = ui.input_mut(|input| {
        (
            input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp),
            input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown),
        )
    });
    if (up || down) && shift(editor, i, up) {
        if let Some(landed) = editor.selected_cue {
            ui.data_mut(|d| d.insert_temp(follow, landed));
        }
    }
}

/// The menu of a cue: a right-click on its title, or "..." on its card.
pub fn cue(ui: &mut egui::Ui, editor: &mut Editor, i: usize, now: f64) {
    let Some(fade) = editor.project.cues.get(i).map(|c| c.fade_seconds) else {
        ui.label("This cue is gone.");
        return;
    };
    if ui.button(GO).clicked() {
        editor.cue_go(i, now);
        ui.close();
    }
    ui.menu_button(QUICK_FADE, |ui| {
        for seconds in FADES {
            let mut on = (fade - seconds).abs() < 1e-6;
            if ui
                .checkbox(&mut on, fade_item(seconds))
                .on_hover_text("How long GO takes to fade into this cue")
                .clicked()
            {
                editor.set_cue_fade(i, seconds);
                ui.close();
            }
        }
    });
    let mut waits = !editor.cue_goes_on(i);
    if ui
        .checkbox(&mut waits, WAIT)
        .on_hover_text(
            "The show stops after this cue until you press GO, and its music with it. Every cue \
             after it keeps its place in the music",
        )
        .clicked()
    {
        editor.toggle_cue_follow(i);
        ui.close();
    }
    let mut moment = editor.cue_brings_moment(i);
    if ui
        .checkbox(&mut moment, MOMENT)
        .on_hover_text(
            "Every room effect on the wall does the thing that makes people look up, as soon as \
             this cue has faded in",
        )
        .clicked()
    {
        editor.set_cue_brings_moment(i, moment);
        ui.close();
    }
    ui.separator();
    if ui
        .button(DUPLICATE)
        .on_hover_text("A copy of this cue, just after it. The rest stays in time")
        .clicked()
    {
        editor.duplicate_cue(i);
        ui.close();
    }
    if ui
        .button(REMIX)
        .on_hover_text("Try another look on just this moment without rebuilding the show")
        .clicked()
    {
        editor.remix_cue(i);
        ui.close();
    }
    let changes = lumap_session::plain_words::cue_changes(editor, i);
    if ui
        .add_enabled(!changes.is_empty(), egui::Button::new(UPDATE))
        .on_hover_text(super::show::update_hint(&changes))
        .on_disabled_hover_text(super::show::NOTHING_NEW)
        .clicked()
    {
        editor.update_cue(i);
        ui.close();
    }
    let last = editor.project.cues.len().saturating_sub(1);
    if ui
        .add_enabled(i > 0, egui::Button::new(MOVE_UP))
        .on_disabled_hover_text(FIRST)
        .clicked()
    {
        shift(editor, i, true);
        ui.close();
    }
    if ui
        .add_enabled(i < last, egui::Button::new(MOVE_DOWN))
        .on_disabled_hover_text(LAST)
        .clicked()
    {
        shift(editor, i, false);
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new(DELETE).color(crate::theme::LIVE))
        .on_hover_text("Take this cue out of the list (undo brings it back)")
        .clicked()
    {
        editor.delete_cue(i);
        ui.close();
    }
}

/// How long a show made from the cue list's menu runs: as the show maker card would make it.
fn show_seconds(editor: &Editor, state: &PanelState) -> f64 {
    let music = &editor.project.soundtrack;
    if music.is_empty() || !state.show_to_music {
        state.show_minutes * 60.0
    } else {
        music.total_seconds()
    }
}

/// Why a show cannot be made now, or `None` when it can.
fn cannot_make(editor: &Editor) -> Option<&'static str> {
    if editor.show_mode {
        Some("Exit live show mode to make a show.")
    } else if editor.maker.making() {
        Some("Listening to the music and building cues...")
    } else if editor.project.surfaces.is_empty() {
        Some("Map a surface first: after a scan, Straight screen makes one in a click.")
    } else {
        None
    }
}

/// Right-click on the empty cue list: store the live look, or make a whole show.
pub fn empty(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    if ui
        .button(CAPTURE)
        .on_hover_text("Keep every live setting as the first cue")
        .clicked()
    {
        editor.store_cue(&state.cue_name.clone(), state.cue_fade);
        state.cue_name.clear();
        ui.close();
    }
    let why = cannot_make(editor);
    let hover = if editor.project.soundtrack.is_empty() {
        "Looks on every surface and scenes that change by themselves, as long as the show \
         maker's length"
    } else {
        "Looks on every surface, scenes that change with the songs and a hit on every loud bar"
    };
    if ui
        .add_enabled(why.is_none(), egui::Button::new(MAKE))
        .on_hover_text(hover)
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        editor.make_show(show_seconds(editor, state));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_fades_are_named_and_apart_from_the_card_buttons() {
        assert_eq!(fade_item(0.0), "Cut (0 s)");
        assert_eq!(fade_item(1.0), "Fade over 1 s");
        assert_eq!(fade_item(5.0), "Fade over 5 s");
        for (mine, theirs) in [
            (WAIT, "Then go on by itself"),
            (DELETE, "Delete cue"),
            (MAKE, "Make the show"),
        ] {
            assert_ne!(mine, theirs);
        }
    }
}
