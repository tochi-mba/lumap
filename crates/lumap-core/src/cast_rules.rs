//! Phone Cast media/link validation, Aim-and-Flick gesture thresholds, and customizable
//! Surface Drop / Conflict Rules (`CastRulesConfig`) persisted without bumping `SCHEMA_VERSION`.

use crate::ambient::zones::Zone;
use crate::companion::SafeMap;
use crate::project::{Project, SourceKind, WidgetKind};
use serde::{Deserialize, Serialize};

/// Maximum allowed cast image upload size (25 MB).
pub const MAX_CAST_IMAGE_BYTES: usize = 25 * 1024 * 1024;
/// Maximum allowed cast video upload size (250 MB).
pub const MAX_CAST_VIDEO_BYTES: usize = 250 * 1024 * 1024;
/// Maximum length for a cast plain-text note.
pub const MAX_CAST_TEXT_CHARS: usize = 2000;
/// Maximum length for a cast web URL.
pub const MAX_CAST_URL_CHARS: usize = 2048;
/// Default temporary overlay lifetime in seconds.
pub const DEFAULT_TEMPORARY_OVERLAY_SECS: u32 = 30;
/// Minimum upward swipe distance (pixels, negative Y = upward) for Aim & Flick.
pub const FLICK_DY_THRESHOLD_PX: f64 = -90.0;
/// Minimum upward swipe velocity (pixels/ms, negative Y = upward) for Aim & Flick.
pub const FLICK_VELOCITY_THRESHOLD_PX_PER_MS: f64 = -0.35;
/// Key under `Project::extra` for persisted surface drop / cast rules (zero schema bump).
pub const CAST_RULES_EXTRA_KEY: &str = "cast_rules";

/// Kind of payload cast from Phone Remote onto a mapped wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastKind {
    /// Web link (`http://` or `https://`).
    #[default]
    Url,
    /// Uploaded image (`.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`).
    Image,
    /// Uploaded video clip (`.mp4`, `.mov`, `.webm`, `.mkv`).
    Video,
    /// Plain-text note or message.
    TextNote,
    /// Named ambient preset / atmosphere.
    AmbientPreset,
}

impl CastKind {
    /// All cast payload kinds in UI display order.
    pub const ALL: [Self; 5] = [
        Self::Url,
        Self::Image,
        Self::Video,
        Self::TextNote,
        Self::AmbientPreset,
    ];

    /// Plain-English label for UI selectors and rules.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Url => "Web link",
            Self::Image => "Image",
            Self::Video => "Video clip",
            Self::TextNote => "Text note",
            Self::AmbientPreset => "Ambient preset",
        }
    }

    /// Wire slug used by Phone Remote APIs.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Image => "image",
            Self::Video => "video",
            Self::TextNote => "text_note",
            Self::AmbientPreset => "ambient_preset",
        }
    }

    /// Parses a cast kind slug, ignoring case.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        match norm.as_str() {
            "url" | "link" | "web" => Some(Self::Url),
            "image" | "photo" => Some(Self::Image),
            "video" | "clip" | "media" => Some(Self::Video),
            "text_note" | "text" | "note" => Some(Self::TextNote),
            "ambient_preset" | "preset" | "atmosphere" => Some(Self::AmbientPreset),
            _ => None,
        }
    }
}

/// What happens when casting onto a surface that already hosts a widget, follower, or piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Prompt a fast 3-tap thumb chooser on Phone Remote before altering the occupied wall.
    #[serde(alias = "ask_me")]
    AskEachTime,
    /// Crossfade cleanly (400 ms) to the cast item with a 5 s Undo option.
    #[default]
    #[serde(alias = "replace")]
    AutoReplaceExisting,
    /// Split or corner Picture-in-Picture using `SafeMap` so existing widgets stay legible.
    #[serde(alias = "tile_alongside")]
    SideBySideSplit,
    /// Append to the surface's playback/slideshow queue instead of interrupting.
    #[serde(alias = "queue_next")]
    StackQueue,
    /// Move the displaced item onto the best neighboring unoccupied visible wall.
    #[serde(alias = "bump_to_neighbor_wall")]
    RouteToFreeWall,
    /// Show the cast item briefly (configurable duration or video end), then fade back.
    TemporaryOverlay,
}

