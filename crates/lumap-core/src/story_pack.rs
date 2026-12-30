//! Room-Adaptive Story Packs (`story.json`): semantic surface roles, manifest validation,
//! and a pure deterministic solver that maps a pack's visual layers onto any scanned room.
//!
//! Zero `SCHEMA_VERSION` bumps, no filesystem or network I/O, and strict path safety so a
//! pack downloaded from someone else can reference only relative media files inside its own
//! folder.

use crate::geom::Vec2;
use crate::project::Surface;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Current `story.json` manifest format number.
pub const STORY_FORMAT_VERSION: u32 = 1;

/// Blocked script, executable, or markup extensions refused inside a Story Pack.
const BLOCKED_EXTENSIONS: [&str; 10] = [
    ".js", ".mjs", ".cjs", ".sh", ".bat", ".cmd", ".ps1", ".exe", ".py", ".wasm",
];

/// Semantic creator role for a surface in a Room-Adaptive Story Pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoryRole {
    /// Primary large flat canvas for heroes, characters, and main visuals.
    HeroWall,
    /// Recessed doorway, hallway, or deep frame for 3D depth portals.
    Portal,
    /// Upper inset panel of a door or vertical frame.
    DoorUpper,
    /// Lower inset panel of a door or vertical frame.
    DoorLower,
    /// Horizontal shelf, desk, or counter edge for grounded characters and particles.
    Ledge,
    /// Wide narrow lintel, transom, or upper strip for tickers and titles.
    Header,
    /// Companion side wall or pillar.
    SideWall,
    /// Small highlight zone such as a lamp shade, switch, or accent prop.
    Accent,
    /// Whole-projector ambient wash or border chase.
    WholeRoom,
}

impl StoryRole {
    /// All standard roles in default assignment priority order.
    pub const ALL: [Self; 9] = [
        Self::HeroWall,
        Self::Portal,
        Self::DoorUpper,
        Self::DoorLower,
        Self::Ledge,
        Self::Header,
        Self::SideWall,
        Self::Accent,
        Self::WholeRoom,
    ];

    /// Stable `snake_case` identifier used in `story.json`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HeroWall => "hero_wall",
            Self::Portal => "portal",
            Self::DoorUpper => "door_upper",
            Self::DoorLower => "door_lower",
            Self::Ledge => "ledge",
            Self::Header => "header",
            Self::SideWall => "side_wall",
            Self::Accent => "accent",
            Self::WholeRoom => "whole_room",
        }
    }

    /// Plain-English label shown in the "How this fits your room" preview.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HeroWall => "Main wall",
            Self::Portal => "Doorway",
            Self::DoorUpper => "Upper door panel",
            Self::DoorLower => "Lower door panel",
            Self::Ledge => "Shelf or ledge",
            Self::Header => "Top strip",
            Self::SideWall => "Side wall",
            Self::Accent => "Accent or lamp",
            Self::WholeRoom => "Whole room",
        }
    }

    /// Infers a [`StoryRole`] from a surface identifier without changing
    /// [`crate::game::infer_surface_role`].
    #[must_use]
    pub fn infer_from_surface_id(id: &str) -> Self {
        let lower = id.to_ascii_lowercase();
        if lower.contains("whole") || lower.contains("ambient") {
            return Self::WholeRoom;
        }
        if lower.contains("door") && lower.contains("upper") {
            return Self::DoorUpper;
        }
        if lower.contains("door") && lower.contains("lower") {
            return Self::DoorLower;
        }
        if lower.contains("header") || lower.contains("arch") || lower.contains("lintel") {
            return Self::Header;
        }
        if lower.contains("ledge") || lower.contains("shelf") {
            return Self::Ledge;
        }
        if lower.contains("side") {
            return Self::SideWall;
        }
        if lower.contains("lamp") || lower.contains("accent") || lower.contains("shade") {
            return Self::Accent;
        }
        match crate::game::infer_surface_role(id) {
            "portal" | "door" => Self::Portal,
            "table" => Self::Ledge,
            "pillar" => Self::SideWall,
            _ => Self::HeroWall,
        }
    }
}

/// How media for a Story Pack layer fits inside its target surface rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoryFit {
    /// Scales to fill the surface, cropping overflow evenly.
    #[default]
    Cover,
    /// Scales so the entire media stays visible (safe for faces and words).
    Contain,
    /// Keeps the bottom edge pinned to the surface bottom (for ledge walkers).
    AnchorBottom,
    /// Keeps the top edge pinned to the surface top (for hanging graphics and headers).
    AnchorTop,
    /// Repeats smoothly across the surface.
    Tile,
}

