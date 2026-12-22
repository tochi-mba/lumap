//! The magnifier: while a point or a side is dragged on the canvas, a round glass beside the
//! pointer shows the place it is at about six times larger, with the outline through it.
//!
//! It is never under the pointer and never past the canvas. With the wall photo on it shows the
//! photo, where the real edges are; otherwise it shows what the canvas shows. The projectors'
//! windows have none: there the real edge is in front of you, and a bright disc beside it would
//! only hide the wall.

use super::{sides, Handle, Mapping};
use crate::editor::canvas::CanvasState;
use crate::editor::{screen_scene_for, Editor};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Stroke};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;
use lumap_render::gpu::GpuRenderer;
use lumap_render::Scene;
use std::sync::Arc;

/// How much larger things are in the glass.
const POWER: f32 = 6.0;
/// The least worth showing.
const LEAST_POWER: f32 = 1.5;
/// Half the width of the glass, in screen points, where the canvas has room for it.
const RADIUS: f32 = 56.0;
/// A smaller glass shows too little to be of use.
const LEAST_RADIUS: f32 = 26.0;
/// From the pointer to the glass.
const GAP: f32 = 22.0;
/// How far the rim reaches past the glass.
const RIM: f32 = 3.0;
/// The largest side (pixels) a picture may be drawn at: the graphics card refuses more than
/// 8192, however little of it is seen.
const MOST_PIXELS: f32 = 8000.0;
/// Height of the strips a round piece of the picture is drawn in. The rim covers their steps.
const STRIP: f32 = 2.0;

/// What a drag holds this frame, for the glass to look at.
#[derive(Debug, Clone)]
pub struct Held {
    /// The surface it belongs to.
    pub surface: String,
    /// Its cut-out, when that is what is edited.
    pub mask: Option<usize>,
    /// The point or side.
    pub handle: Handle,
    /// Where the pointer is.
    pub pointer: Pos2,
}

/// Where the glass was drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lens {
    /// Its middle, on the screen.
    pub centre: Pos2,
    /// Half its width without the rim.
    pub radius: f32,
}

/// What the glass shows.
pub enum Shown {
    /// A picture that fills the canvas's picture.
    Picture(egui::TextureId),
    /// The projector's own picture.
    Scene {
        /// What the graphics card keeps it under.
        key: String,
        /// The picture.
        scene: Arc<Scene>,
        /// The window's colour format.
        format: wgpu::TextureFormat,
    },
    /// Only the outline: there is no picture just now.
    Outline,
}

/// Where the glass goes for a pointer at `pointer` on a canvas that fills `view`: up and to the
/// right, or to the other side where there is no room. `None` on a canvas too small for one.
pub fn place(view: Rect, pointer: Pos2) -> Option<Lens> {
    let slant = std::f32::consts::FRAC_1_SQRT_2;
    let half = view.width().min(view.height()) / 2.0;
    let radius = RADIUS.min((half - GAP * slant - RIM) / (1.0 + slant));
    if radius < LEAST_RADIUS {
        return None;
    }
    let near = view.clamp(pointer);
    let off = (radius + GAP) * slant;
    let reach = off + radius + RIM;
    let x = if near.x + reach <= view.max.x {
        near.x + off
    } else {
        near.x - off
    };
    let y = if near.y - reach >= view.min.y {
        near.y - off
    } else {
        near.y + off
    };
    // In a corner it is pushed in whole, which only takes it further from the pointer.
    let centre = view.shrink(radius + RIM).clamp(pos2(x, y));
    Some(Lens { centre, radius })
}

/// The glass on the projector's canvas, when something is held and the magnifier is on.
pub fn show(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    map: &Mapping,
    view: Rect,
    output: &str,
    format: wgpu::TextureFormat,
) {
    let Some(held) = state.handles.held.take() else {
        return;
    };
    if !state.magnifier || editor.show_mode {
        return;
    }
    let Some(surface) = editor.project.surface(&held.surface) else {
        return;
    };
    let warp = surface.warp.clone();
    let mask = held.mask.and_then(|i| surface.masks.get(i).cloned());
    let Some(at) = looked_at(map, &warp, mask.as_ref(), &held) else {
        return;
    };
    let photo = state
        .wall_tex
        .as_ref()
        .filter(|_| state.wall_photo && state.handles.wall.is_some())
        .map(|(_, tex)| Shown::Picture(tex.id()));
    let shown = photo.or_else(|| {
        screen_scene_for(editor, output).map(|scene| Shown::Scene {
            key: format!("lens:{output}"),
            scene,
            format,
        })
    });
    let shown = shown.unwrap_or(Shown::Outline);
    let lines = outlines(map, &warp, mask.as_ref());
    state.magnified = paint(
        ui.ctx(),
        view,
        held.pointer,
        map.to_screen(at),
        map.rect,
        shown,
        &lines,
    );
}

