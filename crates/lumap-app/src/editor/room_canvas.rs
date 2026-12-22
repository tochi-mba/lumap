//! The canvas's whole-room view: the room as the camera sees it, lit by every scanned
//! projector, with each surface outlined where the camera sees it.
//!
//! Each scanned projector's output is rendered small on the graphics card, read back by a
//! worker ([`lumap_render::gpu_read`]) and carried
//! into the camera's picture through its scan (camera pixel to projector pixel), over the
//! scan's photo of the room. Surfaces are outlined by their warp's edge, carried the other
//! way (projector pixel to camera pixel). A click selects the surface under it. The picture is
//! drawn again a few times a second, not every frame.

use super::canvas::{fit_rect, CanvasState};
use super::scan::ScanData;
use super::{screen_scene_for, Editor, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::warp::Warp;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Width the room's picture is drawn at, in pixels.
const PICTURE_W: u32 = 480;
/// Width each projector's output is rendered at for it.
const OUTPUT_W: u32 = 320;
/// How often the picture is drawn again.
const EVERY: Duration = Duration::from_millis(200);
/// Slower cadence when Eco pauses heavy background previews.
const ECO_EVERY: Duration = Duration::from_millis(600);
/// Points along each side of a surface's outline.
const ALONG: usize = 12;

/// The whole-room view's texture and off-thread composition state.
#[derive(Default)]
pub struct RoomCanvas {
    tex: Option<egui::TextureHandle>,
    drawn: Option<Instant>,
    preview: bool,
    last_seen_from: super::panels::steps::map_views::SeenFrom,
    inflight: Option<mpsc::Receiver<(bool, Rgba)>>,
}

impl RoomCanvas {
    /// The room as it was last drawn, for the magnifier to look at.
    pub fn picture(&self) -> Option<egui::TextureId> {
        self.tex.as_ref().map(egui::TextureHandle::id)
    }
}

/// One projector's light: its scan's camera-to-projector map and its output, rendered.
pub struct Light<'a> {
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// The output, any size: sampled at the projector pixel's share of it.
    pub output: &'a image::RgbaImage,
}

/// One projector's light together with its white/black scan photos so shadows and washout show.
pub struct RealisticLight<'a> {
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// Inverse scan map used to compute reference contrast on directly decoded pixels.
    pub map: &'a lumap_vision::correspondence::ProjectorMap,
    /// Camera view with this projector white.
    pub white: &'a Gray,
    /// Camera view with this projector dark.
    pub black: &'a Gray,
    /// Rendered projector image (already focus-blurred if measured).
    pub output: &'a image::RgbaImage,
}

/// The room as the camera sees it, `width` pixels across: the scan's photo of the room lit
/// white (`white`) for how much light each place sends back, dim room light everywhere, and
/// each projector's light where it falls.
pub fn compose(white: &Gray, lights: &[Light<'_>], width: u32) -> Rgba {
    let (cw, ch) = (white.width.max(1), white.height.max(1));
    let w = width.clamp(1, cw);
    let h = (u64::from(w) * u64::from(ch) / u64::from(cw)).max(1) as u32;
    Rgba::from_fn(w, h, |x, y| {
        let cx = (u64::from(x) * u64::from(cw) / u64::from(w)) as u32;
        let cy = (u64::from(y) * u64::from(ch) / u64::from(h)) as u32;
        let r = f64::from(white.get(cx, cy)) / 255.0;
        let mut light = [0.0f64; 3];
        for l in lights {
            let Some(p) = l.corr.get(cx, cy) else {
                continue;
            };
            let (ow, oh) = l.output.dimensions();
            let (u, v) = (
                p.x / f64::from(l.corr.proj_w.max(1)),
                p.y / f64::from(l.corr.proj_h.max(1)),
            );
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                continue;
            }
            let px = l.output.get_pixel(
                ((u * f64::from(ow)) as u32).min(ow.saturating_sub(1)),
                ((v * f64::from(oh)) as u32).min(oh.saturating_sub(1)),
            );
            for (k, c) in light.iter_mut().enumerate() {
                *c += f64::from(px.0[k]) / 255.0;
            }
        }
        let shade = |c: f64| ((r * 0.22 + c.min(1.0) * (0.3 + 0.7 * r)) * 255.0).min(255.0) as u8;
        [shade(light[0]), shade(light[1]), shade(light[2]), 255]
    })
}

