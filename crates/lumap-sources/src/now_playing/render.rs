//! Frame renderer for [`lumap_core::project::NowPlaying`] using [`crate::status::canvas`].
//!
//! Where things go comes from [`super::plan`]; every size here is in design pixels, multiplied
//! by the plan's unit, and every line of text is fitted to its box by
//! [`crate::widget::layout`].

use super::plan::{plan, Plan};
use crate::live_input::now_playing::{AlbumArt, MediaReading, Volume};
use crate::status::canvas::{mix, Canvas, Ink, Rgb};
use crate::widget::layout;
use ab_glyph::FontRef;
use lumap_core::project::{NowPlaying, NowPlayingStyle};
use std::f32::consts::TAU;
use std::sync::Arc;

/// Smoothed real-time audio envelope, bar trail, and optional 16-band spectrum driving the
/// visualizer and disc spin.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioMotion {
    /// Current normalized audio peak envelope in `0.0..=1.0`.
    pub env: f32,
    /// Circular/shift peak trail (`levels[0]` is newest, expanding outward from center).
    pub levels: [f32; 18],
    /// Real sixteen-band spectrum (`40 Hz .. 12 kHz`) when live samples are available.
    pub bands: Option<crate::bands::Bands>,
}

#[derive(Clone, Copy)]
struct DrawCtx<'a> {
    look: &'a NowPlaying,
    reading: &'a MediaReading,
    motion: AudioMotion,
    pal: ThemePalette,
    font: Option<&'a FontRef<'a>>,
    t: f64,
    /// Design pixels to real pixels.
    u: f32,
}

#[derive(Clone, Copy)]
struct ThemePalette {
    accent: Rgb,
    secondary: Rgb,
    text: Rgb,
    muted: Rgb,
    frame_dim: Rgb,
    warn: Rgb,
}

fn palette(style: NowPlayingStyle, custom: Option<[f32; 4]>) -> ThemePalette {
    let mut p = match style {
        NowPlayingStyle::Atelier => ThemePalette {
            accent: [1.00, 0.85, 0.56],
            secondary: [0.36, 0.86, 1.00],
            text: [1.00, 0.96, 0.88],
            muted: [0.62, 0.58, 0.50],
            frame_dim: [0.16, 0.14, 0.12],
            warn: [0.95, 0.45, 0.38],
        },
        NowPlayingStyle::Minimal => ThemePalette {
            accent: [0.92, 0.94, 0.98],
            secondary: [0.70, 0.78, 0.90],
            text: [0.98, 0.98, 1.00],
            muted: [0.55, 0.58, 0.64],
            frame_dim: [0.18, 0.20, 0.24],
            warn: [0.95, 0.48, 0.42],
        },
        NowPlayingStyle::Neon => ThemePalette {
            accent: [0.32, 0.92, 1.00],
            secondary: [1.00, 0.34, 0.76],
            text: [0.95, 0.98, 1.00],
            muted: [0.52, 0.66, 0.78],
            frame_dim: [0.12, 0.22, 0.32],
            warn: [1.00, 0.38, 0.35],
        },
        NowPlayingStyle::Retro => ThemePalette {
            accent: [1.00, 0.72, 0.26],
            secondary: [0.94, 0.48, 0.18],
            text: [1.00, 0.86, 0.56],
            muted: [0.65, 0.48, 0.25],
            frame_dim: [0.22, 0.16, 0.08],
            warn: [1.00, 0.36, 0.28],
        },
    };
    if let Some(c) = custom {
        let rgb = [
            c[0].clamp(0.0, 1.0),
            c[1].clamp(0.0, 1.0),
            c[2].clamp(0.0, 1.0),
        ];
        p.accent = rgb;
        p.secondary = mix(rgb, [1.0, 1.0, 1.0], 0.28);
    }
    p
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The album art scaled once to the size it is drawn at. It is kept while the same picture is
/// drawn at the same size: "the same" is the same shared allocation, and holding it here means
/// its address cannot be freed and reused by a different picture.
struct CachedResizedArt {
    src: Arc<AlbumArt>,
    dst_side: u32,
    rgba: Vec<u8>,
}

/// One line fitted to a width, remembered while its text, width and size stay the same.
#[derive(Default)]
struct FitMemo {
    raw: String,
    key: (u32, u32),
    fitted: (f32, String),
}

impl FitMemo {
    fn get(&mut self, font: &FontRef<'_>, text: &str, max_w: f32, size: f32) -> &(f32, String) {
        let key = (max_w.to_bits(), size.to_bits());
        if self.raw != text || self.key != key || self.fitted.1.is_empty() && !text.is_empty() {
            self.raw.clear();
            self.raw.push_str(text);
            self.key = key;
            self.fitted = layout::fit_line(
                &layout::measure_with(font, 0.01),
                text,
                max_w,
                size,
                size * 0.62,
            );
        }
        &self.fitted
    }
}

/// Reusable canvas, text-fit cache, and pre-resized album art cache for the Now Playing source.
pub struct DrawCache {
    pub canvas: Canvas,
    title: FitMemo,
    artist: FitMemo,
    art: Option<CachedResizedArt>,
}

impl Default for DrawCache {
    fn default() -> Self {
        Self {
            canvas: Canvas::new(1, 1),
            title: FitMemo::default(),
            artist: FitMemo::default(),
            art: None,
        }
    }
}

impl DrawCache {
    fn resized_art<'a>(
        &'a mut self,
        art: &'a Arc<AlbumArt>,
        dst_side: u32,
    ) -> (u32, u32, &'a [u8]) {
        let same = self
            .art
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(&c.src, art) && c.dst_side == dst_side);
        if !same {
            let Some(src_img) = image::RgbaImage::from_raw(art.width, art.height, art.rgba.clone())
            else {
                return (art.width, art.height, &art.rgba);
            };
            let scaled = image::imageops::resize(
                &src_img,
                dst_side,
                dst_side,
                image::imageops::FilterType::Triangle,
            );
            self.art = Some(CachedResizedArt {
                src: Arc::clone(art),
                dst_side,
                rgba: scaled.into_raw(),
            });
        }
        match &self.art {
            Some(c) => (c.dst_side, c.dst_side, &c.rgba),
            None => (art.width, art.height, &art.rgba),
        }
    }
}

