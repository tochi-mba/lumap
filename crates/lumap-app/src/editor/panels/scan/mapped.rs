//! From what a scan found to surfaces in the show, on the finish sheet: "Use these" makes a
//! surface on every place that is on, in one undo step, and once they are there the sheet says
//! what to do next. A place is switched off or on from its row or by pressing it in the picture.
//! What a place is and what mapping does is decided in `lumap_session::scan::map_room`; this
//! only draws it.

use super::super::super::Editor;
use super::super::Actions;
use crate::theme::{self, WARNING};
use eframe::egui::{self, Pos2, Rect, RichText};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::geom::Vec2;
use lumap_core::words::count;
use lumap_session::scan::map_room::{self, Ask, Place, Standing, Tally};

/// Goes on from a mapped room: to the Library, with every surface of the scan selected.
pub(crate) const DRESS: &str = "Put something on them";
/// Undoes the mapping from the sheet, while it is the last thing done.
pub(crate) const TAKE_AWAY: &str = "Take them away again";

/// The main button's words for `on` places, with the projector named when `on_which` is given.
pub(crate) fn use_words(on: usize, on_which: Option<&str>) -> String {
    let what = match on {
        0 => "Use these".to_string(),
        1 => "Use this one".to_string(),
        n => format!("Use these {n}"),
    };
    match on_which {
        Some(id) => format!("{what} on {id}"),
        None => what,
    }
}

/// The button that makes the surfaces, dimmed with the reason when it cannot: the main one of
/// its group when `main`.
pub(crate) fn use_button(
    ui: &mut egui::Ui,
    editor: &Editor,
    tally: Tally,
    on_which: Option<&str>,
    main: bool,
) -> egui::Response {
    let why_not = if editor.show_mode {
        map_room::LIVE
    } else if tally.in_show > 0 && tally.off + tally.shallow + tally.thin == 0 {
        map_room::ALL_IN_SHOW
    } else {
        map_room::ALL_OFF
    };
    let can = tally.on > 0 && !editor.show_mode;
    let words = use_words(tally.on, on_which);
    button(ui, main, can, &words, why_not).on_hover_text(
        "Makes a surface on each one, all with the first content of your show. One Undo takes \
         them all away.",
    )
}

/// A button dimmed with the reason `why_not` when it cannot, bright when it is the `main` one.
fn button(ui: &mut egui::Ui, main: bool, can: bool, words: &str, why_not: &str) -> egui::Response {
    if main {
        theme::primary_button_enabled(ui, can, words, why_not)
    } else {
        ui.add_enabled(can, egui::Button::new(words))
            .on_disabled_hover_text(why_not)
    }
}

/// Maps `projector`'s places that are on, and says why when it cannot.
pub(crate) fn use_them(editor: &mut Editor, projector: &str, guard: bool) {
    let ask = Ask {
        projector: Some(projector),
        leave_out: &[],
        guard,
    };
    if let Err(why) = map_room::map_room(editor, ask) {
        editor.problem(why);
    }
}

/// Turns a place over: on when it was off, off when it was on. One the show has stays.
pub(crate) fn turn_over(editor: &mut Editor, projector: &str, place: &Place) {
    if !place.in_show() {
        editor
            .scans
            .switch_found(projector, place.index, !place.on());
    }
}

/// The place under the pointer on the picture, when there is one.
fn under(places: &[Place], picture: Rect, at: Pos2) -> Option<&Place> {
    let share = (at - picture.min) / picture.size();
    map_room::place_at(places, Vec2::new(f64::from(share.x), f64::from(share.y)))
}

/// What the picture's tooltip says at `at`: the place there and what a press does, over what
/// the scan measured there.
pub(super) fn hint(places: &[Place], picture: Rect, at: Pos2, measured: &str) -> String {
    let Some(place) = under(places, picture, at) else {
        return measured.to_string();
    };
    let press = match place.standing {
        Standing::InShow(_) => "",
        Standing::On => " Press to leave it out.",
        Standing::Off => " Press to use it.",
    };
    format!("{}.{press}\n{measured}", place.spoken())
}