/// The place the glass looks at: the held point, or on a held side the place nearest to the
/// pointer, so moving along a side looks along it.
fn looked_at(map: &Mapping, warp: &WarpKind, mask: Option<&Mask>, held: &Held) -> Option<Vec2> {
    match held.handle {
        Handle::Warp(i) => warp.points().get(i).copied(),
        Handle::Mask(i) => mask?.points.get(i).map(|p| warp.uv_to_output(*p)),
        Handle::Side(i) => Some(sides::nearest(map, warp, i, held.pointer)),
        Handle::All => None,
    }
}

/// The surface's outline and that of its chosen cut-out, on the screen.
fn outlines(map: &Mapping, warp: &WarpKind, mask: Option<&Mask>) -> Vec<Vec<Pos2>> {
    let on_screen =
        |line: Vec<Vec2>| -> Vec<Pos2> { line.into_iter().map(|p| map.to_screen(p)).collect() };
    let mut lines: Vec<Vec<Pos2>> = (0..4).map(|i| on_screen(sides::line(warp, i))).collect();
    if let Some(m) = mask {
        let around = m.points.iter().chain(m.points.first());
        lines.push(on_screen(around.map(|p| warp.uv_to_output(*p)).collect()));
    }
    lines
}

/// Draws the glass over everything on the canvas: what lies at `target` (on the screen) in the
/// picture that fills `picture`, with `lines` through it. Says where it went.
pub fn paint(
    ctx: &egui::Context,
    view: Rect,
    pointer: Pos2,
    target: Pos2,
    picture: Rect,
    shown: Shown,
    lines: &[Vec<Pos2>],
) -> Option<Lens> {
    let lens = place(view, pointer)?;
    let Lens { centre, radius } = lens;
    let power = match &shown {
        Shown::Picture(_) | Shown::Outline => POWER,
        Shown::Scene { .. } => {
            let side = picture.width().max(picture.height()) * ctx.pixels_per_point();
            POWER.min(MOST_PIXELS / side.max(1.0))
        }
    };
    if power < LEAST_POWER {
        return None;
    }
    let larger = |p: Pos2| centre + (p - target) * power;
    let whole = Rect::from_min_max(larger(picture.min), larger(picture.max));
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("lumap-magnifier"));
    let painter = ctx.layer_painter(layer).with_clip_rect(view);
    painter.circle_filled(centre, radius, crate::theme::INK);
    match shown {
        Shown::Outline => {}
        Shown::Picture(texture) => {
            painter.add(disc(whole, centre, radius, texture));
        }
        Shown::Scene { key, scene, format } => {
            painter.add(egui_wgpu::Callback::new_paint_callback(
                Rect::from_center_size(centre, vec2(radius, radius) * 2.0),
                RoundScene {
                    key,
                    scene,
                    format,
                    whole,
                    strips: strips(centre, radius),
                },
            ));
        }
    }
    let inside: Vec<[Pos2; 2]> = lines
        .iter()
        .flat_map(|line| line.windows(2))
        .filter_map(|p| within(larger(p[0]), larger(p[1]), centre, radius))
        .collect();
    for stroke in [
        Stroke::new(3.0, Color32::from_black_alpha(190)),
        Stroke::new(1.0, crate::theme::SIGNAL),
    ] {
        for piece in &inside {
            painter.line_segment(*piece, stroke);
        }
        painter.circle_stroke(centre, 5.0, stroke);
    }
    painter.circle_stroke(centre, radius, Stroke::new(4.0, crate::theme::INK));
    painter.circle_stroke(centre, radius + 2.0, Stroke::new(1.0, crate::theme::SIGNAL));
    Some(lens)
}

