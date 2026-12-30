//! Dome over Your Mug in the show: putting a dome over a mapped object, taking it off, shaking
//! it, and saying what is wrong when it cannot be drawn. `live` draws it while the app runs.
//!
//! A dome is a source of its own on a surface across the whole of a projector's picture, added
//! to what is there. In the project that source is black (`lumap_core::stand_in`): only the
//! running app draws the dome, and what does not draw it must not light the wall.

mod live;

use crate::Editor;
pub use live::{SnowDomeSource, SnowDomes};
use lumap_core::project::{BlendMode, Crop, Fit, Project, Source, SourceKind, Surface};
use lumap_core::snow_dome::{read_snow_dome, remove_snow_dome, write_snow_dome, SnowDomeSettings};
use lumap_core::stand_in::STAND_IN;
use lumap_core::warp::{Quad, WarpKind};

/// Finds the Dome over Your Mug source and settings attached to `surface_id` (whether
/// `surface_id` is the target object surface or the dome's own full-frame surface).
#[must_use]
pub fn snow_dome_for_surface(
    project: &Project,
    surface_id: &str,
) -> Option<(String, SnowDomeSettings)> {
    if let Some(surf) = project.surface(surface_id) {
        if let Some(cfg) = read_snow_dome(project, &surf.source) {
            return Some((surf.source.clone(), cfg));
        }
    }
    for s in &project.sources {
        if let Some(cfg) = read_snow_dome(project, &s.id) {
            if cfg.object == surface_id && project.surfaces.iter().any(|sf| sf.source == s.id) {
                return Some((s.id.clone(), cfg));
            }
        }
    }
    None
}

