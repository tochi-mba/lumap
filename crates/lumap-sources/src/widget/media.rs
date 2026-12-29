//! Drawing the Audio scope (vinyl platter, radial spectrum, oscilloscope ribbon, VU meters)
//! and the Kinetic lyrics.
//!
//! While lumap's own mixer or live system audio drives the music, the radial spectrum and the
//! oscilloscope draw its sixteen frequency bands (see [`crate::bands`]), coloured by pitch and
//! loudness with thick strokes readable from across a room. When only a level meter is known
//! (music played outside lumap with no samples), the spectrum fans the recent loudness history
//! round a circle and the oscilloscope traces a multi-hue Lissajous curve. When nothing plays,
//! the record stands still and reads "Nothing playing", and the scopes rest as a flat line.

use super::ctx::{Ctx, GAP, LEAST, SECOND, SMALL};
use super::layout::{self, Area, Arrangement};
use super::lyrics::{self, Lyrics};
use super::motion::ease_out;
use super::{files, quiet, TrackInfo};
use crate::bands::{Bands, BANDS};
use crate::status::canvas::{Ink, Rgb};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::Path;

/// Spokes of the radial spectrum.
pub const SPOKES: usize = 36;
/// Minimum scope line thickness in scene units (`4.2 * 1080 / 288 = 15.75 px` at 1080p).
pub const SCOPE_MIN_STROKE_UNITS: f32 = 4.2;

/// Shown on the record player when no song plays and no custom text is set.
const NOTHING_PLAYING: &str = "Nothing playing";
/// Pause before and after a long title scrolls across the record player.
const SCROLL_PAUSE_S: f64 = 1.6;
/// Characters per second when a long title scrolls.
const SCROLL_CHARS_PER_S: f64 = 3.0;
/// Maximum channel value for scope bars so none render full white.
const MAX_BAR_CHANNEL: f32 = 0.88;
/// Maximum HSL lightness for scope bars to preserve rich hue and prevent glare.
const MAX_BAR_LIGHTNESS: f32 = 0.58;
/// Duration of the kinetic lyric vertical travel transition in seconds.
const LYRIC_TRAVEL_S: f64 = 0.45;

/// True when neither the beat pulse nor any band reports audible music.
fn is_music_quiet(c: &Ctx<'_, '_>) -> bool {
    let p = c.live.pulse.clamped();
    let bands_quiet = c
        .live
        .bands
        .is_none_or(|bands| bands.iter().all(|b| *b < 0.02));
    p.is_quiet() && bands_quiet
}

/// Gentle, flash-safe beat hit curve so rapid tempos never cause harsh full-widget flashes.
fn calm_hit(c: &Ctx<'_, '_>) -> f32 {
    c.live.pulse.clamped().beat_hit.sqrt().clamp(0.0, 1.0)
}

/// How loud the music is now for drawing: the pulse's loudness, or a quiet resting baseline.
fn level(c: &Ctx<'_, '_>) -> f32 {
    let p = c.live.pulse.clamped();
    if p.is_quiet() {
        c.live
            .bands
            .map_or(0.0, |b| b.iter().copied().fold(0.0_f32, f32::max))
    } else {
        p.env.max(p.bass * 0.8)
    }
}

/// The loudness `i` frames ago (0 now), or the level when the history is short.
fn past(c: &Ctx<'_, '_>, i: usize) -> f32 {
    c.live.levels.get(i).copied().unwrap_or_else(|| level(c))
}

/// The spectrum at `x` across it (0 the lowest band, 1 the highest), between bands.
fn band_at(bands: &Bands, x: f32) -> f32 {
    let at = x.clamp(0.0, 1.0) * (BANDS - 1) as f32;
    let i = (at.floor() as usize).min(BANDS - 2);
    let f = at - i as f32;
    bands[i] * (1.0 - f) + bands[i + 1] * f
}

/// Converts linear-ish RGB `[0..=1]` to HSL `(hue_turns, sat, light)`.
fn rgb_to_hsl(rgb: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d <= 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() <= 1e-5 {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() <= 1e-5 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, l)
}