/// Realistic room composition: combines ambient room brightness (`black`) with projector light
/// attenuated by actual cast shadows (`corr` and `(white - black)`).
#[must_use]
pub fn compose_realistic(
    white: &Gray,
    black: &Gray,
    lights: &[RealisticLight<'_>],
    width: u32,
) -> Rgba {
    let (cw, ch) = (white.width.max(1), white.height.max(1));
    let w = width.clamp(1, cw);
    let h = (u64::from(w) * u64::from(ch) / u64::from(cw)).max(1) as u32;
    let refs: Vec<f64> = lights
        .iter()
        .map(|l| {
            f64::from(lumap_vision::focus::reference_contrast(
                l.map, l.white, l.black,
            ))
        })
        .collect();
    Rgba::from_fn(w, h, |x, y| {
        let cx = (u64::from(x) * u64::from(cw) / u64::from(w)) as u32;
        let cy = (u64::from(y) * u64::from(ch) / u64::from(h)) as u32;
        let r = f64::from(white.get(cx, cy)) / 255.0;
        let blk = if cx < black.width && cy < black.height {
            black.get(cx, cy)
        } else {
            0
        };
        let room_base = (f64::from(blk) / 255.0 * 0.65).max(r * 0.14);
        let mut light = [0.0f64; 3];
        for (l, &ref_diff) in lights.iter().zip(&refs) {
            let Some(p) = l.corr.get(cx, cy) else {
                continue;
            };
            let (ow, oh) = l.output.dimensions();
            let (u, v) = (
                p.x / f64::from(l.corr.proj_w.max(1)),
                p.y / f64::from(l.corr.proj_h.max(1)),
            );
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                continue;
            }
            let reaches = if cx < l.white.width
                && cy < l.white.height
                && cx < l.black.width
                && cy < l.black.height
            {
                let diff = f64::from(l.white.get(cx, cy).saturating_sub(l.black.get(cx, cy)));
                (0.08 + 0.92 * (diff / ref_diff).clamp(0.0, 1.0).powf(0.55)).clamp(0.08, 1.0)
            } else {
                1.0
            };
            let px = l.output.get_pixel(
                ((u * f64::from(ow)) as u32).min(ow.saturating_sub(1)),
                ((v * f64::from(oh)) as u32).min(oh.saturating_sub(1)),
            );
            for (k, c) in light.iter_mut().enumerate() {
                *c += f64::from(px.0[k]) / 255.0 * reaches;
            }
        }
        let shade =
            |c: f64| ((room_base + c.min(1.0) * (0.25 + 0.75 * r)) * 255.0).min(255.0) as u8;
        [shade(light[0]), shade(light[1]), shade(light[2]), 255]
    })
}

/// A surface's outline in projector space (normalised): the edges of its tessellated warp that
/// belong to one triangle, each cut into [`ALONG`] pieces so it bends as the room does.
pub fn outline(warp: &lumap_core::warp::WarpKind) -> Vec<(Vec2, Vec2)> {
    let Ok(mesh) = warp.tessellate(8) else {
        return Vec::new();
    };
    let mut count: std::collections::HashMap<(u32, u32), usize> = std::collections::HashMap::new();
    for t in mesh.indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut edges: Vec<(u32, u32)> = count
        .into_iter()
        .filter(|(_, n)| *n == 1)
        .map(|(e, _)| e)
        .collect();
    edges.sort_unstable();
    edges
        .into_iter()
        .flat_map(|(a, b)| {
            let (p, q) = (mesh.positions[a as usize], mesh.positions[b as usize]);
            (0..ALONG).map(move |k| {
                let t0 = k as f64 / ALONG as f64;
                let t1 = (k + 1) as f64 / ALONG as f64;
                (p + (q - p).scale(t0), p + (q - p).scale(t1))
            })
        })
        .collect()
}

