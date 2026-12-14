//! AI companion vision, safe-zone, and dead-zone types.

use serde::{Deserialize, Serialize};

/// Why a region of the room is blocked for the AI companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadZoneReason {
    /// Marked off-limits by the user.
    #[default]
    UserBlocked,
    /// Projector focus blur exceeds `max_blur_px` (text would be illegible).
    TooBlurry,
    /// Occluded / cast shadow lowers light below `min_light`.
    Shadow,
    /// High-clutter keep-dark physical area detected by the room scan.
    Clutter,
    /// Real glass window / TV / monitor surface to avoid glaring.
    Window,
    /// Private area (bed, desk screen, etc.).
    Private,
    /// Not covered by any mapped surface when `stay_on_mapped_surfaces` is enabled.
    Unmapped,
}

impl DeadZoneReason {
    /// Every manual dead-zone reason selectable in UI.
    pub const MANUAL: [Self; 3] = [Self::UserBlocked, Self::Window, Self::Private];

    /// Human explanation.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::UserBlocked => "User dead zone",
            Self::TooBlurry => "Too blurry for text",
            Self::Shadow => "In shadow / blocked",
            Self::Clutter => "Keep-dark clutter area",
            Self::Window => "Window / avoid glare",
            Self::Private => "Private area",
            Self::Unmapped => "Outside mapped surfaces",
        }
    }

    /// Wire slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::UserBlocked => "user_blocked",
            Self::TooBlurry => "too_blurry",
            Self::Shadow => "shadow",
            Self::Clutter => "clutter",
            Self::Window => "window",
            Self::Private => "private",
            Self::Unmapped => "unmapped",
        }
    }

    /// Parses a wire string.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "user" | "user_blocked" | "blocked" | "manual" => Some(Self::UserBlocked),
            "blur" | "too_blurry" | "blurry" => Some(Self::TooBlurry),
            "shadow" | "occluded" => Some(Self::Shadow),
            "clutter" | "keep_dark" => Some(Self::Clutter),
            "window" | "tv" | "glare" => Some(Self::Window),
            "private" => Some(Self::Private),
            "unmapped" => Some(Self::Unmapped),
            _ => None,
        }
    }
}

/// Keep-out region in normalised projector coordinates: a rectangle (`[x, y, width, height]` in
/// `0..1`), and optionally the true outline inside it (a blocked surface's tilted quad or curved
/// edge), so blocking a surface does not also block the bare wall round it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeadZone {
    /// Unique identifier.
    pub id: String,
    /// Human-readable label shown on the canvas & in lists.
    pub label: String,
    /// Normalised `[x, y, w, h]` (top-left origin); the outline's bounding box when it has one.
    pub rect: [f32; 4],
    /// Why this area is off-limits.
    pub reason: DeadZoneReason,
    /// Outline polygon in order round the edge (normalised). With fewer than three points the
    /// rectangle is the zone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<[f32; 2]>,
}

impl Default for DeadZone {
    fn default() -> Self {
        Self {
            id: "zone".into(),
            label: "Dead zone".into(),
            rect: [0.0, 0.0, 0.2, 0.2],
            reason: DeadZoneReason::UserBlocked,
            outline: Vec::new(),
        }
    }
}

impl DeadZone {
    /// True when the zone is its outline rather than its rectangle.
    #[must_use]
    pub fn has_outline(&self) -> bool {
        self.outline.len() >= 3
    }

