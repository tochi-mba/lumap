//! Live ambient wall widgets (`ambient-widgets`): Timer & Pomodoro, Countdown, Moon & sun,
//! Photo frame, Quote of the day, To-do list, Message board, and Local Weather.
//!
//! All widgets default strictly to local computation/assets (clock, local files, phone remote
//! messages) unless `allow_internet` is explicitly enabled on internet-capable widgets.
//!
//! A widget is light on a dark wall: it never draws a plate or a box behind itself, only its
//! strokes, glyphs and photos, so where it is clear the wall stays dark. Words are fitted to
//! their boxes ([`layout`]): wrapped, shrunk and trimmed so nothing runs off the widget, in the
//! usual shape or the wide one.

mod draw;
mod files;
mod kinds;
pub mod layout;
#[cfg(test)]
mod tests;
pub mod weather;

use crate::room_light::LightAdaptation;
use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::project::{Project, SourceKind, WidgetConfig, WidgetKind, WidgetStyle};
use lumap_core::sun::SunLocation;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub use kinds::{
    countdown, moon_phase, pomodoro, quote_for_day, todo_items, weather, Countdown, MoonPhase,
    Pomodoro, Weather,
};

/// Standard panel dimensions (`448 x 288`, crisp for mapped wall surfaces and thumbnails).
pub const WIDGET_SIZE: (u32, u32) = (448, 288);
/// The wide panel (`720 x 288`) for long, low surfaces.
pub const WIDE_WIDGET_SIZE: (u32, u32) = (720, 288);

/// The size `cfg` is drawn at.
#[must_use]
pub fn widget_size(cfg: &WidgetConfig) -> (u32, u32) {
    if cfg.wide {
        WIDE_WIDGET_SIZE
    } else {
        WIDGET_SIZE
    }
}

/// When a widget is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidgetTime {
    /// Frame-clock seconds (animation and photo crossfades).
    pub elapsed: f64,
    /// Seconds the Pomodoro timer has run since its last reset, pauses left out.
    pub timer: f64,
    /// Wall-clock Unix seconds (countdown, moon and sun, quote of the day).
    pub unix: i64,
    /// The local time zone's offset from UTC, in seconds.
    pub utc_offset: i32,
    /// Where the show is (the Ambient scene's location), for sunrise and sunset; `None`
    /// guesses from the time zone.
    pub place: Option<SunLocation>,
}

impl WidgetTime {
    /// Now by the computer's clock and time zone.
    #[must_use]
    pub fn now(elapsed: f64, timer: f64) -> Self {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        Self {
            elapsed,
            timer,
            unix,
            utc_offset: crate::live_input::localtime::utc_offset(),
            place: None,
        }
    }

    /// The same moment, at `place`.
    #[must_use]
    pub const fn at(mut self, place: Option<SunLocation>) -> Self {
        self.place = place;
        self
    }

    /// Where sunrise and sunset are worked out for: the show's place, or a guess from the
    /// time zone when none was given.
    #[must_use]
    pub fn sun_place(&self) -> SunLocation {
        self.place
            .unwrap_or_else(|| SunLocation::from_utc_offset(self.utc_offset))
    }

    /// A fixed moment for previews and tests: 9 June 2026, 21:00 UTC, four minutes into a timer.
    #[must_use]
    pub const fn sample() -> Self {
        Self {
            elapsed: 3.5,
            timer: 240.0,
            unix: 1_781_038_800,
            utc_offset: 0,
            place: None,
        }
    }
}

/// The colours and weights a widget is drawn with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Look {
    /// The widget's accent.
    pub accent: Rgb,
    /// Main text.
    pub text: Rgb,
    /// Secondary text and quiet strokes.
    pub soft: Rgb,
    /// Stroke width multiplier (thicker in a bright room).
    pub stroke: f32,
    /// Whether fine detail is drawn (left out in a bright room).
    pub fine: bool,
}

impl Look {
    fn of(cfg: &WidgetConfig, light: Option<LightAdaptation>) -> Self {
        let light = light.unwrap_or_default();
        Self {
            accent: [
                cfg.color[0].clamp(0.0, 1.0),
                cfg.color[1].clamp(0.0, 1.0),
                cfg.color[2].clamp(0.0, 1.0),
            ],
            text: [0.88, 0.90, 0.94],
            soft: [0.56, 0.62, 0.70],
            stroke: light.stroke_scale.clamp(1.0, 2.0),
            fine: !light.drop_fine_detail,
        }
    }
}

/// The boxes of a widget: its margin, the title line and the body below it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Boxes {
    pub w: f32,
    pub h: f32,
    /// Margin all round.
    pub pad: f32,
    /// Title type size and the middle of its line.
    pub title_size: f32,
    pub title_y: f32,
    /// The body: left, top, right, bottom.
    pub body: [f32; 4],
}