impl ConflictPolicy {
    /// All conflict policies in UI display order.
    pub const ALL: [Self; 6] = [
        Self::AutoReplaceExisting,
        Self::SideBySideSplit,
        Self::StackQueue,
        Self::RouteToFreeWall,
        Self::TemporaryOverlay,
        Self::AskEachTime,
    ];

    /// Plain-English label for desktop & phone UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AskEachTime => "Ask each time",
            Self::AutoReplaceExisting => "Replace existing",
            Self::SideBySideSplit => "Tile alongside (split / PiP)",
            Self::StackQueue => "Queue next",
            Self::RouteToFreeWall => "Bump to free wall",
            Self::TemporaryOverlay => "Temporary overlay",
        }
    }

    /// Short description shown in tooltips and phone rule drawers.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::AskEachTime => {
                "Prompt a quick 3-tap choice on your phone whenever the wall is occupied."
            }
            Self::AutoReplaceExisting => {
                "Crossfade smoothly to the cast item with a 5 second Undo toast."
            }
            Self::SideBySideSplit => {
                "Split or corner PiP using SafeMap so existing widgets stay readable."
            }
            Self::StackQueue => {
                "Append photos or clips onto this wall's queue without cutting off playback."
            }
            Self::RouteToFreeWall => {
                "Shift the existing widget or follower onto the nearest free wall."
            }
            Self::TemporaryOverlay => {
                "Show briefly over the wall, then fade calmly back to what was playing."
            }
        }
    }

    /// Wire slug used by JSON DTOs.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::AskEachTime => "ask_each_time",
            Self::AutoReplaceExisting => "auto_replace_existing",
            Self::SideBySideSplit => "side_by_side_split",
            Self::StackQueue => "stack_queue",
            Self::RouteToFreeWall => "route_to_free_wall",
            Self::TemporaryOverlay => "temporary_overlay",
        }
    }

    /// Parses a policy slug or alias, ignoring case.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        match norm.as_str() {
            "ask_each_time" | "ask_me" | "ask" => Some(Self::AskEachTime),
            "auto_replace_existing" | "replace" => Some(Self::AutoReplaceExisting),
            "side_by_side_split" | "tile_alongside" | "split" | "pip" => {
                Some(Self::SideBySideSplit)
            }
            "stack_queue" | "queue_next" | "queue" => Some(Self::StackQueue),
            "route_to_free_wall" | "bump_to_neighbor_wall" | "bump" => Some(Self::RouteToFreeWall),
            "temporary_overlay" | "overlay" => Some(Self::TemporaryOverlay),
            _ => None,
        }
    }
}

/// Optional filter matching what currently occupies the target surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetWidgetFilter {
    /// Matches any occupied surface regardless of widget kind.
    #[default]
    AnyWidget,
    /// Matches Clock pieces.
    Clock,
    /// Matches pinned/active Follower screens.
    Follower,
    /// Matches Video or Now Playing pieces.
    VideoOrMedia,
    /// Matches Timer / Pomodoro / Countdown widgets.
    Timer,
    /// Matches Message Board / To-do / Quote widgets.
    MessageBoard,
    /// Matches Photo Frame / Image pieces.
    PhotoFrame,
    /// Matches active Wall Game surfaces.
    Game,
    /// Matches Weather / Calendar / Agenda widgets.
    WeatherCalendar,
}

impl TargetWidgetFilter {
    /// All target widget filters in UI display order.
    pub const ALL: [Self; 9] = [
        Self::AnyWidget,
        Self::Clock,
        Self::Follower,
        Self::VideoOrMedia,
        Self::Timer,
        Self::MessageBoard,
        Self::PhotoFrame,
        Self::Game,
        Self::WeatherCalendar,
    ];

