//! Standalone wide speech-bubble renderer, adaptive sizing, and lossless pagination for the AI
//! Companion (`companion-round-face-readable-words`).

use super::{bold_font, mood_rgb, regular_font, CompanionRenderState, FPS};
use crate::status::canvas::{Canvas, Ink};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::companion::SafeMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Width in pixels of the dedicated wide speech bubble frame.
pub const BUBBLE_WIDTH: u32 = 960;
/// Height in pixels of the dedicated wide speech bubble frame.
pub const BUBBLE_HEIGHT: u32 = 280;
/// Maximum words permitted on a single speech bubble page.
pub const MAX_WORDS_PER_PAGE: usize = 12;
/// Maximum wrapped lines permitted on a single speech bubble page.
pub const MAX_LINES_PER_PAGE: usize = 3;

/// Computes readable bubble font size (px in [`BUBBLE_WIDTH`] canvas space) from projector pixel
/// dimensions, normalised bubble width, local scan blur radius (`px`), and `far_away` mode.
///
/// Guarantees lowercase x-height on the projector stays `>= 12 px` on `1080p`+ displays and
/// `>= 2 * blur_px`.
#[must_use]
pub fn adaptive_font_size_for_bubble(
    proj_w: u32,
    proj_h: u32,
    bubble_w_norm: f32,
    blur_px: f32,
    far_away: bool,
) -> f32 {
    let x_height = SafeMap::adaptive_x_height_px(proj_h, blur_px, far_away);
    let bw = bubble_w_norm.clamp(0.44, 0.84);
    let bubble_proj_w = bw * (proj_w.max(1) as f32);
    let proj_per_canvas_px = (bubble_proj_w / BUBBLE_WIDTH as f32).clamp(0.35, 1.5);
    let res_bump = if proj_w > 2400 { 1.1 } else { 1.0 };
    ((x_height / 0.52) / proj_per_canvas_px.min(1.0) * res_bump).clamp(26.0, 84.0)
}

/// Computes readable bubble font size (px in [`BUBBLE_WIDTH`] canvas space) from projector pixel
/// dimensions, local scan blur radius (`px`), and `far_away` viewing mode.
#[must_use]
pub fn adaptive_font_size(proj_w: u32, proj_h: u32, blur_px: f32, far_away: bool) -> f32 {
    adaptive_font_size_for_bubble(proj_w, proj_h, 0.44, blur_px, far_away)
}

/// Splits `text` into pages of at most [`MAX_WORDS_PER_PAGE`] words and at most
/// [`MAX_LINES_PER_PAGE`] wrapped lines at `font_size`, without dropping any characters or words.
#[must_use]
pub fn speech_pages_for(text: &str, font_size: f32) -> Vec<String> {
    let clean: Vec<&str> = text.split_whitespace().collect();
    if clean.is_empty() {
        return Vec::new();
    }
    let Some(font) = regular_font() else {
        return clean
            .chunks(MAX_WORDS_PER_PAGE)
            .map(|c| c.join(" "))
            .collect();
    };
    let font_size = font_size.clamp(26.0, 84.0);
    let max_w = BUBBLE_WIDTH as f32 - 84.0;
    let mut pages = Vec::new();
    let mut i = 0;
    while i < clean.len() {
        let max_end = (i + MAX_WORDS_PER_PAGE).min(clean.len());
        let mut best_end = i + 1;
        for end in (i + 1)..=max_end {
            let candidate = clean[i..end].join(" ");
            let lines = wrap_lines(font, &candidate, max_w, font_size);
            if lines.len() <= MAX_LINES_PER_PAGE {
                best_end = end;
            } else {
                break;
            }
        }
        let chunk = clean[i..best_end].join(" ");
        let lines = wrap_lines(font, &chunk, max_w, font_size);
        if lines.len() > MAX_LINES_PER_PAGE {
            // Single over-long unbroken token wrapped across >3 lines: split by line groups cleanly.
            for group in lines.chunks(MAX_LINES_PER_PAGE) {
                pages.push(group.join(""));
            }
        } else {
            pages.push(chunk);
        }
        i = best_end;
    }
    pages
}

/// Splits `text` into pages of at most [`MAX_WORDS_PER_PAGE`] words and at most
/// [`MAX_LINES_PER_PAGE`] wrapped lines without dropping any characters or words.
#[must_use]
pub fn speech_pages(text: &str) -> Vec<String> {
    speech_pages_for(text, 44.0)
}

/// Reading duration in seconds for each speech page: `0.35 * words + 1.0`.
#[must_use]
pub fn page_durations(pages: &[String]) -> Vec<f64> {
    pages
        .iter()
        .map(|p| (p.split_whitespace().count() as f64) * 0.35 + 1.0)
        .collect()
}

