//! A notification laid out once on the band: its words cleaned of dashes, measured and drawn
//! into a coverage mask, with which columns are which part (the app's chip, the title, the
//! dot between, the body) and which letter, for the entrance that raises them one by one.
//!
//! Rich: a head (a spark and a pulsing new-badge), the picture if shown, then the app's name in
//! small capitals inside a pill outline (the chip, 60 % of the letters' height), the title in
//! Inter `SemiBold`, a small dot (U+00B7) and the body in Inter Regular. Plain: the app's name
//! then the title and body in one weight, as the banner first drew them, a dot between.

use super::accent::app_colour;
use super::{Look, HEIGHT};
use crate::live_input::notice_frame::{self, Framing, Rect};
use crate::live_input::notice_pictures::Picture;
use crate::live_input::notices::Notice;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use lumap_core::project::BannerStyle;

pub(crate) static BOLD: &[u8] = include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf");
pub(crate) static REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");

/// The letters' height, as a share of the band's.
pub(super) const LETTERS: f32 = 0.58;
/// The space between a picture and the words, in pixels.
pub(super) const PICTURE_GAP: u32 = 36;
/// The app's name in the plain style, and every app's accent with app colours off: amber.
pub(super) const APP: [f32; 3] = [1.0, 0.72, 0.3];
/// Inter's capital height, as a share of its size.
pub(super) const CAP: f32 = 0.727;
/// The chip's letters, as a share of the words' size.
pub(super) const CHIP: f32 = 0.6;
/// The chip's padding either side and above and below its letters, as shares of their size.
pub(super) const CHIP_PAD_X: f32 = 0.55;
pub(super) const CHIP_PAD_Y: f32 = 0.3;
/// The chip's letter spacing, as a share of its letters' size (small capitals want air).
pub(super) const CHIP_TRACK: f32 = 0.08;
/// The chip's outline, in pixels.
pub(super) const CHIP_STROKE: f32 = 3.5;
/// The space after the chip, either side of the dot, and after the last word, as shares of the
/// letters' size.
pub(super) const CHIP_GAP: f32 = 0.32;
pub(super) const DOT_GAP: f32 = 0.3;
pub(super) const END: f32 = 0.5;
/// The plain style's space after the app's name and after the words (its first look's).
pub(super) const PLAIN_GAP: f32 = 0.9;
pub(super) const PLAIN_END: f32 = 1.0;
/// The rich style's head, ahead of everything: the spark at `SPARK_X`, the new-badge's dot at
/// `DOT_X` (radius `DOT_R`), in pixels from the strip's left edge.
pub(super) const SPARK_X: f32 = 16.0;
pub(super) const DOT_X: f32 = 48.0;
pub(super) const DOT_R: f32 = 8.0;
pub(super) const HEAD: u32 = 72;
/// The title's underline: how far under the baseline (a share of the letters' size) and how
/// thick, in pixels.
const UNDERLINE_DROP: f32 = 0.16;
pub(super) const UNDERLINE: f32 = 4.0;
/// The title's and the body's brightness, as shares of the words' colour: the glint lifts them
/// to the full colour as it passes, never beyond.
const TITLE_LEVEL: f32 = 0.94;
const BODY_LEVEL: f32 = 0.84;
/// The dot between the title and the body.
pub const SEPARATOR: char = '\u{b7}';

/// The banner's two weights of Inter.
#[derive(Clone)]
pub struct Fonts {
    pub(super) bold: FontRef<'static>,
    pub(super) regular: FontRef<'static>,
}

/// The banner's bold font, if it loads (it is built in).
#[must_use]
pub fn font() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(BOLD).ok()
}

/// The banner's fonts, if they load (they are built in).
#[must_use]
pub fn fonts() -> Option<Fonts> {
    Some(Fonts {
        bold: FontRef::try_from_slice(BOLD).ok()?,
        regular: FontRef::try_from_slice(REGULAR).ok()?,
    })
}

/// Which part of the line a column belongs to, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// The app's name (and, rich, its chip).
    App,
    /// The title (plain: all the words).
    Title,
    /// The dot between the title and the body.
    Sep,
    /// The body.
    Body,
}

/// The line's colours, sRGB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Colours {
    pub app: [f32; 3],
    pub title: [f32; 3],
    pub sep: [f32; 3],
    pub body: [f32; 3],
    /// The accent: the chip, the underline, the plate's hue, the spark and the dot.
    pub accent: [f32; 3],
}

