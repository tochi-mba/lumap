//! A banner of the computer's notifications: each new one scrolls across in large letters on a
//! dark band, the app's name in amber first, then what it says. Clear while there is nothing to
//! show, so it can sit over any other piece. The words come from
//! [`crate::live_input::notices`].
//!
//! A notification that carries a picture (a message's photo or GIF) has it at the head of its
//! words, filling most of the band's height in its own shape and travelling with them on every
//! pass, a GIF playing as it goes. It is shown in its own colours, held under its brightness
//! cap so a white photo cannot light the room, and framed in colours taken from it (see
//! [`crate::live_input::notice_frame`]); the words take the frame's colour family. It fades
//! in and out with the words. `images` off shows the words alone.

use crate::live_input::notice_frame::{self, Framing};
use crate::live_input::notice_pictures::Picture;
use crate::live_input::notices::{self, Notice};
use crate::{Frame, FrameSource};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use lumap_core::project::{PictureFrame, SourceKind};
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
/// The space between a picture and the words, in pixels.
const PICTURE_GAP: u32 = 36;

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
    /// Whether pictures are shown.
    pub images: bool,
    /// The brightest a picture gets, 0 to 1.
    pub image_peak: f32,
    /// How a picture is sized and framed.
    pub picture: PictureFrame,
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
                images,
                image_peak,
                picture,
            } => Some(Self {
                speed: *speed,
                color: *color,
                passes: *passes,
                wide: *wide,
                images: *images,
                image_peak: *image_peak,
                picture: *picture,
            }),
            _ => None,
        }
    }
}

/// One notification, laid out once: its picture (if shown), then a coverage mask the height of
/// the band and as wide as the words, and which columns are the app's name.
struct Strip {
    /// The whole width: the picture, its gap and the words.
    width: u32,
    /// Where the words begin.
    text_x: u32,
    /// The words' width.
    text_w: u32,
    /// Coverage 0..255, `text_w * HEIGHT`.
    mask: Vec<u8>,
    /// The words' columns before this are the app's name.
    app_until: u32,
    /// The picture at the head, if shown, and where it and its frame go.
    picture: Option<(Picture, Framing)>,
    /// The app name's and the words' colours when they follow the picture's frame.
    letters: Option<([f32; 3], [f32; 3])>,
}

struct Showing {
    strip: Strip,
    started: f64,
    /// When it first came, for a GIF's clock (which carries on over passes).
    born: f64,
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

/// The picture a notification shows on this band: none when pictures are off.
fn shown<'a>(look: &Look, n: &'a Notice) -> Option<&'a Picture> {
    n.picture.as_ref().filter(|_| look.images)
}

/// How far a picture reaches ahead of the words, its frame, glow and gap included; 0 without
/// one.
fn lead(look: &Look, picture: Option<&Picture>) -> u32 {
    picture.map_or(0, |p| {
        let (w, h) = p.thumb_size();
        notice_frame::layout(w, h, HEIGHT, &look.picture).width + PICTURE_GAP
    })
}

/// How long one notification takes to go across once, in seconds: from its picture or first
/// letter coming in on the right to its last letter leaving on the left. Without the font (it
/// is built in, so never in practice) a guess from the number of letters.
#[must_use]
pub fn crossing(look: &Look, font: Option<&FontRef<'_>>, n: &Notice) -> f64 {
    let text = words(n);
    #[allow(clippy::cast_precision_loss)]
    let words = match font {
        Some(f) => f64::from(measure(f, &n.app, &text).1.ceil().max(1.0)),
        None => {
            (n.app.chars().count() + text.chars().count() + 2) as f64 * 0.55 * f64::from(HEIGHT)
        }
    };
    let strip = f64::from(lead(look, shown(look, n))) + words;
    (f64::from(look.width()) + strip) / (f64::from(look.speed.max(0.1)) * f64::from(HEIGHT))
}