/// The round piece of `texture`, stretched over `whole`, that lies in the glass. What is past
/// the picture's edge stays empty.
fn disc(whole: Rect, centre: Pos2, radius: f32, texture: egui::TextureId) -> egui::Mesh {
    let mut round: Vec<Pos2> = (0..64u8)
        .map(|k| {
            let turn = f32::from(k) / 64.0 * std::f32::consts::TAU;
            centre + vec2(turn.cos(), turn.sin()) * radius
        })
        .collect();
    round = cut(&round, |p| p.x - whole.min.x);
    round = cut(&round, |p| whole.max.x - p.x);
    round = cut(&round, |p| p.y - whole.min.y);
    round = cut(&round, |p| whole.max.y - p.y);
    let mut mesh = egui::Mesh::with_texture(texture);
    for p in &round {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *p,
            uv: pos2(
                (p.x - whole.min.x) / whole.width().max(1.0),
                (p.y - whole.min.y) / whole.height().max(1.0),
            ),
            color: Color32::WHITE,
        });
    }
    for k in 2..round.len() as u32 {
        mesh.add_triangle(0, k - 1, k);
    }
    mesh
}

/// The part of a convex shape where `side` is not negative.
fn cut(shape: &[Pos2], side: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(shape.len() + 2);
    let before = shape.iter().cycle().skip(shape.len().saturating_sub(1));
    for (a, b) in before.zip(shape) {
        let (from, to) = (side(*a), side(*b));
        if (from >= 0.0) != (to >= 0.0) {
            out.push(*a + (*b - *a) * (from / (from - to)));
        }
        if to >= 0.0 {
            out.push(*b);
        }
    }
    out
}

/// The part of the line from `a` to `b` inside a circle.
fn within(a: Pos2, b: Pos2, centre: Pos2, radius: f32) -> Option<[Pos2; 2]> {
    let wide = |v: egui::Vec2| Vec2::new(f64::from(v.x), f64::from(v.y));
    let (run, off) = (wide(b - a), wide(a - centre));
    let len = run.dot(run);
    if len < 1e-9 {
        return None;
    }
    let half = off.dot(run);
    let rest = off.dot(off) - f64::from(radius) * f64::from(radius);
    let root = half * half - len * rest;
    if root <= 0.0 {
        return None;
    }
    let enter = ((-half - root.sqrt()) / len).max(0.0);
    let leave = ((-half + root.sqrt()) / len).min(1.0);
    let at = |t: f64| a + (b - a) * t as f32;
    (enter < leave).then(|| [at(enter), at(leave)])
}

/// Thin strips that together fill a circle, each inside it.
fn strips(centre: Pos2, radius: f32) -> Vec<Rect> {
    let count = (2.0 * radius / STRIP).ceil().max(0.0) as u16;
    (0..count)
        .filter_map(|k| {
            let top = f32::from(k) * STRIP - radius;
            let bottom = (top + STRIP).min(radius);
            let far = top.abs().max(bottom.abs());
            let half = (radius * radius - far * far).max(0.0).sqrt();
            (half > 0.5)
                .then(|| Rect::from_min_max(centre + vec2(-half, top), centre + vec2(half, bottom)))
        })
        .collect()
}

/// Draws a projector's picture stretched over `whole`, seen only through `strips`.
struct RoundScene {
    key: String,
    scene: Arc<Scene>,
    format: wgpu::TextureFormat,
    whole: Rect,
    strips: Vec<Rect>,
}

impl CallbackTrait for RoundScene {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = resources.get_mut::<GpuRenderer>() {
            // At the projector's own size: the canvas's copy is only as fine as the canvas.
            let (w, h) = (self.scene.width.max(1), self.scene.height.max(1));
            renderer.prepare_preview(&self.key, &self.scene, w, h, self.format);
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(renderer) = resources.get::<GpuRenderer>() else {
            return;
        };
        let ppp = info.pixels_per_point;
        let (x, y) = (self.whole.min.x * ppp, self.whole.min.y * ppp);
        let (w, h) = (self.whole.width() * ppp, self.whole.height() * ppp);
        // The card takes a picture no larger than this, and not further out than twice it.
        let fits = (1.0..=8192.0).contains(&w)
            && (1.0..=8192.0).contains(&h)
            && x.min(y) > -16_000.0
            && (x + w).max(y + h) < 16_000.0;
        if !fits {
            return;
        }
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        let [wide, high] = info.screen_size_px;
        let pixel = |points: f32, most: u32| (points * ppp).round().clamp(0.0, most as f32) as u32;
        for strip in &self.strips {
            let seen = strip.intersect(info.clip_rect);
            let (left, right) = (pixel(seen.min.x, wide), pixel(seen.max.x, wide));
            let (top, bottom) = (pixel(seen.min.y, high), pixel(seen.max.y, high));
            if right > left && bottom > top {
                pass.set_scissor_rect(left, top, right - left, bottom - top);
                renderer.paint(&self.key, self.format, pass);
            }
        }
    }
}

#[cfg(test)]
#[path = "lens_tests.rs"]
mod tests;
