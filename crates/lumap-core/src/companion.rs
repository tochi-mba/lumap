//! Standardized AI Companion system (`lumap.companion.v1`).
//!
//! Lets any external AI assistant (Python, Node, local LLM, OSC/HTTP client) plug into lumap as
//! a spatial room character: upload or pick an avatar face, move across mapped room surfaces,
//! speak with text bubbles (+ optional speech), display structured cards, and automatically avoid
//! blurry, shadowed, unmapped, or user-blocked dead zones so text stays legible anywhere in the
//! room.

use serde::{Deserialize, Serialize};

/// Wire / SDK protocol version string advertised by `GET /api/companion` and `/lab/state`.
pub const PROTOCOL_VERSION: &str = "lumap.companion.v1";
/// Reserved live source id registered when Companion Mode is active.
pub const COMPANION_SOURCE_ID: &str = "__companion__";
/// Reserved floating surface id injected on the target projector while active.
pub const COMPANION_SURFACE_ID: &str = "__companion_screen__";
/// Grid width of the spatial legibility / dead-zone map.
pub const SAFE_GRID_W: usize = 48;
/// Grid height of the spatial legibility / dead-zone map.
pub const SAFE_GRID_H: usize = 27;

/// Visual preset when no custom face image is uploaded (or as frame around one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarStyle {
    /// Luminous pulsing orb with eye highlights.
    Orb,
    /// Expressive animated face with eyes, eyebrows, and mouth (default).
    #[default]
    Face,
    /// Crisp minimal typographic card and status dot.
    Minimal,
    /// Terminal / retro phosphor assistant frame.
    Retro,
}

impl AvatarStyle {
    /// Every style, in UI order.
    pub const ALL: [Self; 4] = [Self::Face, Self::Orb, Self::Minimal, Self::Retro];

    /// Human label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Face => "Expressive face",
            Self::Orb => "Glowing orb",
            Self::Minimal => "Minimal card",
            Self::Retro => "Retro terminal",
        }
    }

    /// Parses a wire string (`"face"`, `"orb"`, `"minimal"`, `"retro"`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "face" | "expressive" => Some(Self::Face),
            "orb" | "glow" => Some(Self::Orb),
            "minimal" | "card" => Some(Self::Minimal),
            "retro" | "terminal" => Some(Self::Retro),
            _ => None,
        }
    }
}

/// How the companion uses the live room camera when enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowCameraMode {
    /// Stay where placed or commanded by the AI.
    #[default]
    Off,
    /// Move gently toward detected hands, spot, or motion on safe surfaces.
    TowardUser,
    /// Stay beside the user on an adjacent sharp, unshadowed surface.
    BesideUser,
}

impl FollowCameraMode {
    /// Every mode, in UI order.
    pub const ALL: [Self; 3] = [Self::Off, Self::BesideUser, Self::TowardUser];

    /// Human label for menus.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Manual / AI only",
            Self::BesideUser => "Stay beside user (camera)",
            Self::TowardUser => "Follow user (camera)",
        }
    }

    /// Parses a wire string (`"off"`, `"beside_user"`, `"toward_user"`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "manual" | "none" => Some(Self::Off),
            "beside" | "beside_user" => Some(Self::BesideUser),
            "toward" | "toward_user" | "follow" => Some(Self::TowardUser),
            _ => None,
        }
    }
}

/// Emotional expression displayed by the avatar and bubble accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionMood {
    /// Calm attentive default.
    #[default]
    Neutral,
    /// Warm smile / bright ring.
    Happy,
    /// Animated thinking dots / subtle orbit.
    Thinking,
    /// Expanded listening ring / ear pulse.
    Listening,
    /// Active talking mouth waveform.
    Speaking,
    /// High-contrast amber/coral alert ring.
    Alert,
    /// Soft dimmed half-closed eyes.
    Sleepy,
}

