//! Live renderer for the AI Companion overlay (`lumap.companion.v1`).
//!
//! Draws the assistant's uploaded portrait or expressive animated face, speech bubble, and
//! optional structured card onto a `640x640` transparent-background RGBA [`Frame`] so the
//! companion floats cleanly across any mapped wall surface.

use crate::banner::layout::{BOLD, REGULAR};
use crate::companion_rig::{render_rig_once, RigCache};
use crate::status::canvas::{mix, Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::companion::{AvatarRig, AvatarStyle, CompanionCard, CompanionMood};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

fn bold_font() -> Option<&'static FontRef<'static>> {
    static FONT: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    FONT.get_or_init(|| FontRef::try_from_slice(BOLD).ok())
        .as_ref()
}

fn regular_font() -> Option<&'static FontRef<'static>> {
    static FONT: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    FONT.get_or_init(|| FontRef::try_from_slice(REGULAR).ok())
        .as_ref()
}

/// Companion overlay frame-rate cap (smooth eyes/speech animation at low CPU).
const FPS: f64 = 24.0;

/// Render resolution of the companion tile (square, sharp across sizes).
pub const RENDER_SIZE: u32 = 640;

/// Live state shared between [`crate::FrameSource`] and the editor runtime.
#[derive(Debug, Clone, PartialEq)]
pub struct CompanionRenderState {
    /// Assistant display name.
    pub name: String,
    /// Path to uploaded face image (PNG/JPEG); empty renders a procedural face.
    pub avatar_path: String,
    /// Optional multi-frame sprite-sheet or layered animation rig.
    pub avatar_rig: Option<AvatarRig>,
    /// Visual style preset.
    pub style: AvatarStyle,
    /// Primary accent RGBA (`0..=1`).
    pub accent: [f32; 4],
    /// Current expression mood.
    pub mood: CompanionMood,
    /// Current speech bubble text, if any.
    pub speech: Option<String>,
    /// True while speech audio / talking lip-sync is active.
    pub speaking: bool,
    /// Optional structured info card.
    pub card: Option<CompanionCard>,
    /// Normalized gaze offset `[-1..1, -1..1]` (tracks camera person when active).
    pub look_dir: [f32; 2],
    /// Current spatial legibility (`0..=1`) for subtle status feedback.
    pub legibility: f32,
    /// Automatically scale speech bubble text slightly larger on softer surfaces (`legibility < 0.75`).
    pub adaptive_text_scale: bool,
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
        }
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
    avatar: Option<CachedAvatar>,
    rig: RigCache,
    failed_path: Option<String>,
    canvas: Canvas,
    drawn: Option<(i64, CompanionRenderState, Arc<Frame>)>,
}

