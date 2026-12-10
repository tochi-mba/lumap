//! Game Mode: stage kit export, live Spout mapping, and vision-to-game configuration.
//!
//! When Game Mode is active, lumap maps a live game's video output (received over Spout) across
//! the calibrated surfaces of the room, protects the game's window focus, and optionally
//! forwards camera-tracked zones and pointer coordinates over UDP OSC.

use crate::geom::Vec2;
pub use crate::haptics::{
    day_cycle_rgb, resolve_lamp, AmbientLampMode, ControllerLocation, LampEffect, LampEval,
    LampMode, LampTarget, LightbarConfig, RumblePulse, DEFAULT_DEADZONE_PERCENT,
    MAX_DEADZONE_PERCENT, MAX_RATE_HZ, MAX_RUMBLE_MS,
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
    /// Primary controller's optically scanned room location (persisted with show).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_location: Option<ControllerLocation>,
    /// All optically located controllers when scanning multiple connected `DualShock` 4 pads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controller_locations: Vec<ControllerLocation>,
    /// Hard-clip Game Mode to architectural surfaces only (skipping backdrop surfaces).
    #[serde(default)]
    pub clip_to_surfaces: bool,
    /// Draw live semantic surface alignment outlines and safe-margin labels over the projector wall.
    #[serde(default)]
    pub show_surface_guides: bool,
    /// Optional linked folder where Stage Kit assets auto-sync whenever mapped surfaces change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_sync_dir: Option<String>,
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
            controller_locations: Vec::new(),
            clip_to_surfaces: false,
            show_surface_guides: false,
            stage_sync_dir: None,
        }
    }
}

impl GameConfig {
    /// True when no Game Mode settings differ from defaults; omitted from `.lumap.toml`.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// All optically located controllers (falling back to legacy `controller_location` if empty).
    #[must_use]
    pub fn located_controllers(&self) -> Vec<&ControllerLocation> {
        if self.controller_locations.is_empty() {
            self.controller_location.iter().collect()
        } else {
            self.controller_locations.iter().collect()
        }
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
            ["clip_to_surfaces"] => Some(ParamValue::Bool(self.clip_to_surfaces)),
            ["show_surface_guides"] => Some(ParamValue::Bool(self.show_surface_guides)),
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
            ["clip_to_surfaces"] => {
                Some(value.as_bool().map(|v| self.clip_to_surfaces = v).is_some())
            }
            ["show_surface_guides"] => Some(
                value
                    .as_bool()
                    .map(|v| self.show_surface_guides = v)
                    .is_some(),
            ),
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
    /// Primary controller's optically scanned room location, if calibrated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_location: Option<ControllerLocation>,
    /// All optically located controllers in room / Stage Kit coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controller_locations: Vec<ControllerLocation>,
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
    /// True when this surface is a full-room backdrop container spanning multiple architectural surfaces.
    #[serde(default)]
    pub is_backdrop: bool,
    /// Layer stacking order (`z`) copied from the lumap surface.
    #[serde(default)]
    pub z: i32,
    /// Flattened corners `[tl.x, tl.y, tr.x, tr.y, br.x, br.y, bl.x, bl.y]` for Unity `JsonUtility`.
    #[serde(default)]
    pub corners_flat: [f32; 8],
}

impl StageKit {
    /// Serialises this stage kit as pretty JSON.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Live incoming Spout/built-in game frame health metrics displayed in the Game Mode card.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameDiagnostics {
    /// Received frame width in pixels.
    pub width: u32,
    /// Received frame height in pixels.
    pub height: u32,
    /// Stage Kit canvas width expected by mapped surfaces.
    pub expected_width: u32,
    /// Stage Kit canvas height expected by mapped surfaces.
    pub expected_height: u32,
    /// True when the incoming resolution matches `stage.json`.
    pub resolution_matches: bool,
    /// Percentage of sampled edge pixels brighter than near-black (`> 12` per channel).
    pub non_black_border_pct: f32,
    /// True when more than 25% of sampled border pixels are non-black (skybox/clear-color bleed).
    pub edge_bleed_warning: bool,
    /// Smoothed live frame rate measured from distinct arrived frames.
    pub fps: f32,
}

/// Computes which calibrated surface on `output_id` contains normalised projector coordinate
/// `norm_xy` and returns `(surface_id, [u, v])` in that surface's local `0..=1` coordinates.
/// Architectural surfaces are tested by descending `z`, falling back to backdrop surfaces only
/// if no foreground surface hits.
#[must_use]
pub fn hit_surface_uv(
    project: &Project,
    output_id: &str,
    norm_xy: Vec2,
) -> Option<(String, [f32; 2])> {
    let kit = build_stage_kit(project);
    let backdrop_ids: std::collections::HashSet<&str> = kit
        .surfaces
        .iter()
        .filter(|s| s.is_backdrop)
        .map(|s| s.id.as_str())
        .collect();
    let mut candidates: Vec<&Surface> = project
        .surfaces
        .iter()
        .filter(|s| s.output == output_id && s.visible && s.opacity > 0.0)
        .collect();
    candidates.sort_by_key(|s| {
        (
            std::cmp::Reverse(!backdrop_ids.contains(s.id.as_str())),
            std::cmp::Reverse(s.z),
        )
    });

    for s in candidates {
        match &s.warp {
            WarpKind::Quad(q) => {
                if let Ok(h) = q.homography() {
                    if let Some(uv) = h.inverse_matrix().apply(norm_xy) {
                        if (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y) {
                            return Some((s.id.clone(), [uv.x as f32, uv.y as f32]));
                        }
                    }
                }
            }
            WarpKind::Bezier(b) => {
                let c = [
                    b.evaluate(0.0, 0.0),
                    b.evaluate(1.0, 0.0),
                    b.evaluate(1.0, 1.0),
                    b.evaluate(0.0, 1.0),
                ];
                let min_x = c.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
                let max_x = c.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
                let min_y = c.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
                let max_y = c.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
                let w = (max_x - min_x).max(1e-6);
                let h = (max_y - min_y).max(1e-6);
                let u = (norm_xy.x - min_x) / w;
                let v = (norm_xy.y - min_y) / h;
                if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                    return Some((s.id.clone(), [u as f32, v as f32]));
                }
            }
        }
    }
    None
}