/// Converts HSL `(hue_turns, sat, light)` back to RGB `[0..=1]`.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgb {
    let h = h.rem_euclid(1.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 1e-5 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let chan = |offset: f32| {
        let t = (h + offset).rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [chan(1.0 / 3.0), chan(0.0), chan(-1.0 / 3.0)]
}

/// Rotates the widget accent hue by `pitch` (`0.0` low bass to `1.0` high treble) and shapes
/// brightness by `loud`, strictly capping channels below full white.
fn pitch_color(accent: Rgb, pitch: f32, loud: f32) -> Rgb {
    let (base_h, base_s, _) = rgb_to_hsl(accent);
    // Give near-neutral accents a warm amber starting hue so pitch variation stays colourful.
    let anchor_h = if base_s < 0.25 { 0.08 } else { base_h };
    let h = (anchor_h + (pitch.clamp(0.0, 1.0) - 0.35) * 0.55).rem_euclid(1.0);
    let s = (0.72 + 0.18 * loud.clamp(0.0, 1.0)).clamp(0.70, 0.92);
    let l = (0.40 + 0.18 * loud.clamp(0.0, 1.0)).clamp(0.38, MAX_BAR_LIGHTNESS);
    let rgb = hsl_to_rgb(h, s, l);
    [
        rgb[0].min(MAX_BAR_CHANNEL),
        rgb[1].min(MAX_BAR_CHANNEL),
        rgb[2].min(MAX_BAR_CHANNEL),
    ]
}

/// Ink tinted by `pitch` (`0.0..=1.0`) and `loud` (`0.0..=1.0`), never full white.
fn pitch_ink(c: &Ctx<'_, '_>, pitch: f32, loud: f32, alpha: f32) -> Ink {
    Ink::new(
        pitch_color(c.look.accent, pitch, loud),
        alpha.clamp(0.0, 0.86),
    )
}

/// Draws a thick, calm flat horizontal line across `area` when nothing plays.
fn flat_line(c: &mut Ctx<'_, '_>, area: Area) {
    let ((x0, cy), (x1, _)) = (area.at(0.06, 0.5), area.at(0.94, 0.5));
    let w = c.stroke(SCOPE_MIN_STROKE_UNITS);
    let ink = pitch_ink(c, 0.35, 0.25, 0.62);
    c.canvas.line((x0, cy), (x1, cy), w, ink);
    let cap = pitch_ink(c, 0.35, 0.35, 0.72);
    c.canvas.disc(x0, cy, w * 0.75, cap);
    c.canvas.disc(x1, cy, w * 0.75, cap);
}

/// Fits `text` onto one line of width `max_w`; if it still overflows at `min_size`, trims with
/// `...` and scrolls slowly across `text` as `elapsed` advances.
fn scroll_line(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    max_w: f32,
    size: f32,
    min_size: f32,
    elapsed: f64,
) -> (f32, String) {
    let fitted = layout::fit_size(measure, text, max_w, size, min_size);
    if measure(text, fitted) <= max_w + 0.5 {
        return (fitted, text.to_string());
    }
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len();
    // Find the furthest starting character whose remaining tail still fills `max_w`.
    let mut max_start = 0;
    for s in 1..total {
        let tail: String = chars[s..].iter().collect();
        if measure(&format!("...{tail}"), fitted) <= max_w {
            max_start = s.saturating_sub(1);
            break;
        }
        max_start = s;
    }
    let start = if max_start == 0 {
        0
    } else {
        let pan = max_start as f64 / SCROLL_CHARS_PER_S;
        let cycle = 2.0 * SCROLL_PAUSE_S + pan;
        let t = elapsed.max(0.0).rem_euclid(cycle);
        if t <= SCROLL_PAUSE_S {
            0
        } else if t >= SCROLL_PAUSE_S + pan {
            max_start
        } else {
            ((t - SCROLL_PAUSE_S) * SCROLL_CHARS_PER_S).floor() as usize
        }
    };
    let prefix = if start > 0 { "..." } else { "" };
    let mut best = if start > 0 {
        "...".to_string()
    } else {
        String::new()
    };
    for end in (start + 1)..=total {
        let slice: String = chars[start..end].iter().collect();
        let suffix = if end < total { "..." } else { "" };
        let candidate = format!("{prefix}{slice}{suffix}");
        if measure(&candidate, fitted) <= max_w {
            best = candidate;
        } else {
            break;
        }
    }
    if best.is_empty() || best == "..." {
        return layout::fit_line(measure, text, max_w, fitted, min_size);
    }
    (fitted, best)
}

/// Draws the words beside a platter or spectrum (the track playing, else the widget's text,
/// else `"Nothing playing"` when `show_nothing` is true) and returns where the graphic goes.
fn track_words(c: &mut Ctx<'_, '_>, show_nothing: bool) -> Area {
    let live = c.live;
    let (title, artist, idle) = match live.track.as_ref() {
        Some(t) if !t.title.trim().is_empty() => (t.title.clone(), t.artist.clone(), false),
        _ if !c.cfg.text.trim().is_empty() => (c.cfg.text.trim().to_string(), String::new(), false),
        _ if show_nothing => (NOTHING_PLAYING.to_string(), String::new(), true),
        _ => return c.body().square(),
    };
    if c.font.is_none() {
        return c.body().square();
    }
    let at = c.parts();
    let ink = if idle {
        c.soft_ink(0.86)
    } else {
        c.text_ink(0.96)
    };
    let main = if artist.is_empty() && c.arrangement() != Arrangement::Strip {
        Area {
            h: at.second.y + at.second.h - at.main.y,
            ..at.main
        }
    } else {
        at.main
    };
    let scrolled = c.font.and_then(|font| {
        let measure = layout::measure_with(font, 0.02);
        (measure(&title, LEAST) > main.w + 0.5)
            .then(|| scroll_line(&measure, &title, main.w, 64.0, LEAST, c.time.elapsed))
    });
    if let Some((size, shown)) = scrolled {
        let (x, y) = main.at(at.align, 0.5);
        c.canvas.text(&shown, (x, y), size, at.align, 0.02, ink);
    } else {
        c.words("title", &title, main, (64.0, LEAST), at.align, ink);
    }
    if !artist.is_empty() {
        let ink = c.soft_ink(1.0);
        c.words("artist", &artist, at.second, (SECOND, LEAST), at.align, ink);
    }
    at.graphic
}

/// A record turning at 33 1/3 while music plays (standing still and reading `"Nothing playing"`
/// when idle), its label gently lit by the beat, and the tonearm tracking playback progress.
pub(crate) fn vinyl(c: &mut Ctx<'_, '_>) {
    let place = track_words(c, true);
    let (gx, gy) = place.at(0.5, 0.5);
    let r = place.w * 0.46;
    let s = c.look.stroke;
    let live = c.live;
    let p = live.pulse.clamped();
    let playing = live.track.as_ref().is_some_and(|t| t.playing) || !p.is_quiet();
    let turn = if playing {
        (c.time.elapsed * 33.333 / 60.0 * std::f64::consts::TAU).rem_euclid(std::f64::consts::TAU)
            as f32
    } else {
        0.0
    };
    let hit = if playing { calm_hit(c) } else { 0.0 };
    c.canvas.ring(gx, gy, r, 2.4 * s, c.soft_ink(0.58));
    if c.look.fine {
        for k in 0..6 {
            let rr = r * (0.45 + 0.085 * k as f32);
            c.canvas
                .ring(gx, gy, rr, 1.0 * s, c.soft_ink(0.12 + 0.02 * k as f32));
        }
    }
    for a in [turn, turn + PI] {
        c.canvas
            .arc(gx, gy, r * 0.8, 2.0 * s, a, 0.52, c.soft_ink(0.42));
    }
    let label_alpha = if playing { 0.54 + 0.12 * hit } else { 0.42 };
    let label = pitch_ink(c, 0.25 + 0.15 * hit, p.env, label_alpha).glow(0.18, 4.0);
    c.canvas.disc(gx, gy, r * 0.34, label);
    c.canvas.ring(gx, gy, r * 0.34, 1.6 * s, c.text_ink(0.55));
    c.canvas.line(
        (gx + r * 0.10 * turn.cos(), gy + r * 0.10 * turn.sin()),
        (gx + r * 0.28 * turn.cos(), gy + r * 0.28 * turn.sin()),
        2.4 * s,
        c.text_ink(0.84),
    );
    c.canvas
        .ring(gx, gy, r * 0.045 + 1.0, 1.4 * s, c.text_ink(0.7));
    // Tonearm: parked outside the edge when idle, else tracking the track's groove.
    let through = if playing {
        live.track
            .as_ref()
            .and_then(|t| Some((t.now_position()? / t.length.filter(|l| *l > 0.0)?) as f32))
            .unwrap_or(0.3)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let groove = r * (if playing { 0.94 - 0.44 * through } else { 1.0 });
    let needle = (
        gx + groove * (-0.35_f32).cos(),
        gy + groove * (-0.35_f32).sin(),
    );
    let pivot = (gx + r * 0.95, gy - r * 0.95);
    let elbow = (pivot.0 - r * 0.05, needle.1 - r * 0.35);
    let arm = c.text_ink(0.80);
    c.canvas.disc(pivot.0, pivot.1, 4.2 * s, c.soft_ink(0.75));
    c.canvas.line(pivot, elbow, 2.8 * s, arm);
    c.canvas.line(elbow, needle, 2.8 * s, arm);
    let needle_ink = pitch_ink(c, 0.08, 0.7, 0.85);
    c.canvas.disc(needle.0, needle.1, 3.0 * s, needle_ink);
}

/// Thirty-six thick, pitch-coloured spokes round a ring; rests as a flat line when quiet.
pub(crate) fn radial(c: &mut Ctx<'_, '_>) {
    let has_words = c
        .live
        .track
        .as_ref()
        .is_some_and(|t| !t.title.trim().is_empty())
        || !c.cfg.text.trim().is_empty();
    let place = track_words(c, false);
    if is_music_quiet(c) {
        let area = if has_words { place } else { c.body() };
        flat_line(c, area);
        return;
    }
    let ((gx, gy), side) = (place.at(0.5, 0.5), place.w);
    let s = c.look.stroke;
    let hit = calm_hit(c);
    let r0 = side * 0.17;
    let reach = side * 0.29;
    let t = c.time.elapsed as f32;
    let ring_ink = pitch_ink(c, 0.2, level(c), 0.50 + 0.14 * hit).glow(0.20, 4.0);
    c.canvas.ring(gx, gy, r0, 2.8 * s, ring_ink);
    let bar_w = (side * 0.028).max(SCOPE_MIN_STROKE_UNITS) * s;
    for i in 0..SPOKES {
        // Mirrored, so the shape is calm left to right.
        let k = i.min(SPOKES - i);
        let pitch = k as f32 / (SPOKES / 2) as f32;
        let v = if let Some(bands) = &c.live.bands {
            (0.85 * band_at(bands, pitch) + 0.10 * level(c) + 0.08 * hit).clamp(0.05, 1.0)
        } else {
            let shape = 0.6 + 0.4 * ((k as f32 * 2.399 + t * 1.7).sin() * 0.5 + 0.5);
            ((0.6 * past(c, k) + 0.4 * level(c)) * shape + 0.08 * hit).clamp(0.05, 1.0)
        };
        let a = i as f32 / SPOKES as f32 * TAU - FRAC_PI_2;
        let (ca, sa) = (a.cos(), a.sin());
        let inner = r0 + 4.0;
        let outer = inner + reach * v;
        let ink = pitch_ink(c, pitch, v, 0.58 + 0.24 * v).glow(0.18, 3.0);
        c.canvas.line(
            (gx + ca * inner, gy + sa * inner),
            (gx + ca * outer, gy + sa * outer),
            bar_w,
            ink,
        );
    }
}

/// A thick, multi-hue Lissajous figure or sixteen-band wave ribbon; rests as a flat line when
/// nothing plays.
pub(crate) fn oscilloscope(c: &mut Ctx<'_, '_>) {
    if is_music_quiet(c) {
        flat_line(c, c.body());
        return;
    }
    if let Some(bands) = c.live.bands {
        band_trace(c, &bands);
        return;
    }
    let body = c.body();
    let (cx, cy) = body.at(0.5, 0.5);
    let lv = level(c).clamp(0.0, 1.0);
    let size = 0.30 + 0.70 * lv;
    let (ax, ay) = (body.w * 0.44 * size, body.h * 0.42 * size);
    let bass = c.live.pulse.clamped().bass;
    let s = c.look.stroke;
    let t = c.time.elapsed as f32;
    for (steps, lag, width, alpha, glow) in [
        (64_usize, 0.11_f32, 2.8_f32, 0.28_f32, false),
        (96, 0.0, 4.6, 0.78, true),
    ] {
        let phase = (t - lag) * 0.6 + bass * 1.4;
        let point = |k: usize| {
            let u = k as f32 / steps as f32 * TAU;
            (cx + ax * (3.0 * u + phase).sin(), cy + ay * (2.0 * u).sin())
        };
        let mut prev = point(0);
        for k in 1..=steps {
            let next = point(k);
            let u = k as f32 / steps as f32;
            let mut ink = pitch_ink(c, u, lv, alpha);
            if glow {
                ink = ink.glow(0.16, 3.0);
            }
            c.canvas.line(prev, next, width * s, ink);
            prev = next;
        }
    }
}

/// A thick trace across the scope made of the bands, each a wave of its own pitch coloured by
/// horizontal frequency position and loudness, trailing one faint copy.
fn band_trace(c: &mut Ctx<'_, '_>, bands: &Bands) {
    let body = c.body();
    let ((x0, cy), (x1, _)) = (body.at(0.04, 0.5), body.at(0.96, 0.5));
    let lv = level(c).clamp(0.0, 1.0);
    let size = 0.30 + 0.70 * lv;
    let ay = body.h * 0.42 * size;
    let total = bands.iter().sum::<f32>().max(1e-3);
    let s = c.look.stroke;
    let t = c.time.elapsed as f32;
    for (steps, lag, width, alpha, glow) in [
        (48_usize, 0.11_f32, 2.8_f32, 0.28_f32, false),
        (72, 0.0, 5.0, 0.80, true),
    ] {
        let point = |k: usize| {
            let u = k as f32 / steps as f32;
            let wave: f32 = bands
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let n = i as f32 + 1.0;
                    b / total * (TAU * n * u + (t - lag) * (1.5 + 0.4 * n)).sin()
                })
                .sum();
            let taper = (PI * u).sin();
            (x0 + (x1 - x0) * u, cy + ay * wave * taper)
        };
        let mut prev = point(0);
        for k in 1..=steps {
            let next = point(k);
            let u = k as f32 / steps as f32;
            let energy = band_at(bands, u).max(lv * 0.5);
            let mut ink = pitch_ink(c, u, energy, alpha);
            if glow {
                ink = ink.glow(0.16, 3.0);
            }
            c.canvas.line(prev, next, width * s, ink);
            prev = next;
        }
    }
}