fn draw_art(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    cache: &mut DrawCache,
    active: bool,
    (art_cx, art_cy, art_size): (f32, f32, f32),
) {
    let u = ctx.u;
    let hw = art_size * 0.5;
    let corner = 8.0 * u;
    let drawn_art = ctx
        .reading
        .track
        .as_ref()
        .and_then(|tr| tr.art.as_ref())
        .filter(|a| a.width > 0 && a.height > 0);
    if let Some(art) = drawn_art {
        let inset = hw - 2.0 * u;
        let dst_side = (inset * 2.0).round().max(8.0) as u32;
        let (aw, ah, argba) = cache.resized_art(art, dst_side);
        c.blit_rounded_rgb(
            (art_cx, art_cy),
            (inset, inset),
            7.0 * u,
            (aw, ah),
            argba,
            0.85,
        );
        c.rounded_outline(
            art_cx,
            art_cy,
            hw,
            hw,
            corner,
            1.8 * u,
            Ink::new(ctx.pal.accent, 0.72).glow(0.35, 4.0 * u),
        );
        return;
    }
    c.rounded(
        art_cx,
        art_cy,
        hw,
        hw,
        corner,
        Ink::new(ctx.pal.frame_dim, 0.45),
    );
    c.rounded_outline(
        art_cx,
        art_cy,
        hw,
        hw,
        corner,
        1.8 * u,
        Ink::new(ctx.pal.accent, 0.55),
    );
    let spin = if active {
        (ctx.t as f32 * 1.8).rem_euclid(TAU)
    } else {
        0.4
    };
    c.ring(
        art_cx,
        art_cy,
        hw * 0.56,
        2.0 * u,
        Ink::new(ctx.pal.secondary, 0.55),
    );
    c.arc(
        art_cx,
        art_cy,
        hw * 0.34,
        2.2 * u,
        spin,
        2.2,
        Ink::new(ctx.pal.accent, 0.82),
    );
    c.disc(art_cx, art_cy, 3.2 * u, Ink::new(ctx.pal.text, 0.85));
}

/// The status line over the title: playing, paused or idle, and in which app.
fn status_label(reading: &MediaReading, live_audio: bool) -> String {
    match reading.track.as_ref() {
        Some(tr) if tr.playing => format!("PLAYING \u{b7} {}", tr.app.to_uppercase()),
        Some(tr) if live_audio => format!("LIVE AUDIO \u{b7} {}", tr.app.to_uppercase()),
        Some(tr) => format!("PAUSED \u{b7} {}", tr.app.to_uppercase()),
        None if live_audio => "LIVE AUDIO \u{b7} PLAYING".into(),
        None => "IDLE \u{b7} NO AUDIO".into(),
    }
}