/// A press on the picture turns the place under it over.
pub(super) fn press(
    editor: &mut Editor,
    projector: &str,
    places: &[Place],
    response: &egui::Response,
    picture: Rect,
) {
    if !response.clicked() {
        return;
    }
    let at = response.interact_pointer_pos();
    if let Some(place) = at.and_then(|at| under(places, picture, at)) {
        turn_over(editor, projector, place);
    }
}

/// The part of the finish sheet that makes the surfaces, for the projector whose results show.
/// False when the scan has nothing for it to do, so another button is the main one. Its own
/// main button is bright only when `bright`: not when another button of the sheet is.
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    projector: Option<&str>,
    several: bool,
    bright: bool,
    actions: &mut Actions,
) -> bool {
    let Some(projector) = projector.filter(|id| editor.scans.get(id).is_some()) else {
        return false;
    };
    let places = map_room::places(editor, projector);
    if places.is_empty() {
        ui.add(egui::Label::new(map_room::NOTHING).wrap());
        return false;
    }
    let tally = Tally::of(&places);
    ui.add_space(6.0);
    let behind = map_room::left_behind(&editor.project, projector);
    if !behind.is_empty() {
        let words = RichText::new(map_room::behind_words(&behind)).color(WARNING);
        ui.add(egui::Label::new(words).wrap());
    }
    if tally.on == 0 && tally.in_show > 0 {
        next(ui, editor, projector, &places, bright, actions);
        return true;
    }
    ui.horizontal_wrapped(|ui| {
        let on_which = several.then_some(projector);
        if use_button(ui, editor, tally, on_which, bright && behind.is_empty()).clicked() {
            use_them(editor, projector, true);
        }
        let mut words = Vec::new();
        if tally.in_show > 0 {
            words.push(format!("{} in your show already.", tally.in_show));
        }
        let out = tally.left_out();
        if !out.is_empty() {
            words.push(format!("Left out: {out}."));
        }
        words.push("Press a name, or the thing in the picture, to leave it out or use it.".into());
        ui.label(RichText::new(words.join(" ")).weak().small());
    });
    true
}

/// What to do now that the show has a surface on every place that is on.
fn next(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    projector: &str,
    places: &[Place],
    bright: bool,
    actions: &mut Actions,
) {
    let mut mapped: Vec<String> = Vec::new();
    for place in places {
        if let Standing::InShow(id) = &place.standing {
            if !mapped.contains(id) {
                mapped.push(id.clone());
            }
        }
    }
    let out = Tally::of(places).left_out();
    let mut words = format!("{} in your show.", count(mapped.len(), "surface"));
    if !out.is_empty() {
        words = format!("{words} Left out: {out}.");
    }
    ui.add(egui::Label::new(words).wrap());
    ui.horizontal_wrapped(|ui| {
        if button(ui, bright, !editor.show_mode, DRESS, map_room::LIVE)
            .on_hover_text(
                "Goes to the Library in Design with these surfaces selected: what you pick goes \
                 on all of them.",
            )
            .clicked()
        {
            map_room::select(editor, &mapped);
            actions.dress_mapped = true;
        }
        let just_now = editor.history.undo_label() == Some(map_room::STEP);
        if just_now && !editor.show_mode && ui.button(TAKE_AWAY).clicked() {
            editor.undo();
        }
        if !editor.open_outputs.iter().any(|id| id == projector)
            && ui
                .button(format!("Open {projector} window"))
                .on_hover_text("Nothing shows on the wall until the projector's window is open.")
                .clicked()
        {
            let open = Command::OpenWindow {
                output: projector.to_string(),
            };
            let now = editor.sources.time();
            if let Err(why) = editor.dispatch(CommandEnvelope::new(Actor::Person, open), now) {
                editor.problem(why);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_button_counts_what_is_on_and_names_the_projector_when_there_are_several() {
        assert_eq!(use_words(1, None), "Use this one");
        assert_eq!(use_words(5, None), "Use these 5");
        assert_eq!(use_words(5, Some("left")), "Use these 5 on left");
        assert_eq!(use_words(0, None), "Use these");
    }
}
