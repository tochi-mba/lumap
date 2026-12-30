//! The Co-Pilot's pending change and frame-scoped press previews painted in place: while an
//! approval waits or a control is pointed at (hover or keyboard focus), each affected surface or
//! region is drawn as a translucent outline and fill over the Map canvas and Stage view. Painting
//! only: it takes no pointer input, changes no hit testing, and never shows in Show Mode.

use super::assistant::{GhostKind, GhostShape, PendingApproval};
use super::canvas::PressPreview;
use crate::theme::{INK, LIVE, SIGNAL, TEXT};
use eframe::egui::{self, Rect, Stroke, Vec2 as EVec2};

const DEST_ID: &str = "light-destination";
const PREVIEW_ID: &str = "lumap-press-preview";

/// True when a control is pointed at by the mouse or has keyboard focus (and is usable).
pub(crate) fn is_pointed(response: &egui::Response) -> bool {
    response.enabled() && (response.hovered() || response.has_focus()) && !response.dragged()
}

/// One frame of editor-only feedback. Never included in the output scene.
#[derive(Clone, Copy, Default)]
pub(crate) enum Destination {
    #[default]
    Library,
    Selected,
    Whole,
    New,
}

impl Destination {
    pub(crate) fn point(self, response: &egui::Response) {
        if is_pointed(response) {
            let frame = response.ctx.cumulative_frame_nr();
            response
                .ctx
                .data_mut(|d| d.insert_temp(egui::Id::unique(DEST_ID), (frame, self)));
        }
    }

    pub(crate) fn take(ctx: &egui::Context) -> Option<Self> {
        let (frame, value) =
            ctx.data_mut(|d| d.remove_temp::<(u64, Self)>(egui::Id::unique(DEST_ID)))?;
        (frame == ctx.cumulative_frame_nr()).then_some(value)
    }

    pub(crate) fn caption(painter: &egui::Painter, at: egui::Pos2, text: &str) {
        let font = egui::FontId::proportional(13.0);
        let galley = painter.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
        let rect = egui::Align2::CENTER_CENTER.anchor_size(at, galley.size());
        painter.rect_filled(rect.expand(4.0), 3.0, INK);
        painter.galley(rect.min, galley, egui::Color32::WHITE);
    }
}

/// Frame-scoped press preview requested by any hovered or keyboard-focused control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewRequest {
    /// Target projector, normalized outline, and short label.
    pub preview: PressPreview,
    /// Only when `true` (and outside Show Mode) should the caller also glow this region on the wall.
    pub on_wall: bool,
}

impl PreviewRequest {
    /// Records this preview for the current frame if `response` is hovered or keyboard-focused.
    pub fn point(self, response: &egui::Response) {
        if is_pointed(response) {
            let frame = response.ctx.cumulative_frame_nr();
            response
                .ctx
                .data_mut(|d| d.insert_temp(egui::Id::unique(PREVIEW_ID), (frame, self)));
        }
    }

    /// Consumes the press preview for the current frame, returning `None` if expired or unset.
    #[must_use]
    pub fn take(ctx: &egui::Context) -> Option<Self> {
        let (frame, value) =
            ctx.data_mut(|d| d.remove_temp::<(u64, Self)>(egui::Id::unique(PREVIEW_ID)))?;
        (frame == ctx.cumulative_frame_nr()).then_some(value)
    }

    /// Consumes the current-frame preview and lights up the wall glow when not in show mode.
    #[must_use]
    pub fn take_and_glow(
        ctx: &egui::Context,
        editor: &mut lumap_session::Editor,
    ) -> Option<PressPreview> {
        let req = Self::take(ctx)?;
        if editor.show_mode {
            return None;
        }
        if req.on_wall && req.preview.outline.len() == 4 {
            editor.glow_at(
                &req.preview.output,
                [
                    req.preview.outline[0],
                    req.preview.outline[1],
                    req.preview.outline[2],
                    req.preview.outline[3],
                ],
            );
        }
        Some(req.preview)
    }
}

impl PressPreview {
    /// Records a canvas-only press preview for this frame when `response` is hovered or focused.
    pub fn point(&self, response: &egui::Response) {
        PreviewRequest {
            preview: self.clone(),
            on_wall: false,
        }
        .point(response);
    }

    /// Records a press preview for this frame with an explicit wall-glow opt-in flag.
    #[cfg(test)]
    pub fn point_on_wall(&self, response: &egui::Response, on_wall: bool) {
        PreviewRequest {
            preview: self.clone(),
            on_wall,
        }
        .point(response);
    }
}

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
                Stroke::new(1.5, colour),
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

    /// Paints a frame-scoped press preview onto the Map canvas if `output` matches and
    /// `show_mode` is off. Never draws in Show Mode.
    pub fn paint_press_preview(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        output: &str,
        show_mode: bool,
        preview: &PressPreview,
    ) -> bool {
        if show_mode || preview.output != output || preview.outline.len() < 3 {
            return false;
        }
        paint_preview_polygon(painter, rect, preview);
        self.drawn += 1;
        true
    }

    /// Paints a frame-scoped press preview over the matching placed output in Stage view.
    /// Never draws in Show Mode.
    pub fn paint_stage_preview(
        &mut self,
        painter: &egui::Painter,
        placed: &[(String, Rect)],
        show_mode: bool,
        preview: &PressPreview,
    ) -> bool {
        if show_mode {
            return false;
        }
        let mut any = false;
        for (id, rect) in placed {
            if self.paint_press_preview(painter, *rect, id, false, preview) {
                any = true;
            }
        }
        any
    }
}

