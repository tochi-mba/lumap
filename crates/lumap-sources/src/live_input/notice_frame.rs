//! A notification's picture, sized and framed on the banner's band.
//!
//! The picture keeps its own shape and fills most of the band (`picture_scale` of its height,
//! the frame included); a very wide one is fitted whole. Framed, it sits in a dark mat inside a
//! thin frame, the widths taken from the picture's short side by the classic proportions: the
//! frame [`FRAME`] of it, the mat [`MAT`], the mat's bottom [`BOTTOM`] times heavier so the
//! picture sits a little above centre. Picture, mat and frame have concentric rounded corners,
//! and a soft glow in the frame's colour fades from the frame to nothing, so no hard projector
//! edge is left on the wall. The colours are [`notice_colour::frame_colours`]'; the picture is
//! drawn in its own colours under the brightness cap ([`notice_colour::cap_table`]).

use super::notice_colour::{self, FrameColours};
use super::notice_pictures::Picture;
use crate::Frame;
use lumap_core::project::{PictureFrame, PICTURE_SCALE, PICTURE_SCALE_RANGE};

/// The frame's width, as a share of the picture's short side.
pub const FRAME: f32 = 0.04;
/// The mat's width at the top and sides, as a share of the picture's short side.
pub const MAT: f32 = 0.08;
/// How many times the top's width the mat's bottom is.
pub const BOTTOM: f32 = 1.25;
/// The widest the framed picture gets, times its height.
pub const MOST_WIDE: f32 = 3.0;
/// The picture's corners' radius, as a share of its short side.
const ROUND: f32 = 0.05;
/// The glow's strength where it leaves the frame, 0 to 1.
const GLOW: f32 = 0.35;
/// The furthest the glow reaches, in pixels.
const GLOW_MOST: f32 = 14.0;

/// A rounded rectangle, in the band's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// Corner radius.
    pub r: f32,
}

impl Rect {
    /// The signed distance from `(px, py)` to its edge: negative inside.
    #[must_use]
    pub fn distance(&self, px: f32, py: f32) -> f32 {
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        let r = self.r.clamp(0.0, hw.min(hh));
        let qx = (px - self.x - hw).abs() - (hw - r);
        let qy = (py - self.y - hh).abs() - (hh - r);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    }

    /// How much of the pixel centred at `(px, py)` it covers, 0 to 1 (a one-pixel soft edge).
    #[must_use]
    pub fn cover(&self, px: f32, py: f32) -> f32 {
        (0.5 - self.distance(px, py)).clamp(0.0, 1.0)
    }
}

/// Where a picture and its frame go in a box as tall as the band, starting at its left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The box's width in pixels, the glow either side included.
    pub width: u32,
    /// The picture.
    pub picture: Rect,
    /// The mat's outer edge, when framed.
    pub mat: Option<Rect>,
    /// The frame's outer edge, when framed.
    pub outer: Option<Rect>,
    /// How far the glow reaches beyond the frame, in pixels.
    pub glow: f32,
    /// The frame's width, in pixels.
    pub frame_w: f32,
    /// The mat's width at the top and sides, in pixels.
    pub mat_w: f32,
    /// The mat's width at the bottom, in pixels.
    pub mat_bottom: f32,
}