fn draw_titles(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    cache: &mut DrawCache,
    f: &FontRef<'_>,
    [text_x, text_y, text_w]: [f32; 3],
    (is_playing, has_active, live_audio): (bool, bool, bool),
) {
    let u = ctx.u;
    let track = ctx.reading.track.as_ref();
    let badge_ink = Ink::new(
        if is_playing {
            ctx.pal.secondary
        } else {
            ctx.pal.muted
        },
        0.88,
    );
    let (badge_size, badge) = layout::fit_line(
        &layout::measure_with(f, 0.08),
        &status_label(ctx.reading, live_audio),
        text_w,
        9.5 * u,
        7.0 * u,
    );
    c.text(
        f,
        &badge,
        (text_x, text_y + 7.0 * u),
        badge_size,
        0.0,
        0.08,
        badge_ink,
    );
    let title = track.map_or(
        if live_audio {
            "System Audio"
        } else {
            "No Track Playing"
        },
        |tr| tr.title.as_str(),
    );
    let title_col = if has_active {
        ctx.pal.text
    } else {
        ctx.pal.muted
    };
    let (size, line) = cache.title.get(f, title, text_w, 17.0 * u);
    c.text(
        f,
        line,
        (text_x, text_y + 26.0 * u),
        *size,
        0.0,
        0.01,
        Ink::new(title_col, 0.96).glow(0.18, 3.0 * u),
    );
    let artist = track.map_or(
        if live_audio {
            "Playing on this device"
        } else {
            "Start music on this device"
        },
        |tr| {
            if tr.artist.is_empty() {
                tr.app.as_str()
            } else {
                tr.artist.as_str()
            }
        },
    );
    let sub_col = if is_playing {
        ctx.pal.accent
    } else {
        ctx.pal.muted
    };
    let (size, line) = cache.artist.get(f, artist, text_w, 12.5 * u);
    c.text(
        f,
        line,
        (text_x, text_y + 47.0 * u),
        *size,
        0.0,
        0.01,
        Ink::new(sub_col, 0.90),
    );
}

fn draw_header(c: &mut Canvas, ctx: &DrawCtx<'_>, cache: &mut DrawCache, p: &Plan) {
    let track = ctx.reading.track.as_ref();
    let bands_active = ctx
        .motion
        .bands
        .is_some_and(|b| b.iter().any(|&v| v > 0.025));
    let live_audio = ctx.motion.env > 0.025 || bands_active;
    let is_playing = track.is_some_and(|tr| tr.playing) || (track.is_none() && live_audio);
    let has_active = track.is_some() || live_audio;
    if let Some(art) = p.art {
        draw_art(c, ctx, cache, is_playing, art);
    }
    if let Some(f) = ctx.font {
        draw_titles(
            c,
            ctx,
            cache,
            f,
            p.text,
            (is_playing, has_active, live_audio),
        );
    }
}

fn draw_visualizer(c: &mut Canvas, ctx: &DrawCtx<'_>, box_rect: [f32; 4]) -> f32 {
    let [x0, y_top, width, height] = box_rect;
    let u = ctx.u;
    let bars = 18usize;
    let step = width / bars as f32;
    let bar_hw = (step * 0.30).max(2.0 * u);
    let y_bot = y_top + height;
    let phase = (ctx.t as f32) * TAU / 12.0;
    let retro = ctx.look.style == NowPlayingStyle::Retro;
    let track = ctx.reading.track.as_ref();
    let playing = track.is_some_and(|tr| tr.playing);
    let bands_active = ctx
        .motion
        .bands
        .is_some_and(|b| b.iter().any(|&v| v > 0.02));
    let live_audio = ctx.motion.env > 0.02 || bands_active;
    let seg = 6.0 * u;

    for k in 0..bars {
        let fk = k as f32;
        let frac = fk / (bars - 1) as f32;
        let dist = ((fk - 8.5).abs() * 2.0).round() as usize;
        let peak_trail = ctx.motion.levels[dist.min(17)];
        let (amp, bar_energy) = if let Some(bands) = ctx.motion.bands {
            let at = frac * (crate::bands::BANDS - 1) as f32;
            let idx = (at.floor() as usize).min(crate::bands::BANDS - 2);
            let f = at - idx as f32;
            let b = (bands[idx] * (1.0 - f) + bands[idx + 1] * f).clamp(0.0, 1.0);
            ((0.08 + b * 0.92).clamp(0.08, 1.0), b)
        } else if live_audio {
            let ripple = 0.72 + 0.28 * (phase * 4.0 + fk * 0.85).sin();
            let shape = 1.0 - 0.18 * (fk - 8.5).abs() / 8.5;
            (
                (0.10 + peak_trail * 0.92 * shape * ripple).clamp(0.10, 1.0),
                peak_trail,
            )
        } else if playing {
            let breath = 0.5 + 0.5 * (phase * 2.0 + fk * 0.65).sin();
            (0.14 + 0.10 * breath, 0.0)
        } else if track.is_some() {
            (0.12 + 0.04 * (phase + fk * 0.45).sin(), 0.0)
        } else {
            (0.08 + 0.03 * (phase + fk * 0.35).sin(), 0.0)
        };
        let bh = (height * amp).max(4.0 * u);
        let cx = x0 + (fk + 0.5) * step;
        let col = mix(ctx.pal.accent, ctx.pal.secondary, frac);
        let active = live_audio || playing;
        let alpha = if active {
            0.55 + 0.40 * bar_energy.max(if playing { 0.35 } else { 0.0 })
        } else {
            0.38
        };
        let glow = if ctx.look.style == NowPlayingStyle::Neon {
            0.45
        } else {
            0.16
        };
        if retro {
            let segs = ((bh / seg).ceil() as usize).max(1);
            for s in 0..segs {
                let sy = y_bot - (s as f32 + 0.5) * seg;
                if sy >= y_top {
                    c.rounded(cx, sy, bar_hw, 2.0 * u, 0.8 * u, Ink::new(col, alpha));
                }
            }
        } else {
            c.rounded(
                cx,
                y_bot - bh * 0.5,
                bar_hw,
                bh * 0.5,
                1.8 * u,
                Ink::new(col, alpha).glow(glow, 3.0 * u),
            );
        }
    }
    y_bot + 10.0 * u
}

