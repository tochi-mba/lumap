//! What lumap is not sure of about a projector's display, asked beside the line about the wall
//! (every workspace and the live bar have it), with the one press that puts it right.

use super::panels::steps::setup::display_name;
use super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::displays::{DisplayAsk, Doubt};

/// Why the press that moves a picture waits.
const WAITS: &str = "A show is running, and the picture would jump. Stop the show first.";

/// The questions, one line each, with their answers.
pub(super) fn show(ui: &mut egui::Ui, editor: &mut Editor) {
    for ask in editor.screens.displays.asks().to_vec() {
        question(ui, editor, &ask);
    }
}

/// The question in words.
fn words(editor: &Editor, ask: &DisplayAsk) -> String {
    let id = &ask.output;
    let called = |name: &str| called(editor, name);
    match &ask.doubt {
        Doubt::NotHere { .. } => {
            format!("The display of {id} is not here. Turn its projector on, or use another one.")
        }
        Doubt::OtherSocket { on, .. } => format!(
            "{id} is on {}: the same projector, on another connection than last time.",
            called(on)
        ),
        Doubt::NewDisplay { on, .. } => format!(
            "{id} is on {}, which is not the projector of last time.",
            called(on)
        ),
        Doubt::LookAlike {
            with: Some(with), ..
        } => format!("Two displays look the same: check {id} and {with}."),
        Doubt::LookAlike { on, .. } => format!(
            "{id} is on {}, and another display looks the same.",
            called(on)
        ),
        Doubt::OtherShape { now, .. } => format!(
            "The display of {id} has another shape now, {}×{}. Black bars keep the picture as it \
             was.",
            now.0, now.1
        ),
    }
}

/// The press that puts it right, and what it does; `None` when there is nothing to press.
fn press(editor: &Editor, ask: &DisplayAsk) -> Option<(String, String)> {
    let id = &ask.output;
    let elsewhere = |free: Option<&str>| {
        let name = called(editor, free?);
        Some((
            format!("Move {id} to {name}"),
            format!("The picture of {id} goes to {name}, now and next time"),
        ))
    };
    match &ask.doubt {
        Doubt::NotHere { free } => {
            let name = called(editor, free);
            Some((
                format!("Put {id} on {name}"),
                format!("The picture of {id} starts on {name}, now and next time"),
            ))
        }
        Doubt::LookAlike {
            with: Some(with), ..
        } => Some((
            format!("Swap {id} and {with}"),
            format!("The picture of {id} and the picture of {with} change places"),
        )),
        Doubt::OtherSocket { free, .. }
        | Doubt::NewDisplay { free, .. }
        | Doubt::LookAlike { free, .. } => elsewhere(free.as_deref()),
        Doubt::OtherShape { .. } => Some((
            "Use the whole display".into(),
            "The picture fills the display. It moves on the wall, so scan the room again after it"
                .into(),
        )),
    }
}

/// The answer that changes nothing, and what it does.
fn leave(ask: &DisplayAsk) -> (&'static str, &'static str) {
    match &ask.doubt {
        Doubt::NotHere { .. } => (
            "Leave it",
            "Its picture starts by itself when its own display is there",
        ),
        Doubt::OtherShape { .. } => (
            "Leave it",
            "Keep the black bars around the picture, as they are now",
        ),
        Doubt::LookAlike { with: Some(_), .. } => (
            "They are right",
            "Each picture is on its own projector: remember both",
        ),
        _ => (
            "It is right",
            "The picture is on its projector: remember it",
        ),
    }
}

/// A display's name in plain words.
fn called(editor: &Editor, name: &str) -> String {
    editor
        .screens
        .displays
        .display(name)
        .map_or_else(|| name.to_string(), display_name)
}

fn question(ui: &mut egui::Ui, editor: &mut Editor, ask: &DisplayAsk) {
    ui.label(RichText::new(words(editor, ask)).color(crate::theme::WARNING));
    if let Some((label, does)) = press(editor, ask) {
        let button = if matches!(ask.doubt, Doubt::NotHere { .. }) {
            crate::theme::primary_button(ui, &label)
        } else {
            ui.add_enabled(editor.may_answer_display(ask), egui::Button::new(label))
                .on_disabled_hover_text(WAITS)
        };
        if button.on_hover_text(does).clicked() && editor.answer_display(ask) {
            editor.status = done(editor, ask);
        }
    }
    let (label, does) = leave(ask);
    let left = ui.button(label).on_hover_text(does);
    if crate::theme::named(left, &format!("{label}: {}", ask.output)).clicked() {
        editor.display_is_right(ask);
    }
}

/// What the press did.
fn done(editor: &Editor, ask: &DisplayAsk) -> String {
    let id = &ask.output;
    match &ask.doubt {
        Doubt::LookAlike {
            with: Some(with), ..
        } => format!("{id} and {with} changed places."),
        Doubt::OtherShape { .. } => {
            format!("{id} fills its display. Scan the room again, so everything fits.")
        }
        _ => {
            let on = editor
                .project
                .output(id)
                .and_then(|o| o.placement.as_ref())
                .map_or_else(String::new, |p| called(editor, &p.monitor));
            format!("{id} is on {on} now.")
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "display_ask_tests.rs"]
mod tests;
