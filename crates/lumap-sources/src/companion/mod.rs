//! Live AI Companion projector frame generator (face, orbital halo, animated speech/thinking
//! indicators, and status cards on transparent background) plus wide bubble separation.

pub mod bubble;

pub use bubble::{
    adaptive_font_size, adaptive_font_size_for_bubble, page_durations, render_bubble, speech_pages,
    speech_pages_for, CompanionBubbleSource, BUBBLE_HEIGHT, BUBBLE_WIDTH,
};

use crate::banner::layout::{BOLD, REGULAR};
use crate::companion_rig::{render_rig_once, RigCache};
use crate::status::canvas::{mix, Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use bubble::{apply_dark_plates, draw_inline_bubble, draw_inline_thinking_dots, wrap_lines};
use lumap_core::companion::{AvatarRig, AvatarStyle, CompanionCard, CompanionMood};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

pub(super) fn bold_font() -> Option<&'static FontRef<'static>> {
    static FONT: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    FONT.get_or_init(|| FontRef::try_from_slice(BOLD).ok())
        .as_ref()
}

pub(super) fn regular_font() -> Option<&'static FontRef<'static>> {
    static FONT: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    FONT.get_or_init(|| FontRef::try_from_slice(REGULAR).ok())
        .as_ref()
}

/// Companion overlay frame-rate cap (smooth eyes/speech animation at low CPU).
pub(super) const FPS: f64 = 24.0;
/// Width & height in pixels of the square companion face frame.
pub const RENDER_SIZE: u32 = 640;

/// Live snapshot shared between the editor state and the render [`FrameSource`] threads.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // independent render state flags
pub struct CompanionRenderState {
    /// Companion display name.
    pub name: String,
    /// Optional image file used as avatar instead of the procedural face.
    pub avatar_path: String,
    /// Optional animated sprite/layered avatar rig.
    pub avatar_rig: Option<AvatarRig>,
    /// Procedural avatar visual style when no image/rig is active.
    pub style: AvatarStyle,
    /// Primary accent RGBA tint (`0..=1`).
    pub accent: [f32; 4],
    /// Current expression mood.
    pub mood: CompanionMood,
    /// Active speech bubble text, when speaking or replying.
    pub speech: Option<String>,
    /// True while audio/lip animation is actively running.
    pub speaking: bool,
    /// Optional rich structured card shown below the face.
    pub card: Option<CompanionCard>,
    /// Eye/pupil gaze vector (`-1..=1`, from camera tracking or target surface).
    pub look_dir: [f32; 2],
    /// Current spatial legibility (`0..=1`) for subtle status feedback.
    pub legibility: f32,
    /// Automatically scale speech bubble text slightly larger on softer surfaces (`legibility < 0.75`).
    pub adaptive_text_scale: bool,
    /// Brief vertical nod beat while acknowledging a just-received prompt (`Heard`).
    pub nod: bool,
    /// Eyes look slightly up and away while thinking (`Thinking`).
    pub eyes_up_away: bool,
    /// Show three animated thinking dots above the head before words appear.
    pub thinking_dots: bool,
    /// Projector pixel dimensions `(width, height)` for readable adaptive word sizing.
    pub proj_size: (u32, u32),
    /// Local scan blur radius (px) under the bubble placement.
    pub blur_px: f32,
    /// Extra text enlargement for viewers standing far from the wall.
    pub far_away: bool,
    /// Active zero-based page index within the paginated speech bubble.
    pub page_index: usize,
    /// Total number of pages for the current speech utterance.
    pub page_count: usize,
    /// Normalized projector width (`0.44..=0.84`) reserved for the companion's speech bubble.
    pub bubble_width: f32,
    /// True when words render on the separate [`CompanionBubbleSource`] surface rather than inline.
    pub separate_bubble: bool,
    /// True when no surface can fit a readable bubble (speak only, do not draw cramped text).
    pub suppress_bubble: bool,
    /// Live mouth openness (`0.0..=1.0`) measured in 20 ms steps from the spoken WAV, or `None`
    /// when speaking silently without an audio waveform.
    pub mouth_open: Option<f32>,
    /// Subtle horizontal/vertical sway and posture offset in frame fraction (`-0.022..=0.022`).
    pub motion_offset: [f32; 2],
    /// Colour warmth shift (`-0.25..=1.0`, `0.0` neutral) from slow room mood.
    pub warmth: f32,
    /// Optional uneven-blink override (`Some(true)` shut, `Some(false)` open, `None` fallback).
    pub blink: Option<bool>,
    /// Gentle beat-synchronised nod intensity (`0.0..=1.0`) when the beat is sure.
    pub beat_nod: f32,
    /// Posture indicator (`-1.0` sleepy droop .. `+1.0` wake stretch).
    pub posture: f32,
    /// True when Calm mode halves idle motion and expression amplitude.
    pub calm: bool,
    /// True while a film/video plays so idle motion and ring pulse flicker pause.
    pub film_playing: bool,
}

impl Default for CompanionRenderState {
    fn default() -> Self {
        Self {
            name: "Nova".into(),
            avatar_path: String::new(),
            avatar_rig: None,
            style: AvatarStyle::Face,
            accent: [0.35, 0.90, 1.0, 1.0],
            mood: CompanionMood::Neutral,
            speech: None,
            speaking: false,
            card: None,
            look_dir: [0.0, 0.0],
            legibility: 1.0,
            adaptive_text_scale: true,
            nod: false,
            eyes_up_away: false,
            thinking_dots: false,
            proj_size: (1920, 1080),
            blur_px: 0.0,
            far_away: false,
            page_index: 0,
            page_count: 1,
            bubble_width: 0.44,
            separate_bubble: false,
            suppress_bubble: false,
            mouth_open: None,
            motion_offset: [0.0, 0.0],
            warmth: 0.0,
            blink: None,
            beat_nod: 0.0,
            posture: 0.0,
            calm: false,
            film_playing: false,
        }
    }
}

pub(super) fn mood_rgb(state: &CompanionRenderState) -> Rgb {
    let accent: Rgb = [
        state.accent[0].clamp(0.05, 1.0),
        state.accent[1].clamp(0.05, 1.0),
        state.accent[2].clamp(0.05, 1.0),
    ];
    let base = match state.mood {
        CompanionMood::Alert => [1.0, 0.45, 0.30],
        CompanionMood::Happy => mix(accent, [0.85, 1.0, 0.45], 0.35),
        CompanionMood::Thinking => mix(accent, [0.70, 0.60, 1.0], 0.35),
        CompanionMood::Listening => [0.40, 0.95, 0.72],
        CompanionMood::Sleepy => mix(accent, [0.40, 0.45, 0.60], 0.55),
        CompanionMood::Neutral | CompanionMood::Speaking => accent,
    };
    let w = if state.warmth.is_finite() {
        state.warmth.clamp(-0.25, 1.0)
    } else {
        0.0
    };
    if w > 0.001 {
        mix(base, [1.0, 0.78, 0.44], (w * 0.28).clamp(0.0, 0.30))
    } else if w < -0.001 {
        mix(base, [0.74, 0.90, 1.0], (-w * 0.22).clamp(0.0, 0.15))
    } else {
        base
    }
}

struct CachedAvatar {
    path: PathBuf,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// [`FrameSource`] that renders [`CompanionRenderState`] on demand.
pub struct CompanionFrameSource {
    shared: Arc<Mutex<CompanionRenderState>>,
    canvas: Canvas,
    avatar: Option<CachedAvatar>,
    failed_path: Option<String>,
    rig: RigCache,
    drawn: Option<(i64, CompanionRenderState, Arc<Frame>)>,
}

impl CompanionFrameSource {
    /// Builds a source reading live state from `shared`.
    #[must_use]
    pub fn new(shared: Arc<Mutex<CompanionRenderState>>) -> Self {
        Self {
            shared,
            canvas: Canvas::new(RENDER_SIZE, RENDER_SIZE),
            avatar: None,
            failed_path: None,
            rig: RigCache::default(),
            drawn: None,
        }
    }

    fn sync_avatar(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            self.avatar = None;
            self.failed_path = None;
            return;
        }
        if self.avatar.as_ref().is_some_and(|a| a.path == *trimmed)
            || self.failed_path.as_deref() == Some(trimmed)
        {
            return;
        }
        let Ok(img) = crate::local_path::open_image(trimmed) else {
            self.failed_path = Some(trimmed.to_string());
            return;
        };
        let (w, h) = (img.width().max(1), img.height().max(1));
        let resized = if w > 320 || h > 320 {
            img.resize(320, 320, image::imageops::FilterType::Triangle)
                .to_rgba8()
        } else {
            img.to_rgba8()
        };
        let (rw, rh) = resized.dimensions();
        self.failed_path = None;
        self.avatar = Some(CachedAvatar {
            path: PathBuf::from(trimmed),
            width: rw,
            height: rh,
            rgba: resized.into_raw(),
        });
    }
}

impl FrameSource for CompanionFrameSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        self.sync_avatar(&state.avatar_path);
        let tick = (t * FPS).floor() as i64;
        if let Some((at, prev_state, frame)) = &self.drawn {
            if *at == tick && *prev_state == state {
                return Some(Arc::clone(frame));
            }
        }
        let is_speaking = state.mouth_open.map_or_else(
            || state.speaking || matches!(state.mood, CompanionMood::Speaking),
            |lvl| lvl > 0.01,
        );
        let rig_frame = state
            .avatar_rig
            .as_ref()
            .and_then(|r| self.rig.render_rig(r, state.mood, is_speaking, t));
        let av_ref = if let Some((w, h, bytes, bob)) = rig_frame {
            Some((w, h, bytes, bob))
        } else {
            self.avatar
                .as_ref()
                .map(|a| (a.width, a.height, a.rgba.as_slice(), 0.0))
        };
        let mut rgba = Vec::new();
        let plates = render_into(&state, av_ref, t, &mut self.canvas, &mut rgba);
        let mut built = Frame {
            width: self.canvas.width,
            height: self.canvas.height,
            rgba,
        };
        apply_dark_plates(&mut built, &plates);
        let frame = Arc::new(built);
        self.drawn = Some((tick, state, Arc::clone(&frame)));
        Some(frame)
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

/// Renders one `640x640` companion frame purely from `state`, optional decoded avatar `(w, h, rgba)`,
/// and monotonic time `t` seconds.
#[must_use]
pub fn render(state: &CompanionRenderState, avatar: Option<(u32, u32, &[u8])>, t: f64) -> Frame {
    let mut canvas = Canvas::new(RENDER_SIZE, RENDER_SIZE);
    let mut rgba = Vec::new();
    let is_speaking = state.mouth_open.map_or_else(
        || state.speaking || matches!(state.mood, CompanionMood::Speaking),
        |lvl| lvl > 0.01,
    );
    let owned_rig = state
        .avatar_rig
        .as_ref()
        .and_then(|r| render_rig_once(r, state.mood, is_speaking, t));
    let av = owned_rig
        .as_ref()
        .map(|(w, h, bytes, bob)| (*w, *h, bytes.as_slice(), *bob))
        .or_else(|| avatar.map(|(w, h, bytes)| (w, h, bytes, 0.0)));
    let plates = render_into(state, av, t, &mut canvas, &mut rgba);
    let mut frame = Frame {
        width: canvas.width,
        height: canvas.height,
        rgba,
    };
    apply_dark_plates(&mut frame, &plates);
    frame
}

#[allow(clippy::too_many_lines)]
fn render_into(
    state: &CompanionRenderState,
    avatar: Option<(u32, u32, &[u8], f32)>,
    t: f64,
    canvas: &mut Canvas,
    rgba: &mut Vec<u8>,
) -> Vec<[f32; 5]> {
    let sz = RENDER_SIZE;
    canvas.reset(sz, sz);
    let bold = bold_font();
    let regular = regular_font();
    let mood_color = mood_rgb(state);

    let has_inline_bubble = !state.separate_bubble
        && !state.suppress_bubble
        && (state
            .speech
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || state.thinking_dots);
    let has_card = state.card.as_ref().is_some_and(|c| {
        !(c.title.trim().is_empty() && c.body.trim().is_empty() && c.bullets.is_empty())
    });

    let tf = t as f32;
    let calm_k = if state.calm { 0.5 } else { 1.0 };
    let film_idle = state.film_playing && !state.speaking && !state.nod;
    let sway_x = match (film_idle, state.motion_offset[0].abs() > 1e-5, state.mood) {
        (false, true, _) => state.motion_offset[0].clamp(-0.022, 0.022) * sz as f32,
        (false, false, CompanionMood::Thinking) => (tf * 1.4).sin() * 6.0 * calm_k,
        _ => 0.0,
    };
    let sway_y = if film_idle {
        0.0
    } else {
        state.motion_offset[1].clamp(-0.018, 0.018) * sz as f32
    };
    let nod_y = match (film_idle, state.nod) {
        (true, _) => 0.0,
        (false, true) => (tf * 14.0).sin().abs() * 10.0 * calm_k,
        (false, false) => state.beat_nod.clamp(0.0, 1.0) * 6.0 * calm_k,
    };

    // Keep the head full-sized whenever words render on the separate wide bubble surface.
    let cx = sz as f32 * 0.5 + sway_x;
    let (base_cy, head_r) = match (has_inline_bubble, has_card) {
        (true, true) => (sz as f32 * 0.48, 92.0),
        (true, false) => (sz as f32 * 0.63, 128.0),
        (false, true) => (sz as f32 * 0.28, 96.0),
        (false, false) => (sz as f32 * 0.50, 148.0),
    };
    let cy = base_cy + sway_y + nod_y;
    let pulse = if film_idle {
        0.0
    } else {
        (0.5 + 0.5 * (tf * 2.4).sin()) * calm_k
    };

    // Soft halo & orbital ring around the avatar.
    canvas.ring(
        cx,
        cy,
        head_r + 12.0 + pulse * 4.0,
        4.0,
        Ink::new(mood_color, 0.38).glow(0.65, 22.0),
    );
    if matches!(
        state.mood,
        CompanionMood::Listening | CompanionMood::Speaking
    ) || state.speaking
    {
        let wave = ((tf * 5.2).sin().abs()) * 14.0;
        canvas.ring(
            cx,
            cy,
            head_r + 22.0 + wave,
            2.5,
            Ink::new(mood_color, 0.45).glow(0.4, 14.0),
        );
    }

    // Track opaque backplates `[cx, cy, hw, hh, radius]` so text & face stay crisp over walls.
    let mut plates: Vec<[f32; 5]> = Vec::new();
    plates.push([cx, cy, head_r, head_r, head_r]);

    if let Some((aw, ah, rgba, bob)) = avatar {
        let bob_y = cy + bob * head_r;
        canvas.blit_rounded_rgb(
            (cx, bob_y),
            (head_r - 5.0, head_r - 5.0),
            head_r - 5.0,
            (aw, ah),
            rgba,
            0.94,
        );
        canvas.ring(
            cx,
            bob_y,
            head_r,
            4.5,
            Ink::new(mood_color, 0.90).glow(0.45, 12.0),
        );
    } else {
        draw_procedural_avatar(canvas, state, mood_color, cx, cy, head_r, tf);
    }

    // Name tag pill right below the head when no card replaces it.
    if !state.name.trim().is_empty() {
        if let Some(font) = &bold {
            let tag_y = cy + head_r + 20.0;
            let tw = Canvas::measure(font, &state.name, 20.0, 0.04);
            let hw = (tw * 0.5 + 18.0).clamp(48.0, 180.0);
            plates.push([cx, tag_y, hw, 15.0, 15.0]);
            canvas.rounded_outline(cx, tag_y, hw, 15.0, 15.0, 2.0, Ink::new(mood_color, 0.75));
            canvas.text(
                font,
                &state.name,
                (cx, tag_y),
                20.0,
                0.5,
                0.04,
                Ink::new([0.96, 0.98, 1.0], 0.96),
            );
        }
    }

    // Inline speech bubble or thinking dots only when separate wide bubble is disabled and allowed.
    if !state.separate_bubble && !state.suppress_bubble {
        if let (Some(_), Some(font)) = (
            state.speech.as_deref().filter(|s| !s.trim().is_empty()),
            &regular,
        ) {
            draw_inline_bubble(canvas, state, font, mood_color, cx, cy, head_r, &mut plates);
        } else if state.thinking_dots {
            draw_inline_thinking_dots(canvas, mood_color, cx, cy, head_r, tf, &mut plates);
        }
    }

    // Optional structured card at the bottom.
    if let (Some(card), Some(b_font), Some(r_font)) = (&state.card, &bold, &regular) {
        if has_card {
            let mut rows: Vec<(bool, String)> = Vec::new();
            if !card.title.trim().is_empty() {
                rows.push((true, card.title.trim().to_string()));
            }
            if !card.body.trim().is_empty() {
                for l in wrap_lines(r_font, card.body.trim(), 510.0, 20.0)
                    .into_iter()
                    .take(3)
                {
                    rows.push((false, l));
                }
            }
            for b in card.bullets.iter().take(4) {
                for l in wrap_lines(r_font, &format!("• {b}"), 510.0, 19.0)
                    .into_iter()
                    .take(2)
                {
                    rows.push((false, l));
                }
            }
            let row_h = 26.0;
            let bar_extra = if card.progress.is_some() { 26.0 } else { 0.0 };
            let box_hh =
                (rows.len().max(1) as f32 * row_h * 0.5 + 22.0 + bar_extra * 0.5).min(130.0);
            let box_hw = 286.0;
            let box_cy = (sz as f32 - box_hh - 16.0).max(cy + head_r + 52.0 + box_hh);
            let box_cy = box_cy.min(sz as f32 - box_hh - 12.0);
            plates.push([cx, box_cy, box_hw, box_hh, 18.0]);
            let ink = Ink::new(mood_color, 0.85).glow(0.35, 10.0);
            canvas.rounded_outline(cx, box_cy, box_hw, box_hh, 18.0, 2.5, ink);
            let start_y = box_cy - box_hh + 24.0;
            for (i, (is_title, line)) in rows.iter().enumerate() {
                let y = start_y + i as f32 * row_h;
                if y > box_cy + box_hh - 16.0 - bar_extra {
                    break;
                }
                let f = if *is_title { b_font } else { r_font };
                let size = if *is_title { 22.0 } else { 19.0 };
                let col = if *is_title {
                    mood_color
                } else {
                    [0.92, 0.95, 0.98]
                };
                canvas.text(
                    f,
                    line,
                    (cx - box_hw + 22.0, y),
                    size,
                    0.0,
                    0.0,
                    Ink::new(col, 0.96),
                );
            }
            if let Some(p) = card.progress {
                let p = p.clamp(0.0, 1.0);
                let (bar_y, bar_hw) = (box_cy + box_hh - 18.0, box_hw - 26.0);
                canvas.rounded_outline(cx, bar_y, bar_hw, 5.0, 5.0, 1.5, Ink::new(mood_color, 0.5));
                if p > 0.02 {
                    let fill_hw = (bar_hw * p).max(4.0);
                    let fill_ink = Ink::new(mood_color, 0.95).glow(0.4, 8.0);
                    canvas.rounded((cx - bar_hw) + fill_hw, bar_y, fill_hw, 4.0, 4.0, fill_ink);
                }
            }
        }
    }

    canvas.write_frame_into(0.95, rgba);
    plates
}

#[allow(clippy::too_many_lines)]
fn draw_procedural_avatar(
    canvas: &mut Canvas,
    state: &CompanionRenderState,
    color: Rgb,
    cx: f32,
    cy: f32,
    r: f32,
    t: f32,
) {
    match state.style {
        AvatarStyle::Orb => {
            canvas.disc(cx, cy, r * 0.62, Ink::new(color, 0.35).glow(0.8, 30.0));
            canvas.ring(cx, cy, r * 0.86, 4.0, Ink::new(color, 0.95).glow(0.5, 12.0));
            canvas.disc(
                cx + state.look_dir[0].clamp(-1.0, 1.0) * r * 0.16,
                cy + state.look_dir[1].clamp(-1.0, 1.0) * r * 0.16,
                r * 0.20,
                Ink::new([1.0, 1.0, 1.0], 0.9),
            );
            return;
        }
        AvatarStyle::Retro => {
            canvas.rounded_outline(
                cx,
                cy,
                r * 0.95,
                r * 0.82,
                16.0,
                4.5,
                Ink::new(color, 0.95).glow(0.4, 12.0),
            );
        }
        AvatarStyle::Minimal => {
            canvas.ring(cx, cy, r * 0.88, 3.0, Ink::new(color, 0.85));
            canvas.disc(cx, cy, r * 0.16, Ink::new(color, 0.95).glow(0.6, 16.0));
            return;
        }
        AvatarStyle::Face => {
            canvas.ring(cx, cy, r, 4.5, Ink::new(color, 0.92).glow(0.45, 12.0));
        }
    }

    // Eyes with natural periodic blink + subtle camera look direction (or up-and-away while thinking).
    let (look_x, look_y) = if state.eyes_up_away {
        (
            state.look_dir[0].clamp(-1.0, 1.0) * 0.4 + 0.55,
            state.look_dir[1].clamp(-1.0, 1.0) * 0.4 - 0.75,
        )
    } else {
        (
            state.look_dir[0].clamp(-1.0, 1.0),
            state.look_dir[1].clamp(-1.0, 1.0),
        )
    };
    let (gx, gy) = (look_x * r * 0.10, look_y * r * 0.08);
    let film_idle = state.film_playing && !state.speaking && !state.nod;
    let blink = state.mood == CompanionMood::Sleepy
        || (!film_idle && state.blink.unwrap_or_else(|| (t % 4.3) > 4.14));
    let (eye_y, eye_dx) = (cy - r * 0.16 + gy, r * 0.34);
    let eye_ink = Ink::new([0.96, 0.99, 1.0], 0.95).glow(0.35, 8.0);
    for sign in [-1.0f32, 1.0] {
        let ex = cx + sign * eye_dx + gx;
        if blink {
            canvas.line((ex - r * 0.12, eye_y), (ex + r * 0.12, eye_y), 4.0, eye_ink);
        } else {
            canvas.disc(
                ex,
                eye_y,
                r * (0.11 + 0.014 * state.posture.clamp(0.0, 1.0)),
                eye_ink,
            );
        }
        if state.mood == CompanionMood::Alert {
            canvas.line(
                (ex - r * 0.11, eye_y - r * 0.18),
                (ex + r * 0.11, eye_y - r * 0.12 * sign),
                3.5,
                Ink::new(color, 0.9),
            );
        }
    }

    // Mouth driven by 20 ms audio loudness envelope when present, else mood / speaking pulse.
    let my = cy + r * 0.30;
    let mouth_ink = Ink::new(color, 0.95).glow(0.3, 6.0);
    if let Some(level) = state.mouth_open {
        if level <= 0.01 {
            canvas.line((cx - r * 0.20, my), (cx + r * 0.20, my), 4.0, mouth_ink);
        } else {
            let open = level.clamp(0.0, 1.0) * r * 0.16 + 2.0;
            canvas.rounded_outline(cx, my, r * 0.24, open, open, 4.0, mouth_ink);
        }
    } else if state.speaking {
        let open = (t * 13.0).sin().abs() * r * 0.12 + 4.0;
        canvas.rounded_outline(cx, my, r * 0.24, open, open, 4.0, mouth_ink);
    } else {
        match state.mood {
            CompanionMood::Happy => {
                canvas.arc(cx, my - r * 0.06, r * 0.26, 4.5, 0.4, 2.34, mouth_ink);
            }
            CompanionMood::Thinking => {
                for k in -1..=1 {
                    let phase = ((t * 4.0) - k as f32 * 0.6).sin().max(0.0);
                    canvas.disc(
                        cx + k as f32 * r * 0.16,
                        my - phase * 5.0,
                        4.5 + phase * 2.5,
                        mouth_ink,
                    );
                }
            }
            CompanionMood::Alert => {
                canvas.arc(cx, my + r * 0.16, r * 0.22, 4.5, 3.6, 2.2, mouth_ink);
            }
            _ => canvas.line((cx - r * 0.20, my), (cx + r * 0.20, my), 4.0, mouth_ink),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn renders_face_speech_bubble_and_card_with_transparent_margins() {
        let state = CompanionRenderState {
            name: "Nova".into(),
            mood: CompanionMood::Happy,
            speech: Some("Hi! I moved off the shadow onto the wall.".into()),
            speaking: true,
            card: Some(CompanionCard {
                title: "Build Monitor".into(),
                body: "All checks green".into(),
                bullets: vec!["Clippy: ok".into(), "Docs: ok".into()],
                progress: Some(0.8),
            }),
            ..Default::default()
        };
        let f = render(&state, None, 1.25);
        assert_eq!((f.width, f.height), (RENDER_SIZE, RENDER_SIZE));
        assert_eq!(
            f.rgba[3], 0,
            "top-left margin outside plates is transparent"
        );
        let lit = f.rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(
            lit > 10_000,
            "expected face, bubble, and card pixels: {lit}"
        );
    }

    #[test]
    fn heard_nod_and_thinking_dots_render_distinctly() {
        let base = CompanionRenderState {
            name: "Nova".into(),
            mood: CompanionMood::Listening,
            ..Default::default()
        };
        let nodded = CompanionRenderState {
            nod: true,
            ..base.clone()
        };
        let thinking = CompanionRenderState {
            mood: CompanionMood::Thinking,
            thinking_dots: true,
            eyes_up_away: true,
            ..base.clone()
        };
        assert_ne!(
            render(&base, None, 0.25).rgba,
            render(&nodded, None, 0.25).rgba
        );
        assert_ne!(
            render(&base, None, 0.25).rgba,
            render(&thinking, None, 0.25).rgba
        );
    }

    #[test]
    fn renders_all_avatar_styles_and_moods_distinctly() {
        let mut style_frames = Vec::new();
        for style in AvatarStyle::ALL {
            let state = CompanionRenderState {
                name: format!("Agent {}", style.label()),
                style,
                mood: CompanionMood::Happy,
                speech: Some(style.label().into()),
                ..Default::default()
            };
            let frame = render(&state, None, 1.0);
            assert_eq!((frame.width, frame.height), (RENDER_SIZE, RENDER_SIZE));
            let lit = frame.rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
            assert!(
                lit > 5_000,
                "style {style:?} rendered too few pixels: {lit}"
            );
            style_frames.push(frame.rgba);
        }
        for i in 0..style_frames.len() {
            for j in (i + 1)..style_frames.len() {
                assert_ne!(
                    style_frames[i], style_frames[j],
                    "styles {i} and {j} look identical"
                );
            }
        }

        let mut mood_frames = Vec::new();
        for mood in CompanionMood::ALL {
            let state = CompanionRenderState {
                name: "Nova".into(),
                style: AvatarStyle::Face,
                mood,
                speaking: mood == CompanionMood::Speaking,
                ..Default::default()
            };
            let frame = render(&state, None, 0.7);
            let lit = frame.rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
            assert!(lit > 5_000, "mood {mood:?} rendered too few pixels: {lit}");
            mood_frames.push(frame.rgba);
        }
        for i in 0..mood_frames.len() {
            for j in (i + 1)..mood_frames.len() {
                assert_ne!(
                    mood_frames[i], mood_frames[j],
                    "moods {i} and {j} look identical"
                );
            }
        }
    }

    #[test]
    fn separate_bubble_renders_wide_keeps_all_pages_and_keeps_face_size_steady() {
        let face_quiet = CompanionRenderState {
            separate_bubble: true,
            ..Default::default()
        };
        let long_text = (1..=85)
            .map(|i| format!("word{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(long_text.len() > 500);
        let pages = speech_pages(&long_text);
        assert!(pages.len() > 5);
        assert_eq!(pages.join(" "), long_text, "no words or chars dropped");
        for p in &pages {
            assert!(p.split_whitespace().count() <= bubble::MAX_WORDS_PER_PAGE);
        }
        let durs = page_durations(&pages);
        assert_eq!(durs.len(), pages.len());
        assert!((durs[0] - (pages[0].split_whitespace().count() as f64 * 0.35 + 1.0)).abs() < 1e-9);

        let face_talking = CompanionRenderState {
            separate_bubble: true,
            speech: Some(pages[0].clone()),
            page_index: 0,
            page_count: pages.len(),
            ..Default::default()
        };
        // Face frame ignores speech when rendered on separate bubble, so face never shrinks.
        assert_eq!(
            render(&face_quiet, None, 1.0).rgba,
            render(&face_talking, None, 1.0).rgba
        );

        let bubble = render_bubble(&face_talking, 1.0).unwrap();
        assert_eq!((bubble.width, bubble.height), (BUBBLE_WIDTH, BUBBLE_HEIGHT));
        let font_sz = adaptive_font_size(1920, 1080, 0.0, false);
        assert!(
            font_sz * 0.88 * 0.52 >= 12.0,
            "x-height must be >= 12px on 1080p"
        );
        assert!(adaptive_font_size(1920, 1080, 10.0, false) * 0.88 * 0.52 >= 20.0);
        assert!(adaptive_font_size(1920, 1080, 0.0, true) > font_sz);
    }

    #[test]
    fn answers_from_1_to_600_chars_drop_no_text_and_mouth_is_shut_in_silence() {
        use std::fmt::Write;
        let min_sz = adaptive_font_size(1920, 1080, 0.0, false);
        for len in [1usize, 12, 60, 240, 450, 600] {
            let mut text = String::new();
            let mut word_idx = 1;
            while text.len() < len {
                if !text.is_empty() {
                    text.push(' ');
                }
                let _ = write!(text, "w{word_idx}");
                word_idx += 1;
            }
            let text: String = text.chars().take(len).collect();
            let expected: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let pages = speech_pages_for(&text, min_sz);
            assert_eq!(pages.join(" "), expected, "dropped text at len={len}");
        }

        // Silent voice (mouth_open = Some(0.0)) keeps the mouth line shut just like closed Neutral.
        let closed = CompanionRenderState {
            mood: CompanionMood::Neutral,
            speaking: false,
            mouth_open: None,
            ..Default::default()
        };
        let silent_voice = CompanionRenderState {
            mood: CompanionMood::Neutral,
            speaking: false,
            mouth_open: Some(0.0),
            ..Default::default()
        };
        assert_eq!(
            render(&closed, None, 0.5).rgba,
            render(&silent_voice, None, 0.5).rgba
        );
        let speaking_silent = CompanionRenderState {
            mood: CompanionMood::Speaking,
            speaking: true,
            mouth_open: Some(0.0),
            ..Default::default()
        };
        let speaking_open = CompanionRenderState {
            mood: CompanionMood::Speaking,
            speaking: true,
            mouth_open: Some(0.75),
            ..Default::default()
        };
        assert_ne!(
            render(&speaking_silent, None, 0.5).rgba,
            render(&speaking_open, None, 0.5).rgba
        );
    }

    #[test]
    fn voice_queue_stop_silence_restart_and_curly_quotes_work() {
        use crate::audio::player::FakeOut;
        use crate::voice::{
            format_worker_line, FakeSpeaker, FakeSpeakerLog, VoicePlayer, VOICE_NOT_WORKING,
        };
        use std::path::Path;

        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
        let out = FakeOut::new(0.0);
        let mut player = VoicePlayer::new(
            Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
            Arc::new(out.clone()),
            dir.path().to_path_buf(),
        );
        player.say("First.");
        assert!(player.tick().speaking);
        assert_eq!(out.started().len(), 1);
        player.say("Second.");
        player.say("Third.");
        assert!(player.tick().speaking);
        assert_eq!(out.started().len(), 1, "two sayings must never overlap");
        out.set_now(0.6);
        let t2 = player.tick();
        let t2 = if out.started().len() < 2 {
            player.tick()
        } else {
            t2
        };
        assert!(t2.speaking && !t2.finished);
        assert_eq!(out.stopped(), 1);
        assert_eq!(out.started().len(), 2);
        let spoken: Vec<String> = log
            .lock()
            .unwrap()
            .spoken
            .iter()
            .map(|(_, s)| s.clone())
            .collect();
        assert_eq!(spoken, vec!["First.", "Third."]);
        out.set_now(1.2);
        let t3 = player.tick();
        assert!(t3.finished && !t3.speaking);

        // Stop drops active Voice and clears waiting slot.
        player.say("Talking now.");
        player.tick();
        player.say("Queued next.");
        let stopped_before = out.stopped();
        player.stop();
        assert_eq!(out.stopped(), stopped_before + 1);
        assert!(!player.is_speaking());
        assert!(!player.tick().speaking);

        // Mouth is shut in silence and opens with audio loudness.
        log.lock().unwrap().silent_wav = true;
        player.say("Silent.");
        assert_eq!(player.tick().mouth_open, Some(0.0));
        player.stop();
        log.lock().unwrap().silent_wav = false;
        player.say("Loud.");
        out.set_now(1.3);
        let loud = player.tick();
        assert!(loud.mouth_open.is_some_and(|m| m > 0.2), "{loud:?}");
        player.stop();

        // Restarts once if helper dies, then shows "Voice is not working".
        let log2 = Arc::new(Mutex::new(FakeSpeakerLog {
            fail_starts: 1,
            ..Default::default()
        }));
        let mut p2 = VoicePlayer::new(
            Box::new(FakeSpeaker::new(
                dir.path().to_path_buf(),
                Arc::clone(&log2),
            )),
            Arc::new(FakeOut::new(0.0)),
            dir.path().to_path_buf(),
        );
        p2.warm_up();
        assert_eq!(p2.status_warning(), None);
        assert_eq!(log2.lock().unwrap().starts, 2);
        log2.lock().unwrap().dead = true;
        p2.tick();
        assert_eq!(p2.status_warning(), Some(VOICE_NOT_WORKING));

        let mut bp = VoicePlayer::new(
            Box::new(FakeSpeaker::new(
                dir.path().to_path_buf(),
                Arc::new(Mutex::new(FakeSpeakerLog::default())),
            )),
            Arc::new(FakeOut::broken("no audio")),
            dir.path().to_path_buf(),
        );
        bp.say("Hello.");
        bp.tick();
        assert_eq!(bp.status_warning(), Some(VOICE_NOT_WORKING));

        let line = format_worker_line(
            7,
            Path::new("C:\\temp\\voice-7.wav"),
            "I don\u{2019}t think '$(calc)' works!",
        );
        assert_eq!(line.split('|').count(), 3);
        assert!(!line.contains("don") && !line.contains("calc"));
    }

    #[test]
    fn film_mode_has_zero_flicker_and_blink_warmth_overrides_render() {
        let film = CompanionRenderState {
            film_playing: true,
            blink: Some(false),
            ..Default::default()
        };
        assert_eq!(render(&film, None, 0.2).rgba, render(&film, None, 2.7).rgba);
        let open = CompanionRenderState {
            blink: Some(false),
            ..Default::default()
        };
        let shut = CompanionRenderState {
            blink: Some(true),
            ..Default::default()
        };
        assert_ne!(render(&open, None, 1.0).rgba, render(&shut, None, 1.0).rgba);
        let warm = CompanionRenderState {
            warmth: 0.9,
            ..open.clone()
        };
        assert_ne!(render(&open, None, 1.0).rgba, render(&warm, None, 1.0).rgba);
    }
}
