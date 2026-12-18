//! Wall-anchored spatial memory pin renderer (`spatial-memory-pins`).
//!
//! Renders sticky notes, reminders, and countdown timers with dark-room projector legibility:
//! a translucent dark backing card, warm amber high-contrast text (never harsh `#FFFFFF` flood),
//! zone wake dimming/brightening, and a crisp countdown badge when a timer is set.

use super::layout::{self, LINE_HEIGHT};
use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::memory_pins::{SpatialMemoryPin, AWAKE_PIN_ALPHA};
use std::sync::{Arc, Mutex, PoisonError};

/// Default width of a projected spatial memory pin frame.
pub const PIN_WIDTH: u32 = 384;
/// Default height of a projected spatial memory pin frame.
pub const PIN_HEIGHT: u32 = 224;
/// Default warm amber accent colour for dark-room projector legibility.
pub const DEFAULT_PIN_ACCENT: Rgb = [0.96, 0.72, 0.28];

/// Live render state for one projected spatial memory pin.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryPinRender {
    /// Pin definition (text, zone, timer, recurrence).
    pub pin: SpatialMemoryPin,
    /// Current visibility / wake brightness (`0.0` hidden, `0.28` dimmed, `1.0` awake).
    pub brightness: f32,
    /// True when the pin's wake zone is occupied.
    pub zone_active: bool,
    /// Current wall-clock Unix seconds for timer countdown display.
    pub now_unix: u64,
    /// Warm accent tint (`0..=1`).
    pub accent: Rgb,
}

impl Default for MemoryPinRender {
    fn default() -> Self {
        Self {
            pin: SpatialMemoryPin::default(),
            brightness: AWAKE_PIN_ALPHA,
            zone_active: true,
            now_unix: 0,
            accent: DEFAULT_PIN_ACCENT,
        }
    }
}

/// Live [`FrameSource`] rendering one [`MemoryPinRender`] snapshot.
pub struct MemoryPinSource {
    shared: Arc<Mutex<MemoryPinRender>>,
    font: Option<FontRef<'static>>,
    drawn: Option<(i64, MemoryPinRender, Arc<Frame>)>,
}

impl MemoryPinSource {
    /// Creates a live source backed by shared `MemoryPinRender` state.
    #[must_use]
    pub fn new(shared: Arc<Mutex<MemoryPinRender>>) -> Self {
        Self {
            shared,
            font: crate::banner::font(),
            drawn: None,
        }
    }
}

impl FrameSource for MemoryPinSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let tick = t.floor() as i64;
        if let Some((prev_tick, prev_state, frame)) = &self.drawn {
            if *prev_tick == tick && *prev_state == state {
                return Some(Arc::clone(frame));
            }
        }
        let frame = Arc::new(render_memory_pin_frame(&state, self.font.as_ref()));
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