/// Normalized `[x, y, w, h]` safe inset protecting faces and text from cropping.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SafeRect {
    /// Left offset in `0..=1`.
    pub x: f64,
    /// Top offset in `0..=1`.
    pub y: f64,
    /// Width in `0..=1`.
    pub w: f64,
    /// Height in `0..=1`.
    pub h: f64,
}

impl Default for SafeRect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }
}

impl SafeRect {
    /// True when finite, non-empty, and completely within `[0, 1] x [0, 1]`.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.x >= 0.0
            && self.y >= 0.0
            && self.w > 0.0
            && self.h > 0.0
            && self.x + self.w <= 1.0 + 1e-6
            && self.y + self.h <= 1.0 + 1e-6
    }
}

/// Optional song or cue timing metadata attached to a layer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryTiming {
    /// Optional cue id to trigger this layer on.
    pub cue: Option<String>,
    /// Sync animation or cut points to detected beats.
    pub beat_sync: bool,
    /// Optional song section name (for example `"chorus"` or `"intro"`).
    pub section: Option<String>,
    /// Optional lyric trigger phrase.
    pub lyric_trigger: Option<String>,
}

/// One portable layer declared inside `story.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryLayer {
    /// Unique identifier within the pack.
    pub id: String,
    /// Plain-English display name shown in "How this fits your room".
    pub name: String,
    /// Preferred semantic role.
    pub target_role: StoryRole,
    /// Ordered alternative roles when `target_role` is unavailable.
    #[serde(default)]
    pub fallback_roles: Vec<StoryRole>,
    /// Aspect-fitting rule.
    #[serde(default)]
    pub fit: StoryFit,
    /// Safe area that must remain visible without cropping.
    #[serde(default)]
    pub safe_rect: SafeRect,
    /// Relative path to media inside the pack folder (never absolute, URL, or script).
    pub media: String,
    /// When true, the solver never drops this layer silently in minimal rooms.
    #[serde(default)]
    pub required: bool,
    /// Optional timing metadata.
    #[serde(default)]
    pub timing: Option<StoryTiming>,
}

/// Portable `story.json` manifest describing a Room-Adaptive Story Pack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryPack {
    /// Manifest format version ([`STORY_FORMAT_VERSION`]).
    #[serde(default = "default_version")]
    pub format_version: u32,
    /// Stable pack slug.
    pub id: String,
    /// Human-readable pack title.
    pub title: String,
    /// Creator credit.
    #[serde(default)]
    pub author: String,
    /// Optional minimum lumap version string (for example `"0.16.1"`).
    #[serde(default)]
    pub min_lumap_version: Option<String>,
    /// Visual layers in draw order.
    pub layers: Vec<StoryLayer>,
}

fn default_version() -> u32 {
    STORY_FORMAT_VERSION
}

