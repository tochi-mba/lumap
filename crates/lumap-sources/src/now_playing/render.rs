//! Frame renderer for [`lumap_core::project::NowPlaying`] using [`crate::status::canvas`].

use crate::live_input::now_playing::{MediaReading, Volume};
use crate::status::canvas::{mix, Canvas, Ink, Rgb};
use ab_glyph::FontRef;
use lumap_core::project::{NowPlaying, NowPlayingStyle};
use std::f32::consts::TAU;

/// Smoothed real-time audio envelope and bar trail driving the visualizer and disc spin.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioMotion {
    /// Current normalized audio peak envelope in `0.0..=1.0`.
    pub env: f32,
    /// Circular/shift peak trail (`levels[0]` is newest, expanding outward from center).
    pub levels: [f32; 18],
}

#[derive(Clone, Copy)]
struct DrawCtx<'a> {
    look: &'a NowPlaying,
    reading: &'a MediaReading,
    motion: AudioMotion,
    pal: ThemePalette,
    font: Option<&'a FontRef<'a>>,
    t: f64,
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

fn fit_text(font: &FontRef<'_>, text: &str, max_px: f32, size: f32, track: f32) -> String {
    if text.is_empty() || Canvas::measure(font, text, size, track) <= max_px {
        return text.to_string();
    }
    let mut s: String = text.chars().take(48).collect();
    while !s.is_empty() {
        let candidate = format!("{s}...");
        if Canvas::measure(font, &candidate, size, track) <= max_px {
            return candidate;
        }
        s.pop();
    }
    String::new()
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

struct CachedResizedArt {
    ptr: usize,
    src_w: u32,
    src_h: u32,
    dst_side: u32,
    rgba: Vec<u8>,
}

/// Reusable canvas, text-fit cache, and pre-resized album art cache for [`NowPlayingSource`].
pub struct DrawCache {
    pub canvas: Canvas,
    title_raw: String,
    title_w_bits: u32,
    title_fit: String,
    artist_raw: String,
    artist_w_bits: u32,
    artist_fit: String,
    art: Option<CachedResizedArt>,
}

impl Default for DrawCache {
    fn default() -> Self {
        Self {
            canvas: Canvas::new(1, 1),
            title_raw: String::new(),
            title_w_bits: 0,
            title_fit: String::new(),
            artist_raw: String::new(),
            artist_w_bits: 0,
            artist_fit: String::new(),
            art: None,
        }
    }
}

impl DrawCache {
    fn cached_title(&mut self, font: &FontRef<'_>, text: &str, max_px: f32) -> &str {
        let bits = max_px.to_bits();
        if self.title_raw != text
            || self.title_w_bits != bits
            || self.title_fit.is_empty() && !text.is_empty()
        {
            self.title_raw.clear();
            self.title_raw.push_str(text);
            self.title_w_bits = bits;
            self.title_fit = fit_text(font, text, max_px, 17.0, 0.01);
        }
        &self.title_fit
    }

    fn cached_artist(&mut self, font: &FontRef<'_>, text: &str, max_px: f32) -> &str {
        let bits = max_px.to_bits();
        if self.artist_raw != text
            || self.artist_w_bits != bits
            || self.artist_fit.is_empty() && !text.is_empty()
        {
            self.artist_raw.clear();
            self.artist_raw.push_str(text);
            self.artist_w_bits = bits;
            self.artist_fit = fit_text(font, text, max_px, 12.5, 0.01);
        }
        &self.artist_fit
    }

    fn resized_art<'a>(
        &'a mut self,
        art: &'a crate::live_input::now_playing::AlbumArt,
        dst_side: u32,
    ) -> (u32, u32, &'a [u8]) {
        let ptr = std::ptr::from_ref(art) as usize;
        let same = self.art.as_ref().is_some_and(|c| {
            c.ptr == ptr && c.src_w == art.width && c.src_h == art.height && c.dst_side == dst_side
        });
        if !same {
            if let Some(src_img) =
                image::RgbaImage::from_raw(art.width, art.height, art.rgba.clone())
            {
                let scaled = image::imageops::resize(
                    &src_img,
                    dst_side,
                    dst_side,
                    image::imageops::FilterType::Triangle,
                );
                self.art = Some(CachedResizedArt {
                    ptr,
                    src_w: art.width,
                    src_h: art.height,
                    dst_side,
                    rgba: scaled.into_raw(),
                });
            } else {
                return (art.width, art.height, &art.rgba);
            }
        }
        if let Some(c) = &self.art {
            (c.dst_side, c.dst_side, &c.rgba)
        } else {
            (art.width, art.height, &art.rgba)
        }
    }
}

