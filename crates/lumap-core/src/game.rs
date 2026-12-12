//! Game Mode: stage kit export, live Spout mapping, and vision-to-game configuration.
//!
//! When Game Mode is active, lumap maps a live game's video output (received over Spout) across
//! the calibrated surfaces of the room, protects the game's window focus, and optionally
//! forwards camera-tracked zones and pointer coordinates over UDP OSC.

pub use crate::game_warp::{
    build_baked_warp_manifest, render_edge_blend_mask_l8, render_uv_displacement_rgba,
    BakedOutputWarp, BakedSurfaceWarp, BakedWarpManifest, UNITY_BAKED_WARP_SHADER,
};
use crate::geom::Vec2;
pub use crate::haptics::{
    day_cycle_rgb, resolve_lamp, AmbientLampMode, ControllerLocation, LampEffect, LampEval,
    LampMode, LightbarConfig, RumblePulse, DEFAULT_DEADZONE_PERCENT, MAX_DEADZONE_PERCENT,
    MAX_RATE_HZ, MAX_RUMBLE_MS,
};
pub use crate::light_bridge::{eval_light_bridge, BridgePhase, LightBridgeState};
use crate::params::ParamValue;
use crate::project::{Crop, Issue, Output, Project, Surface};
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Default Spout sender name expected from a game.
pub const DEFAULT_SPOUT_SENDER: &str = "lumap-game";
/// Default UDP host for vision events sent to the game.
pub const DEFAULT_OSC_HOST: &str = "127.0.0.1";
/// Default UDP port for vision events sent to the game.
pub const DEFAULT_OSC_PORT: u16 = 9001;
/// Reserved source id used when rendering the live Game Mode Spout feed.
pub const GAME_SOURCE_ID: &str = "game-spout";
/// Maximum stage canvas width exported in `stage.json`.
const MAX_STAGE_WIDTH: u32 = 3840;
/// Maximum stage canvas height exported in `stage.json`.
const MAX_STAGE_HEIGHT: u32 = 2160;

/// Per-project Game Mode settings, persisted in `[game]` inside `.lumap.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct GameConfig {
    /// Whether Game Mode is active.
    pub enabled: bool,
    /// Expected Spout sender name (`""` accepts the active sender).
    pub spout_sender: String,
    /// Optional single surface id; `None` maps across all enabled surfaces on the stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_id: Option<String>,
    /// Destination host for camera-to-game OSC events.
    pub osc_host: String,
    /// Destination UDP port for camera-to-game OSC events.
    pub osc_port: u16,
    /// Forward `lumap-vision` zones and tracking points over OSC while Game Mode is active.
    pub stream_vision: bool,
    /// Fall back to Ambient Mode (or black) when the game's Spout sender is offline.
    pub fallback_to_ambient: bool,
    /// Keep projector windows non-activating so clicking them never steals focus from the game.
    pub keep_game_focus: bool,
    /// Enable controller rumble / vibration feedback.
    pub vibration: bool,
    /// Controller rumble strength multiplier (`0..=100` percent).
    pub vibration_percent: u8,
    /// Analog stick deadzone percentage (`0..=40`).
    pub stick_deadzone: u8,
    /// `DualShock` 4 lightbar RGB color, hardware blink timing, and game reactivity.
    pub lightbar: LightbarConfig,
    /// Last optically scanned position of the controller in the room (persisted with show).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_location: Option<ControllerLocation>,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            spout_sender: DEFAULT_SPOUT_SENDER.to_string(),
            surface_id: None,
            osc_host: DEFAULT_OSC_HOST.to_string(),
            osc_port: DEFAULT_OSC_PORT,
            stream_vision: true,
            fallback_to_ambient: true,
            keep_game_focus: true,
            vibration: true,
            vibration_percent: 100,
            stick_deadzone: DEFAULT_DEADZONE_PERCENT,
            lightbar: LightbarConfig::default(),
            controller_location: None,
        }
    }
}