    /// Plain-English label for rule builders.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AnyWidget => "Any widget or piece",
            Self::Clock => "Clock",
            Self::Follower => "Follower screen",
            Self::VideoOrMedia => "Video or Now Playing",
            Self::Timer => "Timer & Pomodoro",
            Self::MessageBoard => "Message board",
            Self::PhotoFrame => "Photo frame",
            Self::Game => "Wall game",
            Self::WeatherCalendar => "Weather & Calendar",
        }
    }

    /// Classifies an existing [`SourceKind`] into its specific [`TargetWidgetFilter`].
    #[must_use]
    pub const fn from_source_kind(kind: &SourceKind) -> Self {
        match kind {
            SourceKind::Clock { .. } => Self::Clock,
            SourceKind::Video { .. } | SourceKind::Sequence { .. } | SourceKind::NowPlaying(_) => {
                Self::VideoOrMedia
            }
            SourceKind::Image { .. } => Self::PhotoFrame,
            SourceKind::Widget(w) => match w.kind {
                WidgetKind::TimerPomodoro | WidgetKind::Countdown => Self::Timer,
                WidgetKind::PhotoFrame => Self::PhotoFrame,
                WidgetKind::MessageBoard | WidgetKind::TodoList | WidgetKind::QuoteOfDay => {
                    Self::MessageBoard
                }
                WidgetKind::WeatherLocal
                | WidgetKind::DayAgenda
                | WidgetKind::MoonSun
                | WidgetKind::HabitGrid
                | WidgetKind::StatusTiles => Self::WeatherCalendar,
                WidgetKind::AudioScope
                | WidgetKind::BreathPacer
                | WidgetKind::KineticType
                | WidgetKind::SystemHud => Self::AnyWidget,
            },
            _ => Self::AnyWidget,
        }
    }

    /// True if `self` matches an occupant list containing `occupant_kinds`.
    #[must_use]
    pub fn matches_occupant(self, occupant: Self) -> bool {
        self == Self::AnyWidget || self == occupant
    }
}

/// One conditional override rule for casting onto an occupied surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CastRuleOverride {
    /// Unique rule identifier.
    pub id: String,
    /// Optional target surface id (`None` = applies to all walls).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_id: Option<String>,
    /// Optional cast payload kind (`None` = applies to all cast kinds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast_kind: Option<CastKind>,
    /// Filter on what currently occupies the target wall.
    pub existing_filter: TargetWidgetFilter,
    /// Policy applied when this rule matches.
    pub policy: ConflictPolicy,
    /// Overlay duration in seconds when `policy == ConflictPolicy::TemporaryOverlay`.
    pub overlay_secs: u32,
}

impl Default for CastRuleOverride {
    fn default() -> Self {
        Self {
            id: String::new(),
            surface_id: None,
            cast_kind: None,
            existing_filter: TargetWidgetFilter::AnyWidget,
            policy: ConflictPolicy::AutoReplaceExisting,
            overlay_secs: DEFAULT_TEMPORARY_OVERLAY_SECS,
        }
    }
}

impl CastRuleOverride {
    /// Returns a sanitised copy with trimmed strings and clamped bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            id: self.id.trim().to_string(),
            surface_id: self
                .surface_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            cast_kind: self.cast_kind,
            existing_filter: self.existing_filter,
            policy: self.policy,
            overlay_secs: self.overlay_secs.clamp(5, 300),
        }
    }

    fn specificity_score(
        &self,
        surface_id: &str,
        cast_kind: CastKind,
        occupants: &[TargetWidgetFilter],
    ) -> Option<u8> {
        if let Some(ref sid) = self.surface_id {
            if sid != surface_id {
                return None;
            }
        }
        if let Some(ck) = self.cast_kind {
            if ck != cast_kind {
                return None;
            }
        }
        if self.existing_filter != TargetWidgetFilter::AnyWidget
            && !occupants
                .iter()
                .any(|o| self.existing_filter.matches_occupant(*o))
        {
            return None;
        }
        let mut score = 1u8;
        if self.surface_id.is_some() {
            score += 4;
        }
        if self.cast_kind.is_some() {
            score += 2;
        }
        if self.existing_filter != TargetWidgetFilter::AnyWidget {
            score += 3;
        }
        Some(score)
    }
}

