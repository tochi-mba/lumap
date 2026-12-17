//! Simulated room view, granular zone masking, and zone analytics for the AI Companion.
//!
//! Renders what an external AI agent sees on the target projector - either clean, blurred/shadowed
//! through scanned room optics, split side-by-side, or raw live camera (when permitted) - with
//! optional exclusion masks for blurry zones, shadows, user dead zones, and unmapped areas.

use super::Editor;
use image::codecs::png::PngEncoder;
use image::{ImageEncoder, Rgba, RgbaImage};
use lumap_core::companion::{
    CellState, CompanionConfig, CompanionViewMode, CompanionVisionConfig, SafeMap, ZoneMaskStyle,
    PROTOCOL_VERSION,
};
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_render::focus;
use lumap_render::gpu_read::{PendingPicture, SceneReader};
use lumap_render::software;
use serde_json::{json, Value};

#[derive(Debug)]
pub(super) struct SetCompanion {
    pub(super) before: CompanionConfig,
    pub(super) after: CompanionConfig,
}

impl Command<Project> for SetCompanion {
    fn apply(&self, p: &mut Project) {
        p.companion.clone_from(&self.after);
    }
    fn revert(&self, p: &mut Project) {
        p.companion.clone_from(&self.before);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(String::from("companion"))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after.clone_from(&l.after);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Non-blocking OS speech synthesis (Windows SAPI, macOS `say`, Linux `spd-say`/`espeak`).
pub(super) fn speak_text_async(text: &str) {
    if cfg!(test) {
        return;
    }
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if clean.trim().is_empty() {
        return;
    }
    std::thread::Builder::new()
        .name("lumap-companion-tts".into())
        .spawn(move || {
            lumap_sources::live_input::os::speak_text(&clean);
        })
        .ok();
}

/// True when `source_id` refers only to built-in/procedural/public art rather than personal media.
fn source_is_public(project: &Project, source_id: &str, depth: usize) -> bool {
    use lumap_core::companion::{COMPANION_BUBBLE_SOURCE_ID, COMPANION_SOURCE_ID};
    if let Some(source) = project.source(source_id) {
        use lumap_core::project::{SourceKind as S, WidgetKind as W};
        return match &source.kind {
            S::Solid { .. }
            | S::TestPattern { .. }
            | S::Clock { .. }
            | S::Generator { .. }
            | S::Illusion(_)
            | S::RoomEdges { .. }
            | S::NoticeGlow { .. }
            | S::DeviceStatus(_)
            | S::NowPlaying(_)
            | S::Pet(_) => true,
            S::Room { effect, tuning, .. } => !effect.watches_camera(tuning.camera_react),
            S::Widget(w) => !matches!(
                w.kind,
                W::PhotoFrame | W::TodoList | W::DayAgenda | W::MessageBoard
            ),
            S::RoomView { content } if depth < 4 => source_is_public(project, content, depth + 1),
            S::Paint { .. }
            | S::Image { .. }
            | S::Video { .. }
            | S::Sequence { .. }
            | S::Camera { .. }
            | S::Spout { .. }
            | S::Notifications { .. }
            | S::RoomView { .. } => false,
        };
    }
    if matches!(
        source_id,
        COMPANION_SOURCE_ID | COMPANION_BUBBLE_SOURCE_ID | "camera-dot"
    ) || source_id.starts_with("overlay:")
        || source_id.starts_with("flash:")
    {
        return true;
    }
    if let Some(rest) = source_id.strip_prefix("ambient-piece-") {
        let src = match rest.split_once("-layer-") {
            Some((pid, lid)) => project.ambient.piece(pid).and_then(|p| {
                p.layers
                    .iter()
                    .find(|l| l.id == lid)
                    .map(|l| l.source.as_str())
            }),
            None => project.ambient.piece(rest).map(|p| p.source.as_str()),
        };
        return src.is_some_and(|s| source_is_public(project, s, depth + 1));
    }
    false
}

/// Replace sensitive textures on an inspection copy, before either renderer sees it.
pub fn hide_personal_media(editor: &Editor, scene: &mut lumap_render::Scene) {
    use lumap_sources::status::canvas::{Canvas, Ink};
    if editor.share_assistant_media {
        return;
    }
    for draw in &mut scene.draws {
        if source_is_public(&editor.project, &draw.source_id, 0) {
            continue;
        }
        let mut tile = Canvas::new(256, 128);
        tile.rounded(128.0, 64.0, 132.0, 68.0, 0.0, Ink::new([0.32; 3], 1.0));
        if let Some(font) = lumap_sources::banner::font() {
            let title: String = draw.id.chars().take(24).collect();
            tile.text(
                &font,
                &title,
                (128.0, 64.0),
                14.0,
                0.5,
                0.0,
                Ink::new([0.9; 3], 1.0),
            );
        }
        draw.frame = std::sync::Arc::new(tile.into_frame(1.0));
        log::debug!("Personal media blanked: {} ({})", draw.id, draw.source_id);
    }
}

pub(crate) const OPTICS_CELLS: u32 = 48;

/// Owned, thread-safe snapshot for rendering what the AI Companion sees off the UI thread.
pub struct CompanionViewSnapshot {
    cfg: CompanionVisionConfig,
    out_w: u32,
    scene: Option<std::sync::Arc<lumap_render::Scene>>,
    /// The scene's picture, asked of the graphics card.
    asked: Option<PendingPicture>,
    scan: Option<std::sync::Arc<crate::scan::ScanData>>,
    safe_map: Option<SafeMap>,
    safe_spots: Vec<lumap_core::companion::SafeSpot>,
    dead_zones: Vec<lumap_core::companion::DeadZone>,
    surface_rects: Vec<(String, [f32; 4])>,
    camera_rgba: Option<lumap_vision::Rgba>,
}

/// Captures a lightweight, thread-safe snapshot of everything needed to render the Companion's
/// view on a background worker thread.
pub fn snapshot_for_companion_view(
    editor: &mut Editor,
    camera_rgba: Option<&lumap_vision::Rgba>,
    cfg: &CompanionVisionConfig,
) -> Result<CompanionViewSnapshot, String> {
    let cfg = cfg.clone().sanitised();
    if !cfg.enabled {
        return Err("AI companion vision feed is disabled.".into());
    }
    if cfg.mode == CompanionViewMode::LiveCamera && !editor.project.companion.allow_camera_view {
        return Err(
            "Live camera view for AI companion is disabled by user privacy setting.".into(),
        );
    }
    let out_id = editor
        .companion_projector()
        .ok_or_else(|| "No projector configured for AI companion.".to_string())?;
    if editor.companion.safe_map.is_none() {
        editor.rebuild_companion_safe_map();
    }
    if cfg.mode == CompanionViewMode::LiveCamera && camera_rgba.is_none() {
        return Err("No live camera frame available right now.".into());
    }
    let scene = if cfg.mode == CompanionViewMode::LiveCamera {
        None
    } else {
        crate::helpers::scene_for_companion(editor, &out_id, cfg.include_self).map(|mut scene| {
            hide_personal_media(editor, &mut scene);
            std::sync::Arc::new(scene)
        })
    };
    let out_w = editor
        .project
        .output(&out_id)
        .map_or(1920, |o| o.width)
        .max(1);
    Ok(CompanionViewSnapshot {
        surface_rects: editor.companion_surface_rects(&out_id),
        scan: editor.scans.get(&out_id),
        safe_map: editor.companion.safe_map.clone(),
        safe_spots: editor.companion.safe_spots.clone(),
        dead_zones: editor.project.companion.dead_zones.clone(),
        camera_rgba: camera_rgba.cloned(),
        cfg,
        out_w,
        scene,
        asked: None,
    })
}

impl CompanionViewSnapshot {
    /// Asks the app's renderer for the projector's picture, so the worker only lays the room
    /// over it. Only for a snapshot rendered off the frame loop: [`render_snapshot`] then
    /// waits for a frame to be drawn.
    pub fn ask(&mut self, reader: &SceneReader) {
        let (w, h) = (self.cfg.width, self.cfg.height);
        self.asked = self
            .scene
            .as_ref()
            .map(|scene| reader.ask(std::sync::Arc::clone(scene), w, h));
    }
}

/// Renders a previously captured [`CompanionViewSnapshot`] into an RGBA image.
pub fn render_snapshot(mut snap: CompanionViewSnapshot) -> Result<RgbaImage, String> {
    let asked = snap.asked.take();
    let snap = &snap;
    let cfg = &snap.cfg;
    let (w, h) = (cfg.width, cfg.height);
    let mut img = if cfg.mode == CompanionViewMode::LiveCamera {
        let cam = snap
            .camera_rgba
            .as_ref()
            .ok_or_else(|| "No live camera frame available right now.".to_string())?;
        resample_vision_rgba(cam, w, h)
    } else {
        let clean = match (asked, &snap.scene) {
            (Some(asked), _) => asked.wait(),
            (None, Some(scene)) => software::render_at(scene, w, h),
            (None, None) => RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255])),
        };
        if matches!(
            cfg.mode,
            CompanionViewMode::SimulatedWall | CompanionViewMode::SplitCompare
        ) {
            apply_room_simulation(snap.scan.as_deref(), snap.out_w, &clean, cfg)
        } else {
            clean
        }
    };

    if let Some(map) = &snap.safe_map {
        apply_zone_mask(&mut img, map, cfg);
    }
    draw_annotations(snap, &mut img, cfg);
    Ok(img)
}