/// Two meters, left and right, thick needles swinging with the music and a dot held at the peak.
pub(crate) fn vu(c: &mut Ctx<'_, '_>) {
    let body = c.body();
    let (left, right) = if c.arrangement() == Arrangement::Tall {
        body.split_down(0.5, GAP)
    } else {
        body.split_across(0.5, GAP)
    };
    for (i, (name, area)) in [("L", left), ("R", right)].into_iter().enumerate() {
        meter(c, i, name, area);
    }
}

/// One of the two meters.
fn meter(c: &mut Ctx<'_, '_>, i: usize, name: &str, area: Area) {
    let live = c.live;
    let s = c.look.stroke;
    let from = PI + PI / 6.0;
    let sweep = PI * 2.0 / 3.0;
    let r = (area.w * 0.52).min(area.h * 0.9);
    let px = area.at(0.5, 0.0).0;
    let py = area.y + (area.h + r) * 0.5;
    let low_arc = pitch_ink(c, 0.45, 0.35, 0.58);
    let high_arc = pitch_ink(c, 0.02, 0.80, 0.82);
    c.canvas
        .arc(px, py, r, 4.2 * s, from, sweep * 0.75, low_arc);
    c.canvas.arc(
        px,
        py,
        r,
        6.4 * s,
        from + sweep * 0.75,
        sweep * 0.25,
        high_arc,
    );
    for k in 0..=10 {
        let a = from + sweep * k as f32 / 10.0;
        let (ca, sa) = (a.cos(), a.sin());
        let inner = if k % 5 == 0 { 0.83 } else { 0.90 };
        c.canvas.line(
            (px + ca * r * inner, py + sa * r * inner),
            (px + ca * r * 0.96, py + sa * r * 0.96),
            2.2 * s,
            c.soft_ink(0.66),
        );
    }
    let val = live.vu[i].clamp(0.0, 1.0);
    let a = from + sweep * val;
    let tip = (px + a.cos() * r * 0.95, py + a.sin() * r * 0.95);
    c.canvas
        .line((px, py), tip, 4.4 * s, c.text_ink(0.92).glow(0.18, 4.0));
    let held = from + sweep * live.peak_hold[i].clamp(0.0, 1.0);
    let peak_ink = pitch_ink(c, 0.05, 0.85, 0.86);
    c.canvas.disc(
        px + held.cos() * r * 1.05,
        py + held.sin() * r * 1.05,
        4.2 * s,
        peak_ink,
    );
    c.canvas.disc(px, py, 5.8 * s, c.soft_ink(0.82));
    let ink = c.soft_ink(0.95);
    c.line(name, (px, py - r * 0.36), SECOND, r, 0.5, ink);
}