    /// True if normalised point `(x, y)` lies inside this zone: inside its outline when it has
    /// one, inside its rectangle otherwise.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [rx, ry, rw, rh] = self.rect;
        let in_rect = rw > 0.0 && rh > 0.0 && x >= rx && x <= rx + rw && y >= ry && y <= ry + rh;
        in_rect && (!self.has_outline() || super::safe_map::polygon_contains(&self.outline, x, y))
    }

    /// True if the screen centered at `(cx, cy)` with `size = [w, h]` overlaps this dead zone.
    /// With an outline: when a corner or the centre of the screen is inside it, or one of its
    /// points is inside the screen.
    #[must_use]
    pub fn overlaps_centered(&self, cx: f32, cy: f32, size: [f32; 2]) -> bool {
        let [rx, ry, rw, rh] = self.rect;
        if rw <= 0.0 || rh <= 0.0 {
            return false;
        }
        let hw = size[0].max(0.02) * 0.5;
        let hh = size[1].max(0.02) * 0.5;
        let boxes_meet = cx + hw > rx && cx - hw < rx + rw && cy + hh > ry && cy - hh < ry + rh;
        if !boxes_meet || !self.has_outline() {
            return boxes_meet;
        }
        let probes = [
            [cx, cy],
            [cx - hw, cy - hh],
            [cx + hw, cy - hh],
            [cx + hw, cy + hh],
            [cx - hw, cy + hh],
        ];
        probes.iter().any(|p| self.contains(p[0], p[1]))
            || self
                .outline
                .iter()
                .any(|p| (p[0] - cx).abs() < hw && (p[1] - cy).abs() < hh)
    }

    /// Moves or resizes the zone's rectangle to `rect`, carrying its outline along (each point
    /// keeps its place relative to the rectangle).
    pub fn set_rect(&mut self, rect: [f32; 4]) {
        let old = self.rect;
        if old[2] > 0.0 && old[3] > 0.0 {
            for p in &mut self.outline {
                p[0] = rect[0] + (p[0] - old[0]) / old[2] * rect[2];
                p[1] = rect[1] + (p[1] - old[1]) / old[3] * rect[3];
            }
        }
        self.rect = rect;
    }
}

/// Which visual feed lumap renders when the AI companion asks for a view of the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionViewMode {
    /// Projector image degraded by scanned focus blur, cast shadows, and room-light washout.
    #[default]
    SimulatedWall,
    /// Crisp, un-degraded projector output.
    CleanProjector,
    /// Live camera feed (requires `allow_camera_view = true`).
    LiveCamera,
    /// Side-by-side comparison: clean left half vs. simulated wall right half.
    SplitCompare,
}

impl CompanionViewMode {
    /// Every view mode in UI selector order.
    pub const ALL: [Self; 4] = [
        Self::SimulatedWall,
        Self::CleanProjector,
        Self::LiveCamera,
        Self::SplitCompare,
    ];

    /// Human-readable label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SimulatedWall => "Simulated wall (blur + shadows)",
            Self::CleanProjector => "Clean projector",
            Self::LiveCamera => "Live camera",
            Self::SplitCompare => "Split (Clean | Simulated)",
        }
    }

    /// Wire/query slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::SimulatedWall => "simulated_wall",
            Self::CleanProjector => "clean_projector",
            Self::LiveCamera => "live_camera",
            Self::SplitCompare => "split_compare",
        }
    }

    /// Parses a wire/query string case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "simulated" | "simulated_wall" | "sim" | "wall" => Some(Self::SimulatedWall),
            "clean" | "clean_projector" | "projector" => Some(Self::CleanProjector),
            "camera" | "live_camera" | "cam" => Some(Self::LiveCamera),
            "split" | "split_compare" | "compare" => Some(Self::SplitCompare),
            _ => None,
        }
    }
}

/// How masked/excluded regions are painted out of the AI companion's rendered view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneMaskStyle {
    /// Solid opaque black (`[0, 0, 0, 255]`).
    #[default]
    Black,
    /// Fully transparent cutout (`[0, 0, 0, 0]`) for PNG compositing.
    Transparent,
    /// Dimmed image with a crisp diagonal hatch so the boundary stays readable to developers.
    DimHatched,
}

impl ZoneMaskStyle {
    /// Every mask fill style in UI order.
    pub const ALL: [Self; 3] = [Self::Black, Self::Transparent, Self::DimHatched];

    /// Human-readable label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Black => "Pure black",
            Self::Transparent => "Transparent cutout (PNG alpha)",
            Self::DimHatched => "Dimmed & hatched",
        }
    }

    /// Wire/query slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Transparent => "transparent",
            Self::DimHatched => "dim_hatched",
        }
    }

    /// Parses a wire/query string case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "black" | "solid" => Some(Self::Black),
            "transparent" | "alpha" | "cutout" => Some(Self::Transparent),
            "dim" | "hatched" | "dim_hatched" | "hatch" => Some(Self::DimHatched),
            _ => None,
        }
    }
}