/// Complete customizable surface drop & cast ruleset (zero `SCHEMA_VERSION` bump).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CastRulesConfig {
    /// Global fallback conflict policy when casting onto an occupied surface.
    pub default_policy: ConflictPolicy,
    /// Default temporary overlay duration in seconds (`5..=300`, default `30`).
    pub temporary_overlay_secs: u32,
    /// Ordered custom override rules by surface, cast kind, or existing widget.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<CastRuleOverride>,
}

impl Default for CastRulesConfig {
    fn default() -> Self {
        Self {
            default_policy: ConflictPolicy::AutoReplaceExisting,
            temporary_overlay_secs: DEFAULT_TEMPORARY_OVERLAY_SECS,
            rules: Vec::new(),
        }
    }
}

impl CastRulesConfig {
    /// True when at default settings with no custom rules.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Returns a copy with clamped bounds and trimmed rule strings.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            default_policy: self.default_policy,
            temporary_overlay_secs: self.temporary_overlay_secs.clamp(5, 300),
            rules: self.rules.iter().map(CastRuleOverride::sanitised).collect(),
        }
    }

    /// Generates a unique slug id for a new override rule.
    #[must_use]
    pub fn fresh_rule_id(&self, hint: &str) -> String {
        let base: String = hint
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let base = if base.is_empty() { "rule" } else { &base };
        if !self.rules.iter().any(|r| r.id == base) {
            return base.to_string();
        }
        for i in 2..=self.rules.len() + 4 {
            let cand = format!("{base}-{i}");
            if !self.rules.iter().any(|r| r.id == cand) {
                return cand;
            }
        }
        format!("{base}-new")
    }

    /// Resolves the active [`ConflictPolicy`] and overlay duration for casting `cast_kind` onto
    /// `surface_id` given current `occupants`.
    #[must_use]
    pub fn resolve_policy(
        &self,
        surface_id: &str,
        cast_kind: CastKind,
        occupants: &[TargetWidgetFilter],
    ) -> (ConflictPolicy, u32) {
        if occupants.is_empty() {
            return (
                ConflictPolicy::AutoReplaceExisting,
                self.temporary_overlay_secs,
            );
        }
        let mut best: Option<(u8, ConflictPolicy, u32)> = None;
        for rule in &self.rules {
            if let Some(score) = rule.specificity_score(surface_id, cast_kind, occupants) {
                if best.is_none_or(|(b, _, _)| score > b) {
                    best = Some((score, rule.policy, rule.overlay_secs.clamp(5, 300)));
                }
            }
        }
        best.map_or(
            (
                self.default_policy,
                self.temporary_overlay_secs.clamp(5, 300),
            ),
            |(_, p, s)| (p, s),
        )
    }
}

/// Reads [`CastRulesConfig`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_cast_rules_config(project: &Project) -> CastRulesConfig {
    project
        .extra
        .get(CAST_RULES_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<CastRulesConfig>().ok())
        .map(|c| c.sanitised())
        .unwrap_or_default()
}

/// Persists `cfg` into `project.extra`, omitting the key when empty/default.
pub fn write_cast_rules_config(project: &mut Project, cfg: &CastRulesConfig) {
    let clean = cfg.sanitised();
    if clean.is_empty() {
        project.extra.remove(CAST_RULES_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(CAST_RULES_EXTRA_KEY.into(), v);
    }
}

/// Validates a cast URL strictly (`http://` or `https://` only, rejecting `javascript:`/`file:`/control chars).
pub fn validate_cast_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a web link starting with http:// or https://.".into());
    }
    if trimmed.chars().count() > MAX_CAST_URL_CHARS {
        return Err(format!(
            "Link exceeds {MAX_CAST_URL_CHARS} character limit."
        ));
    }
    if trimmed.chars().any(char::is_control) || trimmed.contains(char::is_whitespace) {
        return Err("Web link cannot contain spaces or control characters.".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| "Only http:// and https:// links are allowed.".to_string())?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.starts_with('.') || host.contains("..") {
        return Err("Web link is missing a valid host name.".into());
    }
    Ok(trimmed.to_string())
}

