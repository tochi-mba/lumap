//! One room effect over the whole room.
//!
//! A room or paint source draws through one projector's scan, so an effect over the whole
//! room is the same source once for every scanned projector, each on a surface that fills
//! its projector's frame. Such sources are a family: alike in everything but the projector.
//! The library lays a family over the room in one step ([`lay`]), the inspector edits it as
//! one (see `Editor::edit_sources_live`), and it can be gathered onto a single projector or
//! spread over the room again ([`show_on`]).

use crate::Editor;
use lumap_core::project::{BlendMode, Crop, Project, Source, SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};

/// Where a room or paint source is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowOn {
    /// On every scanned projector, and the one it was put on.
    WholeRoom,
    /// On this projector alone.
    Projector(String),
}

/// The projector a room or paint source draws for; `None` for any other kind of source.
pub fn projector_of(kind: &SourceKind) -> Option<&str> {
    match kind {
        SourceKind::Room { projector, .. } | SourceKind::Paint { projector, .. } => {
            Some(projector.as_str())
        }
        _ => None,
    }
}

/// `kind` drawn for `projector` instead of its own. Other kinds of source come back as they are.
#[must_use]
pub fn on_projector(kind: &SourceKind, projector: &str) -> SourceKind {
    let mut kind = kind.clone();
    if let SourceKind::Room { projector: p, .. } | SourceKind::Paint { projector: p, .. } =
        &mut kind
    {
        *p = projector.to_string();
    }
    kind
}

/// Source `id` and the sources that are the same effect on other projectors, `id` first.
/// Empty when `id` is not a room or paint source.
pub fn family(project: &Project, id: &str) -> Vec<String> {
    let Some(kind) = project
        .source(id)
        .map(|s| &s.kind)
        .filter(|k| projector_of(k).is_some())
    else {
        return Vec::new();
    };
    let mut out = vec![id.to_string()];
    for s in &project.sources {
        if s.id != id && projector_of(&s.kind).is_some_and(|p| on_projector(kind, p) == s.kind) {
            out.push(s.id.clone());
        }
    }
    out
}

/// The projectors an effect put on `projector` covers when it covers the whole room: that
/// one, then every other projector with a scan ready, in the show's order.
pub fn room_projectors(editor: &Editor, projector: &str) -> Vec<String> {
    let mut out = vec![projector.to_string()];
    for o in &editor.project.outputs {
        if o.id != projector && editor.scans.get(&o.id).is_some() {
            out.push(o.id.clone());
        }
    }
    out
}

/// The projectors the family of `id` draws for.
fn covered(project: &Project, kin: &[String]) -> Vec<String> {
    kin.iter()
        .filter_map(|id| project.source(id))
        .filter_map(|s| projector_of(&s.kind).map(str::to_string))
        .collect()
}

/// Puts `kind` on a surface that fills `projector`'s frame, inside an edit: the room or paint
/// surface that fills it already is pointed at it, or a new one goes on top of the rest. The
/// source is the one the show already has for exactly this, or a new one. Returns the
/// surface's id.
fn cover(p: &mut Project, projector: &str, kind: &SourceKind) -> String {
    let source = if let Some(existing) = p.sources.iter().find(|s| s.kind == *kind) {
        existing.id.clone()
    } else {
        let id = p.fresh_id(kind.label());
        p.sources.push(Source {
            id: id.clone(),
            kind: kind.clone(),
        });
        id
    };
    let full = WarpKind::Quad(Quad::full_frame());
    let filling = p.surfaces.iter().position(|s| {
        s.output == projector
            && s.warp == full
            && p.source(&s.source)
                .is_some_and(|src| projector_of(&src.kind).is_some())
    });
    if let Some(i) = filling {
        let surface = &mut p.surfaces[i];
        surface.source = source;
        surface.visible = true;
        surface.opacity = 1.0;
        return surface.id.clone();
    }
    let over_others = p
        .surfaces_for_output(projector)
        .iter()
        .any(|s| s.visible && s.opacity > 0.0);
    let z = p
        .surfaces
        .iter()
        .map(|s| s.z)
        .max()
        .unwrap_or(-1)
        .saturating_add(1);
    let id = p.fresh_id("room");
    p.surfaces.push(Surface {
        id: id.clone(),
        output: projector.to_string(),
        source,
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: if over_others {
            BlendMode::Add
        } else {
            BlendMode::Normal
        },
        crop: Crop::default(),
        warp: full,
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
    });
    id
}