impl GameConfig {
    /// True when no Game Mode settings differ from defaults; omitted from `.lumap.toml`.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Reads `/game/...`.
    pub(crate) fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["enabled"] => Some(ParamValue::Bool(self.enabled)),
            ["stream_vision"] => Some(ParamValue::Bool(self.stream_vision)),
            ["fallback_to_ambient"] => Some(ParamValue::Bool(self.fallback_to_ambient)),
            ["keep_game_focus"] => Some(ParamValue::Bool(self.keep_game_focus)),
            ["vibration"] => Some(ParamValue::Bool(self.vibration)),
            ["vibration_percent"] => Some(ParamValue::Number(f64::from(self.vibration_percent))),
            ["deadzone"] => Some(ParamValue::Number(f64::from(self.stick_deadzone))),
            ["spout_sender"] => Some(ParamValue::Text(self.spout_sender.clone())),
            ["osc_port"] => Some(ParamValue::Number(f64::from(self.osc_port))),
            _ => None,
        }
    }

    /// Writes `/game/...`. `None`: unknown address. `Some(false)`: wrong value type.
    pub(crate) fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        match rest {
            ["enabled"] => Some(value.as_bool().map(|v| self.enabled = v).is_some()),
            ["stream_vision"] => Some(value.as_bool().map(|v| self.stream_vision = v).is_some()),
            ["fallback_to_ambient"] => Some(
                value
                    .as_bool()
                    .map(|v| self.fallback_to_ambient = v)
                    .is_some(),
            ),
            ["keep_game_focus"] => {
                Some(value.as_bool().map(|v| self.keep_game_focus = v).is_some())
            }
            ["vibration"] => Some(value.as_bool().map(|v| self.vibration = v).is_some()),
            ["vibration_percent"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.vibration_percent = v.round().clamp(0.0, 100.0) as u8)
                    .is_some(),
            ),
            ["deadzone"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| {
                        self.stick_deadzone =
                            v.round().clamp(0.0, f64::from(MAX_DEADZONE_PERCENT)) as u8;
                    })
                    .is_some(),
            ),
            ["spout_sender"] => match value {
                ParamValue::Text(t) => {
                    self.spout_sender = t.trim().to_string();
                    Some(true)
                }
                _ => Some(false),
            },
            ["osc_port"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite() && (1.0..=65535.0).contains(v))
                    .map(|v| self.osc_port = v.round() as u16)
                    .is_some(),
            ),
            _ => None,
        }
    }
}

/// Exported room layout (`stage.json`) consumed by Unity and other game engines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageKit {
    /// Format version (`1`).
    pub version: u32,
    /// Human-readable project name.
    pub project_name: String,
    /// Recommended game `RenderTexture` width in pixels.
    pub canvas_width: u32,
    /// Recommended game `RenderTexture` height in pixels.
    pub canvas_height: u32,
    /// Expected colour space of the incoming Spout texture.
    pub color_space: String,
    /// Expected Spout sender name.
    pub spout_sender: String,
    /// UDP port lumap sends vision OSC events to.
    pub osc_port: u16,
    /// Mapped physical surfaces positioned on the normalised stage canvas.
    pub surfaces: Vec<StageSurface>,
    /// Controller's optically scanned room location, if calibrated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_location: Option<ControllerLocation>,
}

/// One physical surface in the exported `stage.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSurface {
    /// Surface id from the lumap project.
    pub id: String,
    /// Display name (matches `id`).
    pub name: String,
    /// Output (projector) id this surface lives on.
    pub output_id: String,
    /// Semantic role inferred from the surface id (`"wall"`, `"floor"`, `"door"`, etc.).
    pub role: String,
    /// Axis-aligned `[x, y, width, height]` in normalised `0..=1` stage coordinates (top-left origin).
    pub bounds: [f32; 4],
    /// Four corners `[top-left, top-right, bottom-right, bottom-left]` in normalised `0..=1` stage coordinates.
    pub corners: [[f32; 2]; 4],
    /// Rectified physical aspect ratio (`width / height`) so games avoid stretching sprites or UI.
    pub aspect_ratio: f32,
}

