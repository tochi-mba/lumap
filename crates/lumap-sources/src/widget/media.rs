//! Drawing the Audio scope (vinyl platter, radial spectrum, oscilloscope ribbon, VU meters)
//! and the Kinetic lyrics.
//!
//! While lumap's own mixer plays the music, the radial spectrum and the oscilloscope draw its
//! sixteen frequency bands (see [`crate::bands`]). Where only a level meter is known (music
//! played outside lumap, a player with no samples) the spectrum is the recent loudness
//! history fanned round a circle and shaped instead: it swells and dances with the song, and
//! rests in a slow idle wave when nothing plays.

use super::ctx::{Ctx, GAP, LEAST, SECOND, SMALL};
use super::layout::{Area, Arrangement};
use super::lyrics::{self, Lyrics};
use super::{files, quiet, TrackInfo};
use crate::bands::{Bands, BANDS};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::Path;

/// Spokes of the radial spectrum.
pub const SPOKES: usize = 36;

/// How loud the music is now for drawing: the pulse's loudness, or a slow idle wave while
/// nothing plays.
fn level(c: &Ctx<'_, '_>) -> f32 {
    let p = c.live.pulse.clamped();
    if p.is_quiet() {
        0.06 + 0.04 * (c.time.elapsed as f32 * 1.3).sin()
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

/// Draws the words beside a platter or spectrum (the track playing, else the widget's text) and
/// says where the picture goes: beside them, or in the middle when there are none.
fn track_words(c: &mut Ctx<'_, '_>) -> Area {
    let live = c.live;
    let (title, artist) = match live.track.as_ref() {
        Some(t) if !t.title.is_empty() => (t.title.clone(), t.artist.clone()),
        _ => (c.cfg.text.trim().to_string(), String::new()),
    };
    if title.is_empty() || c.font.is_none() {
        return c.body().square();
    }
    let at = c.parts();
    let ink = c.text_ink(0.96);
    let main = if artist.is_empty() && c.arrangement() != Arrangement::Strip {
        Area {
            h: at.second.y + at.second.h - at.main.y,
            ..at.main
        }
    } else {
        at.main
    };
    c.words("title", &title, main, (64.0, LEAST), at.align, ink);
    if !artist.is_empty() {
        let ink = c.soft_ink(1.0);
        c.words("artist", &artist, at.second, (SECOND, LEAST), at.align, ink);
    }
    at.graphic
}

/// A record turning at 33 1/3 while music plays, its label lit by the beat, and the tonearm
/// across it as far in as the track has played.
pub(crate) fn vinyl(c: &mut Ctx<'_, '_>) {
    let place = track_words(c);
    let (gx, gy) = place.at(0.5, 0.5);
    let r = place.w * 0.46;
    let s = c.look.stroke;
    let live = c.live;
    let p = live.pulse.clamped();
    let playing = live.track.as_ref().is_some_and(|t| t.playing) || p.env > 0.02;
    let turn = if playing {
        (c.time.elapsed * 33.333 / 60.0 * std::f64::consts::TAU).rem_euclid(std::f64::consts::TAU)
            as f32
    } else {
        0.0
    };
    c.canvas.ring(gx, gy, r, 1.5 * s, c.soft_ink(0.45));
    if c.look.fine {
        for k in 0..7 {
            let rr = r * (0.44 + 0.075 * k as f32);
            c.canvas
                .ring(gx, gy, rr, 0.8 * s, c.soft_ink(0.1 + 0.02 * k as f32));
        }
    }
    for a in [turn, turn + PI] {
        c.canvas
            .arc(gx, gy, r * 0.8, 1.2 * s, a, 0.5, c.soft_ink(0.35));
    }
    let label = c.accent_ink(0.5 + 0.35 * p.beat_hit).glow(0.25, 5.0);
    c.canvas.disc(gx, gy, r * 0.32, label);
    c.canvas.line(
        (gx + r * 0.1 * turn.cos(), gy + r * 0.1 * turn.sin()),
        (gx + r * 0.28 * turn.cos(), gy + r * 0.28 * turn.sin()),
        1.5 * s,
        c.text_ink(0.8),
    );
    c.canvas.ring(gx, gy, r * 0.04 + 1.0, s, c.text_ink(0.6));
    // Tonearm: from a pivot at the top right to the groove the track has reached.
    let through = live
        .track
        .as_ref()
        .and_then(|t| Some((t.now_position()? / t.length.filter(|l| *l > 0.0)?) as f32))
        .unwrap_or(0.3)
        .clamp(0.0, 1.0);
    let groove = r * (0.95 - 0.45 * through);
    let needle = (
        gx + groove * (-0.35f32).cos(),
        gy + groove * (-0.35f32).sin(),
    );
    let pivot = (gx + r * 0.95, gy - r * 0.95);
    let elbow = (pivot.0 - r * 0.05, needle.1 - r * 0.35);
    let arm = c.text_ink(0.75);
    c.canvas.disc(pivot.0, pivot.1, 3.5 * s, c.soft_ink(0.7));
    c.canvas.line(pivot, elbow, 2.2 * s, arm);
    c.canvas.line(elbow, needle, 2.2 * s, arm);
    c.canvas
        .disc(needle.0, needle.1, 2.4 * s, c.accent_ink(0.9));
}

/// Thirty-six spokes round a ring, long with the loud moments of the last second and a half.
pub(crate) fn radial(c: &mut Ctx<'_, '_>) {
    let place = track_words(c);
    let ((gx, gy), side) = (place.at(0.5, 0.5), place.w);
    let s = c.look.stroke;
    let hit = c.live.pulse.clamped().beat_hit;
    let r0 = side * 0.17;
    let reach = side * 0.29;
    let t = c.time.elapsed as f32;
    c.canvas.ring(
        gx,
        gy,
        r0,
        1.6 * s,
        c.accent_ink(0.3 + 0.6 * hit).glow(0.3, 6.0),
    );
    for i in 0..SPOKES {
        // Mirrored, so the shape is calm left to right.
        let k = i.min(SPOKES - i);
        // With bands: the lowest at the top, the highest at the bottom.
        let v = if let Some(bands) = &c.live.bands {
            let x = k as f32 / (SPOKES / 2) as f32;
            (0.85 * band_at(bands, x) + 0.1 * level(c) + 0.12 * hit).clamp(0.03, 1.0)
        } else {
            let shape = 0.6 + 0.4 * ((k as f32 * 2.399 + t * 1.7).sin() * 0.5 + 0.5);
            ((0.6 * past(c, k) + 0.4 * level(c)) * shape + 0.12 * hit).clamp(0.03, 1.0)
        };
        let a = i as f32 / SPOKES as f32 * TAU - FRAC_PI_2;
        let (ca, sa) = (a.cos(), a.sin());
        let from = (gx + ca * (r0 + 3.0), gy + sa * (r0 + 3.0));
        let to = (
            gx + ca * (r0 + 3.0 + reach * v),
            gy + sa * (r0 + 3.0 + reach * v),
        );
        let ink = c.accent_ink(0.45 + 0.5 * v).glow(0.3, 4.0);
        c.canvas.line(from, to, (side * 0.016).max(1.5) * s, ink);
    }
}

/// A Lissajous figure three against two, its size the loudness, trailing two fainter copies;
/// while the bands are known, a trace across made of them instead.
pub(crate) fn oscilloscope(c: &mut Ctx<'_, '_>) {
    const STEPS: usize = 160;
    if let Some(bands) = c.live.bands {
        band_trace(c, &bands);
        return;
    }
    let (cx, cy) = (
        (c.b.body[0] + c.b.body[2]) * 0.5,
        (c.b.body[1] + c.b.body[3]) * 0.5,
    );
    let size = 0.25 + 0.75 * level(c).clamp(0.0, 1.0);
    let (ax, ay) = (
        (c.b.body[2] - c.b.body[0]) * 0.46 * size,
        (c.b.body[3] - c.b.body[1]) * 0.44 * size,
    );
    let bass = c.live.pulse.clamped().bass;
    let s = c.look.stroke;
    let t = c.time.elapsed as f32;
    for (lag, alpha) in [(0.16, 0.22), (0.08, 0.42), (0.0, 0.9)] {
        let phase = (t - lag) * 0.6 + bass * 1.5;
        let ink = c.accent_ink(alpha).glow(0.25, 4.0);
        let point = |k: usize| {
            let u = k as f32 / STEPS as f32 * TAU;
            (cx + ax * (3.0 * u + phase).sin(), cy + ay * (2.0 * u).sin())
        };
        let mut prev = point(0);
        for k in 1..=STEPS {
            let next = point(k);
            c.canvas.line(prev, next, 2.6 * s, ink);
            prev = next;
        }
    }
}

/// A trace across the scope made of the bands, each a wave of its own pitch (the lowest one
/// cycle across, the highest sixteen) as loud as its band, so a bass line rolls and a hi-hat
/// shivers; its height the loudness, trailing two fainter copies.
fn band_trace(c: &mut Ctx<'_, '_>, bands: &Bands) {
    const STEPS: usize = 240;
    let inset = (c.b.body[2] - c.b.body[0]) * 0.04;
    let (x0, x1) = (c.b.body[0] + inset, c.b.body[2] - inset);
    let cy = (c.b.body[1] + c.b.body[3]) * 0.5;
    let size = 0.25 + 0.75 * level(c).clamp(0.0, 1.0);
    let ay = (c.b.body[3] - c.b.body[1]) * 0.44 * size;
    // Each band's share, so the waves together never pass the height.
    let total = bands.iter().sum::<f32>().max(1e-3);
    let s = c.look.stroke;
    let t = c.time.elapsed as f32;
    for (lag, alpha) in [(0.16, 0.22), (0.08, 0.42), (0.0, 0.9)] {
        let ink = c.accent_ink(alpha).glow(0.25, 4.0);
        let point = |k: usize| {
            let u = k as f32 / STEPS as f32;
            let wave: f32 = bands
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let n = i as f32 + 1.0;
                    b / total * (TAU * n * u + (t - lag) * (1.5 + 0.4 * n)).sin()
                })
                .sum();
            // Tapered at the ends, so the trace starts and ends on the middle line.
            let taper = (PI * u).sin();
            (x0 + (x1 - x0) * u, cy + ay * wave * taper)
        };
        let mut prev = point(0);
        for k in 1..=STEPS {
            let next = point(k);
            c.canvas.line(prev, next, 2.6 * s, ink);
            prev = next;
        }
    }
}