/// Where in `seen_from`'s camera picture (0..1) projector point `p` (normalised) is seen.
fn seen_in_view(
    scan: &ScanData,
    seen_from: &super::panels::steps::map_views::SeenFrom,
    viewpoints: &[lumap_core::illusion::IllusionViewpoint],
    p: Vec2,
) -> Option<Vec2> {
    let (corr, map, _, _) =
        super::panels::steps::map_views::camera_view_for(scan, seen_from, viewpoints)?;
    let (pw, ph) = (f64::from(map.proj_w), f64::from(map.proj_h));
    let c = map.sample(Vec2::new(p.x * pw, p.y * ph))?;
    Some(Vec2::new(
        c.x / f64::from(corr.cam_w.max(1)),
        c.y / f64::from(corr.cam_h.max(1)),
    ))
}

/// The visible surface seen at camera point `c` (0..1) in `seen_from`, topmost first.
pub fn surface_at_in_view(
    editor: &Editor,
    seen_from: &super::panels::steps::map_views::SeenFrom,
    c: Vec2,
) -> Option<String> {
    topmost_in_view(editor, seen_from, c, |_| true)
}

/// As [`surface_at_in_view`], of the surfaces that `counts` says yes to.
fn topmost_in_view(
    editor: &Editor,
    seen_from: &super::panels::steps::map_views::SeenFrom,
    c: Vec2,
    counts: impl Fn(&lumap_core::project::Surface) -> bool,
) -> Option<String> {
    let mut best: Option<(i32, String)> = None;
    for o in &editor.project.outputs {
        let Some(scan) = editor.scans.get(&o.id) else {
            continue;
        };
        let Some((corr, _, _, _)) = super::panels::steps::map_views::camera_view_for(
            &scan,
            seen_from,
            &editor.project.viewpoints,
        ) else {
            continue;
        };
        let (cw, ch) = (f64::from(corr.cam_w), f64::from(corr.cam_h));
        let Some(p) = corr.sample(Vec2::new(c.x * cw, c.y * ch)) else {
            continue;
        };
        let n = Vec2::new(
            p.x / f64::from(corr.proj_w.max(1)),
            p.y / f64::from(corr.proj_h.max(1)),
        );
        for s in editor.project.surfaces_for_output(&o.id) {
            if s.visible
                && counts(s)
                && super::handles::contains(&s.warp, n)
                && best.as_ref().is_none_or(|b| s.z >= b.0)
            {
                best = Some((s.z, s.id.clone()));
            }
        }
    }
    best.map(|b| b.1)
}

/// The line of muted text in the whole-room view's top-left corner: that this is the whole
/// room, through which camera or seat, and how many projectors light it.
#[must_use]
pub fn header_text(seen_from: &str, projectors: usize) -> String {
    format!(
        "Whole room · {seen_from} · {projectors} projector{} lit",
        if projectors == 1 { "" } else { "s" }
    )
}