/// Separate wide [`FrameSource`] rendering only the speech bubble / thinking dots on its own
/// surface so words stay sharp and wide without distorting or crowding the round face.
pub struct CompanionBubbleSource {
    shared: Arc<Mutex<CompanionRenderState>>,
    canvas: Canvas,
    drawn: Option<(i64, CompanionRenderState, Arc<Frame>)>,
}

impl CompanionBubbleSource {
    /// Builds a bubble source reading `shared` state.
    #[must_use]
    pub fn new(shared: Arc<Mutex<CompanionRenderState>>) -> Self {
        Self {
            shared,
            canvas: Canvas::new(BUBBLE_WIDTH, BUBBLE_HEIGHT),
            drawn: None,
        }
    }
}

impl FrameSource for CompanionBubbleSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let tick = (t * FPS).floor() as i64;
        if let Some((at, prev_state, frame)) = &self.drawn {
            if *at == tick && *prev_state == state {
                return Some(Arc::clone(frame));
            }
        }
        let built = render_bubble_into(&state, t, &mut self.canvas).unwrap_or(Frame {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        });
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

/// Renders one standalone wide speech-bubble frame (`None` when neither speech nor thinking dots
/// are active).
#[must_use]
pub fn render_bubble(state: &CompanionRenderState, t: f64) -> Option<Frame> {
    let mut canvas = Canvas::new(BUBBLE_WIDTH, BUBBLE_HEIGHT);
    render_bubble_into(state, t, &mut canvas)
}

