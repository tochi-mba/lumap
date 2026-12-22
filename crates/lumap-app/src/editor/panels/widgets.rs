//! Shared inspector widgets, source descriptions, shortcut reference table, and drop overlay.

use super::super::Editor;
use super::PanelState;
use eframe::egui;
use lumap_core::project::{SourceKind, TestPattern};

pub(in crate::editor::panels) fn describe(kind: &SourceKind) -> String {
    match kind {
        SourceKind::TestPattern { pattern } => match pattern {
            TestPattern::Grid => "grid test pattern".to_string(),
            TestPattern::Bars => "colour bars test pattern".to_string(),
            TestPattern::Checker => "checker test pattern".to_string(),
            TestPattern::Ramp => "grey ramp test pattern".to_string(),
        },
        SourceKind::Solid { color } => {
            format!("solid {:.2} {:.2} {:.2}", color[0], color[1], color[2])
        }
        SourceKind::Image { path } => format!("image {path}"),
        SourceKind::Spout { sender } => format!(
            "spout {}",
            if sender.is_empty() {
                "(active)"
            } else {
                sender
            }
        ),
        SourceKind::Video { path, playback } => format!(
            "video {path}{}",
            if playback.paused { " (paused)" } else { "" }
        ),
        SourceKind::Sequence { path, .. } => format!("sequence {path}"),
        SourceKind::Generator { pattern, .. } => format!("{} generator", pattern.label()),
        SourceKind::Camera { device } => format!(
            "camera {}",
            if device.is_empty() {
                "(the show's camera)"
            } else {
                device
            }
        ),
        SourceKind::Room {
            projector, effect, ..
        } => format!("{} on {projector}", effect.label()),
        SourceKind::Paint {
            projector, brush, ..
        } => format!("{} paint on {projector}", brush.label()),
        SourceKind::Clock { face, .. } => format!("clock, {}", face.label().to_lowercase()),
        SourceKind::Notifications { .. } => "the computer's notifications".to_string(),
        SourceKind::NoticeGlow { .. } => "a glow at each notification".to_string(),
        SourceKind::DeviceStatus(d) => format!("device status, {}", d.style.name()),
        SourceKind::NowPlaying(np) => format!("now playing, {}", np.style.name()),
        SourceKind::RoomView { content } => format!("{content} over the room"),
        SourceKind::RoomEdges { projector, .. } => format!("edges of the room from {projector}"),
        SourceKind::Pet(pet) => format!("Mote pet ({})", pet.pose.label()),
        SourceKind::Illusion(il) => format!("3D illusion ({})", il.shape.label()),
        SourceKind::Screen(s) => format!("screen {}", s.called),
        SourceKind::Widget(w) => format!("{} widget", w.kind.label()),
        SourceKind::Turns(t) => format!("one after another: {}", t.of.join(", ")),
    }
}

/// A one-line field that edits a copy of `current` and hands back the new text once, when the
/// field loses focus (Enter, Tab or a click elsewhere) with something changed. Until something
/// is typed the field shows `current`, so undo and changes made elsewhere show up. `key` says
/// whose copy `draft` holds; one field is typed in at a time, so the panels share one draft.
pub(in crate::editor::panels) fn draft_field(
    ui: &mut egui::Ui,
    draft: &mut Option<(String, String)>,
    key: &str,
    current: &str,
    width: f32,
    hint: &str,
) -> (egui::Response, Option<String>) {
    draft_edit(ui, draft, key, current, width, hint, 1)
}

/// [`draft_field`] several lines tall, for text a widget shows line by line (a list of
/// quotes, to-do items, a note). Enter starts a new line; the text is handed back when the
/// field loses focus.
pub(in crate::editor::panels) fn draft_area(
    ui: &mut egui::Ui,
    draft: &mut Option<(String, String)>,
    key: &str,
    current: &str,
    width: f32,
    hint: &str,
) -> (egui::Response, Option<String>) {
    draft_edit(ui, draft, key, current, width, hint, 4)
}

fn draft_edit(
    ui: &mut egui::Ui,
    draft: &mut Option<(String, String)>,
    key: &str,
    current: &str,
    width: f32,
    hint: &str,
    rows: usize,
) -> (egui::Response, Option<String>) {
    let mine = draft.as_ref().is_some_and(|(k, _)| k == key);
    let mut text = match draft {
        Some((_, t)) if mine => t.clone(),
        _ => current.to_string(),
    };
    let w = width.min(ui.available_width().max(40.0));
    let edit = if rows > 1 {
        egui::TextEdit::multiline(&mut text).desired_rows(rows)
    } else {
        egui::TextEdit::singleline(&mut text)
    };
    // The field's id comes from its key alone, not from its place among the panel's widgets:
    // a preview that arrives, or a line that appears above it, while the person types would
    // otherwise give the field a new id, take the focus away and lose what was typed.
    let edit = edit.id(egui::Id::unique(("lumap-draft-field", key)));
    let r = ui.add(edit.desired_width(w).hint_text(hint));
    if r.changed() {
        *draft = Some((key.to_string(), text.clone()));
    }
    let mut done = None;
    if r.lost_focus() && mine {
        if text != current {
            done = Some(text);
        }
        *draft = None;
    }
    (r, done)
}

