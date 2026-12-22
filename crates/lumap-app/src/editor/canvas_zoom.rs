//! Zooming the Map canvas without a wheel: three buttons in its corner, their keys, and the
//! limit that keeps the picture in view.

use super::canvas::{view_rect, CanvasState, MAX_ZOOM, MIN_ZOOM};
use eframe::egui::{self, vec2, Rect};

/// How much nearer or farther one press goes.
const STEP: f32 = 1.25;

/// How much of the picture stays in view, in points, however far it is moved.
const KEPT: f32 = 48.0;

/// The room the buttons take in the canvas's bottom-right corner.
pub(super) const CORNER: egui::Vec2 = vec2(120.0, 32.0);

impl CanvasState {
    /// One step nearer (`closer`) or farther, round the middle of the canvas.
    pub(super) fn zoom_step(&mut self, closer: bool) {
        if let Some(base) = self.base_rect {
            let factor = if closer { STEP } else { 1.0 / STEP };
            self.zoom_at(factor, base.center(), base);
        }
    }

    /// Brings the picture back when it was moved out of `area`, so that a piece of it shows.
    pub(super) fn keep_in_view(&mut self, base: Rect, area: Rect) {
        let half = view_rect(base, self.zoom, egui::Vec2::ZERO).size() * 0.5;
        let kept = egui::Vec2::splat(KEPT).min(half).min(area.size() * 0.5);
        let centre = base.center();
        let least = area.min + kept - half - centre;
        let most = area.max - kept + half - centre;
        self.pan = self.pan.max(least).min(most);
    }
}

/// The three buttons, in the bottom-right corner of `area`.
pub(super) fn buttons(ui: &mut egui::Ui, state: &mut CanvasState, area: Rect) {
    let corner = Rect::from_min_max(
        area.right_bottom() - CORNER,
        area.right_bottom() - vec2(6.0, 4.0),
    );
    let button = |text: &str| {
        let side = crate::theme::TARGET;
        egui::Button::new(text.to_string()).min_size(vec2(side, side))
    };
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(corner).layout(layout);
    ui.scope_builder(place, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui
            .add(button("Fit"))
            .on_hover_text("Show the whole picture (0)")
            .clicked()
        {
            state.reset_view();
        }
        let out = ui
            .add_enabled(state.zoom > MIN_ZOOM, button("-"))
            .on_hover_text("Zoom out (-)")
            .on_disabled_hover_text("This is as far out as it goes.");
        if crate::theme::named(out, "Zoom out").clicked() {
            state.zoom_step(false);
        }
        let near = ui
            .add_enabled(state.zoom < MAX_ZOOM, button("+"))
            .on_hover_text("Zoom in (+)")
            .on_disabled_hover_text("This is as near as it goes.");
        if crate::theme::named(near, "Zoom in").clicked() {
            state.zoom_step(true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Vec2};

    #[test]
    fn a_piece_of_the_picture_stays_in_view_however_far_it_is_moved() {
        let area = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(800.0, 600.0));
        let base = super::super::canvas::fit_rect(area, 16.0 / 9.0);
        for zoom in [MIN_ZOOM, 1.0, MAX_ZOOM] {
            for way in [
                vec2(1e6, 0.0),
                vec2(-1e6, 0.0),
                vec2(0.0, 1e6),
                vec2(-1e6, -1e6),
            ] {
                let mut s = CanvasState {
                    zoom,
                    pan: way,
                    ..Default::default()
                };
                s.keep_in_view(base, area);
                let seen = view_rect(base, s.zoom, s.pan).intersect(area);
                assert!(
                    seen.width() > KEPT - 1.0 && seen.height() > KEPT - 1.0,
                    "{zoom} {way:?}: {seen:?}"
                );
            }
        }
        // What is in view already stays where it is.
        let mut s = CanvasState {
            pan: vec2(120.0, -40.0),
            ..Default::default()
        };
        s.keep_in_view(base, area);
        assert_eq!(s.pan, vec2(120.0, -40.0));
    }
}
