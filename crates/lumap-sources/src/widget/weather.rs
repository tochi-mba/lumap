//! The weather widget's forecast from the internet, only when the user turned internet on for
//! that widget and typed the place it is for.
//!
//! Two requests to Open-Meteo (no account, no key): the place's name, as the user typed it, to
//! `geocoding-api.open-meteo.com`, which answers with its coordinates; then those coordinates,
//! rounded to three decimals, to `api.open-meteo.com` for the temperature now, the sky and the
//! next twelve hours. The name is sent once: after that lumap remembers where it is. Nothing else
//! about the user or the show is sent. lumap has no HTTP crate: the requests go through a
//! [`Fetcher`], which by default runs `curl` (as the updater does); tests give a fake one.
//! Fetching happens on a thread, never in a frame, at most every half hour (sooner after a
//! failure); the result is written in the same words a user would type, so the widget draws it
//! the way it draws typed weather. When it cannot be had the last one stays with its age, and the
//! reason is said at the computer ([`says`]), never on the wall ([`super::forecasts`]).

use super::age::LocalTime;
use super::forecasts::{Forecasts, Shown};

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread::JoinHandle;

/// Why there is no new forecast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The service knows no place of this name.
    NoPlace(String),
    /// The service could not be reached, or sent something else.
    Down(String),
}

impl Trouble {
    /// What went wrong without the place's name, for the log.
    #[must_use]
    pub fn kind(&self) -> &str {
        match self {
            Self::NoPlace(_) => "the weather service knows no place of that name",
            Self::Down(why) => why,
        }
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoPlace(name) => write!(f, "no place called {name}"),
            Self::Down(why) => f.write_str(why),
        }
    }
}

fn nonsense() -> String {
    "the weather service sent nonsense".into()
}

/// Gets the body of an `https` address.
pub trait Fetcher: Send + Sync {
    /// The body, or a short reason it could not be had.
    ///
    /// # Errors
    /// A sentence saying what went wrong.
    fn get(&self, url: &str) -> Result<String, String>;
}

/// Fetchers that stand in for a feed's own for one place each, by the place's name as typed.
/// Tests give each a place of its own, so tests running side by side never share one.
static STAND_INS: Mutex<Vec<(String, Arc<dyn Fetcher>)>> = Mutex::new(Vec::new());

/// From now on every fetch for `place`, by any feed, goes through `fetcher` instead of the
/// feed's own (`curl` in the app). This is how a test counts the requests a whole show makes,
/// with nothing sent: for instance that a show someone sent fetches nothing before the
/// internet is ticked here.
pub fn stand_in(place: &str, fetcher: Arc<dyn Fetcher>) {
    let place = place.trim();
    let mut all = STAND_INS.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|(p, _)| p != place);
    all.push((place.to_string(), fetcher));
}

/// The fetcher standing in for `place`, if a test gave one.
fn stood_in(place: &str) -> Option<Arc<dyn Fetcher>> {
    STAND_INS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(p, _)| p == place)
        .map(|(_, f)| Arc::clone(f))
}

/// Fetches with `curl` from the path (Windows 10 and later ship it).
#[derive(Debug, Default, Clone, Copy)]
pub struct Curl;

impl Fetcher for Curl {
    fn get(&self, url: &str) -> Result<String, String> {
        let out = crate::live_input::background("curl")
            .args([
                "-q",
                "--globoff",
                "-sSf",
                "--max-redirs",
                "0",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "5",
                "--max-time",
                "15",
            ])
            .args(["--max-filesize", "1000000", "--url", url])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|_| "curl is not installed".to_string())?;
        if !out.status.success() {
            return Err("the weather service could not be reached".into());
        }
        String::from_utf8(out.stdout).map_err(|_| nonsense())
    }
}

/// `text` made safe to put in an address's query.
#[must_use]
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(b));
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// The address that finds where `place` is.
#[must_use]
pub fn place_url(place: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=1&format=json&name={}",
        encode(place)
    )
}