impl StageKit {
    /// Serialises this stage kit as pretty JSON.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Infers a semantic role tag from a surface identifier.
#[must_use]
pub fn infer_surface_role(id: &str) -> &'static str {
    let lower = id.to_ascii_lowercase();
    for (needle, role) in [
        ("portal", "portal"),
        ("floor", "floor"),
        ("ceiling", "ceiling"),
        ("door", "door"),
        ("window", "window"),
        ("pillar", "pillar"),
        ("column", "pillar"),
        ("table", "table"),
        ("desk", "table"),
        ("screen", "screen"),
        ("wall", "wall"),
    ] {
        if lower.contains(needle) {
            return role;
        }
    }
    "surface"
}

/// Stage pixel origin `(x, y, w, h)` for each enabled output, plus the overall stage bounds
/// `(min_x, min_y, stage_w, stage_h)`.
pub(crate) fn stage_output_rects(project: &Project) -> (HashMap<String, [f64; 4]>, [f64; 4]) {
    let enabled: Vec<&Output> = project.outputs.iter().filter(|o| o.enabled).collect();
    let list: Vec<&Output> = if enabled.is_empty() {
        project.outputs.iter().collect()
    } else {
        enabled
    };
    if list.is_empty() {
        return (HashMap::new(), [0.0, 0.0, 1920.0, 1080.0]);
    }
    let all_placed = list.iter().all(|o| o.placement.is_some());
    let mut rects = HashMap::new();
    let mut cursor_x = 0.0;
    for out in &list {
        let w = f64::from(out.width.max(1));
        let h = f64::from(out.height.max(1));
        let (x, y) = if all_placed {
            if let Some(p) = &out.placement {
                (f64::from(p.x), f64::from(p.y))
            } else {
                (cursor_x, 0.0)
            }
        } else {
            let x = cursor_x;
            cursor_x += w;
            (x, 0.0)
        };
        rects.insert(out.id.clone(), [x, y, w, h]);
    }
    let min_x = rects.values().map(|r| r[0]).fold(f64::INFINITY, f64::min);
    let min_y = rects.values().map(|r| r[1]).fold(f64::INFINITY, f64::min);
    let max_x = rects
        .values()
        .map(|r| r[0] + r[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = rects
        .values()
        .map(|r| r[1] + r[3])
        .fold(f64::NEG_INFINITY, f64::max);
    let stage_w = (max_x - min_x).max(1.0);
    let stage_h = (max_y - min_y).max(1.0);
    (rects, [min_x, min_y, stage_w, stage_h])
}

/// Output-local `[0, 1]` quad corners for a surface.
fn surface_corners(surface: &Surface) -> [Vec2; 4] {
    match &surface.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => [
            b.evaluate(0.0, 0.0),
            b.evaluate(1.0, 0.0),
            b.evaluate(1.0, 1.0),
            b.evaluate(0.0, 1.0),
        ],
    }
}

/// Rectified aspect ratio (`width / height`) of a surface in physical pixels.
fn rectified_aspect(corners: [Vec2; 4], out_w: f64, out_h: f64) -> f32 {
    let px = corners.map(|c| Vec2::new(c.x * out_w, c.y * out_h));
    let top = px[0].distance(px[1]);
    let bottom = px[3].distance(px[2]);
    let left = px[0].distance(px[3]);
    let right = px[1].distance(px[2]);
    let avg_w = 0.5 * (top + bottom);
    let avg_h = (0.5 * (left + right)).max(1.0);
    (avg_w / avg_h).max(0.01) as f32
}

/// Maps an output-local `[0, 1]` point `(u, v)` onto normalised `[0, 1]` Stage Kit canvas coords.
#[must_use]
pub fn stage_point_for_output(project: &Project, output_id: &str, norm_xy: [f64; 2]) -> [f64; 2] {
    let (out_rects, [min_x, min_y, stage_w, stage_h]) = stage_output_rects(project);
    let Some([ox, oy, ow, oh]) = out_rects.get(output_id).copied() else {
        return [norm_xy[0].clamp(0.0, 1.0), norm_xy[1].clamp(0.0, 1.0)];
    };
    let sx = ((ox + norm_xy[0].clamp(0.0, 1.0) * ow) - min_x) / stage_w;
    let sy = ((oy + norm_xy[1].clamp(0.0, 1.0) * oh) - min_y) / stage_h;
    [sx.clamp(0.0, 1.0), sy.clamp(0.0, 1.0)]
}

/// Scales stage dimensions down proportionally if larger than [`MAX_STAGE_WIDTH`] × [`MAX_STAGE_HEIGHT`].
fn clamp_canvas_size(stage_w: f64, stage_h: f64) -> (u32, u32) {
    let scale = (f64::from(MAX_STAGE_WIDTH) / stage_w)
        .min(f64::from(MAX_STAGE_HEIGHT) / stage_h)
        .min(1.0);
    let w = (stage_w * scale).round().max(1.0) as u32;
    let h = (stage_h * scale).round().max(1.0) as u32;
    (w, h)
}

/// Builds a [`StageKit`] describing the calibrated stage canvas and all mapped surfaces.
#[must_use]
pub fn build_stage_kit(project: &Project) -> StageKit {
    let (out_rects, [min_x, min_y, stage_w, stage_h]) = stage_output_rects(project);
    let (canvas_width, canvas_height) = clamp_canvas_size(stage_w, stage_h);
    let mut surfaces = Vec::new();
    for s in &project.surfaces {
        if let Some(only) = &project.game.surface_id {
            if &s.id != only {
                continue;
            }
        }
        let Some(&[ox, oy, ow, oh]) = out_rects.get(&s.output) else {
            continue;
        };
        let local = surface_corners(s);
        let stage_pts = local.map(|c| {
            let sx = ((ox + c.x * ow - min_x) / stage_w).clamp(0.0, 1.0);
            let sy = ((oy + c.y * oh - min_y) / stage_h).clamp(0.0, 1.0);
            [sx as f32, sy as f32]
        });
        let x0 = stage_pts.iter().map(|p| p[0]).fold(1.0_f32, f32::min);
        let y0 = stage_pts.iter().map(|p| p[1]).fold(1.0_f32, f32::min);
        let x1 = stage_pts.iter().map(|p| p[0]).fold(0.0_f32, f32::max);
        let y1 = stage_pts.iter().map(|p| p[1]).fold(0.0_f32, f32::max);
        let bounds = if project.game.surface_id.is_some() {
            [0.0, 0.0, 1.0, 1.0]
        } else {
            [x0, y0, (x1 - x0).max(0.001), (y1 - y0).max(0.001)]
        };
        let corners = if project.game.surface_id.is_some() {
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
        } else {
            stage_pts
        };
        surfaces.push(StageSurface {
            id: s.id.clone(),
            name: s.id.clone(),
            output_id: s.output.clone(),
            role: infer_surface_role(&s.id).to_string(),
            bounds,
            corners,
            aspect_ratio: rectified_aspect(local, ow, oh),
        });
    }
    let project_name = if project.name.trim().is_empty() {
        "Untitled show".to_string()
    } else {
        project.name.clone()
    };
    let spout_sender = if project.game.spout_sender.trim().is_empty() {
        DEFAULT_SPOUT_SENDER.to_string()
    } else {
        project.game.spout_sender.clone()
    };
    StageKit {
        version: 1,
        project_name,
        canvas_width,
        canvas_height,
        color_space: "sRGB".to_string(),
        spout_sender,
        osc_port: project.game.osc_port,
        surfaces,
        controller_location: project.game.controller_location.clone(),
    }
}

impl Project {
    /// Returns a renderable copy of the project with the live Game Mode Spout feed mapped onto
    /// the stage surfaces (either a single chosen surface or perspective-mapped across every stage
    /// surface using `source_quad`).
    #[must_use]
    pub fn with_game(&self, spout_source_id: &str) -> Self {
        let kit = build_stage_kit(self);
        let corners_by_id: HashMap<&str, [[f32; 2]; 4]> = kit
            .surfaces
            .iter()
            .map(|s| (s.id.as_str(), s.corners))
            .collect();
        let surfaces = self
            .surfaces
            .iter()
            .filter_map(|s| {
                let stage_corners = corners_by_id.get(s.id.as_str())?;
                let source_quad = if self.game.surface_id.is_some() {
                    None
                } else {
                    Some(stage_corners.map(|[x, y]| Vec2::new(f64::from(x), f64::from(y))))
                };
                Some(Surface {
                    source: spout_source_id.to_string(),
                    source_quad,
                    visible: true,
                    opacity: 1.0,
                    crop: Crop::default(),
                    ..s.clone()
                })
            })
            .collect();
        Self {
            schema_version: self.schema_version,
            name: self.name.clone(),
            blackout: self.blackout,
            master: self.master,
            sources: self.sources.clone(),
            outputs: self.outputs.clone(),
            surfaces,
            ..Self::default()
        }
    }

    /// Returns a renderable copy of the project for the built-in Room Breaker arcade game.
    /// Guarantees every enabled projector without a full-frame surface receives a pure-black
    /// `__game-stage-*` backdrop surface at `z = i32::MIN` so the paddle, ball, and HUD remain
    /// visible even when a room only maps small architectural objects.
    #[must_use]
    pub fn with_builtin_game(&self, source_id: &str) -> Self {
        let mut proj = self.with_game(source_id);
        if self.game.surface_id.is_some() {
            return proj;
        }
        let (out_rects, [min_x, min_y, stage_w, stage_h]) = stage_output_rects(self);
        let mut stage_backdrops = Vec::new();
        for o in &self.outputs {
            if !o.enabled {
                continue;
            }
            let has_full_cover = proj.surfaces.iter().any(|s| {
                if s.output != o.id {
                    return false;
                }
                let cs = surface_corners(s);
                let x0 = cs.iter().map(|c| c.x).fold(1.0_f64, f64::min);
                let y0 = cs.iter().map(|c| c.y).fold(1.0_f64, f64::min);
                let x1 = cs.iter().map(|c| c.x).fold(0.0_f64, f64::max);
                let y1 = cs.iter().map(|c| c.y).fold(0.0_f64, f64::max);
                (x1 - x0) >= 0.92 && (y1 - y0) >= 0.92
            });
            if has_full_cover {
                continue;
            }
            let source_quad = out_rects.get(&o.id).map(|&[ox, oy, ow, oh]| {
                let x0 = ((ox - min_x) / stage_w).clamp(0.0, 1.0);
                let y0 = ((oy - min_y) / stage_h).clamp(0.0, 1.0);
                let x1 = ((ox + ow - min_x) / stage_w).clamp(0.0, 1.0);
                let y1 = ((oy + oh - min_y) / stage_h).clamp(0.0, 1.0);
                [
                    Vec2::new(x0, y0),
                    Vec2::new(x1, y0),
                    Vec2::new(x1, y1),
                    Vec2::new(x0, y1),
                ]
            });
            stage_backdrops.push(Surface {
                id: format!("__game-stage-{}", o.id),
                output: o.id.clone(),
                source: source_id.to_string(),
                z: i32::MIN,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad,
                pins: Vec::new(),
                blend_mode: super::project::BlendMode::Normal,
                crop: Crop::default(),
                warp: WarpKind::default(),
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
            });
        }
        if !stage_backdrops.is_empty() {
            stage_backdrops.extend(proj.surfaces);
            proj.surfaces = stage_backdrops;
        }
        proj
    }

    /// Game Mode validation checks (advisory warnings only so a show is never blocked).
    pub(super) fn validate_game(&self, issues: &mut Vec<Issue>) {
        if let Some(sid) = &self.game.surface_id {
            if self.surface(sid).is_none() {
                issues.push(Issue {
                    error: false,
                    message: format!(
                        "game surface {sid:?} does not exist; mapping all surfaces instead"
                    ),
                });
            }
        }
        if self.game.enabled && self.game.stream_vision && self.game.osc_port == 0 {
            issues.push(Issue {
                error: false,
                message: "game OSC port is 0, so camera events will not be sent".to_string(),
            });
        }
    }
}

/// Renders a dark blueprint preview image (`width`, `height`, RGBA8 bytes) of `kit` so game
/// developers can import `stage_template.png` as a level-design overlay.
#[must_use]
pub fn render_stage_template_rgba(kit: &StageKit) -> (u32, u32, Vec<u8>) {
    let target_w = kit.canvas_width.clamp(640, 1920);
    let aspect = f64::from(kit.canvas_height.max(1)) / f64::from(kit.canvas_width.max(1));
    let target_h = ((f64::from(target_w) * aspect).round() as u32).clamp(360, 1280);
    let mut buf = vec![0u8; (target_w * target_h * 4) as usize];
    // Background: #0E1117.
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&[14, 17, 23, 255]);
    }
    // Subtle 8x8 grid: #1C222D.
    let grid_col = [28, 34, 45, 255];
    for i in 1..8 {
        let gx = (target_w * i) / 8;
        let gy = (target_h * i) / 8;
        draw_line(
            &mut buf,
            target_w,
            target_h,
            (gx as f32, 0.0),
            (gx as f32, target_h as f32),
            grid_col,
        );
        draw_line(
            &mut buf,
            target_w,
            target_h,
            (0.0, gy as f32),
            (target_w as f32, gy as f32),
            grid_col,
        );
    }
    let wf = target_w as f32;
    let hf = target_h as f32;
    let signal = [232, 111, 44, 255];
    let fill = [232, 111, 44, 38];
    let text_col = [236, 240, 245, 255];
    for s in &kit.surfaces {
        let pts = s.corners.map(|c| (c[0] * wf, c[1] * hf));
        fill_quad(&mut buf, target_w, target_h, pts, fill);
        for i in 0..4 {
            let a = pts[i];
            let b = pts[(i + 1) % 4];
            draw_line(&mut buf, target_w, target_h, a, b, signal);
            draw_line(
                &mut buf,
                target_w,
                target_h,
                (a.0 + 1.0, a.1),
                (b.0 + 1.0, b.1),
                signal,
            );
            draw_dot(&mut buf, target_w, target_h, a.0, a.1, 4, signal);
        }
        let cx = ((s.bounds[0] + s.bounds[2] * 0.5) * wf) as i32;
        let cy = ((s.bounds[1] + s.bounds[3] * 0.5) * hf) as i32;
        let label = format!("{} ({:.2}:1)", s.id, s.aspect_ratio);
        draw_text_centered(&mut buf, target_w, target_h, cx, cy, &label, text_col);
    }
    (target_w, target_h, buf)
}