impl Boxes {
    fn of(w: u32, h: u32) -> Self {
        let (w, h) = (w as f32, h as f32);
        let pad = (h * 0.08).max(4.0);
        let title_size = (h * 0.075).clamp(9.0, 24.0);
        let title_y = pad + title_size * 0.5;
        let top = title_y + title_size * 1.1;
        Self {
            w,
            h,
            pad,
            title_size,
            title_y,
            body: [pad, top, w - pad, h - pad],
        }
    }

    pub fn body_w(&self) -> f32 {
        self.body[2] - self.body[0]
    }

    pub fn body_h(&self) -> f32 {
        self.body[3] - self.body[1]
    }
}

/// Draws the frame style: hairline corner brackets (Card) or a rule under the title
/// (Editorial). Never a filled plate.
fn draw_style(canvas: &mut Canvas, cfg: &WidgetConfig, b: &Boxes, look: &Look) {
    let hair = 1.5 * look.stroke;
    match cfg.style {
        WidgetStyle::Minimal => {}
        WidgetStyle::Card => {
            let inset = b.pad * 0.45;
            let arm = (b.h * 0.12).max(8.0);
            let ink = Ink::new(look.accent, 0.6);
            let (l, t, r, btm) = (inset, inset, b.w - inset, b.h - inset);
            for (cx, cy, dx, dy) in [
                (l, t, 1.0, 1.0),
                (r, t, -1.0, 1.0),
                (l, btm, 1.0, -1.0),
                (r, btm, -1.0, -1.0),
            ] {
                canvas.line((cx, cy), (cx + dx * arm, cy), hair, ink);
                canvas.line((cx, cy), (cx, cy + dy * arm), hair, ink);
            }
        }
        WidgetStyle::Editorial => {
            let y = b.body[1] - b.title_size * 0.45;
            canvas.line(
                (b.pad, y),
                (b.w - b.pad, y),
                hair,
                Ink::new(look.accent, 0.5),
            );
            canvas.line(
                (b.pad, y),
                (b.pad + b.w * 0.12, y),
                3.0 * look.stroke,
                Ink::new(look.accent, 0.9),
            );
        }
    }
}

/// Renders one widget frame at `width x height`, as it is at `time`, in a room `light` adapts
/// to. Text needs `font`; without one only the shapes are drawn.
#[must_use]
pub fn render_widget_frame(
    cfg: &WidgetConfig,
    width: u32,
    height: u32,
    time: &WidgetTime,
    light: Option<LightAdaptation>,
    font: Option<&FontRef<'_>>,
) -> Frame {
    let (w, h) = (width.max(64), height.max(64));
    let mut canvas = Canvas::new(w, h);
    let look = Look::of(cfg, light);
    let b = Boxes::of(w, h);
    draw_style(&mut canvas, cfg, &b, &look);
    if let Some(f) = font {
        let title = if cfg.title.trim().is_empty() {
            cfg.kind.default_title()
        } else {
            cfg.title.as_str()
        };
        let measure = layout::measure_with(f, 0.08);
        let x = if cfg.style == WidgetStyle::Editorial {
            b.pad + b.w * 0.14
        } else {
            b.pad
        };
        let (size, title) = layout::fit_line(&measure, title, b.w - b.pad - x, b.title_size, 8.0);
        canvas.text(
            f,
            &title,
            (x, b.title_y),
            size,
            0.0,
            0.08,
            Ink::new(look.accent, 0.92).glow(0.3, 4.0),
        );
    }
    let mut ctx = draw::Ctx {
        canvas: &mut canvas,
        cfg,
        b,
        look,
        time,
        font,
    };
    match cfg.kind {
        WidgetKind::TimerPomodoro => draw::timer(&mut ctx),
        WidgetKind::Countdown => draw::countdown(&mut ctx),
        WidgetKind::MoonSun => draw::moon_sun(&mut ctx),
        WidgetKind::PhotoFrame => draw::photos(&mut ctx),
        WidgetKind::QuoteOfDay => draw::quote(&mut ctx),
        WidgetKind::TodoList => draw::todo(&mut ctx),
        WidgetKind::MessageBoard => draw::message(&mut ctx),
        WidgetKind::WeatherLocal => draw::weather(&mut ctx),
    }
    canvas.into_frame(0.88)
}

/// A widget as it looks at work, for library tiles and gallery thumbnails: drawn with the
/// panel font at [`WidgetTime::sample`].
#[must_use]
pub fn preview_frame(cfg: &WidgetConfig, width: u32, height: u32) -> Frame {
    let font = crate::banner::font();
    render_widget_frame(
        cfg,
        width,
        height,
        &WidgetTime::sample(),
        None,
        font.as_ref(),
    )
}

