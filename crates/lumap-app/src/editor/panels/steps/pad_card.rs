//! One controller's card in the controller list: which it is, what it does and how it is, the
//! one or two things people do with it, and everything else behind More ([`super::pad_more`]).
//! A press on the controller lights its card up, so five alike can be told apart by hand.

use super::super::super::lamp_marks;
use super::super::super::scan::beacon::BeaconView;
use super::super::super::Editor;
use super::super::Actions;
use super::locate_ui::{PLACE_HELP, PLACING_NOW};
use super::pad_more;
use super::pads_ui::SHOW_RUNS;
use crate::theme::{PillTone, LINE, MUTED, PANEL, SIGNAL, TEXT};
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use lumap_core::game::ControllerLocation;
use lumap_core::haptics::ControllerRole;
use lumap_session::state::lamp_placing::Stands;
use lumap_session::state::pad_book::known_by_itself;
use lumap_session::state::pad_live::PadLive;
use lumap_session::state::pads::PadView;
use lumap_sources::live_input::gamepad::GamepadState;
use std::time::{Duration, Instant};

/// Why Identify is greyed out.
pub const IDENTIFY_BLACKOUT: &str = "Blackout is on: clear it to buzz a controller.";
/// Makes a controller a lamp.
pub const USE_AS_LAMP: &str = "Use as a lamp";
/// Makes a lamp a controller to play with.
pub const PLAY_WITH_IT: &str = "Play with it";
/// Puts a lamp in its place by hand.
pub const PLACE_IT: &str = "Place it";
/// Forgets a lamp's place.
pub const CLEAR_PLACE: &str = "Clear place";
/// The pill on the card of a controller somebody is pressing something on.
pub const PRESSED: &str = "Pressed";
/// The pill of a lamp.
pub const LAMP: &str = "Lamp";
/// On the card of a lamp that has no place.
pub const NOT_PLACED: &str = "Not placed yet: nothing on the wall knows where it stands.";
/// On the card of a lamp that was pointed at its place and is still in a hand.
pub const STAND_IT_THERE: &str = "Stand it there now.";
/// On the card of a lamp whose light bar lumap cannot reach.
pub const NO_LIGHT: &str = "lumap cannot reach a light on it (an Xbox controller has none, and \
     another app may be holding a PlayStation one), so it does not glow and the camera cannot \
     find it. Once you place it, the wall lights up round it.";
/// On the card of a controller whose battery is low.
pub const LOW_BATTERY: &str = "Plug it in soon.";
/// The same for a lamp.
pub const LOW_LAMP: &str = "Plug it in soon. It keeps its place if it goes out.";

/// Gives away the seat of a player who is not coming back.
pub const GIVE_AWAY: &str = "Give its seat away";

/// The name of the button that gives away the seat kept for `name`.
#[must_use]
pub fn give_away_label(name: &str) -> String {
    format!("Give the seat of {name} away")
}

/// The Identify button's name for one pad.
#[must_use]
pub fn identify_label(name: &str) -> String {
    format!("Identify {name}")
}

/// The name of the button that makes the controller `name` a lamp.
#[must_use]
pub fn lamp_label(name: &str) -> String {
    format!("Use {name} as a lamp")
}

/// The name of the button that makes the lamp `name` a controller to play with.
#[must_use]
pub fn play_label(name: &str) -> String {
    format!("Play with {name}")
}

/// The name of the button that finds the lamp `name` with the camera.
#[must_use]
pub fn locate_label(name: &str) -> String {
    format!("Locate {name}")
}

/// The name of the button that places the lamp `name` by hand.
#[must_use]
pub fn place_label(name: &str) -> String {
    format!("Place {name}")
}

/// The name of the button that forgets the place of the lamp `name`.
#[must_use]
pub fn clear_label(name: &str) -> String {
    format!("Clear the place of {name}")
}

/// The name of the button that opens or folds the rest of the card of `name`.
#[must_use]
pub fn more_label(name: &str, open: bool) -> String {
    if open {
        format!("Less about {name}")
    } else {
        format!("More about {name}")
    }
}

