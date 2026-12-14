//! Drawing each widget kind inside the body box below its title.
//!
//! Most kinds put a graphic (a ring, a moon) in a square on the left and words in the column
//! to its right; the wide shape simply gives the column more room.

use super::kinds::{self, FADE};
use super::layout::{self, Fitted, LINE_HEIGHT};
use super::{files, Boxes, Look, WidgetTime};
use crate::status::canvas::{circle, Canvas, Ink};
use ab_glyph::FontRef;
use lumap_core::project::WidgetConfig;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Everything a kind draws with.
pub(crate) struct Ctx<'a, 'f> {
    pub canvas: &'a mut Canvas,
    pub cfg: &'a WidgetConfig,
    pub b: Boxes,
    pub look: Look,
    pub time: &'a WidgetTime,
    pub font: Option<&'a FontRef<'f>>,
    /// What the music, the media session and the machine are doing.
    pub live: &'a super::WidgetLive,
}

impl Ctx<'_, '_> {
    /// The square for a graphic at the body's left: its centre and side.
    pub(crate) fn graphic(&self) -> (f32, f32, f32) {
        let side = self.b.body_h().min(self.b.body_w() * 0.4);
        (
            self.b.body[0] + side * 0.5,
            self.b.body[1] + self.b.body_h() * 0.5,
            side,
        )
    }

    /// The column right of the graphic: its left edge and width.
    pub(crate) fn column(&self) -> (f32, f32) {
        let (_, _, side) = self.graphic();
        let x = self.b.body[0] + side + self.b.pad * 0.8;
        (x, (self.b.body[2] - x).max(8.0))
    }

    /// A point `share` of the way down the body.
    pub(crate) fn y(&self, share: f32) -> f32 {
        self.b.body[1] + self.b.body_h() * share
    }

    /// One line at `(x, y)` fitted to `max_w` (shrunk, then cut short); returns how wide it
    /// was drawn.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        size: f32,
        max_w: f32,
        align: f32,
        ink: Ink,
    ) -> f32 {
        let Some(font) = self.font else { return 0.0 };
        let measure = layout::measure_with(font, 0.02);
        let (size, text) = layout::fit_line(&measure, text, max_w, size, 8.0);
        self.canvas
            .text(font, &text, (x, y), size, align, 0.02, ink)
    }

    /// `text` fitted to the box `(x, top, w, h)` and drawn with its lines centred in its
    /// height; returns the fit.
    pub(crate) fn block(
        &mut self,
        text: &str,
        (x, top, w, h): (f32, f32, f32, f32),
        sizes: (f32, f32),
        ink: Ink,
    ) -> Option<Fitted> {
        let font = self.font?;
        let fitted = layout::fit_text(&layout::measure_with(font, 0.01), text, (w, h), sizes);
        let tall = fitted.lines.len() as f32 * fitted.size * LINE_HEIGHT;
        let top = top + ((h - tall) * 0.5).max(0.0);
        layout::draw_lines(self.canvas, font, &fitted, (x, top), 0.0, ink);
        Some(fitted)
    }

    pub(crate) fn text_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.text, alpha)
    }

    pub(crate) fn soft_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.soft, alpha)
    }

    pub(crate) fn accent_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.accent, alpha)
    }
}