impl StoryPack {
    /// Parses a `story.json` manifest from JSON text.
    ///
    /// # Errors
    ///
    /// Returns a readable error string if the JSON is malformed.
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("lumap cannot read this pack: {e}"))
    }

    /// Serializes this pack to formatted JSON text.
    ///
    /// # Errors
    ///
    /// Returns a serde error if serialization fails.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Validates pack metadata, unique ids, safe rectangles, and strict relative media paths.
    ///
    /// # Errors
    ///
    /// Returns all validation failures found.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.format_version == 0 || self.format_version > STORY_FORMAT_VERSION {
            errors.push(format!(
                "This pack uses format {} (supported up to {}).",
                self.format_version, STORY_FORMAT_VERSION
            ));
        }
        if self.id.trim().is_empty() {
            errors.push("Pack id cannot be empty.".into());
        }
        if self.title.trim().is_empty() {
            errors.push("Pack title cannot be empty.".into());
        }
        if self.layers.is_empty() {
            errors.push("Pack must declare at least one layer.".into());
        }
        let mut seen = HashSet::new();
        for layer in &self.layers {
            if layer.id.trim().is_empty() {
                errors.push("A layer id cannot be empty.".into());
            } else if !seen.insert(layer.id.as_str()) {
                errors.push(format!("Duplicate layer id '{}'.", layer.id));
            }
            if layer.name.trim().is_empty() {
                errors.push(format!("Layer '{}' needs a display name.", layer.id));
            }
            if !layer.safe_rect.is_valid() {
                errors.push(format!("Layer '{}' has an invalid safe_rect.", layer.id));
            }
            if let Some(reason) = check_media_path(&layer.media) {
                errors.push(format!("Layer '{}' media refused: {reason}", layer.id));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn check_media_path(path: &str) -> Option<&'static str> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Some("media path is empty.");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("data:")
    {
        return Some("web addresses and inline URLs are not allowed inside a pack.");
    }
    if trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || (trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':')
    {
        return Some("media paths must stay relative to the pack folder.");
    }
    if trimmed
        .split(['/', '\\'])
        .any(|seg| seg == ".." || seg.is_empty())
    {
        return Some("media paths cannot escape the pack folder.");
    }
    if BLOCKED_EXTENSIONS.iter().any(|ext| lower.ends_with(ext)) {
        return Some("scripts and executable files are not allowed inside a pack.");
    }
    None
}

/// Summary of one mapped room surface fed into [`assign_roles_to_surfaces`].
#[derive(Debug, Clone, PartialEq)]
pub struct RoomSurfaceInfo {
    /// Surface id in the project.
    pub id: String,
    /// Inferred or explicit semantic role.
    pub role: StoryRole,
    /// Normalized area in `[0, 1]`.
    pub area: f64,
    /// Width divided by height (`> 0`).
    pub aspect: f64,
    /// Normalized bounding box `[x, y, w, h]`.
    pub bounds: [f64; 4],
    /// True when the surface is visible and suitable for hero visuals.
    pub lit: bool,
}

impl RoomSurfaceInfo {
    /// Builds summary info from a project [`Surface`] using its outer quad corners.
    #[must_use]
    pub fn from_project_surface(surface: &Surface) -> Self {
        let corners: [Vec2; 4] = surface.warp.outer_corners();
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for c in corners {
            if c.is_finite() {
                min_x = min_x.min(c.x);
                max_x = max_x.max(c.x);
                min_y = min_y.min(c.y);
                max_y = max_y.max(c.y);
            }
        }
        let w = (max_x - min_x).max(0.01);
        let h = (max_y - min_y).max(0.01);
        Self {
            id: surface.id.clone(),
            role: StoryRole::infer_from_surface_id(&surface.id),
            area: (w * h).clamp(0.0, 1.0),
            aspect: (w / h).clamp(0.05, 20.0),
            bounds: [min_x.clamp(0.0, 1.0), min_y.clamp(0.0, 1.0), w, h],
            lit: surface.visible,
        }
    }
}

/// How a single pack layer was fitted into the room.
#[derive(Debug, Clone, PartialEq)]
pub enum AssignmentStatus {
    /// Matched 1-to-1 with a surface of the exact requested role.
    Exact,
    /// Matched 1-to-1 with one of the layer's fallback roles.
    Fallback(StoryRole),
    /// Shared onto another surface using a safe sub-region band `[x, y, w, h]`.
    Shared {
        /// Surface id shared with another layer.
        on: String,
        /// Sub-region band inside that surface.
        band: [f64; 4],
    },
    /// Optional layer left out because no suitable surface exists.
    Skipped {
        /// Plain-English reason.
        reason: String,
    },
}

/// Resolved placement of one [`StoryLayer`] in a room.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerAssignment {
    /// Layer id.
    pub layer_id: String,
    /// Layer display name.
    pub layer_name: String,
    /// Requested role.
    pub target_role: StoryRole,
    /// Assigned surface id, or `None` when skipped.
    pub assigned_surface: Option<String>,
    /// Fit outcome shown in the preview table.
    pub status: AssignmentStatus,
    /// Effective fit mode (narrow walls switch `Cover` typography/required heroes to `Contain`).
    pub fit: StoryFit,
    /// Layer safe rect.
    pub safe_rect: SafeRect,
    /// Normalized sub-rect within the target surface (`[0, 0, 1, 1]` for full surface).
    pub sub_rect: [f64; 4],
    /// Whether the pack requires this layer.
    pub required: bool,
    /// User-facing placement notes or aspect warnings.
    pub warnings: Vec<String>,
}