fn paint_preview_polygon(painter: &egui::Painter, rect: Rect, preview: &PressPreview) {
    let pts: Vec<egui::Pos2> = preview
        .outline
        .iter()
        .map(|p| rect.min + EVec2::new(p.x as f32, p.y as f32) * rect.size())
        .collect();
    let dark = Stroke::new(4.5, INK.gamma_multiply(0.7));
    painter.add(egui::Shape::closed_line(pts.clone(), dark));
    let at = pts[0] - EVec2::new(0.0, 6.0);
    let fill = SIGNAL.gamma_multiply(0.35);
    let line = Stroke::new(2.5, SIGNAL);
    painter.add(egui::Shape::convex_polygon(pts, fill, line));
    if !preview.words.is_empty() {
        let text = painter.layout_no_wrap(
            preview.words.clone(),
            egui::FontId::proportional(12.0),
            TEXT,
        );
        let desired = Rect::from_min_size(at - EVec2::new(0.0, text.size().y), text.size());
        let min_x = desired.min.x.clamp(
            rect.min.x + 6.0,
            (rect.max.x - text.size().x - 6.0).max(rect.min.x + 6.0),
        );
        let min_y = desired.min.y.clamp(
            rect.min.y + 6.0,
            (rect.max.y - text.size().y - 6.0).max(rect.min.y + 6.0),
        );
        let tag = Rect::from_min_size(egui::pos2(min_x, min_y), text.size());
        painter.rect_filled(tag.expand(3.0), 4.0, INK.gamma_multiply(0.88));
        painter.galley(tag.min, text, TEXT);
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
            pending_needs_computer: false,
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

#[cfg(test)]
#[test]
fn destination_expires_after_one_paint() {
    let ctx = egui::Context::default();
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(DEST_ID), (frame, Destination::Whole)));
    assert!(matches!(Destination::take(&ctx), Some(Destination::Whole)));
    assert!(Destination::take(&ctx).is_none());
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;
    use lumap_core::geom::Vec2;

    fn sample_preview() -> PressPreview {
        PressPreview {
            output: "left".into(),
            outline: vec![
                Vec2::new(0.1, 0.1),
                Vec2::new(0.9, 0.1),
                Vec2::new(0.9, 0.9),
                Vec2::new(0.1, 0.9),
            ],
            words: "Shelf edge".into(),
        }
    }

    #[test]
    fn preview_triggers_on_hover_and_keyboard_focus_and_expires() {
        #[derive(Default)]
        struct Seen {
            req: Option<PreviewRequest>,
            second_take: Option<PreviewRequest>,
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(320.0, 120.0))
            .build_ui_state(
                |ui, seen: &mut Seen| {
                    let r = ui.button("Apply look");
                    sample_preview().point_on_wall(&r, true);
                    let _other = ui.button("Other");
                    seen.req = PreviewRequest::take(ui.ctx());
                    seen.second_take = PreviewRequest::take(ui.ctx());
                },
                Seen::default(),
            );
        h.run_steps(2);
        assert!(h.state().req.is_none());

        // Keyboard focus triggers press preview without hovering.
        h.get_by_label("Apply look").focus();
        h.run_steps(2);
        let Some(req) = h.state().req.clone() else {
            panic!("focus must set preview");
        };
        assert_eq!(req.preview.output, "left");
        assert_eq!(req.preview.words, "Shelf edge");
        assert!(req.on_wall);
        assert!(h.state().second_take.is_none(), "single take per frame");

        // Moving focus away clears it on the next frame.
        h.get_by_label("Other").focus();
        h.run_steps(2);
        assert!(h.state().req.is_none());

        // Hovering triggers press preview as well.
        h.get_by_label("Apply look").hover();
        h.run_steps(2);
        let Some(req) = h.state().req.clone() else {
            panic!("hover must set preview");
        };
        assert_eq!(req.preview.output, "left");
        assert!(req.on_wall);
    }

    #[test]
    fn destination_triggers_on_keyboard_focus_as_well_as_hover() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(320.0, 120.0))
            .build_ui_state(
                |ui, seen: &mut Option<Destination>| {
                    let r = ui.button("+ Add");
                    Destination::New.point(&r);
                    *seen = Destination::take(ui.ctx());
                },
                None,
            );
        h.run_steps(2);
        assert!(h.state().is_none());

        h.get_by_label("+ Add").focus();
        h.run_steps(2);
        assert!(matches!(h.state(), Some(Destination::New)));
    }

    #[test]
    fn press_preview_is_suppressed_in_show_mode() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let mut g = GhostOverlay::default();
        let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), rect);
        let preview = sample_preview();

        assert!(!g.paint_press_preview(&painter, rect, "left", true, &preview));
        assert_eq!(g.drawn, 0);
        let placed = vec![("left".to_string(), rect)];
        assert!(!g.paint_stage_preview(&painter, &placed, true, &preview));
        assert_eq!(g.drawn, 0);

        assert!(g.paint_press_preview(&painter, rect, "left", false, &preview));
        assert_eq!(g.drawn, 1);
        assert!(g.paint_stage_preview(&painter, &placed, false, &preview));
        assert_eq!(g.drawn, 2);
    }
}