fn blend_pixel(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let idx = ((y as u32 * w + x as u32) * 4) as usize;
    let a = f32::from(rgba[3]) / 255.0;
    let inv = 1.0 - a;
    for c in 0..3 {
        let dst = f32::from(buf[idx + c]);
        let src = f32::from(rgba[c]);
        buf[idx + c] = (dst * inv + src * a).round().clamp(0.0, 255.0) as u8;
    }
    buf[idx + 3] = 255;
}

fn draw_line(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), rgba: [u8; 4]) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = (a.0 + dx * t).round() as i32;
        let y = (a.1 + dy * t).round() as i32;
        blend_pixel(buf, w, h, x, y, rgba);
    }
}

fn draw_dot(buf: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, r: i32, rgba: [u8; 4]) {
    let (cx, cy) = (cx.round() as i32, cy.round() as i32);
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                blend_pixel(buf, w, h, cx + dx, cy + dy, rgba);
            }
        }
    }
}

fn fill_quad(buf: &mut [u8], w: u32, h: u32, pts: [(f32, f32); 4], rgba: [u8; 4]) {
    let min_x = pts
        .iter()
        .map(|p| p.0)
        .fold(f32::INFINITY, f32::min)
        .floor() as i32;
    let max_x = pts
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let min_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor() as i32;
    let max_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let min_x = min_x.max(0);
    let min_y = min_y.max(0);
    let max_x = max_x.min(w as i32 - 1);
    let max_y = max_y.min(h as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            if point_in_tri(p, pts[0], pts[1], pts[2]) || point_in_tri(p, pts[0], pts[2], pts[3]) {
                blend_pixel(buf, w, h, x, y, rgba);
            }
        }
    }
}

