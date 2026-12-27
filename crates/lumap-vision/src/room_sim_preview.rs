//! Deterministic offline room-preview simulator and realistic projection compositor.
//!
//! Lets creators preview a film or folder of per-surface renders on a saved dark-room scan
//! photo (or a deterministic fallback room archetype when no scan photo exists) without turning
//! the projector on. Built around the core rules in
//! `todo/creator-offline-room-preview-simulator.md`:
//!
//! - **Black stays dark:** a `#000000` film pixel leaves the dimmed room-photo pixel unchanged.
//! - **Physical wall ceiling:** white in the film never lights a pixel brighter than the wall's
//!   own reflectance can return (`ambient * wall + proj_gain * wall * film`, clamped to 255).
//! - **No scan fallback:** synthesizes a deterministic [`RoomArchetype`] wall photo when no
//!   scan photo is provided, and marks `used_fallback_room = true`.
//! - **Plain words & safety:** uses `"Practice wall"` copy, refuses starting a preview while a
//!   live show is running, and never stores or exposes real camera device names.

use crate::image::Rgba;

/// Ambient photo multiplier at the *Dark* mark on the Room light slider.
pub const AMBIENT_DARK: f32 = 0.14;
/// Ambient photo multiplier at the *Dusk* mark on the Room light slider.
pub const AMBIENT_DUSK: f32 = 0.45;
/// Ambient photo multiplier at the *Day* mark on the Room light slider.
pub const AMBIENT_DAY: f32 = 1.0;
/// Share of projector white returned off a painted room wall in dark-room preview.
pub const DEFAULT_PROJECTOR_GAIN: f32 = 0.86;
/// Tolerance for deciding whether film and projector aspect ratios match.
pub const ASPECT_MATCH_TOL: f64 = 0.03;

/// Plain bar status shown while previewing a creator film without modifying the show.
pub const PREVIEW_BAR_TEXT: &str = "Trying a film. Your show is not changed.";

/// Three named marks on the *Room light* slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RoomLightPreset {
    /// Pitch-dark show room.
    #[default]
    Dark,
    /// Soft twilight ambient spill.
    Dusk,
    /// Full daylight room photo.
    Day,
}

impl RoomLightPreset {
    /// Slider position (`0.0..=1.0`) corresponding to this mark.
    #[must_use]
    pub const fn slider_value(self) -> f32 {
        match self {
            Self::Dark => 0.0,
            Self::Dusk => 0.5,
            Self::Day => 1.0,
        }
    }

    /// Plain label for the UI mark.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Dusk => "Dusk",
            Self::Day => "Day",
        }
    }
}

/// Deterministic built-in room layouts used when a show has no saved scan photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RoomArchetype {
    /// Bedroom wall with a wide mid-height shelf and side alcove.
    #[default]
    BedroomShelf,
    /// Living-room wall with a recessed door frame and skirting board.
    LivingDoorWall,
    /// Clean matte studio corner with two angled wall planes.
    StudioCorner,
    /// Narrow hallway wall featuring a centered display niche.
    HallwayNiche,
}

impl RoomArchetype {
    /// All built-in offline preview archetypes.
    pub const ALL: [Self; 4] = [
        Self::BedroomShelf,
        Self::LivingDoorWall,
        Self::StudioCorner,
        Self::HallwayNiche,
    ];

    /// Plain human-readable name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BedroomShelf => "Bedroom shelf",
            Self::LivingDoorWall => "Living-room door wall",
            Self::StudioCorner => "Studio corner",
            Self::HallwayNiche => "Hallway niche",
        }
    }
}

/// Configuration for compositing one preview frame on the Practice wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewRenderConfig {
    /// Room light slider value (`0.0` Dark, `0.5` Dusk, `1.0` Day).
    pub room_light: f32,
    /// Gain factor scaling projector light against wall reflectance (`0.0..=1.0`).
    pub projector_gain: f32,
    /// Draws subtle surface-boundary lines when true.
    pub show_outlines: bool,
    /// Fallback archetype used when no scan photo is available.
    pub fallback_archetype: RoomArchetype,
}

impl Default for PreviewRenderConfig {
    fn default() -> Self {
        Self {
            room_light: RoomLightPreset::Dark.slider_value(),
            projector_gain: DEFAULT_PROJECTOR_GAIN,
            show_outlines: false,
            fallback_archetype: RoomArchetype::BedroomShelf,
        }
    }
}

