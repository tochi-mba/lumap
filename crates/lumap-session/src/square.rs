//! "Square to the object": a four-corner surface's corners moved so its picture is a rectangle
//! on the face it lies on, as the camera sees it (see [`lumap_vision::square`]). One undo step;
//! a checkerboard can go on it in the same step, which shows at a glance whether it is square.

use super::Editor;
use crate::scan::ScanData;

pub mod picture;
pub mod pins;
use lumap_core::geom::Vec2;
use lumap_core::project::{Source, SourceKind, Surface, TestPattern};
use lumap_core::warp::{Quad, WarpKind};

/// The checkerboard source "with a checkerboard" puts on a squared surface.
pub const CHECKER: &str = "checker";

/// What squaring did.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Done {
    /// The new corners, normalised output coordinates.
    pub corners: [[f64; 2]; 4],
    /// How far the farthest corner moved, in projector pixels.
    pub moved: f64,
    /// The share of the surface on one flat face, 0 to 1 (low: it spans several).
    pub flat: f64,
}

/// How a four-corner surface is squared from a scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SquareMode {
    /// Make the surface a true rectangle **on the wall** using the room's own straight edges
    /// (falling back to the camera's view when the face lacks enough lines).
    #[default]
    OnWall,
    /// Make the surface a rectangle in the camera's straightened view ("square as I see it").
    AsSeen,
}

/// Less of a surface than this on one flat face means it spans more than one.
pub(crate) const ONE_FACE: f64 = 0.6;

/// Where squaring puts a surface.
pub(crate) struct Squared {
    /// The new corners, 0 to 1 in the projector's picture.
    pub(crate) corners: [Vec2; 4],
    /// How far the farthest corner goes, in projector pixels.
    pub(crate) moved: f64,
    /// The share of the surface on one flat face, 0 to 1.
    pub(crate) flat: f64,
    /// Squared on the wall itself, not only in the camera's view.
    pub(crate) on_wall: bool,
}

/// Works out where `mode` puts the corners of a four-corner `surface` from its projector's
/// `scan`, and changes nothing. `None` when the camera saw too little of it, or it is a curve.
pub(crate) fn squared(scan: &ScanData, surface: &Surface, mode: SquareMode) -> Option<Squared> {
    let WarpKind::Quad(q) = &surface.warp else {
        return None;
    };
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let px = q.corners.map(|p| Vec2::new(p.x * w, p.y * h));
    let on_wall = match mode {
        SquareMode::OnWall => crate::scan::surface::square_surface_on_wall(scan, surface),
        SquareMode::AsSeen => None,
    };
    let (found, on_wall) = if let Some(found) = on_wall {
        (found, true)
    } else {
        let lens = scan.lens();
        let found = lumap_vision::square::square_with_lens(&scan.map, px, lens.as_ref())?;
        (found, false)
    };
    let moved = px
        .iter()
        .zip(&found.corners)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max);
    Some(Squared {
        corners: found.corners.map(|p| Vec2::new(p.x / w, p.y / h)),
        moved,
        flat: found.flat,
        on_wall,
    })
}

/// Squares surface `id` to the face it lies on, from its projector's scan, and with `checker`
/// shows a checkerboard on it. Uses wall-plane squaring when the face's edges give its direction,
/// falling back to the camera's view. One undo step.
pub fn square_surface(editor: &mut Editor, id: &str, checker: bool) -> Result<Done, String> {
    square_surface_with_mode(editor, id, checker, SquareMode::OnWall)
}

/// Squares surface `id` from its projector's scan in the requested [`SquareMode`]. One undo step.
pub fn square_surface_with_mode(
    editor: &mut Editor,
    id: &str,
    checker: bool,
    mode: SquareMode,
) -> Result<Done, String> {
    let surface = editor
        .project
        .surface(id)
        .cloned()
        .ok_or_else(|| format!("No surface {id}."))?;
    if surface.locked {
        return Err(crate::state::lock::locked_words(id));
    }
    if !matches!(surface.warp, WarpKind::Quad(_)) {
        return Err("Squaring works on a four-corner surface.".into());
    }
    let scan = editor
        .scans
        .get(&surface.output)
        .ok_or_else(|| format!("{} has no scan: scan the room first.", surface.output))?;
    let Squared {
        corners,
        moved,
        flat,
        on_wall,
    } = squared(&scan, &surface, mode).ok_or(
        "The camera saw too little of this surface to square it: move a corner onto the \
         object, or scan it closer.",
    )?;
    let id = id.to_string();
    editor.edit(move |p| {
        if checker && p.source(CHECKER).is_none() {
            p.sources.push(Source {
                id: CHECKER.into(),
                kind: SourceKind::TestPattern {
                    pattern: TestPattern::Checker,
                },
            });
        }
        if let Some(s) = p.surface_mut(&id) {
            s.warp = WarpKind::Quad(Quad { corners });
            if checker {
                s.source = CHECKER.into();
                s.fit = lumap_core::project::Fit::default();
            }
        }
    });
    if checker {
        editor.reload_sources();
    }
    editor.status = if flat < ONE_FACE {
        "Squared, but this surface spans more than one face: square each face on its own.".into()
    } else if on_wall {
        format!("Squared to the object on the wall (corners moved up to {moved:.0} px).")
    } else {
        format!("Squared to the object (corners moved up to {moved:.0} px).")
    };
    Ok(Done {
        corners: corners.map(|p| [p.x, p.y]),
        moved: (moved * 10.0).round() / 10.0,
        flat: (flat * 100.0).round() / 100.0,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_in_projector_pixels_is_squared_to_the_leaning_wall_in_one_step() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let id = crate::outline_surface::add_outline_surface(
            &mut editor,
            &output,
            "panel",
            &[[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]],
        )
        .unwrap();
        assert!(square_surface(&mut editor, &id, false)
            .unwrap_err()
            .contains("no scan"));
        let mut scan = crate::scan::leaning_scan(&output);
        scan.projector.clone_from(&output);
        editor.scans.put(scan);
        let before = editor.project.surface(&id).unwrap().clone();
        let done = square_surface(&mut editor, &id, true).unwrap();
        assert!(done.flat > 0.9 && done.moved > 1.0, "{done:?}");
        let after = editor.project.surface(&id).unwrap();
        assert_eq!(after.source, CHECKER);
        assert!(editor.project.source(CHECKER).is_some());
        let WarpKind::Quad(q) = &after.warp else {
            panic!("still a quad");
        };
        assert!((q.corners[0].x - done.corners[0][0]).abs() < 1e-12);
        // One undo puts the corners and the source back.
        editor.undo();
        let back = editor.project.surface(&id).unwrap();
        assert_eq!(back.warp, before.warp);
        assert_eq!(back.source, before.source);
        // A surface that is not a quad, or not there, says so.
        assert!(square_surface(&mut editor, "nope", false).is_err());
        // Explicit "square as I see it" choice also succeeds.
        let as_seen =
            square_surface_with_mode(&mut editor, &id, false, SquareMode::AsSeen).unwrap();
        assert!(as_seen.flat > 0.9);
    }
}