fn point_in_tri(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d1 = sign(p, a, b);
    let d2 = sign(p, b, c);
    let d3 = sign(p, c, a);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

fn draw_text_centered(buf: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, text: &str, rgba: [u8; 4]) {
    let scale = 2;
    let char_w = 4 * scale;
    let total_w = (text.chars().count() as i32) * char_w;
    let start_x = cx - total_w / 2;
    let start_y = cy - (5 * scale) / 2;
    for (idx, ch) in text.chars().enumerate() {
        let gx = start_x + (idx as i32) * char_w;
        let glyph = glyph_3x5(ch);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(
                                buf,
                                w,
                                h,
                                gx + col * scale + sx,
                                start_y + (row as i32) * scale + sy,
                                rgba,
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(crate) const fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch.to_ascii_uppercase() {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
        '-' | '_' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '(' => [0b001, 0b010, 0b010, 0b010, 0b001],
        ')' => [0b100, 0b010, 0b010, 0b010, 0b100],
        _ => [0b000; 5],
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::demo_project;

    #[test]
    fn untouched_game_config_is_omitted_from_toml() {
        let p = demo_project();
        assert!(p.game.is_empty());
        let text = p.to_toml().unwrap();
        assert!(!text.contains("[game]"), "{text}");
    }

    #[test]
    fn old_toml_without_game_loads_with_defaults() {
        let text = demo_project().to_toml().unwrap();
        let loaded = Project::from_toml(&text).unwrap();
        assert_eq!(loaded.game, GameConfig::default());
        assert!(!loaded.game.enabled);
        assert_eq!(loaded.game.spout_sender, DEFAULT_SPOUT_SENDER);
        assert_eq!(loaded.game.osc_port, DEFAULT_OSC_PORT);
        assert!(loaded.game.fallback_to_ambient);
        assert!(loaded.game.keep_game_focus);
        assert!(loaded.game.stream_vision);
    }

    #[test]
    fn game_config_round_trips_and_answers_params() {
        let mut p = demo_project();
        p.game.enabled = true;
        p.game.spout_sender = "unity-wall".into();
        p.game.surface_id = Some("wall-left".into());
        p.game.osc_port = 9123;
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(back.game, p.game);

        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse("/game/enabled").unwrap(),
            value: ParamValue::Bool(false),
        })
        .unwrap();
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse("/game/osc_port").unwrap(),
            value: ParamValue::Number(9200.0),
        })
        .unwrap();
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse("/game/spout_sender").unwrap(),
            value: ParamValue::Text(" godot-game ".into()),
        })
        .unwrap();
        assert_eq!(
            p.get_param(&ParamAddress::parse("/game/enabled").unwrap()),
            Some(ParamValue::Bool(false))
        );
        assert_eq!(
            p.get_param(&ParamAddress::parse("/game/osc_port").unwrap()),
            Some(ParamValue::Number(9200.0))
        );
        assert_eq!(
            p.get_param(&ParamAddress::parse("/game/spout_sender").unwrap()),
            Some(ParamValue::Text("godot-game".into()))
        );
    }

    #[test]
    fn build_stage_kit_maps_multi_projector_demo_and_json_round_trips() {
        let p = demo_project();
        let kit = build_stage_kit(&p);
        assert_eq!(kit.version, 1);
        assert_eq!(kit.canvas_width, 3840);
        assert_eq!(kit.canvas_height, 1080);
        assert_eq!(kit.color_space, "sRGB");
        assert_eq!(kit.surfaces.len(), p.surfaces.len());

        let left = kit.surfaces.iter().find(|s| s.id == "wall-left").unwrap();
        assert_eq!(left.role, "wall");
        assert!(left.bounds[0] >= 0.0 && left.bounds[0] < 0.1);
        assert!(left.bounds[2] > 0.4 && left.bounds[2] <= 0.5);
        assert!(left.aspect_ratio > 1.5 && left.aspect_ratio < 2.2);

        let right = kit.surfaces.iter().find(|s| s.id == "wall-right").unwrap();
        assert!(right.bounds[0] >= 0.49);

        let json = kit.to_json_pretty().unwrap();
        let parsed: StageKit = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, kit);
    }

    #[test]
    fn with_game_maps_surfaces_to_spout_source_and_preserves_original() {
        let mut p = demo_project();
        p.game.enabled = true;
        let game_proj = p.with_game(GAME_SOURCE_ID);
        assert_eq!(game_proj.surfaces.len(), p.surfaces.len());
        assert!(game_proj
            .surfaces
            .iter()
            .all(|s| s.source == GAME_SOURCE_ID && s.visible && s.opacity == 1.0));
        // Left surface should sample the left half via source_quad; right surface the right half.
        let left_quad = game_proj.surfaces[0].source_quad.unwrap();
        let right_quad = game_proj.surfaces[1].source_quad.unwrap();
        assert!(left_quad[0].x < 0.1 && left_quad[1].x <= 0.51);
        assert!(right_quad[0].x >= 0.49 && right_quad[1].x <= 1.0);

        // Single surface target uses full [0, 1] crop and no source_quad override.
        p.game.surface_id = Some("logo".into());
        let single = p.with_game(GAME_SOURCE_ID);
        assert_eq!(single.surfaces.len(), 1);
        assert_eq!(single.surfaces[0].id, "logo");
        assert_eq!(single.surfaces[0].crop, Crop::default());
        assert_eq!(single.surfaces[0].source_quad, None);
    }

    #[test]
    fn with_builtin_game_adds_stage_backdrop_when_no_full_wall_surface_exists() {
        let mut p = demo_project();
        p.game.enabled = true;
        // Shrink every surface so none covers the full wall.
        for s in &mut p.surfaces {
            s.warp = WarpKind::Quad(crate::warp::Quad {
                corners: [
                    Vec2::new(0.1, 0.1),
                    Vec2::new(0.35, 0.1),
                    Vec2::new(0.35, 0.35),
                    Vec2::new(0.1, 0.35),
                ],
            });
        }
        assert_eq!(p.with_game(GAME_SOURCE_ID).surfaces.len(), p.surfaces.len());
        let builtin = p.with_builtin_game(GAME_SOURCE_ID);
        assert!(builtin.surfaces.len() > p.surfaces.len());
        assert!(builtin
            .surfaces
            .iter()
            .any(|s| s.id.starts_with("__game-stage-")
                && s.z == i32::MIN
                && s.source == GAME_SOURCE_ID));
    }

    #[test]
    fn stage_template_renders_valid_rgba_buffer() {
        let kit = build_stage_kit(&demo_project());
        let (w, h, rgba) = render_stage_template_rgba(&kit);
        assert!(w >= 640 && h >= 360);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        // Should contain at least one Signal-orange outline pixel.
        assert!(rgba
            .chunks_exact(4)
            .any(|px| px[0] > 200 && px[1] > 80 && px[2] < 80));
    }
}