/// Axis-aligned normalized rectangle `[x0, y0, x1, y1]` drawn when outlines are enabled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineBox {
    /// Left normalized edge (`0.0..=1.0`).
    pub x0: f32,
    /// Top normalized edge (`0.0..=1.0`).
    pub y0: f32,
    /// Right normalized edge (`0.0..=1.0`).
    pub x1: f32,
    /// Bottom normalized edge (`0.0..=1.0`).
    pub y1: f32,
}

/// Output of rendering one offline preview frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFrameOutput {
    /// Composited Practice wall image.
    pub frame: Rgba,
    /// True when no scan photo was supplied and a built-in archetype room was rendered.
    pub used_fallback_room: bool,
}

/// Result of matching a folder of rendered files against project surface names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceFolderMatch {
    /// Matched `(surface_name, file_name)` pairs in surface order.
    pub matched: Vec<(String, String)>,
    /// Files that matched no surface name.
    pub unmatched_files: Vec<String>,
    /// Plain error message when zero files matched.
    pub error_message: Option<String>,
}

/// Aspect-ratio mismatch diagnostic comparing a film against the projector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AspectMismatch {
    /// Short ratio label for the film (e.g. `"4:3"`).
    pub film_ratio: String,
    /// Short ratio label for the projector (e.g. `"16:9"`).
    pub projector_ratio: String,
    /// Plain warning message matching the Practice wall copy.
    pub message: String,
}

/// Non-destructive Practice wall preview session state (never alters show cues until applied).
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSession {
    active: bool,
    room_light: f32,
    show_outlines: bool,
    sound_muted: bool,
    playhead_secs: f64,
    matched_surfaces: usize,
}

