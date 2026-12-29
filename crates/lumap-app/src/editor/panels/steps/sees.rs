//! Whether a camera sees the wall, on its card and wherever it is asked: the pill, the one
//! thing to do about it, what the camera is meant to look at, and the window that shows a
//! check while it runs and asks when a scan's camera sees nothing.

use super::super::{Actions, PanelState};
use super::camera_light::named_button;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::project::LooksAt;
use lumap_session::sighting::Sees;
use lumap_session::Editor;
use std::time::SystemTime;

/// The button that checks a camera.
pub const CHECK: &str = "Check now";
/// The window's title.
pub const TITLE: &str = "Does the camera see the wall?";
/// Starts the scan whatever the check says.
pub const ANYWAY: &str = "Scan anyway";
/// Starts the scan without waiting for the check.
pub const SKIP: &str = "Scan without the check";
/// Says that a camera is not there to see the wall.
pub const NOT_MEANT: &str = "It looks elsewhere on purpose";

/// Projectors as a sentence names them: a name in quotes, as "left" alone reads as a direction.
fn projectors_named(ids: &[String]) -> String {
    let quoted: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    let what = if ids.len() == 1 {
        "the projector"
    } else {
        "the projectors"
    };
    format!("{what} {}", quoted.join(" and "))
}

/// What the window is asked for while a check runs.
#[derive(Debug, Clone, PartialEq)]
pub struct SeesNow {
    /// The projector that shows the squares.
    pub projector: String,
    /// Projectors still to come.
    pub after: usize,
    /// How far it is, `0..=1`.
    pub progress: f32,
    /// A scan waits for it.
    pub before_scan: bool,
    /// How many cameras are compared, to find the one for the scan; 0 when one was chosen.
    pub compared: usize,
}

/// Why a scan has not started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeesAsk {
    /// The camera does not see these projectors.
    Unseen(Vec<String>),
    /// The camera is meant to look at something else.
    NotMeant(LooksAt),
}

/// What somebody answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeesAnswer {
    /// Stop, or do not scan.
    Stop,
    /// Scan whatever the check says.
    Anyway,
    /// Check again.
    Again,
    /// The camera looks at the wall now.
    Wall,
    /// The camera is not there to see the wall.
    NotMeant,
}

/// What the panels know of a check.
#[derive(Debug, Clone, Default)]
pub struct SeesUi {
    /// The check under way.
    pub now: Option<SeesNow>,
    /// What is asked before a scan.
    pub ask: Option<SeesAsk>,
    /// How many cameras were compared when none of them saw the projectors; 0 otherwise.
    pub none_of: usize,
    /// A scan compares the cameras first while nobody has chosen one.
    pub compares: bool,
    /// User turned off the controller buzz on **Got it** during **Aim it**.
    pub aim_buzz_off: bool,
}

/// The pill's tone.
const fn tone(sees: Sees) -> PillTone {
    match sees {
        Sees::All => PillTone::Signal,
        Sees::Part | Sees::Unsure => PillTone::Warning,
        Sees::No => PillTone::Danger,
        Sees::NotChecked => PillTone::Neutral,
    }
}

/// What a camera that is not there for the wall shows in place of an answer.
const fn watches(looks_at: LooksAt) -> &'static str {
    match looks_at {
        LooksAt::Wall => "Looks at the wall",
        LooksAt::People => "Watches the room",
        LooksAt::Desk => "Watches the desk",
    }
}

/// How long ago something was, in a few words.
fn ago(at: SystemTime) -> String {
    let mins = at.elapsed().map_or(0, |d| d.as_secs() / 60);
    match mins {
        0 => "just now".into(),
        1..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{} h ago", mins / 60),
        1440..=2879 => "yesterday".into(),
        _ => format!("{} days ago", mins / 1440),
    }
}

/// The pill alone, for the camera opened by `key`.
pub fn pill(ui: &mut egui::Ui, editor: &Editor, key: &str) {
    let looks_at = editor.project.camera.looks_at(key);
    if looks_at != LooksAt::Wall {
        theme::pill_tone(ui, watches(looks_at), PillTone::Neutral);
        return;
    }
    let sees = editor.sees_wall(key);
    let when = match editor.sees_checked(key) {
        Some(at) if sees == Sees::NotChecked => format!(
            "Checked {}. Since then the camera was moved, its picture was set up differently or \
             a projector changed.",
            ago(at)
        ),
        Some(at) => format!("Checked {}.", ago(at)),
        None => "Nobody has checked whether this camera sees the projectors' light.".into(),
    };
    let more = match editor.seen_delay(key) {
        Some(delay) => format!("{when} {:.1} s behind.", delay.as_secs_f64()),
        None => when,
    };
    theme::pill_tone(ui, sees.pill(), tone(sees)).on_hover_text(more);
}