/// The layout for a picture `pw` by `ph` on a band `band` pixels tall.
#[must_use]
pub fn layout(pw: u32, ph: u32, band: u32, look: &PictureFrame) -> Layout {
    #[allow(clippy::cast_precision_loss)]
    let (band, aspect) = (band as f32, pw.max(1) as f32 / ph.max(1) as f32);
    let (lo, hi) = PICTURE_SCALE_RANGE;
    let scale = if look.picture_scale.is_finite() {
        look.picture_scale.clamp(lo, hi)
    } else {
        PICTURE_SCALE
    };
    let (f, m, bm) = if look.frame {
        (FRAME, MAT, MAT * BOTTOM)
    } else {
        (0.0, 0.0, 0.0)
    };
    // Heights and widths as shares of the short side: the picture's height and everything
    // above and below it make the framed height.
    let (vert, horiz) = (2.0 * f + m + bm, 2.0 * f + 2.0 * m);
    let mut outer_h = band * scale;
    let mut pic_h = if aspect >= 1.0 {
        outer_h / (1.0 + vert)
    } else {
        outer_h / (1.0 + aspect * vert)
    };
    let mut pic_w = pic_h * aspect;
    let mut short = pic_w.min(pic_h);
    let mut outer_w = pic_w + short * horiz;
    if outer_w > MOST_WIDE * outer_h {
        // Too wide: all of it a little smaller, in the same proportions.
        let k = MOST_WIDE * outer_h / outer_w;
        outer_h *= k;
        pic_h *= k;
        pic_w *= k;
        short *= k;
        outer_w *= k;
    }
    let glow = if look.frame {
        ((band - outer_h) / 2.0).clamp(0.0, GLOW_MOST)
    } else {
        0.0
    };
    let (frame_w, mat_w, mat_bottom) = (f * short, m * short, bm * short);
    let (left, top) = (glow, (band - outer_h) / 2.0);
    let picture = Rect {
        x: left + frame_w + mat_w,
        y: top + frame_w + mat_w,
        w: pic_w,
        h: pic_h,
        r: ROUND * short,
    };
    let mat = Rect {
        x: left + frame_w,
        y: top + frame_w,
        w: pic_w + 2.0 * mat_w,
        h: pic_h + mat_w + mat_bottom,
        r: picture.r + mat_w,
    };
    let outer = Rect {
        x: left,
        y: top,
        w: outer_w,
        h: outer_h,
        r: mat.r + frame_w,
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (outer_w + 2.0 * glow).ceil().max(1.0) as u32;
    Layout {
        width,
        picture,
        mat: look.frame.then_some(mat),
        outer: look.frame.then_some(outer),
        glow,
        frame_w,
        mat_w,
        mat_bottom,
    }
}

/// A picture laid out for one notification, with its colours when framed.
#[derive(Debug, Clone)]
pub struct Framing {
    /// Where it goes.
    pub layout: Layout,
    /// The frame's, mat's and words' colours; `None` unframed.
    pub colours: Option<FrameColours>,
}

impl Framing {
    /// `picture` on a band `band` tall, by `look`, its frame's colours judged with the picture
    /// under `peak` and, for a grey picture, from `fallback` (the letters' colour, else the
    /// app name's).
    #[must_use]
    pub fn new(
        picture: &Picture,
        band: u32,
        look: &PictureFrame,
        peak: f32,
        fallback: [[f32; 3]; 2],
    ) -> Self {
        let (w, h) = picture.thumb_size();
        let hue = fallback
            .iter()
            .map(|c| notice_colour::lch(notice_colour::from_srgb(*c)))
            .find(|(_, c, _)| *c >= notice_colour::ACHROMATIC)
            .map_or(70.0, |(_, _, h)| h);
        Self {
            layout: layout(w, h, band, look),
            colours: look.frame.then(|| {
                notice_colour::frame_colours(
                    picture.character(),
                    look.frame_harmony,
                    notice_colour::cap_scale(peak),
                    hue,
                )
            }),
        }
    }

    /// The app name's and the words' colours (sRGB) when they follow the frame: the frame's own
    /// and its lifted tint.
    #[must_use]
    pub fn letters(&self) -> Option<([f32; 3], [f32; 3])> {
        self.colours.map(|c| {
            (
                notice_colour::to_srgb(c.frame),
                notice_colour::to_srgb(c.words),
            )
        })
    }
}

fn smoothstep(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `frame` (one of the picture's drawing frames) framed by `f`, over the band's `rgba` (`width`
/// by `height`) with the box's left edge at `x0`: each pixel's colour and coverage go to `put`
/// (pixel index, sRGB colour, coverage), which lays them over the band.
pub fn paint(
    width: u32,
    height: u32,
    f: &Framing,
    frame: &Frame,
    x0: i64,
    peak: f32,
    mut put: impl FnMut(usize, [f32; 3], f32),
) {
    let cap = notice_colour::cap_table(peak);
    let l = &f.layout;
    let framed = match (l.outer, l.mat, f.colours) {
        (Some(o), Some(m), Some(c)) => Some((
            o,
            m,
            notice_colour::to_srgb(c.frame),
            notice_colour::to_srgb(c.mat),
        )),
        _ => None,
    };
    let pic = l.picture;
    for y in 0..height {
        #[allow(clippy::cast_precision_loss)]
        let py = y as f32 + 0.5;
        for x in 0..l.width {
            let px = x0 + i64::from(x);
            if px < 0 || px >= i64::from(width) {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let fx = x as f32 + 0.5;
            let (mut colour, mut alpha) = ([0.0_f32; 3], 0.0_f32);
            if let Some((outer, mat, frame_rgb, mat_rgb)) = framed {
                let d = outer.distance(fx, py);
                let glow = if d > 0.0 && l.glow > 0.0 {
                    GLOW * (1.0 - smoothstep(d / l.glow))
                } else {
                    0.0
                };
                alpha = (0.5 - d).clamp(0.0, 1.0).max(glow);
                colour = mix(frame_rgb, mat_rgb, mat.cover(fx, py));
            }
            let inside = pic.cover(fx, py);
            if inside > 0.0 {
                let (rgb, a) = sample(frame, &pic, fx, py, &cap);
                let k = inside * a;
                if framed.is_some() {
                    colour = mix(colour, rgb, k);
                } else {
                    (colour, alpha) = (rgb, k);
                }
            }
            if alpha <= 0.0 {
                continue;
            }
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let i = ((y * width) as usize + px as usize) * 4;
            put(i, colour, alpha);
        }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The picture's colour (under the cap, sRGB) and alpha at band pixel `(px, py)` inside `pic`,
/// sampled smoothly from `frame`.
fn sample(frame: &Frame, pic: &Rect, px: f32, py: f32, cap: &[u8; 256]) -> ([f32; 3], f32) {
    let (w, h) = (frame.width.max(1), frame.height.max(1));
    #[allow(clippy::cast_precision_loss)]
    let (fw, fh) = (w as f32, h as f32);
    let u = ((px - pic.x) / pic.w.max(1e-3) * fw - 0.5).clamp(0.0, fw - 1.0);
    let v = ((py - pic.y) / pic.h.max(1e-3) * fh - 0.5).clamp(0.0, fh - 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x0, y0) = (u.floor() as u32, v.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    #[allow(clippy::cast_precision_loss)]
    let (tx, ty) = (u - x0 as f32, v - y0 as f32);
    let at = |x: u32, y: u32, k: usize| -> f32 {
        frame
            .rgba
            .get(((y * w + x) * 4) as usize + k)
            .map_or(0.0, |v| f32::from(*v))
    };
    let mut out = [0.0_f32; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let top = at(x0, y0, k) + (at(x1, y0, k) - at(x0, y0, k)) * tx;
        let bottom = at(x0, y1, k) + (at(x1, y1, k) - at(x0, y1, k)) * tx;
        *o = top + (bottom - top) * ty;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rgb = [0, 1, 2].map(|k| f32::from(cap[out[k].round().clamp(0.0, 255.0) as usize]) / 255.0);
    (rgb, out[3] / 255.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::cast_precision_loss, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::sequence::Clip;
    use std::sync::Arc;

    fn look() -> PictureFrame {
        PictureFrame::default()
    }

    #[test]
    fn the_frame_and_mat_follow_the_short_side_and_weigh_the_bottom() {
        for (pw, ph) in [(320, 160), (160, 160), (90, 160)] {
            let l = layout(pw, ph, 160, &look());
            let short = l.picture.w.min(l.picture.h);
            assert!((l.frame_w - FRAME * short).abs() < 1e-3, "{pw}x{ph}");
            assert!((l.mat_w - MAT * short).abs() < 1e-3);
            assert!((l.mat_bottom - BOTTOM * l.mat_w).abs() < 1e-3);
            assert!(l.mat_bottom > l.mat_w, "bottom-weighted");
            let outer = l.outer.unwrap();
            let mat = l.mat.unwrap();
            // The framed picture is picture_scale of the band, the picture's shape kept.
            assert!((outer.h - 160.0 * PICTURE_SCALE).abs() < 1e-3, "{pw}x{ph}");
            assert!((l.picture.w / l.picture.h - pw as f32 / ph as f32).abs() < 1e-4);
            // Mat inside frame, picture inside mat, the bottom mat below the picture.
            let below = mat.y + mat.h - (l.picture.y + l.picture.h);
            assert!((below - l.mat_bottom).abs() < 1e-3);
            assert!((l.picture.y - mat.y - l.mat_w).abs() < 1e-3);
            assert!((mat.x - outer.x - l.frame_w).abs() < 1e-3);
            assert!((outer.y + outer.h - mat.y - mat.h - l.frame_w).abs() < 1e-3);
            // Concentric corners.
            assert!((mat.r - l.picture.r - l.mat_w).abs() < 1e-4);
            assert!((outer.r - mat.r - l.frame_w).abs() < 1e-4);
            // The glow fits in the band above and below.
            assert!(l.glow > 0.0 && outer.y >= l.glow - 1e-3);
            assert_eq!(l.width, (outer.w + 2.0 * l.glow).ceil() as u32);
        }
    }

    #[test]
    fn the_picture_is_bigger_than_the_old_thumbnail_and_wide_ones_are_fitted() {
        let unframed = PictureFrame {
            frame: false,
            ..look()
        };
        let l = layout(160, 160, 160, &unframed);
        assert!((l.picture.h - 160.0 * PICTURE_SCALE).abs() < 1e-3);
        assert!(l.picture.h > 128.0, "taller than the old 128 px thumbnail");
        assert!(l.outer.is_none() && l.mat.is_none() && l.glow == 0.0);
        let framed = layout(160, 160, 160, &look());
        assert!(framed.picture.h > 110.0, "most of the band even framed");
        // A panorama is fitted whole, a little shorter, never cropped.
        let wide = layout(1000, 100, 160, &look());
        let outer = wide.outer.unwrap();
        assert!((outer.w - MOST_WIDE * framed.outer.unwrap().h).abs() < 1e-2);
        assert!(outer.h < framed.outer.unwrap().h);
        assert!((wide.picture.w / wide.picture.h - 10.0).abs() < 1e-3);
        // A bigger scale, a bigger picture.
        let big = layout(
            160,
            160,
            160,
            &PictureFrame {
                picture_scale: 1.0,
                ..look()
            },
        );
        assert!(big.picture.h > framed.picture.h);
        let silly = layout(
            160,
            160,
            160,
            &PictureFrame {
                picture_scale: f32::NAN,
                ..look()
            },
        );
        assert_eq!(silly, framed);
    }

    fn solid(rgb: [u8; 3], w: u32, h: u32) -> Picture {
        let frame = Arc::new(Frame::solid(w, h, [rgb[0], rgb[1], rgb[2], 255]));
        Picture::from_clip(Clip::with_delays(vec![frame], &[1.0]))
    }

    /// Paints into a band and returns its pixels as straight colour and coverage.
    fn draw(p: &Picture, look: PictureFrame, peak: f32) -> (Framing, Vec<([f32; 3], f32)>) {
        let f = Framing::new(p, 160, &look, peak, [[1.0, 1.0, 1.0], [1.0, 0.72, 0.3]]);
        let w = f.layout.width;
        let mut out = vec![([0.0; 3], 0.0); (w * 160) as usize];
        paint(w, 160, &f, &p.thumb().frames[0], 0, peak, |i, c, a| {
            out[i / 4] = (c, a);
        });
        (f, out)
    }

    #[test]
    fn the_picture_is_its_own_colour_and_the_frame_its_harmony() {
        let red = solid([210, 30, 30], 200, 160);
        let (f, px) = draw(&red, look(), 1.0);
        let w = f.layout.width;
        let centre = |x: f32, y: f32| px[(y as u32 * w + x as u32) as usize];
        let pic = f.layout.picture;
        let (c, a) = centre(pic.x + pic.w / 2.0, pic.y + pic.h / 2.0);
        assert!((a - 1.0).abs() < 1e-6);
        assert!(
            c[0] > 0.7 && c[1] < 0.2 && c[2] < 0.2,
            "red, not tinted: {c:?}"
        );
        // The letters' colour does not touch it.
        let blue_letters = Framing::new(&red, 160, &look(), 1.0, [[0.1, 0.2, 1.0], [1.0; 3]]);
        let middle = ((pic.y + pic.h / 2.0) as u32 * w + (pic.x + pic.w / 2.0) as u32) as usize;
        let mut seen = [0.0_f32; 3];
        paint(
            w,
            160,
            &blue_letters,
            &red.thumb().frames[0],
            0,
            1.0,
            |i, c, _| {
                if i / 4 == middle {
                    seen = c;
                }
            },
        );
        assert_eq!(seen, c);
        // The frame, at the middle of its left side, is the complement of red.
        let outer = f.layout.outer.unwrap();
        let (fc, fa) = centre(outer.x + f.layout.frame_w / 2.0, outer.y + outer.h / 2.0);
        assert!((fa - 1.0).abs() < 1e-6);
        let (_, _, fh) = notice_colour::lch(notice_colour::from_srgb(fc));
        let rh = notice_colour::lch(notice_colour::from_rgb8([210, 30, 30])).2;
        assert!(
            notice_colour::hue_distance(fh, rh + 180.0) < 3.0,
            "{fh} {rh}"
        );
        // The mat is dark; the glow fades to nothing at the box's edge.
        let mat = f.layout.mat.unwrap();
        let (mc, _) = centre(mat.x + f.layout.mat_w / 2.0, mat.y + mat.h / 2.0);
        assert!(mc.iter().all(|v| *v < 0.25), "{mc:?}");
        let (_, near) = centre(outer.x - 0.6, outer.y + outer.h / 2.0);
        let (_, far) = centre(0.0, outer.y + outer.h / 2.0);
        assert!(near > 0.2 && far < 0.02, "{near} {far}");
        // The words follow the frame's hue, lifted.
        let (app, words) = f.letters().unwrap();
        assert_eq!(app, fc, "the app's name in the frame's colour");
        let wl = notice_colour::from_srgb(words)[0];
        assert!(wl > notice_colour::from_srgb(app)[0]);
    }

    #[test]
    fn the_cap_holds_a_white_photo_and_keeps_a_colour_s_hue() {
        let white = solid([255, 255, 255], 160, 160);
        let unframed = PictureFrame {
            frame: false,
            ..look()
        };
        let (f, px) = draw(&white, unframed, 0.6);
        let pic = f.layout.picture;
        let (c, _) =
            px[((pic.y + pic.h / 2.0) as u32 * f.layout.width + (pic.w / 2.0) as u32) as usize];
        assert!(
            c.iter().all(|v| (v - 0.6).abs() < 0.01),
            "held at the cap: {c:?}"
        );
        let teal = solid([30, 170, 160], 160, 160);
        let (f, px) = draw(&teal, unframed, 0.5);
        let pic = f.layout.picture;
        let (c, _) =
            px[((pic.y + pic.h / 2.0) as u32 * f.layout.width + (pic.w / 2.0) as u32) as usize];
        let shown = notice_colour::lch(notice_colour::from_srgb(c)).2;
        let own = notice_colour::lch(notice_colour::from_rgb8([30, 170, 160])).2;
        assert!(
            notice_colour::hue_distance(shown, own) < 2.0,
            "{shown} {own}"
        );
        assert!(
            f.letters().is_none(),
            "unframed: the words keep their own colour"
        );
    }
}