/// Granular controls governing what visual feed an external AI sees from lumap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompanionVisionConfig {
    /// Master toggle for serving visual frames (`view.png`) to the AI companion.
    pub enabled: bool,
    /// Visual source / simulation mode.
    pub mode: CompanionViewMode,
    /// Apply measured projector defocus blur in `SimulatedWall` / `SplitCompare`.
    pub simulate_blur: bool,
    /// Apply scanned cast-shadow attenuation in `SimulatedWall` / `SplitCompare`.
    pub simulate_shadows: bool,
    /// Apply scanned room-light washout lift in `SimulatedWall` / `SplitCompare`.
    pub simulate_washout: bool,
    /// Leave out regions marked too blurry (`AutoBlur`).
    pub mask_blurry_zones: bool,
    /// Leave out regions marked in shadow (`AutoShadow`).
    pub mask_shadow_zones: bool,
    /// Leave out user-blocked dead zones & blocked surfaces (`UserDeadZone`).
    pub mask_user_dead_zones: bool,
    /// Leave out unmapped projector regions (`Unmapped`).
    pub mask_unmapped_areas: bool,
    /// How excluded pixels are filled in the returned image.
    pub mask_fill: ZoneMaskStyle,
    /// Include the companion's own avatar, bubble, and card in the view.
    pub include_self: bool,
    /// Draw mapped surface outlines on the returned image.
    pub annotate_surfaces: bool,
    /// Draw dead-zone borders on the returned image.
    pub annotate_dead_zones: bool,
    /// Mark top safe anchor spots on the returned image.
    pub annotate_safe_spots: bool,
    /// Rendered view width in pixels (`160..=1920`).
    pub width: u32,
    /// Rendered view height in pixels (`90..=1080`).
    pub height: u32,
}

impl Default for CompanionVisionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: CompanionViewMode::SimulatedWall,
            simulate_blur: true,
            simulate_shadows: true,
            simulate_washout: true,
            mask_blurry_zones: false,
            mask_shadow_zones: false,
            mask_user_dead_zones: true,
            mask_unmapped_areas: false,
            mask_fill: ZoneMaskStyle::Black,
            include_self: true,
            annotate_surfaces: false,
            annotate_dead_zones: false,
            annotate_safe_spots: false,
            width: 640,
            height: 360,
        }
    }
}

/// Partial update / per-request query override for [`CompanionVisionConfig`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionVisionPatch {
    /// Enable/disable AI vision feed.
    pub enabled: Option<bool>,
    /// Override visual mode.
    pub mode: Option<CompanionViewMode>,
    /// Override focus blur simulation.
    pub simulate_blur: Option<bool>,
    /// Override cast-shadow simulation.
    pub simulate_shadows: Option<bool>,
    /// Override room-light washout simulation.
    pub simulate_washout: Option<bool>,
    /// Override masking blurry zones.
    pub mask_blurry_zones: Option<bool>,
    /// Override masking shadow zones.
    pub mask_shadow_zones: Option<bool>,
    /// Override masking user dead zones.
    pub mask_user_dead_zones: Option<bool>,
    /// Override masking unmapped areas.
    pub mask_unmapped_areas: Option<bool>,
    /// Override excluded pixel fill style.
    pub mask_fill: Option<ZoneMaskStyle>,
    /// Override self-visibility in view.
    pub include_self: Option<bool>,
    /// Override surface outlines overlay.
    pub annotate_surfaces: Option<bool>,
    /// Override dead-zone outlines overlay.
    pub annotate_dead_zones: Option<bool>,
    /// Override safe-spot markers overlay.
    pub annotate_safe_spots: Option<bool>,
    /// Override view width (`160..=1920`).
    pub width: Option<u32>,
    /// Override view height (`90..=1080`).
    pub height: Option<u32>,
}

fn assign_opt<T: Copy>(dst: &mut T, src: Option<T>) {
    if let Some(v) = src {
        *dst = v;
    }
}