/// Deterministic FNV-1a layout fingerprint of `kit` so live auto-sync re-exports only when
/// canvas size, Spout/OSC settings, or calibrated surface geometry actually change.
#[must_use]
pub fn stage_layout_fingerprint(kit: &StageKit) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET;
    let mix_bytes = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(PRIME);
        }
    };
    mix_bytes(&mut hash, &kit.canvas_width.to_le_bytes());
    mix_bytes(&mut hash, &kit.canvas_height.to_le_bytes());
    mix_bytes(&mut hash, kit.spout_sender.as_bytes());
    mix_bytes(&mut hash, &kit.osc_port.to_le_bytes());
    mix_bytes(&mut hash, &(kit.surfaces.len() as u64).to_le_bytes());
    for s in &kit.surfaces {
        mix_bytes(&mut hash, s.id.as_bytes());
        mix_bytes(&mut hash, s.output_id.as_bytes());
        mix_bytes(&mut hash, s.role.as_bytes());
        mix_bytes(&mut hash, &[u8::from(s.is_backdrop)]);
        mix_bytes(&mut hash, &s.z.to_le_bytes());
        for c in s.corners_flat {
            mix_bytes(&mut hash, &c.to_bits().to_le_bytes());
        }
    }
    hash
}

/// Samples border pixels and resolution of an incoming RGBA8 game frame for live alignment and
/// edge-bleed warnings (`O(1)` per frame, bounded to <= 260 pixel lookups).
#[must_use]
pub fn analyze_game_frame(
    width: u32,
    height: u32,
    rgba: &[u8],
    expected: (u32, u32),
    fps: f32,
) -> FrameDiagnostics {
    let mut non_black = 0u32;
    let mut total = 0u32;
    if width > 0 && height > 0 && rgba.len() >= (width as usize * height as usize * 4) {
        let step_x = (width / 64).max(1);
        let step_y = (height / 64).max(1);
        let mut check = |x: u32, y: u32| {
            let idx = ((y * width + x) * 4) as usize;
            if let Some(px) = rgba.get(idx..idx + 3) {
                total += 1;
                if px[0].max(px[1]).max(px[2]) > 12 {
                    non_black += 1;
                }
            }
        };
        for x in (0..width).step_by(step_x as usize) {
            check(x, 0);
            if height > 1 {
                check(x, height - 1);
            }
        }
        for y in (0..height).step_by(step_y as usize) {
            check(0, y);
            if width > 1 {
                check(width - 1, y);
            }
        }
    }
    let non_black_border_pct = if total > 0 {
        (non_black as f32 / total as f32) * 100.0
    } else {
        0.0
    };
    FrameDiagnostics {
        width,
        height,
        expected_width: expected.0,
        expected_height: expected.1,
        resolution_matches: (width, height) == expected,
        non_black_border_pct,
        edge_bleed_warning: non_black_border_pct > 25.0,
        fps,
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

/// Stage pixel origin `(x, y, w, h)` for each active output, plus the overall stage bounds
/// `(min_x, min_y, stage_w, stage_h)`.
///
/// Unused outputs with zero included surfaces do not stretch the stage canvas when at least one
/// included output owns mapped surfaces; multi-projector shows keep all active outputs together.
fn stage_output_rects(project: &Project) -> (HashMap<String, [f64; 4]>, [f64; 4]) {
    let enabled: Vec<&Output> = project.outputs.iter().filter(|o| o.enabled).collect();
    let base_list: Vec<&Output> = if enabled.is_empty() {
        project.outputs.iter().collect()
    } else {
        enabled
    };
    if base_list.is_empty() {
        return (HashMap::new(), [0.0, 0.0, 1920.0, 1080.0]);
    }
    let used_outputs: std::collections::HashSet<&str> = project
        .surfaces
        .iter()
        .filter(|s| {
            project
                .game
                .surface_id
                .as_deref()
                .is_none_or(|only| s.id == only)
        })
        .map(|s| s.output.as_str())
        .collect();
    let with_surfaces: Vec<&Output> = base_list
        .iter()
        .copied()
        .filter(|o| used_outputs.contains(o.id.as_str()))
        .collect();
    let list: Vec<&Output> = if with_surfaces.is_empty() {
        let placed: Vec<&Output> = base_list
            .iter()
            .copied()
            .filter(|o| o.placement.is_some())
            .collect();
        if placed.is_empty() {
            base_list
        } else {
            placed
        }
    } else {
        with_surfaces
    };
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
        let corners_flat = [
            corners[0][0],
            corners[0][1],
            corners[1][0],
            corners[1][1],
            corners[2][0],
            corners[2][1],
            corners[3][0],
            corners[3][1],
        ];
        surfaces.push(StageSurface {
            id: s.id.clone(),
            name: s.id.clone(),
            output_id: s.output.clone(),
            role: infer_surface_role(&s.id).to_string(),
            bounds,
            corners,
            aspect_ratio: rectified_aspect(local, ow, oh),
            is_backdrop: false,
            z: s.z,
            corners_flat,
        });
    }
    mark_backdrop_surfaces(&mut surfaces);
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
        controller_locations: project.game.controller_locations.clone(),
    }
}