/// Renders what the AI companion sees into an RGBA image according to `cfg`.
pub fn render_companion_view(
    editor: &mut Editor,
    camera_rgba: Option<&lumap_vision::Rgba>,
    cfg: &CompanionVisionConfig,
) -> Result<RgbaImage, String> {
    let snap = snapshot_for_companion_view(editor, camera_rgba, cfg)?;
    render_snapshot(snap)
}

fn apply_room_simulation(
    scan: Option<&crate::scan::ScanData>,
    out_w: u32,
    clean: &RgbaImage,
    cfg: &CompanionVisionConfig,
) -> RgbaImage {
    let Some(scan) = scan else {
        return clean.clone();
    };
    let shared_optics = scan.room_optics();
    let owned_optics;
    let optics = if cfg.simulate_blur && cfg.simulate_shadows && cfg.simulate_washout {
        &*shared_optics
    } else {
        let mut o = (*shared_optics).clone();
        if !cfg.simulate_blur {
            o.clear_blur();
        }
        if !cfg.simulate_shadows {
            o.light.fill(1.0);
        }
        if !cfg.simulate_washout {
            o.ambient.fill(0.0);
        }
        owned_optics = o;
        &owned_optics
    };
    let scale = clean.width() as f32 / out_w as f32;
    let sim = focus::simulate(clean, optics, scale);
    if cfg.mode != CompanionViewMode::SplitCompare {
        return sim;
    }
    let (w, h) = (clean.width(), clean.height());
    let mid = w / 2;
    RgbaImage::from_fn(w, h, |x, y| {
        if x.abs_diff(mid) <= 1 {
            Rgba([215, 255, 63, 255])
        } else if x < mid {
            *clean.get_pixel(x, y)
        } else {
            *sim.get_pixel(x, y)
        }
    })
}

