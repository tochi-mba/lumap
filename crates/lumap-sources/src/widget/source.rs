//! [`WidgetSource`]: a widget as a live source of the show, redrawn when its picture changes,
//! taking in the timer, the weather it may fetch, the music, the track and the readings.

use super::age::LocalTime;
use super::forecasts::Shown;
use super::motion::{drift, Motion};
use super::stage::Stage;
use super::{
    compose, peak_of, redraw_rate, weather, widget_size, Around, FpsMeter, TrackInfo, WidgetLive,
    WidgetTime,
};
use crate::live_input::now_playing::{MediaFeed, SystemMediaFeed};
use crate::live_input::telemetry::{Reading, SystemTelemetry, TelemetryFeed};
use crate::room_light::LightAdaptation;
use crate::timepiece::{SystemClock, WallClock};
use crate::{AudioPulse, Frame, FrameSource, ShownPlace};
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
    last_key: Option<[i64; 3]>,
    cached: Option<Arc<Frame>>,
    /// Where the widget is shown; `None` while no surface shows it.
    shown: Option<ShownPlace>,
    /// What is changing, and the picture it is painted on.
    motion: Motion,
    stage: Stage,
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
    /// Creates a new widget source, drawn at [`widget_size`] until a surface shows it.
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
            shown: None,
            motion: Motion::default(),
            stage: Stage::default(),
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
            || (kind == WidgetKind::AudioScope
                && matches!(self.config.mode_name(), "vinyl" | "radial"));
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

    /// The size it is drawn at now.
    fn size(&self) -> (u32, u32) {
        match self.shown {
            Some(place) if self.config.wide && place.aspect < 2.5 => ShownPlace {
                aspect: 2.5,
                short: place.short,
            }
            .picture(),
            Some(place) => place.picture(),
            None => widget_size(&self.config),
        }
    }

    /// The widget as it is at `time`: the same picture as the last when nothing is different.
    fn draw(&mut self, time: &WidgetTime) -> Arc<Frame> {
        let size = self.size();
        let around = Around {
            time,
            light: self.light,
            font: self.font.as_ref(),
            live: &self.live,
        };
        // The weather's words, fainter when they are old.
        let worded = self
            .weather_shown
            .as_ref()
            .map(|text| with_words(&self.config, text, self.weather_old));
        let cfg = worded.as_ref().unwrap_or(&self.config);
        let scene = compose(cfg, size, &around, &mut self.motion);
        let shift = drift(time.elapsed, f64::from(size.0.min(size.1)));
        let peak = peak_of(cfg);
        self.stage
            .paint(scene, size, self.font.as_ref(), peak, shift)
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
            self.cached = None;
        }
        let offset = self.clock.utc_offset();
        if self.last_offset != Some(offset) {
            self.last_offset = Some(offset);
            self.cached = None;
        }
        let unix = self.clock.unix_secs();
        // The seconds of the show, of the wall clock and of the timer do not turn together.
        let key = [
            (t * redraw_rate(&self.config)).floor() as i64,
            unix,
            self.timer.floor() as i64,
        ];
        if self.last_key != Some(key) || self.cached.is_none() || self.motion.due(t) {
            self.last_key = Some(key);
            let time = WidgetTime {
                elapsed: t,
                timer: self.timer,
                unix,
                utc_offset: offset,
                place: self.place,
            };
            self.cached = Some(self.draw(&time));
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
                if cfg.kind != self.config.kind {
                    // Another widget: nothing of the last one gives way to it.
                    self.motion = Motion::default();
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

    fn set_shown_place(&mut self, place: Option<ShownPlace>) -> bool {
        let before = self.size();
        self.shown = place;
        let changed = self.size() != before;
        if changed {
            self.cached = None;
        }
        changed
    }

    fn rests(&self) -> bool {
        true
    }

    fn rest(&mut self, t: f64) {
        // The timer keeps time while nothing shows it.
        self.advance(t);
    }
}
