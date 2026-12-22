//! Live ambient wall widgets (`ambient-widgets`): Timer & Pomodoro, Countdown, Moon & sun,
//! Photo frame, Quote of the day, To-do list, Message board and Local Weather, and the room
//! and studio widgets: Audio scope ([`media`]), Habit grid, Day agenda and Status tiles
//! ([`productivity`]), System HUD ([`telemetry`]), Breath pacer ([`wellness`]) and Kinetic
//! lyrics ([`media`], [`lyrics`]).
//!
//! All widgets default strictly to local computation/assets (clock, local files, phone remote
//! messages, the beat bus, this computer's own readings) unless `allow_internet` is explicitly
//! enabled on internet-capable widgets (only the weather).
//!
//! A widget is light on a dark wall: it never draws a plate or a box behind itself, only its
//! strokes, glyphs and photos, so where it is clear the wall stays dark. Words are fitted to
//! their boxes ([`layout`]): wrapped, shrunk and trimmed so nothing runs off the widget. A
//! widget on a surface is drawn at that surface's shape, tall, square or wide (see
//! [`shaped_size`]). What does not change is drawn once and kept; most widgets look
//! for something new once a second, the moving ones faster (see [`redraw_rate`]).

pub mod age;
pub mod agenda;
mod draw;
mod files;
pub mod forecasts;
pub mod habit;
mod kinds;
pub mod layout;
mod live;
pub mod lyrics;
pub mod media;
pub mod memory_pin;
pub mod productivity;
#[cfg(test)]
mod shape_tests;
mod source;
mod still;
pub mod telemetry;
#[cfg(test)]
mod tests;
pub mod weather;
pub mod wellness;
mod words;

use crate::room_light::LightAdaptation;
use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::Frame;
use ab_glyph::FontRef;
use lumap_core::project::{WidgetConfig, WidgetKind, WidgetStyle};
use lumap_core::sun::SunLocation;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use still::StillLayer;

pub use kinds::{
    countdown, moon_phase, pomodoro, quote_for_day, todo_items, weather, Countdown, MoonPhase,
    Pomodoro, Weather,
};
pub use live::{FpsMeter, TrackInfo, WidgetLive, LEVELS};
pub use memory_pin::{
    render_memory_pin_frame, MemoryPinRender, MemoryPinSource, DEFAULT_PIN_ACCENT, PIN_HEIGHT,
    PIN_WIDTH,
};
pub use source::WidgetSource;

/// Standard panel dimensions (`448 x 288`, crisp for mapped wall surfaces and thumbnails).
pub const WIDGET_SIZE: (u32, u32) = (448, 288);
/// The wide panel (`720 x 288`) for long, low surfaces.
pub const WIDE_WIDGET_SIZE: (u32, u32) = (720, 288);

/// Waits until the widgets' files (a Photo frame's folder and photos, a To-do or Day agenda
/// file, `.lrc` lyrics) asked for so far have been read, or `limit` has passed; whether
/// everything was read. Widgets read their files on a loader thread and draw again when they
/// arrive, so a headless render polls, waits here, and polls again before it draws.
pub fn wait_for_files(limit: Duration) -> bool {
    files::settle(limit)
}

/// How many times the widgets' file loader has brought something new: when it moves on
/// across [`wait_for_files`], polling again draws what arrived.
#[must_use]
pub fn file_changes() -> u64 {
    files::changes()
}

/// The size `cfg` is drawn at.
#[must_use]
pub fn widget_size(cfg: &WidgetConfig) -> (u32, u32) {
    if cfg.wide {
        WIDE_WIDGET_SIZE
    } else {
        WIDGET_SIZE
    }
}