fn draw_art(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    cache: &mut DrawCache,
    active: bool,
    center: (f32, f32),
    art_size: f32,
) {
    let (art_cx, art_cy) = center;
    let hw = art_size * 0.5;
    let track = ctx.reading.track.as_ref();
    let drawn_art = track
        .and_then(|tr| tr.art.as_ref())
        .filter(|a| a.width > 0 && a.height > 0);
    if let Some(art) = drawn_art {
        let dst_side = ((hw - 2.0) * 2.0).round().max(8.0) as u32;
        let (aw, ah, argba) = cache.resized_art(art, dst_side);
        c.blit_rounded_rgb(
            (art_cx, art_cy),
            (hw - 2.0, hw - 2.0),
            7.0,
            (aw, ah),
            argba,
            0.85,
        );
        c.rounded_outline(
            art_cx,
            art_cy,
            hw,
            hw,
            8.0,
            1.8,
            Ink::new(ctx.pal.accent, 0.72).glow(0.35, 4.0),
        );
    } else {
        c.rounded(
            art_cx,
            art_cy,
            hw,
            hw,
            8.0,
            Ink::new(ctx.pal.frame_dim, 0.45),
        );
        c.rounded_outline(
            art_cx,
            art_cy,
            hw,
            hw,
            8.0,
            1.8,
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
            2.0,
            Ink::new(ctx.pal.secondary, 0.55),
        );
        c.arc(
            art_cx,
            art_cy,
            hw * 0.34,
            2.2,
            spin,
            2.2,
            Ink::new(ctx.pal.accent, 0.82),
        );
        c.disc(art_cx, art_cy, 3.2, Ink::new(ctx.pal.text, 0.85));
    }
}

fn draw_status_badge(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    f: &FontRef<'_>,
    pos: (f32, f32),
    max_w: f32,
    is_playing: bool,
    live_audio: bool,
) {
    let status_label = match ctx.reading.track.as_ref() {
        Some(tr) if tr.playing => format!("PLAYING · {}", tr.app.to_uppercase()),
        Some(tr) if live_audio => format!("LIVE AUDIO · {}", tr.app.to_uppercase()),
        Some(tr) => format!("PAUSED · {}", tr.app.to_uppercase()),
        None if live_audio => "LIVE AUDIO · PLAYING".into(),
        None => "IDLE · NO AUDIO".into(),
    };
    let fitted = fit_text(f, &status_label, max_w, 9.5, 0.08);
    let badge_ink = Ink::new(
        if is_playing {
            ctx.pal.secondary
        } else {
            ctx.pal.muted
        },
        0.88,
    );
    c.text(f, &fitted, pos, 9.5, 0.0, 0.08, badge_ink);
}

fn draw_header(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    cache: &mut DrawCache,
    dims: (f32, f32, f32),
) -> f32 {
    let (w, h, pad) = dims;
    let track = ctx.reading.track.as_ref();
    let tall = ctx.look.show_art && (w < 210.0 || h > w * 1.15);
    let art_size = if tall {
        (w * 0.42).min(h * 0.28).clamp(40.0, 88.0)
    } else if h < 150.0 {
        (h - 2.0 * pad).min(w * 0.21).clamp(28.0, 88.0)
    } else {
        (w * 0.21).clamp(44.0, 88.0)
    };
    let live_audio = ctx.motion.env > 0.025;
    let is_playing = track.is_some_and(|tr| tr.playing) || (track.is_none() && live_audio);
    let has_active = track.is_some() || live_audio;

    let (text_x, text_y, header_bottom) = if ctx.look.show_art && tall {
        draw_art(
            c,
            ctx,
            cache,
            is_playing,
            (w * 0.5, pad + art_size * 0.5),
            art_size,
        );
        let ty = pad + art_size + pad * 0.65;
        (pad, ty, ty + 58.0)
    } else if ctx.look.show_art {
        draw_art(
            c,
            ctx,
            cache,
            is_playing,
            (pad + art_size * 0.5, pad + art_size * 0.5),
            art_size,
        );
        (
            pad + art_size + pad * 0.75,
            pad,
            pad + art_size.max(58.0) + pad * 0.55,
        )
    } else {
        (pad, pad, pad + 60.0)
    };

    let text_w = (w - text_x - pad).max(40.0);
    if let Some(f) = ctx.font {
        draw_header_titles(
            c,
            ctx,
            cache,
            f,
            (text_x, text_y, text_w),
            (is_playing, has_active, live_audio),
        );
    }
    header_bottom
}

