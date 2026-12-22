//! What a show may do from this computer: the questions a show asks once it is open (a token or
//! safety alert sources an older file held, the addresses its rules want to call, the cameras
//! and the game it calls by itself), the same answers on the Smart Home & Webhooks card, where
//! they can be changed, and the access token's own row. The rules behind it are `lumap_session::state::private_here`.
//!
//! Only a person's click on these controls answers: the lab's is refused, and its answer says so,
//! and so is one that can be a phone's which has this computer's pointer.
//! Nothing is asked during a show.

use crate::editor::lab::plugin::{is_the_lab, refuse_the_lab};
use crate::editor::web_page_ui::{is_a_phone, refuse_all_but_a_person, PHONE_HANDS};
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::project::CameraKind;
use lumap_core::rules::Rule;
use lumap_core::smart_home::SmartHomeTarget;
use lumap_session::state::private_here::{
    plain_name, travels_in_clear, AskedAddress, Questions, Say, ShowCall, SAFETY,
};
use lumap_sources::live_input::camera::redact_url;
use std::collections::BTreeSet;

const LIVE: &str = "You can change these when the show is over.";

/// The window's heading.
pub const TITLE: &str = "This show asks for your say";
/// Keeps every answer in the window.
pub const SAVE: &str = "Save my choices";
/// Closes the window until a new call is held or the show is opened again.
pub const LATER: &str = "Ask me later";
/// Opens the window again from a rule that waits.
pub const NOW: &str = "Answer now";

/// Allows what was told no, or nobody has answered about.
pub const ALLOW: &str = "Allow";
/// Takes a yes back.
pub const STOP: &str = "Stop allowing";

/// Said of an answer that is not one show's.
const EVERY_SHOW: &str = "Your answer counts for every show on this computer.";

/// Said wherever a token would go out of the home over plain http.
const IN_CLEAR: &str = "It travels there unencrypted, so others on the way can read it: use an \
                        address inside your home network if you can.";

/// No show runs, and nothing else (`another` window among them) stands over the editor.
fn free_to_ask(editor: &Editor, another: bool) -> bool {
    !another && !editor.show_mode && editor.recovery.is_none() && editor.pending.is_none()
}

/// True while [`ask`] shows its window.
pub fn stands_open(editor: &Editor, another: bool) -> bool {
    free_to_ask(editor, another) && !editor.here_questions().is_empty()
}

/// The window, while the open show has something to ask and nothing else does: one question
/// with a box for each thing asked, all off, and one button.
pub fn ask(ctx: &egui::Context, editor: &mut Editor, another: bool) {
    if !free_to_ask(editor, another) {
        return;
    }
    let asked = editor.here_questions();
    if asked.is_empty() {
        return;
    }
    // Each show has its own ticks: one made for another show never carries over.
    let ticks = egui::Id::unique(("lumap-this-computer-ticks", &editor.path));
    let mut yes = ctx
        .data(|d| d.get_temp::<BTreeSet<String>>(ticks))
        .unwrap_or_default();
    let (mut save, mut later) = (false, false);
    let screen = ctx.content_rect();
    let modal = egui::Modal::new(egui::Id::unique("lumap-this-computer-asks"))
        .frame(theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width((screen.width() - 48.0).clamp(240.0, 480.0));
            ui.heading(TITLE);
            ui.label(
                "Tick what it may do on this computer. Nothing is sent or allowed until you press \
                 Save my choices, and what you leave unticked stays off.",
            );
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 220.0).clamp(120.0, 440.0))
                .show(ui, |ui| boxes(ui, &asked, &mut yes));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let ready = !is_a_phone(ctx);
                save = ui
                    .add_enabled_ui(ready, |ui| theme::primary_button(ui, SAVE))
                    .inner
                    .on_disabled_hover_text(PHONE_HANDS)
                    .clicked();
                later = ui
                    .button(LATER)
                    .on_hover_text("Everything stays off until you answer.")
                    .clicked();
            });
            // Below them, so that no button moves under a pointer.
            if is_a_phone(ctx) {
                ui.label(PHONE_HANDS);
            }
        });
    save = save && !refuse_all_but_a_person(ctx);
    later |= !save && modal.should_close();
    if save {
        // Kept or not, they count now: the status line says for how long.
        editor.answer_here(&asked, &yes);
    }
    if save || later {
        ctx.data_mut(|d| d.remove::<BTreeSet<String>>(ticks));
        if later {
            editor.ask_here_later();
        }
    } else {
        ctx.data_mut(|d| d.insert_temp(ticks, yes));
    }
}