/// How often a widget redraws: once a second, but fifteen times a second while a photo fades
/// into the next.
fn redraw_key(cfg: &WidgetConfig, t: f64) -> i64 {
    if cfg.kind == WidgetKind::PhotoFrame {
        let hold = f64::from(cfg.photo_seconds.max(2.0));
        if t.rem_euclid(hold) >= hold - kinds::FADE {
            return (t * 15.0).floor() as i64;
        }
    }
    t.floor() as i64 * 15
}

/// Live [`FrameSource`] rendering [`WidgetConfig`].
pub struct WidgetSource {
    config: WidgetConfig,
    font: Option<FontRef<'static>>,
    light: Option<LightAdaptation>,
    /// Where the show is, from the project's Ambient scene (sunrise and sunset).
    place: Option<SunLocation>,
    /// The weather fetched for a `WeatherLocal` widget allowed the internet (made when first
    /// needed), and the words last drawn from it.
    weather: Option<weather::WeatherFeed>,
    weather_shown: Option<String>,
    /// Seconds the timer has run since its last reset.
    timer: f64,
    /// The frame-clock time last seen, to advance the timer by.
    last_t: Option<f64>,
    last_key: Option<i64>,
    cached: Option<Arc<Frame>>,
}

impl WidgetSource {
    /// Creates a new widget source rendered at [`widget_size`].
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            font: crate::banner::font(),
            light: None,
            place: None,
            weather: None,
            weather_shown: None,
            timer: 0.0,
            last_t: None,
            last_key: None,
            cached: None,
        }
    }

    /// A widget whose weather, if it fetches any, comes through `feed` (used in tests).
    #[must_use]
    pub fn with_weather(config: WidgetConfig, feed: weather::WeatherFeed) -> Self {
        Self {
            weather: Some(feed),
            ..Self::new(config)
        }
    }

    /// The words a `WeatherLocal` widget allowed the internet shows: the fetched forecast, a
    /// sentence while it comes or when it failed. `None` for every other widget, which draws
    /// its own text.
    fn weather_text(&mut self) -> Option<String> {
        let cfg = &self.config;
        if cfg.kind != WidgetKind::WeatherLocal || !cfg.allow_internet {
            return None;
        }
        let place = cfg.place.clone();
        let feed = self
            .weather
            .get_or_insert_with(weather::WeatherFeed::default);
        let answer = if place.trim().is_empty() {
            None
        } else {
            feed.poll(&place)
        };
        Some(weather::shown_text(&place, answer))
    }

    /// Waits for a weather fetch under way (for tests).
    pub fn wait_for_weather(&mut self) {
        if let Some(feed) = self.weather.as_mut() {
            feed.wait();
        }
    }

    /// Seconds the timer has run since its last reset.
    #[must_use]
    pub fn timer(&self) -> f64 {
        self.timer
    }

    /// Moves the timer on to frame-clock time `t`, unless it is paused. A jump back in time
    /// (a show restarted) or of more than a minute (a stall) does not count.
    fn advance(&mut self, t: f64) {
        if let Some(last) = self.last_t {
            let dt = t - last;
            if !self.config.paused && (0.0..=60.0).contains(&dt) {
                self.timer += dt;
            }
        }
        self.last_t = Some(t);
    }
}

impl FrameSource for WidgetSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.advance(t);
        let fetched = self.weather_text();
        if fetched != self.weather_shown {
            self.weather_shown = fetched;
            self.cached = None;
        }
        let key = redraw_key(&self.config, t);
        if self.last_key != Some(key) || self.cached.is_none() {
            self.last_key = Some(key);
            let (w, h) = widget_size(&self.config);
            let time = WidgetTime::now(t, self.timer).at(self.place);
            let frame = if let Some(text) = &self.weather_shown {
                let mut cfg = self.config.clone();
                cfg.text.clone_from(text);
                render_widget_frame(&cfg, w, h, &time, self.light, self.font.as_ref())
            } else {
                render_widget_frame(&self.config, w, h, &time, self.light, self.font.as_ref())
            };
            self.cached = Some(Arc::new(frame));
        }
        self.cached.clone()
    }

    fn is_live(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Widget(cfg) = kind {
            if &self.config != cfg {
                if cfg.reset != self.config.reset {
                    self.timer = 0.0;
                }
                self.config = cfg.clone();
                self.cached = None;
            }
        }
    }

    fn configure_project(&mut self, project: &Project) {
        let place = project.ambient.location;
        if self.place != place {
            self.place = place;
            self.cached = None;
        }
    }

    fn set_room_light(&mut self, adapt: Option<LightAdaptation>) {
        if self.light != adapt {
            self.light = adapt;
            self.cached = None;
        }
    }

    fn rests(&self) -> bool {
        true
    }

    fn rest(&mut self, t: f64) {
        // The timer keeps time while nothing shows it.
        self.advance(t);
    }
}
