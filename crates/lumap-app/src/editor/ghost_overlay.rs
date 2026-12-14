//! The Co-Pilot's pending change painted in place: while an approval waits, each surface it
//! touches is drawn as a translucent outline and fill over the real surface on the Map canvas
//! and on the Stage view. Painting only: it takes no pointer input and changes no hit testing.

use super::assistant::{GhostKind, GhostShape, PendingApproval};
use crate::theme::{LIVE, SIGNAL};
use eframe::egui::{self, Rect};

/// The ghost the canvas paints, copied from the pending approval each frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GhostOverlay {
    /// Surfaces the pending step touches, as they would be after it.
    pub shapes: Vec<GhostShape>,
    /// How many ghost shapes the last canvas or stage frame painted (painted shapes are not in
    /// the accessibility tree, so tests read this).
    pub drawn: usize,
}

impl GhostOverlay {
    /// Takes the ghost of `pending`, or clears it when nothing waits for approval.
    pub fn sync(&mut self, pending: Option<&PendingApproval>) {
        match pending {
            Some(p) if !p.ghost.is_empty() => {
                if self.shapes != p.ghost {
                    self.shapes.clone_from(&p.ghost);
                }
            }
            _ => {
                self.shapes.clear();
                self.drawn = 0;
            }
        }
    }

    /// Paints the ghost of every shape on `output` into `rect` (the output's picture, 0 to 1 in
    /// both axes). Returns how many shapes it painted.
    pub fn paint_output(&self, painter: &egui::Painter, rect: Rect, output: &str) -> usize {
        let mut n = 0;
        for g in self.shapes.iter().filter(|g| g.output == output) {
            if g.points.len() < 3 {
                continue;
            }
            let pts: Vec<egui::Pos2> = g
                .points
                .iter()
                .map(|p| rect.min + egui::vec2(p[0] * rect.width(), p[1] * rect.height()))
                .collect();
            let colour = colour(g.kind);
            painter.add(egui::Shape::convex_polygon(
                pts,
                colour.gamma_multiply(0.25),
                egui::Stroke::new(1.5, colour),
            ));
            n += 1;
        }
        n
    }

    /// The Map canvas: paints the ghost of the one output shown and records the count.
    pub fn paint_canvas(&mut self, painter: &egui::Painter, rect: Rect, output: &str) {
        self.drawn = self.paint_output(painter, rect, output);
    }

    /// The Stage view: paints the ghost over every placed output and records the count.
    pub fn paint_stage(&mut self, painter: &egui::Painter, placed: &[(String, Rect)]) {
        self.drawn = placed
            .iter()
            .map(|(id, r)| self.paint_output(painter, *r, id))
            .sum();
    }
}

/// Signal for added and changed surfaces, live for removed ones.
#[must_use]
pub fn colour(kind: GhostKind) -> egui::Color32 {
    if kind == GhostKind::Removed {
        LIVE
    } else {
        SIGNAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(ghost: Vec<GhostShape>) -> PendingApproval {
        PendingApproval {
            id: "r".into(),
            action: "a".into(),
            summary: "s".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost,
        }
    }

    fn shape(output: &str, kind: GhostKind) -> GhostShape {
        GhostShape {
            output: output.into(),
            surface: "s".into(),
            points: vec![[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
            kind,
        }
    }

    #[test]
    fn sync_follows_the_pending_approval_and_clears_with_it() {
        let mut g = GhostOverlay::default();
        g.sync(Some(&pending(vec![shape("left", GhostKind::Added)])));
        assert_eq!(g.shapes.len(), 1);
        g.drawn = 1;
        g.sync(None);
        assert!(g.shapes.is_empty());
        assert_eq!(g.drawn, 0);
    }

    #[test]
    fn removed_surfaces_are_live_and_the_rest_signal() {
        assert_eq!(colour(GhostKind::Removed), LIVE);
        assert_eq!(colour(GhostKind::Added), SIGNAL);
        assert_eq!(colour(GhostKind::Changed), SIGNAL);
    }

    #[test]
    fn only_the_shapes_on_an_output_are_painted_there() {
        let ctx = egui::Context::default();
        let mut g = GhostOverlay::default();
        g.sync(Some(&pending(vec![
            shape("left", GhostKind::Changed),
            shape("right", GhostKind::Removed),
            shape("left", GhostKind::Added),
        ])));
        let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 50.0));
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), rect);
        g.paint_canvas(&painter, rect, "left");
        assert_eq!(g.drawn, 2);
        let placed = vec![("left".to_string(), rect), ("right".to_string(), rect)];
        g.paint_stage(&painter, &placed);
        assert_eq!(g.drawn, 3);
    }
}