/// Focus and break: a ring that empties as the block runs down, the time left, and which
/// block it is.
pub(crate) fn timer(c: &mut Ctx<'_, '_>) {
    let (work, rest) = c.cfg.pomodoro_seconds();
    let p = kinds::pomodoro(work, rest, c.time.timer);
    let (gx, gy, side) = c.graphic();
    let r = side * 0.40;
    let s = c.look.stroke;
    c.canvas.ring(gx, gy, r, 4.0 * s, c.soft_ink(0.3));
    let ink = if p.focus {
        c.accent_ink(0.95)
    } else {
        c.soft_ink(0.9)
    };
    c.canvas.arc(
        gx,
        gy,
        r,
        5.0 * s,
        -FRAC_PI_2,
        TAU * p.share,
        ink.glow(0.35, 6.0),
    );
    let (x, w) = c.column();
    let rem = p.remaining.ceil() as u64;
    let clock = format!("{:02}:{:02}", rem / 60, rem % 60);
    let big = (c.b.body_h() * 0.36).clamp(14.0, 72.0);
    c.line(&clock, (x, c.y(0.3)), big, w, 0.0, c.text_ink(0.95));
    let state = if c.cfg.paused {
        "PAUSED".to_string()
    } else if !p.focus {
        "BREAK".to_string()
    } else if rest > 0.0 {
        format!("FOCUS - ROUND {}", p.round)
    } else {
        "FOCUS".to_string()
    };
    let small = (c.b.body_h() * 0.11).clamp(9.0, 22.0);
    c.line(&state, (x, c.y(0.6)), small, w, 0.0, c.accent_ink(0.9));
    let text = c.cfg.text.clone();
    let h = c.b.body_h() * 0.28;
    c.block(&text, (x, c.y(0.72), w, h), (small, 8.0), c.soft_ink(0.85));
}

/// Days, hours and minutes to a date (hours, minutes and seconds on its last day).
pub(crate) fn countdown(c: &mut Ctx<'_, '_>) {
    let Some(left) = kinds::countdown(&c.cfg.target_date, c.time.unix, c.time.utc_offset) else {
        let (x, w) = (c.b.body[0], c.b.body_w());
        let size = (c.b.body_h() * 0.12).clamp(9.0, 22.0);
        c.line(
            "Set a date as YYYY-MM-DD",
            (x, c.y(0.4)),
            size,
            w,
            0.0,
            c.soft_ink(0.85),
        );
        return;
    };
    let headline = if left.past && left.today {
        Some("Today".to_string())
    } else if left.past {
        Some(match left.days {
            0 => "Earlier today".to_string(),
            1 => "1 day ago".to_string(),
            n => format!("{n} days ago"),
        })
    } else {
        None
    };
    if let Some(head) = headline {
        let size = (c.b.body_h() * 0.34).clamp(14.0, 72.0);
        let (x, w) = (c.b.body[0], c.b.body_w());
        c.line(&head, (x, c.y(0.36)), size, w, 0.0, c.text_ink(0.95));
    } else {
        let cells = if left.days >= 1 {
            [
                (left.days, "DAYS"),
                (left.hours, "HRS"),
                (left.minutes, "MIN"),
            ]
        } else {
            [
                (left.hours, "HRS"),
                (left.minutes, "MIN"),
                (left.seconds, "SEC"),
            ]
        };
        let cell_w = c.b.body_w() / 3.0;
        let big = (c.b.body_h() * 0.36).clamp(14.0, 72.0);
        let small = (c.b.body_h() * 0.09).clamp(8.0, 16.0);
        for (i, (n, label)) in cells.iter().enumerate() {
            let cx = c.b.body[0] + cell_w * (i as f32 + 0.5);
            let num = if i == 0 {
                n.to_string()
            } else {
                format!("{n:02}")
            };
            c.line(
                &num,
                (cx, c.y(0.32)),
                big,
                cell_w * 0.88,
                0.5,
                c.text_ink(0.95),
            );
            c.line(
                label,
                (cx, c.y(0.62)),
                small,
                cell_w * 0.88,
                0.5,
                c.accent_ink(0.85),
            );
        }
    }
    let rule_y = c.y(0.72);
    let s = c.look.stroke;
    if c.look.fine {
        c.canvas.line(
            (c.b.body[0], rule_y),
            (c.b.body[2], rule_y),
            1.2 * s,
            c.accent_ink(0.35),
        );
    }
    let text = c.cfg.text.clone();
    let size = (c.b.body_h() * 0.11).clamp(9.0, 22.0);
    let area = (
        c.b.body[0],
        rule_y + 2.0,
        c.b.body_w(),
        c.b.body[3] - rule_y - 2.0,
    );
    c.block(&text, area, (size, 8.0), c.soft_ink(0.9));
}

