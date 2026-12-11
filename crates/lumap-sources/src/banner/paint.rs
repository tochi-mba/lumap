//! Drawing a laid-out strip on the band at one moment.
//!
//! Plain: the dark band, the picture and the letters, as the banner first drew them. Rich adds,
//! in order: a faint plate of the accent behind the words; the title's underline; a slow glint
//! across the letters once a pass; at the head, a twinkling spark and a pulsing new-badge dot
//! that fades after the first pass; and on a new notification's first pass an entrance (a
//! sweep of light that leaves the words behind it, or the letters rising one by one), over in
//! under [`ENTRANCE`] seconds. Nothing is ever brighter than the words' own colour, and the
//! bright lights (the spark and the dot) are a few hundred pixels of the band.

use super::layout::{cap, scale, Strip, DOT_R, DOT_X, SPARK_X, UNDERLINE};
use super::{Look, HEIGHT};
use crate::live_input::notice_frame;
use crate::live_input::notice_frame::Framing;
use crate::live_input::notice_pictures::Picture;
use crate::Frame;
use lumap_core::project::BannerEntrance;
use std::f64::consts::TAU;

/// The band's darkness, 0 to 1: dark enough that the words read over a bright picture.
const BAND: f32 = 0.82;
/// The plate's brightest colour channel; over the band's darkness the wall gets about a tenth
/// of full light there.
pub(super) const PLATE: f32 = 0.13;
/// How far the plate's ends feather, in pixels.
const PLATE_FEATHER: f32 = 56.0;
/// The sweep's run along the band, in seconds.
pub(super) const SWEEP_TIME: f64 = 0.8;
/// The sweep bar's softness (a Gaussian's sigma) and the reveal's soft edge, in pixels.
const SWEEP_W: f64 = 16.0;
const SWEEP_SOFT: f64 = 28.0;
/// The sweep bar's strength, 0 to 1 of the light colour.
const SWEEP_PEAK: f32 = 0.5;
/// Each letter's start after the one before it, the most letters staggered, the time each
/// takes to rise and how far it travels (band pixels: about 6 on a 100-pixel band).
pub(super) const RISE_STEP: f64 = 0.035;
const RISE_MOST: u16 = 17;
pub(super) const RISE_TIME: f64 = 0.3;
pub(super) const RISE_TRAVEL: f32 = 10.0;
/// The underline draws itself from this long into the entrance, over this long.
const LINE_FROM: f64 = 0.15;
const LINE_TIME: f64 = 0.65;
/// Every entrance is over by now, in seconds after the notification comes.
pub const ENTRANCE: f64 = 0.9;
/// The glint: its strength (how far it lifts a letter toward the full colour), its width and
/// its slant, in pixels.
const GLINT: f32 = 0.55;
const GLINT_W: f32 = 28.0;
const GLINT_SLANT: f32 = 0.35;
/// The dot's pulse, the time it takes to fade after the first pass, and the spark's twinkle,
/// all well under 3 a second.
pub(super) const DOT_HZ: f64 = 1.2;
pub(super) const DOT_FADE: f64 = 1.2;
const TWINKLE_HZ: f64 = 1.3;

/// How the band is drawn at one moment.
#[derive(Debug, Clone, Copy)]
pub(super) struct Moment {
    /// The strip's left edge, in pixels.
    pub x: f64,
    /// The band's fade, 0 to 1.
    pub fade: f32,
    /// How long the notification has been showing, for a GIF, the spark and the dot.
    pub age: f64,
    /// How long this pass has been going.
    pub since: f64,
    /// Which pass, 0 the first.
    pub pass: u32,
    /// How far through this pass, 0 to 1, for the glint.
    pub progress: f64,
}

impl Moment {
    /// A moment well into a later pass: no entrance, no dot.
    #[cfg(test)]
    pub fn still(x: f64, age: f64) -> Self {
        Self {
            x,
            fade: 1.0,
            age,
            since: 10.0,
            pass: 1,
            progress: 0.0,
        }
    }
}

