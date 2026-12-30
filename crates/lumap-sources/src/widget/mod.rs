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
//! strokes, glyphs and photos, so where it is clear the wall stays dark. It is drawn at the
//! shape of the surface that shows it, never stretched, as sharp as that surface, and laid out
//! in one of three ways ([`layout::Arrangement`]). Words are fitted to their boxes: wrapped,
//! shrunk and trimmed so nothing runs off the widget. Most widgets are looked at again once a
//! second and rest in between; while something moves they are drawn thirty times a second, and
//! only the part of the picture that is different is painted ([`stage`]).
//!
//! How a widget is made is written in `docs/design/widgets.md`.

pub mod age;
pub mod agenda;
mod ctx;
mod draw;
pub mod endings;
pub mod files;
pub mod forecasts;
pub mod habit;
mod kinds;
pub mod layout;
mod live;
pub mod lyrics;
pub mod media;
pub mod memory_pin;
pub mod motion;
pub mod productivity;
mod quiet;
mod samples;
mod source;
pub mod stage;
pub mod telemetry;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wall_tests;
pub mod weather;
pub mod wellness;
mod words;

use crate::room_light::LightAdaptation;
use crate::status::canvas::{Ink, Rgb};
use crate::Frame;
use ab_glyph::FontRef;
use lumap_core::project::{WidgetConfig, WidgetKind, WidgetStyle};
use lumap_core::sun::SunLocation;
use motion::Motion;
use stage::{Scene, Stage, SHORT};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use kinds::{countdown, moon_phase, pomodoro, quote_for_day, Countdown, MoonPhase, Pomodoro};
pub use live::{FpsMeter, TrackInfo, WidgetLive, LEVELS};
pub use memory_pin::{
    render_memory_pin_frame, MemoryPinRender, MemoryPinSource, DEFAULT_PIN_ACCENT, PIN_HEIGHT,
    PIN_WIDTH,
};
pub use quiet::{advice, letters_left_out};
pub use samples::preview_frame;
pub use source::WidgetSource;
pub use words::{todo_items, todo_ordered, weather, TodoList, Weather, MAX_TODO_SHOWN};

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

/// The size `cfg` is drawn at while no surface shows it: on a surface its shape and size decide
/// (see [`crate::ShownPlace::picture`]).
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
            text: [0.96, 0.97, 1.0],
            soft: [0.80, 0.84, 0.90],
            stroke: light.stroke_scale.clamp(1.0, 2.0),
            fine: !light.drop_fine_detail,
        }
    }
}

/// The boxes of a widget, in units: its margin, the title line and the body below it.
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
    /// The boxes for a picture `w` by `h` pixels, and how many pixels a unit is. Without a
    /// title the body has the whole height.
    fn of(w: u32, h: u32, titled: bool) -> (Self, f32) {
        let scale = w.min(h).max(1) as f32 / SHORT;
        let (w, h) = (w as f32 / scale, h as f32 / scale);
        let pad = SHORT * 0.08;
        let title_size = SHORT * 0.075;
        let title_y = pad + title_size * 0.5;
        let top = if titled {
            title_y + title_size * 1.1
        } else {
            pad
        };
        let boxes = Self {
            w,
            h,
            pad,
            title_size,
            title_y,
            body: [pad, top, w - pad, h - pad],
        };
        (boxes, scale)
    }
}