/// Inline id editor shared by the inspectors. Returns true when a rename happened.
pub(in crate::editor::panels) fn rename_box(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
) -> bool {
    let mut renamed = false;
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        let editing = state.rename.as_ref().is_some_and(|(orig, _)| orig == id);
        let mut text = if editing {
            state
                .rename
                .as_ref()
                .map(|(_, t)| t.clone())
                .unwrap_or_default()
        } else {
            id.to_string()
        };
        let w = (ui.available_width() - 8.0).clamp(80.0, 220.0);
        let r = ui
            .add(egui::TextEdit::singleline(&mut text).desired_width(w))
            .labelled_by(label.id);
        if r.changed() {
            state.rename = Some((id.to_string(), text.clone()));
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (enter || (r.lost_focus() && editing)) && text != id {
            let clean: String = text.split_whitespace().collect::<Vec<_>>().join("-");
            if clean != id {
                match editor.rename(id, &clean) {
                    Ok(()) => {
                        state.error = None;
                        renamed = true;
                    }
                    Err(e) => state.error = Some(e),
                }
            }
            state.rename = None;
        }
    });
    renamed
}

/// The cheat sheet, grouped the way the work goes: everywhere, then step by step.
pub const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Everywhere",
        &[
            ("Ctrl+K", "Command palette (jump to anything)"),
            (
                "1–5 / Ctrl+1–5",
                "Rig / Design / Ambient / Interactive / Perform",
            ),
            ("Ctrl+Z", "Undo"),
            ("Ctrl+Y / Ctrl+Shift+Z", "Redo"),
            ("Ctrl+N / Ctrl+O", "New / open show"),
            ("Ctrl+S / Ctrl+Shift+S", "Save / save as"),
            ("B", "Blackout"),
            ("A", "Show or hide the ambient scene"),
            ("M", "Ambient sound on and off"),
            ("R", "Record the show (twice to stop when live)"),
            ("E", "Big moment now: every room effect on the wall"),
            (
                "Menu key",
                "Open the right-click menu of the button or row that has the keyboard",
            ),
            ("? / F1", "This list"),
        ],
    ),
    (
        "Rig",
        &[
            ("I", "Identify: flash each projector's name on its wall"),
            ("T", "Stage view: every placed projector on the desktop"),
            ("Ctrl+Shift+D", "Close every projector window"),
            (
                "Alt+[ / Alt+]",
                "Blend gamma of the shown projector down / up (gamma match)",
            ),
        ],
    ),
    (
        "Design",
        &[
            (
                "Drag handle / body",
                "Move a corner, side, control point, cut-out point, or whole surface",
            ),
            (
                "Alt+drag",
                "Move freely: nothing catches, and a side goes any way, not only out and in",
            ),
            (
                "Shift+click / Ctrl+click",
                "Add range or toggle selection; drag empty space for marquee",
            ),
            (
                "Alt+click",
                "Cycle through stacked surfaces under the pointer",
            ),
            (
                "Arrows / Tab",
                "Move the surface, or the corner or side you clicked, by 1 px (Shift ×10, Alt ×0.1); Tab goes round corners, then sides; Escape lets go",
            ),
            (
                "Scroll / Space+drag / middle-drag",
                "Zoom and pan the canvas (Shift+2 fits selection, 0 resets)",
            ),
            (
                "G / S",
                "Grid / snapping (to edges, grid, and sibling surfaces)",
            ),
            (
                "Ctrl+A",
                "Select all visible unlocked surfaces on the projector",
            ),
            ("L", "Lock or unlock the selected surface"),
            (
                "Ctrl+V",
                "Put a copied picture or copied files on the selected surface",
            ),
            (
                "Ctrl+[ / Ctrl+]",
                "Send surface backward / bring forward (Shift: back / front)",
            ),
            ("Ctrl+D", "Duplicate the selected surfaces"),
            (
                "Delete / Backspace",
                "Delete the selection (or active mask vertex)",
            ),
            (
                "Escape",
                "Take a Set up pattern off the wall; then let go of the selection",
            ),
        ],
    ),
    (
        "Perform",
        &[
            ("Space", "GO: fade to the next cue"),
            (
                "Alt+Up / Alt+Down",
                "Move the cue whose name has the keyboard up / down the list",
            ),
            ("F10", "Check the show and go live (again: go live)"),
            ("Ctrl+Shift+M", "Open or close Wall Sim, the simulated wall"),
            ("Escape twice", "Leave show mode"),
        ],
    ),
    (
        "Built-in game mode",
        &[
            ("Left / Right or A / D", "Move paddle / ship"),
            ("Space", "Launch ball / fire"),
            ("R", "Restart game"),
            ("Escape", "Stop game"),
        ],
    ),
];