impl Colours {
    pub fn of(&self, role: Role) -> [f32; 3] {
        match role {
            Role::App => self.app,
            Role::Title => self.title,
            Role::Sep => self.sep,
            Role::Body => self.body,
        }
    }
}

/// One notification, laid out once.
pub(super) struct Strip {
    /// The whole width: the head, the picture and its gap, and the words.
    pub width: u32,
    /// Where the picture's box begins (after the head).
    pub head: u32,
    /// Where the words begin.
    pub text_x: u32,
    /// The words' width.
    pub text_w: u32,
    /// Coverage 0..255, `text_w * HEIGHT`.
    pub mask: Vec<u8>,
    /// Each column's part of the line.
    pub role: Vec<Role>,
    /// Each column's letter, counted from the chip (0), for the rising entrance.
    pub glyph: Vec<u16>,
    /// The picture at the head, if shown, and where it and its frame go.
    pub picture: Option<(Picture, Framing)>,
    pub colours: Colours,
    /// The title's columns `(from, to)` in the words, for its underline; rich only.
    pub underline: Option<(f32, f32)>,
    /// The underline's top row.
    pub underline_y: f32,
    /// The middle of the capitals, where the spark, the dot and the chip are centred.
    pub cap_mid: f32,
    /// Drawn in the rich style.
    pub rich: bool,
}

/// The words with every dash taken out: an em dash or a horizontal bar (a pause) becomes the
/// banner's dot, an en or figure dash (a range) a plain hyphen, and runs of space and line
/// breaks one space.
#[must_use]
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{2014}' | '\u{2015}' | '\u{2e3a}' | '\u{2e3b}' => {
                out.push(' ');
                out.push(SEPARATOR);
                out.push(' ');
            }
            '\u{2012}' | '\u{2013}' | '\u{2212}' | '\u{fe58}' | '\u{fe63}' | '\u{ff0d}' => {
                out.push('-');
            }
            c => out.push(c),
        }
    }
    let joined = out.split_whitespace().collect::<Vec<_>>().join(" ");
    joined
        .trim_matches(|c: char| c == ' ' || c == SEPARATOR)
        .to_string()
}

/// What a notification says on one line in the plain style: the title, a dot, the body.
#[must_use]
pub fn words(n: &Notice) -> String {
    let (title, body) = (clean(&n.title), clean(&n.body));
    match (title.is_empty(), body.is_empty()) {
        (_, true) => title,
        (true, false) => body,
        (false, false) => format!("{title}  {SEPARATOR}  {body}"),
    }
}

/// The letters' size in pixels.
#[allow(clippy::cast_precision_loss)]
pub(super) fn letters_px() -> f32 {
    HEIGHT as f32 * LETTERS
}

/// How far `s` reaches at `px` with `track` after each letter.
pub(super) fn advance(font: &FontRef<'_>, px: f32, track: f32, s: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    let mut w = 0.0;
    let mut prev = None;
    for c in s.chars() {
        let id = scaled.glyph_id(c);
        if let Some(p) = prev {
            w += scaled.kern(p, id);
        }
        w += scaled.h_advance(id) + track;
        prev = Some(id);
    }
    w
}

/// One run of letters in one font, size and colour.
struct Run<'a> {
    text: String,
    font: &'a FontRef<'static>,
    px: f32,
    track: f32,
    x: f32,
    baseline: f32,
    role: Role,
}

/// The line planned: its runs, the chip's width, the title's reach and the whole width.
struct Plan<'a> {
    runs: Vec<Run<'a>>,
    chip: Option<(f32, f32)>,
    underline: Option<(f32, f32)>,
    total: f32,
    baseline: f32,
    cap_mid: f32,
}