impl Default for PreviewSession {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewSession {
    /// Creates an inactive preview session with dark-room defaults.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active: false,
            room_light: 0.0,
            show_outlines: false,
            sound_muted: true,
            playhead_secs: 0.0,
            matched_surfaces: 0,
        }
    }

    /// Starts a preview unless a live show is currently running.
    pub fn enter(
        &mut self,
        in_live_show: bool,
        matched_surfaces: usize,
    ) -> Result<(), &'static str> {
        if in_live_show {
            return Err("Preview is not offered while a live show is running.");
        }
        self.active = true;
        self.playhead_secs = 0.0;
        self.matched_surfaces = matched_surfaces;
        Ok(())
    }

    /// Leaves preview without changing the underlying show.
    pub fn exit(&mut self) {
        self.active = false;
        self.playhead_secs = 0.0;
        self.matched_surfaces = 0;
    }

    /// Whether a temporary creator film is currently being previewed.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Current Room light slider (`0.0..=1.0`).
    #[must_use]
    pub const fn room_light(&self) -> f32 {
        self.room_light
    }

    /// Updates the Room light slider, clamped into `0.0..=1.0`.
    pub fn set_room_light(&mut self, value: f32) {
        self.room_light = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Whether surface outlines are shown over the preview.
    #[must_use]
    pub const fn show_outlines(&self) -> bool {
        self.show_outlines
    }

    /// Toggles surface outlines on the Practice wall preview.
    pub fn set_show_outlines(&mut self, show: bool) {
        self.show_outlines = show;
    }

    /// Whether preview audio is muted.
    #[must_use]
    pub const fn sound_muted(&self) -> bool {
        self.sound_muted
    }

    /// Sets preview audio mute state.
    pub fn set_sound_muted(&mut self, muted: bool) {
        self.sound_muted = muted;
    }

    /// Current scrub playhead position (seconds).
    #[must_use]
    pub const fn playhead_secs(&self) -> f64 {
        self.playhead_secs
    }

    /// Scrubs the playhead to `secs` (clamped non-negative).
    pub fn set_playhead_secs(&mut self, secs: f64) {
        self.playhead_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Confirmation line shown before *Use in my show* applies the film in one undo step.
    #[must_use]
    pub fn apply_confirmation(&self) -> String {
        let n = self.matched_surfaces;
        let noun = if n == 1 { "surface" } else { "surfaces" };
        format!("Adds the film to this show and puts it on {n} {noun}")
    }
}

/// Converts a normalized *Room light* slider value (`0.0..=1.0`) to a scan-photo multiplier.
#[must_use]
pub fn ambient_multiplier(room_light: f32) -> f32 {
    let t = if room_light.is_finite() {
        room_light.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if t <= 0.5 {
        let u = t * 2.0;
        AMBIENT_DARK + (AMBIENT_DUSK - AMBIENT_DARK) * u
    } else {
        let u = (t - 0.5) * 2.0;
        AMBIENT_DUSK + (AMBIENT_DAY - AMBIENT_DUSK) * u
    }
}

/// Deterministically synthesizes a matte room photo for `archetype` when no scan photo exists.
#[must_use]
pub fn render_archetype_room(archetype: RoomArchetype, width: u32, height: u32) -> Rgba {
    if width == 0 || height == 0 {
        return Rgba::new(width, height);
    }
    let wf = width.max(1) as f32;
    let hf = height.max(1) as f32;
    Rgba::from_fn(width, height, |x, y| {
        let u = (x as f32 + 0.5) / wf;
        let v = (y as f32 + 0.5) / hf;
        let grain = (((x.wrapping_mul(37) ^ y.wrapping_mul(17)) & 7) as f32 - 3.5) * 1.1;
        let [br, bg, bb] = archetype_albedo(archetype, u, v);
        [
            clamp_u8(br + grain),
            clamp_u8(bg + grain),
            clamp_u8(bb + grain),
            255,
        ]
    })
}

fn archetype_albedo(archetype: RoomArchetype, u: f32, v: f32) -> [f32; 3] {
    let shade = 0.90 + 0.14 * (1.0 - v);
    match archetype {
        RoomArchetype::BedroomShelf => {
            if (0.52..=0.58).contains(&v) && (0.12..=0.88).contains(&u) {
                [148.0 * shade, 128.0 * shade, 110.0 * shade]
            } else if v > 0.58 && v <= 0.61 && (0.12..=0.88).contains(&u) {
                [92.0, 88.0, 86.0]
            } else {
                [188.0 * shade, 184.0 * shade, 178.0 * shade]
            }
        }
        RoomArchetype::LivingDoorWall => {
            if (0.36..=0.64).contains(&u) && (0.18..=0.92).contains(&v) {
                [144.0 * shade, 134.0 * shade, 126.0 * shade]
            } else if v >= 0.92 {
                [112.0, 108.0, 104.0]
            } else {
                [194.0 * shade, 188.0 * shade, 180.0 * shade]
            }
        }
        RoomArchetype::StudioCorner => {
            let side = if u < 0.52 { 1.0 } else { 0.84 };
            [
                184.0 * shade * side,
                184.0 * shade * side,
                188.0 * shade * side,
            ]
        }
        RoomArchetype::HallwayNiche => {
            if (0.30..=0.70).contains(&u) && (0.24..=0.66).contains(&v) {
                [128.0 * shade, 124.0 * shade, 122.0 * shade]
            } else {
                [186.0 * shade, 180.0 * shade, 172.0 * shade]
            }
        }
    }
}

/// Composites a film frame onto a scan photo (or fallback archetype room) with physical wall
/// reflectance so `#000000` leaves the dimmed room unchanged and white never exceeds the wall's
/// reflective maximum.
#[must_use]
pub fn compose_preview_frame(
    room_photo: Option<&Rgba>,
    film: &Rgba,
    outlines: &[OutlineBox],
    config: &PreviewRenderConfig,
) -> PreviewFrameOutput {
    let (w, h) = (film.width, film.height);
    let has_photo = room_photo
        .is_some_and(|p| p.width == w && p.height == h && p.is_consistent() && w > 0 && h > 0);
    let fallback;
    let base = if has_photo {
        match room_photo {
            Some(p) => p,
            None => {
                fallback = render_archetype_room(config.fallback_archetype, w, h);
                &fallback
            }
        }
    } else {
        fallback = render_archetype_room(config.fallback_archetype, w, h);
        &fallback
    };

    if !film.is_consistent() || w == 0 || h == 0 {
        return PreviewFrameOutput {
            frame: base.clone(),
            used_fallback_room: !has_photo,
        };
    }

    let ambient = ambient_multiplier(config.room_light);
    let gain = if config.projector_gain.is_finite() {
        config.projector_gain.clamp(0.0, 1.0)
    } else {
        DEFAULT_PROJECTOR_GAIN
    };
    let mut frame = Rgba::new(w, h);
    for (dst, (wp, fp)) in frame
        .data
        .chunks_exact_mut(4)
        .zip(base.data.chunks_exact(4).zip(film.data.chunks_exact(4)))
    {
        let alpha = f32::from(fp[3]) / 255.0;
        for c in 0..3 {
            let wall = f32::from(wp[c]);
            let light = (f32::from(fp[c]) / 255.0) * alpha;
            let lit = wall * ambient + wall * light * gain;
            // Never exceed the wall's own reflective ceiling (max(wall, ambient*wall)).
            dst[c] = clamp_u8(lit.min(wall));
        }
        dst[3] = 255;
    }

    if config.show_outlines {
        draw_outlines(&mut frame, outlines);
    }

    PreviewFrameOutput {
        frame,
        used_fallback_room: !has_photo,
    }
}

fn draw_outlines(frame: &mut Rgba, outlines: &[OutlineBox]) {
    if frame.width == 0 || frame.height == 0 {
        return;
    }
    let wf = frame.width.saturating_sub(1) as f32;
    let hf = frame.height.saturating_sub(1) as f32;
    let color = [110_u8, 198_u8, 224_u8, 255_u8];
    for b in outlines {
        let x0 = (b.x0.clamp(0.0, 1.0) * wf).round() as u32;
        let x1 = (b.x1.clamp(0.0, 1.0) * wf).round() as u32;
        let y0 = (b.y0.clamp(0.0, 1.0) * hf).round() as u32;
        let y1 = (b.y1.clamp(0.0, 1.0) * hf).round() as u32;
        let (lx, rx) = (x0.min(x1), x0.max(x1));
        let (ty, by) = (y0.min(y1), y0.max(y1));
        for x in lx..=rx {
            frame.set(x, ty, color);
            frame.set(x, by, color);
        }
        for y in ty..=by {
            frame.set(lx, y, color);
            frame.set(rx, y, color);
        }
    }
}

/// Checks whether a film's aspect ratio matches the projector's aspect ratio.
#[must_use]
pub fn check_aspect_fit(
    film_w: u32,
    film_h: u32,
    proj_w: u32,
    proj_h: u32,
) -> Option<AspectMismatch> {
    if film_w == 0 || film_h == 0 || proj_w == 0 || proj_h == 0 {
        return None;
    }
    let film_ar = f64::from(film_w) / f64::from(film_h);
    let proj_ar = f64::from(proj_w) / f64::from(proj_h);
    if (film_ar - proj_ar).abs() / proj_ar <= ASPECT_MATCH_TOL {
        return None;
    }
    let film_ratio = ratio_label(film_w, film_h);
    let projector_ratio = ratio_label(proj_w, proj_h);
    let message = format!(
        "This film is {film_ratio} and your projector is {projector_ratio}. It will be stretched."
    );
    Some(AspectMismatch {
        film_ratio,
        projector_ratio,
        message,
    })
}

/// Matches a folder's file names case-insensitively by stem against surface names.
#[must_use]
pub fn match_surface_files(surface_names: &[&str], file_names: &[&str]) -> SurfaceFolderMatch {
    let mut matched = Vec::new();
    let mut used = vec![false; file_names.len()];

    for &surface in surface_names {
        let want = normalize_name(surface);
        if want.is_empty() {
            continue;
        }
        if let Some((idx, &fname)) = file_names
            .iter()
            .enumerate()
            .find(|(i, f)| !used[*i] && normalize_name(file_stem(f)) == want)
        {
            used[idx] = true;
            matched.push((surface.to_owned(), fname.to_owned()));
        }
    }

    let unmatched_files: Vec<String> = file_names
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i])
        .map(|(_, f)| (*f).to_owned())
        .collect();

    let error_message = if matched.is_empty() {
        let examples: Vec<String> = surface_names
            .iter()
            .take(2)
            .map(|s| format!("{s}.mp4"))
            .collect();
        let hint = if examples.is_empty() {
            "Door.mp4, Shelf.mp4".to_owned()
        } else {
            examples.join(", ")
        };
        Some(format!(
            "lumap could not match these files to your surfaces. Name them like the surfaces: {hint}."
        ))
    } else {
        None
    };

    SurfaceFolderMatch {
        matched,
        unmatched_files,
        error_message,
    }
}