/// The `.lrc` file to read: the file at `path`, or in a folder the one named most like the
/// track playing (the first when none is).
fn lyric_file(path: &str, track: Option<&TrackInfo>) -> Option<String> {
    let path = path.trim();
    // The show names it, and only to look whether a share is a folder signs in to its machine.
    if path.is_empty() || !crate::local_path::is_local(path) {
        return None;
    }
    if !Path::new(path).is_dir() {
        return files::text_file(path);
    }
    let found = files::listing(path, &["lrc", "txt"]);
    let pick = track
        .and_then(|t| {
            found.iter().find(|p| {
                p.file_stem()
                    .is_some_and(|s| lyrics::matches_track(&s.to_string_lossy(), &t.title))
            })
        })
        .or_else(|| found.first())?;
    files::text_file(&pick.to_string_lossy())
}

/// Where in `words` the wall is: the track's position when the words are the track's, else
/// the widget's own clock going round the words.
#[must_use]
pub fn lyric_clock(words: &Lyrics, track: Option<&TrackInfo>, elapsed: f64) -> f64 {
    if let Some(t) = track {
        let ours = words
            .title
            .as_deref()
            .is_none_or(|name| lyrics::matches_track(name, &t.title));
        if let (true, Some(pos)) = (ours && !t.title.is_empty(), t.now_position()) {
            return pos;
        }
    }
    let length = words.length();
    if length > 0.0 {
        elapsed.rem_euclid(length)
    } else {
        0.0
    }
}