impl CompanionFrameSource {
    /// Creates a new frame source reading from `shared`.
    #[must_use]
    pub fn new(shared: Arc<Mutex<CompanionRenderState>>) -> Self {
        Self {
            shared,
            avatar: None,
            rig: RigCache::default(),
            failed_path: None,
            canvas: Canvas::new(1, 1),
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
        if self.avatar.as_ref().is_some_and(|a| a.path == *trimmed) {
            return;
        }
        if self.failed_path.as_deref() == Some(trimmed) {
            self.avatar = None;
            return;
        }
        let img = match image::open(trimmed) {
            Ok(i) => i.into_rgba8(),
            Err(e) => {
                log::warn!("companion avatar {trimmed:?}: {e}");
                self.failed_path = Some(trimmed.to_string());
                self.avatar = None;
                return;
            }
        };
        // Downscale oversized portraits once so per-frame blitting stays sub-millisecond.
        let (w, h) = img.dimensions();
        let resized = if w > 384 || h > 384 {
            image::imageops::resize(&img, 320, 320, image::imageops::FilterType::Triangle)
        } else {
            img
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
        let is_speaking = state.speaking || matches!(state.mood, CompanionMood::Speaking);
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
    let is_speaking = state.speaking || matches!(state.mood, CompanionMood::Speaking);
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

    let accent: Rgb = [
        state.accent[0].clamp(0.05, 1.0),
        state.accent[1].clamp(0.05, 1.0),
        state.accent[2].clamp(0.05, 1.0),
    ];
    let mood_color = match state.mood {
        CompanionMood::Alert => [1.0, 0.45, 0.30],
        CompanionMood::Happy => mix(accent, [0.85, 1.0, 0.45], 0.35),
        CompanionMood::Thinking => mix(accent, [0.70, 0.60, 1.0], 0.35),
        CompanionMood::Listening => [0.40, 0.95, 0.72],
        CompanionMood::Sleepy => mix(accent, [0.40, 0.45, 0.60], 0.55),
        CompanionMood::Neutral | CompanionMood::Speaking => accent,
    };

    let has_bubble = state
        .speech
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    let has_card = state.card.as_ref().is_some_and(|c| {
        !(c.title.trim().is_empty() && c.body.trim().is_empty() && c.bullets.is_empty())
    });

    // Position the head cleanly so bubble at top and card at bottom never collide.
    let cx = sz as f32 * 0.5;
    let (cy, head_r) = match (has_bubble, has_card) {
        (true, true) => (sz as f32 * 0.48, 92.0),
        (true, false) => (sz as f32 * 0.63, 128.0),
        (false, true) => (sz as f32 * 0.28, 96.0),
        (false, false) => (sz as f32 * 0.50, 148.0),
    };

    let tf = t as f32;
    let pulse = 0.5 + 0.5 * (tf * 2.4).sin();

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

    // Speech bubble above the head.
    if let (Some(text), Some(font)) = (
        state.speech.as_deref().filter(|s| !s.trim().is_empty()),
        &regular,
    ) {
        let scale = if state.adaptive_text_scale && state.legibility < 0.75 {
            1.0 + ((0.75 - state.legibility) / 0.75).clamp(0.0, 1.0) * 0.18
        } else {
            1.0
        };
        let font_size = 38.0 * scale;
        let line_h = 44.0 * scale;
        let lines = wrap_lines(font, text, 520.0, font_size);
        let max_lines = lines.len().min(4);
        let box_hh = (max_lines as f32 * line_h * 0.5 + 18.0).max(34.0);
        let box_hw = 286.0;
        let box_cy = (cy - head_r - 36.0 - box_hh).max(box_hh + 14.0);
        plates.push([cx, box_cy, box_hw, box_hh, 22.0]);
        // Speech tail pointing toward the head.
        canvas.polygon(
            &[
                (cx - 14.0, box_cy + box_hh - 2.0),
                (cx + 14.0, box_cy + box_hh - 2.0),
                (cx, (box_cy + box_hh + 20.0).min(cy - head_r + 6.0)),
            ],
            Ink::new(mood_color, 0.65),
        );
        canvas.rounded_outline(
            cx,
            box_cy,
            box_hw,
            box_hh,
            22.0,
            3.0,
            Ink::new(mood_color, 0.90).glow(0.5, 14.0),
        );
        let top_y = box_cy - (max_lines.saturating_sub(1) as f32) * line_h * 0.5;
        for (i, line) in lines.iter().take(max_lines).enumerate() {
            canvas.text(
                font,
                line,
                (cx, top_y + i as f32 * line_h),
                font_size,
                0.5,
                0.0,
                Ink::new([0.97, 0.98, 1.0], 0.98),
            );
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
            canvas.rounded_outline(
                cx,
                box_cy,
                box_hw,
                box_hh,
                18.0,
                2.5,
                Ink::new(mood_color, 0.85).glow(0.35, 10.0),
            );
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
                let bar_y = box_cy + box_hh - 18.0;
                let bar_hw = box_hw - 26.0;
                canvas.rounded_outline(cx, bar_y, bar_hw, 5.0, 5.0, 1.5, Ink::new(mood_color, 0.5));
                if p > 0.02 {
                    let fill_hw = (bar_hw * p).max(4.0);
                    let fill_cx = (cx - bar_hw) + fill_hw;
                    canvas.rounded(
                        fill_cx,
                        bar_y,
                        fill_hw,
                        4.0,
                        4.0,
                        Ink::new(mood_color, 0.95).glow(0.4, 8.0),
                    );
                }
            }
        }
    }

    canvas.write_frame_into(0.95, rgba);
    plates
}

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

    // Eyes with natural periodic blink + subtle camera look direction.
    let gx = state.look_dir[0].clamp(-1.0, 1.0) * r * 0.10;
    let gy = state.look_dir[1].clamp(-1.0, 1.0) * r * 0.08;
    let blink = (t % 4.3) > 4.14 || state.mood == CompanionMood::Sleepy;
    let eye_y = cy - r * 0.16 + gy;
    let eye_dx = r * 0.34;
    let eye_ink = Ink::new([0.96, 0.99, 1.0], 0.95).glow(0.35, 8.0);
    for sign in [-1.0f32, 1.0] {
        let ex = cx + sign * eye_dx + gx;
        if blink {
            canvas.line((ex - r * 0.12, eye_y), (ex + r * 0.12, eye_y), 4.0, eye_ink);
        } else {
            let er = r * 0.11;
            canvas.disc(ex, eye_y, er, eye_ink);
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

    // Mouth driven by mood / speaking pulse.
    let my = cy + r * 0.30;
    let mouth_ink = Ink::new(color, 0.95).glow(0.3, 6.0);
    if state.speaking || state.mood == CompanionMood::Speaking {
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
            CompanionMood::Sleepy | CompanionMood::Neutral | CompanionMood::Listening => {
                canvas.line((cx - r * 0.20, my), (cx + r * 0.20, my), 4.0, mouth_ink);
            }
            CompanionMood::Speaking => {}
        }
    }
}

/// Gives each rounded plate (`[cx, cy, hw, hh, r]`) a black translucent backdrop on the
/// wall while keeping everything outside plates/artwork completely transparent (`alpha = 0`).
fn apply_dark_plates(frame: &mut Frame, plates: &[[f32; 5]]) {
    let w = frame.width;
    let h = frame.height;
    // Pure black: a plate hides what is behind it but throws no light of its own, so it never
    // shows on the wall as a grey slab.
    let [bg_r, bg_g, bg_b, bg_a] = [0.0f32, 0.0, 0.0, 212.0];
    for y in 0..h {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let mut plate_cov = 0.0f32;
            for &[cx, cy, hw, hh, rad] in plates {
                let dx = (px - cx).abs() - (hw - rad);
                let dy = (py - cy).abs() - (hh - rad);
                let out = dx.max(0.0).hypot(dy.max(0.0));
                let ins = dx.max(dy).min(0.0);
                let d = out + ins - rad;
                let k = (0.5 - d).clamp(0.0, 1.0);
                plate_cov = plate_cov.max(k);
                if plate_cov >= 0.999 {
                    break;
                }
            }
            if plate_cov <= 0.0 {
                continue;
            }
            let idx = (y as usize * w as usize + x as usize) * 4;
            let fg_a = f32::from(frame.rgba[idx + 3]) / 255.0;
            let bg_effective_a = (bg_a / 255.0) * plate_cov;
            let out_a = fg_a + bg_effective_a * (1.0 - fg_a);
            if out_a <= 1e-4 {
                continue;
            }
            for (c, bg) in [(0, bg_r), (1, bg_g), (2, bg_b)] {
                let fg_c = f32::from(frame.rgba[idx + c]);
                let mixed = (fg_c * fg_a + bg * bg_effective_a * (1.0 - fg_a)) / out_a;
                frame.rgba[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
            }
            frame.rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Split speech once at the largest adaptive size, keeping the whole answer for audio.
#[must_use]
pub fn speech_pages(text: &str) -> Vec<String> {
    let Some(font) = regular_font() else {
        return vec![text.to_owned()];
    };
    wrap_lines(font, text, 520.0, 38.0 * 1.18)
        .chunks(3)
        .map(|rows| rows.join(" "))
        .collect()
}

fn wrap_lines(font: &FontRef<'_>, text: &str, max_w: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if Canvas::measure(font, word, size, 0.0) > max_w {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            for ch in word.chars() {
                let next = format!("{current}{ch}");
                if !current.is_empty() && Canvas::measure(font, &next, size, 0.0) > max_w {
                    lines.push(std::mem::take(&mut current));
                }
                current.push(ch);
            }
            continue;
        }
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if Canvas::measure(font, &candidate, size, 0.0) <= max_w || current.is_empty() {
            current = candidate;
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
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
}