/// On a camera's card: what it looks at, whether it sees the wall, and the check.
pub fn row(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions, (key, name): (&str, &str)) {
    let looks_at = editor.project.camera.looks_at(key);
    ui.horizontal_wrapped(|ui| {
        pill(ui, editor, key);
        if looks_at == LooksAt::Wall {
            let check = named_button(ui, CHECK, &format!("Check what {name} sees"));
            if check
                .on_hover_text(
                    "The projectors show large squares that swap for about 7 seconds each, \
                         and lumap looks for them in this camera's picture",
                )
                .clicked()
            {
                actions.check_sees = Some(key.to_string());
            }
            if editor.sees_wall(key) == Sees::No
                && named_button(ui, NOT_MEANT, &format!("{name} looks elsewhere on purpose"))
                    .on_hover_text("It watches the room: nothing is said about the wall again")
                    .clicked()
            {
                actions.looks_at = Some((key.to_string(), LooksAt::People));
            }
        }
    });
    if looks_at == LooksAt::Wall {
        for words in editor.sees_words(key) {
            ui.add(egui::Label::new(RichText::new(words).small()).wrap());
        }
    }
    ui.horizontal_wrapped(|ui| {
        let mut next = looks_at;
        let combo = egui::ComboBox::from_id_salt(("lumap-looks-at", key))
            .selected_text(next.label())
            .show_ui(ui, |ui| {
                for choice in LooksAt::ALL {
                    ui.selectable_value(&mut next, choice, choice.label());
                }
            })
            .response;
        combo.widget_info(|| {
            let called = format!("What {name} looks at");
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, called)
        });
        ui.label("Looks at");
        if next != looks_at {
            actions.looks_at = Some((key.to_string(), next));
        }
    });
}

/// The window of a check under way, or of what it found before a scan.
pub fn window(ctx: &egui::Context, state: &PanelState, actions: &mut Actions) {
    if state.sees.now.is_none() && state.sees.ask.is_none() {
        return;
    }
    egui::Window::new(TITLE)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(360.0)
        .show(ctx, |ui| {
            if let Some(now) = &state.sees.now {
                running(ui, now, actions);
            } else if let Some(ask) = &state.sees.ask {
                asking(ui, ask, state.sees.none_of, actions);
            }
        });
}

fn running(ui: &mut egui::Ui, now: &SeesNow, actions: &mut Actions) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
    ui.label(format!(
        "Large squares swap on {}. lumap looks for them in the camera's picture.",
        projectors_named(std::slice::from_ref(&now.projector))
    ));
    if now.compared > 1 {
        ui.label(format!(
            "It looks through your {} cameras at once. The one that sees the light largest is used \
             for the scan.",
            now.compared
        ));
    }
    ui.add(egui::ProgressBar::new(now.progress).desired_height(8.0));
    if now.after > 0 {
        let s = if now.after == 1 { "" } else { "s" };
        ui.label(
            RichText::new(format!("{} more projector{s} after this one.", now.after))
                .weak()
                .small(),
        );
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if now.before_scan && ui.button(SKIP).clicked() {
            actions.sees_answer = Some(SeesAnswer::Anyway);
        }
        if ui.button("Stop the check").clicked() {
            actions.sees_answer = Some(SeesAnswer::Stop);
        }
    });
}

fn asking(ui: &mut egui::Ui, ask: &SeesAsk, none_of: usize, actions: &mut Actions) {
    let mut answer = |ui: &mut egui::Ui, text: &str, means: SeesAnswer| {
        if ui.button(text).clicked() {
            actions.sees_answer = Some(means);
        }
    };
    match ask {
        SeesAsk::Unseen(projectors) => {
            let named = projectors_named(projectors);
            let unseen = if none_of > 1 {
                format!("None of your {none_of} cameras sees {named}.")
            } else {
                format!("The camera does not see {named}.")
            };
            ui.label(
                RichText::new(unseen)
                    .family(theme::strong_family())
                    .color(theme::LIVE),
            );
            ui.label(
                "Turn the camera to the wall where the projector shines. If the wall showed no \
                 swapping squares, switch the projector on and pick the input this computer is on.",
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                answer(ui, "Check again", SeesAnswer::Again);
                answer(ui, ANYWAY, SeesAnswer::Anyway);
                answer(ui, NOT_MEANT, SeesAnswer::NotMeant);
                answer(ui, "Not now", SeesAnswer::Stop);
            });
        }
        SeesAsk::NotMeant(looks_at) => {
            let what = match looks_at {
                LooksAt::Desk => "a desk",
                _ => "the room",
            };
            ui.label(format!(
                "This camera watches {what}. Turn it to the wall to scan."
            ));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                answer(ui, "It looks at the wall now", SeesAnswer::Wall);
                answer(ui, "Not now", SeesAnswer::Stop);
            });
        }
    }
}
