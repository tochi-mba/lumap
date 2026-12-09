//! A banner of the computer's notifications: each new one scrolls across in large letters on a
//! dark band, the app's name in amber first, then what it says. Clear while there is nothing to
//! show, so it can sit over any other piece. The words come from
//! [`crate::live_input::notices`].

use crate::live_input::notices::{self, Notice};
use crate::{Frame, FrameSource};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use lumap_core::project::SourceKind;
use std::collections::VecDeque;
use std::sync::Arc;

/// The band's height in pixels; its width is this times the look's `wide`, so the letters keep
/// their shape on a long, thin place (a door's top rail) as on a squarer one.
pub const HEIGHT: u32 = 160;
/// The letters' height, as a share of the band's.
const LETTERS: f32 = 0.58;
/// How long the band takes to come and go, in seconds.
const FADE: f64 = 0.4;
/// The band's darkness, 0 to 1: dark enough that the words read over a bright picture.
const BAND: f32 = 0.82;
/// The app's name: amber.
const APP: [f32; 3] = [1.0, 0.72, 0.3];
/// The most waiting: a flood of notifications only shows the newest.
const WAITING: usize = 6;

static FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");

/// How the banner looks and moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Band heights a second.
    pub speed: f32,
    /// The words' colour.
    pub color: [f32; 4],
    /// How many times each goes across.
    pub passes: u32,
    /// How many times as wide as tall.
    pub wide: f32,
}

impl Look {
    /// The band's width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        let wide = if self.wide.is_finite() {
            self.wide.clamp(1.0, 32.0)
        } else {
            4.0
        };
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let w = (HEIGHT as f32 * wide).round() as u32;
        w
    }
}

impl Look {
    /// The look a source kind asks for, if it is a banner.
    #[must_use]
    pub fn of(kind: &SourceKind) -> Option<Self> {
        match kind {
            SourceKind::Notifications {
                speed,
                color,
                passes,
                wide,
            } => Some(Self {
                speed: *speed,
                color: *color,
                passes: *passes,
                wide: *wide,
            }),
            _ => None,
        }
    }
}

/// The words of one notification, laid out once: a coverage mask the height of the band and
/// as wide as the words, and which columns are the app's name.
struct Strip {
    width: u32,
    /// Coverage 0..255, `width * HEIGHT`.
    mask: Vec<u8>,
    /// Columns before this are the app's name.
    app_until: u32,
}

struct Showing {
    strip: Strip,
    started: f64,
    passes_left: u32,
}

/// The banner source.
pub struct BannerSource {
    look: Look,
    seen: u64,
    waiting: VecDeque<Notice>,
    showing: Option<Showing>,
    empty: Arc<Frame>,
    font: Option<FontRef<'static>>,
}

impl BannerSource {
    /// A banner that shows notifications from now on (none that came before it opened).
    #[must_use]
    pub fn new(look: Look) -> Self {
        Self {
            look,
            seen: notices::newest(),
            waiting: VecDeque::new(),
            showing: None,
            empty: empty(look.width()),
            font: font(),
        }
    }

    fn take_new(&mut self) {
        for n in notices::since(self.seen) {
            self.seen = self.seen.max(n.seq);
            self.waiting.push_back(n);
        }
        while self.waiting.len() > WAITING {
            self.waiting.pop_front();
        }
    }

    /// The band's offset at `t`: where the words' left edge is, in pixels.
    fn offset(&self, s: &Showing, t: f64) -> f64 {
        f64::from(self.look.width())
            - (t - s.started) * f64::from(self.look.speed.max(0.1)) * f64::from(HEIGHT)
    }
}

/// The banner's font, if it loads.
pub(crate) fn font() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(FONT).ok()
}

/// How far the app's name and the whole line reach, in pixels: `(app, total)`.
fn measure(font: &FontRef<'_>, app: &str, text: &str) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let px = HEIGHT as f32 * LETTERS;
    let scaled = font.as_scaled(PxScale::from(px));
    let advance = |s: &str| -> f32 {
        let mut w = 0.0;
        let mut prev = None;
        for c in s.chars() {
            let id = scaled.glyph_id(c);
            if let Some(p) = prev {
                w += scaled.kern(p, id);
            }
            w += scaled.h_advance(id);
            prev = Some(id);
        }
        w
    };
    let app_w = if app.is_empty() {
        0.0
    } else {
        advance(app) + px * 0.9
    };
    (app_w, app_w + advance(text) + px)
}