/// Complete fit plan produced by [`assign_roles_to_surfaces`].
#[derive(Debug, Clone, PartialEq)]
pub struct StoryPlan {
    /// One assignment per pack layer, preserving pack order.
    pub assignments: Vec<LayerAssignment>,
    /// Pack-level summary warnings (for example empty room or narrow wall).
    pub warnings: Vec<String>,
}

fn sub_band_for_role(role: StoryRole) -> [f64; 4] {
    match role {
        StoryRole::Header => [0.0, 0.0, 1.0, 0.22],
        StoryRole::Ledge => [0.0, 0.72, 1.0, 0.28],
        StoryRole::Portal => [0.22, 0.16, 0.56, 0.68],
        StoryRole::DoorUpper => [0.25, 0.18, 0.50, 0.30],
        StoryRole::DoorLower => [0.25, 0.52, 0.50, 0.30],
        StoryRole::Accent => [0.72, 0.10, 0.24, 0.24],
        StoryRole::SideWall => [0.0, 0.18, 0.30, 0.64],
        StoryRole::HeroWall | StoryRole::WholeRoom => [0.0, 0.0, 1.0, 1.0],
    }
}

fn pick_best_free<'a>(
    surfaces: &'a [RoomSurfaceInfo],
    used: &HashSet<&str>,
    role: StoryRole,
) -> Option<&'a RoomSurfaceInfo> {
    surfaces
        .iter()
        .filter(|s| s.lit && s.role == role && !used.contains(s.id.as_str()))
        .max_by(|a, b| a.area.total_cmp(&b.area))
}

fn aspect_warning(layer: &StoryLayer, surf: &RoomSurfaceInfo) -> (StoryFit, Option<String>) {
    let safe_w = layer.safe_rect.w.max(0.1);
    let too_narrow =
        surf.aspect < 0.75 && matches!(layer.target_role, StoryRole::HeroWall | StoryRole::Header);
    if too_narrow && (layer.required || safe_w > 0.5) {
        let fit = if matches!(layer.fit, StoryFit::Cover) {
            StoryFit::Contain
        } else {
            layer.fit
        };
        return (
            fit,
            Some(format!(
                "Your wall '{}' is narrow for '{}': it will be scaled smaller so nothing is cropped.",
                surf.id, layer.name
            )),
        );
    }
    (layer.fit, None)
}

/// Deterministically fits every layer of `pack` onto `surfaces`.
///
/// Rich rooms bind 1-to-1 by exact or fallback role; minimal rooms share the largest well-lit
/// surface using non-destructive sub-bands so required layers are never dropped silently.
#[must_use]
pub fn assign_roles_to_surfaces(pack: &StoryPack, surfaces: &[RoomSurfaceInfo]) -> StoryPlan {
    let mut warnings = Vec::new();
    let hero_fallback = surfaces
        .iter()
        .filter(|s| s.lit)
        .max_by(|a, b| a.area.total_cmp(&b.area));
    if hero_fallback.is_none() {
        warnings.push("Map a wall first so lumap can place this pack.".into());
    }
    let mut used: HashSet<&str> = HashSet::new();
    let mut assignments = Vec::with_capacity(pack.layers.len());
    for layer in &pack.layers {
        assignments.push(assign_one_layer(
            layer,
            surfaces,
            &mut used,
            hero_fallback,
            &mut warnings,
        ));
    }
    StoryPlan {
        assignments,
        warnings,
    }
}

