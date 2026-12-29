//! "Make your own game" on the Game card: a starting point, then one sentence whose gaps are
//! menus. The wall plays the game while they change.

use super::super::super::Editor;
use super::super::{draft_field, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::arcade::{Cost, Ends, Every, Goal, Hurts, OwnGame};

/// The fold with the games somebody made.
pub const MAKE_YOUR_OWN: &str = "Make your own game";
/// The menu of games to begin with.
pub const START_FROM: &str = "Start from";
/// Plays the game that is shown.
pub const PLAY_THIS: &str = "Play this game";
/// Takes the game that is shown out of the show.
pub const REMOVE_THIS: &str = "Remove this game";

/// Which of the show's own games the card shows.
fn shown_id() -> egui::Id {
    egui::Id::unique("lumap-own-game-shown")
}

/// The fold: which game, its name, its sentence, and the button that plays it.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, act: &mut Actions) {
    let section = egui::CollapsingHeader::new(MAKE_YOUR_OWN)
        .id_salt("lumap-own-game")
        .show(ui, |ui| {
            let mut shown = ui.data(|d| d.get_temp::<usize>(shown_id())).unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                start_from(ui, editor, &mut shown);
                which(ui, editor, &mut shown);
            });
            let last = editor.project.game.own.len().saturating_sub(1);
            shown = shown.min(last);
            ui.data_mut(|d| d.insert_temp(shown_id(), shown));
            if let Some(own) = editor.project.game.own.get(shown).cloned() {
                one(ui, editor, state, act, shown, &own);
            }
        });
    crate::editor::panels::with_term_description(section.header_response, "Make your own game");
}

fn start_from(ui: &mut egui::Ui, editor: &mut Editor, shown: &mut usize) {
    ui.menu_button(START_FROM, |ui| {
        for game in OwnGame::starting_points() {
            let about = game.sentence();
            if ui.button(&game.name).on_hover_text(about).clicked() {
                if let Some(place) = editor.add_own_game(game) {
                    *shown = place;
                }
                ui.close();
            }
        }
    });
}

fn which(ui: &mut egui::Ui, editor: &Editor, shown: &mut usize) {
    let own = &editor.project.game.own;
    if own.len() < 2 {
        return;
    }
    let now = own.get(*shown).map_or("", |g| g.name.as_str());
    egui::ComboBox::from_label("Shown")
        .selected_text(now)
        .show_ui(ui, |ui| {
            for (i, game) in own.iter().enumerate() {
                ui.selectable_value(shown, i, &game.name);
            }
        });
}

/// One gap: the words before it, which name its menu, and the menu.
fn gap<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    before: &str,
    now: &mut T,
    all: &[T],
    words: fn(T) -> &'static str,
) {
    let label = ui.label(before);
    egui::ComboBox::from_id_salt(("lumap-own-gap", before))
        .selected_text(words(*now))
        .show_ui(ui, |ui| {
            for &choice in all {
                ui.selectable_value(now, choice, words(choice));
            }
        })
        .response
        .labelled_by(label.id);
}

fn one(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    act: &mut Actions,
    place: usize,
    own: &OwnGame,
) {
    let mut new = own.clone();
    ui.horizontal(|ui| {
        let label = ui.label("Its name");
        let key = format!("own-game-{place}");
        let (field, typed) = draft_field(ui, &mut state.draft, &key, &own.name, 160.0, "Whack");
        field.labelled_by(label.id);
        if let Some(name) = typed.filter(|n| !n.trim().is_empty()) {
            new.name = name.trim().to_string();
        }
    });
    ui.horizontal_wrapped(|ui| {
        gap(ui, "Everyone must", &mut new.goal, Goal::ALL, Goal::label);
        ui.label(new.goal.object());
        if new.goal != Goal::InOrder {
            gap(
                ui,
                "A new one lights",
                &mut new.every,
                Every::ALL,
                Every::label,
            );
        }
        role(ui, editor, &mut new.role);
        gap(ui, "What hurts:", &mut new.hurts, Hurts::ALL, Hurts::label);
        let can_hurt = new.hurts != Hurts::Nothing || new.goal == Goal::StayOff;
        ui.add_enabled_ui(can_hurt, |ui| {
            gap(ui, "It costs", &mut new.cost, Cost::ALL, Cost::label);
        })
        .response
        .on_disabled_hover_text("Nothing hurts in this game yet.");
        gap(ui, "The winner is", &mut new.ends, Ends::ALL, Ends::label);
    });
    if new != *own {
        editor.change_own_game(place, |g| *g = new);
    }
    let problem = own.problem();
    if let Some(why) = problem {
        ui.label(RichText::new(why).small());
    }
    ui.horizontal_wrapped(|ui| {
        let play = ui
            .add_enabled(problem.is_none(), egui::Button::new(PLAY_THIS))
            .on_hover_text("It begins again whenever you change a word")
            .on_disabled_hover_text("Nobody could win it");
        if play.clicked() && editor.open_own_game(place) && editor.open_outputs.is_empty() {
            act.open_placed_outputs = true;
        }
        if ui.button(REMOVE_THIS).clicked() {
            editor.remove_own_game(place);
        }
    });
}

/// Which surfaces take part: all, or those with one role.
fn role(ui: &mut egui::Ui, editor: &Editor, now: &mut String) {
    const ALL: &str = "any surface";
    let label = ui.label("It can be");
    let words = if now.is_empty() { ALL } else { now.as_str() };
    egui::ComboBox::from_id_salt("lumap-own-role")
        .selected_text(words.to_string())
        .show_ui(ui, |ui| {
            let kit = lumap_core::game::build_stage_kit(&editor.project);
            let roles: std::collections::BTreeSet<String> =
                kit.surfaces.into_iter().map(|s| s.role).collect();
            ui.selectable_value(now, String::new(), ALL);
            for role in roles.into_iter().filter(|r| !r.is_empty()) {
                let words = format!("a {role}");
                ui.selectable_value(now, role, words);
            }
        })
        .response
        .labelled_by(label.id);
}
