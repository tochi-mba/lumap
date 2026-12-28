//! The one list of what can be put up to set a projector up: four cards, each named by the
//! question it answers, and four plain pictures for work that takes longer. Rig's picker, a
//! projector card's right-click, the Library, the output menu and the command list all read it.
//!
//! A card is over the show for a moment and is never saved. A plain picture is kept with the
//! projector until it is taken off. One thing is up on a projector at a time.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::project::{Output, Overlay};
use lumap_session::state::tool_stage::ToolKind;
use lumap_sources::cards::Card;

/// Something to put on a projector while it is set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// A card, over the show until it is taken off.
    Card(Card),
    /// A plain picture that the show keeps for this projector.
    Kept(Overlay),
}

/// Everything there is to choose, in the order it is listed. A show may hold one of the
/// pictures that are not here any more: it is shown and named as before until it is taken off.
pub const CHOICES: [Choice; 8] = [
    Choice::Card(Card::Straight),
    Choice::Card(Card::Sharp),
    Choice::Card(Card::DarkAndBright),
    Choice::Card(Card::Colours),
    Choice::Kept(Overlay::Grid),
    Choice::Kept(Overlay::GreySteps),
    Choice::Kept(Overlay::BlendCheck),
    Choice::Kept(Overlay::Black),
];

/// Why the test pattern controls are greyed out in show mode.
pub const NOT_IN_SHOW: &str =
    "Test patterns never show in show mode. Leave show mode to put one up.";
/// Why they are greyed out without a projector.
pub const NO_PROJECTOR: &str = "Add a projector in Rig first.";

impl Choice {
    /// Its name everywhere: a card's question, or what the picture is.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Card(card) => card.question(),
            Self::Kept(overlay) => overlay.label(),
        }
    }

    /// Its name in a sentence.
    fn said(self) -> String {
        match self {
            Self::Card(card) => ToolKind::Card(card).label().to_string(),
            Self::Kept(overlay) => overlay.label().to_string(),
        }
    }

    /// What it is for.
    #[must_use]
    pub fn about(self) -> &'static str {
        match self {
            Self::Card(card) => card.about(),
            Self::Kept(Overlay::GreySteps) => {
                "Steps from black to white, for matching two projectors where they meet."
            }
            Self::Kept(Overlay::BlendCheck) => {
                "Plain white, for looking at the seam between two projectors."
            }
            Self::Kept(Overlay::Black) => "Nothing at all, for seeing the room's own light.",
            Self::Kept(_) => {
                "Plain lines over your show, kept until you take them off, for lining a projector \
                 up."
            }
        }
    }
}

/// What a picker calls a choice: its own name, or Off for none.
#[must_use]
pub fn label(choice: Option<Choice>) -> &'static str {
    choice.map_or("Off", Choice::label)
}

/// What is up on projector `id`: a card there, on all of it or on a surface, or the picture the
/// show keeps for it.
#[must_use]
pub fn up_on(editor: &Editor, id: &str) -> Option<Choice> {
    if let Some(ToolKind::Card(card)) = editor
        .tool_up()
        .filter(|up| up.projector == id)
        .map(|up| up.kind)
    {
        return Some(Choice::Card(card));
    }
    editor.project.output(id)?.overlay.map(Choice::Kept)
}

/// Puts `choice` on a projector in place of whatever is up there: another choice, a card (which
/// blacks out every other projector, so it comes off wherever it is), or a picture a wall check
/// or the lab left behind. A card changes nothing in the show, and choosing what is already on
/// leaves nothing to undo.
pub fn choose(editor: &mut Editor, id: &str, choice: Option<Choice>) {
    if let Some(Choice::Card(card)) = choice {
        editor.enter_tool_stage(id, ToolKind::Card(card));
        return;
    }
    if choice.is_some() || editor.tool_up().is_some_and(|up| up.projector == id) {
        editor.exit_tool_stage();
    }
    if matches!(&editor.scan_pattern, Some((on, _)) if on == id) {
        editor.scan_pattern = None;
    }
    let overlay = choice.and_then(|c| match c {
        Choice::Kept(overlay) => Some(overlay),
        Choice::Card(_) => None,
    });
    if editor
        .project
        .output(id)
        .is_some_and(|o| o.overlay != overlay)
    {
        editor.set_overlay(id, overlay);
    }
}

/// The projector a card goes on when nobody pointed at one: where a card is already, the
/// selected projector or the one of the selected surface, one whose window is open, or the first.
#[must_use]
pub fn projector_for(editor: &Editor) -> Option<String> {
    use super::super::super::Selection;
    let chosen = match &editor.selection {
        Selection::Output(id) => Some(id.clone()),
        Selection::Surface { id, .. } => editor.project.surface(id).map(|s| s.output.clone()),
        _ => None,
    };
    let there = |id: &String| editor.project.output(id).is_some();
    editor
        .tool_up()
        .map(|up| up.projector.clone())
        .or_else(|| chosen.filter(there))
        .or_else(|| editor.open_outputs.iter().find(|id| there(id)).cloned())
        .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
}

