//! A banner of the computer's notifications: each new one scrolls across in large letters,
//! then the band goes clear, so it can sit over any other piece. The words come from
//! [`crate::live_input::notices`].
//!
//! Rich (the default): a spark and a pulsing new-badge lead the line, then the app's name in
//! small capitals in a pill outline of its own colour (each app's from its name,
//! [`app_colour`]), the title in bold, a small dot and the body in regular, on a faint plate
//! of the accent so the words read on a grey wall. On its first pass a new notification comes
//! in with a sweep of light or with its letters rising, and the title's underline draws
//! itself, all within [`ENTRANCE`]. Plain: one line in one weight, the app's name in amber
//! first. No dash is ever drawn: the notification's own dashes are cleaned out ([`clean`]).
//!
//! A notification that carries a picture (a message's photo or GIF) has it at the head of its
//! words, filling most of the band's height in its own shape and travelling with them on every
//! pass, a GIF playing as it goes. It is shown in its own colours, held under its brightness
//! cap so a white photo cannot light the room, and framed in colours taken from it (see
//! [`crate::live_input::notice_frame`]); the words and the accent take the frame's colour
//! family. It fades in and out with the words. `images` off shows the words alone.

mod accent;
pub(crate) mod layout;
mod paint;

pub use accent::{app_colour, app_hue, SLOTS};
pub use layout::{clean, font, fonts, words, Fonts, SEPARATOR};
pub use paint::ENTRANCE;

use crate::live_input::notices::{self, Notice};
use crate::{Frame, FrameSource};
use layout::{head, lay_out, lead, shown, strip_width, Strip};
use lumap_core::project::{BannerLook, PictureFrame, SourceKind};
use paint::{paint, Moment};
use std::collections::VecDeque;
use std::sync::Arc;

/// The band's height in pixels; its width is this times the look's `wide`, so the letters keep
/// their shape on a long, thin place (a door's top rail) as on a squarer one.
pub const HEIGHT: u32 = 160;
/// How long the band takes to come and go, in seconds.
const FADE: f64 = 0.4;
/// The most waiting: a flood of notifications only shows the newest.
const WAITING: usize = 6;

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
    /// The style, entrance, plate and app colours.
    pub banner: BannerLook,
}

impl Default for Look {
    /// A project's banner when it says nothing: the project format's defaults.
    fn default() -> Self {
        Self {
            speed: 2.5,
            color: [1.0; 4],
            passes: 2,
            wide: 4.0,
            images: true,
            image_peak: lumap_core::project::NOTICE_IMAGE_PEAK,
            picture: PictureFrame::default(),
            banner: BannerLook::default(),
        }
    }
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
                banner,
            } => Some(Self {
                speed: *speed,
                color: *color,
                passes: *passes,
                wide: *wide,
                images: *images,
                image_peak: *image_peak,
                picture: *picture,
                banner: *banner,
            }),
            _ => None,
        }
    }

    /// How fast the line goes, in pixels a second.
    fn pace(&self) -> f64 {
        f64::from(self.speed.max(0.1)) * f64::from(HEIGHT)
    }
}

struct Showing {
    notice: Notice,
    strip: Strip,
    started: f64,
    /// When it first came, for a GIF's clock and the head's pulse (which carry on over passes).
    born: f64,
    passes_left: u32,
    /// Which pass this is, 0 the first.
    pass: u32,
}

/// The banner source.
pub struct BannerSource {
    look: Look,
    seen: u64,
    /// The newest notification taken off the walls that it knows of.
    gone: u64,
    waiting: VecDeque<Notice>,
    showing: Option<Showing>,
    empty: Arc<Frame>,
    fonts: Option<Fonts>,
}

impl BannerSource {
    /// A banner that shows notifications from now on (none that came before it opened).
    #[must_use]
    pub fn new(look: Look) -> Self {
        Self {
            look,
            seen: notices::newest(),
            gone: notices::withdrawn(),
            waiting: VecDeque::new(),
            showing: None,
            empty: empty(look.width()),
            fonts: fonts(),
        }
    }

