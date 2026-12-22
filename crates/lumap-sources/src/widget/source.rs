//! [`WidgetSource`]: a widget as a live source of the show, redrawn when its picture changes,
//! taking in the timer, the weather it may fetch, the music, the track and the readings.

use super::age::LocalTime;
use super::forecasts::Shown;
use super::{
    draw_over, redraw_key, shaped_size, weather, FpsMeter, StillLayer, TrackInfo, WidgetLive,
    WidgetTime,
};
use crate::live_input::now_playing::{MediaFeed, SystemMediaFeed};
use crate::live_input::telemetry::{Reading, SystemTelemetry, TelemetryFeed};
use crate::room_light::LightAdaptation;
use crate::timepiece::{SystemClock, WallClock};
use crate::{AudioPulse, Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::project::{Project, SourceKind, WidgetConfig, WidgetKind};
use lumap_core::sun::SunLocation;
use std::sync::Arc;

/// How bright a forecast that is no longer new is drawn, of what the widget is.
const FAINT: f32 = 0.55;

/// `config` with `text` for its words, fainter when they are old.
pub(super) fn with_words(config: &WidgetConfig, text: &str, old: bool) -> WidgetConfig {
    let mut cfg = config.clone();
    cfg.text = text.to_string();
    if old {
        cfg.peak = (cfg.peak * FAINT).max(0.05);
    }
    cfg
}

/// Live [`FrameSource`] rendering [`WidgetConfig`].
pub struct WidgetSource {
    config: WidgetConfig,
    font: Option<FontRef<'static>>,
    light: Option<LightAdaptation>,
    /// Where the show is, from the project's Ambient scene (sunrise and sunset).
    pub(super) place: Option<SunLocation>,
    /// The weather fetched for a `WeatherLocal` widget allowed the internet (made when first
    /// needed), and the words last drawn from it.
    weather: Option<weather::WeatherFeed>,
    pub(super) weather_shown: Option<String>,
    /// Those words are old: they are drawn fainter.
    weather_old: bool,
    /// Seconds the timer has run since its last reset.
    timer: f64,
    /// The frame-clock time last seen, to advance the timer by.
    last_t: Option<f64>,
    last_key: Option<i64>,
    cached: Option<Arc<Frame>>,
    /// The part of the picture that does not move, drawn once and kept.
    layer: StillLayer,
    /// The shape of the surface the widget is shown on, once told.
    aspect: Option<f64>,
    /// The file loader's count of what it had brought when the picture was drawn: when it
    /// moves on, a photo or a file arrived and the widget draws again at once.
    files_seen: u64,
    /// The music, the track and the readings the moving widgets draw.
    live: WidgetLive,
    /// The last 24th of a second the scope stepped on.
    audio_tick: Option<i64>,
    /// The media session, for the vinyl label and the lyrics (made when first needed).
    media: Option<Box<dyn MediaFeed>>,
    /// The computer's readings, for the HUD (made when first needed).
    telemetry: Option<Box<dyn TelemetryFeed>>,
    /// The readings come from a system lumap cannot read: an empty one is logged every two
    /// seconds so the frame rate still shows.
    telemetry_quiet: bool,
    hud_tick: Option<i64>,
    fps: FpsMeter,
    clock: Box<dyn WallClock>,
    last_offset: Option<i32>,
}

impl WidgetSource {
    /// Creates a new widget source rendered at [`super::widget_size`] until it is told the
    /// shape of its surface.
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            font: crate::banner::font(),
            light: None,
            place: None,
            weather: None,
            weather_shown: None,
            weather_old: false,
            timer: 0.0,
            last_t: None,
            last_key: None,
            cached: None,
            layer: StillLayer::default(),
            aspect: None,
            files_seen: 0,
            live: WidgetLive::default(),
            audio_tick: None,
            media: None,
            telemetry: None,
            telemetry_quiet: false,
            hud_tick: None,
            fps: FpsMeter::default(),
            clock: Box::new(SystemClock),
            last_offset: None,
        }
    }

    /// A widget whose clock and time-zone readiness come from `clock` (used in tests).
    #[must_use]
    pub fn with_clock(config: WidgetConfig, clock: Box<dyn WallClock>) -> Self {
        Self {
            clock,
            ..Self::new(config)
        }
    }

    /// A widget whose track comes from `feed` and whose readings from `readings` (tests).
    #[must_use]
    pub fn with_feeds(
        config: WidgetConfig,
        feed: Box<dyn MediaFeed>,
        readings: Box<dyn TelemetryFeed>,
    ) -> Self {
        Self {
            media: Some(feed),
            telemetry: Some(readings),
            ..Self::new(config)
        }
    }

    /// The same widget on `clock`: with [`WidgetSource::with_feeds`], one that reads nothing of
    /// the computer it runs on.
    #[cfg(test)]
    pub(super) fn on_clock(mut self, clock: Box<dyn WallClock>) -> Self {
        self.clock = clock;
        self
    }

    /// How many times the part that does not move has been drawn: once, until something it is
    /// drawn from changes.
    #[must_use]
    pub fn still_drawn(&self) -> u64 {
        self.layer.drawn()
    }

    /// What the widget last drew from beyond its settings.
    #[must_use]
    pub fn live(&self) -> &WidgetLive {
        &self.live
    }

    /// Takes in the track, the readings and the music for the moving widgets; true when
    /// something came that the picture should show at once.
    fn poll_live(&mut self, t: f64) -> bool {
        let kind = self.config.kind;
        let mut fresh = false;
        let wants_track = kind == WidgetKind::KineticType
            || (kind == WidgetKind::AudioScope && self.config.mode_name() == "vinyl");
        if wants_track {
            let feed = self
                .media
                .get_or_insert_with(|| Box::new(SystemMediaFeed::default()));
            if let Some((_, reading)) = feed.latest(false) {
                let track = TrackInfo::from_reading(&reading);
                fresh |= track.as_ref().map(|t| (&t.title, t.playing))
                    != self.live.track.as_ref().map(|t| (&t.title, t.playing));
                self.live.track = track;
            }
        }
        if kind == WidgetKind::SystemHud {
            fresh |= self.poll_readings(t);
        }
        if kind == WidgetKind::AudioScope {
            let tick = (t * 24.0).floor() as i64;
            if self.audio_tick != Some(tick) {
                self.audio_tick = Some(tick);
                self.live.step_audio();
            }
        }
        fresh
    }

    /// Takes the latest reading of the computer into the HUD's history.
    fn poll_readings(&mut self, t: f64) -> bool {
        if self.telemetry.is_none() {
            self.telemetry_quiet = !SystemTelemetry::supported();
            self.telemetry = Some(Box::new(SystemTelemetry::default()));
        }
        let got = self.telemetry.as_mut().and_then(|f| f.latest());
        let tick = (t / 2.0).floor() as i64;
        let reading = match got {
            Some((_, r)) => Some(r),
            None if self.telemetry_quiet && self.hud_tick != Some(tick) => Some(Reading::default()),
            None => None,
        };
        let Some(reading) = reading else {
            return false;
        };
        self.hud_tick = Some(tick);
        self.live
            .hud
            .get_or_insert_with(Default::default)
            .push(reading, self.fps.fps);
        true
    }

    /// A widget whose weather, if it fetches any, comes through `feed` (used in tests).
    #[must_use]
    pub fn with_weather(config: WidgetConfig, feed: weather::WeatherFeed) -> Self {
        Self {
            weather: Some(feed),
            ..Self::new(config)
        }
    }

    /// What a `WeatherLocal` widget allowed the internet shows: the fetched forecast (with its
    /// age once it is old), a sentence while the first comes, or `--`. `None` for every other
    /// widget, which draws its own text.
    fn weather_text(&mut self) -> Option<Shown> {
        let cfg = &self.config;
        if cfg.kind != WidgetKind::WeatherLocal || !cfg.allow_internet {
            return None;
        }
        let now = LocalTime {
            unix: self.clock.unix_secs(),
            offset: self.clock.utc_offset(),
        };
        let feed = self
            .weather
            .get_or_insert_with(weather::WeatherFeed::default);
        Some(feed.poll(&cfg.place, now))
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
        if matches!(
            self.config.kind,
            WidgetKind::DayAgenda
                | WidgetKind::Countdown
                | WidgetKind::MoonSun
                | WidgetKind::QuoteOfDay
                | WidgetKind::HabitGrid
        ) && !self.clock.ready()
        {
            return None;
        }
        self.fps.tick(t);
        let (fetched, old) = self
            .weather_text()
            .map_or((None, false), |s| (Some(s.text), s.old));
        if fetched != self.weather_shown || old != self.weather_old {
            self.weather_old = old;
            self.weather_shown = fetched;
            self.cached = None;
        }
        if self.poll_live(t) {
            self.cached = None;
        }
        let files = super::files::changes();
        if files != self.files_seen {
            self.files_seen = files;
            // Looked at again, not thrown away: a file of another widget's changes nothing here.
            self.last_key = None;
        }
        let offset = self.clock.utc_offset();
        if self.last_offset != Some(offset) {
            self.last_offset = Some(offset);
            self.cached = None;
        }
        let key = redraw_key(&self.config, t);
        if self.last_key != Some(key) || self.cached.is_none() {
            self.last_key = Some(key);
            let size = shaped_size(&self.config, self.aspect);
            let time = WidgetTime {
                elapsed: t,
                timer: self.timer,
                unix: self.clock.unix_secs(),
                utc_offset: offset,
                place: self.place,
            };
            let fetched = self
                .weather_shown
                .as_ref()
                .map(|text| with_words(&self.config, text, self.weather_old));
            self.cached = Some(draw_over(
                &mut self.layer,
                self.cached.as_ref(),
                fetched.as_ref().unwrap_or(&self.config),
                size,
                &time,
                self.light,
                self.font.as_ref(),
                &self.live,
            ));
        }
        self.cached.clone()
    }

    fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        self.live.pulse = pulse.clamped();
    }

    fn set_audio_bands(&mut self, bands: Option<crate::bands::Bands>) {
        self.live.heard_bands = bands;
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

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        let was = shaped_size(&self.config, self.aspect);
        self.aspect = aspect;
        if shaped_size(&self.config, aspect) == was {
            return false;
        }
        self.cached = None;
        true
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