/// How long one notification takes to go across once, in seconds: from its first letter
/// coming in on the right to its last leaving on the left. Without the font (it is built in, so
/// never in practice) a guess from the number of letters.
#[must_use]
pub fn crossing(look: &Look, font: Option<&FontRef<'_>>, n: &Notice) -> f64 {
    let text = words(n);
    #[allow(clippy::cast_precision_loss)]
    let strip = match font {
        Some(f) => f64::from(measure(f, &n.app, &text).1.ceil().max(1.0)),
        None => {
            (n.app.chars().count() + text.chars().count() + 2) as f64 * 0.55 * f64::from(HEIGHT)
        }
    };
    (f64::from(look.width()) + strip) / (f64::from(look.speed.max(0.1)) * f64::from(HEIGHT))
}

/// Lays out `app` then `text` in one line.
fn lay_out(font: &FontRef<'_>, app: &str, text: &str) -> Strip {
    #[allow(clippy::cast_precision_loss)]
    let px = HEIGHT as f32 * LETTERS;
    let scale = PxScale::from(px);
    let scaled = font.as_scaled(scale);
    let (app_w, total) = measure(font, app, text);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (total.ceil() as u32).max(1);
    let mut mask = vec![0u8; (width * HEIGHT) as usize];
    #[allow(clippy::cast_precision_loss)]
    let baseline = (HEIGHT as f32 + scaled.ascent() + scaled.descent()) / 2.0;
    let mut draw = |s: &str, x0: f32| {
        let mut x = x0;
        let mut prev = None;
        for c in s.chars() {
            let id = scaled.glyph_id(c);
            if let Some(p) = prev {
                x += scaled.kern(p, id);
            }
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, baseline));
            x += scaled.h_advance(id);
            prev = Some(id);
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    #[allow(clippy::cast_possible_truncation)]
                    let (px, py) = (
                        b.min.x as i64 + i64::from(gx),
                        b.min.y as i64 + i64::from(gy),
                    );
                    if px >= 0 && py >= 0 && px < i64::from(width) && py < i64::from(HEIGHT) {
                        #[allow(clippy::cast_sign_loss)]
                        let i = (py as u32 * width + px as u32) as usize;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let v = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
                        mask[i] = mask[i].max(v);
                    }
                });
            }
        }
    };
    draw(app, 0.0);
    draw(text, app_w);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let app_until = app_w.max(0.0) as u32;
    Strip {
        width,
        mask,
        app_until,
    }
}

/// What a notification says on one line.
pub(crate) fn words(n: &Notice) -> String {
    let mut s = n.title.clone();
    if !n.body.is_empty() {
        s.push_str("  \u{2014}  ");
        s.push_str(&n.body);
    }
    s
}

fn empty(width: u32) -> Arc<Frame> {
    Arc::new(Frame {
        width,
        height: HEIGHT,
        rgba: vec![0; (width * HEIGHT * 4) as usize],
    })
}