/// Why no card can be put up now, or `None` when one can.
#[must_use]
pub fn why_not(editor: &Editor) -> Option<&'static str> {
    if editor.show_mode {
        Some(NOT_IN_SHOW)
    } else if editor.project.outputs.is_empty() {
        Some(NO_PROJECTOR)
    } else {
        None
    }
}

/// The four cards as switches, for the output menu.
pub fn card_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let projector = projector_for(editor);
    let blocked = why_not(editor);
    let up = projector.as_deref().and_then(|id| up_on(editor, id));
    let on = match &projector {
        Some(id) => format!("Test cards, on projector {id}"),
        None => "Test cards".to_string(),
    };
    ui.label(RichText::new(on).small().color(crate::theme::MUTED));
    ui.horizontal_wrapped(|ui| {
        for card in Card::ALL {
            let pressed = ui
                .add_enabled(
                    blocked.is_none(),
                    crate::theme::Switch::toggle(up == Some(Choice::Card(card)), card.question()),
                )
                .on_hover_text(card.about())
                .on_disabled_hover_text(blocked.unwrap_or_default())
                .clicked();
            if let Some(id) = projector.as_deref().filter(|_| pressed) {
                editor.toggle_tool_stage(id, ToolKind::Card(card));
            }
        }
    });
}

/// Beside the line about the wall while a card is up: the next question, and whether it covers
/// the projector or only the selected surface.
pub fn card_buttons(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(up) = editor.tool_up().cloned() else {
        return;
    };
    let ToolKind::Card(card) = up.kind else {
        return;
    };
    if ui
        .button("Next card")
        .on_hover_text(format!(
            "Puts up {} in its place",
            ToolKind::Card(card.next()).label()
        ))
        .clicked()
    {
        editor.next_tool();
    }
    if up.surface.is_some() {
        if ui
            .button("On the whole projector")
            .on_hover_text("The card fills the projector's picture")
            .clicked()
        {
            editor.enter_tool_stage(&up.projector, up.kind);
        }
        return;
    }
    let selected = editor.selected_surfaces().into_iter().find(|id| {
        editor
            .project
            .surface(id)
            .is_some_and(|s| s.output == up.projector)
    });
    if let Some(surface) = selected {
        if ui
            .button(format!("Only on {surface}"))
            .on_hover_text("The card takes this surface's shape, with black round it")
            .clicked()
        {
            editor.enter_tool_on_surface(&surface, up.kind);
        }
    }
}

/// Calibration, in a projector's settings: the one test pattern picker, the gamma match
/// shortcut, and what is up with its way out.
pub(super) fn section(ui: &mut egui::Ui, editor: &mut Editor, id: &str, output: &Output) {
    crate::theme::section_header(ui, "Calibration");
    let usable = !editor.show_mode;
    let up = up_on(editor, id);
    let greys = Choice::Kept(Overlay::GreySteps);
    let matching = up == Some(greys);
    let mut chosen: Option<Option<Choice>> = None;
    ui.horizontal_wrapped(|ui| {
        picker(ui, up, usable, |choice| chosen = Some(choice));
        if ui
            .add_enabled(
                usable,
                crate::theme::Switch::toggle(matching, "Match the greys"),
            )
            .on_hover_text(
                "Grey steps on this projector; match them across the seam with Alt+[ and Alt+]. \
                 Press again to take them away",
            )
            .on_disabled_hover_text(NOT_IN_SHOW)
            .clicked()
        {
            chosen = Some((!matching).then_some(greys));
        }
    });
    if let Some(choice) = chosen {
        choose(editor, id, choice);
    }
    if let Some(choice) = up.filter(|_| usable) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} is on this projector.", choice.said())).small());
            if ui.small_button("Take it away").clicked() {
                choose(editor, id, None);
            }
        });
    } else {
        ui.label(
            RichText::new("A test pattern stays up until you take it away. It never shows live.")
                .weak()
                .small(),
        );
    }
    let window_open = editor.open_outputs.iter().any(|open| open == id);
    if usable && output.overlay.is_some() && !window_open {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(
                    "This projector's window is closed, so the pattern is not on the wall yet.",
                )
                .weak()
                .small(),
            );
            if ui
                .small_button("Open its window")
                .on_hover_text("Puts the pattern on the wall")
                .clicked()
            {
                editor.toggle_output_window(id);
            }
        });
    }
}

/// The picker, showing `up`. `choose` is called with what is chosen in it.
fn picker(
    ui: &mut egui::Ui,
    up: Option<Choice>,
    usable: bool,
    mut choose: impl FnMut(Option<Choice>),
) {
    let picker = ui
        .add_enabled_ui(usable, |ui| {
            egui::ComboBox::from_label("Test pattern")
                .selected_text(label(up))
                .height(340.0)
                .show_ui(ui, |ui| {
                    let mut last = None;
                    for choice in std::iter::once(None).chain(CHOICES.map(Some)) {
                        let kept = matches!(choice, Some(Choice::Kept(_)));
                        if kept && last == Some(false) {
                            ui.separator();
                        }
                        last = Some(kept);
                        let row = ui.selectable_label(up == choice, label(choice));
                        let row = match choice {
                            Some(choice) => row.on_hover_text(choice.about()),
                            None => row,
                        };
                        if row.clicked() {
                            choose(choice);
                        }
                    }
                })
                .response
        })
        .inner
        .on_hover_text(
            "A picture on this projector that shows whether it is straight, sharp and the right \
             colours, or helps you match it to its neighbour. Off takes it away.",
        )
        .on_disabled_hover_text(NOT_IN_SHOW);
    // The name on the control's own node as well as through the label beside it: the lab looks
    // a control up by the name on its node when it points at what it is doing.
    ui.ctx()
        .accesskit_node_builder(picker.id, |node| node.set_label("Test pattern"));
}

