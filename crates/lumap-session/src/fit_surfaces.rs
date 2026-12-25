//! *Fit to scan* for several surfaces at once: each lined up with what its projector's scan saw
//! around it, all of it one undo step, and an account of which moved, which were right already
//! and which could not be fitted, with the reason.

use crate::scan::surface;
use crate::square::{squared, SquareMode, ONE_FACE};
use crate::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::{SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::words::count;

/// A surface whose corners all go less far than this, in projector pixels, was right already.
const STAYS: f64 = 1.0;

/// One way a four-corner surface follows what the scan saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Each side onto its edge, where the photo tells which that is.
    SnapToEdges,
    /// True horizontal and vertical on the wall.
    MakeLevel,
    /// A rectangle on the wall itself, from the room's own straight edges.
    Square,
    /// A rectangle in the camera's view ("square as I see it").
    SquareAsSeen,
}

impl Fit {
    /// The name of the undo step for `n` surfaces.
    fn step(self, n: usize) -> String {
        let surfaces = count(n, "surface");
        match self {
            Self::SnapToEdges => format!("Snap {surfaces} to edges"),
            Self::MakeLevel => format!("Make {surfaces} level"),
            Self::Square => format!("Square {surfaces} to the object"),
            Self::SquareAsSeen => format!("Square {surfaces} as seen"),
        }
    }
}

/// What fitting several surfaces did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fitted {
    /// The surfaces that moved.
    pub moved: Vec<String>,
    /// Those that were right already.
    pub stayed: Vec<String>,
    /// Those left as they were, each with the reason.
    pub left: Vec<(String, &'static str)>,
    /// Sides of the others left alone, as the photo does not tell where their edge is.
    pub sides_left: usize,
}

impl Fitted {
    /// What happened, in sentences.
    #[must_use]
    pub fn words(&self) -> String {
        let mut said = Vec::new();
        if self.moved.is_empty() {
            said.push("No surface moved.".to_string());
        } else {
            said.push(format!("Moved {}.", count(self.moved.len(), "surface")));
        }
        match self.stayed.len() {
            0 => {}
            1 => said.push("1 fitted already.".into()),
            n => said.push(format!("{n} fitted already.")),
        }
        if self.sides_left > 0 {
            let sides = count(self.sides_left, "side");
            said.push(format!(
                "Left {sides} alone: the photo does not tell the edge there."
            ));
        }
        if !self.left.is_empty() {
            let each: Vec<String> = self
                .left
                .iter()
                .map(|(id, why)| format!("{id} ({why})"))
                .collect();
            let n = self.left.len();
            said.push(format!("Could not fit {n}: {}.", each.join(", ")));
        }
        if !self.moved.is_empty() {
            said.push("One Undo takes all of it back.".into());
        }
        said.join(" ")
    }
}