/// The address of the forecast at `lat`, `lon`.
#[must_use]
pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}\
         &current=temperature_2m,weather_code&hourly=temperature_2m&forecast_hours=12"
    )
}

/// Where a place is: its coordinates and its name as the service spells it.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Degrees north.
    pub lat: f64,
    /// Degrees east.
    pub lon: f64,
    /// Its name.
    pub name: String,
}

/// Reads the first place out of a geocoding answer.
///
/// # Errors
/// When the answer names no place, or is not the answer expected.
pub fn parse_place(body: &str, asked: &str) -> Result<Place, Trouble> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| Trouble::Down(nonsense()))?;
    let nowhere = || Trouble::NoPlace(asked.trim().to_string());
    let first = v
        .get("results")
        .and_then(|r| r.get(0))
        .ok_or_else(nowhere)?;
    let num = |k: &str| first.get(k).and_then(serde_json::Value::as_f64);
    match (num("latitude"), num("longitude")) {
        (Some(lat), Some(lon)) if lat.is_finite() && lon.is_finite() => Ok(Place {
            lat,
            lon,
            name: first
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(asked)
                .to_string(),
        }),
        _ => Err(nowhere()),
    }
}

/// The weather now and for the next hours.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// The temperature now, in degrees Celsius.
    pub temp_c: f64,
    /// The WMO weather code now.
    pub code: u32,
    /// The temperature in each of the coming hours.
    pub hourly: Vec<f64>,
}

/// Reads a forecast answer.
///
/// # Errors
/// When the answer is not the answer expected.
pub fn parse_forecast(body: &str) -> Result<Forecast, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| nonsense())?;
    let current = v.get("current").ok_or_else(nonsense)?;
    let temp_c = current
        .get("temperature_2m")
        .and_then(serde_json::Value::as_f64)
        .filter(|t| t.is_finite())
        .ok_or_else(nonsense)?;
    let code = current
        .get("weather_code")
        .and_then(serde_json::Value::as_u64)
        .and_then(|c| u32::try_from(c).ok())
        .unwrap_or(0);
    let hourly = v
        .get("hourly")
        .and_then(|h| h.get("temperature_2m"))
        .and_then(serde_json::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(serde_json::Value::as_f64)
                .filter(|t| t.is_finite())
                .take(12)
                .collect()
        })
        .unwrap_or_default();
    Ok(Forecast {
        temp_c,
        code,
        hourly,
    })
}

/// The sky for a WMO weather code, in a few words.
#[must_use]
pub fn sky(code: u32) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61 | 80 => "Light rain",
        63 | 81 => "Rain",
        65 | 82 => "Heavy rain",
        66 | 67 => "Freezing rain",
        71 | 85 => "Light snow",
        73 | 75 | 77 | 86 => "Snow",
        95..=99 => "Thunderstorm",
        _ => "Weather",
    }
}

impl Forecast {
    /// The forecast without its first `gone` hours, which have passed.
    #[must_use]
    pub fn without_hours(&self, gone: usize) -> Self {
        Self {
            hourly: self.hourly.iter().skip(gone).copied().collect(),
            ..self.clone()
        }
    }

    /// The forecast in the words a user would type for the widget: the temperature and sky on
    /// the first line (with the place), the coming hours on the second.
    #[must_use]
    pub fn as_text(&self, place: &str) -> String {
        let hours: Vec<String> = self
            .hourly
            .iter()
            .map(|t| format!("{:.0}", t.round()))
            .collect();
        let mut text = format!("{:.0} C {} in {place}", self.temp_c.round(), sky(self.code));
        if !hours.is_empty() {
            text.push('\n');
            text.push_str(&hours.join(" "));
        }
        text
    }
}

/// The forecasts of every widget in the app.
static KEPT: LazyLock<Arc<Forecasts>> = LazyLock::new(Arc::default);

/// Why the wall has no new weather for `place`, and what it shows meanwhile, for the widget's
/// settings. `None` when all is well.
#[must_use]
pub fn says(place: &str, now: LocalTime) -> Option<String> {
    KEPT.says(place, now)
}

