//! The line that offers a show's shared windows again when it opens: which window each would
//! use, one press for all that were found, and what to do about the others. It is said once and
//! is no box over the work. Nothing is shared until a person presses.

use super::web_page_ui::short;
use super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::state::screens_back::{WaitingWindow, Way};
use std::time::Duration;

/// How often the line looks at the list of windows again.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// The rows scroll from here on, so many windows never push the work off the screen.
const ROWS_HIGH: f32 = 112.0;

/// What a press asks for.
enum Press {
    ShowAll,
    LookAgain,
    LeaveOff,
    Open(String),
    Choose(String),
    PasteLink(String),
}

/// The line, while there is something to offer.
pub(super) fn strip(ui: &mut egui::Ui, editor: &mut Editor) {
    let back = &editor.screens.back;
    if back.rows().is_empty() {
        return;
    }
    if back.is_listing() {
        ui.ctx().request_repaint_after(LOOK_EVERY);
    }
    let mut press = None;
    egui::Panel::top("lumap-windows-back")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                press = head(ui, back.rows(), back.had(), back.is_listing());
            });
            egui::ScrollArea::vertical()
                .id_salt("lumap-windows-back-rows")
                .max_height(ROWS_HIGH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for one in back.rows() {
                        ui.horizontal(|ui| {
                            if let Some(asked) = row(ui, one) {
                                press = Some(asked);
                            }
                        });
                    }
                });
        });
    if let Some(press) = press {
        act(editor, press);
    }
}

fn act(editor: &mut Editor, press: Press) {
    let done = match press {
        Press::ShowAll => editor.show_windows_again().map(|_| ()),
        Press::Open(id) => editor.open_waiting_window(&id),
        Press::LookAgain => {
            editor.look_for_windows_again();
            Ok(())
        }
        Press::LeaveOff => {
            editor.leave_windows_off();
            Ok(())
        }
        Press::Choose(id) => {
            editor.choose_waiting_window(&id);
            Ok(())
        }
        Press::PasteLink(id) => {
            editor.paste_waiting_page(&id);
            Ok(())
        }
    };
    if let Err(why) = done {
        editor.problem(why);
    }
}

/// What the show had on the wall, and the buttons for all of it.
fn head(ui: &mut egui::Ui, rows: &[WaitingWindow], had: usize, listing: bool) -> Option<Press> {
    let mut press = None;
    let what = if rows.iter().all(|r| r.way == Way::Display) {
        "display"
    } else {
        "window"
    };
    ui.label(if had == 1 {
        format!("This show had a {what} on the wall.")
    } else {
        format!("This show had {had} {what}s on the wall.")
    });
    let ready = rows
        .iter()
        .filter(|r| matches!(r.way, Way::Ready(_)))
        .count();
    if listing {
        let text = if rows.len() == 1 {
            "Show it again"
        } else if ready == 0 || ready == rows.len() {
            "Show them again"
        } else {
            "Show what was found"
        };
        let button = ui
            .add_enabled(ready > 0, egui::Button::new(text))
            .on_hover_text("Puts the windows named here on the wall now.")
            .on_disabled_hover_text("No window to show was found yet.");
        if button.clicked() {
            press = Some(Press::ShowAll);
        }
    }
    if rows.iter().any(|r| r.way == Way::Resting)
        && ui
            .button("Look again")
            .on_hover_text("Looks for the windows of this show for two minutes.")
            .clicked()
    {
        press = Some(Press::LookAgain);
    }
    let leave = if rows.len() == 1 {
        "Leave it off"
    } else {
        "Leave them off"
    };
    if ui
        .button(leave)
        .on_hover_text(
            "Hides this line until the show is opened again. \"Show it\" beside a surface's \
             content still brings one back.",
        )
        .clicked()
    {
        press = Some(Press::LeaveOff);
    }
    if rows.iter().any(|r| r.way == Way::NotKnown) {
        ui.label(
            RichText::new(
                "What was not shared on this computer before is never found by itself: choose \
                 the window yourself.",
            )
            .weak(),
        );
    }
    press
}

/// One window: its name, what can be done, and the window it would use.
fn row(ui: &mut egui::Ui, one: &WaitingWindow) -> Option<Press> {
    let called = if one.called.is_empty() {
        "Screen".to_string()
    } else {
        short(&one.called)
    };
    ui.label(RichText::new(called.as_str()).strong());
    let program = short(&one.program);
    let id = || one.id.clone();
    // Buttons before the words, so a long title is cut and never pushes them out.
    let press = match &one.way {
        Way::Looking | Way::Ready(_) | Way::Resting => None,
        Way::Minimised(_) => button(ui, "Open it", &called).then(|| Press::Open(id())),
        Way::Which => button(ui, "Choose which", &called).then(|| Press::Choose(id())),
        Way::Closed => button(ui, "Choose another", &called).then(|| Press::Choose(id())),
        Way::Page => button(ui, "Paste its link", &called).then(|| Press::PasteLink(id())),
        Way::NotKnown | Way::NotListed => {
            button(ui, "Choose its window", &called).then(|| Press::Choose(id()))
        }
        Way::Display => button(ui, "Choose its display", &called).then(|| Press::Choose(id())),
    };
    let says: String = match &one.way {
        Way::Looking => "Looking for its window...".into(),
        Way::Ready(_) | Way::NotKnown | Way::Resting => String::new(),
        Way::Minimised(_) => "Minimised, so it has no picture yet:".into(),
        Way::Which => format!("lumap cannot tell which {program} window it was."),
        Way::Closed => {
            format!("{program} has no window open. Start it, and its window is offered here.")
        }
        Way::Page => "It was a web page. lumap does not keep its link.".into(),
        Way::Display => "It was a whole display.".into(),
        Way::NotListed => "The open windows cannot be listed here just now.".into(),
    };
    if !says.is_empty() {
        ui.add(egui::Label::new(RichText::new(says).weak()).truncate());
    }
    if let Way::Ready(w) | Way::Minimised(w) = &one.way {
        // The title alone, so that the lab can take it out of what it tells.
        ui.add(egui::Label::new(w.title.as_str()).truncate());
    }
    press
}

/// A small button whose name for a screen reader says which window it is for.
fn button(ui: &mut egui::Ui, text: &str, called: &str) -> bool {
    let button = ui.small_button(text);
    let name = format!("{text}: {called}");
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
    button.clicked()
}