impl CompanionVisionConfig {
    /// Applies every set field of `patch` and clamps resolution bounds.
    pub fn apply_patch(&mut self, patch: &CompanionVisionPatch) {
        assign_opt(&mut self.enabled, patch.enabled);
        assign_opt(&mut self.mode, patch.mode);
        assign_opt(&mut self.simulate_blur, patch.simulate_blur);
        assign_opt(&mut self.simulate_shadows, patch.simulate_shadows);
        assign_opt(&mut self.simulate_washout, patch.simulate_washout);
        assign_opt(&mut self.mask_blurry_zones, patch.mask_blurry_zones);
        assign_opt(&mut self.mask_shadow_zones, patch.mask_shadow_zones);
        assign_opt(&mut self.mask_user_dead_zones, patch.mask_user_dead_zones);
        assign_opt(&mut self.mask_unmapped_areas, patch.mask_unmapped_areas);
        assign_opt(&mut self.mask_fill, patch.mask_fill);
        assign_opt(&mut self.include_self, patch.include_self);
        assign_opt(&mut self.annotate_surfaces, patch.annotate_surfaces);
        assign_opt(&mut self.annotate_dead_zones, patch.annotate_dead_zones);
        assign_opt(&mut self.annotate_safe_spots, patch.annotate_safe_spots);
        assign_opt(&mut self.width, patch.width);
        assign_opt(&mut self.height, patch.height);
        *self = self.clone().sanitised();
    }

    /// Clamps output dimensions to `[160..=1920] x [90..=1080]`.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.width = self.width.clamp(160, 1920);
        self.height = self.height.clamp(90, 1080);
        self
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn diamond() -> DeadZone {
        DeadZone {
            rect: [0.2, 0.2, 0.4, 0.4],
            outline: vec![[0.4, 0.2], [0.6, 0.4], [0.4, 0.6], [0.2, 0.4]],
            ..DeadZone::default()
        }
    }

    #[test]
    fn an_outlined_zone_keeps_out_its_outline_not_its_box() {
        let z = diamond();
        assert!(z.has_outline());
        assert!(z.contains(0.4, 0.4));
        // Inside the box, outside the diamond.
        assert!(!z.contains(0.22, 0.22));
        assert!(!z.contains(0.58, 0.58));
        // A plain rectangle is all of its box.
        let plain = DeadZone {
            rect: z.rect,
            ..DeadZone::default()
        };
        assert!(!plain.has_outline() && plain.contains(0.22, 0.22));
        // A small screen in the box's corner misses the diamond; one on its middle does not.
        assert!(!z.overlaps_centered(0.23, 0.23, [0.04, 0.04]));
        assert!(plain.overlaps_centered(0.23, 0.23, [0.04, 0.04]));
        assert!(z.overlaps_centered(0.4, 0.4, [0.04, 0.04]));
        // A screen bigger than the diamond, round it: a point of the diamond is inside it.
        assert!(z.overlaps_centered(0.4, 0.4, [0.5, 0.5]));
        assert!(!z.overlaps_centered(0.9, 0.9, [0.04, 0.04]));
    }

    #[test]
    fn moving_and_resizing_carries_the_outline() {
        let mut z = diamond();
        z.set_rect([0.4, 0.2, 0.4, 0.4]);
        assert!((z.outline[0][0] - 0.6).abs() < 1e-6 && (z.outline[0][1] - 0.2).abs() < 1e-6);
        z.set_rect([0.4, 0.2, 0.2, 0.8]);
        // The diamond's right point stays at the box's right edge and halfway down.
        assert!((z.outline[1][0] - 0.6).abs() < 1e-6 && (z.outline[1][1] - 0.6).abs() < 1e-6);
        assert!(z.contains(0.5, 0.6) && !z.contains(0.42, 0.25));
        // Old files have no outline and keep reading as rectangles.
        let old: DeadZone =
            serde_json::from_str(r#"{"id":"w","label":"Window","rect":[0,0,0.5,0.5]}"#).unwrap();
        assert!(old.outline.is_empty() && old.contains(0.1, 0.1));
        assert!(!serde_json::to_string(&old).unwrap().contains("outline"));
    }
}
