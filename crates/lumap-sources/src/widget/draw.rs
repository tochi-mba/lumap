//! Drawing the timer, the countdown, the moon and sun and the photo frame.

use super::ctx::{Ctx, GAP, LEAST, MAIN, SECOND, SMALL};
use super::files;
use super::kinds::{self, Countdown, FADE};
use super::layout::{Area, Arrangement};
use super::quiet;
use super::stage::Scene;
use crate::status::canvas::{circle, Ink};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Focus and break: a ring that empties as the block runs down, the time left, and which
/// block it is. A block that runs out ends in a bloom.
pub(crate) fn timer(c: &mut Ctx<'_, '_>) {
    let (work, rest) = c.cfg.pomodoro_seconds();
    let p = kinds::pomodoro(work, rest, c.time.timer);
    let at = c.parts();
    let (gx, gy) = at.graphic.at(0.5, 0.5);
    let r = at.graphic.w * 0.44;
    let wide = c.stroke(9.0);
    let faint = c.soft_ink(0.22);
    c.canvas.ring(gx, gy, r, wide * 0.6, faint);
    let ink = if p.focus {
        c.accent_ink(0.95)
    } else {
        c.soft_ink(0.95)
    };
    // By whole seconds, as the figures count, so the ring rests between them.
    let left = p.remaining.ceil();
    let block = if p.focus { work } else { rest };
    let share = c.eased("share", (left / block.max(1.0)).min(1.0) as f32);
    c.canvas
        .arc(gx, gy, r, wide, -FRAC_PI_2, TAU * share, ink.glow(0.3, 9.0));
    // A timer started again is not one that ended.
    let ended = c.changing("block", &(p.focus, p.round), 1.8);
    if let Some(x) = ended.filter(|_| !p.focus || p.round > 1) {
        c.bloom((gx, gy), r * 1.05, x);
    }
    let left = left as u64;
    let clock = format!("{:02}:{:02}", left / 60, left % 60);
    let ink = c.text_ink(0.96);
    c.value("clock", &clock, at.main, MAIN, at.align, ink);
    let state = if c.cfg.paused {
        "Paused".to_string()
    } else if !p.focus {
        "Break".to_string()
    } else if rest > 0.0 && p.round > 1 {
        format!("Focus, round {}", p.round)
    } else {
        "Focus".to_string()
    };
    let text = c.cfg.text.trim().to_string();
    let share = if text.is_empty() { 1.0 } else { 0.42 };
    let (top, under) = at.second.split_down(share, 2.0);
    let ink = c.accent_ink(0.95);
    c.words("state", &state, top, (SECOND, LEAST), at.align, ink);
    if !text.is_empty() {
        let ink = c.soft_ink(0.95);
        c.words("text", &text, under, (SMALL, LEAST), at.align, ink);
    }
}

/// Days, hours and minutes to a date (hours, minutes and seconds on its last day); the moment it
/// comes ends in a bloom.
pub(crate) fn countdown(c: &mut Ctx<'_, '_>) {
    let Some(left) = kinds::countdown(&c.cfg.target_date, c.time.unix, c.time.utc_offset) else {
        quiet::picture(c);
        return;
    };
    let body = c.body();
    let text = c.cfg.text.trim().to_string();
    let share = if text.is_empty() { 1.0 } else { 0.76 };
    let (top, under) = body.split_down(share, 4.0);
    if left.past {
        let head = match (left.today, left.days) {
            (true, _) => "Today".to_string(),
            (_, 0) => "Earlier today".to_string(),
            (_, 1) => "1 day ago".to_string(),
            (_, n) => format!("{n} days ago"),
        };
        let ink = c.text_ink(0.96);
        c.words("head", &head, top, (MAIN, LEAST), 0.5, ink);
    } else {
        counted(c, &left, top);
    }
    let here = c.ending("there", left.past && left.today, 3.0);
    if let Some(x) = here {
        c.bloom(body.at(0.5, 0.5), body.w.min(body.h) * 0.5, x);
    }
    if !text.is_empty() {
        let ink = c.soft_ink(1.0);
        c.words("text", &text, under, (SECOND * 1.2, LEAST), 0.5, ink);
    }
}

/// The three numbers of a countdown and what each counts: side by side, or on a door and a
/// square the largest above the other two.
fn counted(c: &mut Ctx<'_, '_>, left: &Countdown, area: Area) {
    let of = |n: i64, one: &str| {
        let plural = if n == 1 { "" } else { "s" };
        format!("{one}{plural}")
    };
    let cells = if left.days >= 1 {
        [
            (left.days, of(left.days, "day")),
            (left.hours, of(left.hours, "hour")),
            (left.minutes, "min".to_string()),
        ]
    } else {
        [
            (left.hours, of(left.hours, "hour")),
            (left.minutes, "min".to_string()),
            (left.seconds, "sec".to_string()),
        ]
    };
    let places = if c.arrangement() == Arrangement::Tall {
        let (top, under) = area.split_down(0.58, 6.0);
        let (a, b) = under.split_across(0.5, GAP);
        [top, a, b]
    } else {
        let (a, rest) = area.split_across(1.0 / 3.0, GAP);
        let (b, d) = rest.split_across(0.5, GAP);
        [a, b, d]
    };
    for (i, ((n, label), place)) in cells.iter().zip(places).enumerate() {
        let number = if i == 0 {
            n.to_string()
        } else {
            format!("{n:02}")
        };
        let (figure, name) = place.split_down(0.72, 2.0);
        let ink = c.text_ink(0.96);
        c.value(("n", i), &number, figure, MAIN * 1.1, 0.5, ink);
        let ink = c.accent_ink(0.95);
        c.line(label, name.at(0.5, 0.4), SECOND, name.w, 0.5, ink);
    }
}

