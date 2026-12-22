//! *This is a new room*: the File menu's way to tell lumap it has been carried somewhere else,
//! so the room it was in keeps its ambient scene and this one starts with none.

use super::super::Editor;
use super::Actions;
use eframe::egui;

/// The File menu's entry.
pub const MENU: &str = "This is a new room...";
/// The name field's label.
pub const FIELD: &str = "What do you call this room?";
/// The button that makes the room.
pub const USE: &str = "Use this name";
/// The button that leaves everything as it is, and what Escape does.
pub const LEAVE: &str = "Not a new room";
/// What the menu says of a show with no room chosen.
pub const NONE_CHOSEN: &str = "Room: none chosen";
/// Why the entry is greyed out during a show.
pub const NOT_LIVE: &str = "Stop the show first: the room does not change while it is live.";

/// What is asked while the sheet is up.
#[derive(Clone, Default)]
struct Ask {
    name: String,
    problem: Option<String>,
}

fn id() -> egui::Id {
    egui::Id::unique("lumap-new-room-ask")
}

fn choice() -> egui::Id {
    egui::Id::unique("lumap-put-show-in-room")
}

/// What puts a show with no room chosen in the room called `name`.
pub fn put_in(name: &str) -> String {
    format!("Put this show in {name}")
}

/// The File menu's lines: the room this show is in, and the way to say it is a new one.
pub fn menu(ui: &mut egui::Ui, editor: &Editor) {
    let Some(room) = editor.room() else {
        return;
    };
    if editor.rooms.waits {
        ui.weak(NONE_CHOSEN);
        for room in editor.known_rooms() {
            let put = ui
                .add_enabled(!editor.show_mode, egui::Button::new(put_in(&room.name)))
                .on_hover_text(
                    "This show's ambient scene is then that room's, and changes to it are kept there",
                )
                .on_disabled_hover_text(NOT_LIVE);
            if put.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(choice(), room.id));
                ui.close();
            }
        }
    } else {
        ui.weak(format!("Room: {}", room.name));
    }
    let entry = ui
        .add_enabled(!editor.show_mode, egui::Button::new(MENU))
        .on_hover_text(
            "lumap was carried to another room: that room gets an ambient scene of its own, \
             and this one keeps its scene",
        )
        .on_disabled_hover_text(NOT_LIVE);
    if entry.clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(id(), Some(Ask::default())));
        ui.close();
    }
}

fn asked(ctx: &egui::Context) -> Option<Ask> {
    ctx.data(|d| d.get_temp::<Option<Ask>>(id())).flatten()
}

/// True while the sheet is up. During a show it waits, and takes no key from the show.
pub fn is_open(ctx: &egui::Context, editor: &Editor) -> bool {
    !editor.show_mode && asked(ctx).is_some()
}

/// Leaves everything as it is: what Escape does.
pub fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(id(), None::<Ask>));
}

/// The sheet that asks the new room's name. Never on a projector: it is a modal of the editor.
pub fn sheet(ctx: &egui::Context, editor: &mut Editor, actions: &mut Actions) {
    if let Some(room) = ctx.data_mut(|d| d.remove_temp::<String>(choice())) {
        editor.put_show_in(&room);
    }
    // A room that could not be made: the same question again, with the reason.
    if let Some((name, why)) = editor.rooms.refused.take() {
        let problem = Some(why);
        ctx.data_mut(|d| d.insert_temp(id(), Some(Ask { name, problem })));
    }
    let Some(mut ask) = asked(ctx) else {
        return;
    };
    // A show that went live while it was asked (from a phone, say): the question waits for it.
    if editor.show_mode {
        return;
    }
    let here = editor.room().map(|r| r.name.clone()).unwrap_or_default();
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("lumap-new-room"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading("This is a new room");
            ui.add_space(4.0);
            ui.label(format!(
                "lumap keeps an ambient scene for each room. {here} keeps its scene as it is, \
                 and the new room starts with an empty show."
            ));
            ui.add_space(8.0);
            let label = ui.label(FIELD);
            let field = ui.add(
                egui::TextEdit::singleline(&mut ask.name)
                    .hint_text("Living room")
                    .desired_width(f32::INFINITY),
            );
            let field = field.labelled_by(label.id);
            // Before the field takes the keyboard back: with it, it has lost nothing.
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if let Some(problem) = &ask.problem {
                ui.colored_label(crate::theme::LIVE, problem);
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, USE).clicked() || entered {
                    answer = Some(true);
                }
                if ui.button(LEAVE).clicked() {
                    answer = Some(false);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if answer == Some(true) {
        ask.problem = editor.room_name_problem(&ask.name);
        if ask.problem.is_none() {
            actions.new_room = Some(ask.name.trim().to_string());
        }
    }
    let done = answer == Some(false) || actions.new_room.is_some();
    ctx.data_mut(|d| d.insert_temp(id(), (!done).then_some(ask)));
}