/// [`says`], when a widget shows the place and what it shows is old or nothing.
#[must_use]
pub fn trouble(place: &str, now: LocalTime) -> Option<String> {
    KEPT.trouble(place, now)
}

/// Asks for `place` at the next frame a widget shows it, without waiting for its turn.
pub fn try_now(place: &str) {
    KEPT.try_now(place);
}

/// Fetches on a thread and keeps the last answers.
pub struct WeatherFeed {
    fetcher: Arc<dyn Fetcher>,
    kept: Arc<Forecasts>,
    worker: Option<JoinHandle<()>>,
}

impl Default for WeatherFeed {
    /// The app's: `curl`, and the forecasts all widgets share.
    fn default() -> Self {
        Self {
            fetcher: Arc::new(Curl),
            kept: Arc::clone(&KEPT),
            worker: None,
        }
    }
}

impl WeatherFeed {
    /// A feed that fetches through `fetcher` and keeps its forecasts to itself.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        Self {
            fetcher,
            kept: Arc::default(),
            worker: None,
        }
    }

    /// What the widget shows for `place` at `now`. Starts a fetch on a thread when one is due;
    /// never waits for it.
    pub fn poll(&mut self, place: &str, now: LocalTime) -> Shown {
        if self.kept.claim(place, now) {
            let fetcher = stood_in(place.trim()).unwrap_or_else(|| Arc::clone(&self.fetcher));
            let kept = Arc::clone(&self.kept);
            let place = place.to_string();
            // Without a thread the request counts as lost, and is made again in a while.
            self.worker = std::thread::Builder::new()
                .name("lumap-weather".into())
                .spawn(move || kept.ask(fetcher.as_ref(), &place, now))
                .ok();
        }
        self.kept.shown(place, now)
    }

    /// Waits for a fetch under way to finish (for tests and closing).
    pub fn wait(&mut self) {
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PLACE: &str = r#"{"results":[{"name":"Lagos","latitude":6.455,"longitude":3.394}]}"#;
    const FORECAST: &str = r#"{"current":{"temperature_2m":28.4,"weather_code":61},
        "hourly":{"temperature_2m":[28.4,28.9,29.6,30.1]}}"#;

    /// Monday 7 June 2027, 09:00 in UTC.
    const NOW: LocalTime = LocalTime {
        unix: 1_812_358_800,
        offset: 0,
    };

    /// Answers from a fixed table and counts what it was asked.
    #[derive(Default)]
    struct Fake {
        asked: Mutex<Vec<String>>,
        calls: AtomicUsize,
        fail: bool,
        /// No answer comes while a test holds this.
        gate: Mutex<()>,
    }

    impl Fetcher for Fake {
        fn get(&self, url: &str) -> Result<String, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.to_string());
            drop(self.gate.lock().unwrap_or_else(PoisonError::into_inner));
            if self.fail {
                return Err("the weather service could not be reached".into());
            }
            Ok(if url.contains("geocoding") {
                PLACE
            } else {
                FORECAST
            }
            .to_string())
        }
    }

    #[test]
    fn the_place_is_the_only_thing_sent_and_it_is_escaped() {
        assert_eq!(encode(" Sao Paulo & co "), "Sao+Paulo+%26+co");
        assert_eq!(encode("Zurich?x=1"), "Zurich%3Fx%3D1");
        let url = place_url("New York");
        assert!(url.starts_with("https://geocoding-api.open-meteo.com/"));
        assert!(url.ends_with("name=New+York"));
        let url = forecast_url(6.4551, 3.3942);
        assert!(url.contains("latitude=6.455&longitude=3.394"), "{url}");
    }

    #[test]
    fn answers_are_read_into_words_the_widget_already_draws() {
        let place = parse_place(PLACE, "lagos").unwrap();
        assert_eq!(place.name, "Lagos");
        assert!((place.lat - 6.455).abs() < 1e-9);
        assert_eq!(
            parse_place(r#"{"results":[]}"#, " Nowhere ").unwrap_err(),
            Trouble::NoPlace("Nowhere".into())
        );
        assert!(parse_place(r#"{"generationtime_ms":0.2}"#, "x").is_err());
        assert!(parse_place("<html>", "x").is_err());
        let f = parse_forecast(FORECAST).unwrap();
        assert_eq!(f.code, 61);
        assert_eq!(f.hourly.len(), 4);
        assert!(parse_forecast(r#"{"current":{}}"#).is_err());
        let text = f.as_text("Lagos");
        assert_eq!(text, "28 C Light rain in Lagos\n28 29 30 30");
        let drawn = crate::widget::weather(&text);
        assert_eq!(drawn.temp.as_deref(), Some("28 C"));
        assert_eq!(drawn.sky, "Light rain in Lagos");
        assert_eq!(drawn.hourly.len(), 4);
        assert_eq!(sky(0), "Clear");
        assert_eq!(sky(97), "Thunderstorm");
        assert_eq!(sky(1234), "Weather");
    }

    #[test]
    fn the_feed_fetches_on_a_thread_once_and_keeps_the_answer() {
        let fake = Arc::new(Fake::default());
        let mut feed = WeatherFeed::new(fake.clone());
        // The fetch may be done before the frame looks: either way there is no waiting.
        let _ = feed.poll("Lagos", NOW);
        feed.wait();
        let shown = feed.poll("Lagos", NOW).text;
        assert!(shown.starts_with("28 C"), "{shown}");
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2, "place, then forecast");
        // Fresh: asked again, nothing is fetched.
        feed.wait();
        assert_eq!(feed.poll("Lagos", NOW).text, shown);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        // Another place is fetched for, once, and the first is still there.
        let _ = feed.poll("Accra", NOW);
        feed.wait();
        assert_eq!(fake.calls.load(Ordering::SeqCst), 4);
        assert_eq!(feed.poll("Lagos", NOW).text, shown);
        // No place, no request.
        assert!(feed.poll("  ", NOW).text.starts_with("Type the place"));
        feed.wait();
        assert_eq!(fake.calls.load(Ordering::SeqCst), 4);
        let asked = fake.asked.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(asked.iter().all(|u| u.starts_with("https://")));
        assert!(asked[2].ends_with("name=Accra"));
    }

    #[test]
    fn the_widget_fetches_only_when_allowed_and_draws_what_came() {
        use lumap_core::project::{WidgetConfig, WidgetKind};
        let fake = Arc::new(Fake::default());
        let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
        cfg.place = "Lagos".into();
        cfg.text = "14 C Clear sky".into();
        // Internet off: the typed weather, and nothing asked.
        let mut src =
            crate::widget::WidgetSource::with_weather(cfg.clone(), WeatherFeed::new(fake.clone()));
        let typed = crate::FrameSource::frame(&mut src, 1.0).unwrap();
        src.wait_for_weather();
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
        // Internet on: asked on a thread; the frame does not wait, and then shows the answer.
        // The answer is held back until the first frame is drawn: it may otherwise come before.
        let no_answer_yet = fake.gate.lock().unwrap();
        cfg.allow_internet = true;
        crate::FrameSource::configure(&mut src, &lumap_core::project::SourceKind::Widget(cfg));
        let waiting = crate::FrameSource::frame(&mut src, 1.0).unwrap();
        assert_eq!(
            src.weather_shown.as_deref(),
            Some("Fetching the weather for Lagos...")
        );
        drop(no_answer_yet);
        src.wait_for_weather();
        let fetched = crate::FrameSource::frame(&mut src, 1.0).unwrap();
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            src.weather_shown.as_deref(),
            Some("28 C Light rain in Lagos\n28 29 30 30")
        );
        if crate::banner::font().is_some() {
            assert_ne!(typed.rgba, waiting.rgba);
            assert_ne!(waiting.rgba, fetched.rgba);
        }
    }

    #[test]
    fn a_stand_in_for_a_place_is_asked_instead_of_the_feeds_own_fetcher() {
        let own = Arc::new(Fake::default());
        let stand_in_for = Arc::new(Fake::default());
        stand_in(" Stand-in Town ", stand_in_for.clone());
        let mut feed = WeatherFeed::new(own.clone());
        let _ = feed.poll("Stand-in Town", NOW);
        feed.wait();
        assert_eq!(stand_in_for.calls.load(Ordering::SeqCst), 2);
        assert_eq!(own.calls.load(Ordering::SeqCst), 0);
        // Any other place still goes through the feed's own.
        let _ = feed.poll("Lagos", NOW);
        feed.wait();
        assert_eq!(own.calls.load(Ordering::SeqCst), 2);
        assert_eq!(stand_in_for.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failure_is_said_at_the_computer_and_never_on_the_wall() {
        let fake = Arc::new(Fake {
            fail: true,
            ..Fake::default()
        });
        let mut feed = WeatherFeed::new(fake);
        let _ = feed.poll("Lagos", NOW);
        feed.wait();
        assert_eq!(feed.poll("Lagos", NOW).text, "-- Weather in Lagos");
        let says = feed.kept.says("Lagos", NOW).unwrap();
        assert!(says.contains("the weather service could not be reached"));
        assert!(says.contains("The wall shows --."), "{says}");
        // The dashes stand where the temperature does.
        let drawn = crate::widget::weather("-- Weather in Lagos");
        assert_eq!(drawn.temp.as_deref(), Some("--"));
        assert_eq!(drawn.sky, "Weather in Lagos");
        let fresh = Forecasts::new();
        assert_eq!(
            fresh.shown("Lagos", NOW).text,
            "Fetching the weather for Lagos..."
        );
    }

    #[test]
    fn new_weather_widget_has_no_digits_before_first_reading() {
        use lumap_core::project::{WidgetConfig, WidgetKind};
        let cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
        assert!(cfg.text.is_empty());
        assert!(!cfg.allow_internet);
        let parsed = crate::widget::weather(&cfg.text);
        assert_eq!(parsed.temp, None);
        assert!(parsed.sky.is_empty());
        assert!(parsed.hourly.is_empty());

        let fake = Arc::new(Fake {
            fail: true,
            ..Fake::default()
        });
        let mut src =
            crate::widget::WidgetSource::with_weather(cfg.clone(), WeatherFeed::new(fake.clone()));
        let _ = crate::FrameSource::frame(&mut src, 1.0).unwrap();
        assert_eq!(src.weather_shown, None);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);

        // Opt-in enabled with no place yet: no digits invented.
        let mut no_place = cfg.clone();
        no_place.allow_internet = true;
        crate::FrameSource::configure(&mut src, &lumap_core::project::SourceKind::Widget(no_place));
        let _ = crate::FrameSource::frame(&mut src, 2.0).unwrap();
        let shown = src.weather_shown.as_deref().unwrap_or_default();
        assert!(!shown.chars().any(|c| c.is_ascii_digit()), "{shown}");

        // Opt-in enabled with a place whose first fetch fails: no digits invented.
        let mut with_place = cfg;
        with_place.allow_internet = true;
        with_place.place = "Lagos".into();
        crate::FrameSource::configure(
            &mut src,
            &lumap_core::project::SourceKind::Widget(with_place),
        );
        let _ = crate::FrameSource::frame(&mut src, 3.0).unwrap();
        src.wait_for_weather();
        let _ = crate::FrameSource::frame(&mut src, 4.0).unwrap();
        let shown = src.weather_shown.as_deref().unwrap_or_default();
        assert_eq!(shown, "-- Weather in Lagos");
        assert!(!shown.chars().any(|c| c.is_ascii_digit()), "{shown}");
    }

    #[test]
    fn an_old_forecast_is_drawn_fainter_and_a_new_one_is_not() {
        use lumap_core::project::{WidgetConfig, WidgetKind};
        let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
        cfg.peak = 0.8;
        let new = crate::widget::source::with_words(&cfg, "28 C Clear", false);
        assert_eq!(new.text, "28 C Clear");
        assert!((new.peak - 0.8).abs() < 1e-6);
        let old = crate::widget::source::with_words(&cfg, "28 C Clear", true);
        assert!(old.peak < 0.6, "{}", old.peak);
    }
}