/// Lights the part of a disc the sun lights at `phase` (northern sky: waxing on the right):
/// the disc cut by the terminator, an ellipse across it.
pub(crate) fn moon(canvas: &mut Canvas, (cx, cy, r): (f32, f32, f32), phase: f64, ink: Ink) {
    let edge = (TAU * phase as f32).cos();
    let waxing = phase < 0.5;
    canvas.shape([cx - r, cy - r, cx + r, cy + r], ink, move |x, y| {
        let disc = circle(x, y, cx, cy, r);
        let nx = (x - cx) / r;
        let ny = ((y - cy) / r).clamp(-1.0, 1.0);
        let terminator = edge * (1.0 - ny * ny).max(0.0).sqrt();
        let past = if waxing {
            terminator - nx
        } else {
            nx + terminator
        };
        disc.max(past * r)
    });
}

/// Tonight's moon, drawn at its phase, with its name, and today's sunrise and sunset.
pub(crate) fn moon_sun(c: &mut Ctx<'_, '_>) {
    let m = kinds::moon_phase(c.time.unix);
    let (gx, gy, side) = c.graphic();
    let r = side * 0.40;
    if c.look.fine {
        c.canvas
            .ring(gx, gy, r, 1.2 * c.look.stroke, c.soft_ink(0.22));
    }
    let moon_ink = c.accent_ink(0.9).glow(0.35, 8.0);
    moon(c.canvas, (gx, gy, r), m.phase, moon_ink);
    let (x, w) = c.column();
    let big = (c.b.body_h() * 0.15).clamp(10.0, 30.0);
    let small = (c.b.body_h() * 0.10).clamp(8.0, 20.0);
    c.line(m.name, (x, c.y(0.12)), big, w, 0.0, c.text_ink(0.95));
    let lit = format!("{:.0}% lit", m.lit * 100.0);
    c.line(&lit, (x, c.y(0.30)), small, w, 0.0, c.soft_ink(0.85));
    let place = c.time.sun_place();
    let Some(sun) = lumap_core::sun::sun_times_unix(place, c.time.unix, c.time.utc_offset) else {
        c.line(
            "No sunrise today",
            (x, c.y(0.5)),
            small,
            w,
            0.0,
            c.soft_ink(0.85),
        );
        return;
    };
    let rise = format!("Sunrise {}", lumap_core::sun::format_hour(sun.sunrise));
    let set = format!("Sunset {}", lumap_core::sun::format_hour(sun.sunset));
    c.line(&rise, (x, c.y(0.48)), small, w, 0.0, c.soft_ink(0.9));
    c.line(&set, (x, c.y(0.64)), small, w, 0.0, c.soft_ink(0.9));
    if !c.look.fine {
        return;
    }
    // The sun's path from sunrise (left) to sunset (right), and where it is now.
    let horizon = c.y(0.98);
    let pr = (c.b.body_h() * 0.14).min(w * 0.4);
    let px = x + w * 0.5;
    let s = c.look.stroke;
    c.canvas.line(
        (px - pr * 1.3, horizon),
        (px + pr * 1.3, horizon),
        1.2 * s,
        c.soft_ink(0.4),
    );
    c.canvas
        .arc(px, horizon, pr, 1.2 * s, PI, PI, c.soft_ink(0.3));
    let hour = (c.time.unix + i64::from(c.time.utc_offset)).rem_euclid(86_400) as f64 / 3600.0;
    let day = sun.daylight_hours().max(0.1);
    let into = (hour - sun.sunrise).rem_euclid(24.0);
    if into <= day {
        let a = PI + PI * (into / day) as f32;
        let sun_ink = Ink::new([0.98, 0.76, 0.36], 0.9).glow(0.4, 5.0);
        c.canvas
            .disc(px + pr * a.cos(), horizon + pr * a.sin(), 3.5 * s, sun_ink);
    }
}

