//! What a show may do from this computer: the questions a show asks once it is open (a token or
//! safety alert sources an older file held, the addresses its rules want to call), the same
//! answers on the Smart Home & Webhooks card, where they can be changed, and the access token's
//! own row. The rules behind it are `lumap_session::state::private_here`.
//!
//! Only a person's click on these controls answers: the lab's is refused, and its answer says so.
//! Nothing is asked during a show.

use crate::editor::lab::plugin::{is_the_lab, refuse_the_lab};
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::rules::Rule;
use lumap_core::smart_home::SmartHomeTarget;
use lumap_session::state::private_here::{
    plain_name, travels_in_clear, Questions, Say, ShowCall, SAFETY,
};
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
                save = theme::primary_button(ui, SAVE).clicked();
                later = ui
                    .button(LATER)
                    .on_hover_text("Everything stays off until you answer.")
                    .clicked();
            });
        });
    save = save && !refuse_the_lab(ctx);
    later |= !save && modal.should_close();
    if save && editor.answer_here(&asked, &yes) || later {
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
    if theme::named(shown, &format!("{text}. {small}")).changed() && !refuse_the_lab(ui.ctx()) {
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

/// One call on the card: what it does, where it goes, and the buttons that change the answer.
fn call_row(ui: &mut egui::Ui, call: &ShowCall, answer: &mut Option<(ShowCall, bool)>) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let (said, tone) = match call.say {
            Say::Yes => ("Allowed", PillTone::Signal),
            Say::No => ("Not allowed", PillTone::Neutral),
            Say::Unanswered => ("Waiting for you", PillTone::Warning),
        };
        theme::pill_tone(ui, said, tone);
        ui.label(&call.does);
        let named = |ui: &mut egui::Ui, label: &str| {
            let name = format!("{label} {}. {}", call.call, call.acts_on);
            theme::named(ui.small_button(label), name.trim_end_matches(". ")).clicked()
        };
        if call.say != Say::Yes && named(ui, "Allow") {
            *answer = Some((call.clone(), true));
        }
        if call.say == Say::Yes && named(ui, "Stop allowing") {
            *answer = Some((call.clone(), false));
        }
    });
    ui.add(egui::Label::new(RichText::new(small_print(call)).weak().small()).wrap());
}

/// On the Smart Home & Webhooks card: every call the show can make, with its answer.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    let calls = editor.show_calls();
    if calls.is_empty() {
        return;
    }
    theme::section_header(ui, "What this show may call");
    if editor.show_mode {
        ui.label(RichText::new(LIVE).weak().small());
    }
    let mut answer = None;
    ui.add_enabled_ui(!editor.show_mode, |ui| {
        for call in &calls {
            call_row(ui, call, &mut answer);
        }
    })
    .response
    .on_disabled_hover_text(LIVE);
    match answer.filter(|_| !refuse_the_lab(ui.ctx())) {
        Some((call, true)) => {
            editor.allow_call(&call);
        }
        Some((call, false)) => {
            editor.refuse_call(&call);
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
        if field.changed() && refuse_the_lab(ui.ctx()) {
            draft.clear();
        }
        // The lab taking the keyboard away is not the person leaving a token half typed.
        if field.lost_focus() && !draft.trim().is_empty() && !is_the_lab(ui.ctx()) {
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
                ui.small_button("Forget token"),
                &format!("Forget token {}", target.id),
            );
            if forget.clicked() && !refuse_the_lab(ui.ctx()) {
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
/// typed, the lab's are an edit like any other, asked about.
pub fn edit_target(
    ctx: &egui::Context,
    editor: &mut Editor,
    commit: bool,
    target: SmartHomeTarget,
) {
    if is_the_lab(ctx) {
        editor.update_smart_home_target_live(commit, target);
    } else {
        editor.type_smart_home_target(commit, target);
    }
}

/// Adds a target from the card's own button, as [`edit_target`] takes its fields.
pub fn add_target(ctx: &egui::Context, editor: &mut Editor, target: SmartHomeTarget) {
    if is_the_lab(ctx) {
        editor.add_smart_home_target(target);
    } else {
        editor.add_typed_smart_home_target(target);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "smart_home_calls_tests.rs"]
mod tests;
