//! What each app's notifications may put on the wall, *Friends are here*, and what was missed.
//!
//! The list is this computer's (`this-computer.toml`), never the show's, so a choice makes no
//! step in Undo: *Put back* beside it does that. The lab and a phone that moves the pointer may
//! ask for less on the wall, never for more.

use crate::editor::panels::with_term_extra;
use crate::editor::state::private_here::AppManners;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::notice_manners::Shows;

/// The switch that drops every notification to a name.
const FRIENDS: &str = "Friends are here";
/// Opens the list from a banner, a glow or a piece's menu.
pub const OPEN: &str = "What each app may show...";
/// With more apps than this there is a field to find one, and the list scrolls by itself.
const MANY: usize = 8;

/// How far somebody's wish to see the list has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// The button was pressed: the Ambient workspace is to open.
    Now,
    /// It is opening: the list scrolls into view when it is drawn.
    OnTheWay,
}

fn asked_id() -> egui::Id {
    egui::Id::unique("notices-list-asked")
}

fn asked(ctx: &egui::Context) -> Option<Asked> {
    ctx.data(|d| d.get_temp(asked_id()))
}

/// Whether the Ambient workspace is to open for the list. Says so once.
pub fn take_ask(ctx: &egui::Context) -> bool {
    let now = asked(ctx) == Some(Asked::Now);
    if now {
        ctx.data_mut(|d| d.insert_temp(asked_id(), Asked::OnTheWay));
        ctx.request_repaint();
    }
    now
}

/// The switch, and until when it holds.
pub(super) fn friends(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal_wrapped(|ui| {
        let mut on = editor.friends_here();
        let switch = theme::toggle(ui, &mut on, FRIENDS);
        let more = "It ends by itself the next morning. Only this computer or a paired phone can end it. OSC: /ambient/friends 1";
        if with_term_extra(switch, FRIENDS, more).changed()
            && (on || !refuse_all_but_a_person(ui.ctx()))
        {
            editor.set_friends_here(on);
        }
        if let Some(until) = editor.friends_until_words() {
            small(
                ui,
                &format!("Only names on the wall, {until}. End it here or from a paired phone."),
            );
        }
    });
}

/// What did not reach the wall as it is, once, until somebody has read it.
pub(super) fn missed(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(line) = editor.missed_notices_line() else {
        return;
    };
    let from = editor.missed_notices_from();
    ui.horizontal_wrapped(|ui| {
        let said = ui.label(RichText::new(line).small().color(theme::TEXT));
        if !from.is_empty() {
            said.on_hover_text(from.join("\n"));
        }
        if ui
            .small_button("Got it")
            .on_hover_text("Clear this line. lumap keeps the numbers only, never what was said.")
            .clicked()
        {
            editor.clear_missed_notices();
        }
    });
}

/// The list of apps, each with its choice.
pub(super) fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    let frame = theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let apps = editor.notice_apps();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Notifications").strong());
            let new = apps.iter().filter(|a| a.shows.is_none()).count();
            if new > 0 {
                theme::pill_tone(ui, &format!("{new} to pick for"), PillTone::Neutral)
                    .on_hover_text("Apps nobody picked for yet. Each shows its name only.");
            }
            put_back(ui, editor);
        });
        small(
            ui,
            "What each app may put on the wall. A new app shows its name only, and a login code \
             is never shown. Kept on this computer for every show.",
        );
        if apps.is_empty() {
            use lumap_sources::live_input::notices::{NoticeFeed, SystemFeed};
            theme::empty_state(
                ui,
                "No app has sent anything yet",
                "Each app joins this list with its first notification while a notifications \
                 banner or glow is in the room.",
            );
            small(ui, SystemFeed.state().says());
            return;
        }
        list(ui, editor, &apps);
    });
    if asked(ui.ctx()).is_some() {
        ui.ctx().data_mut(|d| d.remove::<Asked>(asked_id()));
        frame.response.scroll_to_me(Some(egui::Align::Min));
    }
}

/// The last choice taken back, while there is one.
fn put_back(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(name) = editor.last_notice_choice().map(str::to_string) else {
        return;
    };
    let button = ui.small_button("Put back").on_hover_text(format!(
        "Give {name} the choice it had before. Undo does not reach this list."
    ));
    if theme::named(button, &format!("Put back the choice for {name}")).clicked()
        && !refuse_all_but_a_person(ui.ctx())
    {
        editor.put_back_notice_choice();
    }
}

fn list(ui: &mut egui::Ui, editor: &mut Editor, apps: &[AppManners]) {
    let mut find = String::new();
    if apps.len() > MANY {
        let id = ui.make_persistent_id("notices-find");
        find = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            let label = ui.label("Find an app");
            ui.add(egui::TextEdit::singleline(&mut find).desired_width(180.0))
                .labelled_by(label.id);
        });
        ui.data_mut(|d| d.insert_temp(id, find.clone()));
    }
    let wanted = find.trim().to_lowercase();
    let found: Vec<&AppManners> = apps
        .iter()
        .filter(|a| a.name.to_lowercase().contains(&wanted))
        .collect();
    if found.is_empty() {
        small(ui, "No app on the list has that in its name.");
        return;
    }
    // A few need no scrolling of their own. A scroll area keeps "scroll to me" to itself, so in
    // one a screen reader could not bring a row into view on the page.
    if found.len() <= MANY {
        for app in found {
            row(ui, editor, app);
        }
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("notices-list")
        .max_height(280.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for app in found {
                row(ui, editor, app);
            }
        });
}

fn row(ui: &mut egui::Ui, editor: &mut Editor, app: &AppManners) {
    ui.horizontal_wrapped(|ui| {
        if editor.focus_config().is_safety_source(&app.name) {
            ui.label(&app.name);
            small(
                ui,
                "always shows its words: it is one of your safety alert sources.",
            );
            return;
        }
        let now = app.shows.unwrap_or_default();
        let mut picked = now;
        let mut pressed = false;
        egui::ComboBox::new(("notice-app", &app.key), app.name.as_str())
            .selected_text(now.label())
            .show_ui(ui, |ui| {
                for shows in Shows::ALL {
                    pressed |= ui
                        .selectable_value(&mut picked, shows, shows.label())
                        .on_hover_text(tip(shows))
                        .clicked();
                }
            })
            .response
            .on_hover_text(tip(now));
        if app.shows.is_none() {
            theme::pill_tone(ui, "New", PillTone::Neutral)
                .on_hover_text("Nobody picked for it yet. Pick any of the three.");
        }
        // Picking what a new app shows already is a pick too: it is new no more.
        if pressed && (picked.is_less(now) || !refuse_all_but_a_person(ui.ctx())) {
            editor.choose_notice_app(&app.key, picked);
        }
    });
}

const fn tip(shows: Shows) -> &'static str {
    match shows {
        Shows::Words => "Its title, its words and its picture. Never a login code.",
        Shows::Name => "Its name when something comes, and nothing that was written.",
        Shows::Hidden => "Nothing, not even its name. A rule for it still runs, off the wall.",
    }
}

/// The button that opens the list, for where a banner or a glow is set up. True when pressed.
pub fn open_button(ui: &mut egui::Ui) -> bool {
    let pressed = ui
        .button(OPEN)
        .on_hover_text("Pick Words, Just the name or Not on the wall for each app, in Ambient.")
        .clicked();
    if pressed {
        ui.data_mut(|d| d.insert_temp(asked_id(), Asked::Now));
        ui.ctx().request_repaint();
    }
    pressed
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}