fn resample_vision_rgba(src: &lumap_vision::Rgba, w: u32, h: u32) -> RgbaImage {
    if src.width == 0 || src.height == 0 {
        return RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255]));
    }
    RgbaImage::from_fn(w, h, |x, y| {
        let sx = ((f64::from(x) + 0.5) / f64::from(w) * f64::from(src.width))
            .floor()
            .clamp(0.0, f64::from(src.width - 1)) as u32;
        let sy = ((f64::from(y) + 0.5) / f64::from(h) * f64::from(src.height))
            .floor()
            .clamp(0.0, f64::from(src.height - 1)) as u32;
        Rgba(src.get(sx, sy))
    })
}

fn apply_zone_mask(img: &mut RgbaImage, map: &SafeMap, cfg: &CompanionVisionConfig) {
    if !(cfg.mask_blurry_zones
        || cfg.mask_shadow_zones
        || cfg.mask_user_dead_zones
        || cfg.mask_unmapped_areas)
    {
        return;
    }
    let (w, h) = (img.width().max(1), img.height().max(1));
    for y in 0..h {
        let iy = ((y as usize * map.height) / h as usize).min(map.height.saturating_sub(1));
        for x in 0..w {
            let ix = ((x as usize * map.width) / w as usize).min(map.width.saturating_sub(1));
            let cell = map.cells[iy * map.width + ix];
            let excluded = match cell {
                CellState::AutoBlur => cfg.mask_blurry_zones,
                CellState::AutoShadow => cfg.mask_shadow_zones,
                CellState::UserDeadZone => cfg.mask_user_dead_zones,
                CellState::AutoClutter => cfg.mask_user_dead_zones || cfg.mask_blurry_zones,
                CellState::Unmapped => cfg.mask_unmapped_areas,
                CellState::Clear => false,
            };
            if !excluded {
                continue;
            }
            let px = img.get_pixel_mut(x, y);
            match cfg.mask_fill {
                ZoneMaskStyle::Black => *px = Rgba([0, 0, 0, 255]),
                ZoneMaskStyle::Transparent => *px = Rgba([0, 0, 0, 0]),
                ZoneMaskStyle::DimHatched => {
                    let stripe = (x + y) % 8 == 0;
                    if stripe {
                        *px = match cell {
                            CellState::AutoBlur => Rgba([245, 158, 11, 255]),
                            CellState::AutoShadow => Rgba([139, 92, 246, 255]),
                            CellState::UserDeadZone => Rgba([239, 68, 68, 255]),
                            CellState::AutoClutter => Rgba([251, 146, 60, 255]),
                            _ => Rgba([148, 163, 184, 255]),
                        };
                    } else {
                        px.0[0] = (u16::from(px.0[0]) / 6) as u8;
                        px.0[1] = (u16::from(px.0[1]) / 6) as u8;
                        px.0[2] = (u16::from(px.0[2]) / 6) as u8;
                    }
                }
            }
        }
    }
}