/// The photos of a folder, each fitted whole inside the body, fading slowly one into the next.
pub(crate) fn photos(c: &mut Ctx<'_, '_>) {
    let paths = files::photo_paths(&c.cfg.path);
    let (cx, cy) = (
        (c.b.body[0] + c.b.body[2]) * 0.5,
        (c.b.body[1] + c.b.body[3]) * 0.5,
    );
    let (aw, ah) = (c.b.body_w(), c.b.body_h());
    if paths.is_empty() {
        let s = c.look.stroke;
        c.canvas
            .rounded_outline(cx, cy, aw * 0.5, ah * 0.5, 10.0, 1.5 * s, c.accent_ink(0.5));
        let text = c.cfg.text.clone();
        let size = (ah * 0.12).clamp(9.0, 22.0);
        let pad = c.b.pad;
        let area = (c.b.body[0] + pad, c.b.body[1], aw - 2.0 * pad, ah);
        c.block(&text, area, (size, 8.0), c.text_ink(0.88));
        return;
    }
    let hold = f64::from(c.cfg.photo_seconds.max(2.0));
    let t = c.time.elapsed.max(0.0);
    let n = paths.len();
    let i = (t / hold).floor() as usize % n;
    let into = t.rem_euclid(hold);
    let fade = if n > 1 && into > hold - FADE {
        ((into - (hold - FADE)) / FADE) as f32
    } else {
        0.0
    };
    for (k, gain) in [(i, 1.0 - fade), ((i + 1) % n, fade)] {
        if gain <= 0.0 {
            continue;
        }
        let Some(photo) = files::photo(&paths[k]) else {
            continue;
        };
        let (iw, ih, ref rgba) = *photo;
        let aspect = iw.max(1) as f32 / ih.max(1) as f32;
        let (hw, hh) = if aspect > aw / ah {
            (aw * 0.5, aw * 0.5 / aspect)
        } else {
            (ah * 0.5 * aspect, ah * 0.5)
        };
        c.canvas
            .blit_rounded_rgb((cx, cy), (hw, hh), 8.0, (iw, ih), rgba, 0.82 * gain);
    }
}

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

/// The to-do items with a box each, ticked and struck through when done.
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
        let drawn = c.line(label, (x, y), size, w, 0.0, ink);
        if *done && c.look.fine && drawn > 0.0 {
            c.canvas
                .line((x, y), (x + drawn, y), 1.2 * s, c.soft_ink(0.5));
        }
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

/// The weather a user typed: the temperature large, the sky beside it, and the hourly
/// temperatures as bars.
pub(crate) fn weather(c: &mut Ctx<'_, '_>) {
    let wx = kinds::weather(&c.cfg.text);
    let top_share = if wx.hourly.is_empty() { 1.0 } else { 0.55 };
    let top_h = c.b.body_h() * top_share;
    let mid = c.b.body[1] + top_h * 0.5;
    let mut x = c.b.body[0];
    if let Some(temp) = wx.temp.as_ref() {
        let big = (top_h * 0.62).clamp(14.0, 72.0);
        let ink = c.text_ink(0.95);
        let drawn = c.line(temp, (x, mid), big, c.b.body_w() * 0.5, 0.0, ink);
        x += drawn + c.b.pad;
    }
    if !wx.sky.is_empty() {
        let w = (c.b.body[2] - x).max(8.0);
        let size = (top_h * 0.24).clamp(9.0, 24.0);
        let sky = wx.sky.clone();
        c.block(
            &sky,
            (x, c.b.body[1], w, top_h),
            (size, 8.0),
            c.soft_ink(0.9),
        );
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
