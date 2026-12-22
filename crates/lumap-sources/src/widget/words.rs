//! The widgets that are mostly words: the quote of the day, the to-do list, the message board
//! and the typed weather.

use super::draw::Ctx;
use super::layout::{self, LINE_HEIGHT};
use super::{files, kinds};
use crate::status::canvas::Ink;

/// Today's quote, as large as it fits, by an accent bar; a `" -- "` in it starts the name of
/// who said it.
pub(crate) fn quote(c: &mut Ctx<'_, '_>) {
    let q = kinds::quote_for_day(&c.cfg.text, c.time.unix, c.time.utc_offset).unwrap_or_default();
    let (words, who) = match q.split_once(" -- ") {
        Some((w, who)) => (w.trim().to_string(), Some(who.trim().to_string())),
        None => (q, None),
    };
    let s = c.look.stroke;
    let bar_x = c.b.body[0] + 2.0;
    c.canvas.line(
        (bar_x, c.y(0.08)),
        (bar_x, c.y(0.92)),
        3.0 * s,
        c.accent_ink(0.85),
    );
    let x = c.b.body[0] + c.b.pad * 0.9;
    let w = c.b.body[2] - x;
    let h = c.b.body_h() * if who.is_some() { 0.78 } else { 1.0 };
    let big = (c.b.body_h() * 0.24).clamp(10.0, 48.0);
    c.block(&words, (x, c.b.body[1], w, h), (big, 9.0), c.text_ink(0.95));
    if let Some(who) = who {
        let size = (c.b.body_h() * 0.09).clamp(8.0, 16.0);
        let line = format!("- {who}");
        c.line(&line, (x, c.y(0.9)), size, w, 0.0, c.soft_ink(0.85));
    }
}

/// The to-do items with a box each, ticked and struck through when done. On a tall shape there
/// is height to spare, so a long item goes on to more lines instead of shrinking.
pub(crate) fn todo(c: &mut Ctx<'_, '_>) {
    let file = files::todo_text(&c.cfg.path);
    let items = kinds::todo_items(file.as_deref().unwrap_or(&c.cfg.text));
    if items.is_empty() {
        let size = (c.b.body_h() * 0.12).clamp(9.0, 22.0);
        let (x, w) = (c.b.body[0], c.b.body_w());
        c.line(
            "Nothing to do",
            (x, c.y(0.4)),
            size,
            w,
            0.0,
            c.soft_ink(0.8),
        );
        return;
    }
    let rows = items.len().clamp(3, 6);
    let row_h = c.b.body_h() / rows as f32;
    let size = (row_h * 0.5).clamp(9.0, 26.0);
    let s = c.look.stroke;
    for (i, (done, label)) in items.iter().take(6).enumerate() {
        let y = c.b.body[1] + row_h * (i as f32 + 0.5);
        let half = size * 0.36;
        let bx = c.b.body[0] + half + 1.0;
        let box_ink = if *done {
            c.soft_ink(0.6)
        } else {
            c.accent_ink(0.85)
        };
        c.canvas
            .rounded_outline(bx, y, half, half, 2.0, 1.5 * s, box_ink);
        if *done {
            let tick = c.accent_ink(0.9);
            let mid = (bx - half * 0.1, y + half * 0.5);
            c.canvas.line((bx - half * 0.55, y), mid, 1.8 * s, tick);
            c.canvas
                .line(mid, (bx + half * 0.65, y - half * 0.6), 1.8 * s, tick);
        }
        let x = bx + half + size * 0.5;
        let w = (c.b.body[2] - x).max(8.0);
        let ink = if *done {
            c.soft_ink(0.55)
        } else {
            c.text_ink(0.92)
        };
        if c.tall() {
            wrapped_item(c, label, (x, y, w, row_h * 0.9), size, *done, ink);
            continue;
        }
        let drawn = c.line(label, (x, y), size, w, 0.0, ink);
        if *done && c.look.fine && drawn > 0.0 {
            c.canvas
                .line((x, y), (x + drawn, y), 1.2 * s, c.soft_ink(0.5));
        }
    }
}