fn render_bubble_into(state: &CompanionRenderState, t: f64, canvas: &mut Canvas) -> Option<Frame> {
    let text = state
        .speech
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if text.is_none() && !state.thinking_dots {
        return None;
    }
    let mood_color = mood_rgb(state);
    let tf = t as f32;
    canvas.reset(BUBBLE_WIDTH, BUBBLE_HEIGHT);
    let cx = BUBBLE_WIDTH as f32 * 0.5;
    let cy = BUBBLE_HEIGHT as f32 * 0.5;
    let mut plates = Vec::new();

    if let (Some(text), Some(font)) = (text, &regular_font().or_else(bold_font)) {
        let bw = if state.bubble_width > 0.05 {
            state.bubble_width
        } else {
            0.44
        };
        let raw_size = adaptive_font_size_for_bubble(
            state.proj_size.0,
            state.proj_size.1,
            bw,
            state.blur_px,
            state.far_away,
        );
        let max_w = BUBBLE_WIDTH as f32 - 84.0;
        let (font_size, lines) = fit_three_lines(font, text, max_w, raw_size);
        let line_h = font_size * 1.18;
        let dots_extra = if state.page_count > 1 { 18.0 } else { 0.0 };
        let box_hh =
            (lines.len() as f32 * line_h * 0.5 + 22.0 + dots_extra * 0.5).clamp(46.0, cy - 10.0);
        let box_hw = cx - 12.0;
        plates.push([cx, cy, box_hw, box_hh, 24.0]);
        canvas.rounded_outline(
            cx,
            cy,
            box_hw,
            box_hh,
            24.0,
            3.0,
            Ink::new(mood_color, 0.92).glow(0.45, 14.0),
        );
        let top_y = cy - dots_extra * 0.35 - (lines.len().saturating_sub(1) as f32) * line_h * 0.5;
        for (i, line) in lines.iter().enumerate() {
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
        draw_page_dots(canvas, state, mood_color, cx, cy + box_hh - 14.0);
    } else if state.thinking_dots {
        let box_hw = 110.0;
        let box_hh = 38.0;
        plates.push([cx, cy, box_hw, box_hh, 24.0]);
        draw_thinking_dots_box(canvas, mood_color, cx, cy, box_hw, box_hh, tf);
    } else {
        return None;
    }

    let mut rgba = Vec::new();
    canvas.write_frame_into(0.95, &mut rgba);
    let mut frame = Frame {
        width: canvas.width,
        height: canvas.height,
        rgba,
    };
    apply_dark_plates(&mut frame, &plates);
    Some(frame)
}

fn fit_three_lines(
    font: &FontRef<'_>,
    text: &str,
    max_w: f32,
    start_size: f32,
) -> (f32, Vec<String>) {
    let mut size = start_size;
    loop {
        let lines = wrap_lines(font, text, max_w, size);
        if lines.len() <= MAX_LINES_PER_PAGE || size <= 26.0 {
            return (size, lines.into_iter().take(MAX_LINES_PER_PAGE).collect());
        }
        size = (size - 3.0).max(26.0);
    }
}

fn draw_page_dots(
    canvas: &mut Canvas,
    state: &CompanionRenderState,
    mood_color: [f32; 3],
    cx: f32,
    y: f32,
) {
    if state.page_count <= 1 {
        return;
    }
    let count = state.page_count.min(12);
    let active = state.page_index.min(count.saturating_sub(1));
    let step = 14.0;
    let start_x = cx - ((count - 1) as f32 * step) * 0.5;
    for idx in 0..count {
        let x = start_x + idx as f32 * step;
        let is_cur = idx == active;
        let ink = if is_cur {
            Ink::new(mood_color, 0.96).glow(0.3, 6.0)
        } else {
            Ink::new([0.65, 0.72, 0.80], 0.45)
        };
        canvas.disc(x, y, if is_cur { 4.2 } else { 2.8 }, ink);
    }
}

pub(super) fn draw_inline_bubble(
    canvas: &mut Canvas,
    state: &CompanionRenderState,
    font: &FontRef<'_>,
    mood_color: [f32; 3],
    cx: f32,
    cy: f32,
    head_r: f32,
    plates: &mut Vec<[f32; 5]>,
) {
    let Some(text) = state.speech.as_deref().filter(|s| !s.trim().is_empty()) else {
        return;
    };
    let scale = if state.adaptive_text_scale && state.legibility < 0.75 {
        1.0 + ((0.75 - state.legibility) / 0.75).clamp(0.0, 1.0) * 0.18
    } else {
        1.0
    };
    let font_size = (36.0 * scale).max(28.0);
    let line_h = font_size * 1.16;
    let lines = wrap_lines(font, text, 520.0, font_size);
    let max_lines = lines.len().min(MAX_LINES_PER_PAGE);
    let dots_extra = if state.page_count > 1 { 14.0 } else { 0.0 };
    let box_hh = (max_lines as f32 * line_h * 0.5 + 18.0 + dots_extra * 0.5).max(34.0);
    let box_hw = 286.0;
    let box_cy = (cy - head_r - 36.0 - box_hh).max(box_hh + 14.0);
    plates.push([cx, box_cy, box_hw, box_hh, 22.0]);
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
    let top_y = box_cy - dots_extra * 0.35 - (max_lines.saturating_sub(1) as f32) * line_h * 0.5;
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
    draw_page_dots(canvas, state, mood_color, cx, box_cy + box_hh - 10.0);
}

pub(super) fn draw_inline_thinking_dots(
    canvas: &mut Canvas,
    mood_color: [f32; 3],
    cx: f32,
    cy: f32,
    head_r: f32,
    tf: f32,
    plates: &mut Vec<[f32; 5]>,
) {
    let box_hh = 32.0;
    let box_hw = 88.0;
    let box_cy = (cy - head_r - 36.0 - box_hh).max(box_hh + 14.0);
    plates.push([cx, box_cy, box_hw, box_hh, 22.0]);
    canvas.polygon(
        &[
            (cx - 12.0, box_cy + box_hh - 2.0),
            (cx + 12.0, box_cy + box_hh - 2.0),
            (cx, (box_cy + box_hh + 18.0).min(cy - head_r + 6.0)),
        ],
        Ink::new(mood_color, 0.65),
    );
    draw_thinking_dots_box(canvas, mood_color, cx, box_cy, box_hw, box_hh, tf);
}

fn draw_thinking_dots_box(
    canvas: &mut Canvas,
    mood_color: [f32; 3],
    cx: f32,
    cy: f32,
    box_hw: f32,
    box_hh: f32,
    tf: f32,
) {
    canvas.rounded_outline(
        cx,
        cy,
        box_hw,
        box_hh,
        22.0,
        3.0,
        Ink::new(mood_color, 0.90).glow(0.45, 12.0),
    );
    for k in -1..=1 {
        let phase = (tf * 4.5 - k as f32 * 0.7).sin().max(0.0);
        let dot_x = cx + k as f32 * 28.0;
        let dot_y = cy - phase * 6.0;
        canvas.disc(
            dot_x,
            dot_y,
            7.0 + phase * 2.5,
            Ink::new(mood_color, 0.95).glow(0.4, 8.0),
        );
    }
}

pub(super) fn wrap_lines(font: &FontRef<'_>, text: &str, max_w: f32, size: f32) -> Vec<String> {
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

/// Gives each rounded plate (`[cx, cy, hw, hh, r]`) a black translucent backdrop on the
/// wall while keeping everything outside plates/artwork completely transparent (`alpha = 0`).
pub(super) fn apply_dark_plates(frame: &mut Frame, plates: &[[f32; 5]]) {
    let w = frame.width;
    let h = frame.height;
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
