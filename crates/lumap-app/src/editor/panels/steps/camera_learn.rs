//! Camera learn on the Camera card: say whether it is a sign or a zone, get ready, do it three
//! times, and say whether what lumap saw is what you meant. Only a yes ties it to anything, and
//! nothing in the show happens meanwhile.

use super::super::super::Editor;
use super::try_hand::HandNews;
use eframe::egui::{self, RichText};
use lumap_core::camlearn::{starts_a_recording, CamLearn, LearnStep, Taught, GET_READY, TIMES};
use lumap_core::cammap::CamKey;
use lumap_core::midimap::MidiMode;
use lumap_core::project::Zone;
use lumap_session::hand_sight::HandSight;
use lumap_session::plain_words::address;
use std::time::Duration;

/// Teaches a sign of the hand.
pub const A_SIGN: &str = "A hand sign";
/// Teaches a zone.
pub const A_ZONE: &str = "Moving in a zone";
/// Forgets what was seen and starts over.
pub const DO_IT_AGAIN: &str = "Do it again";
/// Ends it with nothing learned.
pub const CANCEL: &str = "Cancel camera learn";
/// The status while lumap waits for the answer.
pub const ASKS: &str = "I saw it three times. Is it the right one? Say so on the Camera card, in \
                        Perform, Control.";
/// Why the three buttons are greyed out for a recording.
pub const NO_RECORDING: &str =
    "The camera cannot start a recording. Use R or the Recording card instead.";
/// Why "Learn as fader" is greyed out for Blackout.
pub const NO_BLACKOUT_FADER: &str =
    "Blackout is on or off, not a fader. Use Learn as button or Learn as switch.";

/// The button that says yes to `key`.
pub fn yes(key: &CamKey) -> String {
    format!("Yes, {}", name(key))
}

/// The button that says it was `key` instead.
pub fn no_it_was(key: &CamKey) -> String {
    format!("No, it was {}", name(key))
}

/// A zone's own name, or what a sign is called.
pub fn name(key: &CamKey) -> String {
    match key {
        CamKey::Zone { zone } => zone.clone(),
        CamKey::Gesture { gesture } => gesture.label().to_string(),
    }
}

/// Starts teaching what shall drive the parameter `target`.
pub fn start(editor: &mut Editor, target: &str, mode: MidiMode) {
    let zones = editor.project.camera.zones.iter().any(Zone::is_valid);
    editor.cam_learn = Some(CamLearn::new(target, mode, zones));
    editor.status = format!(
        "Teach what does {} on the Camera card, in Perform, Control.",
        address(target)
    );
}

/// The buttons that start it for the parameter `target`.
pub fn buttons(ui: &mut egui::Ui, editor: &mut Editor, target: &str) {
    let recording = starts_a_recording(target);
    let blackout = lumap_core::camlearn::is_blackout(target);
    ui.horizontal(|ui| {
        for (what, mode) in [
            ("Learn as fader", MidiMode::Fader),
            ("Learn as button", MidiMode::Button),
            ("Learn as switch", MidiMode::Switch),
        ] {
            let blocked_reason = if recording {
                Some(NO_RECORDING)
            } else if blackout && mode == MidiMode::Fader {
                Some(NO_BLACKOUT_FADER)
            } else {
                None
            };
            if ui
                .add_enabled(blocked_reason.is_none(), egui::Button::new(what))
                .on_hover_text(
                    "Then do it three times: move in a zone, or make a sign with your hand. When \
                     you say yes, it does what is chosen above",
                )
                .on_disabled_hover_text(blocked_reason.unwrap_or_default())
                .clicked()
            {
                start(editor, target, mode);
            }
        }
    });
    if recording {
        ui.label(RichText::new(NO_RECORDING).weak().small());
    } else if blackout {
        ui.label(RichText::new(NO_BLACKOUT_FADER).weak().small());
    }
}

/// What was pressed while something is taught.
enum Answer {
    Teach(Taught),
    Again,
    Yes(CamKey),
    Cancel,
}

