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
/// Maximum surfaces shown in the main list before extras move into *More found*.
pub(crate) const MAX_CHOSEN: usize = 10;
/// Empty-state headline when a scan found no surface worth lighting.
pub(crate) const EMPTY_TITLE: &str = "lumap found nothing worth lighting here.";
/// Empty-state guidance line.
pub(crate) const EMPTY_HINT: &str = "Turn the room light down and scan again.";
/// Leaves the one-tap choice and opens the found outlines in Design to pick by hand.
pub(crate) const CHOOSE_MYSELF: &str = "Choose myself";
/// Empty-state button leaving the scan sheet so the person can draw a surface by hand.
pub(crate) const DRAW_MYSELF: &str = "Draw a surface myself";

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
    let pressed = if main {
        theme::primary_button_enabled(ui, can, &words, why_not)
    } else {
        ui.add_enabled(can, egui::Button::new(words))
            .on_disabled_hover_text(why_not)
    };
    pressed.on_hover_text(
        "Makes a surface on each one, all with the first content of your show. One Undo takes \
         them all away.",
    )
}

/// Maps `projector`'s places that are on, returning the outcome, or says why when it cannot.
pub(crate) fn use_them_returning(
    editor: &mut Editor,
    projector: &str,
    guard: bool,
) -> Option<map_room::Mapped> {
    let ask = Ask {
        projector: Some(projector),
        leave_out: &[],
        guard,
    };
    match map_room::map_room(editor, ask) {
        Ok(mapped) => Some(mapped),
        Err(why) => {
            editor.problem(why);
            None
        }
    }
}

/// Maps `projector`'s places that are on, and says why when it cannot.
pub(crate) fn use_them(editor: &mut Editor, projector: &str, guard: bool) {
    let _ = use_them_returning(editor, projector, guard);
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

/// Plain-English reason a place was tucked under *More found* (no scores or percentages).
fn left_out_reason(place: &Place) -> &'static str {
    if let Some(doubt) = place.doubt {
        return match doubt {
            map_room::Doubt::Thin => "Too small to light",
            map_room::Doubt::Shallow => "Too slanted",
        };
    }
    if place.outline.len() >= 3 {
        let area = lumap_vision::features::polygon_area(&place.outline);
        if area >= 0.95 {
            return "Almost the whole picture";
        }
        let mut border = 0.0;
        let mut total = 0.0;
        for i in 0..place.outline.len() {
            let (a, b) = (
                place.outline[i],
                place.outline[(i + 1) % place.outline.len()],
            );
            let len = a.distance(b);
            total += len;
            let on_edge = |p: Vec2| p.x <= 0.02 || p.x >= 0.98 || p.y <= 0.02 || p.y >= 0.98;
            if on_edge(a) && on_edge(b) {
                border += len;
            }
        }
        if total > 0.0 && border / total > 0.50 {
            return "Mostly the edge of the projector's light";
        }
    }
    "Extra place found by the scan. Switch on to use it."
}

/// The part of the finish sheet that makes the surfaces, for the projector whose results show.
/// False when the scan has nothing for it to do, so another button is the main one.
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    projector: Option<&str>,
    several: bool,
    actions: &mut Actions,
) -> bool {
    let Some(projector) = projector.filter(|id| editor.scans.get(id).is_some()) else {
        return false;
    };
    let places = map_room::places(editor, projector);
    if places.is_empty() {
        ui.add(egui::Label::new(RichText::new(EMPTY_TITLE).strong()).wrap());
        ui.add(egui::Label::new(RichText::new(EMPTY_HINT).weak().small()).wrap());
        if ui
            .button(DRAW_MYSELF)
            .on_hover_text("Closes this sheet so you can draw a surface on the canvas.")
            .clicked()
        {
            actions.scan_close = true;
        }
        return false;
    }
    let tally = Tally::of(&places);
    ui.add_space(6.0);
    let behind = map_room::left_behind(&editor.project, projector);
    if !behind.is_empty() {
        let words = RichText::new(map_room::behind_words(&behind)).color(WARNING);
        ui.add(egui::Label::new(words).wrap());
    }
    if places.len() > MAX_CHOSEN {
        let more = &places[MAX_CHOSEN..];
        egui::CollapsingHeader::new(format!("More found ({})", more.len()))
            .id_salt(("lumap-more-found", projector))
            .default_open(false)
            .show(ui, |ui| {
                for place in more {
                    let on = place.on() || place.in_show();
                    let reason = left_out_reason(place);
                    ui.horizontal_wrapped(|ui| {
                        let switch = theme::Switch::toggle(on, &place.name);
                        let row = ui
                            .add_enabled(!place.in_show(), switch)
                            .on_disabled_hover_text("Your show has a surface on this one already.")
                            .on_hover_text(reason);
                        let row = theme::named(row, &place.spoken());
                        if row.clicked() {
                            turn_over(editor, projector, place);
                        }
                        let note = if place.in_show() {
                            "in your show"
                        } else {
                            reason
                        };
                        ui.label(RichText::new(note).weak().small());
                    });
                }
            });
        ui.add_space(4.0);
    }
    if tally.on == 0 && tally.in_show > 0 {
        next(ui, editor, projector, &places, actions);
        return true;
    }
    ui.horizontal_wrapped(|ui| {
        let on_which = several.then_some(projector);
        if use_button(ui, editor, tally, on_which, behind.is_empty()).clicked() {
            if let Some(mapped) = use_them_returning(editor, projector, true) {
                let key = egui::Id::NULL.with(("lumap-overlap-trimmed", projector));
                ui.data_mut(|d| {
                    if let Some(first) = mapped.trimmed.first() {
                        d.insert_temp(key, first.clone());
                    } else {
                        d.remove_temp::<String>(key);
                    }
                });
            }
        }
        if ui
            .button(CHOOSE_MYSELF)
            .on_hover_text(
                "Opens the room photo in Design so you can choose and shape each surface yourself.",
            )
            .clicked()
        {
            actions.review_found = true;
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
    let just_now = editor.history.undo_label() == Some(map_room::STEP);
    let trimmed_key = egui::Id::NULL.with(("lumap-overlap-trimmed", projector));
    let trimmed_id = just_now
        .then(|| ui.data(|d| d.get_temp::<String>(trimmed_key)))
        .flatten()
        .filter(|id| editor.project.surface(id).is_some());
    if let Some(id) = trimmed_id {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(map_room::cutouts::OVERLAP_NOTICE)
                    .color(WARNING)
                    .small(),
            );
            if ui.small_button("Show me").clicked() {
                editor.select_surface(&id, false);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        if theme::primary_button_enabled(ui, !editor.show_mode, DRESS, map_room::LIVE)
            .on_hover_text(
                "Goes to the Library in Design with these surfaces selected: what you pick goes \
                 on all of them.",
            )
            .clicked()
        {
            map_room::select(editor, &mapped);
            actions.dress_mapped = true;
        }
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