    /// Shows `n` next, as if it had just arrived, without it going through the notification
    /// queue: for a sample picture of the banner at work.
    pub fn show_next(&mut self, n: Notice) {
        self.waiting.push_back(n);
    }

    /// Drops what it shows and what waits when something up to number `gone` was taken off the
    /// walls since it last looked.
    fn drop_up_to(&mut self, gone: u64) {
        if gone > self.gone {
            self.gone = gone;
            self.seen = self.seen.max(gone);
            self.waiting.clear();
            self.showing = None;
        }
    }

    fn take_new(&mut self) {
        self.drop_up_to(notices::withdrawn());
        for n in notices::since(self.seen) {
            self.seen = self.seen.max(n.seq);
            self.waiting.push_back(n);
        }
        while self.waiting.len() > WAITING {
            self.waiting.pop_front();
        }
    }

    /// The band's offset at `t`: where the strip's left edge is, in pixels.
    fn offset(&self, s: &Showing, t: f64) -> f64 {
        f64::from(self.look.width()) - (t - s.started) * self.look.pace()
    }
}

/// How long one notification takes to go across once, in seconds: from its head (or picture,
/// or first letter) coming in on the right to its last letter leaving on the left, exactly as
/// the banner lays it out. Without the fonts (they are built in, so never in practice) a guess
/// from the number of letters.
#[must_use]
pub fn crossing(look: &Look, fonts: Option<&Fonts>, n: &Notice) -> f64 {
    let strip = if let Some(f) = fonts {
        f64::from(strip_width(f, look, n))
    } else {
        let letters = (n.app.chars().count() + words(n).chars().count() + 2) as f64;
        letters * 0.55 * f64::from(HEIGHT) + f64::from(head(look) + lead(look, shown(look, n)))
    };
    (f64::from(look.width()) + strip) / look.pace()
}

fn empty(width: u32) -> Arc<Frame> {
    Arc::new(Frame {
        width,
        height: HEIGHT,
        rgba: vec![0; (width * HEIGHT * 4) as usize],
    })
}

impl FrameSource for BannerSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.take_new();
        if self.showing.is_none() {
            let fonts = self.fonts.as_ref()?;
            if let Some(n) = self.waiting.pop_front() {
                self.showing = Some(Showing {
                    strip: lay_out(fonts, &self.look, &n),
                    notice: n,
                    started: t,
                    born: t,
                    passes_left: self.look.passes.max(1),
                    pass: 0,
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
                s.pass += 1;
                self.showing = Some(s);
            }
            return self.frame(t);
        }
        // The band fades in as the words start and out as the last pass leaves.
        let since = t - s.started;
        let pass_time =
            (f64::from(self.look.width()) + f64::from(s.strip.width)) / self.look.pace();
        let left = (x + f64::from(s.strip.width)) / self.look.pace();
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
            since,
            pass: s.pass,
            progress: (since / pass_time).clamp(0.0, 1.0),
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
    fn rests(&self) -> bool {
        true
    }
    fn configure(&mut self, kind: &SourceKind) {
        if let Some(look) = Look::of(kind) {
            let prev = self.look;
            if look.width() != prev.width() {
                self.empty = empty(look.width());
            }
            let layout_changed = look
                .color
                .iter()
                .zip(prev.color)
                .any(|(a, b)| (a - b).abs() > 1e-6)
                || look.images != prev.images
                || look.picture != prev.picture
                || look.banner != prev.banner;
            let passes_changed = look.passes != prev.passes;
            self.look = look;
            if let Some(s) = &mut self.showing {
                if layout_changed {
                    if let Some(fonts) = &self.fonts {
                        s.strip = lay_out(fonts, &self.look, &s.notice);
                    }
                }
                if passes_changed {
                    let target = self.look.passes.max(1);
                    s.passes_left = target.saturating_sub(s.pass).max(1);
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_cmp
)]
mod rich_tests;