/// Attaches a full-frame Dome over Your Mug source around `target_surface` without overwriting
/// `target_surface`'s own content, as one undo step. Returns the dome source id.
pub fn apply_snow_dome(editor: &mut Editor, target_surface: &str) -> Option<String> {
    let resolved_target = {
        let surf = editor.project.surface(target_surface)?;
        if surf.locked {
            editor.status = "Locked. Press L to unlock.".into();
            return None;
        }
        if let Some(cfg) = read_snow_dome(&editor.project, &surf.source) {
            cfg.object
        } else {
            target_surface.to_string()
        }
    };
    let target = editor.project.surface(&resolved_target)?;
    if target.locked {
        editor.status = "Locked. Press L to unlock.".into();
        return None;
    }
    let output = target.output.clone();
    editor.project.output(&output)?;
    let existing = snow_dome_for_surface(&editor.project, &resolved_target);
    let mut created_id = String::new();
    let label = format!("Dome over {resolved_target}");
    let done = editor.edit_named(label, |p| {
        let source_id = if let Some((id, _)) = &existing {
            id.clone()
        } else {
            let id = p.fresh_id("dome-over-your-mug");
            p.sources.push(Source {
                id: id.clone(),
                kind: SourceKind::Solid { color: STAND_IN },
            });
            write_snow_dome(
                p,
                &id,
                SnowDomeSettings {
                    object: resolved_target.clone(),
                    ..SnowDomeSettings::default()
                },
            );
            id
        };
        created_id.clone_from(&source_id);
        let full = WarpKind::Quad(Quad::full_frame());
        if let Some(sf) = p.surfaces.iter_mut().find(|s| s.source == source_id) {
            sf.output.clone_from(&output);
            sf.visible = true;
            sf.opacity = 1.0;
            sf.blend_mode = BlendMode::Add;
            sf.warp = full;
        } else {
            let z = p
                .surface(&resolved_target)
                .map_or(0, |s| s.z)
                .saturating_add(1);
            let sf_id = p.fresh_id("snow-dome");
            p.surfaces.push(Surface {
                id: sf_id,
                output,
                source: source_id,
                z,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Add,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: full,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
    });
    if !done || created_id.is_empty() {
        return None;
    }
    editor.reload_sources();
    editor.status = format!("Dome over Your Mug added over {resolved_target}.");
    Some(created_id)
}

/// Takes Dome over Your Mug off `target_surface` as one undo step.
pub fn take_off_snow_dome(editor: &mut Editor, target_surface: &str) -> bool {
    let Some((source_id, _)) = snow_dome_for_surface(&editor.project, target_surface) else {
        return false;
    };
    take_off_dome_source(editor, &source_id)
}

/// Takes the dome `source_id` off, whether or not its object is still there, as one undo step.
pub fn take_off_dome_source(editor: &mut Editor, source_id: &str) -> bool {
    let Some(cfg) = read_snow_dome(&editor.project, source_id) else {
        return false;
    };
    let locked = editor
        .project
        .surfaces
        .iter()
        .any(|s| (s.source == source_id || s.id == cfg.object) && s.locked);
    if locked {
        editor.status = "Locked. Press L to unlock.".into();
        return false;
    }
    let from = if cfg.object.is_empty() {
        String::new()
    } else {
        format!(" {}", cfg.object)
    };
    let done = editor.edit_named(format!("Take dome off{from}"), |p| {
        p.surfaces.retain(|s| s.source != source_id);
        if !p.source_in_use(source_id) {
            p.sources.retain(|s| s.id != source_id);
            remove_snow_dome(p, source_id);
        }
        p.prune_groups();
    });
    if done {
        editor.reload_sources();
        editor.status = format!("Dome taken off{from}.");
    }
    done
}

/// Puts the dome `source_id` over the surface `object`, on that surface's projector, as one
/// undo step. False when there is no such dome or surface, and while the show runs.
pub fn move_dome_to(editor: &mut Editor, source_id: &str, object: &str) -> bool {
    let Some(mut cfg) = read_snow_dome(&editor.project, source_id) else {
        return false;
    };
    let Some(target) = editor.project.surface(object) else {
        return false;
    };
    let (output, z) = (target.output.clone(), target.z.saturating_add(1));
    object.clone_into(&mut cfg.object);
    let done = editor.edit_named(format!("Dome over {object}"), |p| {
        for s in p.surfaces.iter_mut().filter(|s| s.source == source_id) {
            s.output.clone_from(&output);
            s.z = z;
        }
        write_snow_dome(p, source_id, cfg);
    });
    if done {
        editor.status = format!("The dome is over {object} now.");
    }
    done
}

/// Shakes the dome `source_id`: a moment of the show, not an edit, so it leaves no undo step
/// and works while the show runs. False when it is no dome.
pub fn shake_dome(editor: &mut Editor, source_id: &str) -> bool {
    let Some(mut cfg) = read_snow_dome(&editor.project, source_id) else {
        return false;
    };
    cfg.shake_nonce = cfg.shake_nonce.wrapping_add(1);
    write_snow_dome(&mut editor.project, source_id, cfg);
    editor.status = "The dome is shaken. It settles in about 20 seconds.".into();
    true
}

/// Why a dome is not drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomeTrouble {
    /// The surface it stood over is not in the show, or none was chosen.
    NoObject,
    /// Its object is on another projector than the dome.
    OtherProjector,
}

impl DomeTrouble {
    /// What to tell the person, with what to do about it.
    #[must_use]
    pub fn said(&self) -> &'static str {
        match self {
            Self::NoObject => {
                "The object this dome stood over is gone, so the dome draws nothing. Choose another object below."
            }
            Self::OtherProjector => {
                "The object is on another projector than the dome, so the dome draws nothing. Choose the object below again to bring the dome to it."
            }
        }
    }
}

/// What keeps the dome `source_id` from being drawn, if anything does.
#[must_use]
pub fn dome_trouble(project: &Project, source_id: &str) -> Option<DomeTrouble> {
    let cfg = read_snow_dome(project, source_id)?;
    let Some(object) = project.surface(&cfg.object) else {
        return Some(DomeTrouble::NoObject);
    };
    let mut shown = project
        .surfaces
        .iter()
        .filter(|s| s.source == source_id)
        .peekable();
    let elsewhere = shown.peek().is_some() && shown.all(|s| s.output != object.output);
    elsewhere.then_some(DomeTrouble::OtherProjector)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn missing_object_and_legacy_white_dome_never_light_the_wall() {
        let mut editor = Editor::new(demo_project(), None);
        let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
        // Simulate an old saved file that stored solid white instead of STAND_IN.
        if let Some(src) = editor.project.sources.iter_mut().find(|s| s.id == dome_id) {
            src.kind = SourceKind::Solid { color: [1.0; 4] };
        }
        assert_eq!(lumap_core::stand_in::darken(&mut editor.project), 1);
        assert_eq!(
            editor.project.source(&dome_id).unwrap().kind,
            SourceKind::Solid { color: STAND_IN }
        );
        // Deleting the object leaves DomeTrouble::NoObject and keeps the source black.
        editor.project.surfaces.retain(|s| s.id != "logo");
        assert_eq!(
            dome_trouble(&editor.project, &dome_id),
            Some(DomeTrouble::NoObject)
        );
        assert_eq!(
            editor.project.source(&dome_id).unwrap().kind,
            SourceKind::Solid { color: STAND_IN }
        );
    }
}