/// Marks full-wall / container surfaces (`"room"`, `"backdrop"`, or quads enclosing multiple
/// architectural surfaces) so built-in and Unity games can skip or dim them cleanly.
fn mark_backdrop_surfaces(surfaces: &mut [StageSurface]) {
    if surfaces.len() <= 1 {
        return;
    }
    let centers: Vec<[f32; 2]> = surfaces
        .iter()
        .map(|s| {
            [
                s.bounds[0] + s.bounds[2] * 0.5,
                s.bounds[1] + s.bounds[3] * 0.5,
            ]
        })
        .collect();
    for (i, s) in surfaces.iter_mut().enumerate() {
        let [bx, by, bw, bh] = s.bounds;
        let area = bw * bh;
        let contains_others = centers
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .filter(|&(_, [cx, cy])| *cx >= bx && *cx <= bx + bw && *cy >= by && *cy <= by + bh)
            .count();
        let lower = s.id.to_ascii_lowercase();
        let named_backdrop = matches!(
            lower.as_str(),
            "room" | "backdrop" | "background" | "canvas" | "full"
        );
        s.is_backdrop = (bw >= 0.85 && bh >= 0.85)
            || (contains_others >= 2 && area >= 0.55)
            || (named_backdrop && area >= 0.45);
    }
}

