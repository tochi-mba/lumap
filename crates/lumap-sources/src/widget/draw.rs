//! Drawing each widget kind inside the body box below its title.
//!
//! Most kinds put a graphic (a ring, a moon) in a square on the left and words in the column
//! to its right; a wide shape simply gives the column more room. On a tall one (a door) the
//! graphic is as wide as the body and the words go below it.
//!
//! A kind that moves is drawn in two parts: `*_still` on the layer that is kept (see
//! [`super::still`]) and the rest over it. A still part reads nothing of the time or the music
//! that is not in the layer's key.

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

/// A box words are laid out in: its left and top edges, its width and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub x: f32,
    pub top: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    /// A point `share` of the way down it.
    pub fn y(&self, share: f32) -> f32 {
        self.top + self.h * share
    }

    /// Its bottom edge.
    pub fn bottom(&self) -> f32 {
        self.top + self.h
    }
}

/// How tall the words below a graphic may stand on a tall shape, of the body's width: on a
/// very tall one, lines further apart than this no longer read as one group.
const STACKED_WORDS: f32 = 1.25;

/// The smallest a block of words is made to keep a long word whole, of the size asked for. A
/// word longer than that (a web address) is cut, rather than making all the words tiny.
const WHOLE_WORD_FLOOR: f32 = 0.4;

impl Ctx<'_, '_> {
    /// Whether the body is taller than it is wide, as on a door.
    pub(crate) fn tall(&self) -> bool {
        self.b.body_h() > self.b.body_w()
    }

    /// On a tall shape: a graphic `art_h` tall above the words, both together in the middle of
    /// the body's height. Gives the graphic's top and the words' box.
    pub(crate) fn stacked(&self, art_h: f32) -> (f32, Area) {
        let gap = self.b.pad * 0.8;
        let room = self.b.body_h() - art_h - gap;
        let h = room.min(self.b.body_w() * STACKED_WORDS).max(8.0);
        let top = self.b.body[1] + ((room - h) * 0.5).max(0.0);
        let words = Area {
            x: self.b.body[0],
            top: top + art_h + gap,
            w: self.b.body_w(),
            h,
        };
        (top, words)
    }

    /// The side of the square graphic on a tall shape.
    fn stacked_side(&self) -> f32 {
        self.b.body_w().min(self.b.body_h() * 0.5)
    }

    /// The square for a graphic, at the body's left or on a tall shape above the words: its
    /// centre and side.
    pub(crate) fn graphic(&self) -> (f32, f32, f32) {
        if self.tall() {
            let side = self.stacked_side();
            let (top, _) = self.stacked(side);
            return (
                (self.b.body[0] + self.b.body[2]) * 0.5,
                top + side * 0.5,
                side,
            );
        }
        let side = self.b.body_h().min(self.b.body_w() * 0.4);
        (
            self.b.body[0] + side * 0.5,
            self.b.body[1] + self.b.body_h() * 0.5,
            side,
        )
    }