impl CompanionMood {
    /// Every mood in selector order.
    pub const ALL: [Self; 7] = [
        Self::Neutral,
        Self::Happy,
        Self::Thinking,
        Self::Listening,
        Self::Speaking,
        Self::Alert,
        Self::Sleepy,
    ];

    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Happy => "Happy",
            Self::Thinking => "Thinking",
            Self::Listening => "Listening",
            Self::Speaking => "Speaking",
            Self::Alert => "Alert",
            Self::Sleepy => "Sleepy",
        }
    }

    /// Machine wire slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Happy => "happy",
            Self::Thinking => "thinking",
            Self::Listening => "listening",
            Self::Speaking => "speaking",
            Self::Alert => "alert",
            Self::Sleepy => "sleepy",
        }
    }

    /// Parses a mood string case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "neutral" | "idle" | "calm" => Some(Self::Neutral),
            "happy" | "smile" | "joy" => Some(Self::Happy),
            "thinking" | "think" | "busy" => Some(Self::Thinking),
            "listening" | "listen" => Some(Self::Listening),
            "speaking" | "speak" | "talking" => Some(Self::Speaking),
            "alert" | "warn" | "warning" => Some(Self::Alert),
            "sleepy" | "sleep" | "rest" => Some(Self::Sleepy),
            _ => None,
        }
    }
}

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
            "window" | "tv" | "glare" => Some(Self::Window),
            "private" => Some(Self::Private),
            "unmapped" => Some(Self::Unmapped),
            _ => None,
        }
    }
}

/// Rectangular keep-out region in normalised projector coordinates (`[x, y, width, height]` in `0..1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeadZone {
    /// Unique identifier.
    pub id: String,
    /// Human-readable label shown on the canvas & in lists.
    pub label: String,
    /// Normalised `[x, y, w, h]` (top-left origin).
    pub rect: [f32; 4],
    /// Why this area is off-limits.
    pub reason: DeadZoneReason,
}

impl Default for DeadZone {
    fn default() -> Self {
        Self {
            id: "zone".into(),
            label: "Dead zone".into(),
            rect: [0.0, 0.0, 0.2, 0.2],
            reason: DeadZoneReason::UserBlocked,
        }
    }
}

impl DeadZone {
    /// True if normalised point `(x, y)` lies inside this rectangle.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [rx, ry, rw, rh] = self.rect;
        rw > 0.0 && rh > 0.0 && x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
    }

    /// True if the screen centered at `(cx, cy)` with `size = [w, h]` overlaps this dead zone.
    #[must_use]
    pub fn overlaps_centered(&self, cx: f32, cy: f32, size: [f32; 2]) -> bool {
        let [rx, ry, rw, rh] = self.rect;
        if rw <= 0.0 || rh <= 0.0 {
            return false;
        }
        let hw = size[0].max(0.02) * 0.5;
        let hh = size[1].max(0.02) * 0.5;
        cx + hw > rx && cx - hw < rx + rw && cy + hh > ry && cy - hh < ry + rh
    }
}

/// Persisted AI Companion configuration under `[companion]` in `.lumap.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompanionConfig {
    /// Whether the companion overlay is enabled.
    pub enabled: bool,
    /// Display name shown on bubbles and in the API.
    pub name: String,
    /// Target projector id (empty picks the first enabled output).
    pub projector: String,
    /// Uploaded face image path (PNG/JPEG, empty uses procedural animated face).
    pub avatar_path: String,
    /// Procedural / frame style.
    pub avatar_style: AvatarStyle,
    /// Accent colour in normalised RGBA (`0..=1`).
    pub accent: [f32; 4],
    /// Floating screen `[width, height]` in normalised projector coordinates (`0.08..=0.65`).
    pub screen_size: [f32; 2],
    /// Home rest anchor `[x, y]` in normalised projector coordinates (`0..=1`).
    pub home: [f32; 2],
    /// Movement easing speed (screens/sec multiplier).
    pub move_speed: f32,
    /// Automatically mark areas sharper-than-blur threshold only (block blurry regions).
    pub auto_avoid_blur: bool,
    /// Maximum allowed projector blur radius (px) before a cell counts as a blurry dead zone.
    pub max_blur_px: f32,
    /// Automatically avoid occluded / shadowed areas using scan white/black contrast.
    pub auto_avoid_shadows: bool,
    /// Minimum light transmission (`0..=1`) required for a region to be legible.
    pub min_light: f32,
    /// Prefer staying inside mapped surface boundaries when surfaces exist.
    pub stay_on_mapped_surfaces: bool,
    /// Camera-driven follow behaviour.
    pub follow_camera: FollowCameraMode,
    /// Also speak text aloud using OS text-to-speech when `say` arrives.
    pub speak_audio: bool,
    /// User-defined keep-out rectangles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dead_zones: Vec<DeadZone>,
}