/// Shifts `area` vertically by `dy`, keeping it strictly inside `bounds`.
fn shift_clamped(area: Area, dy: f32, bounds: Area) -> Area {
    let max_y = (bounds.y + bounds.h - area.h).max(bounds.y);
    Area {
        y: (area.y + dy).clamp(bounds.y, max_y),
        ..area
    }
}

/// Draws the traveling progress bar beneath the active lyric line.
fn lyric_bar(c: &mut Ctx<'_, '_>, bar_x: f32, bar_y: f32, bar_w: f32, progress: f32) {
    let s = c.look.stroke;
    let hit = calm_hit(c);
    if c.look.fine {
        c.canvas.line(
            (bar_x, bar_y),
            (bar_x + bar_w, bar_y),
            2.2 * s,
            c.soft_ink(0.24),
        );
    }
    let end = (bar_x + bar_w * progress.clamp(0.0, 1.0)).max(bar_x + 2.0);
    let ink =
        pitch_ink(c, 0.3 + 0.3 * progress, 0.65 + 0.2 * hit, 0.80 + 0.06 * hit).glow(0.20, 4.0);
    c.canvas.line((bar_x, bar_y), (end, bar_y), 4.6 * s, ink);
    c.canvas.disc(end, bar_y, 5.2 * s, ink);
}