/// Renders one dark-room spatial memory pin frame at [`PIN_WIDTH`] x [`PIN_HEIGHT`].
#[must_use]
pub fn render_memory_pin_frame(render: &MemoryPinRender, font: Option<&FontRef<'_>>) -> Frame {
    let b = if render.brightness.is_finite() {
        render.brightness.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if render.pin.dismissed || b <= 0.01 {
        return Frame {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    }
    let (w, h) = (PIN_WIDTH, PIN_HEIGHT);
    let mut canvas = Canvas::new(w, h);
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let hw = cx - 10.0;
    let hh = cy - 10.0;
    let rad = 16.0;

    let accent = [
        render.accent[0].clamp(0.1, 0.96),
        render.accent[1].clamp(0.1, 0.88),
        render.accent[2].clamp(0.05, 0.72),
    ];
    let border_alpha = 0.35 + 0.55 * b;
    canvas.rounded_outline(
        cx,
        cy,
        hw,
        hh,
        rad,
        if render.zone_active { 2.5 } else { 1.6 },
        Ink::new(accent, border_alpha).glow(0.25 * b, 8.0),
    );
    let tack_x = cx - hw + 20.0;
    let tack_y = cy - hh + 20.0;
    canvas.disc(
        tack_x,
        tack_y,
        5.5,
        Ink::new(accent, 0.45 + 0.50 * b).glow(0.30 * b, 6.0),
    );
    if let Some(f) = font {
        let geom = [cx, cy, hw, hh, tack_x, tack_y];
        draw_pin_header(&mut canvas, f, render, b, geom, accent);
        draw_pin_body_and_footer(&mut canvas, f, render, b, geom, accent);
    }

    // Cap peak luminance below harsh #FFFFFF flood (0.86 * (0.4 + 0.6 * b)).
    let mut frame = canvas.into_frame(0.84 * (0.35 + 0.65 * b));
    apply_pin_dark_plate(&mut frame, [cx, cy, hw, hh, rad], b);
    frame
}

fn draw_pin_header(
    canvas: &mut Canvas,
    f: &FontRef<'_>,
    render: &MemoryPinRender,
    b: f32,
    geom: [f32; 6],
    accent: Rgb,
) {
    let [cx, _cy, hw, _hh, tack_x, tack_y] = geom;
    let text_rgb: Rgb = [0.94, 0.86, 0.68];
    let due_rgb: Rgb = [0.96, 0.48, 0.28];
    let countdown = render.pin.format_countdown(render.now_unix);
    let is_due = render
        .pin
        .remaining_secs(render.now_unix)
        .is_some_and(|r| r <= 0);
    let measure = layout::measure_with(f, 0.02);

    let header_label = if countdown.is_some() {
        "TIMER PIN"
    } else {
        "MEMORY PIN"
    };
    canvas.text(
        f,
        header_label,
        (tack_x + 14.0, tack_y),
        13.0,
        0.0,
        0.05,
        Ink::new(accent, 0.45 + 0.45 * b),
    );

    if let Some(badge) = &countdown {
        let badge_col = if is_due { due_rgb } else { accent };
        let (bsz, btxt) = layout::fit_line(&measure, badge, 130.0, 15.0, 10.0);
        let bw = (Canvas::measure(f, &btxt, bsz, 0.02) + 20.0).clamp(56.0, 146.0);
        let bx = cx + hw - 14.0 - bw * 0.5;
        canvas.rounded(
            bx,
            tack_y,
            bw * 0.5,
            13.0,
            10.0,
            Ink::new(badge_col, 0.14 * b + 0.05),
        );
        canvas.rounded_outline(
            bx,
            tack_y,
            bw * 0.5,
            13.0,
            10.0,
            1.5,
            Ink::new(badge_col, 0.55 + 0.40 * b),
        );
        canvas.text(
            f,
            &btxt,
            (bx, tack_y),
            bsz,
            0.5,
            0.02,
            Ink::new(if is_due { due_rgb } else { text_rgb }, 0.55 + 0.42 * b),
        );
    }
}

fn draw_pin_body_and_footer(
    canvas: &mut Canvas,
    f: &FontRef<'_>,
    render: &MemoryPinRender,
    b: f32,
    geom: [f32; 6],
    accent: Rgb,
) {
    let [cx, cy, hw, hh, _tack_x, tack_y] = geom;
    let text_rgb: Rgb = [0.94, 0.86, 0.68];
    let soft_rgb: Rgb = [0.76, 0.66, 0.48];
    let measure = layout::measure_with(f, 0.02);

    let body_left = cx - hw + 20.0;
    let body_top = tack_y + 22.0;
    let body_w = (hw * 2.0 - 40.0).max(40.0);
    let footer_h = if render.pin.zone.is_some() || render.pin.recurrence.is_some() {
        28.0
    } else {
        10.0
    };
    let body_h = (cy + hh - footer_h - body_top).max(32.0);
    let note = if render.pin.text.trim().is_empty() {
        "Reminder"
    } else {
        render.pin.text.trim()
    };
    let fitted = layout::fit_text(&measure, note, (body_w, body_h), (28.0, 12.0));
    let tall = fitted.lines.len() as f32 * fitted.size * LINE_HEIGHT;
    let y_off = body_top + ((body_h - tall) * 0.45).max(0.0);
    layout::draw_lines(
        canvas,
        f,
        &fitted,
        (body_left, y_off),
        0.0,
        Ink::new(text_rgb, 0.42 + 0.54 * b),
    );

    let footer_y = cy + hh - 16.0;
    if let Some(zone) = render.pin.zone.as_deref().filter(|z| !z.trim().is_empty()) {
        let dot_col = if render.zone_active { accent } else { soft_rgb };
        canvas.disc(
            body_left + 4.0,
            footer_y,
            3.5,
            Ink::new(dot_col, 0.5 + 0.45 * b),
        );
        let ztxt = if render.zone_active {
            format!("{zone} · awake")
        } else {
            format!("{zone} · quiet")
        };
        let (zsz, zfit) = layout::fit_line(&measure, &ztxt, body_w * 0.65, 13.0, 9.0);
        canvas.text(
            f,
            &zfit,
            (body_left + 13.0, footer_y),
            zsz,
            0.0,
            0.02,
            Ink::new(soft_rgb, 0.45 + 0.45 * b),
        );
    }
    if let Some(rec) = render
        .pin
        .recurrence
        .as_deref()
        .filter(|r| !r.trim().is_empty())
    {
        let (rsz, rfit) = layout::fit_line(&measure, rec, body_w * 0.32, 13.0, 9.0);
        canvas.text(
            f,
            &rfit,
            (cx + hw - 18.0, footer_y),
            rsz,
            1.0,
            0.02,
            Ink::new(soft_rgb, 0.45 + 0.40 * b),
        );
    }
}

/// Applies a translucent dark charcoal backing card `[10, 12, 16]` inside the rounded card box
/// so wall notes remain legible over any room surface while keeping outside pixels transparent.
fn apply_pin_dark_plate(frame: &mut Frame, plate: [f32; 5], brightness: f32) {
    let [cx, cy, hw, hh, rad] = plate;
    let [bg_r, bg_g, bg_b] = [10.0_f32, 12.0, 16.0];
    let bg_a = 185.0 * (0.35 + 0.65 * brightness);
    let (w, h) = (frame.width, frame.height);
    for y in 0..h {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let dx = (px - cx).abs() - (hw - rad);
            let dy = (py - cy).abs() - (hh - rad);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rad;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let idx = (y as usize * w as usize + x as usize) * 4;
            let fg_a = f32::from(frame.rgba[idx + 3]) / 255.0;
            let bg_eff = (bg_a / 255.0) * cov;
            let out_a = fg_a + bg_eff * (1.0 - fg_a);
            if out_a <= 1e-4 {
                continue;
            }
            for (c, bg) in [(0, bg_r), (1, bg_g), (2, bg_b)] {
                let fg_c = f32::from(frame.rgba[idx + c]);
                let mixed = (fg_c * fg_a + bg * bg_eff * (1.0 - fg_a)) / out_a;
                frame.rgba[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
            }
            frame.rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn renders_dark_card_without_white_flood_and_brightens_on_zone_entry() {
        let font = crate::banner::font();
        let pin = SpatialMemoryPin {
            id: "keys".into(),
            surface_id: "wall-left".into(),
            anchor: [0.25, 0.50],
            zone: Some("front-door".into()),
            text: "Grab keys / umbrella".into(),
            timer_due_unix: Some(1_000_300),
            recurrence: Some("daily".into()),
            created_unix: 1_000_000,
            dismissed: false,
            nudged_reason: None,
            nudged_from: None,
        };
        let dim = render_memory_pin_frame(
            &MemoryPinRender {
                pin: pin.clone(),
                brightness: 0.28,
                zone_active: false,
                now_unix: 1_000_000,
                accent: DEFAULT_PIN_ACCENT,
            },
            font.as_ref(),
        );
        let awake = render_memory_pin_frame(
            &MemoryPinRender {
                pin: pin.clone(),
                brightness: 1.0,
                zone_active: true,
                now_unix: 1_000_000,
                accent: DEFAULT_PIN_ACCENT,
            },
            font.as_ref(),
        );
        assert_eq!((dim.width, dim.height), (PIN_WIDTH, PIN_HEIGHT));
        assert_eq!((awake.width, awake.height), (PIN_WIDTH, PIN_HEIGHT));

        let premul_max = |f: &Frame| -> u8 {
            f.rgba
                .chunks_exact(4)
                .map(|px| {
                    let a = u16::from(px[3]);
                    let r = (u16::from(px[0]) * a / 255) as u8;
                    let g = (u16::from(px[1]) * a / 255) as u8;
                    let b = (u16::from(px[2]) * a / 255) as u8;
                    r.max(g).max(b)
                })
                .max()
                .unwrap_or(0)
        };
        let avg_luma = |f: &Frame| -> f64 {
            let sum: u64 = f
                .rgba
                .chunks_exact(4)
                .map(|px| {
                    let a = u64::from(px[3]);
                    (u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2])) * a / 255
                })
                .sum();
            sum as f64 / f.rgba.chunks_exact(4).len() as f64
        };
        assert!(premul_max(&awake) < 235, "no harsh #FFFFFF flood");
        assert!(
            awake
                .rgba
                .chunks_exact(4)
                .all(|px| !(px[0] > 240 && px[1] > 240 && px[2] > 240 && px[3] > 220)),
            "no harsh white pixels"
        );
        assert!(avg_luma(&awake) > avg_luma(&dim) * 1.5);

        // Dismissed or zero brightness yields transparent 1x1 frame.
        let hidden = render_memory_pin_frame(
            &MemoryPinRender {
                pin: SpatialMemoryPin {
                    dismissed: true,
                    ..pin
                },
                brightness: 0.0,
                ..Default::default()
            },
            font.as_ref(),
        );
        assert_eq!((hidden.width, hidden.height), (1, 1));
    }
}