impl Default for CompanionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            name: "Nova".into(),
            projector: String::new(),
            avatar_path: String::new(),
            avatar_style: AvatarStyle::Face,
            accent: [0.35, 0.90, 1.0, 1.0],
            screen_size: [0.24, 0.24],
            home: [0.5, 0.45],
            move_speed: 1.6,
            auto_avoid_blur: true,
            max_blur_px: 12.0,
            auto_avoid_shadows: true,
            min_light: 0.35,
            stay_on_mapped_surfaces: true,
            follow_camera: FollowCameraMode::Off,
            speak_audio: true,
            dead_zones: Vec::new(),
        }
    }
}

impl CompanionConfig {
    /// True when untouched (omitted from `.lumap.toml`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Generates an unused dead-zone id derived from `prefix`.
    #[must_use]
    pub fn fresh_dead_zone_id(&self, prefix: &str) -> String {
        let base: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let base = if base.is_empty() {
            "zone".to_string()
        } else {
            base
        };
        if !self.dead_zones.iter().any(|z| z.id == base) {
            return base;
        }
        for i in 2..=self.dead_zones.len() + 3 {
            let candidate = format!("{base}-{i}");
            if !self.dead_zones.iter().any(|z| z.id == candidate) {
                return candidate;
            }
        }
        base
    }
}

/// Ephemeral speech bubble currently shown by the companion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeechBubble {
    /// Spoken text.
    pub text: String,
    /// True while audio/lip-sync is actively animating.
    pub speaking: bool,
    /// Creation timestamp (seconds).
    pub started_at: f64,
    /// Expiration timestamp (seconds).
    pub expires_at: f64,
}

/// Optional structured card rendered beneath or beside the companion face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CompanionCard {
    /// Card headline.
    pub title: String,
    /// Body text.
    pub body: String,
    /// Optional bullet points (up to 4 drawn).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bullets: Vec<String>,
    /// Optional `0.0..=1.0` progress meter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
}

/// One spatial cell classification on the companion legibility grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellState {
    /// Legible, unblocked, sharp, and well-lit.
    Clear,
    /// Rejected automatically because scan focus blur exceeds `max_blur_px`.
    AutoBlur,
    /// Rejected automatically because beam transmission is below `min_light`.
    AutoShadow,
    /// Outside mapped surfaces when `stay_on_mapped_surfaces` is true.
    Unmapped,
    /// Inside a user-defined [`DeadZone`].
    UserDeadZone,
}

/// Recommended legible anchor spot computed by [`SafeMap::safe_spots`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafeSpot {
    /// Normalised center X (`0..1`).
    pub x: f32,
    /// Normalised center Y (`0..1`).
    pub y: f32,
    /// Mapped surface id at this spot, if any.
    pub surface: Option<String>,
    /// Scan blur radius in projector px, if known.
    pub blur_px: Option<f32>,
    /// Scan beam light transmission (`0..=1`).
    pub light: f32,
    /// Combined legibility score (`0..=1`).
    pub legibility: f32,
}

/// Outcome of resolving a requested companion position against [`SafeMap`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacementResult {
    /// Resulting safe `[x, y]` center.
    pub position: [f32; 2],
    /// True when the requested point had to be moved out of a dead/unreadable zone.
    pub clamped: bool,
    /// Why the original point was rejected, when `clamped` is true.
    pub blocked_by: Option<DeadZoneReason>,
    /// Legibility score at `position` (`0..=1`).
    pub legibility: f32,
    /// Surface id under `position`, if inside a mapped surface.
    pub surface: Option<String>,
}

impl Default for PlacementResult {
    fn default() -> Self {
        Self {
            position: [0.5, 0.45],
            clamped: false,
            blocked_by: None,
            legibility: 1.0,
            surface: None,
        }
    }
}

/// Coarse normalised spatial legibility grid combining user dead zones, mapped surfaces, scan
/// focus blur, and scan cast-shadow/light transmission.
#[derive(Debug, Clone, PartialEq)]
pub struct SafeMap {
    /// Columns (`SAFE_GRID_W`).
    pub width: usize,
    /// Rows (`SAFE_GRID_H`).
    pub height: usize,
    /// Classification of each cell.
    pub cells: Vec<CellState>,
    /// Legibility score `0..=1` per cell (`0` for non-`Clear` cells).
    pub legibility: Vec<f32>,
    /// Scan blur radius (px) per cell when available.
    pub blur_px: Vec<Option<f32>>,
    /// Beam transmission (`0..=1`) per cell.
    pub light: Vec<f32>,
    /// Mapped surface id covering each cell, if any.
    pub surface_names: Vec<Option<String>>,
}

