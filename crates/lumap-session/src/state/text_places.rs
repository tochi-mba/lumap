//! The places the editor offers for a clock, a ticker or a widget's words, over every scanned
//! projector, and putting the text on one.

use super::Editor;
use crate::scan::text_bands::{self, TextPlace, TextPlaces, MOST_PLACES};
use lumap_core::project::{BlendMode, Crop, Fit, Project, Surface};
use lumap_core::warp::{Quad, WarpKind};

/// The surface that shows the source `source`: one it was put on by hand, else that of a piece
/// of the ambient scene.
fn showing<'a>(project: &'a Project, source: &str) -> Option<&'a str> {
    let placed = project.surfaces.iter().find(|s| s.source == source);
    placed.map(|s| s.id.as_str()).or_else(|| {
        let pieces = &project.ambient.pieces;
        let piece = pieces.iter().find(|p| p.source == source)?;
        Some(piece.surface.as_str())
    })
}

impl Editor {
    /// Where the text of `source`, at least `min_height_px` projector pixels high, reads well:
    /// at most [`MOST_PLACES`] over every scanned projector of the show, best first. With none,
    /// one sentence says why and what helps.
    #[must_use]
    pub fn text_places(&self, source: &str, min_height_px: u32) -> TextPlaces {
        let mut places = Vec::new();
        let mut why_none = None;
        let mut scanned = false;
        for output in &self.project.outputs {
            let Some(scan) = self.scans.get(&output.id) else {
                continue;
            };
            scanned = true;
            let given = |i: usize| {
                let name = self.scans.found_name(&output.id, i);
                name.map(str::to_string)
            };
            let found = text_bands::find(
                &scan,
                &self.project.surfaces,
                showing(&self.project, source),
                &given,
                min_height_px,
            );
            places.extend(found.places);
            why_none = why_none.or(found.why_none);
        }
        if !scanned {
            let loading = self
                .project
                .outputs
                .iter()
                .any(|o| self.scans.loading(&o.id));
            why_none = Some(if loading {
                "The scan is still loading. The places for this text show here when it is in."
                    .into()
            } else {
                "Scan the room, and lumap offers the places in it where this text reads well."
                    .into()
            });
        }
        places.sort_by(|a: &TextPlace, b| b.score.total_cmp(&a.score));
        places.truncate(MOST_PLACES);
        TextPlaces {
            why_none: why_none.filter(|_| places.is_empty()),
            places,
        }
    }

    /// Puts the text of `source` on `place`, in front of what is there, as one undo step: the
    /// surface that shows it moves, or a new one is made when none does. Says what it did in the
    /// status line, or why not. Returns whether the text is there now.
    pub fn put_text_at(&mut self, source: &str, place: &TextPlace) -> bool {
        if self.show_mode {
            self.problem("Leave show mode to move the text.");
            return false;
        }
        let there = showing(&self.project, source).map(str::to_string);
        if let Some(id) = &there {
            if self.project.surface(id).is_some_and(|s| s.locked) {
                self.problem(format!(
                    "{id} is locked, so the text stays where it is. Unlock it to move it."
                ));
                return false;
            }
        }
        let warp = WarpKind::Quad(Quad {
            corners: place.corners,
        });
        let output = place.projector.clone();
        let new = self.fresh_id("text");
        let shown = source.to_string();
        let label = format!("Move {source}: {}", place.name);
        let done = self.edit_named(label, move |p| {
            let z = p.next_z_for_output(&output);
            let at = there.and_then(|id| p.surfaces.iter().position(|s| s.id == id));
            if let Some(at) = at {
                let s = &mut p.surfaces[at];
                let before = std::mem::replace(&mut s.output, output.clone());
                s.warp = warp;
                s.z = z;
                s.visible = true;
                // It is no longer on the edge or the face it was made for.
                s.room_edge = None;
                s.face_anchor = None;
                s.made_from = None;
                p.normalize_surface_order(&before);
            } else {
                p.surfaces
                    .push(text_surface(new, output.clone(), shown, z, warp));
            }
            p.normalize_surface_order(&output);
        });
        if done {
            self.status = format!("{source} is now here: {}. Undo puts it back.", place.name);
        }
        done
    }
}

/// A plain surface showing `source`.
fn text_surface(id: String, output: String, source: String, z: i32, warp: WarpKind) -> Surface {
    Surface {
        id,
        output,
        source,
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp,
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    }
}

#[cfg(test)]
#[path = "text_places_tests.rs"]
mod tests;
