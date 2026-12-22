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
use eframe::egui::style::ScrollAnimation;
use eframe::egui::{self, Align, RichText};
use lumap_core::notice_manners::Shows;

/// The switch that drops every notification to a name.
const FRIENDS: &str = "Friends are here";
/// Opens the list from a banner, a glow or a piece's menu.
pub const OPEN: &str = "What each app may show...";
/// From this many apps on there is a field to find one.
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
        let more = "It ends by itself the next morning. OSC: /ambient/friends 1";
        if with_term_extra(switch, FRIENDS, more).changed()
            && (on || !refuse_all_but_a_person(ui.ctx()))
        {
            editor.set_friends_here(on);
        }
        if let Some(until) = editor.friends_until_words() {
            small(ui, &format!("Only names on the wall, {until}."));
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
        frame.response.scroll_to_me(Some(Align::Min));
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
    let area = egui::ScrollArea::vertical()
        .id_salt("notices-list")
        .max_height(280.0)
        .show_viewport(ui, |ui, shown| {
            ui.set_width(ui.available_width());
            let mut wanted = None;
            for app in found {
                let asks = asks_for_view(ui);
                let rect = row(ui, editor, app);
                if asks_for_view(ui) < asks {
                    wanted = Some(rect);
                }
            }
            wanted.map(|rect| bring_into_list(ui, rect, shown))
        });
    // The list keeps the ask to itself, so the page is asked here.
    if let Some(rect) = area.inner {
        ui.scroll_to_rect_animation(rect, Some(Align::Center), ScrollAnimation::none());
    }
}

/// How many asks to scroll something into view (a screen reader's) no widget has taken yet.
fn asks_for_view(ui: &egui::Ui) -> usize {
    let is_ask = |e: &&egui::Event| {
        matches!(e, egui::Event::AccessKitActionRequest(r)
            if r.action == egui::accesskit::Action::ScrollIntoView)
    };
    ui.input(|i| i.events.iter().filter(is_ask).count())
}

/// Scrolls the list to the row at `rect` and returns where on the page the row will then be.
/// `shown` is the part of the rows the list shows now. egui's own answer to the ask measures
/// the list by what the page shows of it, which is wrong while the list is off the page.
fn bring_into_list(ui: &egui::Ui, rect: egui::Rect, shown: egui::Rect) -> egui::Rect {
    let rows = ui.min_rect();
    let most = (rows.height() - shown.height()).max(0.0);
    let to = (rect.center().y - rows.top() - shown.height() / 2.0).clamp(0.0, most);
    // egui puts this point in the middle of the visible part: the list then starts at `to`.
    let middle = rows.top() + to + ui.clip_rect().height() / 2.0;
    ui.scroll_to_rect_animation(
        egui::Rect::from_pos(egui::pos2(rect.center().x, middle)),
        Some(Align::Center),
        ScrollAnimation::none(),
    );
    rect.translate(egui::vec2(0.0, shown.top() - to))
}

/// One app and its choice; returns where it is. Its ids are its own, whatever else is listed.
fn row(ui: &mut egui::Ui, editor: &mut Editor, app: &AppManners) -> egui::Rect {
    let own = egui::UiBuilder::new().scope_id(ui.make_persistent_id(("notice-row", &app.key)));
    ui.scope_builder(own, |ui| choice(ui, editor, app))
        .response
        .rect
}

fn choice(ui: &mut egui::Ui, editor: &mut Editor, app: &AppManners) {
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