impl SafeMap {
    /// Builds the spatial legibility map from `config`, mapped surface bounds `(id, [x, y, w, h])`,
    /// optional blur grid `(w, h, px)` and optional light transmission grid `(w, h, light)`.
    #[must_use]
    pub fn build(
        config: &CompanionConfig,
        surfaces: &[(String, [f32; 4])],
        blur_grid: Option<(u32, u32, &[Option<f32>])>,
        light_grid: Option<(u32, u32, &[f32])>,
    ) -> Self {
        let (width, height) = (SAFE_GRID_W, SAFE_GRID_H);
        let len = width * height;
        let mut cells = Vec::with_capacity(len);
        let mut legibility = Vec::with_capacity(len);
        let mut blur_px = Vec::with_capacity(len);
        let mut light = Vec::with_capacity(len);
        let mut surface_names = Vec::with_capacity(len);

        for iy in 0..height {
            let v = (iy as f32 + 0.5) / height as f32;
            for ix in 0..width {
                let u = (ix as f32 + 0.5) / width as f32;
                let surface = surfaces
                    .iter()
                    .rev()
                    .find(|(_, [sx, sy, sw, sh])| {
                        u >= *sx && u <= sx + sw && v >= *sy && v <= sy + sh
                    })
                    .map(|(id, _)| id.clone());

                let b = blur_grid.and_then(|(gw, gh, data)| {
                    if gw == 0 || gh == 0 || data.is_empty() {
                        return None;
                    }
                    let gx = ((u * gw as f32) as usize).min(gw as usize - 1);
                    let gy = ((v * gh as f32) as usize).min(gh as usize - 1);
                    data.get(gy * gw as usize + gx).copied().flatten()
                });

                let l = light_grid
                    .and_then(|(gw, gh, data)| {
                        if gw == 0 || gh == 0 || data.is_empty() {
                            return None;
                        }
                        let gx = ((u * gw as f32) as usize).min(gw as usize - 1);
                        let gy = ((v * gh as f32) as usize).min(gh as usize - 1);
                        data.get(gy * gw as usize + gx).copied()
                    })
                    .unwrap_or(1.0);

                let in_user_zone = config.dead_zones.iter().any(|z| z.contains(u, v));
                let state = if in_user_zone {
                    CellState::UserDeadZone
                } else if config.stay_on_mapped_surfaces
                    && !surfaces.is_empty()
                    && surface.is_none()
                {
                    CellState::Unmapped
                } else if config.auto_avoid_blur && b.is_some_and(|px| px > config.max_blur_px) {
                    CellState::AutoBlur
                } else if config.auto_avoid_shadows && l < config.min_light {
                    CellState::AutoShadow
                } else {
                    CellState::Clear
                };

                let score = if state == CellState::Clear {
                    let sharp_factor = match b {
                        Some(px) => {
                            (1.0 - px / (config.max_blur_px.max(4.0) * 1.5)).clamp(0.25, 1.0)
                        }
                        None => 1.0,
                    };
                    (sharp_factor * l.clamp(0.0, 1.0)).clamp(0.05, 1.0)
                } else {
                    0.0
                };

                cells.push(state);
                legibility.push(score);
                blur_px.push(b);
                light.push(l);
                surface_names.push(surface);
            }
        }

        Self {
            width,
            height,
            cells,
            legibility,
            blur_px,
            light,
            surface_names,
        }
    }

    /// Cell counts `(auto_blur, auto_shadow, user_dead_zone)`.
    #[must_use]
    pub fn dead_zone_counts(&self) -> (usize, usize, usize) {
        let mut blur = 0usize;
        let mut shadow = 0usize;
        let mut user = 0usize;
        for c in &self.cells {
            match c {
                CellState::AutoBlur => blur += 1,
                CellState::AutoShadow => shadow += 1,
                CellState::UserDeadZone => user += 1,
                CellState::Clear | CellState::Unmapped => {}
            }
        }
        (blur, shadow, user)
    }

    fn cell_index(&self, u: f32, v: f32) -> usize {
        let ix = ((u.clamp(0.0, 0.999_9) * self.width as f32) as usize).min(self.width - 1);
        let iy = ((v.clamp(0.0, 0.999_9) * self.height as f32) as usize).min(self.height - 1);
        iy * self.width + ix
    }