/// Lays the room or paint source `kind` over the whole room as one undo step called `label`:
/// on `projector` and on every other scanned projector, each on a surface filling its frame
/// (so scanned ledges and shadows line up with the real wall). With no other scan it covers
/// `projector` alone. Returns the surface on `projector`, or `None` when there is no such
/// projector, `kind` is not room content, or the show is live.
pub fn lay(editor: &mut Editor, projector: &str, label: &str, kind: &SourceKind) -> Option<String> {
    if editor.project.output(projector).is_none() || projector_of(kind).is_none() {
        return None;
    }
    let targets = room_projectors(editor, projector);
    let mut first = String::new();
    let done = editor.edit_named(label, |p| {
        for (i, target) in targets.iter().enumerate() {
            let surface = cover(p, target, &on_projector(kind, target));
            if i == 0 {
                first = surface;
            }
        }
    });
    (done && !first.is_empty()).then_some(first)
}

/// Where source `id` is shown now: over the whole room when its family draws for more than
/// one projector and for every scanned one, else on its own projector. `None` when `id` is
/// not a room or paint source.
pub fn shown_on(editor: &Editor, id: &str) -> Option<ShowOn> {
    let own = projector_of(&editor.project.source(id)?.kind)?.to_string();
    let on = covered(&editor.project, &family(&editor.project, id));
    let whole = on.len() > 1 && room_projectors(editor, &own).iter().all(|p| on.contains(p));
    Some(if whole {
        ShowOn::WholeRoom
    } else {
        ShowOn::Projector(own)
    })
}