/// A to-do item in a box `w` by `h` starting at `x` with its middle at `y`, over as many lines
/// as it needs, each struck through when it is `done`.
fn wrapped_item(
    c: &mut Ctx<'_, '_>,
    label: &str,
    (x, y, w, h): (f32, f32, f32, f32),
    size: f32,
    done: bool,
    ink: Ink,
) {
    let Some(fitted) = c.block(label, (x, y - h * 0.5, w, h), (size, 9.0), ink) else {
        return;
    };
    let (Some(font), true) = (c.font, done && c.look.fine) else {
        return;
    };
    let step = fitted.size * LINE_HEIGHT;
    let first = y - step * (fitted.lines.len() as f32 - 1.0) * 0.5;
    let measure = layout::measure_with(font, 0.01);
    for (i, line) in fitted.lines.iter().enumerate() {
        let at = first + step * i as f32;
        let end = x + measure(line, fitted.size);
        let rule = 1.2 * c.look.stroke;
        c.canvas.line((x, at), (end, at), rule, c.soft_ink(0.5));
    }
}

/// A note sent from the phone remote (or typed), as large as it fits.
pub(crate) fn message(c: &mut Ctx<'_, '_>) {
    let msg = c.cfg.text.trim().to_string();
    let (text, ink) = if msg.is_empty() {
        (
            "Send a note from the phone remote".to_string(),
            c.soft_ink(0.8),
        )
    } else {
        (msg, c.text_ink(0.95))
    };
    let big = (c.b.body_h() * 0.30).clamp(10.0, 56.0);
    let area = (c.b.body[0], c.b.body[1], c.b.body_w(), c.b.body_h());
    c.block(&text, area, (big, 9.0), ink);
}

/// The weather a user typed: the temperature large, the sky beside it (below it on a tall
/// shape), and the hourly temperatures as bars.
pub(crate) fn weather(c: &mut Ctx<'_, '_>) {
    let wx = kinds::weather(&c.cfg.text);
    let top_share = if wx.hourly.is_empty() { 1.0 } else { 0.55 };
    let top_h = c.b.body_h() * top_share;
    // On a tall shape the temperature has the upper part to itself, the sky the lower.
    let below = c.tall() && wx.temp.is_some() && !wx.sky.is_empty();
    let mid = c.b.body[1] + top_h * if below { 0.3 } else { 0.5 };
    let mut x = c.b.body[0];
    if let Some(temp) = wx.temp.as_ref() {
        let big = (top_h * 0.62).clamp(14.0, 72.0);
        let ink = c.text_ink(0.95);
        let room = c.b.body_w() * if below { 1.0 } else { 0.5 };
        let drawn = c.line(temp, (x, mid), big, room, 0.0, ink);
        if !below {
            x += drawn + c.b.pad;
        }
    }
    if !wx.sky.is_empty() {
        let w = (c.b.body[2] - x).max(8.0);
        let size = (top_h * 0.24).clamp(9.0, 24.0);
        let sky = wx.sky.clone();
        let area = if below {
            (x, c.b.body[1] + top_h * 0.55, w, top_h * 0.4)
        } else {
            (x, c.b.body[1], w, top_h)
        };
        c.block(&sky, area, (size, 8.0), c.soft_ink(0.9));
    }
    if wx.hourly.is_empty() {
        return;
    }
    let n = wx.hourly.len();
    let lo = wx.hourly.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = wx.hourly.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(1e-3);
    let bars_top = c.y(0.62);
    let label = (c.b.body_h() * 0.08).clamp(8.0, 14.0);
    let floor = c.b.body[3] - if c.look.fine { label * 1.4 } else { 0.0 };
    let tall = (floor - bars_top).max(4.0);
    let slot = c.b.body_w() / n as f32;
    for (i, v) in wx.hourly.iter().enumerate() {
        let bx = c.b.body[0] + slot * (i as f32 + 0.5);
        let bh = tall * (0.25 + 0.75 * (v - lo) / span);
        let hw = (slot * 0.22).max(1.5);
        c.canvas.rounded(
            bx,
            floor - bh * 0.5,
            hw,
            bh * 0.5,
            hw.min(4.0),
            c.accent_ink(0.82),
        );
        if c.look.fine {
            let text = format!("{v:.0}");
            let ink = c.soft_ink(0.8);
            c.line(
                &text,
                (bx, c.b.body[3] - label * 0.5),
                label,
                slot * 0.9,
                0.5,
                ink,
            );
        }
    }
}