/// A box for `key`, and the small print under it.
fn tick(ui: &mut egui::Ui, yes: &mut BTreeSet<String>, key: &str, text: &str, small: &str) {
    ui.add_space(6.0);
    let mut on = yes.contains(key);
    // The address is part of its name, so two alike are told apart by ear.
    let shown = ui.checkbox(&mut on, text);
    if theme::named(shown, &format!("{text}. {small}")).changed()
        && !refuse_all_but_a_person(ui.ctx())
    {
        if on {
            yes.insert(key.to_string());
        } else {
            yes.remove(key);
        }
    }
    ui.indent(("why", key), |ui| {
        ui.add(egui::Label::new(RichText::new(small).weak().small()).wrap());
    });
}

fn boxes(ui: &mut egui::Ui, asked: &Questions, yes: &mut BTreeSet<String>) {
    for address in &asked.addresses {
        let small = format!(
            "{}. Tick it if this is yours. {EVERY_SHOW}",
            address.explains
        );
        tick(ui, yes, &address.key, &address.does, &small);
    }
    for call in &asked.calls {
        let small = small_print(call);
        tick(ui, yes, &call.key, &call.does, &small);
    }
    for token in &asked.tokens {
        let replaces = if token.replaces {
            " This computer already has another token for that address: ticking this replaces it."
        } else {
            ""
        };
        let clear = if token.in_clear {
            format!(" {IN_CLEAR}")
        } else {
            String::new()
        };
        let was = yes.contains(&token.key);
        tick(
            ui,
            yes,
            &token.key,
            &format!("Keep the access token for {} on this computer", token.name),
            &format!(
                "The show's file holds it, for {}.{clear} Leave it unticked and lumap forgets it: tick \
                 it if this is your own show, or you will have to paste a token again.{replaces} \
                 Either way it leaves the file the next time the show is saved. Copies already \
                 shared still hold it, so make a new token in Home Assistant.",
                token.address
            ),
        );
        // One address has one token.
        if !was && yes.contains(&token.key) {
            let others = asked.tokens.iter().filter(|t| t.address == token.address);
            for other in others.filter(|t| t.key != token.key) {
                yes.remove(&other.key);
            }
        }
    }
    if !asked.safety.is_empty() {
        tick(
            ui,
            yes,
            SAFETY,
            "Let its safety alerts reach the wall during Focus",
            &format!(
                "From {}. Tick only if you know every one, such as your smoke alarm.",
                asked.safety.join(", ")
            ),
        );
    }
}

/// What a call acts on, what goes with it, what makes it and where it goes.
fn small_print(call: &ShowCall) -> String {
    let acts = if call.acts_on.is_empty() {
        String::new()
    } else {
        format!("{}. ", call.acts_on)
    };
    let token = match (call.uses_token, call.in_clear) {
        (true, true) => format!("Uses the access token kept on this computer. {IN_CLEAR} "),
        (true, false) => "Uses the access token kept on this computer. ".into(),
        (false, _) => String::new(),
    };
    format!("{acts}{token}{} ({})", makers(call), call.call)
}

/// Which rules and wall buttons make a call, the first few by name.
fn makers(call: &ShowCall) -> String {
    let named: Vec<&str> = call.from.iter().take(3).map(String::as_str).collect();
    let more = call.from.len() - named.len();
    let named = named.join(", ");
    if more == 0 {
        format!("For {named}")
    } else {
        format!("For {named} and {more} more")
    }
}

/// On a rule's card: that it waits for a yes, or was told no. True when the person pressed
/// [`NOW`]. Nothing for a rule that is off or may call all it wants to.
pub fn rule_notice(ui: &mut egui::Ui, editor: &Editor, rule: &Rule) -> bool {
    if !rule.enabled {
        return false;
    }
    let calls = editor.rule_calls(rule);
    if let Some(call) = calls.iter().find(|c| c.say == Say::Unanswered) {
        let mut pressed = false;
        ui.horizontal_wrapped(|ui| {
            theme::pill_tone(ui, "Waiting for you", PillTone::Warning);
            if editor.show_mode {
                ui.label(
                    RichText::new(format!("{}: lumap asks after the show.", call.does)).small(),
                );
            } else {
                ui.label(RichText::new(&call.does).small());
                let name = format!("{NOW}: {}", plain_name(&rule.name));
                pressed = theme::named(ui.small_button(NOW), &name).clicked();
            }
        });
        return pressed;
    }
    if let Some(call) = calls.iter().find(|c| c.say == Say::No) {
        ui.label(
            RichText::new(format!(
                "You said no to: {}. Allow it under Smart Home & Webhooks.",
                call.does
            ))
            .weak()
            .small(),
        );
    }
    false
}