fn draw_progress(c: &mut Canvas, ctx: &DrawCtx<'_>, x0: f32, y_mid: f32, width: f32) -> f32 {
    let u = ctx.u;
    let pal = ctx.pal;
    let cx = x0 + width * 0.5;
    let half = 2.4 * u;
    c.rounded(
        cx,
        y_mid,
        width * 0.5,
        half,
        2.0 * u,
        Ink::new(pal.frame_dim, 0.65),
    );
    let Some(tr) = ctx.reading.track.as_ref().filter(|t| t.length_s > 1.0) else {
        return y_mid + 12.0 * u;
    };
    let elapsed = if tr.playing {
        ctx.reading
            .sampled_at
            .map_or(0.0, |at| at.elapsed().as_secs_f64().min(8.0))
    } else {
        0.0
    };
    let pos = (tr.position_s + elapsed).clamp(0.0, tr.length_s);
    let frac = (pos / tr.length_s) as f32;
    let fw = (width * frac).max(6.0 * u);
    c.rounded(
        x0 + fw * 0.5,
        y_mid,
        fw * 0.5,
        half,
        2.0 * u,
        Ink::new(pal.accent, 0.90).glow(0.25, 3.0 * u),
    );
    c.disc(x0 + width * frac, y_mid, 4.0 * u, Ink::new(pal.text, 0.95));
    if let Some(f) = ctx.font {
        let ink = Ink::new(pal.muted, 0.85);
        let y = y_mid + 12.0 * u;
        c.text(f, &fmt_time(pos), (x0, y), 9.5 * u, 0.0, 0.02, ink);
        c.text(
            f,
            &fmt_time(tr.length_s),
            (x0 + width, y),
            9.5 * u,
            1.0,
            0.02,
            ink,
        );
    }
    y_mid + 24.0 * u
}

fn draw_volume(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    vol: Option<Volume>,
    x0: f32,
    y_top: f32,
    width: f32,
) {
    let u = ctx.u;
    let pal = ctx.pal;
    let mid_y = y_top + 12.0 * u;
    let muted = vol.is_some_and(|v| v.muted);
    let col = if muted { pal.warn } else { pal.secondary };
    let gap = 10.0 * u;
    // The bar runs between the word and the number, however wide each is drawn.
    let (mut bar_x0, mut bar_x1) = (x0 + 58.0 * u, x0 + width - 44.0 * u);
    if let Some(f) = ctx.font {
        let title = if muted { "MUTED" } else { "VOLUME" };
        c.text(
            f,
            title,
            (x0, mid_y),
            10.5 * u,
            0.0,
            0.08,
            Ink::new(col, 0.92),
        );
        let pct = vol.map_or_else(|| "--".into(), |v| format!("{}%", v.percent));
        c.text(
            f,
            &pct,
            (x0 + width, mid_y),
            11.5 * u,
            1.0,
            0.02,
            Ink::new(pal.text, 0.95),
        );
        bar_x0 = x0 + Canvas::measure(f, "VOLUME", 10.5 * u, 0.08) + gap;
        bar_x1 = x0 + width - Canvas::measure(f, "100%", 11.5 * u, 0.02) - gap;
    }
    let bar_w = (bar_x1 - bar_x0).max(24.0 * u);
    let half = 3.5 * u;
    c.rounded(
        bar_x0 + bar_w * 0.5,
        mid_y,
        bar_w * 0.5,
        half,
        2.5 * u,
        Ink::new(pal.frame_dim, 0.65),
    );
    let frac = vol.map_or(0.0, |v| f32::from(v.percent.min(100)) / 100.0);
    if frac > 0.01 {
        let fw = (bar_w * frac).max(5.0 * u);
        c.rounded(
            bar_x0 + fw * 0.5,
            mid_y,
            fw * 0.5,
            half,
            2.5 * u,
            Ink::new(col, if muted { 0.45 } else { 0.88 }).glow(0.28, 3.0 * u),
        );
    }
}