#[cfg(test)]
mod tests {
    use super::super::super::super::Selection;
    use super::*;
    use lumap_core::project::demo_project;
    use std::sync::Arc;

    fn editor() -> Editor {
        Editor::new(demo_project(), None)
    }

    #[test]
    fn the_list_is_four_questions_and_four_pictures_and_nothing_twice() {
        assert_eq!(label(None), "Off");
        assert_eq!(
            CHOICES.map(Choice::label),
            [
                "Is it straight?",
                "Is it sharp?",
                "Dark and bright?",
                "Are the colours right?",
                "Grid",
                "Grey steps",
                "Blend check (white)",
                "Black",
            ]
        );
        for card in Card::ALL {
            assert!(CHOICES.contains(&Choice::Card(card)), "{card:?}");
        }
        for choice in CHOICES {
            assert!(!choice.about().is_empty(), "{choice:?}");
        }
    }

    #[test]
    fn a_picture_no_longer_offered_is_still_named_and_taken_off() {
        let mut e = editor();
        for old in [Overlay::Crosshair, Overlay::Bars, Overlay::Checker] {
            assert!(!CHOICES.contains(&Choice::Kept(old)));
            e.set_overlay("left", Some(old));
            assert_eq!(label(up_on(&e, "left")), old.label());
            choose(&mut e, "left", None);
            assert_eq!(up_on(&e, "left"), None);
        }
    }

    #[test]
    fn a_card_chosen_changes_nothing_in_the_show_and_what_was_kept_comes_back() {
        let mut e = editor();
        choose(&mut e, "left", Some(Choice::Kept(Overlay::Grid)));
        let (show, undo) = (e.project.clone(), e.history.undo_len());
        choose(&mut e, "left", Some(Choice::Card(Card::Sharp)));
        assert_eq!(up_on(&e, "left"), Some(Choice::Card(Card::Sharp)));
        assert_eq!(up_on(&e, "right"), None);
        assert_eq!((e.project.clone(), e.history.undo_len()), (show, undo));
        assert!(e.exit_tool_stage());
        assert_eq!(up_on(&e, "left"), Some(Choice::Kept(Overlay::Grid)));
        // Off is off, whatever is up.
        choose(&mut e, "left", Some(Choice::Card(Card::Sharp)));
        choose(&mut e, "left", None);
        assert_eq!(up_on(&e, "left"), None);
        assert!(!e.tool_stage_active());
    }

    #[test]
    fn choosing_a_picture_replaces_one_left_on_that_projector_only() {
        let frame = Arc::new(lumap_sources::Frame::solid(4, 4, [255, 255, 255, 255]));
        let grid = Some(Choice::Kept(Overlay::Grid));
        let mut e = editor();
        e.scan_pattern = Some(("right".into(), Arc::clone(&frame)));
        choose(&mut e, "left", grid);
        assert_eq!(up_on(&e, "left"), grid);
        assert!(e.scan_pattern.is_some(), "another projector's stays");
        e.scan_pattern = Some(("left".into(), frame));
        choose(&mut e, "left", None);
        assert_eq!(up_on(&e, "left"), None);
        assert!(e.scan_pattern.is_none());
        // A card on the left would keep the right one's picture off the wall.
        choose(&mut e, "left", Some(Choice::Card(Card::Straight)));
        choose(&mut e, "right", None);
        assert!(
            e.tool_stage_active(),
            "Off on another projector is not for it"
        );
        choose(&mut e, "right", grid);
        assert!(!e.tool_stage_active() && e.scan_pattern.is_none());
    }

    #[test]
    fn a_card_goes_where_somebody_is_working() {
        let mut e = editor();
        assert_eq!(projector_for(&e).as_deref(), Some("left"));
        e.open_outputs = vec!["right".into()];
        assert_eq!(projector_for(&e).as_deref(), Some("right"));
        e.selection = Selection::Output("left".into());
        assert_eq!(projector_for(&e).as_deref(), Some("left"));
        choose(&mut e, "right", Some(Choice::Card(Card::Sharp)));
        assert_eq!(projector_for(&e).as_deref(), Some("right"));
        assert_eq!(why_not(&e), None);
        e.enter_show_mode();
        assert_eq!(why_not(&e), Some(NOT_IN_SHOW));
        let empty = Editor::new(lumap_core::project::Project::default(), None);
        assert_eq!(projector_for(&empty), None);
        assert_eq!(why_not(&empty), Some(NO_PROJECTOR));
    }
}