fn assign_one_layer<'a>(
    layer: &StoryLayer,
    surfaces: &'a [RoomSurfaceInfo],
    used: &mut HashSet<&'a str>,
    hero_fallback: Option<&RoomSurfaceInfo>,
    warnings: &mut Vec<String>,
) -> LayerAssignment {
    let mut layer_warnings = Vec::new();
    if let Some(exact) = pick_best_free(surfaces, used, layer.target_role) {
        used.insert(exact.id.as_str());
        let (fit, warn) = aspect_warning(layer, exact);
        if let Some(w) = warn {
            warnings.push(w.clone());
            layer_warnings.push(w);
        }
        return LayerAssignment {
            layer_id: layer.id.clone(),
            layer_name: layer.name.clone(),
            target_role: layer.target_role,
            assigned_surface: Some(exact.id.clone()),
            status: AssignmentStatus::Exact,
            fit,
            safe_rect: layer.safe_rect,
            sub_rect: [0.0, 0.0, 1.0, 1.0],
            required: layer.required,
            warnings: layer_warnings,
        };
    }
    let fallback_hit = layer
        .fallback_roles
        .iter()
        .find_map(|&r| pick_best_free(surfaces, used, r).map(|s| (r, s)));
    if let Some((role, surf)) = fallback_hit {
        used.insert(surf.id.as_str());
        let (fit, warn) = aspect_warning(layer, surf);
        if let Some(w) = warn {
            warnings.push(w.clone());
            layer_warnings.push(w);
        }
        return LayerAssignment {
            layer_id: layer.id.clone(),
            layer_name: layer.name.clone(),
            target_role: layer.target_role,
            assigned_surface: Some(surf.id.clone()),
            status: AssignmentStatus::Fallback(role),
            fit,
            safe_rect: layer.safe_rect,
            sub_rect: [0.0, 0.0, 1.0, 1.0],
            required: layer.required,
            warnings: layer_warnings,
        };
    }
    if layer.required || layer.target_role == StoryRole::WholeRoom {
        if let Some(shared) = hero_fallback {
            let band = sub_band_for_role(layer.target_role);
            let (fit, warn) = aspect_warning(layer, shared);
            if let Some(w) = warn {
                warnings.push(w.clone());
                layer_warnings.push(w);
            }
            return LayerAssignment {
                layer_id: layer.id.clone(),
                layer_name: layer.name.clone(),
                target_role: layer.target_role,
                assigned_surface: Some(shared.id.clone()),
                status: AssignmentStatus::Shared {
                    on: shared.id.clone(),
                    band,
                },
                fit,
                safe_rect: layer.safe_rect,
                sub_rect: band,
                required: layer.required,
                warnings: layer_warnings,
            };
        }
    }
    LayerAssignment {
        layer_id: layer.id.clone(),
        layer_name: layer.name.clone(),
        target_role: layer.target_role,
        assigned_surface: None,
        status: AssignmentStatus::Skipped {
            reason: format!("No {} here.", layer.target_role.label().to_lowercase()),
        },
        fit: layer.fit,
        safe_rect: layer.safe_rect,
        sub_rect: [0.0, 0.0, 1.0, 1.0],
        required: layer.required,
        warnings: layer_warnings,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn surf(id: &str, role: StoryRole, area: f64, aspect: f64) -> RoomSurfaceInfo {
        RoomSurfaceInfo {
            id: id.into(),
            role,
            area,
            aspect,
            bounds: [0.0, 0.0, 0.5, 0.5],
            lit: true,
        }
    }

    fn sample_pack() -> StoryPack {
        StoryPack {
            format_version: STORY_FORMAT_VERSION,
            id: "neon-bedroom".into(),
            title: "Neon Bedroom".into(),
            author: "lumap".into(),
            min_lumap_version: Some("0.16.1".into()),
            layers: vec![
                StoryLayer {
                    id: "hero".into(),
                    name: "Main picture".into(),
                    target_role: StoryRole::HeroWall,
                    fallback_roles: vec![StoryRole::WholeRoom],
                    fit: StoryFit::Cover,
                    safe_rect: SafeRect {
                        x: 0.1,
                        y: 0.1,
                        w: 0.8,
                        h: 0.8,
                    },
                    media: "media/hero.mp4".into(),
                    required: true,
                    timing: None,
                },
                StoryLayer {
                    id: "portal".into(),
                    name: "Doorway depth".into(),
                    target_role: StoryRole::Portal,
                    fallback_roles: vec![StoryRole::DoorUpper, StoryRole::HeroWall],
                    fit: StoryFit::Contain,
                    safe_rect: SafeRect::default(),
                    media: "media/portal.mp4".into(),
                    required: true,
                    timing: None,
                },
                StoryLayer {
                    id: "ticker".into(),
                    name: "Words".into(),
                    target_role: StoryRole::Header,
                    fallback_roles: vec![],
                    fit: StoryFit::AnchorTop,
                    safe_rect: SafeRect::default(),
                    media: "media/ticker.png".into(),
                    required: true,
                    timing: None,
                },
                StoryLayer {
                    id: "shelf".into(),
                    name: "Along the shelf".into(),
                    target_role: StoryRole::Ledge,
                    fallback_roles: vec![],
                    fit: StoryFit::AnchorBottom,
                    safe_rect: SafeRect::default(),
                    media: "media/walkers.webm".into(),
                    required: false,
                    timing: None,
                },
                StoryLayer {
                    id: "lamp".into(),
                    name: "Lamp glow".into(),
                    target_role: StoryRole::Accent,
                    fallback_roles: vec![],
                    fit: StoryFit::Contain,
                    safe_rect: SafeRect::default(),
                    media: "media/lamp.png".into(),
                    required: false,
                    timing: None,
                },
            ],
        }
    }

    #[test]
    fn json_round_trip_and_path_safety_rules() {
        let pack = sample_pack();
        assert_eq!(pack.validate(), Ok(()));
        let json = pack.to_json_pretty().unwrap();
        let back = StoryPack::from_json(&json).unwrap();
        assert_eq!(back, pack);

        for bad in [
            "../outside.mp4",
            "/etc/passwd",
            "https://example.com/a.mp4",
            "media/run.js",
            "C:\\Windows\\a.png",
        ] {
            let mut p = sample_pack();
            p.layers[0].media = bad.into();
            assert!(p.validate().is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn four_room_archetypes_map_cleanly_without_dropping_required_layers() {
        let pack = sample_pack();

        // 1. Full bedroom with rich surface roles.
        let bedroom = [
            surf("main-wall", StoryRole::HeroWall, 0.45, 1.7),
            surf("door-portal", StoryRole::Portal, 0.14, 0.5),
            surf("door-upper", StoryRole::DoorUpper, 0.05, 0.9),
            surf("door-lower", StoryRole::DoorLower, 0.05, 0.9),
            surf("shelf-ledge", StoryRole::Ledge, 0.06, 4.0),
            surf("top-header", StoryRole::Header, 0.05, 5.0),
            surf("side-wall", StoryRole::SideWall, 0.12, 1.2),
            surf("desk-lamp", StoryRole::Accent, 0.02, 1.0),
        ];
        let plan_bed = assign_roles_to_surfaces(&pack, &bedroom);
        assert!(plan_bed
            .assignments
            .iter()
            .all(|a| a.status == AssignmentStatus::Exact));

        // 2. Minimal 1-wall apartment: required layers stay visible via shared bands.
        let one_wall = [surf("bedroom-wall", StoryRole::HeroWall, 0.85, 1.6)];
        let plan_one = assign_roles_to_surfaces(&pack, &one_wall);
        for a in plan_one.assignments.iter().filter(|a| a.required) {
            assert_eq!(a.assigned_surface.as_deref(), Some("bedroom-wall"));
        }
        assert!(matches!(
            plan_one.assignments[2].status,
            AssignmentStatus::Shared { .. }
        ));
        assert!(matches!(
            plan_one.assignments[3].status,
            AssignmentStatus::Skipped { .. }
        ));

        // 3. Two-corner angled room.
        let corner = [
            surf("left-wall", StoryRole::HeroWall, 0.45, 1.4),
            surf("right-wall", StoryRole::SideWall, 0.40, 1.2),
        ];
        let plan_corner = assign_roles_to_surfaces(&pack, &corner);
        assert_eq!(plan_corner.assignments[0].status, AssignmentStatus::Exact);
        assert!(plan_corner
            .assignments
            .iter()
            .filter(|a| a.required)
            .all(|a| a.assigned_surface.is_some()));

        // 4. Narrow tall closet + door: switches hero Cover to Contain and warns clearly.
        let narrow = [
            surf("closet-wall", StoryRole::HeroWall, 0.35, 0.45),
            surf("closet-door", StoryRole::Portal, 0.25, 0.40),
        ];
        let plan_narrow = assign_roles_to_surfaces(&pack, &narrow);
        assert_eq!(plan_narrow.assignments[0].fit, StoryFit::Contain);
        assert!(!plan_narrow.warnings.is_empty());
    }

    #[test]
    fn infer_from_surface_id_extends_game_roles_cleanly() {
        assert_eq!(
            StoryRole::infer_from_surface_id("door_upper"),
            StoryRole::DoorUpper
        );
        assert_eq!(
            StoryRole::infer_from_surface_id("shelf_top"),
            StoryRole::Ledge
        );
        assert_eq!(
            StoryRole::infer_from_surface_id("hallway_portal"),
            StoryRole::Portal
        );
        assert_eq!(
            StoryRole::infer_from_surface_id("desk_lamp"),
            StoryRole::Accent
        );
        assert_eq!(
            StoryRole::infer_from_surface_id("main_wall"),
            StoryRole::HeroWall
        );
    }
}