/// The meters, stacked down the body box: the visualizer takes what the progress and volume
/// rows leave.
fn draw_body(c: &mut Canvas, ctx: &DrawCtx<'_>, [x0, top, width, height]: [f32; 4]) {
    let u = ctx.u;
    let look = ctx.look;
    let bottom = top + height;
    let vol_h = if look.show_volume { 28.0 * u } else { 0.0 };
    let prog_h = if look.show_progress { 26.0 * u } else { 0.0 };
    let avail = (height - vol_h - prog_h - 6.0 * u).max(16.0 * u);
    let mut y = top;
    if look.show_visualizer && y + 18.0 * u <= bottom - vol_h * 0.5 {
        y = draw_visualizer(
            c,
            ctx,
            [x0, y, width, avail.clamp(18.0 * u, 64.0 * u * 1.5)],
        );
    }
    if look.show_progress && y + 16.0 * u <= bottom {
        let mid = (y + 6.0 * u).min(bottom - vol_h - 14.0 * u).max(y);
        y = draw_progress(c, ctx, x0, mid, width);
    }
    if look.show_volume {
        let top_y = y.min(bottom - 24.0 * u).max(top);
        draw_volume(c, ctx, ctx.reading.volume, x0, top_y, width);
    }
}

/// Inputs for rendering a [`NowPlaying`] widget frame.
pub struct DrawInput<'a> {
    /// Widget style, visibility, and accent configuration.
    pub look: &'a NowPlaying,
    /// Current media session track and volume reading.
    pub reading: &'a MediaReading,
    /// Smoothed audio motion envelope and band levels.
    pub motion: AudioMotion,
    /// Current frame-clock time in seconds.
    pub t: f64,
    /// Optional font used to render track metadata and volume labels.
    pub font: Option<&'a FontRef<'a>>,
    /// Requested output width in pixels.
    pub width: u32,
    /// Requested output height in pixels.
    pub height: u32,
}

/// Renders one RGBA8 frame into `rgba` reusing `cache`.
pub fn draw_into(cache: &mut DrawCache, rgba: &mut Vec<u8>, input: &DrawInput<'_>) {
    let DrawInput {
        look,
        reading,
        motion,
        t,
        font,
        width,
        height,
    } = *input;
    let pw = width.max(64);
    let ph = height.max(64);
    let w = pw as f32;
    let h = ph as f32;
    cache.canvas.reset(pw, ph);
    let pal = palette(look.style, look.color);
    let p = plan(w, h, look.show_art);
    let u = p.unit;
    let ctx = DrawCtx {
        look,
        reading,
        motion,
        pal,
        font,
        t,
        u,
    };

    // Subtle dark recessed architectural bezel around perimeter.
    let inset = 3.0 * u;
    cache.canvas.rounded_outline(
        w * 0.5,
        h * 0.5,
        w * 0.5 - inset,
        h * 0.5 - inset,
        10.0 * u,
        1.6 * u,
        Ink::new(pal.frame_dim, 0.85),
    );
    cache.canvas.rounded_outline(
        w * 0.5,
        h * 0.5,
        w * 0.5 - inset,
        h * 0.5 - inset,
        10.0 * u,
        1.0 * u,
        Ink::new(pal.accent, 0.30).glow(0.25, 4.0 * u),
    );

    let mut canvas = std::mem::replace(&mut cache.canvas, Canvas::new(1, 1));
    draw_header(&mut canvas, &ctx, cache, &p);
    draw_body(&mut canvas, &ctx, p.body);
    let alpha = look.color.map_or(1.0, |c| {
        if c[3].is_finite() {
            c[3].clamp(0.0, 1.0)
        } else {
            1.0
        }
    });
    canvas.write_frame_into(look.peak * alpha, rgba);
    cache.canvas = canvas;
}