/// The keys that still act while a text field has the keyboard; every other one goes to the
/// field. `read_keys` in `shortcuts.rs` decides it, and a test holds this list to it.
pub const KEYS_WHILE_TYPING: &[&str] = &[
    "Ctrl+S",
    "Ctrl+Shift+S",
    "Ctrl+O",
    "Ctrl+N",
    "Ctrl+K",
    "Ctrl+1–5",
    "Ctrl+Shift+D",
    "Ctrl+Shift+M",
];

/// Returns the canonical plain-English sentence (`says`) for `term` from `docs/terms.json`,
/// if known.
#[must_use]
pub(in crate::editor) fn term_description(term: &str) -> Option<&'static str> {
    super::dialogs::help_topics::summary(term)
}

/// Returns the canonical docs target (`goes_to`) for `term` from `docs/terms.json`, if known.
#[must_use]
#[allow(dead_code)]
pub(in crate::editor) fn term_goes_to(term: &str) -> Option<&'static str> {
    super::dialogs::help_topics::goes_to(term)
}

fn with_description_text(response: egui::Response, desc: &str) -> egui::Response {
    let r = response.on_hover_text(desc);
    r.ctx
        .accesskit_node_builder(r.id, |node| node.set_description(desc));
    r
}

/// Attaches `term`'s canonical `docs/terms.json` sentence as hover text and accessible
/// description on `response` when `term` is known; leaves `response` unchanged if unknown.
pub(in crate::editor) fn with_term_description(
    response: egui::Response,
    term: &str,
) -> egui::Response {
    if let Some(desc) = term_description(term) {
        with_description_text(response, desc)
    } else {
        response
    }
}

/// Attaches `term`'s canonical sentence followed by `extra` (when non-empty) as hover text and
/// accessible description on `response`.
pub(in crate::editor) fn with_term_extra(
    response: egui::Response,
    term: &str,
    extra: &str,
) -> egui::Response {
    match (term_description(term), extra.trim()) {
        (Some(desc), "") => with_description_text(response, desc),
        (Some(desc), tail) => with_description_text(response, &format!("{desc} {tail}")),
        (None, "") => response,
        (None, tail) => with_description_text(response, tail),
    }
}

/// Draws `term` as a label with its canonical `docs/terms.json` sentence as hover text and
/// accessible description. If `term` is unknown, draws the plain label.
#[allow(dead_code)]
pub(in crate::editor) fn term_label(ui: &mut egui::Ui, term: &str) -> egui::Response {
    with_term_description(ui.label(term), term)
}

/// Draws `text` with `term`'s canonical `docs/terms.json` sentence as hover text and accessible
/// description.
pub(in crate::editor) fn term_rich_label(
    ui: &mut egui::Ui,
    text: impl Into<egui::WidgetText>,
    term: &str,
) -> egui::Response {
    with_term_description(ui.label(text), term)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};

    #[test]
    fn shortcuts_help_lists_all_required_keys() {
        let joined: Vec<&str> = SHORTCUTS
            .iter()
            .flat_map(|(_, items)| items.iter().map(|(k, _)| *k))
            .collect();
        for required in ["A", "F1", "Backspace", "Ctrl+Shift+S", "Ctrl+Shift+Z"] {
            assert!(
                joined.iter().any(|k| k.contains(required)),
                "SHORTCUTS help is missing {required}: {joined:?}"
            );
        }
    }

    #[test]
    fn term_label_sets_canonical_description_and_falls_back_when_unknown() {
        let mut applied = false;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if !applied {
                crate::theme::apply(ui.ctx());
                applied = true;
            }
            term_label(ui, "Light Bridge");
            term_label(ui, "Unknown widget term");
        });
        h.run_steps(2);
        let expected = term_description("Light Bridge").unwrap();
        let known = h.get_by_label("Light Bridge");
        assert_eq!(
            known.accesskit_node().description().as_deref(),
            Some(expected)
        );
        assert!(term_goes_to("Light Bridge").is_some());

        let unknown = h.get_by_label("Unknown widget term");
        assert_eq!(unknown.accesskit_node().description().as_deref(), None);
        assert!(term_goes_to("Unknown widget term").is_none());
    }
}