    /// Evaluates a footprint centered at `(cx, cy)` with `size = [w, h]`.
    /// Returns `(blocked_reason, min_legibility, center_surface)`.
    fn evaluate_footprint(
        &self,
        cx: f32,
        cy: f32,
        size: [f32; 2],
    ) -> (Option<DeadZoneReason>, f32, Option<String>) {
        let hw = size[0].clamp(0.04, 0.8) * 0.5;
        let hh = size[1].clamp(0.04, 0.8) * 0.5;
        let x0 = ((cx - hw).clamp(0.0, 0.999_9) * self.width as f32) as usize;
        let x1 = ((cx + hw).clamp(0.0, 0.999_9) * self.width as f32) as usize;
        let y0 = ((cy - hh).clamp(0.0, 0.999_9) * self.height as f32) as usize;
        let y1 = ((cy + hh).clamp(0.0, 0.999_9) * self.height as f32) as usize;

        let mut blocked: Option<DeadZoneReason> = None;
        let mut total_leg = 0.0f32;
        let mut count = 0usize;
        for iy in y0.min(self.height - 1)..=y1.min(self.height - 1) {
            for ix in x0.min(self.width - 1)..=x1.min(self.width - 1) {
                let idx = iy * self.width + ix;
                count += 1;
                total_leg += self.legibility[idx];
                if blocked.is_none() && self.cells[idx] != CellState::Clear {
                    blocked = Some(match self.cells[idx] {
                        CellState::AutoBlur => DeadZoneReason::TooBlurry,
                        CellState::AutoShadow => DeadZoneReason::Shadow,
                        CellState::Unmapped => DeadZoneReason::Unmapped,
                        CellState::UserDeadZone | CellState::Clear => DeadZoneReason::UserBlocked,
                    });
                }
            }
        }
        let center = self.cell_index(cx, cy);
        let mean_leg = if count > 0 {
            total_leg / count as f32
        } else {
            self.legibility[center]
        };
        (blocked, mean_leg, self.surface_names[center].clone())
    }

    /// Resolves `desired` `[x, y]` for a screen of `screen_size`, clamping inside bounds and moving
    /// out of any blurry/shadowed/unmapped/user-blocked dead zones to the nearest legible spot.
    #[must_use]
    pub fn resolve(&self, desired: [f32; 2], screen_size: [f32; 2]) -> PlacementResult {
        let hw = screen_size[0].clamp(0.06, 0.8) * 0.5;
        let hh = screen_size[1].clamp(0.06, 0.8) * 0.5;
        let cx = desired[0].clamp(hw, 1.0 - hw);
        let cy = desired[1].clamp(hh, 1.0 - hh);
        let (blocked, leg, surf) = self.evaluate_footprint(cx, cy, screen_size);
        if blocked.is_none() {
            return PlacementResult {
                position: [cx, cy],
                clamped: (cx - desired[0]).abs() > 1e-3 || (cy - desired[1]).abs() > 1e-3,
                blocked_by: None,
                legibility: leg,
                surface: surf,
            };
        }

        // First try full-footprint clear candidates; if none fit, fall back to best clear cell.
        let mut best_full: Option<(f32, [f32; 2], f32, Option<String>)> = None;
        let mut best_cell: Option<(f32, [f32; 2], f32, Option<String>)> = None;

        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                let dist = (u - cx).hypot(v - cy);
                let cell_cost = dist - self.legibility[idx] * 0.15;
                if best_cell.as_ref().is_none_or(|b| cell_cost < b.0) {
                    best_cell = Some((
                        cell_cost,
                        [u, v],
                        self.legibility[idx],
                        self.surface_names[idx].clone(),
                    ));
                }
                let (b, fl, fs) = self.evaluate_footprint(u, v, screen_size);
                if b.is_none() {
                    let full_cost = dist - fl * 0.18;
                    if best_full.as_ref().is_none_or(|b| full_cost < b.0) {
                        best_full = Some((full_cost, [u, v], fl, fs));
                    }
                }
            }
        }

        if let Some((_, pos, leg, surf)) = best_full.or(best_cell) {
            PlacementResult {
                position: pos,
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                surface: surf,
            }
        } else {
            PlacementResult {
                position: [cx, cy],
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                surface: surf,
            }
        }
    }

    /// Returns up to `limit` well-spaced legible anchor spots across distinct mapped surfaces.
    #[must_use]
    pub fn safe_spots(&self, screen_size: [f32; 2], limit: usize) -> Vec<SafeSpot> {
        if limit == 0 {
            return Vec::new();
        }
        let hw = screen_size[0].clamp(0.06, 0.8) * 0.5;
        let hh = screen_size[1].clamp(0.06, 0.8) * 0.5;
        let mut candidates = Vec::new();
        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                let (b, fl, fs) = self.evaluate_footprint(u, v, screen_size);
                let score = if b.is_none() {
                    fl + 0.5
                } else {
                    self.legibility[idx]
                };
                candidates.push((
                    score,
                    SafeSpot {
                        x: u,
                        y: v,
                        surface: fs,
                        blur_px: self.blur_px[idx],
                        light: self.light[idx],
                        legibility: fl.max(self.legibility[idx]),
                    },
                ));
            }
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        let min_sep = screen_size[0].max(screen_size[1]).max(0.14) * 0.9;
        let mut chosen: Vec<SafeSpot> = Vec::new();
        // First pass: prefer one strong spot per distinct surface.
        for (_, spot) in &candidates {
            if chosen.len() >= limit {
                break;
            }
            if let Some(s) = &spot.surface {
                if chosen.iter().all(|c| c.surface.as_ref() != Some(s)) {
                    chosen.push(spot.clone());
                }
            }
        }
        // Second pass: fill remaining quota with spaced high-legibility spots.
        for (_, spot) in candidates {
            if chosen.len() >= limit {
                break;
            }
            if chosen
                .iter()
                .all(|c| (c.x - spot.x).hypot(c.y - spot.y) >= min_sep)
            {
                chosen.push(spot);
            }
        }
        chosen
    }
}