/// The teaching itself, while there is one; `hand` says whether signs can be read here.
pub fn teaching(ui: &mut egui::Ui, editor: &mut Editor, hand: Option<&HandNews>) {
    let Some(learn) = editor.cam_learn.clone() else {
        return;
    };
    // It counts pictures, so it keeps up with the camera.
    ui.ctx().request_repaint_after(Duration::from_millis(100));
    ui.horizontal_wrapped(|ui| {
        crate::theme::pill(ui, "learning", true);
        ui.label(format!("for {}", address(&learn.address)));
    });
    let mut answer = match learn.step() {
        LearnStep::Choose => choose(ui, hand),
        LearnStep::GetReady(left) => {
            if left < GET_READY {
                told(ui, &format!("Get ready. It counts in {} s.", left.ceil()));
            } else {
                told(ui, "Get ready. It starts with the camera's first picture.");
            }
            None
        }
        LearnStep::Doing(times) => {
            told(
                ui,
                &format!("Do it now, three times. Seen {times} of {TIMES}."),
            );
            None
        }
        LearnStep::Ask(key) => ask(ui, key, &learn.others()),
    };
    if ui.button(CANCEL).clicked() {
        answer = Some(Answer::Cancel);
    }
    match answer {
        None => {}
        Some(Answer::Cancel) => editor.cam_learn = None,
        Some(Answer::Yes(key)) => tie(editor, key),
        Some(Answer::Teach(what)) => {
            if let Some(learn) = &mut editor.cam_learn {
                learn.teach(what);
            }
        }
        Some(Answer::Again) => {
            if let Some(learn) = &mut editor.cam_learn {
                learn.again();
            }
        }
    }
}

/// A line of the teaching, read aloud when it changes.
fn told(ui: &mut egui::Ui, words: &str) {
    let line = ui.label(RichText::new(words).family(crate::theme::strong_family()));
    line.ctx.accesskit_node_builder(line.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

fn choose(ui: &mut egui::Ui, hand: Option<&HandNews>) -> Option<Answer> {
    let blocked = hand
        .map(|news| &news.sight)
        .filter(|sight| matches!(sight, HandSight::Off | HandSight::Missing(_)));
    let why = blocked.map(HandSight::words).unwrap_or_default();
    let mut answer = None;
    told(ui, "What will you do?");
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(blocked.is_none(), egui::Button::new(A_SIGN))
            .on_hover_text("Whatever moves in a zone meanwhile is not taken for it")
            .on_disabled_hover_text(why)
            .clicked()
        {
            answer = Some(Answer::Teach(Taught::Sign));
        }
        if ui
            .button(A_ZONE)
            .on_hover_text("Walk into it and out again, three times")
            .clicked()
        {
            answer = Some(Answer::Teach(Taught::Zone));
        }
    });
    answer
}

fn ask(ui: &mut egui::Ui, key: &CamKey, others: &[&CamKey]) -> Option<Answer> {
    let mut answer = None;
    told(
        ui,
        &format!("I saw {} {TIMES} times. Is that it?", name(key)),
    );
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, &yes(key)).clicked() {
            answer = Some(Answer::Yes(key.clone()));
        }
        for other in others {
            if ui.button(no_it_was(other)).clicked() {
                answer = Some(Answer::Yes((*other).clone()));
            }
        }
        if ui
            .button(DO_IT_AGAIN)
            .on_hover_text("Forgets what it saw, and starts over from the beginning")
            .clicked()
        {
            answer = Some(Answer::Again);
        }
    });
    answer
}

/// Ties `key` to what is being taught, as one undo step.
fn tie(editor: &mut Editor, key: CamKey) {
    let Some(learn) = editor.cam_learn.take() else {
        return;
    };
    if let CamKey::Zone { zone } = &key {
        if !editor.project.camera.zones.iter().any(|z| z.id == *zone) {
            editor.status = format!("The zone {zone} is gone. Nothing was learned.");
            return;
        }
    }
    let label = key.label();
    let tied = editor.edit_named("Camera learn", move |p| {
        p.camera.map.learn(key, &learn.address, learn.mode);
    });
    if tied {
        editor.status = format!("Learned: {label}");
    }
}