/// The size `cfg` is drawn at on a surface `aspect` times as wide as it is tall: that shape,
/// with about as many pixels as [`widget_size`] has, so a wide widget keeps its finer picture.
/// Where nothing shows the widget (`None`), or the shape is no number, it is [`widget_size`].
/// A surface longer than four to one gets a picture four to one (see
/// [`crate::size_at_aspect`]).
#[must_use]
pub fn shaped_size(cfg: &WidgetConfig, aspect: Option<f64>) -> (u32, u32) {
    let own = widget_size(cfg);
    match aspect {
        Some(a) if a.is_finite() && a > 0.0 => {
            let side = f64::from(own.0 * own.1).sqrt().round() as u32;
            crate::size_at_aspect(a, side)
        }
        _ => own,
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
        // By the shorter side, so a tall shape does not lose its width to its margins.
        let short = w.min(h);
        let pad = (short * 0.08).max(4.0);
        let title_size = (short * 0.075).clamp(9.0, 24.0);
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
            let arm = (b.h.min(b.w) * 0.12).max(8.0);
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
/// to. Text needs `font`; without one only the shapes are drawn. Nothing live is known: no
/// music, no track, no readings (see [`render_widget_frame_live`]).
#[must_use]
pub fn render_widget_frame(
    cfg: &WidgetConfig,
    width: u32,
    height: u32,
    time: &WidgetTime,
    light: Option<LightAdaptation>,
    font: Option<&FontRef<'_>>,
) -> Frame {
    render_widget_frame_live(
        cfg,
        width,
        height,
        time,
        light,
        font,
        &WidgetLive::default(),
    )
}

/// [`render_widget_frame`] with what the music, the media session and the computer are doing.
/// The brightest light is held under `0.88` of the widget's `peak`.
#[must_use]
pub fn render_widget_frame_live(
    cfg: &WidgetConfig,
    width: u32,
    height: u32,
    time: &WidgetTime,
    light: Option<LightAdaptation>,
    font: Option<&FontRef<'_>>,
    live: &WidgetLive,
) -> Frame {
    let mut layer = StillLayer::default();
    let frame = draw_over(
        &mut layer,
        None,
        cfg,
        (width, height),
        time,
        light,
        font,
        live,
    );
    Arc::unwrap_or_clone(frame)
}

/// [`render_widget_frame_live`] over the still layer kept in `layer`, which is drawn again only
/// when it changed. `shown` is the picture last made from the same `layer`, if it may be shown
/// again: a widget with nothing that moves gives it back while its layer is unchanged.
#[allow(clippy::too_many_arguments)]
fn draw_over(
    layer: &mut StillLayer,
    shown: Option<&Arc<Frame>>,
    cfg: &WidgetConfig,
    (width, height): (u32, u32),
    time: &WidgetTime,
    light: Option<LightAdaptation>,
    font: Option<&FontRef<'_>>,
    live: &WidgetLive,
) -> Arc<Frame> {
    let (w, h) = (width.max(64), height.max(64));
    let look = Look::of(cfg, light);
    let b = Boxes::of(w, h);
    let key = still::Key::of(cfg, (w, h), light, font.is_some(), time, live);
    let (kept, fresh) = layer.get(key, |canvas| {
        draw_style(canvas, cfg, &b, &look);
        if let Some(f) = font {
            draw_title(canvas, cfg, &b, &look, f);
        }
        draw_still(&mut draw::Ctx {
            canvas,
            cfg,
            b,
            look,
            time,
            font,
            live,
        });
    });
    let peak = if cfg.peak.is_finite() {
        cfg.peak.clamp(0.05, 1.0)
    } else {
        1.0
    };
    let peak = 0.88 * peak;
    if !still::moves(cfg.kind) {
        if let (Some(shown), false) = (shown, fresh) {
            return Arc::clone(shown);
        }
        let mut rgba = Vec::new();
        kept.write_frame_into(peak, &mut rgba);
        return Arc::new(Frame {
            width: w,
            height: h,
            rgba,
        });
    }
    let mut canvas = still::canvas_over(kept);
    draw_moving(&mut draw::Ctx {
        canvas: &mut canvas,
        cfg,
        b,
        look,
        time,
        font,
        live,
    });
    Arc::new(canvas.into_frame(peak))
}

/// The title line: what the widget is called, or its kind's own words.
fn draw_title(canvas: &mut Canvas, cfg: &WidgetConfig, b: &Boxes, look: &Look, font: &FontRef<'_>) {
    let title = if cfg.title.trim().is_empty() {
        cfg.kind.default_title()
    } else {
        cfg.title.as_str()
    };
    let measure = layout::measure_with(font, 0.08);
    let x = if cfg.style == WidgetStyle::Editorial {
        b.pad + b.w * 0.14
    } else {
        b.pad
    };
    let (size, title) = layout::fit_line(&measure, title, b.w - b.pad - x, b.title_size, 8.0);
    canvas.text(
        font,
        &title,
        (x, b.title_y),
        size,
        0.0,
        0.08,
        Ink::new(look.accent, 0.92).glow(0.3, 4.0),
    );
}

/// What stays as it is from one frame to the next: all of a kind that does not move (see
/// [`still::moves`]), and the still part of one that does.
fn draw_still(ctx: &mut draw::Ctx<'_, '_>) {
    match ctx.cfg.kind {
        WidgetKind::TimerPomodoro => draw::timer_still(ctx),
        WidgetKind::Countdown => draw::countdown_still(ctx),
        WidgetKind::MoonSun => draw::moon_sun(ctx),
        WidgetKind::PhotoFrame => {}
        WidgetKind::QuoteOfDay => words::quote(ctx),
        WidgetKind::TodoList => words::todo(ctx),
        WidgetKind::MessageBoard => words::message(ctx),
        WidgetKind::WeatherLocal => words::weather(ctx),
        WidgetKind::AudioScope => match ctx.cfg.mode_name() {
            "radial" => media::track_words_still(ctx),
            "oscilloscope" => {}
            "vu" => media::vu_still(ctx),
            _ => media::vinyl_still(ctx),
        },
        WidgetKind::HabitGrid => productivity::habit_grid(ctx),
        WidgetKind::DayAgenda => productivity::day_agenda(ctx),
        WidgetKind::SystemHud => telemetry::system_hud_still(ctx),
        WidgetKind::StatusTiles => productivity::status_tiles(ctx),
        WidgetKind::BreathPacer => wellness::breath_pacer_still(ctx),
        WidgetKind::KineticType => media::kinetic_still(ctx),
    }
}

/// What is drawn over the still layer at every redraw; nothing for a kind that does not move.
fn draw_moving(ctx: &mut draw::Ctx<'_, '_>) {
    match ctx.cfg.kind {
        WidgetKind::TimerPomodoro => draw::timer(ctx),
        WidgetKind::Countdown => draw::countdown(ctx),
        WidgetKind::PhotoFrame => draw::photos(ctx),
        WidgetKind::AudioScope => match ctx.cfg.mode_name() {
            "radial" => media::radial(ctx),
            "oscilloscope" => media::oscilloscope(ctx),
            "vu" => media::vu(ctx),
            _ => media::vinyl(ctx),
        },
        WidgetKind::SystemHud => telemetry::system_hud(ctx),
        WidgetKind::BreathPacer => wellness::breath_pacer(ctx),
        WidgetKind::KineticType => media::kinetic(ctx),
        WidgetKind::MoonSun
        | WidgetKind::QuoteOfDay
        | WidgetKind::TodoList
        | WidgetKind::MessageBoard
        | WidgetKind::WeatherLocal
        | WidgetKind::HabitGrid
        | WidgetKind::DayAgenda
        | WidgetKind::StatusTiles => {}
    }
}

/// A widget as it looks at work, for library tiles and gallery thumbnails: drawn with the
/// panel font at [`WidgetTime::sample`], with a song playing and a busy computer.
#[must_use]
pub fn preview_frame(cfg: &WidgetConfig, width: u32, height: u32) -> Frame {
    let font = crate::banner::font();
    render_widget_frame_live(
        cfg,
        width,
        height,
        &WidgetTime::sample(),
        None,
        font.as_ref(),
        &WidgetLive::sample(),
    )
}

/// Frames a second a widget draws: the music and the breath move smoothly, lyrics a dozen
/// times a second, the HUD twice, every other widget once.
#[must_use]
pub fn redraw_rate(cfg: &WidgetConfig) -> f64 {
    match cfg.kind {
        WidgetKind::AudioScope | WidgetKind::BreathPacer => 24.0,
        WidgetKind::KineticType => 12.0,
        WidgetKind::SystemHud => 2.0,
        _ => 1.0,
    }
}

/// When a widget redraws: at [`redraw_rate`], but fifteen times a second while a photo fades
/// into the next.
fn redraw_key(cfg: &WidgetConfig, t: f64) -> i64 {
    if cfg.kind == WidgetKind::PhotoFrame {
        let hold = f64::from(cfg.photo_seconds.max(2.0));
        if t.rem_euclid(hold) >= hold - kinds::FADE {
            return (t * 15.0).floor() as i64;
        }
    }
    let rate = redraw_rate(cfg);
    if rate > 1.0 {
        (t * rate).floor() as i64
    } else {
        t.floor() as i64 * 15
    }
}