/// Draws the whole-room view in `avail`. False when no projector has a scan yet, and nothing
/// was drawn.
#[allow(clippy::too_many_lines)]
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    avail: Rect,
    actions: &mut super::panels::Actions,
) -> bool {
    let scans: Vec<(String, Arc<ScanData>)> = editor
        .project
        .outputs
        .iter()
        .filter_map(|o| editor.scans.get(&o.id).map(|s| (o.id.clone(), s)))
        .collect();
    let Some((_, first)) = scans.first().cloned() else {
        return false;
    };
    let now = Instant::now();
    if let Some(rx) = state.room_canvas.inflight.take() {
        match rx.try_recv() {
            Ok((is_realistic, picture)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [picture.width as usize, picture.height as usize],
                    &picture.data,
                );
                match &mut state.room_canvas.tex {
                    Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        state.room_canvas.tex = Some(ui.ctx().load_texture(
                            "lumap-whole-room",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
                state.room_canvas.drawn = Some(now);
                state.room_canvas.preview = is_realistic;
            }
            Err(mpsc::TryRecvError::Empty) => {
                state.room_canvas.inflight = Some(rx);
            }
            Err(mpsc::TryRecvError::Disconnected) => {}
        }
    }
    let active_view = if matches!(
        state.seen_from,
        super::panels::steps::map_views::SeenFrom::Projector
    ) {
        super::panels::steps::map_views::SeenFrom::MainCamera
    } else {
        state.seen_from.clone()
    };
    if state.room_canvas.last_seen_from != active_view {
        state.room_canvas.drawn = None;
        state.room_canvas.last_seen_from = active_view.clone();
    }
    let realistic = state.focus.preview && !state.focus.pause_simulation;
    let cadence = if state.focus.pause_simulation {
        ECO_EVERY
    } else {
        EVERY
    };
    let due = state
        .room_canvas
        .drawn
        .is_none_or(|t| now.duration_since(t) >= cadence);
    if state.room_canvas.inflight.is_none()
        && (due || state.room_canvas.tex.is_none() || state.room_canvas.preview != realistic)
    {
        let mut jobs = Vec::new();
        for (id, scan) in &scans {
            let Some(scene) = screen_scene_for(editor, id) else {
                continue;
            };
            let optics = realistic.then(|| state.focus.optics(scan));
            let h = (u64::from(OUTPUT_W) * u64::from(scene.height) / u64::from(scene.width.max(1)))
                .max(1) as u32;
            let asked = editor.reader.ask(scene, OUTPUT_W, h);
            jobs.push((Arc::clone(scan), asked, optics));
        }
        let first_scan = Arc::clone(&first);
        let thread_view = active_view.clone();
        let thread_vps = editor.project.viewpoints.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ui.ctx().clone();
        let spawned = std::thread::Builder::new()
            .name("lumap-room-canvas".into())
            .spawn(move || {
                let mut rendered = Vec::with_capacity(jobs.len());
                for (scan, asked, optics) in jobs {
                    let mut img = asked.wait();
                    if let Some(opt) = optics {
                        if opt.blur.any() {
                            let scale = OUTPUT_W as f32 / scan.map.proj_w.max(1) as f32;
                            img = lumap_render::focus::blur(&img, &opt.blur, scale);
                        }
                    }
                    rendered.push((scan, img));
                }
                let base_photos = super::panels::steps::map_views::camera_view_for(
                    &first_scan,
                    &thread_view,
                    &thread_vps,
                )
                .map_or((&first_scan.white, &first_scan.black), |(_, _, w, b)| {
                    (w, b)
                });
                let picture = if realistic {
                    let lights: Vec<RealisticLight<'_>> = rendered
                        .iter()
                        .filter_map(|(s, img)| {
                            let (corr, map, white, black) =
                                super::panels::steps::map_views::camera_view_for(
                                    s,
                                    &thread_view,
                                    &thread_vps,
                                )?;
                            Some(RealisticLight {
                                corr,
                                map,
                                white,
                                black,
                                output: img,
                            })
                        })
                        .collect();
                    compose_realistic(base_photos.0, base_photos.1, &lights, PICTURE_W)
                } else {
                    let lights: Vec<Light<'_>> = rendered
                        .iter()
                        .filter_map(|(s, img)| {
                            let (corr, _, _, _) = super::panels::steps::map_views::camera_view_for(
                                s,
                                &thread_view,
                                &thread_vps,
                            )?;
                            Some(Light { corr, output: img })
                        })
                        .collect();
                    compose(base_photos.0, &lights, PICTURE_W)
                };
                let _ = tx.send((realistic, picture));
                ctx.request_repaint();
            });
        if spawned.is_ok() {
            state.room_canvas.inflight = Some(rx);
            // Prevent spawning a thread every frame if thread scheduling takes a tick.
            state.room_canvas.drawn = Some(now);
        }
    }
    ui.ctx().request_repaint_after(cadence);
    let (cw, ch) = super::panels::steps::map_views::camera_view_for(
        &first,
        &active_view,
        &editor.project.viewpoints,
    )
    .map_or(
        (first.corr.cam_w.max(1), first.corr.cam_h.max(1)),
        |(corr, ..)| (corr.cam_w.max(1), corr.cam_h.max(1)),
    );
    let rect = fit_rect(avail, cw as f32 / ch as f32);
    state.last_rect = Some(rect);
    let response = ui.allocate_rect(avail, Sense::click());
    let painter = ui.painter_at(avail);
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    if let Some(t) = &state.room_canvas.tex {
        painter.image(
            t.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let to_screen = |c: Vec2| {
        Pos2::new(
            rect.min.x + c.x as f32 * rect.width(),
            rect.min.y + c.y as f32 * rect.height(),
        )
    };
    let selected = match &editor.selection {
        Selection::Surface { id, .. } => Some(id.clone()),
        _ => None,
    };
    let mut marks = Vec::new();
    for (out, scan) in &scans {
        for s in editor.project.surfaces_for_output(out) {
            if !s.visible {
                continue;
            }
            let on = selected.as_deref() == Some(s.id.as_str());
            let stroke = if on {
                Stroke::new(2.5, crate::theme::SIGNAL)
            } else {
                Stroke::new(1.0, Color32::from_white_alpha(150))
            };
            let mut top: Option<Pos2> = None;
            let mut bounds = Rect::NOTHING;
            for (a, b) in outline(&s.warp) {
                let (Some(a), Some(b)) = (
                    seen_in_view(scan, &active_view, &editor.project.viewpoints, a),
                    seen_in_view(scan, &active_view, &editor.project.viewpoints, b),
                ) else {
                    continue;
                };
                // Before the jumps are left out: a big surface's own pieces can be that long, and
                // its mark must not go with them.
                bounds.extend_with(to_screen(a));
                bounds.extend_with(to_screen(b));
                // A piece that jumps across the picture crosses a step: leave it out.
                if a.distance(b) > 0.05 {
                    continue;
                }
                let (a, b) = (to_screen(a), to_screen(b));
                painter.line_segment([a, b], stroke);
                if top.is_none_or(|t| a.y < t.y) {
                    top = Some(a);
                }
            }
            if let Some(t) = top {
                painter.text(
                    t - egui::vec2(0.0, 2.0),
                    egui::Align2::LEFT_BOTTOM,
                    &s.id,
                    egui::FontId::proportional(11.0),
                    if on {
                        crate::theme::SIGNAL
                    } else {
                        crate::theme::MUTED
                    },
                );
            }
            marks.extend(super::trouble_marks::over(ui, &painter, editor, s, bounds));
        }
    }
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Outside,
    );
    painter.text(
        avail.min + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        header_text(&active_view.label(), scans.len()),
        egui::FontId::proportional(12.0),
        crate::theme::MUTED,
    );
    if realistic {
        let galley = painter.layout(
            super::focus_view::SIMULATE_PILL.into(),
            egui::FontId::proportional(11.0),
            crate::theme::SIGNAL,
            (avail.width() - 24.0).max(80.0),
        );
        let pos = Pos2::new(
            (avail.right() - galley.size().x - 12.0).max(avail.left() + 8.0),
            avail.top() + 8.0,
        );
        let pill = Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(6.0, 3.0));
        painter.rect_filled(pill, 6.0, crate::theme::RAISED.gamma_multiply(0.92));
        painter.rect_stroke(
            pill,
            6.0,
            Stroke::new(1.0, crate::theme::SIGNAL.gamma_multiply(0.45)),
            egui::StrokeKind::Inside,
        );
        painter.galley(pos, galley, crate::theme::SIGNAL);
    }
    let handle_used = super::panels::steps::map_views::draw_seen_from_overlay(
        ui, rect, avail, editor, state, &scans,
    );
    let on_mark = super::trouble_marks::clicked(editor, &marks, &response);
    if response.clicked() && !on_mark && !handle_used {
        if let Some(pos) = response.interact_pointer_pos() {
            let c = Vec2::new(
                f64::from((pos.x - rect.min.x) / rect.width()),
                f64::from((pos.y - rect.min.y) / rect.height()),
            );
            // As on the projector's canvas, a click goes through a locked surface.
            match topmost_in_view(editor, &active_view, c, |s| !s.locked) {
                Some(id) => {
                    editor.selection = Selection::Surface { id, mask: None };
                    editor.extra_selected.clear();
                }
                None => {
                    editor.selection = Selection::None;
                    if let Some(id) = surface_at_in_view(editor, &active_view, c) {
                        editor.status = super::handles::locked_click_words(&id);
                    }
                }
            }
        }
    }
    if !editor.show_mode {
        super::canvas_menu::room(editor, state, actions, &response, rect, &active_view);
    }
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::warp::{Quad, WarpKind};

    /// A camera of 8 by 4 seeing a projector of 4 by 2 at half scale, one to one.
    fn corr() -> Correspondence {
        let (cw, ch) = (8u32, 4u32);
        let mut proj = Vec::new();
        for y in 0..ch {
            for x in 0..cw {
                proj.push([f32::midpoint(x as f32, 0.5), f32::midpoint(y as f32, 0.5)]);
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 4,
            proj_h: 2,
            proj,
            confidence: vec![255; (cw * ch) as usize],
            band: vec![0; (cw * ch) as usize],
        }
    }

    #[test]
    fn the_room_is_lit_where_the_output_falls_and_dim_elsewhere() {
        let corr = corr();
        let white = Gray::from_fn(8, 4, |_, _| 255);
        let mut output = image::RgbaImage::new(4, 2);
        output.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        let lit = compose(
            &white,
            &[Light {
                corr: &corr,
                output: &output,
            }],
            8,
        );
        assert_eq!((lit.width, lit.height), (8, 4));
        // Camera (0, 0) sees projector (0.25, 0.25): red.
        assert_eq!(&lit.data[0..4], &[255, 56, 56, 255]);
        // Camera (7, 3) sees a dark projector pixel: room light only.
        let i = (3 * 8 + 7) * 4;
        assert_eq!(&lit.data[i..i + 4], &[56, 56, 56, 255]);
        // With nothing lit and a black room, all is black.
        let dark = compose(&Gray::new(8, 4), &[], 4);
        assert!(dark.data.chunks(4).all(|p| p == [0, 0, 0, 255]));
    }

    #[test]
    fn a_quads_outline_runs_round_its_four_sides() {
        let quad = WarpKind::Quad(Quad::default());
        let pieces = outline(&quad);
        assert!(!pieces.is_empty());
        assert_eq!(pieces.len() % ALONG, 0);
        let length: f64 = pieces.iter().map(|(a, b)| a.distance(*b)).sum();
        let corners = quad.points();
        let around: f64 = (0..4)
            .map(|k| corners[k].distance(corners[(k + 1) % 4]))
            .sum();
        assert!((length - around).abs() < 1e-6, "{length} vs {around}");
    }

    #[test]
    fn realistic_composition_preserves_cast_shadows() {
        let corr = corr();
        let map = corr.invert();
        // Left half sees projector white cleanly; right half stays in cast shadow (white == black).
        let white = Gray::from_fn(8, 4, |x, _| if x < 4 { 240 } else { 20 });
        let black = Gray::from_fn(8, 4, |_, _| 20);
        let mut output = image::RgbaImage::new(4, 2);
        for y in 0..2 {
            for x in 0..4 {
                output.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
            }
        }
        let lit = compose_realistic(
            &white,
            &black,
            &[RealisticLight {
                corr: &corr,
                map: &map,
                white: &white,
                black: &black,
                output: &output,
            }],
            8,
        );
        let bright = lit.data[0];
        let shadowed = lit.data[7 * 4];
        assert!(bright > 200, "lit region should glow brightly: {bright}");
        assert!(shadowed < 60, "cast shadow should remain dark: {shadowed}");
    }

    #[test]
    fn the_header_names_the_view_in_plain_words() {
        assert_eq!(
            header_text("Main camera", 1),
            "Whole room · Main camera · 1 projector lit"
        );
        assert_eq!(
            header_text("Camera: side", 2),
            "Whole room · Camera: side · 2 projectors lit"
        );
    }
}