/// Sanitizes an uploaded filename against path traversal (`../`, `/`, `\`, null bytes).
#[must_use]
pub fn sanitize_upload_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let mut out = String::with_capacity(base.len().min(96));
    for ch in base.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch == ' ' {
            out.push('_');
        }
        if out.len() >= 96 {
            break;
        }
    }
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let cleaned = out.trim_matches('.').to_string();
    if cleaned.is_empty() {
        "cast-upload.bin".to_string()
    } else {
        cleaned
    }
}

/// Metadata returned after validating an image or video cast upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedUpload {
    /// Sanitized safe filename (no path separators or `..`).
    pub safe_filename: String,
    /// Detected canonical MIME type.
    pub mime: &'static str,
    /// Lowercase file extension.
    pub ext: String,
    /// Resolved cast kind (`Image` or `Video`).
    pub kind: CastKind,
}

/// Validates upload size, extension, filename safety, and magic bytes for an image or video cast.
pub fn validate_cast_upload(
    kind: CastKind,
    filename: &str,
    size_bytes: usize,
    header: &[u8],
) -> Result<ValidatedUpload, String> {
    let safe_filename = sanitize_upload_filename(filename);
    let ext = safe_filename
        .rsplit('.')
        .next()
        .filter(|e| *e != safe_filename)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if size_bytes == 0 {
        return Err("Uploaded file is empty.".into());
    }

    match kind {
        CastKind::Image => {
            if size_bytes > MAX_CAST_IMAGE_BYTES {
                return Err("Image exceeds 25 MB limit.".into());
            }
            let mime = validate_image_magic(&ext, header)?;
            Ok(ValidatedUpload {
                safe_filename,
                mime,
                ext,
                kind,
            })
        }
        CastKind::Video => {
            if size_bytes > MAX_CAST_VIDEO_BYTES {
                return Err("Video exceeds 250 MB limit.".into());
            }
            let mime = validate_video_magic(&ext, header)?;
            Ok(ValidatedUpload {
                safe_filename,
                mime,
                ext,
                kind,
            })
        }
        _ => Err("Only image and video files can be uploaded here.".into()),
    }
}

fn validate_image_magic(ext: &str, header: &[u8]) -> Result<&'static str, String> {
    match ext {
        "png" => {
            if header.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                Ok("image/png")
            } else {
                Err("File does not look like a valid PNG image.".into())
            }
        }
        "jpg" | "jpeg" => {
            if header.starts_with(&[0xFF, 0xD8, 0xFF]) {
                Ok("image/jpeg")
            } else {
                Err("File does not look like a valid JPEG image.".into())
            }
        }
        "gif" => {
            if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
                Ok("image/gif")
            } else {
                Err("File does not look like a valid GIF image.".into())
            }
        }
        "webp" => {
            if header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
                Ok("image/webp")
            } else {
                Err("File does not look like a valid WebP image.".into())
            }
        }
        _ => Err("Unsupported image format. Use PNG, JPG, WebP, or GIF.".into()),
    }
}

fn validate_video_magic(ext: &str, header: &[u8]) -> Result<&'static str, String> {
    match ext {
        "mp4" | "mov" => {
            let is_iso = header.len() >= 8
                && matches!(
                    &header[4..8],
                    b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free"
                );
            if is_iso {
                Ok(if ext == "mov" {
                    "video/quicktime"
                } else {
                    "video/mp4"
                })
            } else {
                Err("File does not look like a valid MP4 or MOV video.".into())
            }
        }
        "webm" | "mkv" => {
            if header.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
                Ok(if ext == "webm" {
                    "video/webm"
                } else {
                    "video/x-matroska"
                })
            } else {
                Err("File does not look like a valid WebM or MKV video.".into())
            }
        }
        _ => Err("Unsupported video format. Use MP4, MOV, WebM, or MKV.".into()),
    }
}