/// Lays out the picture (if any) as `look` frames it, then `app` then `text` in one line.
fn lay_out(
    font: &FontRef<'_>,
    look: &Look,
    app: &str,
    text: &str,
    picture: Option<&Picture>,
) -> Strip {
    #[allow(clippy::cast_precision_loss)]
    let px = HEIGHT as f32 * LETTERS;
    let scale = PxScale::from(px);
    let scaled = font.as_scaled(scale);
    let (app_w, total) = measure(font, app, text);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (total.ceil().max(1.0) as u32).max(1);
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
    let text_x = lead(look, picture);
    let picture = picture.map(|p| {
        let letters = [look.color[0], look.color[1], look.color[2]];
        let framing = Framing::new(p, HEIGHT, &look.picture, look.image_peak, [letters, APP]);
        (p.clone(), framing)
    });
    let letters = picture
        .as_ref()
        .filter(|_| look.picture.text_follows_frame)
        .and_then(|(_, f)| f.letters());
    Strip {
        width: text_x + width,
        text_x,
        text_w: width,
        mask,
        app_until,
        picture,
        letters,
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

/// Lays `c` at coverage `a` over the dark band at pixel `i` (`opacity` the look's alpha).
fn over(rgba: &mut [u8], i: usize, c: [f32; 3], a: f32, opacity: f32) {
    let under = f32::from(rgba[i + 3]) / 255.0;
    let out_a = a + under * (1.0 - a);
    for k in 0..3 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            rgba[i + k] = ((c[k] * a / out_a.max(1e-6)).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        rgba[i + 3] = (out_a * opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// The strip's picture at `age` seconds (a GIF loops) in its frame, under `peak`, over the
/// band with its box's left edge at `x0`.
fn paint_picture(
    rgba: &mut [u8],
    width: u32,
    (picture, framing): &(Picture, Framing),
    x0: i64,
    m: &Moment,
    look: &Look,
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
    notice_frame::paint(width, HEIGHT, framing, f, x0, look.image_peak, |i, c, a| {
        over(rgba, i, c, a * m.fade, look.color[3]);
    });
}

/// How the band is drawn at one moment.
struct Moment {
    /// The strip's left edge, in pixels.
    x: f64,
    /// The band's fade, 0 to 1.
    fade: f32,
    /// How long the picture has been showing, for a GIF.
    age: f64,
}

/// The frame, `width` wide: the band at the moment's fade with the strip's left edge at its x.
fn paint(strip: &Strip, width: u32, m: &Moment, look: &Look) -> Frame {
    let (x, fade, color) = (m.x, m.fade, look.color);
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
    if let Some(p) = &strip.picture {
        paint_picture(&mut rgba, width, p, x0, m, look);
    }
    let (app, words) = strip
        .letters
        .unwrap_or((APP, [color[0], color[1], color[2]]));
    let x0 = x0 + i64::from(strip.text_x);
    for y in 0..h {
        for sx in 0..strip.text_w as usize {
            #[allow(clippy::cast_possible_wrap)]
            let px = x0 + sx as i64;
            if px < 0 || px >= w as i64 {
                continue;
            }
            let cov = strip.mask[y * strip.text_w as usize + sx];
            if cov == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let a = f32::from(cov) / 255.0 * fade;
            #[allow(clippy::cast_possible_truncation)]
            let c = if (sx as u32) < strip.app_until {
                app
            } else {
                words
            };
            #[allow(clippy::cast_sign_loss)]
            let i = (y * w + px as usize) * 4;
            // Over the dark band: colour weighted by coverage, alpha the larger of the two.
            over(&mut rgba, i, c, a, color[3]);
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
                    strip: lay_out(font, &self.look, &n.app, &words(&n), shown(&self.look, &n)),
                    started: t,
                    born: t,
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
        let moment = Moment {
            x,
            fade,
            age: t - s.born,
        };
        Some(Arc::new(paint(
            &s.strip,
            self.look.width(),
            &moment,
            &self.look,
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
            images: true,
            image_peak: 0.5,
            picture: PictureFrame::default(),
        }
    }

    /// A made-up picture: `values` frames of one colour each, a tenth of a second apiece.
    fn picture_of(values: &[[u8; 3]], w: u32, h: u32) -> Picture {
        let frames: Vec<Arc<Frame>> = values
            .iter()
            .map(|v| Arc::new(Frame::solid(w, h, [v[0], v[1], v[2], 255])))
            .collect();
        let delays = vec![0.1; frames.len()];
        Picture::from_clip(crate::sequence::Clip::with_delays(frames, &delays))
    }

    /// A made-up grey picture.
    fn picture(values: &[u8], w: u32, h: u32) -> Picture {
        let colours: Vec<[u8; 3]> = values.iter().map(|v| [*v; 3]).collect();
        picture_of(&colours, w, h)
    }

    fn notice(picture: Option<Picture>) -> Notice {
        Notice {
            seq: 1,
            app: "Mail".into(),
            title: "Hello".into(),
            body: "there".into(),
            picture,
        }
    }

    /// The pixel at (`x`, the band's middle row).
    fn middle(f: &Frame, x: u32) -> [u8; 4] {
        let i = ((HEIGHT / 2 * f.width + x) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
    }

    fn at(x: f64, age: f64) -> Moment {
        Moment { x, fade: 1.0, age }
    }

    /// The column at the middle of a strip's picture.
    fn picture_middle(s: &Strip) -> u32 {
        let pic = s.picture.as_ref().unwrap().1.layout.picture;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x = (pic.x + pic.w / 2.0) as u32;
        x
    }

    #[test]
    fn a_framed_picture_leads_the_words_and_the_crossing_waits_for_it() {
        let font = font().unwrap();
        let pic = picture(&[255], 300, 200);
        let with = notice(Some(pic.clone()));
        let bare = notice(None);
        let s = lay_out(
            &font,
            &look(),
            &with.app,
            &words(&with),
            shown(&look(), &with),
        );
        let plain = lay_out(&font, &look(), &bare.app, &words(&bare), None);
        let framing = &s.picture.as_ref().unwrap().1;
        let outer = framing.layout.outer.unwrap();
        assert_eq!(
            s.text_x,
            framing.layout.width + PICTURE_GAP,
            "the picture, its frame and glow come first"
        );
        assert!(
            f64::from(framing.layout.width)
                >= f64::from(outer.w) + 2.0 * f64::from(framing.layout.glow),
            "the crossing counts the frame and its glow"
        );
        assert!(
            framing.layout.picture.h > 110.0,
            "most of the band's height"
        );
        assert_eq!(s.width, plain.width + s.text_x);
        let want = f64::from(look().width() + s.width) / (4.0 * f64::from(HEIGHT));
        assert!((crossing(&look(), Some(&font), &with) - want).abs() < 1e-9);
        let longer = crossing(&look(), Some(&font), &with) - crossing(&look(), Some(&font), &bare);
        assert!((longer - f64::from(s.text_x) / (4.0 * f64::from(HEIGHT))).abs() < 1e-9);
        // Unframed it is narrower, and the crossing shorter.
        let mut bare_look = look();
        bare_look.picture.frame = false;
        assert!(crossing(&bare_look, Some(&font), &with) < crossing(&look(), Some(&font), &with));
        // A white photo is held at the cap.
        let f = paint(&s, look().width(), &at(0.0, 0.0), &look());
        let px = middle(&f, picture_middle(&s));
        assert!(
            px[0] <= 130 && px[0] >= 124 && px[0] == px[2],
            "a white photo is held at the cap: {px:?}"
        );
        // It fades with the words.
        let faded = paint(
            &s,
            look().width(),
            &Moment {
                fade: 0.25,
                ..at(0.0, 0.0)
            },
            &look(),
        );
        assert!(middle(&faded, picture_middle(&s))[3] < middle(&f, picture_middle(&s))[3]);
    }

    #[test]
    fn a_picture_keeps_its_own_colours_and_the_words_follow_its_frame() {
        let font = font().unwrap();
        let red = notice(Some(picture_of(&[[220, 30, 30]], 200, 160)));
        let mut amber = look();
        amber.color = [1.0, 0.5, 0.0, 1.0];
        amber.image_peak = 1.0;
        let s = lay_out(&font, &amber, &red.app, &words(&red), shown(&amber, &red));
        let f = paint(&s, amber.width(), &at(0.0, 0.0), &amber);
        let px = middle(&f, picture_middle(&s));
        assert!(
            px[0] > 180 && px[1] < 60 && px[2] < 60,
            "red, not tinted by the amber letters: {px:?}"
        );
        // The words are drawn in the frame's family, not amber.
        let (app, words_rgb) = s.letters.unwrap();
        let framing = &s.picture.as_ref().unwrap().1;
        assert_eq!(Some((app, words_rgb)), framing.letters());
        assert!(
            words_rgb[2] > 0.5,
            "a cool tint, the complement of red: {words_rgb:?}"
        );
        let mut own = amber;
        own.picture.text_follows_frame = false;
        let s = lay_out(&font, &own, &red.app, &words(&red), shown(&own, &red));
        assert!(s.letters.is_none(), "the letters keep their own colour");
        let mut unframed = amber;
        unframed.picture.frame = false;
        let s = lay_out(
            &font,
            &unframed,
            &red.app,
            &words(&red),
            shown(&unframed, &red),
        );
        assert!(s.letters.is_none(), "no frame, no frame colour");
    }

    #[test]
    fn pictures_off_draw_none_and_take_no_time() {
        let font = font().unwrap();
        let mut off = look();
        off.images = false;
        let with = notice(Some(picture(&[255], 160, 160)));
        let bare = notice(None);
        assert!(
            (crossing(&off, Some(&font), &with) - crossing(&off, Some(&font), &bare)).abs() < 1e-12
        );
        let s = lay_out(&font, &off, &with.app, &words(&with), shown(&off, &with));
        assert_eq!(s.text_x, 0);
        assert!(s.picture.is_none() && s.letters.is_none());
        let plain = lay_out(&font, &off, &bare.app, &words(&bare), None);
        let a = paint(&s, off.width(), &at(0.0, 0.0), &off);
        let b = paint(&plain, off.width(), &at(0.0, 0.0), &off);
        assert_eq!(a.rgba, b.rgba, "exactly as without a picture");
        // And the words are the letters' own colour and the app's amber, as before pictures.
        let row = (HEIGHT / 2 * plain.text_w) as usize;
        let x = (0..plain.app_until)
            .find(|x| plain.mask[row + *x as usize] == 255)
            .unwrap();
        let p = middle(&b, x);
        assert_eq!([p[0], p[1], p[2]], [255, 184, 77], "amber app name");
    }

    #[test]
    fn a_gif_plays_as_it_goes_by() {
        let font = font().unwrap();
        let gif = notice(Some(picture(&[40, 250], 128, 128)));
        let s = lay_out(&font, &look(), &gif.app, &words(&gif), shown(&look(), &gif));
        let x = picture_middle(&s);
        let first = middle(&paint(&s, look().width(), &at(0.0, 0.05), &look()), x);
        let second = middle(&paint(&s, look().width(), &at(0.0, 0.15), &look()), x);
        let again = middle(&paint(&s, look().width(), &at(0.0, 0.25), &look()), x);
        assert!(second[0] > first[0], "{first:?} then {second:?}");
        assert_eq!(again, first, "and loops");
        // And it travels with the words: further on, it is further left.
        let still = paint(&s, look().width(), &at(0.0, 0.15), &look());
        // Moved on until column x shows the middle of the gap between picture and words.
        let gap = f64::from(s.text_x - PICTURE_GAP / 2) - f64::from(x);
        let moved = paint(&s, look().width(), &at(-gap, 0.15), &look());
        assert!(middle(&still, x)[0] > 100, "the picture is at its middle");
        assert_eq!(middle(&moved, x)[0], 0, "and then the gap after it");
    }

    fn alpha_sum(f: &Frame) -> u64 {
        f.rgba.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    #[test]
    fn words_are_laid_out_with_the_app_first() {
        let font = FontRef::try_from_slice(FONT).unwrap();
        let s = lay_out(&font, &look(), "Mail", "Hello there", None);
        assert!(s.app_until > 0 && s.app_until < s.width);
        assert!(s.mask.iter().any(|v| *v > 200), "letters are drawn solid");
        let bare = lay_out(&font, &look(), "", "Hello there", None);
        assert_eq!(bare.app_until, 0);
        assert!(bare.width < s.width);
    }

    #[test]
    fn a_crossing_is_the_band_and_the_words_at_the_speed() {
        let font = font().unwrap();
        let n = notice(None);
        let strip = lay_out(&font, &look(), &n.app, &words(&n), None);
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
            images: false,
            image_peak: 0.3,
            picture: PictureFrame::default(),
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