impl Editor {
    /// Fits every one of the surfaces `ids` to its projector's scan, as one undo step. A surface
    /// that cannot be fitted stays as it is and is named in the answer, with the reason.
    pub fn fit_surfaces(&mut self, ids: &[String], fit: Fit) -> Result<Fitted, String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let mut done = Fitted::default();
        let mut warps: Vec<(String, WarpKind)> = Vec::new();
        for id in ids {
            match self.fitted(id, fit, &mut done.sides_left) {
                Ok(Some(corners)) => {
                    warps.push((id.clone(), WarpKind::Quad(Quad { corners })));
                    done.moved.push(id.clone());
                }
                Ok(None) => done.stayed.push(id.clone()),
                Err(why) => done.left.push((id.clone(), why)),
            }
        }
        if !warps.is_empty() {
            self.edit_named(fit.step(warps.len()), move |p| {
                for (id, warp) in warps {
                    if let Some(s) = p.surface_mut(&id) {
                        s.warp = warp;
                    }
                }
            });
        }
        if done.moved.is_empty() && done.stayed.is_empty() {
            self.problem(done.words());
        } else {
            self.status = done.words();
        }
        Ok(done)
    }

    /// Where `fit` puts the corners of surface `id`; `None` when they are there already, and an
    /// error with the reason when it cannot be fitted. Sides that snapping leaves alone on a
    /// surface that could be fitted are added to `sides_left`.
    fn fitted(
        &self,
        id: &str,
        fit: Fit,
        sides_left: &mut usize,
    ) -> Result<Option<[Vec2; 4]>, &'static str> {
        let surface = self.project.surface(id).ok_or("it is gone")?;
        if surface.locked {
            return Err("it is locked");
        }
        if self.draws_the_room(surface) {
            return Err("it draws the whole room");
        }
        let WarpKind::Quad(before) = &surface.warp else {
            return Err("it is curved");
        };
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or("its projector has no scan")?;
        let from_pairs = |c: [[f64; 2]; 4]| c.map(|[x, y]| Vec2::new(x, y));
        let corners = match fit {
            Fit::SnapToEdges => {
                let snap = surface::snap_surface_to_edges(&scan, surface, None)
                    .ok_or("the scan read too little of it")?;
                if snap.moved() + snap.right() == 0 {
                    return Err("the photo does not tell where its edges are");
                }
                *sides_left += snap.left();
                if snap.moved() == 0 {
                    return Ok(None);
                }
                from_pairs(snap.corners)
            }
            Fit::MakeLevel => surface::level_surface_on_wall(&scan, surface)
                .map(from_pairs)
                .ok_or("the scan read too little of it")?,
            Fit::Square | Fit::SquareAsSeen => {
                let mode = if fit == Fit::Square {
                    SquareMode::OnWall
                } else {
                    SquareMode::AsSeen
                };
                let found =
                    squared(&scan, surface, mode).ok_or("the scan read too little of it")?;
                if found.flat < ONE_FACE {
                    return Err("it spans more than one flat face");
                }
                found.corners
            }
        };
        if !corners.iter().all(|c| c.is_finite()) {
            return Err("the scan read too little of it");
        }
        let (w, h) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
        let farthest = before
            .corners
            .iter()
            .zip(&corners)
            .map(|(a, b)| ((a.x - b.x) * w).hypot((a.y - b.y) * h))
            .fold(0.0, f64::max);
        Ok((farthest >= STAYS).then_some(corners))
    }

    /// Whether `surface` draws through the scan of the whole room, where corners do nothing.
    pub(crate) fn draws_the_room(&self, surface: &Surface) -> bool {
        self.project
            .source(&surface.source)
            .is_some_and(|s| matches!(s.kind, SourceKind::RoomView { .. }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::outline_surface::add_outline_surface;
    use lumap_core::project::demo_project;

    /// The demo with two upright rectangles on its first projector, which has a leaning scan.
    fn two_panels() -> (Editor, Vec<String>) {
        let mut editor = Editor::new(demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let ids = [("panel", 0.3), ("shelf", 0.35)]
            .map(|(name, from)| {
                let to = 1.0 - from;
                let corners = [[from, from], [to, from], [to, to], [from, to]];
                add_outline_surface(&mut editor, &output, name, &corners).unwrap()
            })
            .to_vec();
        editor.scans.put(crate::scan::leaning_scan(&output));
        (editor, ids)
    }

    fn warp(editor: &Editor, id: &str) -> WarpKind {
        editor.project.surface(id).unwrap().warp.clone()
    }

    #[test]
    fn several_surfaces_are_fitted_in_one_step_and_the_rest_say_why_not() {
        let (mut editor, mut ids) = two_panels();
        editor.project.surface_mut("wall-left").unwrap().locked = true;
        ids.extend(["wall-left".into(), "wall-right".into()]);
        let before: Vec<WarpKind> = ids.iter().map(|id| warp(&editor, id)).collect();
        let steps = editor.history.undo_len();

        let done = editor.fit_surfaces(&ids, Fit::SquareAsSeen).unwrap();
        assert_eq!(done.moved, ids[..2]);
        assert!(done.stayed.is_empty());
        assert_eq!(
            done.left,
            [
                ("wall-left".to_string(), "it is locked"),
                ("wall-right".to_string(), "its projector has no scan"),
            ]
        );
        assert_eq!(editor.history.undo_len(), steps + 1);
        assert_eq!(
            editor.history.undo_label(),
            Some("Square 2 surfaces as seen")
        );
        for (id, was) in ids.iter().zip(&before).take(2) {
            assert_ne!(warp(&editor, id), *was, "{id}");
        }
        assert_eq!(
            editor.status,
            "Moved 2 surfaces. Could not fit 2: wall-left (it is locked), wall-right (its \
             projector has no scan). One Undo takes all of it back."
        );

        // Again: they fit already, so nothing moves and there is nothing more to undo.
        let again = editor.fit_surfaces(&ids[..2], Fit::SquareAsSeen).unwrap();
        assert_eq!(again.stayed, ids[..2], "{again:?}");
        assert_eq!(editor.history.undo_len(), steps + 1);

        assert!(editor.undo());
        for (id, was) in ids.iter().zip(&before) {
            assert_eq!(warp(&editor, id), *was, "{id}");
        }
    }

    #[test]
    fn nothing_is_fitted_live_or_where_nothing_was_seen() {
        let (mut editor, ids) = two_panels();
        // The drawn room has one even grey wall: no edge anywhere.
        let done = editor.fit_surfaces(&ids, Fit::SnapToEdges).unwrap();
        assert_eq!(done.left.len(), 2, "{done:?}");
        assert!(done
            .words()
            .starts_with("No surface moved. Could not fit 2"));
        assert_eq!(editor.problem.as_deref(), Some(done.words().as_str()));

        editor.show_mode = true;
        let refused = editor.fit_surfaces(&ids, Fit::SquareAsSeen).unwrap_err();
        assert!(refused.contains("Leave show mode"), "{refused}");
    }
}
