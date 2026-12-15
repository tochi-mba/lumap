//! Keeps the main window's textures alive while the windows inside its frame are painted.
//!
//! The projector windows and the detached simulator are immediate viewports: each runs a whole
//! egui pass, and is painted, in the middle of the main window's frame. egui throws a small
//! picture it made for one frame (the gradients of the colour picker) away when a pass ends
//! without having used it, whoever's pass that was, and the window being painted then frees
//! it. With two windows inside the frame the second one's pass threw out what the main window
//! had just drawn with and not yet painted: the picker came out blank, with a "Missing
//! texture" warning for each gradient, every frame. Holding every texture from before the
//! first inner window until after the last leaves the freeing to the main window, which does
//! it once it has been painted.

use eframe::egui::{Context, TextureId};
use std::collections::HashSet;

/// The textures held for the rest of this frame.
#[derive(Debug, Default)]
pub struct TextureHold {
    held: HashSet<TextureId>,
}

impl TextureHold {
    /// Holds every texture there is now. Say it before each window inside the frame: one that
    /// is held already is not held twice.
    pub fn hold(&mut self, ctx: &Context) {
        let textures = ctx.tex_manager();
        let mut textures = textures.write();
        let new: Vec<TextureId> = textures
            .allocated()
            .map(|(id, _)| *id)
            .filter(|id| !self.held.contains(id))
            .collect();
        for id in new {
            textures.retain(id);
            self.held.insert(id);
        }
    }

    /// Lets go of them all, once the last window inside the frame has been painted.
    pub fn release(&mut self, ctx: &Context) {
        if self.held.is_empty() {
            return;
        }
        let textures = ctx.tex_manager();
        let mut textures = textures.write();
        for id in self.held.drain() {
            textures.free(id);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::{ui_tests, Editor};
    use eframe::egui::{self, epaint::Primitive, ViewportId};
    use lumap_core::project::demo_project;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Stands in for the graphics card: the textures uploaded and not freed, and how many
    /// shapes asked for one that was not there.
    #[derive(Default)]
    struct Card {
        textures: HashSet<TextureId>,
        missing: usize,
        inner_windows: usize,
    }

    impl Card {
        /// What the real painter does with a pass: upload, paint, free.
        fn paint(&mut self, ctx: &Context, mut out: egui::FullOutput) {
            let mut delta = std::mem::take(&mut out.textures_delta);
            self.textures.extend(delta.set.keys());
            for shape in ctx.tessellate(out.shapes, out.pixels_per_point) {
                if let Primitive::Mesh(mesh) = shape.primitive {
                    if !self.textures.contains(&mesh.texture_id) {
                        self.missing += 1;
                    }
                }
            }
            for id in &delta.free {
                self.textures.remove(id);
            }
            delta.clear();
        }
    }

    fn input(id: ViewportId, parent: Option<ViewportId>, scale: f32) -> egui::RawInput {
        let mut input = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 900.0),
            )),
            ..egui::RawInput::default()
        };
        let info = egui::ViewportInfo {
            parent,
            native_pixels_per_point: Some(scale),
            ..egui::ViewportInfo::default()
        };
        input.viewports.insert(id, info);
        input
    }

    /// Frames of the real app with a colour picker open in the main window (a laptop at 125 %)
    /// and `windows` projector windows (at 100 %) painted inside its frame.
    fn pick_a_colour_with(windows: &[&str]) -> Card {
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        let card = Rc::new(RefCell::new(Card::default()));
        let inner = Rc::clone(&card);
        Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let raw = input(viewport.ids.this, Some(viewport.ids.parent), 1.0);
            let out = ctx.run_ui(raw, |ui| (viewport.viewport_ui_cb)(ui));
            let mut card = inner.borrow_mut();
            card.inner_windows += 1;
            card.paint(ctx, out);
        });
        let mut app = ui_tests::app(Editor::new(demo_project(), None));
        app.editor.open_outputs = windows.iter().map(ToString::to_string).collect();
        for frame in 0_u8..8 {
            // The colour is being dragged, so its gradients change too.
            let mut colour = egui::Color32::from_rgb(200, 80 + frame, 40);
            let out = ctx.run_ui(input(ViewportId::ROOT, None, 1.25), |ui| {
                egui::color_picker::color_picker_color32(
                    ui,
                    &mut colour,
                    egui::color_picker::Alpha::Opaque,
                );
                app.frame(ui);
            });
            card.borrow_mut().paint(&ctx, out);
        }
        let alive: HashSet<TextureId> = ctx
            .tex_manager()
            .read()
            .allocated()
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(
            card.borrow().textures,
            alive,
            "what is thrown away is freed, and nothing else"
        );
        let card = std::mem::take(&mut *card.borrow_mut());
        card
    }

    #[test]
    fn the_colour_picker_keeps_its_gradients_with_projector_windows_open() {
        for windows in [&[][..], &["left"], &["left", "right"]] {
            let card = pick_a_colour_with(windows);
            assert_eq!(card.inner_windows, 8 * windows.len());
            assert_eq!(card.missing, 0, "with {windows:?} open");
        }
    }

    #[test]
    fn a_held_texture_is_freed_once_it_is_let_go() {
        let ctx = Context::default();
        let picture = || egui::ColorImage::filled([2, 2], egui::Color32::WHITE);
        let handle = ctx.load_texture("a", picture(), egui::TextureOptions::LINEAR);
        let id = handle.id();
        let mut hold = TextureHold::default();
        hold.hold(&ctx);
        hold.hold(&ctx);
        drop(handle);
        assert!(ctx.tex_manager().read().meta(id).is_some(), "still held");
        hold.release(&ctx);
        hold.release(&ctx);
        assert!(ctx.tex_manager().read().meta(id).is_none());
    }
}