fn smoothstep(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the entrance is: its kind and how far in, while it runs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entrance {
    kind: BannerEntrance,
    tau: Option<f64>,
    width: f64,
}

impl Entrance {
    pub fn at(look: &Look, strip: &Strip, m: &Moment, width: u32) -> Self {
        let kind = look.banner.entrance;
        let running = strip.rich && m.pass == 0 && kind != BannerEntrance::None;
        Self {
            kind,
            tau: (running && m.since < ENTRANCE).then_some(m.since.max(0.0)),
            width: f64::from(width),
        }
    }

    /// The sweep bar's centre, in band pixels, while it runs.
    pub fn sweep(&self) -> Option<f64> {
        match (self.kind, self.tau) {
            (BannerEntrance::Sweep, Some(t)) if t < SWEEP_TIME => {
                let from = -3.0 * SWEEP_W;
                Some(from + (self.width - 2.0 * from) * smoothstep(t / SWEEP_TIME))
            }
            _ => None,
        }
    }

    /// How much of the band at column `bx` the sweep has revealed, 0 to 1.
    pub fn reveal(&self, bx: f64) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        self.sweep()
            .map_or(1.0, |s| smoothstep((s - bx) / SWEEP_SOFT + 0.5) as f32)
    }

    /// Letter `g`'s lift in rows and its opacity while it rises.
    pub fn rise(&self, g: u16) -> (i64, f32) {
        match (self.kind, self.tau) {
            (BannerEntrance::Rise, Some(t)) => {
                let delay = f64::from(g.min(RISE_MOST)) * RISE_STEP;
                let k = ((t - delay) / RISE_TIME).clamp(0.0, 1.0);
                #[allow(clippy::cast_possible_truncation)]
                let e = (1.0 - (1.0 - k).powi(3)) as f32;
                #[allow(clippy::cast_possible_truncation)]
                let dy = (RISE_TRAVEL * (1.0 - e)).round() as i64;
                (dy, e)
            }
            _ => (0, 1.0),
        }
    }

    /// How much of the underline is drawn, 0 to 1.
    pub fn line(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        self.tau
            .map_or(1.0, |t| smoothstep((t - LINE_FROM) / LINE_TIME) as f32)
    }
}