    /// The words' column: right of the graphic, or on a tall shape below it.
    pub(crate) fn column(&self) -> Area {
        if self.tall() {
            return self.stacked(self.stacked_side()).1;
        }
        let (_, _, side) = self.graphic();
        let x = self.b.body[0] + side + self.b.pad * 0.8;
        Area {
            x,
            top: self.b.body[1],
            w: (self.b.body[2] - x).max(8.0),
            h: self.b.body_h(),
        }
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
    /// height; returns the fit. The type is made smaller rather than cut a word in two.
    pub(crate) fn block(
        &mut self,
        text: &str,
        (x, top, w, h): (f32, f32, f32, f32),
        sizes: (f32, f32),
        ink: Ink,
    ) -> Option<Fitted> {
        let font = self.font?;
        let measure = layout::measure_with(font, 0.01);
        let floor = sizes.1.max(sizes.0 * WHOLE_WORD_FLOOR);
        let most = layout::whole_words_size(&measure, text, w, sizes.0, floor);
        let fitted = layout::fit_text(&measure, text, (w, h), (most, sizes.1));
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

/// The timer's still part: the ring's track and the note under the clock.
pub(crate) fn timer_still(c: &mut Ctx<'_, '_>) {
    let (gx, gy, side) = c.graphic();
    let s = c.look.stroke;
    c.canvas.ring(gx, gy, side * 0.40, 4.0 * s, c.soft_ink(0.3));
    let col = c.column();
    let small = (col.h * 0.11).clamp(9.0, 22.0);
    let text = c.cfg.text.clone();
    c.block(
        &text,
        (col.x, col.y(0.72), col.w, col.h * 0.28),
        (small, 8.0),
        c.soft_ink(0.85),
    );
}

/// Focus and break: a ring that empties as the block runs down, the time left, and which
/// block it is.
pub(crate) fn timer(c: &mut Ctx<'_, '_>) {
    let (work, rest) = c.cfg.pomodoro_seconds();
    let p = kinds::pomodoro(work, rest, c.time.timer);
    let (gx, gy, side) = c.graphic();
    let r = side * 0.40;
    let s = c.look.stroke;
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
    let col = c.column();
    let rem = p.remaining.ceil() as u64;
    let clock = format!("{:02}:{:02}", rem / 60, rem % 60);
    let big = (col.h * 0.36).clamp(14.0, 72.0);
    let ink = c.text_ink(0.95);
    c.line(&clock, (col.x, col.y(0.3)), big, col.w, 0.0, ink);
    let state = if c.cfg.paused {
        "PAUSED".to_string()
    } else if !p.focus {
        "BREAK".to_string()
    } else if rest > 0.0 {
        format!("FOCUS - ROUND {}", p.round)
    } else {
        "FOCUS".to_string()
    };
    let small = (col.h * 0.11).clamp(9.0, 22.0);
    let ink = c.accent_ink(0.9);
    c.line(&state, (col.x, col.y(0.6)), small, col.w, 0.0, ink);
}

/// The countdown's still part: the rule and what the date is, or how to write one. Whether
/// the text is a date does not hang on the time.
pub(crate) fn countdown_still(c: &mut Ctx<'_, '_>) {
    if kinds::countdown(&c.cfg.target_date, c.time.unix, c.time.utc_offset).is_none() {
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

/// Days, hours and minutes to a date (hours, minutes and seconds on its last day): side by
/// side, or on a tall shape one above the other.
pub(crate) fn countdown(c: &mut Ctx<'_, '_>) {
    let Some(left) = kinds::countdown(&c.cfg.target_date, c.time.unix, c.time.utc_offset) else {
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
        // Each number's box, and how far down it the number and its unit stand: a third of the
        // width of the space above the rule, or on a tall shape a third of its height.
        let tall = c.tall();
        let (cell_w, row_h) = if tall {
            (c.b.body_w(), c.b.body_h() * 0.24)
        } else {
            (c.b.body_w() / 3.0, c.b.body_h())
        };
        let (num_at, label_at) = if tall { (0.38, 0.85) } else { (0.32, 0.62) };
        let share = if tall { 0.6 } else { 0.36 };
        let big = (row_h * share).clamp(14.0, 72.0);
        let small = (c.b.body_h() * 0.09).clamp(8.0, 16.0);
        for (i, (n, label)) in cells.iter().enumerate() {
            let (col, row) = if tall { (0, i) } else { (i, 0) };
            let cx = c.b.body[0] + cell_w * (col as f32 + 0.5);
            let top = c.b.body[1] + row_h * row as f32;
            let num = if i == 0 {
                n.to_string()
            } else {
                format!("{n:02}")
            };
            c.line(
                &num,
                (cx, top + row_h * num_at),
                big,
                cell_w * 0.88,
                0.5,
                c.text_ink(0.95),
            );
            c.line(
                label,
                (cx, top + row_h * label_at),
                small,
                cell_w * 0.88,
                0.5,
                c.accent_ink(0.85),
            );
        }
    }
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

/// Tonight's moon, drawn at its phase, with its name, and today's sunrise and sunset: as they
/// are at the start of the minute, for the picture is kept for that long.
pub(crate) fn moon_sun(c: &mut Ctx<'_, '_>) {
    let now = c.time.unix - (c.time.unix + i64::from(c.time.utc_offset)).rem_euclid(60);
    let m = kinds::moon_phase(now);
    let (gx, gy, side) = c.graphic();
    let r = side * 0.40;
    if c.look.fine {
        c.canvas
            .ring(gx, gy, r, 1.2 * c.look.stroke, c.soft_ink(0.22));
    }
    let moon_ink = c.accent_ink(0.9).glow(0.35, 8.0);
    moon(c.canvas, (gx, gy, r), m.phase, moon_ink);
    let col = c.column();
    let (x, w) = (col.x, col.w);
    let big = (col.h * 0.15).clamp(10.0, 30.0);
    let small = (col.h * 0.10).clamp(8.0, 20.0);
    c.line(m.name, (x, col.y(0.12)), big, w, 0.0, c.text_ink(0.95));
    let lit = format!("{:.0}% lit", m.lit * 100.0);
    c.line(&lit, (x, col.y(0.30)), small, w, 0.0, c.soft_ink(0.85));
    let place = c.time.sun_place();
    let Some(sun) = lumap_core::sun::sun_times_unix(place, now, c.time.utc_offset) else {
        c.line(
            "No sunrise today",
            (x, col.y(0.5)),
            small,
            w,
            0.0,
            c.soft_ink(0.85),
        );
        return;
    };
    let rise = format!("Sunrise {}", lumap_core::sun::format_hour(sun.sunrise));
    let set = format!("Sunset {}", lumap_core::sun::format_hour(sun.sunset));
    c.line(&rise, (x, col.y(0.48)), small, w, 0.0, c.soft_ink(0.9));
    c.line(&set, (x, col.y(0.64)), small, w, 0.0, c.soft_ink(0.9));
    if !c.look.fine {
        return;
    }
    // The sun's path from sunrise (left) to sunset (right), and where it is now.
    let horizon = col.y(0.98);
    let pr = (col.h * 0.14).min(w * 0.4);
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
    let hour = (now + i64::from(c.time.utc_offset)).rem_euclid(86_400) as f64 / 3600.0;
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