fn ratio_label(w: u32, h: u32) -> String {
    let g = gcd(w, h).max(1);
    format!("{}:{}", w / g, h / g)
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn file_stem(name: &str) -> &str {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(idx) if idx > 0 => &base[..idx],
        _ => base,
    }
}

fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn clamp_u8(v: f32) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    v.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_film_leaves_dimmed_room_unchanged_and_white_respects_wall_ceiling() {
        let room = Rgba::from_fn(8, 8, |x, _| {
            let v = if x < 4 { 120 } else { 200 };
            [v, v - 10, v - 20, 255]
        });
        let black = Rgba::from_fn(8, 8, |_, _| [0, 0, 0, 255]);
        let white = Rgba::from_fn(8, 8, |_, _| [255, 255, 255, 255]);
        let cfg = PreviewRenderConfig {
            room_light: RoomLightPreset::Dark.slider_value(),
            ..PreviewRenderConfig::default()
        };

        let dark_out = compose_preview_frame(Some(&room), &black, &[], &cfg);
        assert!(!dark_out.used_fallback_room);
        let expected_left = (120.0_f32 * AMBIENT_DARK).round() as u8;
        assert_eq!(dark_out.frame.get(0, 0)[0], expected_left);

        let lit_out = compose_preview_frame(Some(&room), &white, &[], &cfg);
        for (wp, lp) in room
            .data
            .chunks_exact(4)
            .zip(lit_out.frame.data.chunks_exact(4))
        {
            assert!(lp[0] <= wp[0] && lp[1] <= wp[1] && lp[2] <= wp[2]);
            assert!(lp[0] > dark_out.frame.get(0, 0)[0]);
        }
    }

    #[test]
    fn no_scan_photo_uses_deterministic_archetype_fallback() {
        let film = Rgba::from_fn(32, 24, |_, _| [180, 90, 40, 255]);
        let cfg = PreviewRenderConfig {
            fallback_archetype: RoomArchetype::LivingDoorWall,
            show_outlines: true,
            ..PreviewRenderConfig::default()
        };
        let outlines = [OutlineBox {
            x0: 0.25,
            y0: 0.25,
            x1: 0.75,
            y1: 0.75,
        }];
        let a = compose_preview_frame(None, &film, &outlines, &cfg);
        let b = compose_preview_frame(None, &film, &outlines, &cfg);
        assert!(a.used_fallback_room);
        assert_eq!(a.frame, b.frame);
    }

    #[test]
    fn preview_session_refuses_live_show_and_exits_cleanly() {
        let mut session = PreviewSession::new();
        assert!(session.enter(true, 3).is_err());
        assert!(!session.is_active());

        assert!(session.enter(false, 3).is_ok());
        assert!(session.is_active());
        session.set_room_light(0.5);
        assert!((ambient_multiplier(session.room_light()) - AMBIENT_DUSK).abs() < 1e-6);
        assert_eq!(
            session.apply_confirmation(),
            "Adds the film to this show and puts it on 3 surfaces"
        );
        session.exit();
        assert!(!session.is_active());
        assert!((session.playhead_secs() - 0.0).abs() < 1e-9);
    }

    #[test]
    fn aspect_mismatch_and_surface_folder_matching_give_plain_messages() {
        let mismatch = check_aspect_fit(1024, 768, 1920, 1080);
        assert!(mismatch.is_some());
        if let Some(m) = mismatch {
            assert_eq!(
                m.message,
                "This film is 4:3 and your projector is 16:9. It will be stretched."
            );
        }
        assert!(check_aspect_fit(1280, 720, 1920, 1080).is_none());

        let hit = match_surface_files(
            &["Door", "Shelf"],
            &["clips/door.mp4", "SHELF.png", "other.mov"],
        );
        assert_eq!(hit.matched.len(), 2);
        assert_eq!(hit.unmatched_files, vec!["other.mov".to_owned()]);
        assert!(hit.error_message.is_none());

        let miss = match_surface_files(&["Door", "Shelf"], &["clip1.mp4"]);
        assert!(miss.matched.is_empty());
        assert_eq!(
            miss.error_message.as_deref(),
            Some("lumap could not match these files to your surfaces. Name them like the surfaces: Door.mp4, Shelf.mp4.")
        );
    }

    #[test]
    fn all_archetypes_render_non_empty_deterministic_buffers() {
        for arch in RoomArchetype::ALL {
            let a = render_archetype_room(arch, 24, 18);
            let b = render_archetype_room(arch, 24, 18);
            assert!(a.is_consistent());
            assert_eq!(a, b);
            assert!(a.data.chunks_exact(4).all(|p| p[3] == 255));
        }
    }
}