/// Where something the show calls by itself is shown: that it waits for a yes, or was told no,
/// with the button that changes that. `name` is what it is called there. True while it is not
/// called, when nothing else need be said of it.
fn address_notice(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    asked: Option<AskedAddress>,
    name: &str,
) -> bool {
    let Some(asked) = asked.filter(|a| a.say != Say::Yes) else {
        return false;
    };
    let waits = asked.say == Say::Unanswered;
    let mut pressed = false;
    ui.horizontal_wrapped(|ui| {
        if waits {
            theme::pill_tone(ui, "Waiting for you", PillTone::Warning);
        } else {
            theme::pill_tone(ui, "Not allowed", PillTone::Neutral);
        }
        if editor.show_mode {
            let when = if waits {
                "Nothing is sent to it: lumap asks after the show."
            } else {
                "You said no to it. You can change that when the show is over."
            };
            ui.label(RichText::new(when).small());
            return;
        }
        let button = if waits { NOW } else { ALLOW };
        let called = format!("{button}: {}", plain_name(name));
        pressed = theme::named(ui.small_button(button), &called).clicked();
    });
    ui.add(egui::Label::new(RichText::new(&asked.explains).weak().small()).wrap());
    if pressed && waits {
        editor.ask_here_now();
    } else if pressed && !refuse_all_but_a_person(ui.ctx()) {
        editor.allow_address(&asked);
    }
    true
}

/// [`address_notice`] for the camera opened by the key `device`. Never for one of this
/// computer's own.
pub fn camera_notice(ui: &mut egui::Ui, editor: &mut Editor, device: &str, name: &str) -> bool {
    let asked = editor.asked_camera(device);
    address_notice(ui, editor, asked, name)
}

/// [`address_notice`] for where the game's messages go.
pub fn game_notice(ui: &mut egui::Ui, editor: &mut Editor) -> bool {
    let asked = editor.asked_game();
    address_notice(ui, editor, asked, "the game's messages")
}

/// A camera's address was typed in lumap's own fields, or picked from those it found: a
/// person's doing is a yes to it, the lab's or a phone's is asked about.
pub fn camera_typed(ctx: &egui::Context, editor: &mut Editor, camera: &CameraKind) {
    if is_a_person(ctx) {
        editor.camera_typed_here(camera);
    }
}

/// True when what is typed or picked now is surely a person's doing at this computer.
pub fn is_a_person(ctx: &egui::Context) -> bool {
    !is_the_lab(ctx) && !is_a_phone(ctx)
}

/// `answer`, given by a press on this frame, when it counts: a yes only from a person here, a no
/// from a phone that has the pointer too.
fn counts<T>(ctx: &egui::Context, answer: Option<(T, bool)>) -> Option<(T, bool)> {
    let (about, yes) = answer?;
    let refused = if yes {
        refuse_all_but_a_person(ctx)
    } else {
        refuse_the_lab(ctx)
    };
    (!refused).then_some((about, yes))
}

/// One address on the card: what a yes does, where it goes, and the buttons that change it.
fn address_row(ui: &mut egui::Ui, asked: &AskedAddress, answer: &mut Option<(AskedAddress, bool)>) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        say_pill(ui, asked.say);
        ui.label(&asked.does);
        let button = if asked.say == Say::Yes { STOP } else { ALLOW };
        let places: Vec<String> = asked.calls.iter().map(|a| redact_url(a)).collect();
        let name = format!("{button} {}", places.join(" and "));
        if theme::named(ui.small_button(button), &name).clicked() {
            *answer = Some((asked.clone(), asked.say != Say::Yes));
        }
    });
    let small = format!("{}. {EVERY_SHOW}", asked.explains);
    ui.add(egui::Label::new(RichText::new(small).weak().small()).wrap());
}

fn say_pill(ui: &mut egui::Ui, say: Say) {
    let (said, tone) = match say {
        Say::Yes => ("Allowed", PillTone::Signal),
        Say::No => ("Not allowed", PillTone::Neutral),
        Say::Unanswered => ("Waiting for you", PillTone::Warning),
    };
    theme::pill_tone(ui, said, tone);
}

/// One call on the card: what it does, where it goes, and the buttons that change the answer.
fn call_row(ui: &mut egui::Ui, call: &ShowCall, answer: &mut Option<(ShowCall, bool)>) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        say_pill(ui, call.say);
        ui.label(&call.does);
        let named = |ui: &mut egui::Ui, label: &str| {
            let name = format!("{label} {}. {}", call.call, call.acts_on);
            theme::named(ui.small_button(label), name.trim_end_matches(". ")).clicked()
        };
        if call.say != Say::Yes && named(ui, ALLOW) {
            *answer = Some((call.clone(), true));
        }
        if call.say == Say::Yes && named(ui, STOP) {
            *answer = Some((call.clone(), false));
        }
    });
    ui.add(egui::Label::new(RichText::new(small_print(call)).weak().small()).wrap());
}