fn plan<'a>(fonts: &'a Fonts, look: &Look, n: &Notice) -> Plan<'a> {
    let px = letters_px();
    let scaled = fonts.bold.as_scaled(PxScale::from(px));
    #[allow(clippy::cast_precision_loss)]
    let baseline = (HEIGHT as f32 + scaled.ascent() + scaled.descent()) / 2.0;
    let cap_mid = baseline - CAP * px / 2.0;
    let run = |text: String, font, px, track, x, role| Run {
        text,
        font,
        px,
        track,
        x,
        baseline,
        role,
    };
    let mut runs = Vec::new();
    if look.banner.style == BannerStyle::Plain {
        let app = clean(&n.app);
        let text = words(n);
        let app_w = if app.is_empty() {
            0.0
        } else {
            advance(&fonts.bold, px, 0.0, &app) + px * PLAIN_GAP
        };
        let total = app_w + advance(&fonts.bold, px, 0.0, &text) + px * PLAIN_END;
        runs.push(run(app, &fonts.bold, px, 0.0, 0.0, Role::App));
        runs.push(run(text, &fonts.bold, px, 0.0, app_w, Role::Title));
        return Plan {
            runs,
            chip: None,
            underline: None,
            total,
            baseline,
            cap_mid,
        };
    }
    let app = clean(&n.app).to_uppercase();
    let (title, body) = (clean(&n.title), clean(&n.body));
    let mut x = 0.0;
    let mut chip = None;
    if !app.is_empty() {
        let cpx = px * CHIP;
        let track = cpx * CHIP_TRACK;
        let inner = advance(&fonts.bold, cpx, track, &app) - track;
        let w = inner + 2.0 * CHIP_PAD_X * cpx;
        chip = Some((w, CAP * cpx + 2.0 * CHIP_PAD_Y * cpx));
        runs.push(Run {
            baseline: cap_mid + CAP * cpx / 2.0,
            ..run(app, &fonts.bold, cpx, track, CHIP_PAD_X * cpx, Role::App)
        });
        x = w + CHIP_GAP * px;
    }
    let mut underline = None;
    if !title.is_empty() {
        let w = advance(&fonts.bold, px, 0.0, &title);
        underline = Some((x, x + w));
        runs.push(run(title.clone(), &fonts.bold, px, 0.0, x, Role::Title));
        x += w;
    }
    if !title.is_empty() && !body.is_empty() {
        x += DOT_GAP * px;
        let dot = SEPARATOR.to_string();
        let w = advance(&fonts.bold, px, 0.0, &dot);
        runs.push(run(dot, &fonts.bold, px, 0.0, x, Role::Sep));
        x += w + DOT_GAP * px;
    }
    if !body.is_empty() {
        let w = advance(&fonts.regular, px, 0.0, &body);
        runs.push(run(body, &fonts.regular, px, 0.0, x, Role::Body));
        x += w;
    }
    Plan {
        runs,
        chip,
        underline,
        total: x + END * px,
        baseline,
        cap_mid,
    }
}

/// Every string the banner draws for `n`, in order: what a test reads for dashes.
#[cfg(test)]
pub(super) fn drawn(fonts: &Fonts, look: &Look, n: &Notice) -> Vec<String> {
    plan(fonts, look, n)
        .runs
        .into_iter()
        .map(|r| r.text)
        .collect()
}

/// The picture a notification shows on this band: none when pictures are off.
pub(super) fn shown<'a>(look: &Look, n: &'a Notice) -> Option<&'a Picture> {
    n.picture.as_ref().filter(|_| look.images)
}

/// The head ahead of everything: the spark and the dot, rich only.
pub(super) fn head(look: &Look) -> u32 {
    if look.banner.style == BannerStyle::Rich {
        HEAD
    } else {
        0
    }
}

/// How far a picture reaches ahead of the words, its frame, glow and gap included; 0 without
/// one.
pub(super) fn lead(look: &Look, picture: Option<&Picture>) -> u32 {
    picture.map_or(0, |p| {
        let (w, h) = p.thumb_size();
        notice_frame::layout(w, h, HEIGHT, &look.picture).width + PICTURE_GAP
    })
}

/// The words' width in whole pixels.
fn text_width(total: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let w = total.ceil().max(1.0) as u32;
    w
}

/// The whole strip's width for `n`, exactly as [`lay_out`] draws it.
pub(super) fn strip_width(fonts: &Fonts, look: &Look, n: &Notice) -> u32 {
    head(look) + lead(look, shown(look, n)) + text_width(plan(fonts, look, n).total)
}

/// `c` scaled by `k`.
pub(super) fn scale(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| (v * k).clamp(0.0, 1.0))
}

/// The brightest channel of the words' colour: nothing on the band is brighter.
pub(super) fn cap(look: &Look) -> f32 {
    look.color[..3]
        .iter()
        .fold(0.0_f32, |m, v| m.max(*v))
        .clamp(0.0, 1.0)
}