/// Kinetic lyrics: the line being sung stands out large and travels upward into place as each
/// new line arrives, while the previous line recedes above and the next line rises below.
#[allow(clippy::too_many_lines)] // Drawing order follows the lyric layers.
pub(crate) fn kinetic(c: &mut Ctx<'_, '_>) {
    let live = c.live;
    let text = lyric_file(&c.cfg.path, live.track.as_ref()).unwrap_or_else(|| c.cfg.text.clone());
    let words = lyrics::parse_lrc(&text);
    let at = lyric_clock(&words, live.track.as_ref(), c.time.elapsed);
    let m = words.at(at);
    let name = words
        .title
        .clone()
        .or_else(|| live.track.as_ref().map(|t| t.title.clone()))
        .filter(|n| !n.is_empty());
    let (active_line, is_title) = match (m.line.is_empty(), name) {
        (false, _) => (m.line.to_string(), false),
        (true, Some(name)) => (name, true),
        (true, None) => {
            if words.length() <= 0.0 {
                quiet::picture(c);
            }
            return;
        }
    };
    let prev = m
        .index
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| words.lines.get(i))
        .map(|(_, w)| w.as_str())
        .filter(|s| !s.is_empty());
    let next = m.next.filter(|n| !n.is_empty());
    let align = if c.arrangement() == Arrangement::Normal {
        0.0
    } else {
        0.5
    };
    let body = c.body();
    let enter = if words.lines.len() > 1 && !is_title {
        ease_out((m.into / LYRIC_TRAVEL_S).clamp(0.0, 1.0) as f32)
    } else {
        1.0
    };
    if c.arrangement() == Arrangement::Strip {
        let (top, under) = body.split_down(0.68, 6.0);
        let travel = (1.0 - enter) * (under.h * 0.45).min(12.0);
        let ink = if is_title {
            c.soft_ink(0.84)
        } else {
            c.text_ink(0.60 + 0.36 * enter)
        };
        c.block(
            &active_line,
            shift_clamped(top, travel, body),
            (104.0, LEAST),
            align,
            ink,
        );
        if !is_title {
            lyric_bar(c, under.x, under.y + 3.0, under.w, m.progress);
        }
        if let Some(next_text) = next {
            let (nx, ny) = under.at(align, 0.70);
            c.line(
                next_text,
                (nx, ny),
                SMALL * 1.15,
                under.w,
                align,
                c.soft_ink(0.62),
            );
        }
        return;
    }
    let (prev_band, rest) = body.split_down(0.22, 4.0);
    let (active_band, next_band) = rest.split_down(0.63, 10.0);
    let travel = (1.0 - enter) * active_band.h * 0.42;
    if let Some(prev_text) = prev {
        let p_area = shift_clamped(prev_band, -enter * prev_band.h * 0.25, body);
        let p_alpha = 0.56 - 0.26 * enter;
        c.block(
            prev_text,
            p_area,
            (SECOND, LEAST),
            align,
            c.soft_ink(p_alpha),
        );
    }
    let active_ink = if is_title {
        c.soft_ink(0.84)
    } else {
        c.text_ink(0.58 + 0.38 * enter)
    };
    let a_area = shift_clamped(active_band, travel, body);
    c.block(&active_line, a_area, (108.0, LEAST), align, active_ink);
    if !is_title {
        lyric_bar(
            c,
            active_band.x,
            active_band.y + active_band.h + 5.0,
            active_band.w,
            m.progress,
        );
    }
    if let Some(next_text) = next {
        let n_area = shift_clamped(next_band, travel * 0.55, body);
        let n_alpha = 0.48 + 0.24 * enter;
        c.block(
            next_text,
            n_area,
            (SECOND, LEAST),
            align,
            c.soft_ink(n_alpha),
        );
    }
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