/// On the Smart Home & Webhooks card: every call the show can make, and every camera and game it
/// calls by itself, with its answer.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    let calls = editor.show_calls();
    let addresses = editor.show_addresses();
    if calls.is_empty() && addresses.is_empty() {
        return;
    }
    theme::section_header(ui, "What this show may call");
    if editor.show_mode {
        ui.label(RichText::new(LIVE).weak().small());
    }
    let mut answer = None;
    let mut address = None;
    ui.add_enabled_ui(!editor.show_mode, |ui| {
        for asked in &addresses {
            address_row(ui, asked, &mut address);
        }
        for call in &calls {
            call_row(ui, call, &mut answer);
        }
    })
    .response
    .on_disabled_hover_text(LIVE);
    match counts(ui.ctx(), answer) {
        Some((call, true)) => {
            editor.allow_call(&call);
        }
        Some((call, false)) => {
            editor.refuse_call(&call);
        }
        None => {}
    }
    match counts(ui.ctx(), address) {
        Some((asked, true)) => {
            editor.allow_address(&asked);
        }
        Some((asked, false)) => {
            editor.refuse_address(&asked);
        }
        None => {}
    }
}

/// The access token of `target`: a field to paste a new one in, and a button to forget the one
/// kept. The kept token itself is never put in a widget.
pub fn token_row(ui: &mut egui::Ui, editor: &mut Editor, target: &SmartHomeTarget) {
    // The address as kept: the row above may hold a key typed on this very frame.
    let kept = editor.smart_home_target_here(&target.id);
    let clear = kept.as_ref().is_some_and(|t| travels_in_clear(&t.url));
    let has = kept.is_some_and(|t| editor.with_token_here(t).has_token());
    let id = ui.make_persistent_id(("smart-home-token", &target.id));
    let mut draft = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.label("Access token (kept on this computer)");
        let field = ui.add(
            egui::TextEdit::singleline(&mut draft)
                .password(true)
                .desired_width((ui.available_width() - 12.0).clamp(120.0, 260.0))
                .hint_text(if has {
                    "Paste another to replace it"
                } else {
                    "Paste long-lived access token"
                }),
        );
        let name = format!("Access token {}", target.id);
        field.widget_info(move || {
            egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, name.clone())
        });
        if field.changed() && refuse_all_but_a_person(ui.ctx()) {
            draft.clear();
        }
        // The lab taking the keyboard away is not the person leaving a token half typed.
        if field.lost_focus() && !draft.trim().is_empty() && is_a_person(ui.ctx()) {
            editor.keep_smart_home_token(&target.id, &draft);
            draft.clear();
        }
        ui.data_mut(|d| {
            if draft.is_empty() {
                d.remove::<String>(id);
            } else {
                d.insert_temp(id, draft);
            }
        });
        if has {
            theme::pill_tone(ui, "Token saved (hidden)", PillTone::Signal);
            let forget = theme::named(
                crate::theme::danger_button_small(ui, "Forget token"),
                &format!("Forget token {}", target.id),
            );
            if forget.clicked() && !refuse_all_but_a_person(ui.ctx()) {
                editor.forget_smart_home_token(&target.id);
            }
        }
    });
    ui.label(
        RichText::new(
            "The token is for this address only and is never in a show you save or send. A token \
             a show held before is still in its old file and in every copy shared.",
        )
        .weak()
        .small(),
    );
    if clear {
        ui.label(
            RichText::new(
                "This address is outside your home network and not encrypted: others on the way \
                 could read a token sent there.",
            )
            .small(),
        );
    }
    if has && !editor.here_is_private() {
        ui.label(
            RichText::new(
                "Your settings folder is outside your user folder, so other people who use this \
                 computer may be able to read the token.",
            )
            .small(),
        );
    }
}

/// Takes what the card's fields say of `target`: a person's words are a yes to the address they
/// typed, the lab's or a phone's are an edit like any other, asked about.
pub fn edit_target(
    ctx: &egui::Context,
    editor: &mut Editor,
    commit: bool,
    target: SmartHomeTarget,
) {
    if is_a_person(ctx) {
        editor.type_smart_home_target(commit, target);
    } else {
        editor.update_smart_home_target_live(commit, target);
    }
}

/// Adds a target from the card's own button, as [`edit_target`] takes its fields.
pub fn add_target(ctx: &egui::Context, editor: &mut Editor, target: SmartHomeTarget) {
    if is_a_person(ctx) {
        editor.add_typed_smart_home_target(target);
    } else {
        editor.add_smart_home_target(target);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "smart_home_calls_tests.rs"]
mod tests;