/// The frame, `width` wide: the band at `fade` (0..1) with the strip's left edge at `x`.
fn paint(strip: &Strip, width: u32, x: f64, fade: f32, color: [f32; 4]) -> Frame {
    let (w, h) = (width as usize, HEIGHT as usize);
    let mut rgba = vec![0u8; w * h * 4];
    #[allow(clippy::cast_precision_loss)]
    for y in 0..h {
        // Soft top and bottom rows, so the band has no hard edge.
        let edge = ((y.min(h - 1 - y) as f32) / 10.0).min(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let band = (BAND * fade * edge * 255.0).round() as u8;
        for px in 0..w {
            let i = (y * w + px) * 4;
            rgba[i + 3] = band;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let x0 = x.floor() as i64;
    for y in 0..h {
        for sx in 0..strip.width as usize {
            #[allow(clippy::cast_possible_wrap)]
            let px = x0 + sx as i64;
            if px < 0 || px >= w as i64 {
                continue;
            }
            let cov = strip.mask[y * strip.width as usize + sx];
            if cov == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let a = f32::from(cov) / 255.0 * fade;
            #[allow(clippy::cast_possible_truncation)]
            let c = if (sx as u32) < strip.app_until {
                [APP[0], APP[1], APP[2]]
            } else {
                [color[0], color[1], color[2]]
            };
            #[allow(clippy::cast_sign_loss)]
            let i = (y * w + px as usize) * 4;
            // Over the dark band: colour weighted by coverage, alpha the larger of the two.
            let under = f32::from(rgba[i + 3]) / 255.0;
            let out_a = a + under * (1.0 - a);
            for k in 0..3 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    rgba[i + k] =
                        ((c[k] * a / out_a.max(1e-6)).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                rgba[i + 3] = (out_a * color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    Frame {
        width,
        height: HEIGHT,
        rgba,
    }
}

impl FrameSource for BannerSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.take_new();
        if self.showing.is_none() {
            let font = self.font.as_ref()?;
            if let Some(n) = self.waiting.pop_front() {
                self.showing = Some(Showing {
                    strip: lay_out(font, &n.app, &words(&n)),
                    started: t,
                    passes_left: self.look.passes.max(1),
                });
            }
        }
        let Some(s) = &self.showing else {
            return Some(self.empty.clone());
        };
        let x = self.offset(s, t);
        if x + f64::from(s.strip.width) < 0.0 {
            // Gone off the left: again, the next one, or nothing.
            let mut s = self.showing.take()?;
            s.passes_left = s.passes_left.saturating_sub(1);
            if s.passes_left > 0 && self.waiting.is_empty() {
                s.started = t;
                self.showing = Some(s);
            }
            return self.frame(t);
        }
        // The band fades in as the words start and out as the last pass leaves.
        let since = t - s.started;
        let left = (x + f64::from(s.strip.width))
            / (f64::from(self.look.speed.max(0.1)) * f64::from(HEIGHT));
        let last = s.passes_left <= 1 || !self.waiting.is_empty();
        let mut fade = (since / FADE).min(1.0);
        if last {
            fade = fade.min((left / FADE).min(1.0));
        }
        #[allow(clippy::cast_possible_truncation)]
        let fade = fade.clamp(0.0, 1.0) as f32;
        Some(Arc::new(paint(
            &s.strip,
            self.look.width(),
            x,
            fade,
            self.look.color,
        )))
    }
    fn is_live(&self) -> bool {
        true
    }
    fn configure(&mut self, kind: &SourceKind) {
        if let Some(look) = Look::of(kind) {
            if look.width() != self.look.width() {
                self.empty = empty(look.width());
            }
            self.look = look;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            speed: 4.0,
            color: [1.0; 4],
            passes: 1,
            wide: 4.0,
        }
    }

    fn alpha_sum(f: &Frame) -> u64 {
        f.rgba.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    #[test]
    fn words_are_laid_out_with_the_app_first() {
        let font = FontRef::try_from_slice(FONT).unwrap();
        let s = lay_out(&font, "Mail", "Hello there");
        assert!(s.app_until > 0 && s.app_until < s.width);
        assert!(s.mask.iter().any(|v| *v > 200), "letters are drawn solid");
        let bare = lay_out(&font, "", "Hello there");
        assert_eq!(bare.app_until, 0);
        assert!(bare.width < s.width);
    }

    #[test]
    fn a_crossing_is_the_band_and_the_words_at_the_speed() {
        let font = font().unwrap();
        let n = Notice {
            seq: 1,
            app: "Mail".into(),
            title: "Hello".into(),
            body: "there".into(),
        };
        let strip = lay_out(&font, &n.app, &words(&n));
        let want = f64::from(look().width() + strip.width) / (4.0 * f64::from(HEIGHT));
        assert!((crossing(&look(), Some(&font), &n) - want).abs() < 1e-9);
        assert!(crossing(&look(), None, &n) > 0.0);
    }

    #[test]
    fn a_notice_scrolls_across_once_and_the_band_goes_clear() {
        let mut b = BannerSource::new(look());
        let first = b.frame(0.0).unwrap();
        assert_eq!(alpha_sum(&first), 0, "nothing new: clear");
        notices::push("Test", "A long enough line to see", "and some more");
        let start = b.frame(10.0).unwrap();
        let mid = b.frame(11.0).unwrap();
        assert!(alpha_sum(&mid) > alpha_sum(&start), "the band fades in");
        // Long after it has gone by, the banner is clear again.
        let end = b.frame(400.0).unwrap();
        assert_eq!(alpha_sum(&end), 0);
        assert!(b.showing.is_none());
    }

    #[test]
    fn the_look_follows_the_source_kind() {
        let kind = SourceKind::Notifications {
            speed: 1.5,
            color: [0.5; 4],
            passes: 3,
            wide: 12.0,
        };
        let mut b = BannerSource::new(look());
        b.configure(&kind);
        assert_eq!(b.look, Look::of(&kind).unwrap());
        assert_eq!(
            b.frame(0.0).unwrap().width,
            HEIGHT * 12,
            "the band takes its new shape"
        );
        assert!(Look::of(&SourceKind::Solid { color: [1.0; 4] }).is_none());
    }
}