/// Draws the frame style, for a widget that was given one: hairline corner brackets (Card) or
/// a rule under the title (Editorial). Never a filled plate.
fn draw_style(canvas: &mut Scene, cfg: &WidgetConfig, b: &Boxes, look: &Look) {
    let hair = 1.5 * look.stroke;
    match cfg.style {
        WidgetStyle::Minimal => {}
        WidgetStyle::Card => {
            let inset = b.pad * 0.45;
            let arm = SHORT * 0.12;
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
            let y = if cfg.title.trim().is_empty() {
                b.pad * 0.55
            } else {
                b.body[1] - b.title_size * 0.45
            };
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

/// Draws the widget's title, if it was given one.
fn draw_title(canvas: &mut Scene, cfg: &WidgetConfig, b: &Boxes, look: &Look, font: &FontRef<'_>) {
    let title = cfg.title.trim();
    if title.is_empty() {
        return;
    }
    let x = if cfg.style == WidgetStyle::Editorial {
        b.pad + b.w * 0.14
    } else {
        b.pad
    };
    let measure = layout::measure_with(font, 0.08);
    let (size, title) =
        layout::fit_line(&measure, title, b.w - b.pad - x, b.title_size, ctx::LEAST);
    let ink = Ink::new(look.accent, 0.92).glow(0.3, 4.0);
    canvas.text(&title, (x, b.title_y), size, 0.0, 0.08, ink);
}

/// Everything around a widget that its picture depends on besides its settings.
pub(crate) struct Around<'a, 'f> {
    pub time: &'a WidgetTime,
    pub light: Option<LightAdaptation>,
    pub font: Option<&'a FontRef<'f>>,
    pub live: &'a WidgetLive,
}

/// The scene of `cfg` for a picture `size` pixels, the changes under way kept in `motion`.
pub(crate) fn compose(
    cfg: &WidgetConfig,
    size: (u32, u32),
    around: &Around<'_, '_>,
    motion: &mut Motion,
) -> Scene {
    let mut scene = Scene::new(size.0, size.1);
    let look = Look::of(cfg, around.light);
    let (b, _) = Boxes::of(size.0, size.1, !cfg.title.trim().is_empty());
    draw_style(&mut scene, cfg, &b, &look);
    if let Some(font) = around.font {
        draw_title(&mut scene, cfg, &b, &look, font);
    }
    motion.begin(around.time.elapsed);
    let mut ctx = ctx::Ctx {
        canvas: &mut scene,
        cfg,
        b,
        look,
        time: around.time,
        font: around.font,
        live: around.live,
        motion,
    };
    match cfg.kind {
        WidgetKind::TimerPomodoro => draw::timer(&mut ctx),
        WidgetKind::Countdown => draw::countdown(&mut ctx),
        WidgetKind::MoonSun => draw::moon_sun(&mut ctx),
        WidgetKind::PhotoFrame => draw::photos(&mut ctx),
        WidgetKind::QuoteOfDay => words::quote(&mut ctx),
        WidgetKind::TodoList => words::todo(&mut ctx),
        WidgetKind::MessageBoard => words::message(&mut ctx),
        WidgetKind::WeatherLocal => words::draw_weather(&mut ctx),
        WidgetKind::AudioScope => match cfg.mode_name() {
            "radial" => media::radial(&mut ctx),
            "oscilloscope" => media::oscilloscope(&mut ctx),
            "vu" => media::vu(&mut ctx),
            _ => media::vinyl(&mut ctx),
        },
        WidgetKind::HabitGrid => productivity::habit_grid(&mut ctx),
        WidgetKind::DayAgenda => productivity::day_agenda(&mut ctx),
        WidgetKind::SystemHud => telemetry::system_hud(&mut ctx),
        WidgetKind::StatusTiles => productivity::status_tiles(&mut ctx),
        WidgetKind::BreathPacer => wellness::breath_pacer(&mut ctx),
        WidgetKind::KineticType => media::kinetic(&mut ctx),
    }
    motion.end();
    scene
}

/// The brightest light `cfg` is drawn with: `0.96` of its `peak`, scaled by its colour alpha.
pub(crate) fn peak_of(cfg: &WidgetConfig) -> f32 {
    let peak = if cfg.peak.is_finite() {
        cfg.peak.clamp(0.05, 1.0)
    } else {
        1.0
    };
    let alpha = if cfg.color[3].is_finite() {
        cfg.color[3].clamp(0.0, 1.0)
    } else {
        1.0
    };
    0.96 * peak * alpha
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
/// The picture is of things as they are: a change is only seen by a [`WidgetSource`], which
/// draws one picture after another.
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
    let size = (width.max(64), height.max(64));
    let around = Around {
        time,
        light,
        font,
        live,
    };
    let scene = compose(cfg, size, &around, &mut Motion::default());
    let frame = Stage::default().paint(scene, size, font, peak_of(cfg), (0, 0));
    Arc::try_unwrap(frame).unwrap_or_else(|shared| (*shared).clone())
}

/// How many times a second a widget looks at the world again even when nothing it knows of is
/// changing: the music and the breath never stand still, the readings come twice a second, and
/// every other widget needs it once. While a widget says it is moving it is drawn
/// [`motion::MOVING_FPS`] times a second whatever its rate.
#[must_use]
pub fn redraw_rate(cfg: &WidgetConfig) -> f64 {
    match cfg.kind {
        WidgetKind::AudioScope | WidgetKind::BreathPacer | WidgetKind::KineticType => {
            motion::MOVING_FPS
        }
        WidgetKind::SystemHud => 2.0,
        _ => 1.0,
    }
}