/// Command sent to the AI Companion from the HTTP API, OSC, UI, or `/lab/act`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum CompanionCommand {
    /// Move the companion screen (clamped automatically out of dead zones).
    Move {
        /// Desired center X (`0..1`) when `surface` is not specified.
        x: Option<f32>,
        /// Desired center Y (`0..1`) when `surface` is not specified.
        y: Option<f32>,
        /// Target mapped surface id (moves to its cleanest spot when set).
        surface: Option<String>,
        /// Optional new `[width, height]` in normalised projector space.
        size: Option<[f32; 2]>,
        /// Snap immediately without easing.
        instant: bool,
    },
    /// Show a speech bubble and optionally speak aloud via OS speech synthesis.
    Say {
        /// Text to display/speak (empty clears speech).
        text: String,
        /// Optional mood override while speaking.
        mood: Option<CompanionMood>,
        /// Display duration in seconds (`None` = auto based on word length).
        duration: Option<f64>,
        /// Speak aloud via OS speech synthesis (`None` follows config `speak_audio`).
        speak: Option<bool>,
    },
    /// Display or clear a structured card beneath/beside the companion avatar.
    Card {
        /// Headline.
        title: String,
        /// Body text.
        body: String,
        /// Bullet items.
        bullets: Vec<String>,
        /// Optional progress `0..=1`.
        progress: Option<f32>,
        /// Clear the current card instead of showing one.
        clear: bool,
    },
    /// Set emotional expression mood.
    SetMood(CompanionMood),
    /// Set uploaded face image path (empty restores procedural avatar).
    SetAvatar(String),
    /// Turn Companion Mode on or off.
    SetEnabled(bool),
    /// Add a keep-out dead zone.
    AddDeadZone {
        /// Human label.
        label: String,
        /// Normalised `[x, y, width, height]`.
        rect: [f32; 4],
        /// Keep-out reason.
        reason: DeadZoneReason,
    },
    /// Remove a dead zone by id.
    RemoveDeadZone(String),
    /// Remove all user-created dead zones.
    ClearDeadZones,
}