/// Computes balanced `(existing_zone, cast_zone)` when [`ConflictPolicy::SideBySideSplit`] applies.
/// Keeps existing widgets (e.g. Clock or Weather) unobstructed in a readable strip or corner.
#[must_use]
pub fn compute_side_by_side_zones(
    existing_zone: Option<Zone>,
    safe_map: Option<&SafeMap>,
    surface_id: &str,
) -> (Zone, Zone) {
    let default_existing = Zone::new(0.02, 0.04, 0.34, 0.92);
    let default_cast = Zone::new(0.38, 0.04, 0.60, 0.92);
    let Some(map) = safe_map else {
        let ex = existing_zone.unwrap_or(default_existing);
        let cast = if ex.x + ex.w * 0.5 > 0.5 {
            Zone::new(0.02, 0.04, 0.60, 0.92)
        } else {
            default_cast
        };
        return (ex, cast);
    };

    let left = Zone::new(0.02, 0.04, 0.34, 0.92);
    let right = Zone::new(0.38, 0.04, 0.60, 0.92);
    let ex = existing_zone.unwrap_or(left);
    let left_score = zone_legibility(map, surface_id, left);
    let right_score = zone_legibility(map, surface_id, right);
    if left_score >= right_score {
        (ex, right)
    } else {
        (
            Zone::new(0.64, 0.04, 0.34, 0.92),
            Zone::new(0.02, 0.04, 0.60, 0.92),
        )
    }
}

fn zone_legibility(map: &SafeMap, _surface_id: &str, zone: Zone) -> f32 {
    let cx = (zone.x + zone.w * 0.5) as f32;
    let cy = (zone.y + zone.h * 0.5) as f32;
    let res = map.resolve([cx, cy], [zone.w as f32, zone.h as f32]);
    res.legibility
}

/// Picks the best neighboring unoccupied visible wall for [`ConflictPolicy::RouteToFreeWall`].
#[must_use]
pub fn pick_free_neighbor_wall(
    from_surface: &str,
    surfaces: &[(String, [f32; 4])],
    occupied_surfaces: &[String],
) -> Option<String> {
    let origin = surfaces
        .iter()
        .find(|(id, _)| id == from_surface)
        .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]);
    let mut candidates: Vec<(&str, f32)> = surfaces
        .iter()
        .filter(|(id, _)| id != from_surface && !occupied_surfaces.iter().any(|o| o == id))
        .map(|(id, r)| {
            let dist = origin.map_or(0.0, |o| {
                let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
                (c[0] - o[0]).hypot(c[1] - o[1])
            });
            (id.as_str(), dist)
        })
        .collect();
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(b.0)));
    candidates.first().map(|(id, _)| (*id).to_string())
}

/// Result of evaluating a phone Aim-and-Flick swipe gesture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlickDecision {
    /// True when the swipe qualifies as an intentional upward throw (`dy < -90 px` & fast upward velocity).
    pub launched: bool,
    /// Target surface locked at `touchstart`, unchanged by mid-swipe wrist wobble.
    pub target_surface: Option<String>,
}