/// Two meters, left and right, needles swinging with the music and a dot held at the peak.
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
    c.canvas
        .arc(px, py, r, 2.4 * s, from, sweep * 0.75, c.soft_ink(0.5));
    c.canvas.arc(
        px,
        py,
        r,
        5.0 * s,
        from + sweep * 0.75,
        sweep * 0.25,
        c.accent_ink(0.85),
    );
    for k in 0..=10 {
        let a = from + sweep * k as f32 / 10.0;
        let (ca, sa) = (a.cos(), a.sin());
        let inner = if k % 5 == 0 { 0.84 } else { 0.9 };
        c.canvas.line(
            (px + ca * r * inner, py + sa * r * inner),
            (px + ca * r * 0.96, py + sa * r * 0.96),
            1.6 * s,
            c.soft_ink(0.6),
        );
    }
    let a = from + sweep * live.vu[i].clamp(0.0, 1.0);
    let tip = (px + a.cos() * r * 0.95, py + a.sin() * r * 0.95);
    c.canvas
        .line((px, py), tip, 3.2 * s, c.text_ink(0.92).glow(0.25, 5.0));
    let held = from + sweep * live.peak_hold[i].clamp(0.0, 1.0);
    c.canvas.disc(
        px + held.cos() * r * 1.05,
        py + held.sin() * r * 1.05,
        3.4 * s,
        c.accent_ink(0.9),
    );
    c.canvas.disc(px, py, 5.0 * s, c.soft_ink(0.8));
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