/// Lays out `n` as `look` draws it.
pub(super) fn lay_out(fonts: &Fonts, look: &Look, n: &Notice) -> Strip {
    let p = plan(fonts, look, n);
    let width = text_width(p.total);
    let (w, h) = (width as usize, HEIGHT as usize);
    let mut mask = vec![0u8; w * h];
    let mut role = vec![Role::Title; w];
    let mut glyph = vec![0u16; w];
    let mut next: u16 = 1;
    if let Some((cw, ch)) = p.chip {
        mark((0.0, cw), Role::App, 0, &mut role, &mut glyph);
        chip_outline(&mut mask, w, (cw, ch), p.cap_mid);
    }
    for r in &p.runs {
        let scale = PxScale::from(r.px);
        let scaled = r.font.as_scaled(scale);
        let mut x = r.x;
        let mut prev = None;
        for c in r.text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(q) = prev {
                x += scaled.kern(q, id);
            }
            let glyph_at = id.with_scale_and_position(scale, ab_glyph::point(x, r.baseline));
            let adv = scaled.h_advance(id) + r.track;
            // The chip rises as one, letter 0.
            if r.role != Role::App || p.chip.is_none() {
                mark((x, x + adv), r.role, next, &mut role, &mut glyph);
                next = next.saturating_add(1);
            }
            x += adv;
            prev = Some(id);
            if let Some(outline) = r.font.outline_glyph(glyph_at) {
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
    }
    let rich = look.banner.style == BannerStyle::Rich;
    let (picture, colours) = colours(look, n, rich);
    let head = head(look);
    let text_x = head + lead(look, picture.as_ref().map(|(p, _)| p));
    Strip {
        width: text_x + width,
        head,
        text_x,
        text_w: width,
        mask,
        role,
        glyph,
        picture,
        colours,
        underline: p.underline.filter(|_| rich),
        underline_y: p.baseline + UNDERLINE_DROP * letters_px(),
        cap_mid: p.cap_mid,
        rich,
    }
}

/// Marks the columns `from..to` as part `r`, letter `g`.
fn mark((from, to): (f32, f32), r: Role, g: u16, role: &mut [Role], glyph: &mut [u16]) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (a, b) = (from.max(0.0).floor() as usize, to.max(0.0).ceil() as usize);
    let end = b.min(role.len());
    for c in a..end {
        role[c] = r;
        glyph[c] = g;
    }
}

/// The pill outline round the app's name: `cw` by `ch`, centred on `cap_mid`, into `mask`
/// (`w` columns).
fn chip_outline(mask: &mut [u8], w: usize, (cw, ch): (f32, f32), cap_mid: f32) {
    let half = CHIP_STROKE / 2.0;
    let pill = Rect {
        x: half,
        y: cap_mid - ch / 2.0,
        w: cw - CHIP_STROKE,
        h: ch,
        r: ch / 2.0,
    };
    for y in 0..HEIGHT as usize {
        for x in 0..(cw.ceil() as usize).min(w) {
            let d = pill.distance(x as f32 + 0.5, y as f32 + 0.5).abs();
            let cov = (half + 0.5 - d).clamp(0.0, 1.0);
            let v = (cov * 255.0).round() as u8;
            let i = y * w + x;
            mask[i] = mask[i].max(v);
        }
    }
}

/// The picture framed (if shown) and the line's colours: the frame's family when the words
/// follow it, else the app's own accent (or amber) and the words' colour.
fn colours(look: &Look, n: &Notice, rich: bool) -> (Option<(Picture, Framing)>, Colours) {
    let words = [look.color[0], look.color[1], look.color[2]];
    let own = if !rich {
        APP
    } else if look.banner.app_colours {
        scale(app_colour(&n.app), cap(look))
    } else {
        scale(APP, cap(look))
    };
    let picture = shown(look, n).map(|pic| {
        let framing = Framing::new(pic, HEIGHT, &look.picture, look.image_peak, [words, own]);
        (pic.clone(), framing)
    });
    let follows = picture
        .as_ref()
        .filter(|_| look.picture.text_follows_frame)
        .and_then(|(_, f)| f.letters());
    let (accent, words) = follows.unwrap_or((own, words));
    let colours = if rich {
        Colours {
            app: accent,
            title: scale(words, TITLE_LEVEL),
            sep: accent,
            body: scale(words, BODY_LEVEL),
            accent,
        }
    } else {
        Colours {
            app: accent,
            title: words,
            sep: words,
            body: words,
            accent,
        }
    };
    (picture, colours)
}