fn draw_annotations(
    snap: &CompanionViewSnapshot,
    img: &mut RgbaImage,
    cfg: &CompanionVisionConfig,
) {
    if cfg.annotate_surfaces {
        for (_, rect) in &snap.surface_rects {
            draw_rect_outline(img, *rect, [56, 189, 248, 255]);
        }
    }
    if cfg.annotate_dead_zones {
        for z in &snap.dead_zones {
            if z.has_outline() {
                draw_polygon_outline(img, &z.outline, [239, 68, 68, 255]);
            } else {
                draw_rect_outline(img, z.rect, [239, 68, 68, 255]);
            }
        }
    }
    if cfg.annotate_safe_spots {
        let (w, h) = (img.width() as i32, img.height() as i32);
        for spot in snap.safe_spots.iter().take(4) {
            let cx = (spot.x * w as f32).round() as i32;
            let cy = (spot.y * h as f32).round() as i32;
            for d in -4..=4 {
                set_px(img, cx + d, cy, [215, 255, 63, 255]);
                set_px(img, cx, cy + d, [215, 255, 63, 255]);
            }
        }
    }
}

fn draw_rect_outline(img: &mut RgbaImage, rect: [f32; 4], rgba: [u8; 4]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return;
    }
    let x0 = (rect[0].clamp(0.0, 1.0) * (w - 1) as f32).round() as i32;
    let y0 = (rect[1].clamp(0.0, 1.0) * (h - 1) as f32).round() as i32;
    let x1 = ((rect[0] + rect[2]).clamp(0.0, 1.0) * (w - 1) as f32).round() as i32;
    let y1 = ((rect[1] + rect[3]).clamp(0.0, 1.0) * (h - 1) as f32).round() as i32;
    for x in x0..=x1 {
        set_px(img, x, y0, rgba);
        set_px(img, x, y1, rgba);
    }
    for y in y0..=y1 {
        set_px(img, x0, y, rgba);
        set_px(img, x1, y, rgba);
    }
}