/// Where a lamp stands and how that is known, in words: in which projector's light only where
/// there are `several`.
#[must_use]
pub fn place_words(place: &ControllerLocation, several: bool) -> String {
    let how = if place.by_hand {
        Stands::ByHand
    } else {
        Stands::Found
    };
    let how = how.words();
    match (&place.projector, &place.surface_id) {
        (Some(projector), surface) => {
            let at = surface.as_ref().map(|s| format!(" at {s}"));
            let light = several.then(|| format!(", in projector {projector}'s light"));
            format!(
                "{how}{}{}",
                at.unwrap_or_default(),
                light.unwrap_or_default()
            )
        }
        (None, _) => format!(
            "{how}, outside every projector's light: it glows, and nothing is drawn round it"
        ),
    }
}

/// The line of a lamp's card that says what is known of where it stands.
fn stands_row(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    let place = editor.project.game.place_of(id);
    let (stands, _) = editor.lamp_stands(id, place);
    let several = editor.project.outputs.len() > 1;
    let mut words = match (stands, place) {
        (Stands::Found | Stands::ByHand, Some(place)) => place_words(place, several),
        (Stands::NotPlaced, _) => NOT_PLACED.to_string(),
        _ => stands.words().to_string(),
    };
    let live = editor.game.pads.live.get(id);
    if stands == Stands::ByHand && live.is_some_and(PadLive::is_in_hand) {
        words = format!("{words}. {STAND_IT_THERE}");
    }
    let colour = match stands {
        Stands::Moved => TEXT,
        Stands::Following => SIGNAL,
        _ => MUTED,
    };
    ui.label(RichText::new(words).small().color(colour));
}

/// Whether the card of the lamp `id` shows "Place it" at once, not only behind More.
pub(super) fn offers_place(editor: &Editor, id: &str) -> bool {
    let (stands, _) = editor.lamp_stands(id, editor.project.game.place_of(id));
    let live = editor.game.pads.live.get(id);
    stands.needs_a_place() || live.is_some_and(|l| l.trouble.is_some())
}

/// What a role is called on the card, and how strongly it shows.
fn role_pill(role: ControllerRole) -> (String, PillTone) {
    match role {
        ControllerRole::Player(_) | ControllerRole::ShowRemote => (role.label(), PillTone::Neutral),
        ControllerRole::RoomLamp => (LAMP.into(), PillTone::Signal),
        ControllerRole::Off => ("Not used".into(), PillTone::Neutral),
    }
}

/// A small button that says `text` and goes by the name `label` for a screen reader: every
/// card has the same words on its buttons, and each needs a name of its own.
///
/// `blocked` greys it out and says why when the pointer rests on it.
pub fn named_button(
    ui: &mut egui::Ui,
    blocked: Option<&str>,
    text: &str,
    label: &str,
) -> egui::Response {
    named_as(ui, blocked, egui::Button::new(text), label)
}

/// A [`named_button`] that takes something away.
pub fn named_danger(
    ui: &mut egui::Ui,
    blocked: Option<&str>,
    text: &str,
    label: &str,
) -> egui::Response {
    named_as(ui, blocked, crate::theme::danger(text), label)
}

fn named_as(
    ui: &mut egui::Ui,
    blocked: Option<&str>,
    button: egui::Button<'_>,
    label: &str,
) -> egui::Response {
    let enabled = blocked.is_none();
    let r = ui
        .add_enabled(enabled, button.small())
        .on_disabled_hover_text(blocked.unwrap_or_default());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    r
}

/// Why a button that changes the project does nothing while a show runs.
pub(super) fn show_runs(editor: &Editor) -> Option<&'static str> {
    editor.show_mode.then_some(SHOW_RUNS)
}

fn more_key(id: &str) -> egui::Id {
    egui::Id::unique(("lumap-pad-more", id))
}

/// Whether the rest of the card of `id` is open.
fn is_open(ctx: &egui::Context, id: &str) -> bool {
    ctx.data(|d| d.get_temp(more_key(id))).unwrap_or(false)
}

fn set_open(ctx: &egui::Context, id: &str, open: bool) {
    ctx.data_mut(|d| d.insert_temp(more_key(id), open));
}

