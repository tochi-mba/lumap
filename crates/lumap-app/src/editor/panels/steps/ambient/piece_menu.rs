//! An ambient piece's right-click menu, on its card and on the room canvas: show the scene now
//! with the piece picked, open the piece in the inspector, duplicate it, switch it on or off,
//! or take it out. The switch and the removal go through the companion's ambient operations
//! (one named undo step each), the duplicate through the same scene edit.

use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::ambient::zones::Zone;
use lumap_core::companion::ambient::AmbientOp;
use lumap_core::project::{Source, SourceKind, OWN_SOURCE};

/// Shows the ambient scene on the wall now, the piece picked.
pub const PREVIEW: &str = "Preview piece now";
/// Picks the piece, which opens it in the inspector under the room canvas.
pub const EDIT: &str = "Edit piece...";
/// A copy of the piece beside it.
pub const DUPLICATE: &str = "Duplicate piece";
/// Takes the piece out of the scene.
pub const REMOVE: &str = "Remove from ambient";
/// Who the menu's changes are said to be by, in the undo list.
const BY: &str = "Menu";
/// How far a copy in a zone is moved, in its surface's 0..1 space.
const NUDGE: f64 = 0.05;

/// The item that switches a piece on or off.
#[must_use]
pub fn toggle_item(visible: bool) -> &'static str {
    if visible {
        "Turn piece off"
    } else {
        "Turn piece on"
    }
}

/// What the menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Preview,
    Edit,
    Duplicate,
    Toggle,
    Remove,
}

/// Gives the piece `id` the menu on `r` (its card's name, or the room canvas).
pub fn attach(r: &egui::Response, editor: &mut Editor, id: &str) {
    let Some(visible) = editor.project.ambient.piece(id).map(|p| p.visible) else {
        return;
    };
    let notices = shows_notices(editor, id);
    let mut pick = None;
    r.context_menu(|ui| {
        if ui
            .button(PREVIEW)
            .on_hover_text("Show the ambient scene on the wall now, this piece picked")
            .clicked()
        {
            pick = Some(Pick::Preview);
        }
        if ui
            .button(EDIT)
            .on_hover_text("Open it in the inspector under the room canvas")
            .clicked()
        {
            pick = Some(Pick::Edit);
        }
        if ui
            .button(DUPLICATE)
            .on_hover_text("A copy on the same surface, picked so it can be moved")
            .clicked()
        {
            pick = Some(Pick::Duplicate);
        }
        if ui
            .button(toggle_item(visible))
            .on_hover_text("Hide it from the scene or show it again; it keeps its place")
            .clicked()
        {
            pick = Some(Pick::Toggle);
        }
        if notices && super::notices::open_button(ui) {
            ui.close();
        }
        ui.separator();
        if ui
            .button(RichText::new(REMOVE).color(crate::theme::LIVE))
            .on_hover_text("Take it out. The others stay as they are; undo brings it back.")
            .clicked()
        {
            pick = Some(Pick::Remove);
        }
        if pick.is_some() {
            ui.close();
        }
    });
    if let Some(pick) = pick {
        apply(editor, id, visible, pick);
    }
}

/// Whether the piece `id` is a notifications banner or glow.
fn shows_notices(editor: &Editor, id: &str) -> bool {
    let piece = editor.project.ambient.piece(id);
    let source = piece.and_then(|p| editor.project.source(&p.source));
    source.is_some_and(|s| {
        matches!(
            s.kind,
            SourceKind::Notifications { .. } | SourceKind::NoticeGlow { .. }
        )
    })
}

fn apply(editor: &mut Editor, id: &str, visible: bool, pick: Pick) {
    let done = match pick {
        Pick::Preview => {
            editor.ambient_selected = Some(id.to_string());
            editor.ambient_apply(&AmbientOp::Show, BY).map(drop)
        }
        Pick::Edit => {
            editor.ambient_selected = Some(id.to_string());
            Ok(())
        }
        Pick::Duplicate => duplicate(editor, id).map(drop),
        Pick::Toggle => editor
            .ambient_apply(
                &AmbientOp::Set {
                    piece: id.to_string(),
                    visible: Some(!visible),
                    day_parts: None,
                },
                BY,
            )
            .map(drop),
        Pick::Remove => editor
            .ambient_apply(
                &AmbientOp::Remove {
                    pieces: vec![id.to_string()],
                },
                BY,
            )
            .map(drop),
    };
    if let Err(why) = done {
        editor.status = why;
    }
}