/// Lays `c` at coverage `a` over pixel `i` (`opacity` the look's alpha), over whatever is
/// there: the dark band, the plate or a picture.
pub(super) fn over(rgba: &mut [u8], i: usize, c: [f32; 3], a: f32, opacity: f32) {
    let a = a.clamp(0.0, 1.0);
    let under = f32::from(rgba[i + 3]) / 255.0;
    let out_a = a + under * (1.0 - a);
    for k in 0..3 {
        let below = f32::from(rgba[i + k]) / 255.0 * under * (1.0 - a);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            rgba[i + k] =
                (((c[k] * a + below) / out_a.max(1e-6)).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        rgba[i + 3] = (out_a * opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// The light the effects are drawn in: the accent toward white, under the cap.
fn light(strip: &Strip, look: &Look, white: f32) -> [f32; 3] {
    let a = strip.colours.accent;
    scale(a.map(|v| v + (1.0 - v) * white), cap(look))
}

/// The frame, `width` wide: the band at the moment's fade with the strip's left edge at its x.
pub(super) fn paint(strip: &Strip, width: u32, m: &Moment, look: &Look) -> Frame {
    let (w, h) = (width as usize, HEIGHT as usize);
    let mut rgba = vec![0u8; w * h * 4];
    #[allow(clippy::cast_precision_loss)]
    for y in 0..h {
        // Soft top and bottom rows, so the band has no hard edge.
        let edge = ((y.min(h - 1 - y) as f32) / 10.0).min(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let band = (BAND * m.fade * edge * 255.0).round() as u8;
        for px in 0..w {
            rgba[(y * w + px) * 4 + 3] = band;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let x0 = m.x.floor() as i64;
    let e = Entrance::at(look, strip, m, width);
    if strip.rich && look.banner.plate {
        plate(&mut rgba, width, strip, x0, m.fade, &e);
    }
    if let Some(p) = &strip.picture {
        paint_picture(&mut rgba, width, p, x0 + i64::from(strip.head), m, look, &e);
    }
    letters(&mut rgba, width, strip, x0, m, look, &e);
    if strip.rich {
        underline(&mut rgba, width, strip, x0, m, look, &e);
        head(&mut rgba, width, strip, x0, m, look, &e);
    }
    if let Some(s) = e.sweep() {
        sweep(&mut rgba, width, s, e.tau.unwrap_or(0.0), strip, look);
    }
    Frame {
        width,
        height: HEIGHT,
        rgba,
    }
}

fn across_sin_table() -> &'static [f32; HEIGHT as usize] {
    static TABLE: std::sync::OnceLock<[f32; HEIGHT as usize]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|y| {
            #[allow(clippy::cast_precision_loss)]
            let v = std::f32::consts::PI * (y as f32 + 0.5) / HEIGHT as f32;
            v.sin()
        })
    })
}

/// The plate: the accent at [`PLATE`] at most, brightest along the middle of the band and
/// feathered at both ends, behind the words.
pub(super) fn plate(rgba: &mut [u8], width: u32, strip: &Strip, x0: i64, fade: f32, e: &Entrance) {
    let a = strip.colours.accent;
    let top = a.iter().fold(1e-6_f32, |m, v| m.max(*v));
    let tint = a.map(|v| v / top * PLATE);
    #[allow(clippy::cast_precision_loss)]
    let from = (x0 + i64::from(strip.text_x)) as f32 - PLATE_FEATHER * 0.25;
    #[allow(clippy::cast_precision_loss)]
    let to = (x0 + i64::from(strip.text_x) + i64::from(strip.text_w)) as f32;
    let (w, h) = (width as usize, HEIGHT as usize);
    let across_lut = across_sin_table();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (a0, a1) = (from.max(0.0).floor() as usize, to.max(0.0).ceil() as usize);
    for bx in a0..a1.min(w) {
        #[allow(clippy::cast_precision_loss)]
        let x = bx as f32 + 0.5;
        let ends = ((x - from) / PLATE_FEATHER).min((to - x) / PLATE_FEATHER);
        #[allow(clippy::cast_possible_truncation)]
        let along = smoothstep(f64::from(ends)) as f32 * fade * e.reveal(x.into());
        if along <= 0.0 {
            continue;
        }
        for (y, &across) in across_lut.iter().enumerate().take(h) {
            let i = (y * w + bx) * 4;
            for k in 0..3 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let v = (tint[k] * along * across * 255.0).round() as u8;
                rgba[i + k] = rgba[i + k].max(v);
            }
        }
    }
}

/// The strip's picture at the notification's age (a GIF loops) in its frame, under its cap,
/// with its box's left edge at `x0`.
fn paint_picture(
    rgba: &mut [u8],
    width: u32,
    (picture, framing): &(Picture, Framing),
    x0: i64,
    m: &Moment,
    look: &Look,
    e: &Entrance,
) {
    let clip = picture.thumb();
    let at = if clip.duration > 0.0 {
        m.age.rem_euclid(clip.duration)
    } else {
        0.0
    };
    let Some(f) = clip.index_at(at).and_then(|i| clip.frames.get(i)) else {
        return;
    };
    let w = width as usize;
    notice_frame::paint(width, HEIGHT, framing, f, x0, look.image_peak, |i, c, a| {
        #[allow(clippy::cast_precision_loss)]
        let bx = ((i / 4) % w) as f64;
        over(rgba, i, c, a * m.fade * e.reveal(bx), look.color[3]);
    });
}

/// The letters (and, rich, the chip), each column lifted while it rises, glinting as the glint
/// passes.
fn letters(rgba: &mut [u8], width: u32, s: &Strip, x0: i64, m: &Moment, look: &Look, e: &Entrance) {
    let (w, h, tw) = (width as usize, HEIGHT as usize, s.text_w as usize);
    let x0 = x0 + i64::from(s.text_x);
    let top = cap(look);
    #[allow(clippy::cast_possible_truncation)]
    let glint_x = (m.progress.clamp(0.0, 1.0) * f64::from(s.text_w)) as f32;
    for sx in 0..tw {
        #[allow(clippy::cast_possible_wrap)]
        let bx = x0 + sx as i64;
        if bx < 0 || bx >= w as i64 {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let reveal = e.reveal(bx as f64);
        let (dy, rise) = e.rise(s.glyph[sx]);
        let base = s.colours.of(s.role[sx]);
        for y in 0..h {
            #[allow(clippy::cast_possible_wrap)]
            // A rising letter is drawn `dy` rows below its place.
            let from = y as i64 - dy;
            if from < 0 || from >= h as i64 {
                continue;
            }
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let cov = s.mask[from as usize * tw + sx];
            if cov == 0 {
                continue;
            }
            let a = f32::from(cov) / 255.0 * m.fade * rise * reveal;
            let c = if s.rich {
                #[allow(clippy::cast_precision_loss)]
                let d = (sx as f32 - glint_x + (y as f32 - h as f32 / 2.0) * GLINT_SLANT) / GLINT_W;
                if d.abs() < 4.5 {
                    let g = GLINT * (-d * d).exp();
                    base.map(|v| v + (top - v).max(0.0) * g)
                } else {
                    base
                }
            } else {
                base
            };
            #[allow(clippy::cast_sign_loss)]
            let i = (y * w + bx as usize) * 4;
            over(rgba, i, c, a, look.color[3]);
        }
    }
}

/// The title's underline in the accent, drawn left to right by the entrance.
fn underline(
    rgba: &mut [u8],
    width: u32,
    s: &Strip,
    x0: i64,
    m: &Moment,
    look: &Look,
    e: &Entrance,
) {
    let Some((u0, u1)) = s.underline else {
        return;
    };
    #[allow(clippy::cast_precision_loss)]
    let left = (x0 + i64::from(s.text_x)) as f32;
    let (a, b) = (left + u0, left + u0 + (u1 - u0) * e.line());
    if b <= a {
        return;
    }
    let w = width as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (c0, c1) = (
        a.max(0.0).floor() as usize,
        (b.max(0.0).ceil() as usize).min(w),
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (r0, r1) = (
        s.underline_y.floor().max(0.0) as usize,
        ((s.underline_y + UNDERLINE).ceil() as usize).min(HEIGHT as usize),
    );
    for bx in c0..c1 {
        #[allow(clippy::cast_precision_loss)]
        let x = bx as f32;
        let along = ((x + 1.0).min(b) - x.max(a)).clamp(0.0, 1.0);
        for y in r0..r1 {
            #[allow(clippy::cast_precision_loss)]
            let yf = y as f32;
            let across =
                ((yf + 1.0).min(s.underline_y + UNDERLINE) - yf.max(s.underline_y)).clamp(0.0, 1.0);
            let k = 0.9 * along * across * m.fade * e.reveal(f64::from(x));
            if k > 0.0 {
                over(rgba, (y * w + bx) * 4, s.colours.accent, k, look.color[3]);
            }
        }
    }
}

/// How strong the new-badge dot is: full through the first pass, fading over [`DOT_FADE`]
/// after it.
pub(super) fn dot_level(m: &Moment) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    if m.pass == 0 {
        1.0
    } else if m.pass == 1 {
        (1.0 - m.since / DOT_FADE).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// The head: a twinkling spark with a short tail behind it, and the pulsing new-badge dot with
/// a ring that pings out from it.
fn head(rgba: &mut [u8], width: u32, s: &Strip, x0: i64, m: &Moment, look: &Look, e: &Entrance) {
    #[allow(clippy::cast_precision_loss)]
    let left = x0 as f32;
    let (sx, dx, cy) = (left + SPARK_X, left + DOT_X, s.cap_mid);
    let from = sx - 14.0;
    let to = dx + DOT_R + 14.0;
    if to < 0.0 {
        return;
    }
    #[allow(clippy::cast_possible_truncation)]
    let twinkle = (0.8 + 0.2 * (TAU * TWINKLE_HZ * m.age).sin()) as f32;
    let phase = (m.age * DOT_HZ).fract();
    #[allow(clippy::cast_possible_truncation)]
    let pulse = (0.5 + 0.5 * (TAU * phase).cos()) as f32;
    #[allow(clippy::cast_possible_truncation)]
    let ring_r = DOT_R + 12.0 * phase as f32;
    #[allow(clippy::cast_possible_truncation)]
    let ring_a = 0.45 * (1.0 - phase as f32);
    let dot = dot_level(m);
    let spark = light(s, look, 0.6);
    let accent = s.colours.accent;
    let w = width as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (c0, c1) = (
        from.max(0.0).floor() as usize,
        (to.max(0.0).ceil() as usize).min(w),
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (r0, r1) = (
        (cy - 24.0).max(0.0) as usize,
        ((cy + 24.0) as usize).min(HEIGHT as usize),
    );
    let row_count = r1.saturating_sub(r0);
    let y_pre: Vec<(f32, f32, f32, f32)> = (r0..r1)
        .map(|y| {
            #[allow(clippy::cast_precision_loss)]
            let yy = y as f32 + 0.5;
            let ddy = yy - cy;
            let dy2 = ddy * ddy;
            (
                yy,
                (-dy2 / (2.0 * 3.5 * 3.5)).exp(),
                (-dy2 / (2.0 * 9.0 * 9.0)).exp(),
                (-dy2 / (2.0 * 2.0 * 2.0)).exp(),
            )
        })
        .collect();
    for bx in c0..c1 {
        #[allow(clippy::cast_precision_loss)]
        let x = bx as f32 + 0.5;
        let reveal = e.reveal(f64::from(x)) * m.fade;
        let ddx = x - sx;
        let dx2 = ddx * ddx;
        let ex1 = (-dx2 / (2.0 * 3.5 * 3.5)).exp();
        let ex2 = 0.35 * (-dx2 / (2.0 * 9.0 * 9.0)).exp();
        let tail_x = if (0.0..22.0).contains(&ddx) {
            0.5 * (1.0 - ddx / 22.0).powi(2)
        } else {
            0.0
        };
        for (ry, &(yy, ey1, ey2, ety)) in y_pre.iter().enumerate().take(row_count) {
            let y = r0 + ry;
            let i = (y * w + bx) * 4;
            // The spark: a bright core, a soft glow, and a tail trailing behind its travel.
            let core = ex1 * ey1 + ex2 * ey2;
            let tail = tail_x * ety;
            let k = ((core + tail) * twinkle).min(1.0) * reveal;
            if k > 0.002 {
                over(rgba, i, spark, k, look.color[3]);
            }
            if dot <= 0.0 {
                continue;
            }
            // The dot, and its ring.
            let d = (x - dx).hypot(yy - cy);
            let disc = (DOT_R + 0.5 - d).clamp(0.0, 1.0) * (0.7 + 0.3 * pulse);
            let ring = ring_a * (-((d - ring_r) / 1.6).powi(2)).exp();
            let k = disc.max(ring) * dot * reveal;
            if k > 0.002 {
                over(rgba, i, accent, k, look.color[3]);
            }
        }
    }
}

/// The sweep: a soft vertical bar of light at column `at`, with a faint trail behind it,
/// coming up and going down at the ends of its run.
fn sweep(rgba: &mut [u8], width: u32, at: f64, tau: f64, s: &Strip, look: &Look) {
    let env = smoothstep(tau / 0.12) * smoothstep((SWEEP_TIME - tau) / 0.12);
    let c = light(s, look, 0.5);
    let (w, h) = (width as usize, HEIGHT as usize);
    let across_lut = across_sin_table();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (c0, c1) = (
        (at - 200.0).max(0.0) as usize,
        ((at + 4.0 * SWEEP_W).max(0.0) as usize).min(w),
    );
    for bx in c0..c1 {
        #[allow(clippy::cast_precision_loss)]
        let d = bx as f64 + 0.5 - at;
        let bar = (-0.5 * (d / SWEEP_W).powi(2)).exp();
        let trail = if d < 0.0 {
            0.25 * (d / 60.0).exp()
        } else {
            0.0
        };
        #[allow(clippy::cast_possible_truncation)]
        let k = (f64::from(SWEEP_PEAK) * (bar + trail).min(1.0) * env) as f32;
        if k <= 0.002 {
            continue;
        }
        for (y, &across) in across_lut.iter().enumerate().take(h) {
            over(rgba, (y * w + bx) * 4, c, k * across, look.color[3]);
        }
    }
}