/// Evaluates an Aim-and-Flick swipe using the target surface locked at `touchstart`.
#[must_use]
pub fn evaluate_flick_gesture(
    dx_px: f64,
    dy_px: f64,
    dt_ms: f64,
    locked_surface: Option<&str>,
) -> FlickDecision {
    let valid = dx_px.is_finite() && dy_px.is_finite() && dt_ms.is_finite() && dt_ms > 0.0;
    let target = locked_surface
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if !valid || target.is_none() {
        return FlickDecision {
            launched: false,
            target_surface: target,
        };
    }
    let velocity = dy_px / dt_ms.max(1.0);
    let upward_dominant = dy_px.abs() > dx_px.abs() * 1.25;
    let launched = dy_px < FLICK_DY_THRESHOLD_PX
        && velocity <= FLICK_VELOCITY_THRESHOLD_PX_PER_MS
        && upward_dominant;
    FlickDecision {
        launched,
        target_surface: target,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn cast_rules_config_round_trips_in_project_extra_and_resolves_specificity() {
        let mut proj = Project::default();
        let mut cfg = CastRulesConfig {
            default_policy: ConflictPolicy::AutoReplaceExisting,
            temporary_overlay_secs: 45,
            rules: vec![
                CastRuleOverride {
                    id: "clock-split".into(),
                    surface_id: None,
                    cast_kind: None,
                    existing_filter: TargetWidgetFilter::Clock,
                    policy: ConflictPolicy::SideBySideSplit,
                    overlay_secs: 30,
                },
                CastRuleOverride {
                    id: "bedroom-video-ask".into(),
                    surface_id: Some("bedroom".into()),
                    cast_kind: Some(CastKind::Video),
                    existing_filter: TargetWidgetFilter::Clock,
                    policy: ConflictPolicy::AskEachTime,
                    overlay_secs: 30,
                },
            ],
        };
        write_cast_rules_config(&mut proj, &cfg);
        let reloaded = read_cast_rules_config(&proj);
        assert_eq!(reloaded, cfg);

        // Specific bedroom + video + clock wins over generic clock rule.
        assert_eq!(
            reloaded
                .resolve_policy("bedroom", CastKind::Video, &[TargetWidgetFilter::Clock])
                .0,
            ConflictPolicy::AskEachTime
        );
        // Living wall + url + clock matches generic clock split rule.
        assert_eq!(
            reloaded
                .resolve_policy("living", CastKind::Url, &[TargetWidgetFilter::Clock])
                .0,
            ConflictPolicy::SideBySideSplit
        );
        // Empty wall always places cleanly.
        assert_eq!(
            reloaded.resolve_policy("living", CastKind::Image, &[]).0,
            ConflictPolicy::AutoReplaceExisting
        );
        cfg.rules.clear();
        assert!(!cfg.is_empty());
    }

    #[test]
    fn url_and_upload_validation_rejects_traversal_bad_schemes_and_oversize() {
        assert!(validate_cast_url("https://example.com/clip").is_ok());
        assert!(validate_cast_url("http://192.168.1.5:8080/wall").is_ok());
        assert!(validate_cast_url("javascript:alert(1)").is_err());
        assert!(validate_cast_url("file:///etc/passwd").is_err());

        assert_eq!(sanitize_upload_filename("../../etc/passwd"), "passwd");
        assert_eq!(
            sanitize_upload_filename("..\\..\\photo 1.png"),
            "photo_1.png"
        );

        let png_hdr = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert!(validate_cast_upload(CastKind::Image, "../pic.png", 1024, &png_hdr).is_ok());
        assert!(validate_cast_upload(
            CastKind::Image,
            "pic.png",
            MAX_CAST_IMAGE_BYTES + 1,
            &png_hdr
        )
        .is_err());
        assert!(validate_cast_upload(CastKind::Image, "pic.png", 512, b"notpng").is_err());

        let mp4_hdr = [0, 0, 0, 24, b'f', b't', b'y', b'p', b'm', b'p', b'4', b'2'];
        let err = validate_cast_upload(
            CastKind::Video,
            "clip.mp4",
            MAX_CAST_VIDEO_BYTES + 1,
            &mp4_hdr,
        )
        .unwrap_err();
        assert!(err.contains("250 MB"));
        assert!(validate_cast_upload(CastKind::Video, "clip.mp4", 10_000, &mp4_hdr).is_ok());
    }

    #[test]
    fn flick_and_neighbor_wall_helpers_behave_deterministically() {
        let up = evaluate_flick_gesture(12.0, -140.0, 120.0, Some("bedroom"));
        assert!(up.launched);
        assert_eq!(up.target_surface.as_deref(), Some("bedroom"));

        let slow = evaluate_flick_gesture(0.0, -110.0, 900.0, Some("bedroom"));
        assert!(!slow.launched);

        let surfaces = vec![
            ("wall-a".into(), [0.0, 0.0, 0.3, 1.0]),
            ("wall-b".into(), [0.35, 0.0, 0.3, 1.0]),
            ("wall-c".into(), [0.7, 0.0, 0.3, 1.0]),
        ];
        assert_eq!(
            pick_free_neighbor_wall("wall-a", &surfaces, &["wall-b".into()]),
            Some("wall-c".into())
        );
    }
}