/// A copy of piece `id` on the same surface (a zone moved a little, so both are seen), with
/// its own copy of anything made for it; picked. One undo step. Returns the copy's id.
pub fn duplicate(editor: &mut Editor, id: &str) -> Result<String, String> {
    if let Some(why) = editor.ambient_change_blocked() {
        return Err(why);
    }
    let piece = editor
        .project
        .ambient
        .piece(id)
        .cloned()
        .ok_or_else(|| format!("There is no piece {id}."))?;
    let fresh = editor.project.ambient.fresh_id(&piece.surface);
    let own = format!("{OWN_SOURCE}{id}");
    let made = editor
        .project
        .source(&own)
        .filter(|_| piece.source == own)
        .map(|s| s.kind.clone());
    let mut copy = piece;
    copy.id.clone_from(&fresh);
    if made.is_some() {
        copy.source = format!("{OWN_SOURCE}{fresh}");
    }
    copy.zone = copy
        .zone
        .map(|z| Zone::new(z.x + NUDGE, z.y + NUDGE, z.w, z.h));
    editor.edit_ambient_named(&format!("Duplicate piece {id}"), |p| {
        if let Some(kind) = made {
            p.sources.push(Source {
                id: copy.source.clone(),
                kind,
            });
        }
        p.ambient.put(copy);
    });
    editor.reload_sources();
    editor.ambient_selected = Some(fresh.clone());
    editor.status = format!("ambient: {fresh}, a copy of {id}");
    Ok(fresh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::state::ambient::{Content, Put};
    use lumap_core::project::{demo_project, ClockFace, SourceKind};

    fn with_clock() -> Editor {
        let mut p = demo_project();
        p.ambient.pieces.clear();
        let mut e = Editor::new(p, None);
        let clock = SourceKind::Clock {
            face: ClockFace::Analog,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        };
        let put = Put {
            id: "lamp".into(),
            surface: "wall-left".into(),
            content: Content::Kind(clock),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        };
        assert!(e.ambient_put(put).is_ok());
        e
    }

    #[test]
    fn a_duplicate_gets_its_own_made_content_and_is_picked_in_one_step() {
        let mut e = with_clock();
        let undo = e.history.undo_len();
        let copy = duplicate(&mut e, "lamp").unwrap_or_default();
        assert_ne!(copy, "lamp");
        assert_eq!(e.history.undo_len(), undo + 1);
        let piece = e.project.ambient.piece(&copy).cloned();
        assert_eq!(
            piece.as_ref().map(|p| p.surface.as_str()),
            Some("wall-left")
        );
        let own = format!("{OWN_SOURCE}{copy}");
        assert_eq!(piece.map(|p| p.source), Some(own.clone()));
        assert!(e.project.source(&own).is_some(), "its own clock");
        assert_eq!(e.ambient_selected.as_deref(), Some(copy.as_str()));
        assert!(duplicate(&mut e, "gone").is_err());
        e.undo();
        assert!(e.project.ambient.piece(&copy).is_none());
        assert!(e.project.ambient.piece("lamp").is_some());
    }

    #[test]
    fn the_switch_and_the_removal_are_one_step_each() {
        let mut e = with_clock();
        let undo = e.history.undo_len();
        apply(&mut e, "lamp", true, Pick::Toggle);
        assert_eq!(
            e.project.ambient.piece("lamp").map(|p| p.visible),
            Some(false)
        );
        apply(&mut e, "lamp", false, Pick::Toggle);
        assert_eq!(
            e.project.ambient.piece("lamp").map(|p| p.visible),
            Some(true)
        );
        apply(&mut e, "lamp", true, Pick::Remove);
        assert!(e.project.ambient.piece("lamp").is_none());
        assert_eq!(e.history.undo_len(), undo + 3);
        e.undo();
        assert!(e.project.ambient.piece("lamp").is_some());
        apply(&mut e, "lamp", true, Pick::Edit);
        assert_eq!(e.ambient_selected.as_deref(), Some("lamp"));
        assert_eq!(toggle_item(true), "Turn piece off");
        assert_eq!(toggle_item(false), "Turn piece on");
    }
}
