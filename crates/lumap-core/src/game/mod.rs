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
    assign_roles, bind_role, day_cycle_rgb, resolve_lamp, AmbientLampMode, ControllerLocation,
    ControllerRole, HapticClip, HapticKey, LampEffect, LampEval, LampMode, LightbarConfig,
    RoleBinding, RoleLookup, RumblePulse, DEFAULT_DEADZONE_PERCENT, MAX_DEADZONE_PERCENT,
    MAX_RATE_HZ, MAX_RUMBLE_MS,
};
pub use crate::light_bridge::{
    bridge_anchors, eval_light_bridge, BridgePhase, BridgeReadiness, LightBridgeState,
};
use crate::params::ParamValue;
use crate::project::{Crop, Fit, Issue, Output, Project, Surface};
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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
    /// Where the controller stands in the room while no lamp is chosen and one controller does
    /// everything. Read it through [`GameConfig::place_of`] or [`GameConfig::first_place`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_location: Option<ControllerLocation>,
    /// Each controller's chosen role, by its stable id (see [`crate::haptics::assign_roles`]).
    /// Controllers with none take the free player seats in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controller_roles: Vec<RoleBinding>,
    /// What each controller that is (or was) a lamp keeps: its place, colour and buzz.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lamps: Vec<LampPad>,
    /// The role a game gives each surface, by surface id, where the show chose one; the others
    /// take the role their name suggests ([`infer_surface_role`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub surface_roles: BTreeMap<String, String>,
    /// How hard the built-in game plays (`/game/difficulty`); Chill unless the show chose.
    #[serde(default, skip_serializing_if = "crate::arcade::Difficulty::is_default")]
    pub difficulty: crate::arcade::Difficulty,
    /// Tilting the controller sideways steers the game (`/game/tilt`; pads with motion only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tilt_steer: bool,
    /// Haptic clips shaped in the clip studio and saved with the show ([`SavedClip`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub haptic_clips: Vec<SavedClip>,
    /// The games somebody made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<crate::arcade::OwnGame>,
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
            controller_roles: Vec::new(),
            lamps: Vec::new(),
            surface_roles: BTreeMap::new(),
            difficulty: crate::arcade::Difficulty::default(),
            tilt_steer: false,
            haptic_clips: Vec::new(),
            own: Vec::new(),
        }
    }
}

impl GameConfig {
    /// True when no Game Mode settings differ from defaults; omitted from `.lumap.toml`.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The role a game gives the surface `id`: the one the show chose, else the one its name
    /// suggests.
    #[must_use]
    pub fn surface_role(&self, id: &str) -> String {
        self.surface_roles
            .get(id)
            .filter(|r| !r.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| infer_surface_role(id).to_string())
    }

    /// Gives the surface `id` the role `role`; `None` (or the role its name suggests anyway)
    /// goes back to the suggested one.
    pub fn set_surface_role(&mut self, id: &str, role: Option<&str>) {
        match role.map(str::trim).filter(|r| !r.is_empty()) {
            Some(r) if r != infer_surface_role(id) => {
                self.surface_roles
                    .insert(id.to_string(), r.to_ascii_lowercase());
            }
            _ => {
                self.surface_roles.remove(id);
            }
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
            ["tilt"] => Some(ParamValue::Bool(self.tilt_steer)),
            ["spout_sender"] => Some(ParamValue::Text(self.spout_sender.clone())),
            ["osc_port"] => Some(ParamValue::Number(f64::from(self.osc_port))),
            ["difficulty"] => Some(ParamValue::Text(self.difficulty.name().to_string())),
            ["lamp", number, rest @ ..] => self.lamp_param(number, rest),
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
            ["tilt"] => Some(value.as_bool().map(|v| self.tilt_steer = v).is_some()),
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
            ["difficulty"] => {
                let d = match value {
                    ParamValue::Text(t) => crate::arcade::Difficulty::parse(t),
                    other => other
                        .as_f64()
                        .and_then(crate::arcade::Difficulty::from_number),
                };
                Some(d.map(|d| self.difficulty = d).is_some())
            }
            ["lamp", number, rest @ ..] => self.lamp_apply(number, rest, value),
            _ => None,
        }
    }
}