fn draw_header_titles(
    c: &mut Canvas,
    ctx: &DrawCtx<'_>,
    cache: &mut DrawCache,
    f: &FontRef<'_>,
    box_at: (f32, f32, f32),
    flags: (bool, bool, bool),
) {
    let (text_x, text_y, text_w) = box_at;
    let (is_playing, has_active, live_audio) = flags;
    let track = ctx.reading.track.as_ref();
    draw_status_badge(
        c,
        ctx,
        f,
        (text_x, text_y + 7.0),
        text_w,
        is_playing,
        live_audio,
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
    let title_fit = cache.cached_title(f, title, text_w);
    c.text(
        f,
        title_fit,
        (text_x, text_y + 26.0),
        17.0,
        0.0,
        0.01,
        Ink::new(title_col, 0.96).glow(0.18, 3.0),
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
    let artist_fit = cache.cached_artist(f, artist, text_w);
    c.text(
        f,
        artist_fit,
        (text_x, text_y + 47.0),
        12.5,
        0.0,
        0.01,
        Ink::new(sub_col, 0.90),
    );
}

fn draw_visualizer(c: &mut Canvas, ctx: &DrawCtx<'_>, box_rect: [f32; 4]) -> f32 {
    let [x0, y_top, width, height] = box_rect;
    let bars = 18usize;
    let step = width / bars as f32;
    let bar_hw = (step * 0.30).max(2.0);
    let y_bot = y_top + height;
    let phase = (ctx.t as f32) * TAU / 12.0;
    let retro = ctx.look.style == NowPlayingStyle::Retro;
    let track = ctx.reading.track.as_ref();
    let playing = track.is_some_and(|tr| tr.playing);
    let live_audio = ctx.motion.env > 0.02;

    for k in 0..bars {
        let fk = k as f32;
        let frac = fk / (bars - 1) as f32;
        let dist = ((fk - 8.5).abs() * 2.0).round() as usize;
        let peak_trail = ctx.motion.levels[dist.min(17)];
        let amp = if live_audio {
            let ripple = 0.72 + 0.28 * (phase * 4.0 + fk * 0.85).sin();
            let shape = 1.0 - 0.18 * (fk - 8.5).abs() / 8.5;
            (0.10 + peak_trail * 0.92 * shape * ripple).clamp(0.10, 1.0)
        } else if playing {
            let breath = 0.5 + 0.5 * (phase * 2.0 + fk * 0.65).sin();
            0.14 + 0.10 * breath
        } else if track.is_some() {
            0.12 + 0.04 * (phase + fk * 0.45).sin()
        } else {
            0.08 + 0.03 * (phase + fk * 0.35).sin()
        };
        let bh = (height * amp).max(4.0);
        let cx = x0 + (fk + 0.5) * step;
        let col = mix(ctx.pal.accent, ctx.pal.secondary, frac);
        let active = live_audio || playing;
        let alpha = if active {
            0.55 + 0.40 * peak_trail.max(if playing { 0.35 } else { 0.0 })
        } else {
            0.38
        };
        let glow = if ctx.look.style == NowPlayingStyle::Neon {
            0.45
        } else {
            0.16
        };
        if retro {
            let segs = ((bh / 6.0).ceil() as usize).max(1);
            for s in 0..segs {
                let sy = y_bot - (s as f32 + 0.5) * 6.0;
                if sy >= y_top {
                    c.rounded(cx, sy, bar_hw, 2.0, 0.8, Ink::new(col, alpha));
                }
            }
        } else {
            c.rounded(
                cx,
                y_bot - bh * 0.5,
                bar_hw,
                bh * 0.5,
                1.8,
                Ink::new(col, alpha).glow(glow, 3.0),
            );
        }
    }
    y_bot + 10.0
}

fn draw_progress(c: &mut Canvas, ctx: &DrawCtx<'_>, x0: f32, y_mid: f32, width: f32) -> f32 {
    let track = ctx.reading.track.as_ref();
    let reading = ctx.reading;
    let pal = ctx.pal;
    let font = ctx.font;
    let cx = x0 + width * 0.5;
    c.rounded(
        cx,
        y_mid,
        width * 0.5,
        2.4,
        2.0,
        Ink::new(pal.frame_dim, 0.65),
    );
    if let Some(tr) = track.filter(|t| t.length_s > 1.0) {
        let elapsed = if tr.playing {
            reading
                .sampled_at
                .map_or(0.0, |at| at.elapsed().as_secs_f64().min(8.0))
        } else {
            0.0
        };
        let pos = (tr.position_s + elapsed).clamp(0.0, tr.length_s);
        let frac = (pos / tr.length_s) as f32;
        let fw = (width * frac).max(6.0);
        c.rounded(
            x0 + fw * 0.5,
            y_mid,
            fw * 0.5,
            2.4,
            2.0,
            Ink::new(pal.accent, 0.90).glow(0.25, 3.0),
        );
        c.disc(x0 + width * frac, y_mid, 4.0, Ink::new(pal.text, 0.95));
        if let Some(f) = font {
            c.text(
                f,
                &fmt_time(pos),
                (x0, y_mid + 12.0),
                9.5,
                0.0,
                0.02,
                Ink::new(pal.muted, 0.85),
            );
            c.text(
                f,
                &fmt_time(tr.length_s),
                (x0 + width, y_mid + 12.0),
                9.5,
                1.0,
                0.02,
                Ink::new(pal.muted, 0.85),
            );
        }
        return y_mid + 24.0;
    }
    y_mid + 12.0
}

fn draw_volume(
    c: &mut Canvas,
    vol: Option<Volume>,
    pal: ThemePalette,
    font: Option<&FontRef<'_>>,
    x0: f32,
    y_top: f32,
    width: f32,
) {
    let mid_y = y_top + 12.0;
    let muted = vol.is_some_and(|v| v.muted);
    let col = if muted { pal.warn } else { pal.secondary };
    if let Some(f) = font {
        let title = if muted { "MUTED" } else { "VOLUME" };
        c.text(f, title, (x0, mid_y), 10.5, 0.0, 0.08, Ink::new(col, 0.92));
        let pct = vol.map_or_else(|| "--".into(), |v| format!("{}%", v.percent));
        c.text(
            f,
            &pct,
            (x0 + width, mid_y),
            11.5,
            1.0,
            0.02,
            Ink::new(pal.text, 0.95),
        );
    }
    let bar_x0 = x0 + 58.0;
    let bar_w = (width - 102.0).max(24.0);
    c.rounded(
        bar_x0 + bar_w * 0.5,
        mid_y,
        bar_w * 0.5,
        3.5,
        2.5,
        Ink::new(pal.frame_dim, 0.65),
    );
    let frac = vol.map_or(0.0, |v| f32::from(v.percent.min(100)) / 100.0);
    if frac > 0.01 {
        let fw = (bar_w * frac).max(5.0);
        c.rounded(
            bar_x0 + fw * 0.5,
            mid_y,
            fw * 0.5,
            3.5,
            2.5,
            Ink::new(col, if muted { 0.45 } else { 0.88 }).glow(0.28, 3.0),
        );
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
    let pad = (h * 0.06).clamp(8.0, 16.0);
    let ctx = DrawCtx {
        look,
        reading,
        motion,
        pal,
        font,
        t,
    };

    // Subtle dark recessed architectural bezel around perimeter.
    cache.canvas.rounded_outline(
        w * 0.5,
        h * 0.5,
        w * 0.5 - 3.0,
        h * 0.5 - 3.0,
        10.0,
        1.6,
        Ink::new(pal.frame_dim, 0.85),
    );
    cache.canvas.rounded_outline(
        w * 0.5,
        h * 0.5,
        w * 0.5 - 3.0,
        h * 0.5 - 3.0,
        10.0,
        1.0,
        Ink::new(pal.accent, 0.30).glow(0.25, 4.0),
    );

    let mut y = {
        let mut temp = Canvas::new(1, 1);
        std::mem::swap(&mut temp, &mut cache.canvas);
        let next_y = draw_header(&mut temp, &ctx, cache, (w, h, pad));
        std::mem::swap(&mut temp, &mut cache.canvas);
        next_y
    };

    let vol_h = if look.show_volume { 28.0 } else { 0.0 };
    let prog_h = if look.show_progress { 26.0 } else { 0.0 };
    let avail = (h - pad - y - vol_h - prog_h - 6.0).max(16.0);

    if look.show_visualizer && y + 18.0 <= h - pad - vol_h * 0.5 {
        y = draw_visualizer(
            &mut cache.canvas,
            &ctx,
            [pad, y, w - 2.0 * pad, avail.clamp(18.0, 64.0)],
        );
    }

    if look.show_progress && y + 16.0 <= h - pad {
        y = draw_progress(
            &mut cache.canvas,
            &ctx,
            pad,
            (y + 6.0).min(h - pad - vol_h - 14.0).max(y),
            w - 2.0 * pad,
        );
    }

    if look.show_volume {
        draw_volume(
            &mut cache.canvas,
            reading.volume,
            pal,
            font,
            pad,
            y.min(h - pad - 24.0).max(pad),
            w - 2.0 * pad,
        );
    }

    cache.canvas.write_frame_into(look.peak, rgba);
}