/// The line being sung, large, the one before it giving way as it starts; a line filling under
/// it; the next line small below.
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
    let (line, ink) = match (m.line.is_empty(), name) {
        (false, _) => (m.line.to_string(), c.text_ink(0.96)),
        (true, Some(name)) => (name, c.soft_ink(0.8)),
        (true, None) => {
            if words.length() <= 0.0 {
                quiet::picture(c);
            }
            return;
        }
    };
    let align = if c.arrangement() == Arrangement::Normal {
        0.0
    } else {
        0.5
    };
    let (top, under) = c.body().split_down(0.76, 4.0);
    c.words("line", &line, top, (100.0, LEAST), align, ink);
    let s = c.look.stroke;
    let (x, y) = (under.x, under.y + 2.0);
    if c.look.fine {
        c.canvas
            .line((x, y), (x + under.w, y), 1.4 * s, c.soft_ink(0.2));
    }
    if !m.line.is_empty() {
        let end = (x + under.w * m.progress).max(x + 1.0);
        c.canvas
            .line((x, y), (end, y), 3.4 * s, c.accent_ink(0.85).glow(0.3, 5.0));
    }
    if let Some(next) = m.next.filter(|n| !n.is_empty()) {
        let ink = c.soft_ink(0.9);
        let (x, y) = under.at(align, 0.6);
        c.line(next, (x, y), SMALL * 1.15, under.w, align, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, position: Option<f64>) -> TrackInfo {
        TrackInfo {
            title: title.into(),
            artist: String::new(),
            position,
            length: Some(200.0),
            playing: true,
            sampled: None,
        }
    }

    #[test]
    fn the_spectrum_is_read_between_bands() {
        let mut bands = [0.0; BANDS];
        bands[0] = 1.0;
        bands[BANDS - 1] = 0.5;
        assert!((band_at(&bands, 0.0) - 1.0).abs() < 1e-6);
        assert!((band_at(&bands, 1.0) - 0.5).abs() < 1e-6);
        assert!((band_at(&bands, 0.5 / 15.0) - 0.5).abs() < 1e-5);
        assert!(band_at(&bands, 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_scope_draws_the_bands_inside_its_margins_and_under_its_peak() {
        use crate::widget::{render_widget_frame_live, widget_size, WidgetLive, WidgetTime};
        use lumap_core::project::{WidgetConfig, WidgetKind};
        let time = WidgetTime::sample();
        let font = crate::banner::font();
        let plain = WidgetLive::sample();
        let mut low = [0.0; BANDS];
        low[..4].copy_from_slice(&[0.9, 0.8, 0.6, 0.3]);
        let mut high = [0.0; BANDS];
        high[11..].copy_from_slice(&[0.3, 0.6, 0.9, 0.7, 0.4]);
        for mode in ["radial", "oscilloscope"] {
            let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
            cfg.mode = mode.to_string();
            cfg.peak = 0.4;
            let (w, h) = widget_size(&cfg);
            let draw = |bands: Option<Bands>| {
                let live = WidgetLive {
                    bands,
                    ..plain.clone()
                };
                render_widget_frame_live(&cfg, w, h, &time, None, font.as_ref(), &live)
            };
            let (none, lows, highs) = (draw(None), draw(Some(low)), draw(Some(high)));
            assert_ne!(none.rgba, lows.rgba, "{mode}: the bands are drawn");
            assert_ne!(lows.rgba, highs.rgba, "{mode}: low and high music differ");
            for f in [&lows, &highs] {
                let brightest = f.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
                assert!(brightest <= 90, "{mode} lit to {brightest}");
                assert!(f.rgba.chunks_exact(4).filter(|p| p[3] > 0).count() > 50);
                for y in 0..h {
                    for x in 0..w {
                        if x < 4 || x >= w - 4 || y < 4 || y >= h - 4 {
                            let a = f.rgba[((y * w + x) * 4 + 3) as usize];
                            assert!(a < 8, "{mode} lit ({x}, {y}): {a}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn lyrics_follow_their_track_and_else_go_round_by_themselves() {
        let named = lyrics::parse_lrc("[ti:Glass Rooms]\n[00:01]One\n[00:05]Two");
        let ours = track("Glass Rooms", Some(42.0));
        assert!((lyric_clock(&named, Some(&ours), 3.0) - 42.0).abs() < 1e-9);
        // Another song plays: the words keep their own time, round and round (9 s long).
        let other = track("Something Else", Some(42.0));
        assert!((lyric_clock(&named, Some(&other), 12.0) - 3.0).abs() < 1e-9);
        // Unnamed words go with whatever plays.
        let plain = lyrics::parse_lrc("[00:01]One");
        assert!((lyric_clock(&plain, Some(&other), 3.0) - 42.0).abs() < 1e-9);
        assert!((lyric_clock(&plain, Some(&track("x", None)), 3.0) - 3.0).abs() < 1e-9);
        assert!(lyric_clock(&Lyrics::default(), None, 5.0).abs() < 1e-9);
        assert_eq!(lyric_file("", None), None);
        assert_eq!(lyric_file("no/such/song.lrc", None), None);
        // A share is not even looked at: finding that nothing answers would take seconds.
        let asked = std::time::Instant::now();
        assert_eq!(lyric_file(r"\\host.example.invalid\share", None), None);
        assert!(asked.elapsed() < std::time::Duration::from_millis(500));
    }
}