impl Project {
    /// Returns a renderable copy of the project with the live Game Mode Spout feed mapped onto
    /// the stage surfaces (either a single chosen surface or perspective-mapped across every stage
    /// surface using `source_quad`).
    #[must_use]
    pub fn with_game(&self, spout_source_id: &str) -> Self {
        let kit = build_stage_kit(self);
        let clip_backdrops = self.game.clip_to_surfaces
            && self.game.surface_id.is_none()
            && kit.surfaces.iter().any(|s| !s.is_backdrop);
        let stage_by_id: HashMap<&str, &StageSurface> =
            kit.surfaces.iter().map(|s| (s.id.as_str(), s)).collect();
        let surfaces = self
            .surfaces
            .iter()
            .filter_map(|s| {
                let stage_surface = stage_by_id.get(s.id.as_str())?;
                if clip_backdrops && stage_surface.is_backdrop {
                    return None;
                }
                let source_quad = if self.game.surface_id.is_some() {
                    None
                } else {
                    Some(
                        stage_surface
                            .corners
                            .map(|[x, y]| Vec2::new(f64::from(x), f64::from(y))),
                    )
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

fn template_dimensions(kit: &StageKit) -> (u32, u32) {
    let target_w = kit.canvas_width.clamp(640, 1920);
    let aspect = f64::from(kit.canvas_height.max(1)) / f64::from(kit.canvas_width.max(1));
    let target_h = ((f64::from(target_w) * aspect).round() as u32).clamp(360, 1280);
    (target_w, target_h)
}

fn role_color(role: &str, is_backdrop: bool) -> [u8; 4] {
    if is_backdrop {
        return [100, 116, 139, 170];
    }
    match role {
        "portal" => [56, 189, 248, 255],
        "door" => [250, 204, 21, 255],
        _ => [232, 111, 44, 255],
    }
}

fn bilerp_pts(pts: [(f32, f32); 4], u: f32, v: f32) -> (f32, f32) {
    let top_x = pts[0].0 + (pts[1].0 - pts[0].0) * u;
    let top_y = pts[0].1 + (pts[1].1 - pts[0].1) * u;
    let bot_x = pts[3].0 + (pts[2].0 - pts[3].0) * u;
    let bot_y = pts[3].1 + (pts[2].1 - pts[3].1) * u;
    (top_x + (bot_x - top_x) * v, top_y + (bot_y - top_y) * v)
}

/// Renders a dark blueprint preview image (`width`, `height`, RGBA8 bytes) of `kit` so game
/// developers can import `stage_template.png` as a level-design overlay with perspective grids,
/// role colours, and 8% safe margins.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn render_stage_template_rgba(kit: &StageKit) -> (u32, u32, Vec<u8>) {
    let (target_w, target_h) = template_dimensions(kit);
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
    let text_col = [236, 240, 245, 255];
    for s in &kit.surfaces {
        let pts = s.corners.map(|c| (c[0] * wf, c[1] * hf));
        let stroke = role_color(&s.role, s.is_backdrop);
        if s.is_backdrop {
            for i in 0..4 {
                draw_line(
                    &mut buf,
                    target_w,
                    target_h,
                    pts[i],
                    pts[(i + 1) % 4],
                    stroke,
                );
            }
            continue;
        }
        let fill = [stroke[0], stroke[1], stroke[2], 40];
        fill_quad(&mut buf, target_w, target_h, pts, fill);
        let sub_grid = [stroke[0], stroke[1], stroke[2], 75];
        for t in [1.0 / 3.0, 2.0 / 3.0] {
            draw_line(
                &mut buf,
                target_w,
                target_h,
                bilerp_pts(pts, t, 0.0),
                bilerp_pts(pts, t, 1.0),
                sub_grid,
            );
            draw_line(
                &mut buf,
                target_w,
                target_h,
                bilerp_pts(pts, 0.0, t),
                bilerp_pts(pts, 1.0, t),
                sub_grid,
            );
        }
        let safe = [
            bilerp_pts(pts, 0.08, 0.08),
            bilerp_pts(pts, 0.92, 0.08),
            bilerp_pts(pts, 0.92, 0.92),
            bilerp_pts(pts, 0.08, 0.92),
        ];
        let safe_col = [stroke[0], stroke[1], stroke[2], 120];
        for i in 0..4 {
            draw_line(
                &mut buf,
                target_w,
                target_h,
                safe[i],
                safe[(i + 1) % 4],
                safe_col,
            );
            let a = pts[i];
            let b = pts[(i + 1) % 4];
            draw_line(&mut buf, target_w, target_h, a, b, stroke);
            draw_line(
                &mut buf,
                target_w,
                target_h,
                (a.0 + 1.0, a.1),
                (b.0 + 1.0, b.1),
                stroke,
            );
            draw_dot(&mut buf, target_w, target_h, a.0, a.1, 4, stroke);
        }
        let cx = ((s.bounds[0] + s.bounds[2] * 0.5) * wf) as i32;
        let cy = ((s.bounds[1] + s.bounds[3] * 0.5) * hf) as i32;
        let label = format!("{} [{}] ({:.2}:1)", s.id, s.role, s.aspect_ratio);
        draw_text_centered(&mut buf, target_w, target_h, cx, cy, &label, text_col);
    }
    (target_w, target_h, buf)
}

/// Renders a hard black-and-white stencil mask (`stage_mask.png`) over pure `#000000` black where
/// every non-backdrop surface quad is solid white `[255, 255, 255, 255]` so game cameras, shaders,
/// and compositors can clip strictly inside calibrated surfaces.
#[must_use]
pub fn render_stage_mask_rgba(kit: &StageKit) -> (u32, u32, Vec<u8>) {
    let (target_w, target_h) = template_dimensions(kit);
    let mut buf = vec![0u8; (target_w * target_h * 4) as usize];
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&[0, 0, 0, 255]);
    }
    let wf = target_w as f32;
    let hf = target_h as f32;
    let any_architectural = kit.surfaces.iter().any(|s| !s.is_backdrop);
    for s in &kit.surfaces {
        if any_architectural && s.is_backdrop {
            continue;
        }
        let pts = s.corners.map(|c| (c[0] * wf, c[1] * hf));
        fill_quad(&mut buf, target_w, target_h, pts, [255, 255, 255, 255]);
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
        '[' => [0b011, 0b010, 0b010, 0b010, 0b011],
        ']' => [0b110, 0b010, 0b010, 0b010, 0b110],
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
    fn stage_template_renders_valid_rgba_buffer() {
        let kit = build_stage_kit(&demo_project());
        let (w, h, rgba) = render_stage_template_rgba(&kit);
        assert!(w >= 640 && h >= 360);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        // Should contain at least one Signal-orange outline pixel.
        assert!(rgba
            .chunks_exact(4)
            .any(|px| px[0] > 200 && px[1] > 80 && px[2] < 80));

        let (mw, mh, mask) = render_stage_mask_rgba(&kit);
        assert_eq!((mw, mh), (w, h));
        assert!(mask.chunks_exact(4).any(|px| px == [255, 255, 255, 255]));
        assert!(mask.chunks_exact(4).any(|px| px == [0, 0, 0, 255]));
    }

    #[test]
    fn unused_unplaced_output_does_not_stretch_stage_and_clip_drops_backdrop() {
        let text = include_str!("../../../examples/atelier-room-game.lumap.toml");
        let mut p = Project::from_toml(text).unwrap();
        // Add an extra enabled, unplaced projector with zero surfaces (mirrors live lab show).
        p.outputs.push(Output {
            id: "output".into(),
            width: 1920,
            height: 1080,
            enabled: true,
            blend: crate::blend::EdgeBlend::none(),
            color: crate::project::ColorAdjust::default(),
            placement: None,
            overlay: None,
            scan: None,
        });
        let kit = build_stage_kit(&p);
        assert_eq!(kit.canvas_width, 1920);
        assert_eq!(kit.canvas_height, 1080);

        let room = kit.surfaces.iter().find(|s| s.id == "room").unwrap();
        assert!(room.is_backdrop);
        assert!(room.bounds[2] > 0.99 && room.bounds[3] > 0.99);
        let door = kit.surfaces.iter().find(|s| s.id == "status_door").unwrap();
        assert!(!door.is_backdrop);
        assert_eq!(door.corners_flat[0], door.corners[0][0]);
        assert_eq!(door.corners_flat[5], door.corners[2][1]);

        let unclipped = p.with_game(GAME_SOURCE_ID);
        assert!(unclipped.surfaces.iter().any(|s| s.id == "room"));

        p.game.clip_to_surfaces = true;
        let clipped = p.with_game(GAME_SOURCE_ID);
        assert!(!clipped.surfaces.iter().any(|s| s.id == "room"));
        assert!(clipped.surfaces.iter().any(|s| s.id == "status_door"));
    }

    #[test]
    fn hit_surface_uv_prioritizes_foreground_architectural_quads() {
        let text = include_str!("../../../examples/atelier-room-game.lumap.toml");
        let p = Project::from_toml(text).unwrap();
        let door = p.surface("status_door").unwrap();
        let center = match &door.warp {
            WarpKind::Quad(q) => q.centroid(),
            WarpKind::Bezier(_) => panic!(),
        };
        let (sid, uv) = hit_surface_uv(&p, "wall", center).unwrap();
        assert_eq!(sid, "status_door");
        assert!((uv[0] - 0.5).abs() < 0.05 && (uv[1] - 0.5).abs() < 0.05);

        // Outside foreground quads on the open wall falls back to "room" backdrop.
        let (fallback, _) = hit_surface_uv(&p, "wall", Vec2::new(0.5, 0.92)).unwrap();
        assert_eq!(fallback, "room");
    }

    #[test]
    fn stage_layout_fingerprint_and_frame_diagnostics_work() {
        let text = include_str!("../../../examples/atelier-room-game.lumap.toml");
        let mut p = Project::from_toml(text).unwrap();
        let kit_a = build_stage_kit(&p);
        let fp_a = stage_layout_fingerprint(&kit_a);
        assert_eq!(fp_a, stage_layout_fingerprint(&kit_a));

        if let Some(s) = p.surface_mut("pulse_wall") {
            if let WarpKind::Quad(ref mut q) = s.warp {
                q.corners[0].x += 0.02;
            }
        }
        let fp_b = stage_layout_fingerprint(&build_stage_kit(&p));
        assert_ne!(fp_a, fp_b);

        let black = vec![0u8; 64 * 64 * 4];
        let ok_diag = analyze_game_frame(64, 64, &black, (64, 64), 60.0);
        assert!(ok_diag.resolution_matches);
        assert!(!ok_diag.edge_bleed_warning);

        let skybox = vec![90u8; 64 * 64 * 4];
        let bad_diag = analyze_game_frame(64, 64, &skybox, (1920, 1080), 59.5);
        assert!(!bad_diag.resolution_matches);
        assert!(bad_diag.edge_bleed_warning);
    }
}