/// Exported room layout (`stage.json`) consumed by Unity and other game engines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageKit {
    /// Format version ([`STAGE_KIT_VERSION`]; files from older lumaps say `1`).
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
    /// The same location, flat and always present, for readers like Unity's `JsonUtility`.
    #[serde(default)]
    pub controller: StageController,
    /// Every controller that stands in the room as a lamp; `controller` is the first located.
    #[serde(default)]
    pub lamps: Vec<StageLamp>,
    /// What the room scan found: ledges, lips, corners, clutter to keep dark.
    #[serde(default)]
    pub room_features: Vec<StageFeature>,
    /// Where on the wall text and characters stay readable, when the companion has mapped it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_map: Option<StageSafeMap>,
    /// Where each projector's picture lies on the stage, `[x, y, width, height]` in `0..=1`.
    /// Empty when the game has one surface to itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projectors: Vec<[f32; 4]>,
    /// Precomputed adaptive room layout graph, clear bounds, neighbor topology, and zones.
    #[serde(default)]
    pub layout_profile: StageLayoutProfile,
    /// Room speaker topology, calibrated surface panning matrix, and pointer audio parameters.
    #[serde(default)]
    pub spatial_audio: StageSpatialAudio,
    /// Pixel dimensions `[width, height]` of `depth.png` when exported with the kit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_size: Option<[u32; 2]>,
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
    /// Semantic role (`"wall"`, `"floor"`, `"door"`, etc.): the one the show chose, else the
    /// one the surface's name suggests.
    pub role: String,
    /// True when `role` is only what the surface's name suggests.
    #[serde(default)]
    pub role_auto: bool,
    /// Axis-aligned `[x, y, width, height]` in normalised `0..=1` stage coordinates (top-left origin).
    pub bounds: [f32; 4],
    /// Four corners `[top-left, top-right, bottom-right, bottom-left]` in normalised `0..=1` stage coordinates.
    pub corners: [[f32; 2]; 4],
    /// `corners` as `x0, y0, x1, y1, x2, y2, x3, y3`, for readers without nested arrays.
    #[serde(default)]
    pub corners_flat: [f32; 8],
    /// The surface's masks on the stage canvas.
    #[serde(default)]
    pub masks: Vec<StageMask>,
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
pub(crate) fn surface_corners(surface: &Surface) -> [Vec2; 4] {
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

/// Where across the game's picture, 0 to 1, the output-local point `norm_xy` on `output_id`
/// is: what a pointer on the editor's canvas steers the built-in game's paddle to.
///
/// With the game laid over the stage it is the point's place along the stage. With the game
/// given one surface to itself ([`Project::game_surface`]) the picture is that surface corner
/// to corner, so the point is taken back through the surface's own perspective; a point on
/// another projector, or one the surface's shape cannot place, steers nothing (`None`).
#[must_use]
pub fn game_picture_x(project: &Project, output_id: &str, norm_xy: [f64; 2]) -> Option<f32> {
    game_picture_point(project, output_id, norm_xy).map(|p| p[0])
}

/// Where in the game's picture, `[across, down]` each 0 to 1, the output-local point `norm_xy`
/// on `output_id` is: [`game_picture_x`] with the height too, for games whose cursor goes
/// anywhere on the wall.
#[must_use]
pub fn game_picture_point(
    project: &Project,
    output_id: &str,
    norm_xy: [f64; 2],
) -> Option<[f32; 2]> {
    if !(norm_xy[0].is_finite() && norm_xy[1].is_finite()) {
        return None;
    }
    let Some(only) = project.game_surface().and_then(|id| project.surface(id)) else {
        let [x, y] = stage_point_for_output(project, output_id, norm_xy);
        return Some([x as f32, y as f32]);
    };
    if only.output != output_id {
        return None;
    }
    let quad = crate::geom::Homography::unit_square_to(surface_corners(only)).ok()?;
    let local = quad.unmap(Vec2::new(norm_xy[0], norm_xy[1]))?;
    (local.x.is_finite() && local.y.is_finite()).then(|| {
        [
            local.x.clamp(0.0, 1.0) as f32,
            local.y.clamp(0.0, 1.0) as f32,
        ]
    })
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
    let only = project.game_surface();
    for s in &project.surfaces {
        if only.is_some_and(|id| id != s.id) {
            continue;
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
        let bounds = if only.is_some() {
            [0.0, 0.0, 1.0, 1.0]
        } else {
            [x0, y0, (x1 - x0).max(0.001), (y1 - y0).max(0.001)]
        };
        let corners = if only.is_some() {
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
        } else {
            stage_pts
        };
        surfaces.push(StageSurface {
            id: s.id.clone(),
            name: s.id.clone(),
            output_id: s.output.clone(),
            role: project.game.surface_role(&s.id),
            role_auto: !project.game.surface_roles.contains_key(&s.id),
            bounds,
            corners,
            corners_flat: flatten_corners(&corners),
            masks: stage_masks(project, s, only.is_some()),
            aspect_ratio: rectified_aspect(local, ow, oh),
        });
    }
    let mut projectors: Vec<[f32; 4]> = Vec::new();
    if only.is_none() {
        let on_stage = |&[x, y, w, h]: &[f64; 4]| {
            let [x, w] = [x - min_x, w].map(|v| (v / stage_w) as f32);
            let [y, h] = [y - min_y, h].map(|v| (v / stage_h) as f32);
            [x, y, w, h]
        };
        projectors.extend(out_rects.values().map(on_stage));
        projectors.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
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
    let mut kit = StageKit {
        version: STAGE_KIT_VERSION,
        project_name,
        canvas_width,
        canvas_height,
        color_space: "sRGB".to_string(),
        spout_sender,
        osc_port: project.game.osc_port,
        surfaces,
        controller_location: project.game.first_place().cloned(),
        controller: StageController::of(project.game.first_place()),
        lamps: project.game.stage_lamps(),
        room_features: Vec::new(),
        safe_map: None,
        projectors,
        layout_profile: StageLayoutProfile::default(),
        spatial_audio: StageSpatialAudio::default(),
        depth_size: None,
    };
    kit.layout_profile = build_layout_profile(&kit, Some(project));
    apply_spatial_audio(
        &mut kit,
        &crate::room_sound::active_room_layout(),
        pointer_audio_from_project(project),
    );
    kit
}

impl Project {
    /// The one surface the game is played on, when it is given one that can show it: the
    /// configured `game.surface_id` if that surface exists and sits on a projector of the
    /// stage. A name left over from a deleted or renamed surface, or one on a projector that
    /// is switched off, falls back to the whole stage (as validation says it does) instead of
    /// a game drawn on nothing.
    #[must_use]
    pub fn game_surface(&self) -> Option<&str> {
        let id = self.game.surface_id.as_deref()?;
        let surface = self.surface(id)?;
        stage_output_rects(self)
            .0
            .contains_key(&surface.output)
            .then_some(id)
    }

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
                let source_quad = if self.game_surface().is_some() {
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
                    // A game is laid out for the whole of each surface.
                    fit: Fit::default(),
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
    /// visible even when a room only maps small architectural objects. The backdrop shows the
    /// game unwarped, so it is cut away (a hole mask) wherever a mapped surface of that
    /// projector shows the game warped: the two never show through or beside each other.
    #[must_use]
    pub fn with_builtin_game(&self, source_id: &str) -> Self {
        let mut proj = self.with_game(source_id);
        if self.game_surface().is_some() {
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
                fit: Fit::default(),
                warp: WarpKind::default(),
                masks: backdrop::holes(&proj.surfaces, &o.id),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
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

mod backdrop;
mod clips;
pub use clips::{clean_clip_name, SavedClip, MAX_CLIP_NAME, MAX_SAVED_CLIPS};
mod fixtures;
pub use fixtures::{
    bundled_room_fixture_json, bundled_room_fixtures, godot_adaptive_stage_helper,
    godot_spatial_audio_helper, l_corner_desk_fixture, single_wall_bedroom_fixture,
    unity_adaptive_stage_helper, unity_spatial_audio_helper, unreal_adaptive_stage_helper,
    wall_door_and_shelf_fixture, wide_dual_projector_fixture,
};
mod lamps;
pub use lamps::{LampPad, StageLamp};
mod layout;
pub use layout::{
    adapt_game_viewports, build_layout_profile, compute_playable_bounds, find_by_role_or_fallback,
    generate_ledge_colliders, get_best_hud_position, get_primary_surface,
    get_surfaces_left_to_right, recompute_layout_profile, AdaptedViewport,
    AdaptiveSurfaceDescriptor, LedgeCollider, StageLayout, StageLayoutProfile, StageZoneDescriptor,
    SurfaceNeighbor,
};
mod spatial_audio;
pub use spatial_audio::{
    apply_spatial_audio, audio_mix_osc_args, bands_3_from_16, build_live_audio_features,
    build_stage_spatial_audio, cue_to_arcade_sfx, layout_from_stage_audio, parse_sound_place_spec,
    pointer_audio_from_project, pointer_audio_osc_payload, resolve_emitter_pos, resolve_sfx_at,
    resolve_sound_place, resolve_sound_place_packet, shares_to_5_1, stage_audio_emitter_pos_osc,
    stage_audio_sfx_at_osc, stage_layout_osc_args, LiveAudioFeatures, PointerAudioParams,
    SpatialEmitterMix, SpatialSfxMix, SpeakerChannelMode, StageSpatialAudio, StageSpeaker,
    SurfacePanEntry,
};
mod stage_v2;
mod template;
pub use stage_v2::{
    cell_name, flatten_corners, stage_feature, stage_masks, StageController, StageFeature,
    StageMask, StageSafeMap, StageSafeSpot, STAGE_KIT_VERSION, SURFACE_ROLES,
};
pub use template::render_stage_template_rgba;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_adaptive_audio;
#[cfg(test)]
mod tests_v2;
