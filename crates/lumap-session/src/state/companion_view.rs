//! Simulated room view, granular zone masking, and zone analytics for the AI Companion.
//!
//! Renders what an external AI agent sees on the target projector - either clean, blurred/shadowed
//! through scanned room optics, split side-by-side, or raw live camera (when permitted) - with
//! optional exclusion masks for blurry zones, shadows, user dead zones, and unmapped areas.

use super::Editor;
use image::codecs::png::PngEncoder;
use image::{ImageEncoder, Rgba, RgbaImage};
use lumap_core::companion::rights::CompanionAsker;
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
            S::Turns(turns) if depth < 4 => turns
                .of
                .iter()
                .all(|of| source_is_public(project, of, depth + 1)),
            S::Paint { .. }
            | S::Image { .. }
            | S::Video { .. }
            | S::Sequence { .. }
            | S::Camera { .. }
            | S::Spout { .. }
            | S::Screen(_)
            | S::Notifications { .. }
            | S::BringToLife(_)
            | S::RoomView { .. }
            | S::Turns(_) => false,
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

/// Builds a 256x128 placeholder card frame with `fill` colour and centred `label`.
#[must_use]
pub fn redacted_card_frame(label: &str, fill: [f32; 3]) -> std::sync::Arc<lumap_sources::Frame> {
    use lumap_sources::status::canvas::{Canvas, Ink};
    let mut tile = Canvas::new(256, 128);
    tile.rounded(128.0, 64.0, 132.0, 68.0, 0.0, Ink::new(fill, 1.0));
    if let Some(font) = lumap_sources::banner::font() {
        let title: String = label.chars().take(24).collect();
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
    std::sync::Arc::new(tile.into_frame(1.0))
}

/// Blanks covered screens (plain black on the wall) and replaces screen draws in pictures
/// leaving this computer with a dark card carrying the screen's name.
pub fn redact_screens_in_scene(
    scene: &mut lumap_render::Scene,
    is_screen: impl Fn(&str) -> bool,
    is_covered: impl Fn(&str) -> bool,
    label_for: impl Fn(&str) -> String,
    leaving_computer: bool,
    show_on_full_remote: bool,
) {
    for draw in &mut scene.draws {
        if !is_screen(&draw.source_id) {
            continue;
        }
        let covered = is_covered(&draw.source_id);
        if leaving_computer {
            if !show_on_full_remote || covered {
                draw.frame = redacted_card_frame(&label_for(&draw.source_id), [0.10, 0.12, 0.15]);
                if draw.level <= 0.0 {
                    draw.level = 1.0;
                }
            }
        } else if covered {
            draw.frame = std::sync::Arc::new(lumap_sources::Frame::solid(64, 64, [0, 0, 0, 255]));
            draw.level = 0.0;
        }
    }
}

/// Replace sensitive textures on an inspection copy, before either renderer sees it.
pub fn hide_personal_media(editor: &Editor, scene: &mut lumap_render::Scene) {
    if editor.share_assistant_media {
        return;
    }
    for draw in &mut scene.draws {
        if source_is_public(&editor.project, &draw.source_id, 0) {
            continue;
        }
        draw.frame = redacted_card_frame(&draw.id, [0.32; 3]);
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
            editor.redact_scene_for_screens(&mut scene, true, false);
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
    if !editor.companion_view_may_leave(now) {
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
    if !editor.companion_view_may_leave(now) {
        editor.withdraw_companion_view();
        return;
    }
    let cam_mode = editor.project.companion.vision.mode == CompanionViewMode::LiveCamera;
    if cam_mode && camera_rgba.is_none() {
        editor.withdraw_companion_view();
        return;
    }
    if !should_publish_companion_view(editor, now) {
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
    let epoch = std::sync::Arc::clone(&editor.companion.view_epoch);
    let asked_at = epoch.load(std::sync::atomic::Ordering::Acquire);
    let spawn = std::thread::Builder::new()
        .name("lumap-companion-view".into())
        .spawn(move || {
            let _guard = BusyGuard(busy);
            if let Ok(img) = render_snapshot(snap) {
                if let Ok(png) = encode_png(&img) {
                    if let Ok(mut slot) = target.lock() {
                        // Withdrawn while it was drawn (permission off, another show): dropped.
                        if epoch.load(std::sync::atomic::Ordering::Acquire) == asked_at {
                            *slot = Some(png);
                        }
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

/// How long the live camera's picture may leave after a person's words went to an outside AI.
pub const CAMERA_VIEW_AFTER_ASK: std::time::Duration = std::time::Duration::from_secs(30);

/// Plain refusal reason when a program polls the live camera view without a recent person ask.
pub const NO_RECENT_ASK_REASON: &str = "no one has asked in the last 30 s";

/// Whether `asker` is known to be a person whose ask opens the camera view: the owner in lumap, a
/// voice in the room, or a phone lumap remembers (`who`). An unpaired link may be a program
/// holding the link, and a guest does not decide this.
fn is_a_known_person(asker: CompanionAsker, who: Option<&str>) -> bool {
    match asker {
        CompanionAsker::Owner | CompanionAsker::Voice => true,
        CompanionAsker::Phone => who.is_some(),
        CompanionAsker::GuestPhone | CompanionAsker::OutsideAi | CompanionAsker::CoPilot => false,
    }
}

/// True while the settings let the companion's picture be published: the companion and its view
/// on, and, when the view is the live camera, the camera-view permission given. The live camera
/// waits for a person's ask as well: [`Editor::companion_view_may_leave`].
#[must_use]
pub fn companion_view_allowed(cfg: &CompanionConfig) -> bool {
    cfg.enabled
        && cfg.vision.enabled
        && (cfg.vision.mode != CompanionViewMode::LiveCamera || cfg.allow_camera_view)
}

impl Editor {
    /// Whether the companion's picture may leave lumap at `now`: the settings allow it, and, when
    /// it is the live camera's, a person asked an outside AI something in the last
    /// [`CAMERA_VIEW_AFTER_ASK`]. A program that only polls is not a person and opens nothing.
    #[must_use]
    pub fn companion_view_may_leave(&self, now: std::time::Instant) -> bool {
        self.companion_view_refusal_reason(now).is_none()
    }

    /// Plain reason the companion's picture may not leave lumap at `now`, or `None` when allowed.
    #[must_use]
    pub fn companion_view_refusal_reason(&self, now: std::time::Instant) -> Option<&'static str> {
        let cfg = &self.project.companion;
        if !cfg.enabled {
            return Some("the AI companion is turned off");
        }
        if !cfg.vision.enabled {
            return Some("the AI companion vision feed is disabled");
        }
        if cfg.vision.mode == CompanionViewMode::LiveCamera {
            if !cfg.allow_camera_view {
                return Some("live camera view is turned off");
            }
            if !self
                .companion
                .camera_view_until
                .is_some_and(|until| now < until)
            {
                return Some(NO_RECENT_ASK_REASON);
            }
        }
        None
    }

    /// `asker`'s words (from the remembered phone `who`) went to an outside AI: when they are a
    /// person's, it may look through the camera for [`CAMERA_VIEW_AFTER_ASK`].
    pub(super) fn let_camera_view_leave_for(
        &mut self,
        asker: CompanionAsker,
        who: Option<&str>,
        now: std::time::Instant,
    ) {
        if is_a_known_person(asker, who) {
            self.companion.camera_view_until = Some(now + CAMERA_VIEW_AFTER_ASK);
        }
    }

    /// Takes the companion's published picture down at once: `GET /api/companion/view.png`
    /// Closes the permission window opened by a recent question.
    pub fn end_companion_camera_view(&mut self) {
        self.companion.camera_view_until = None;
    }

    /// answers with no picture, and one still being drawn is dropped when it is done.
    pub fn withdraw_companion_view(&self) {
        // Bumped before the picture is cleared, so a drawing thread that looks after this
        // never puts its picture back.
        self.companion
            .view_epoch
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        if let Some(r) = &self.remote {
            r.publish_companion_view(None);
        }
    }

    /// [`Self::withdraw_companion_view`] when the picture may not be published at `now`; every
    /// frame and after each change to the companion's settings.
    pub fn withdraw_companion_view_unless_allowed(&mut self, now: std::time::Instant) {
        // The end of an ask takes the picture down whatever the view mode is by then: the one
        // published may still be the camera's.
        let ended = self
            .companion
            .camera_view_until
            .take_if(|until| now >= *until)
            .is_some();
        if ended || !self.companion_view_may_leave(now) {
            self.withdraw_companion_view();
        }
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
#[path = "companion_view_tests.rs"]
mod companion_view_tests;