/// Draws a closed polygon through normalised `points`, a line between each neighbouring pair
/// and one from the last back to the first.
fn draw_polygon_outline(img: &mut RgbaImage, points: &[[f32; 2]], rgba: [u8; 4]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 || points.is_empty() {
        return;
    }
    let to_px = |p: [f32; 2]| {
        (
            (p[0].clamp(0.0, 1.0) * (w - 1) as f32).round() as i32,
            (p[1].clamp(0.0, 1.0) * (h - 1) as f32).round() as i32,
        )
    };
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        draw_line(img, to_px(a), to_px(b), rgba);
    }
}

/// Bresenham line between two pixel positions, both ends included.
fn draw_line(img: &mut RgbaImage, from: (i32, i32), to: (i32, i32), rgba: [u8; 4]) {
    let (mut x, mut y) = from;
    let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
    let (sx, sy) = (if x < to.0 { 1 } else { -1 }, if y < to.1 { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        set_px(img, x, y, rgba);
        if (x, y) == to {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn set_px(img: &mut RgbaImage, x: i32, y: i32, rgba: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, Rgba(rgba));
    }
}

/// Encodes `img` to fast-compressed PNG bytes.
pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    use image::codecs::png::{CompressionType, FilterType};
    let mut bytes = Vec::with_capacity((img.width() as usize * img.height() as usize) + 256);
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// True when an external client recently polled `/api/companion/view.png` and another frame
/// should be prepared (up to 2 Hz, without overlapping background encodes).
#[must_use]
pub fn should_publish_companion_view(editor: &Editor, now: std::time::Instant) -> bool {
    if editor.power.pause_previews && !editor.show_mode {
        return false;
    }
    let Some(remote) = &editor.remote else {
        return false;
    };
    if !editor.project.companion.enabled || !editor.project.companion.vision.enabled {
        return false;
    }
    if editor
        .companion
        .view_worker_busy
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return false;
    }
    if !remote.recent_view_request(15) {
        return false;
    }
    editor
        .companion
        .last_view_png_at
        .is_none_or(|t| now.saturating_duration_since(t) >= std::time::Duration::from_millis(500))
}

struct BusyGuard(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Renders and encodes `/api/companion/view.png` on a background worker thread at up to 2 Hz
/// while Remote & Companion vision are actively polled.
pub fn maybe_publish_companion_view(
    editor: &mut Editor,
    camera_rgba: Option<&lumap_vision::Rgba>,
    now: std::time::Instant,
) {
    if editor.remote.is_none() {
        return;
    }
    let vision_off = !editor.project.companion.enabled || !editor.project.companion.vision.enabled;
    let cam_mode = editor.project.companion.vision.mode == CompanionViewMode::LiveCamera;
    let cam_blocked = cam_mode && !editor.project.companion.allow_camera_view;
    if vision_off || cam_blocked {
        if editor.companion.cached_remote_view_png.take().is_some() {
            if let Some(r) = &editor.remote {
                r.publish_companion_view(None);
            }
        }
        return;
    }
    if (cam_mode && camera_rgba.is_none()) || !should_publish_companion_view(editor, now) {
        return;
    }
    let cfg = editor.project.companion.vision.clone();
    let Ok(mut snap) = snapshot_for_companion_view(editor, camera_rgba, &cfg) else {
        return;
    };
    let Some(target) = editor
        .remote
        .as_ref()
        .map(lumap_control::web::RemoteServer::view_png_target)
    else {
        return;
    };
    let busy = std::sync::Arc::clone(&editor.companion.view_worker_busy);
    if busy
        .compare_exchange(
            false,
            true,
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Relaxed,
        )
        .is_err()
    {
        return;
    }
    editor.companion.last_view_png_at = Some(now);
    snap.ask(&editor.reader);
    let spawn = std::thread::Builder::new()
        .name("lumap-companion-view".into())
        .spawn(move || {
            let _guard = BusyGuard(busy);
            if let Ok(img) = render_snapshot(snap) {
                if let Ok(png) = encode_png(&img) {
                    if let Ok(mut slot) = target.lock() {
                        *slot = Some(png);
                    }
                }
            }
        });
    if spawn.is_err() {
        editor
            .companion
            .view_worker_busy
            .store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Structured spatial legibility report returned by `GET /api/companion/zones` and
/// `GET /lab/companion/zones.json`.
#[must_use]
pub fn companion_zones_json(editor: &Editor) -> Value {
    let cfg = &editor.project.companion;
    let out_id = editor.companion_projector();
    let surfaces = out_id
        .as_deref()
        .map(|id| editor.companion_surface_rects(id))
        .unwrap_or_default();
    let (counts, stats, blurry_rects, shadow_rects, clutter_rects, unmapped_rects) =
        match &editor.companion.safe_map {
            Some(map) => (
                map.dead_zone_counts(),
                map.surface_stats(cfg, &surfaces),
                map.excluded_rects(CellState::AutoBlur),
                map.excluded_rects(CellState::AutoShadow),
                map.excluded_rects(CellState::AutoClutter),
                map.excluded_rects(CellState::Unmapped),
            ),
            None => Default::default(),
        };
    let room_features: Vec<Value> = editor
        .room_edges()
        .iter()
        .filter(|r| Some(&r.projector) == out_id.as_ref())
        .map(|r| {
            let mut v = r.json();
            v["rect"] = json!(super::companion::norm_outline_rect(&r.quad));
            v
        })
        .collect();
    json!({
        "protocol": PROTOCOL_VERSION,
        "projector": out_id,
        "vision": cfg.vision,
        "permissions": {
            "allow_camera_view": cfg.allow_camera_view,
            "allow_ai_vision_override": cfg.allow_ai_vision_override,
        },
        "surface_policy": {
            "allowed_surfaces": cfg.allowed_surfaces,
            "blocked_surfaces": cfg.blocked_surfaces,
        },
        "dead_zone_cells": {
            "too_blurry": counts.0,
            "shadow": counts.1,
            "user": counts.2,
        },
        "surfaces": stats,
        "blurry_rects": blurry_rects,
        "shadow_rects": shadow_rects,
        "clutter_rects": clutter_rects,
        "unmapped_rects": unmapped_rects,
        "room_features": room_features,
        "dead_zones": cfg.dead_zones,
        "safe_spots": editor.companion.safe_spots,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_vision::{Gray, Rgba as VisionRgba};

    #[test]
    fn simulated_wall_toggles_blur_and_shadows_independently() {
        let mut editor = Editor::new(demo_project(), None);
        editor.companion_settings(|c| c.enabled = true);
        let mut scan = crate::scan::leaning_scan("wall");
        let (w, h) = (scan.white.width, scan.white.height);
        scan.sharp = VisionRgba::from_fn(w, h, |_, _| [10, 20, 40, 80]);
        scan.black = Gray::from_fn(w, h, |_, _| 5);
        scan.white = Gray::from_fn(w, h, |_, _| 25);
        let out_id = editor.companion_projector().unwrap();
        scan.projector = out_id;
        editor.scans.put(scan);

        let clean = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                ..Default::default()
            },
        )
        .unwrap();
        let shadowed = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::SimulatedWall,
                simulate_blur: false,
                simulate_shadows: true,
                simulate_washout: false,
                ..Default::default()
            },
        )
        .unwrap();
        let clear = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::SimulatedWall,
                simulate_blur: false,
                simulate_shadows: false,
                simulate_washout: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_ne!(clean, shadowed);
        assert_eq!(clean, clear);
    }

    #[test]
    fn mask_blurry_zones_removes_blurry_cells_in_black_and_transparent_modes() {
        let mut editor = Editor::new(demo_project(), None);
        editor.companion_settings(|c| c.enabled = true);
        let map = SafeMap::build(
            &editor.project.companion,
            &[("wall".into(), [0.0, 0.0, 1.0, 1.0])],
            Some((2, 1, &[Some(30.0), Some(1.0)])),
            Some((2, 1, &[1.0, 1.0])),
        );
        editor.companion.safe_map = Some(map);

        let black = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                mask_blurry_zones: true,
                mask_fill: ZoneMaskStyle::Black,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(black.get_pixel(10, 45).0, [0, 0, 0, 255]);

        let alpha = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                mask_blurry_zones: true,
                mask_fill: ZoneMaskStyle::Transparent,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(alpha.get_pixel(10, 45).0, [0, 0, 0, 0]);
        assert_eq!(alpha.get_pixel(140, 45).0[3], 255);

        let hatched = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                mask_blurry_zones: true,
                mask_fill: ZoneMaskStyle::DimHatched,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert_ne!(hatched.get_pixel(10, 45).0, [0, 0, 0, 0]);
        assert_ne!(hatched.as_raw(), black.as_raw());
    }

    #[test]
    fn an_outlined_dead_zone_is_drawn_by_its_outline_not_its_box() {
        let mut editor = Editor::new(demo_project(), None);
        editor
            .project
            .companion
            .dead_zones
            .push(lumap_core::companion::DeadZone {
                id: "diamond".into(),
                label: "Diamond".into(),
                rect: [0.2, 0.2, 0.6, 0.6],
                outline: vec![[0.5, 0.2], [0.8, 0.5], [0.5, 0.8], [0.2, 0.5]],
                ..Default::default()
            });
        let img = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                annotate_dead_zones: true,
                annotate_surfaces: false,
                annotate_safe_spots: false,
                include_self: false,
                mask_blurry_zones: false,
                mask_shadow_zones: false,
                mask_user_dead_zones: false,
                mask_unmapped_areas: false,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        let red = [239, 68, 68, 255];
        // The box's top-left corner (0.2, 0.2) is bare wall outside the diamond.
        assert_ne!(img.get_pixel(32, 18).0, red);
        assert_ne!(img.get_pixel(127, 71).0, red);
        // The diamond's top and left corners, and the middle of its top-left edge.
        assert_eq!(img.get_pixel(80, 18).0, red);
        assert_eq!(img.get_pixel(32, 45).0, red);
        let (mx, my) = (56_u32, 31_i32);
        let near_edge = (-1..=1).any(|d| img.get_pixel(mx, (my + d) as u32).0 == red);
        assert!(near_edge, "no red on the diamond's edge near ({mx}, {my})");

        // Without an outline the zone is its rectangle again.
        editor.project.companion.dead_zones[0].outline.clear();
        let boxed = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::CleanProjector,
                annotate_dead_zones: true,
                annotate_surfaces: false,
                annotate_safe_spots: false,
                include_self: false,
                mask_blurry_zones: false,
                mask_shadow_zones: false,
                mask_user_dead_zones: false,
                mask_unmapped_areas: false,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(boxed.get_pixel(32, 18).0, red);
    }

    #[test]
    fn media_is_hidden_only_in_inspection_copies() {
        let mut editor = Editor::new(demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let mut scene = crate::helpers::scene_for_companion(&mut editor, &output, true).unwrap();
        let source = scene.draws[0].source_id.clone();
        let mut s = editor.project.sources.iter_mut();
        s.find(|x| x.id == source).unwrap().kind = lumap_core::project::SourceKind::Image {
            path: "private.png".into(),
        };
        let original = std::sync::Arc::clone(&scene.draws[0].frame);
        let mut public = scene.clone();
        hide_personal_media(&editor, &mut public);
        assert!(!std::sync::Arc::ptr_eq(&original, &public.draws[0].frame));

        // Synthetic companion overlays stay visible even when personal pictures are hidden.
        editor.project.companion.enabled = true;
        editor.sync_companion_source();
        editor.tick_companion(std::time::Instant::now(), 0.0, None);
        editor
            .sources
            .poll_one(lumap_core::companion::COMPANION_SOURCE_ID);
        let with_comp = crate::helpers::scene_for_companion(&mut editor, &output, true).unwrap();
        let comp_idx = with_comp
            .draws
            .iter()
            .position(|d| d.source_id == lumap_core::companion::COMPANION_SOURCE_ID)
            .unwrap();
        let comp_orig = std::sync::Arc::clone(&with_comp.draws[comp_idx].frame);
        let mut redacted = with_comp.clone();
        hide_personal_media(&editor, &mut redacted);
        assert!(std::sync::Arc::ptr_eq(
            &comp_orig,
            &redacted.draws[comp_idx].frame
        ));

        editor.share_assistant_media = true;
        hide_personal_media(&editor, &mut scene);
        assert!(std::sync::Arc::ptr_eq(&original, &scene.draws[0].frame));
    }

    #[test]
    fn camera_view_is_refused_unless_privacy_flag_enabled() {
        let mut editor = Editor::new(demo_project(), None);
        let err = render_companion_view(
            &mut editor,
            None,
            &CompanionVisionConfig {
                mode: CompanionViewMode::LiveCamera,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("privacy"));

        editor.companion_settings(|c| c.allow_camera_view = true);
        let cam = VisionRgba::from_fn(32, 18, |_, _| [10, 200, 30, 255]);
        let img = render_companion_view(
            &mut editor,
            Some(&cam),
            &CompanionVisionConfig {
                mode: CompanionViewMode::LiveCamera,
                width: 160,
                height: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(img.get_pixel(80, 45).0, [10, 200, 30, 255]);
    }

    #[test]
    fn render_companion_view_png_redacts_image_photo_frame_and_camera_until_shared() {
        let mut cfg = CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            width: 160,
            height: 90,
            ..Default::default()
        };
        (cfg.mask_user_dead_zones, cfg.include_self) = (false, false);
        let f = std::sync::Arc::new(lumap_sources::Frame::from_fn(16, 16, |x, _| {
            if x % 2 == 0 {
                [250, 20, 20, 255]
            } else {
                [20, 40, 255, 255]
            }
        }));
        let mut proj = demo_project();
        (proj.outputs[0].blend, proj.surfaces[0].crop) = Default::default();
        proj.surfaces[0].source = "priv".into();
        let src = |id: &str, raw: &str| lumap_core::project::Source {
            id: id.into(),
            kind: serde_json::from_str(raw).unwrap(),
        };
        proj.sources
            .push(src("priv", r#"{"kind":"image","path":"p.png"}"#));
        let mut ed = Editor::new(proj, None);
        ed.companion_settings(|c| c.enabled = true);
        ed.sources
            .insert("priv".into(), Box::new(lumap_sources::StaticSource(f)));
        ed.sources.poll_one("priv");
        let dec = |e: &mut Editor| {
            let bytes = encode_png(&render_companion_view(e, None, &cfg).unwrap()).unwrap();
            image::load_from_memory(&bytes).unwrap().to_rgba8()
        };
        for raw in [
            r#"{"kind":"image","path":"p.png"}"#,
            r#"{"kind":"widget","widget":"photo_frame"}"#,
            r#"{"kind":"camera"}"#,
        ] {
            ed.project.sources.last_mut().unwrap().kind = serde_json::from_str(raw).unwrap();
            ed.share_assistant_media = false;
            let off = dec(&mut ed);
            assert!(off
                .pixels()
                .all(|p| p[0].abs_diff(p[1]) <= 2 && p[1].abs_diff(p[2]) <= 2));
            assert!(off.pixels().any(|p| (60..=110).contains(&p[0])));
            ed.share_assistant_media = true;
            let on = dec(&mut ed);
            assert!(on.pixels().any(|p| p[0] > 180 && p[1] < 60 && p[2] < 60));
            assert!(on.pixels().any(|p| p[2] > 180 && p[0] < 60 && p[1] < 60));
        }
        for (raw, public) in [
            (
                r#"{"kind":"room","projector":"left","effect":"shadow_fill"}"#,
                false,
            ),
            (
                r#"{"kind":"room","projector":"left","effect":"trace"}"#,
                true,
            ),
            (
                r#"{"kind":"paint","projector":"left","input":"hand"}"#,
                false,
            ),
        ] {
            ed.project.sources.last_mut().unwrap().kind = serde_json::from_str(raw).unwrap();
            assert_eq!(source_is_public(&ed.project, "priv", 0), public);
        }
    }
}
