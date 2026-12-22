//! Quiet hours: the line that says the room is quiet and lifts it, wherever the room's switch
//! is, and the two times with the one thing that is let through, under Evening wind-down.

use crate::editor::panels::{finish_drag, with_term_extra};
use crate::editor::state::quiet::QuietState;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use crate::editor::Editor;
use crate::theme;
use eframe::egui::{self, RichText};
use lumap_core::last_light::ClockTime;

/// What the picker says while nothing is picked.
const NOTHING: &str = "Safety alerts only";

/// What the quiet does now, with the button that lifts it or takes that back. Nothing at all
/// while there is nothing to say.
pub(super) fn line(ui: &mut egui::Ui, editor: &mut Editor) {
    let state = editor.quiet_state();
    let (says, tip) = match &state {
        QuietState::Open => return,
        QuietState::NoClock => (
            "Quiet hours are not kept until the local time is known.".to_string(),
            "Between two times the room keeps itself dark and silent. Without a clock it cannot \
             tell when.",
        ),
        QuietState::Until(end) => (
            format!("Quiet until {end}"),
            "What comes by itself is held to a glow about as bright as the wall already is, and \
             sounds are off. Safety alerts, a show, a game and what you let through come as they \
             are.",
        ),
        QuietState::Asleep => (
            "Quiet while the room sleeps".to_string(),
            "Nothing lights or sounds by itself until the room wakes. Safety alerts wake it.",
        ),
        QuietState::Lifted(end) => (
            format!("Quiet hours lifted until {end}"),
            "Flashes, notices and sounds come as they do by day. Tomorrow night is quiet again.",
        ),
        QuietState::Show(end) => (
            format!("Quiet hours wait until {end}: a show, a game or the scene has the room"),
            "Nothing is held while a show runs, a game is played, or the scene you turned on in \
             the night stays on.",
        ),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(says).small().color(theme::TEXT))
            .on_hover_text(tip);
        if matches!(state, QuietState::Until(_)) {
            if ui
                .small_button("Lift it for tonight")
                .on_hover_text(
                    "Everything comes as it does by day until the quiet hours end. Ends by itself \
                     in the morning. OSC: /ambient/quiet 0",
                )
                .clicked()
                && !refuse_all_but_a_person(ui.ctx())
            {
                editor.lift_quiet_for_tonight();
            }
        } else if editor.quiet_is_lifted_by_hand()
            && ui
                .small_button("Quiet again")
                .on_hover_text("Keep the quiet hours again now. OSC: /ambient/quiet 1")
                .clicked()
        {
            editor.keep_quiet_again();
        }
    });
    if matches!(state, QuietState::Until(_) | QuietState::Asleep) {
        if let Some(held) = editor.quiet_held_line() {
            ui.label(RichText::new(held).small().color(theme::MUTED));
        }
    }
}

/// Whether the quiet hours are kept, their two times, and the one thing let through.
pub(super) fn settings(ui: &mut egui::Ui, editor: &mut Editor) {
    let quiet = editor.quiet_hours().sanitised();
    ui.add_space(4.0);
    let mut on = quiet.on;
    ui.horizontal_wrapped(|ui| {
        let switch = theme::toggle(ui, &mut on, "Quiet hours");
        let more = "On in every show until you turn it off.";
        if with_term_extra(switch, "Quiet hours", more).changed()
            && (on || !refuse_all_but_a_person(ui.ctx()))
        {
            editor.edit_quiet_hours(|q| q.on = on);
        }
        if on {
            time(ui, editor, "Quiet from", quiet.from, |q, t| q.from = t);
            time(ui, editor, "Quiet to", quiet.to, |q, t| q.to = t);
        }
    });
    if !on {
        small(
            ui,
            "Flashes, notices and sounds come at full strength at any hour.",
        );
        return;
    }
    if quiet.from == quiet.to {
        small(
            ui,
            "Both times are the same, so there are no quiet hours yet.",
        );
    }
    let mut picked = quiet.let_through.clone();
    let choices = editor.quiet_exceptions();
    let name = choices
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(&picked))
        .map_or(NOTHING, |(_, name)| name.as_str());
    egui::ComboBox::from_label("Let through")
        .selected_text(name)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut picked, String::new(), NOTHING);
            for (id, name) in &choices {
                ui.selectable_value(&mut picked, id.clone(), name.as_str());
            }
        })
        .response
        .on_hover_text(
            "One notification or outside call that comes as it does by day, such as the \
             doorbell. Safety alerts, marked under Focus / Do Not Disturb, always do.",
        );
    if picked != quiet.let_through {
        editor.edit_quiet_hours(|q| q.let_through = picked);
    }
    small(
        ui,
        "Flashes, notices, casts and lamps are held to a glow, and sounds and the companion's \
         voice are off. A show or a game is never held.",
    );
}

/// An hour and a minute, heard as `label` and `label, minute`.
fn time(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    label: &str,
    now: ClockTime,
    set: impl Fn(&mut lumap_core::quiet::QuietHours, ClockTime),
) {
    let (mut hour, mut minute) = (now.hour, now.minute);
    let name = ui.label(label);
    let h = ui
        .add(egui::DragValue::new(&mut hour).range(0..=23))
        .labelled_by(name.id)
        .on_hover_text("Hour (0 to 23)");
    let m = ui
        .add(
            egui::DragValue::new(&mut minute)
                .range(0..=59)
                .prefix(":")
                .custom_formatter(|v, _| format!("{v:02.0}")),
        )
        .on_hover_text("Minute (0 to 59)");
    let m = theme::named(m, &format!("{label}, minute"));
    for r in [h, m] {
        if r.changed() {
            editor.edit_quiet_hours_live(false, |q| set(q, ClockTime::new(hour, minute)));
        }
        finish_drag(editor, &r);
        if r.drag_stopped() || r.lost_focus() {
            editor.keep_room_ambient();
        }
    }
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}