/// Shows source `id` over the whole room or on one projector alone, as one undo step. Over
/// the whole room, every scanned projector its family does not draw for yet gets a copy and a
/// surface filling its frame. On one projector, the rest of the family goes (each with the
/// frame-filling surfaces that showed it), and `id` moves there with its own. False when
/// there is no such source or projector, or the show is live.
pub fn show_on(editor: &mut Editor, id: &str, target: &ShowOn) -> bool {
    let Some(kind) = editor.project.source(id).map(|s| s.kind.clone()) else {
        return false;
    };
    let Some(own) = projector_of(&kind).map(str::to_string) else {
        return false;
    };
    let kin = family(&editor.project, id);
    let full = WarpKind::Quad(Quad::full_frame());
    match target {
        ShowOn::WholeRoom => {
            let on = covered(&editor.project, &kin);
            let missing: Vec<String> = room_projectors(editor, &own)
                .into_iter()
                .filter(|p| !on.contains(p))
                .collect();
            editor.edit_named(format!("Show {id} over the whole room"), |p| {
                for projector in &missing {
                    cover(p, projector, &on_projector(&kind, projector));
                }
            })
        }
        ShowOn::Projector(to) => {
            if editor.project.output(to).is_none() {
                return false;
            }
            editor.edit_named(format!("Show {id} on {to}"), |p| {
                for other in kin.iter().skip(1) {
                    p.surfaces
                        .retain(|s| !(s.source == *other && s.warp == full));
                    if !p.source_in_use(other) {
                        p.sources.retain(|s| s.id != *other);
                    }
                }
                if own == *to {
                    return;
                }
                for s in &mut p.sources {
                    if s.id == id {
                        s.kind = on_projector(&kind, to);
                    }
                }
                for s in &mut p.surfaces {
                    if s.source == id && s.output == own && s.warp == full {
                        s.output.clone_from(to);
                    }
                }
            })
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, RoomEffect};

    fn snow(projector: &str) -> SourceKind {
        SourceKind::Room {
            projector: projector.into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: lumap_core::project::RoomTuning::default(),
        }
    }

    /// The demo show with both of its projectors scanned.
    fn scanned() -> Editor {
        let mut editor = Editor::new(demo_project(), None);
        for projector in ["left", "right"] {
            editor.scans.put(crate::scan::leaning_scan(projector));
        }
        editor
    }

    /// The projectors whose whole frame shows a room source drawn for them.
    fn filled(editor: &Editor) -> Vec<String> {
        let full = WarpKind::Quad(Quad::full_frame());
        let mut out: Vec<String> = editor
            .project
            .surfaces
            .iter()
            .filter(|s| s.warp == full && s.visible)
            .filter(|s| {
                editor
                    .project
                    .source(&s.source)
                    .and_then(|src| projector_of(&src.kind))
                    == Some(s.output.as_str())
            })
            .map(|s| s.output.clone())
            .collect();
        out.sort();
        out
    }

    fn room_sources(editor: &Editor) -> Vec<String> {
        editor
            .project
            .sources
            .iter()
            .filter(|s| projector_of(&s.kind).is_some())
            .map(|s| s.id.clone())
            .collect()
    }

    #[test]
    fn an_effect_laid_on_the_room_covers_every_scanned_projector_in_one_step() {
        let mut editor = scanned();
        let before = editor.project.clone();
        let surface = lay(&mut editor, "right", "Snow on right", &snow("right")).unwrap();
        // The surface that comes back is on the projector asked for, and the other scanned
        // projector is covered as well, each by a source that draws through its own scan.
        assert_eq!(editor.project.surface(&surface).unwrap().output, "right");
        assert_eq!(filled(&editor), ["left", "right"]);
        let rooms = room_sources(&editor);
        assert_eq!(rooms.len(), 2);
        assert_eq!(family(&editor.project, &rooms[0]).len(), 2);
        assert_eq!(shown_on(&editor, &rooms[0]), Some(ShowOn::WholeRoom));
        assert_eq!(shown_on(&editor, &rooms[1]), Some(ShowOn::WholeRoom));
        // Laid again it changes nothing: the same sources on the same surfaces.
        let once = editor.project.clone();
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        assert_eq!(editor.project, once);
        // The whole room was one step.
        assert!(editor.undo());
        assert_eq!(editor.project, before);
    }

    #[test]
    fn without_another_scan_an_effect_covers_the_projector_asked_for_alone() {
        let mut editor = Editor::new(demo_project(), None);
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        assert_eq!(filled(&editor), ["left"]);
        let rooms = room_sources(&editor);
        assert_eq!(
            shown_on(&editor, &rooms[0]),
            Some(ShowOn::Projector("left".into()))
        );
        // No such projector, and content that is not room content, are refused.
        assert!(lay(&mut editor, "nowhere", "Snow", &snow("nowhere")).is_none());
        let solid = SourceKind::Solid { color: [1.0; 4] };
        assert!(lay(&mut editor, "left", "Solid", &solid).is_none());
        assert_eq!(on_projector(&solid, "left"), solid);
        assert!(family(&editor.project, "nobody").is_empty());
    }

    #[test]
    fn an_effect_moves_onto_one_projector_and_back_over_the_room() {
        let mut editor = scanned();
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        let id = editor
            .project
            .sources
            .iter()
            .find(|s| s.kind == snow("left"))
            .unwrap()
            .id
            .clone();
        // Onto the right projector alone: the copy there goes, this one and its surface move.
        assert!(show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("right".into())
        ));
        assert_eq!(filled(&editor), ["right"]);
        assert_eq!(editor.project.source(&id).unwrap().kind, snow("right"));
        assert_eq!(room_sources(&editor), std::slice::from_ref(&id));
        assert_eq!(
            shown_on(&editor, &id),
            Some(ShowOn::Projector("right".into()))
        );
        // One step back it is over the whole room again; forward, on the right.
        assert!(editor.undo());
        assert_eq!(filled(&editor), ["left", "right"]);
        assert!(editor.redo());
        assert_eq!(filled(&editor), ["right"]);
        // Spread over the room again, the left projector gets its copy back.
        assert!(show_on(&mut editor, &id, &ShowOn::WholeRoom));
        assert_eq!(filled(&editor), ["left", "right"]);
        assert_eq!(shown_on(&editor, &id), Some(ShowOn::WholeRoom));
        // Gathered onto the projector it is on already, only the copies go.
        assert!(show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("right".into())
        ));
        assert_eq!(filled(&editor), ["right"]);
        // What cannot be done is refused.
        assert!(!show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("nowhere".into())
        ));
        assert!(!show_on(&mut editor, "nobody", &ShowOn::WholeRoom));
        assert_eq!(shown_on(&editor, "nobody"), None);
    }
}