/// Draws the card of `pad`; `alone` while it is the only controller and does everything.
pub fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
    pad: &PadView,
    alone: bool,
) {
    let live = editor.game.pads.live.get(&pad.id);
    let pressed = live.is_some_and(|l| l.is_pressed(Instant::now()));
    let light = live.and_then(|l| l.light).map_or([0; 3], |(rgb, _, _)| rgb);
    let edge = if pressed {
        Stroke::new(2.0, SIGNAL)
    } else {
        Stroke::new(1.0, LINE)
    };
    let card = egui::Frame::new()
        .fill(PANEL)
        .stroke(edge)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            head(ui, pad, light, pressed);
            shows_itself(ui, editor, &pad.id);
            if pad.role == ControllerRole::RoomLamp {
                stands_row(ui, editor, &pad.id);
            }
            warnings(ui, editor, pad);
            buttons(ui, editor, actions, pad, alone);
            if is_open(ui.ctx(), &pad.id) {
                pad_more::show(ui, editor, pad, alone);
            }
        });
    super::controller_menu::remember_pad_card(ui.ctx(), &pad.id, card.response.rect);
}

/// While it buzzes and blinks to show which one it is, its card says so and for how long.
fn shows_itself(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    if let Some((how, left)) = editor.identifying(id, Instant::now()) {
        let words = identifying_words(how, left);
        ui.label(RichText::new(words).small().color(SIGNAL));
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

/// "It is buzzing and blinking for 2 more seconds".
#[must_use]
pub fn identifying_words(how: &str, left: Duration) -> String {
    let seconds = left.as_millis().div_ceil(1000);
    let s = if seconds == 1 { "" } else { "s" };
    format!("It is {how} for {seconds} more second{s}")
}

/// What the pill says about a battery: only what is worth knowing while playing.
#[must_use]
pub fn battery_pill(state: &GamepadState) -> Option<(&'static str, PillTone)> {
    if state.is_low_battery() {
        Some(("Battery low", PillTone::Warning))
    } else {
        (state.battery == Some("Charging")).then_some(("Charging", PillTone::Neutral))
    }
}

/// The light it shows, its name, what it does, and a battery that is low or charging.
fn head(ui: &mut egui::Ui, pad: &PadView, light: [u8; 3], pressed: bool) {
    ui.horizontal_wrapped(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        let [r, g, b] = light;
        let p = ui.painter();
        p.circle_filled(dot.center(), 4.5, Color32::from_rgb(r, g, b));
        p.circle_stroke(dot.center(), 5.5, Stroke::new(1.0, MUTED));
        let name = egui::Label::new(RichText::new(&pad.label).strong())
            .truncate()
            .sense(Sense::click());
        if ui
            .add(name)
            .on_hover_text("Click to give it a name of its own")
            .clicked()
        {
            set_open(ui.ctx(), &pad.id, true);
            pad_more::ask_for_name(ui.ctx(), &pad.id);
        }
        let (role, tone) = role_pill(pad.role);
        crate::theme::pill_tone(ui, &role, tone);
        if let Some((words, tone)) = battery_pill(&pad.state) {
            let r = crate::theme::pill_tone(ui, words, tone);
            let name = format!("{}: {words}", pad.label);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
        }
        if pressed {
            crate::theme::pill_tone(ui, PRESSED, PillTone::Signal);
        }
    });
}

/// What is wrong with it, each with the way forward. They go by themselves when it is put
/// right.
fn warnings(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let lamp = pad.role == ControllerRole::RoomLamp;
    let warn = |ui: &mut egui::Ui, text: &str| {
        crate::theme::caution(ui, RichText::new(text).small());
    };
    if editor.pad_in_doubt(&pad.id) {
        doubt(ui, editor, pad);
    }
    if pad.state.is_low_battery() {
        warn(ui, if lamp { LOW_LAMP } else { LOW_BATTERY });
    }
    if !lamp {
        return;
    }
    let has_light = editor.light_link(&pad.id).is_some();
    let live = editor.game.pads.live.get(&pad.id);
    let trouble = live.and_then(|l| l.trouble.clone());
    let placed = editor.project.game.place_of(&pad.id).is_some();
    if !has_light && !placed {
        warn(ui, NO_LIGHT);
    } else if let Some(why) = trouble.filter(|_| has_light) {
        warn(ui, &why);
    }
}

/// "Place it": point the lamp `id`, called `name`, at its spot, or click there on the canvas.
pub(super) fn place_button(ui: &mut egui::Ui, editor: &mut Editor, id: &str, name: &str) {
    let blocked = if lamp_marks::placing(editor).as_deref() == Some(id) {
        Some(PLACING_NOW)
    } else {
        editor.placing_blocked()
    };
    if named_button(ui, blocked, PLACE_IT, &place_label(name))
        .on_hover_text(PLACE_HELP)
        .clicked()
    {
        editor.start_placing(id);
    }
}

/// Forgets the place of the lamp `id`, called `name`, and says how to get it back.
pub(super) fn clear_place(editor: &mut Editor, id: &str, name: &str) {
    if editor.unplace_lamp(id) {
        editor.status = format!("{name} has no place now. Undo brings it back.");
    }
}

/// Whether this is still the controller the show means, when nobody but a person can tell.
fn doubt(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let name = &pad.label;
    ui.horizontal_wrapped(|ui| {
        crate::theme::caution(ui, RichText::new(format!("Is this still {name}?")).small());
        if named_button(ui, None, "Yes", &format!("Yes, this is {name}")).clicked() {
            editor.vouch_for_pad(&pad.id);
        }
        let others: Vec<(String, String)> = editor
            .game
            .pads
            .pads
            .iter()
            .filter(|p| p.id != pad.id && !known_by_itself(&p.id))
            .map(|p| (p.id.clone(), p.label.clone()))
            .collect();
        for (id, other) in others {
            let text = format!("No, it is {other}");
            let label = format!("Swap {name} with {other}");
            if named_button(ui, show_runs(editor), &text, &label)
                .on_hover_text(
                    "The two change places: their names, their parts and where they stand",
                )
                .clicked()
            {
                editor.swap_pads(&pad.id, &id);
            }
        }
    });
}

/// What people do with it.
fn buttons(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
    pad: &PadView,
    alone: bool,
) {
    let name = pad.label.as_str();
    let lamp = pad.role == ControllerRole::RoomLamp;
    ui.horizontal_wrapped(|ui| {
        // Close together, so a player's three stay on one line and a lamp's four on two.
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 7.0;
        if lamp && offers_place(editor, &pad.id) {
            place_button(ui, editor, &pad.id, name);
        }
        if lamp && editor.light_link(&pad.id).is_some() {
            locate_button(ui, editor, actions, pad);
        }
        if pad.role.player().is_none()
            && named_button(ui, show_runs(editor), PLAY_WITH_IT, &play_label(name))
                .on_hover_text(
                    "It takes the next free player seat. A lamp's place is kept for when you \
                     put it back.",
                )
                .clicked()
        {
            editor.play_with_pad(&pad.id);
        }
        if !lamp && !alone {
            lamp_button(ui, editor, pad);
        }
        if named_button(
            ui,
            editor.project.blackout.then_some(IDENTIFY_BLACKOUT),
            "Identify",
            &identify_label(name),
        )
        .on_hover_text("It buzzes and its light blinks white while every other goes dark")
        .clicked()
        {
            editor.identify_pad(&pad.id);
        }
        let open = is_open(ui.ctx(), &pad.id);
        let words = if open { "Less" } else { "More" };
        if named_button(ui, None, words, &more_label(name, open)).clicked() {
            set_open(ui.ctx(), &pad.id, !open);
        }
    });
}

fn locate_button(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions, pad: &PadView) {
    let placed = editor.project.game.place_of(&pad.id).is_some();
    let busy = matches!(editor.game.beacon_view, Some(BeaconView::Running(_)));
    let words = if placed { "Locate again" } else { "Locate" };
    let blocked = if busy {
        Some("The camera is looking for a lamp now.")
    } else {
        show_runs(editor)
    };
    if named_button(ui, blocked, words, &locate_label(&pad.label))
        .on_hover_text(
            "Every other light goes dark for about a second while the camera looks for this one",
        )
        .clicked()
    {
        actions.locate_lamp = Some(pad.id.clone());
    }
}

pub(super) fn lamp_button(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let name = lamp_label(&pad.label);
    if named_button(ui, show_runs(editor), USE_AS_LAMP, &name)
        .on_hover_text(
            "It stands in the room as a prop: it glows with the show and lights the wall round \
             it. It does nothing in a game until you press Play with it.",
        )
        .clicked()
    {
        editor.bind_pad_role(&pad.id, ControllerRole::RoomLamp);
    }
}

/// What the card of a controller that is not here says.
#[must_use]
pub fn away_words(role: ControllerRole, flat: bool, placed: bool) -> String {
    let what = match role {
        ControllerRole::RoomLamp => "a lamp again".to_string(),
        ControllerRole::Off => "left out again".to_string(),
        _ => format!("{} again", role.label()),
    };
    let first = if flat {
        "Its battery ran out. Charge it and switch it on"
    } else {
        "Switch it on"
    };
    if placed {
        format!("{first}, and it is {what}, in the place it had.")
    } else {
        format!("{first}, and it is {what}.")
    }
}

/// The card of a controller the show has a part for that is not here.
pub fn away(ui: &mut egui::Ui, editor: &mut Editor, id: &str, role: ControllerRole) {
    let name = editor.pad_name(id);
    let flat = editor.game.pads.live.get(id).is_some_and(|l| l.low);
    let placed = role == ControllerRole::RoomLamp && editor.project.game.place_of(id).is_some();
    egui::Frame::new()
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Label::new(RichText::new(&name).color(MUTED)).truncate());
                crate::theme::pill_tone(ui, &role_pill(role).0, PillTone::Neutral);
                if flat {
                    crate::theme::pill_tone(ui, "Battery flat", PillTone::Warning);
                } else {
                    crate::theme::pill_tone(ui, "Away", PillTone::Neutral);
                }
            });
            ui.label(
                RichText::new(away_words(role, flat, placed))
                    .small()
                    .color(MUTED),
            );
            if role == ControllerRole::RoomLamp && !placed {
                place_button(ui, editor, id, &name);
            }
            if !editor.has_chosen_part(id) {
                // Only a player's seat is kept for it: there is nothing to forget.
                if named_button(ui, None, GIVE_AWAY, &give_away_label(&name))
                    .on_hover_text("The others move up a seat, and a game that waits goes on")
                    .clicked()
                {
                    editor.give_seat_away(id);
                }
                return;
            }
            if named_danger(
                ui,
                show_runs(editor),
                "Forget it",
                &format!("Forget {name}"),
            )
            .on_hover_text("The show has no part for it any more. Undo brings it back.")
            .clicked()
            {
                editor.forget_pad(id);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_away_controller_says_what_it_will_be_and_why_it_went() {
        assert_eq!(
            away_words(ControllerRole::RoomLamp, false, true),
            "Switch it on, and it is a lamp again, in the place it had."
        );
        assert_eq!(
            away_words(ControllerRole::Player(2), true, false),
            "Its battery ran out. Charge it and switch it on, and it is Player 2 again."
        );
    }

    #[test]
    fn a_lamps_place_is_said_in_words() {
        let mut place = ControllerLocation {
            camera_pos: [0.5, 0.5],
            projector: Some("left".into()),
            projector_pos: Some([0.5, 0.5]),
            stage_pos: [0.25, 0.5],
            surface_id: Some("shelf".into()),
            confidence: 1.0,
            by_hand: false,
        };
        let several = "Found by the camera at shelf, in projector left's light";
        assert_eq!(place_words(&place, true), several);
        assert_eq!(place_words(&place, false), "Found by the camera at shelf");
        place.surface_id = None;
        assert_eq!(
            place_words(&place, true),
            "Found by the camera, in projector left's light"
        );
        assert_eq!(place_words(&place, false), "Found by the camera");
        // One a person put there never passes for one the camera found.
        place.by_hand = true;
        assert_eq!(place_words(&place, false), "Placed by you");
        place.projector = None;
        assert!(place_words(&place, true).contains("outside every projector"));
    }
}