/// Generates a drop-in Companion SDK bundle (`(filename, contents)`): OpenAPI/schema JSON, Python
/// client, Node.js client, and README so developers can plug any AI/LLM into lumap immediately.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn build_companion_sdk(
    config: &CompanionConfig,
    api_base: &str,
    osc_port: u16,
    safe_spots: &[SafeSpot],
    surfaces: &[String],
) -> Vec<(String, String)> {
    let schema = serde_json::json!({
        "protocol": PROTOCOL_VERSION,
        "name": config.name,
        "api_base": api_base,
        "osc_port": osc_port,
        "constraints": {
            "auto_avoid_blur": config.auto_avoid_blur,
            "max_blur_px": config.max_blur_px,
            "auto_avoid_shadows": config.auto_avoid_shadows,
            "min_light": config.min_light,
            "stay_on_mapped_surfaces": config.stay_on_mapped_surfaces,
            "dead_zones": config.dead_zones,
        },
        "surfaces": surfaces,
        "safe_spots": safe_spots,
        "endpoints": {
            "GET /api/companion": "Read current position, mood, camera person coordinates, mapped surfaces, safe_spots, and dead_zones.",
            "POST /api/companion/move": "{ x?: 0..1, y?: 0..1, surface?: string, size?: [w, h], instant?: bool }",
            "POST /api/companion/say": "{ text: string, mood?: string, duration?: number, speak?: bool }",
            "POST /api/companion/card": "{ title: string, body?: string, bullets?: string[], progress?: 0..1, clear?: bool }",
            "POST /api/companion/mood": "{ mood: neutral|happy|thinking|listening|speaking|alert|sleepy }",
            "POST /api/companion/avatar": "{ path: string }",
            "POST /api/companion/dead_zones": "{ label?: string, rect?: [x, y, w, h], reason?: string, remove?: string, clear?: bool }"
        },
        "osc_addresses": [
            "/companion/enabled",
            "/companion/x",
            "/companion/y",
            "/companion/say",
            "/companion/mood"
        ]
    });

    let py = format!(
        r#""""Lumap AI Companion Client ({PROTOCOL_VERSION}) - zero external dependencies."""
import json
import urllib.request

class CompanionClient:
    def __init__(self, base_url: str = "{api_base}"):
        self.base_url = base_url.rstrip("/")

    def _req(self, method: str, path: str, payload: dict | None = None) -> dict:
        data = None if payload is None else json.dumps(payload).encode("utf-8")
        headers = {{"Content-Type": "application/json"}} if data is not None else {{}}
        req = urllib.request.Request(f"{{self.base_url}}{{path}}", data=data, headers=headers, method=method)
        with urllib.request.urlopen(req, timeout=5) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def state(self) -> dict:
        return self._req("GET", "/api/companion")

    def move(self, x: float | None = None, y: float | None = None, *, surface: str | None = None, size=None, instant: bool = False):
        return self._req("POST", "/api/companion/move", {{k: v for k, v in {{"x": x, "y": y, "surface": surface, "size": size, "instant": instant}}.items() if v is not None}})

    def say(self, text: str, mood: str = "speaking", duration: float | None = None, speak: bool | None = None):
        return self._req("POST", "/api/companion/say", {{k: v for k, v in {{"text": text, "mood": mood, "duration": duration, "speak": speak}}.items() if v is not None}})

    def card(self, title: str, body: str = "", bullets: list[str] | None = None, progress: float | None = None):
        return self._req("POST", "/api/companion/card", {{"title": title, "body": body, "bullets": bullets or [], "progress": progress}})

    def clear_card(self):
        return self._req("POST", "/api/companion/card", {{"clear": True}})

    def mood(self, mood: str):
        return self._req("POST", "/api/companion/mood", {{"mood": mood}})

    def set_avatar(self, path: str):
        return self._req("POST", "/api/companion/avatar", {{"path": path}})

    def add_dead_zone(self, label: str, x: float, y: float, w: float, h: float, reason: str = "user_blocked"):
        return self._req("POST", "/api/companion/dead_zones", {{"label": label, "rect": [x, y, w, h], "reason": reason}})

if __name__ == "__main__":
    ai = CompanionClient()
    info = ai.state()
    print("Connected to Lumap Companion:", info.get("name"), "| safe spots:", len(info.get("safe_spots", [])))
    spots = info.get("safe_spots", [])
    if spots:
        ai.move(spots[0]["x"], spots[0]["y"])
    ai.say("Hello! I can move across sharp walls and avoid shadows automatically.", mood="happy")
"#
    );

    let js = format!(
        r#"// Lumap AI Companion Client ({PROTOCOL_VERSION}) - zero external dependencies.
export class CompanionClient {{
  constructor(baseUrl = "{api_base}") {{
    this.baseUrl = baseUrl.replace(/\/+$/, "");
  }}
  async _req(method, path, body) {{
    const res = await fetch(`${{this.baseUrl}}${{path}}`, {{
      method,
      headers: body ? {{ "Content-Type": "application/json" }} : undefined,
      body: body ? JSON.stringify(body) : undefined,
    }});
    return res.json();
  }}
  state() {{ return this._req("GET", "/api/companion"); }}
  move(opts) {{ return this._req("POST", "/api/companion/move", opts); }}
  say(text, mood = "speaking", duration, speak) {{
    return this._req("POST", "/api/companion/say", {{ text, mood, duration, speak }});
  }}
  card(title, body = "", bullets = [], progress = null) {{
    return this._req("POST", "/api/companion/card", {{ title, body, bullets, progress }});
  }}
  clearCard() {{ return this._req("POST", "/api/companion/card", {{ clear: true }}); }}
  mood(mood) {{ return this._req("POST", "/api/companion/mood", {{ mood }}); }}
  setAvatar(path) {{ return this._req("POST", "/api/companion/avatar", {{ path }}); }}
  addDeadZone(label, rect, reason = "user_blocked") {{
    return this._req("POST", "/api/companion/dead_zones", {{ label, rect, reason }});
  }}
}}
"#
    );

    let readme = format!(
        "# Lumap AI Companion SDK ({PROTOCOL_VERSION})\n\n\
         Connect any local or cloud AI agent to project an interactive face, speech bubbles, and\n\
         cards onto legible surfaces in your room.\n\n\
         - **Base URL**: `{api_base}`\n\
         - **OSC Port**: `{osc_port}`\n\
         - **Files**: `companion_protocol.json`, `lumap_companion.py`, `lumap_companion.mjs`\n\n\
         ## Quick start (Python)\n\n\
         ```bash\n\
         python lumap_companion.py\n\
         ```\n"
    );

    vec![
        (
            "companion_protocol.json".into(),
            serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".into()),
        ),
        ("lumap_companion.py".into(), py),
        ("lumap_companion.mjs".into(), js),
        ("README.md".into(), readme),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn safe_map_blocks_blur_shadow_and_user_dead_zones_and_clamps_to_clear_spot() {
        let mut cfg = CompanionConfig {
            auto_avoid_blur: true,
            max_blur_px: 10.0,
            auto_avoid_shadows: true,
            min_light: 0.4,
            stay_on_mapped_surfaces: true,
            ..Default::default()
        };
        cfg.dead_zones.push(DeadZone {
            id: "window".into(),
            label: "Bedroom window".into(),
            rect: [0.0, 0.0, 0.25, 0.5],
            reason: DeadZoneReason::Window,
        });

        // Mapped surface spans the whole projector so we can test optics & dead zones inside it.
        let surfaces = vec![("wall".into(), [0.0, 0.0, 1.0, 1.0])];
        let gw = 4u32;
        let gh = 2u32;
        // Col 0: user dead zone; Col 1: blurry (24px); Col 2: shadow (0.15); Col 3: crisp & lit!
        let blur = vec![
            Some(2.0),
            Some(24.0),
            Some(2.0),
            Some(2.0),
            Some(2.0),
            Some(24.0),
            Some(2.0),
            Some(2.0),
        ];
        let light = vec![1.0, 1.0, 0.15, 1.0, 1.0, 1.0, 0.15, 1.0];

        let map = SafeMap::build(
            &cfg,
            &surfaces,
            Some((gw, gh, &blur)),
            Some((gw, gh, &light)),
        );
        let (blur_cells, shadow_cells, user_cells) = map.dead_zone_counts();
        assert!(blur_cells > 0);
        assert!(shadow_cells > 0);
        assert!(user_cells > 0);

        // Requesting placement inside the blurry zone clamps smoothly into the sharp right column.
        let placed = map.resolve([0.37, 0.5], [0.16, 0.16]);
        assert!(placed.clamped);
        assert_eq!(placed.blocked_by, Some(DeadZoneReason::TooBlurry));
        assert!(
            placed.position[0] > 0.72,
            "clamped to sharp col 3: {placed:?}"
        );
        assert!(placed.legibility > 0.7);

        let spots = map.safe_spots([0.16, 0.16], 3);
        assert!(!spots.is_empty());
        assert!(spots[0].x > 0.72);
    }

    #[test]
    fn sdk_bundle_contains_protocol_and_clients() {
        let cfg = CompanionConfig::default();
        let files =
            build_companion_sdk(&cfg, "http://127.0.0.1:42000", 9000, &[], &["wall".into()]);
        assert_eq!(files.len(), 4);
        assert!(files
            .iter()
            .any(|(n, c)| n == "companion_protocol.json" && c.contains(PROTOCOL_VERSION)));
        assert!(files
            .iter()
            .any(|(n, c)| n == "lumap_companion.py" && c.contains("class CompanionClient")));
        assert!(
            files
                .iter()
                .any(|(n, c)| n == "lumap_companion.mjs"
                    && c.contains("export class CompanionClient"))
        );
    }
}