/// Lights the part of a disc the sun lights at `phase` (northern sky: waxing on the right):
/// the disc cut by the terminator, an ellipse across it.
pub(crate) fn moon(canvas: &mut Scene, (cx, cy, r): (f32, f32, f32), phase: f64, ink: Ink) {
    let edge = (TAU * phase as f32).cos();
    let waxing = phase < 0.5;
    let key = [cx, cy, r, phase as f32];
    canvas.shape(&key, [cx - r, cy - r, cx + r, cy + r], ink, move |x, y| {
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
    let at = c.parts();
    let (gx, gy) = at.graphic.at(0.5, 0.5);
    let r = at.graphic.w * 0.45;
    if c.look.fine {
        let ink = c.soft_ink(0.22);
        c.canvas.ring(gx, gy, r, c.look.stroke * 1.4, ink);
    }
    let moon_ink = c.accent_ink(0.9).glow(0.35, 8.0);
    moon(c.canvas, (gx, gy, r), m.phase, moon_ink);
    let (name, rest) = if c.arrangement() == Arrangement::Strip {
        (at.main, at.second)
    } else {
        let whole = Area {
            h: at.second.y + at.second.h - at.main.y,
            ..at.main
        };
        whole.split_down(0.4, 4.0)
    };
    let ink = c.text_ink(0.96);
    c.block(m.name, name, (MAIN * 0.8, SMALL), at.align, ink);
    let place = c.time.sun_place();
    let ink = c.soft_ink(1.0);
    let Some(sun) = lumap_core::sun::sun_times_unix(place, c.time.unix, c.time.utc_offset) else {
        c.block("No sunrise today", rest, (SECOND, LEAST), at.align, ink);
        return;
    };
    let (times, path) = rest.split_down(0.58, 4.0);
    let words = format!(
        "Sunrise {}\nSunset {}",
        lumap_core::sun::format_hour(sun.sunrise),
        lumap_core::sun::format_hour(sun.sunset)
    );
    c.block(&words, times, (SECOND, LEAST), at.align, ink);
    if !c.look.fine {
        return;
    }
    // The sun's path from sunrise (left) to sunset (right), and where it is now.
    let r = (path.h - 6.0).min(path.w * 0.36);
    let across = if at.align > 0.0 { 0.5 } else { 0.0 };
    let px = path.x + r * 1.3 + (path.w - r * 2.6) * across;
    let horizon = path.y + path.h - 2.0;
    let (thin, line, arc) = (c.stroke(1.6), c.soft_ink(0.5), c.soft_ink(0.35));
    c.canvas
        .line((px - r * 1.3, horizon), (px + r * 1.3, horizon), thin, line);
    c.canvas.arc(px, horizon, r, thin, PI, PI, arc);
    let hour = (c.time.unix + i64::from(c.time.utc_offset)).rem_euclid(86_400) as f64 / 3600.0;
    let day = sun.daylight_hours().max(0.1);
    let into = (hour - sun.sunrise).rem_euclid(24.0);
    if into <= day {
        let a = PI + PI * (into / day) as f32;
        let sun_ink = Ink::new([0.98, 0.76, 0.36], 0.9).glow(0.4, 6.0);
        let size = c.stroke(5.0);
        c.canvas
            .disc(px + r * a.cos(), horizon + r * a.sin(), size, sun_ink);
    }
}

/// The photos of a folder, each fitted whole inside the body, fading slowly one into the next.
pub(crate) fn photos(c: &mut Ctx<'_, '_>) {
    let paths = files::photo_paths(&c.cfg.path);
    if paths.is_empty() {
        quiet::picture(c);
        return;
    }
    let body = c.body();
    let hold = f64::from(c.cfg.photo_seconds.max(2.0));
    let t = c.time.elapsed.max(0.0);
    let n = paths.len();
    let turn = (t / hold).floor();
    let i = turn as usize % n;
    let into = t - turn * hold;
    let fade = if n > 1 && into > hold - FADE {
        c.moving_until((turn + 1.0) * hold);
        ((into - (hold - FADE)) / FADE) as f32
    } else {
        if n > 1 {
            c.wake_at((turn + 1.0) * hold - FADE);
        }
        0.0
    };
    for (k, gain) in [(i, 1.0 - fade), ((i + 1) % n, fade)] {
        if gain <= 0.0 {
            continue;
        }
        let Some(photo) = files::photo(&paths[k]) else {
            continue;
        };
        let aspect = photo.0.max(1) as f32 / photo.1.max(1) as f32;
        let half = if aspect > body.w / body.h {
            (body.w * 0.5, body.w * 0.5 / aspect)
        } else {
            (body.h * 0.5 * aspect, body.h * 0.5)
        };
        c.canvas
            .photo(body.at(0.5, 0.5), half, 8.0, &photo, 0.82 * gain);
    }
}
