//! The weather widget's forecast from the internet, only when the user turned internet on for
//! that widget and typed the place it is for.
//!
//! Two requests to Open-Meteo (no account, no key): the place's name, as the user typed it, to
//! `geocoding-api.open-meteo.com`, which answers with its coordinates; then those coordinates,
//! rounded to three decimals, to `api.open-meteo.com` for the temperature now, the sky and the
//! next twelve hours. Nothing else about the user or the show is sent. lumap has no HTTP crate: the requests go through a
//! [`Fetcher`], which by default runs `curl` (as the updater does); tests give a fake one.
//! Fetching happens on a thread, never in a frame, at most every [`REFRESH`] (sooner after a
//! failure, [`RETRY`]); the result is written in the same words a user would type, so the
//! widget draws it the way it draws typed weather, and a failure is a plain sentence on it.

use std::fmt::Write as _;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long a forecast is kept before it is fetched again.
pub const REFRESH: Duration = Duration::from_mins(30);
/// How long after a failure it is tried again.
pub const RETRY: Duration = Duration::from_mins(5);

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
        let out = Command::new("curl")
            .args(["-sSfL", "--proto", "=https", "--max-time", "15", url])
            .output()
            .map_err(|_| "curl is not installed".to_string())?;
        if !out.status.success() {
            return Err("the weather service could not be reached".into());
        }
        String::from_utf8(out.stdout).map_err(|_| "the weather service sent nonsense".into())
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
pub fn parse_place(body: &str, asked: &str) -> Result<Place, String> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "the weather service sent nonsense".to_string())?;
    let first = v
        .get("results")
        .and_then(|r| r.get(0))
        .ok_or_else(|| format!("no place called {}", asked.trim()))?;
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
        _ => Err(format!("no place called {}", asked.trim())),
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
    let bad = || "the weather service sent nonsense".to_string();
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| bad())?;
    let current = v.get("current").ok_or_else(bad)?;
    let temp_c = current
        .get("temperature_2m")
        .and_then(serde_json::Value::as_f64)
        .filter(|t| t.is_finite())
        .ok_or_else(bad)?;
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

/// Fetches the forecast for `place` and writes it as the widget's text.
///
/// # Errors
/// A plain sentence for the widget to show.
pub fn fetch(fetcher: &dyn Fetcher, place: &str) -> Result<String, String> {
    let found = parse_place(&fetcher.get(&place_url(place))?, place)?;
    let forecast = parse_forecast(&fetcher.get(&forecast_url(found.lat, found.lon))?)?;
    Ok(forecast.as_text(&found.name))
}

#[derive(Default)]
struct Shared {
    /// The place, the answer and when it came.
    last: Option<(String, Result<String, String>, Instant)>,
    running: bool,
}

/// Fetches on a thread and keeps the last answer.
pub struct WeatherFeed {
    fetcher: Arc<dyn Fetcher>,
    shared: Arc<Mutex<Shared>>,
    worker: Option<JoinHandle<()>>,
}

impl Default for WeatherFeed {
    fn default() -> Self {
        Self::new(Arc::new(Curl))
    }
}

impl WeatherFeed {
    /// A feed that fetches through `fetcher`.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        Self {
            fetcher,
            shared: Arc::default(),
            worker: None,
        }
    }

    /// What the widget shows for `place` now: the last answer for it (`None` before the first
    /// comes). Starts a fetch on a thread when there is none for `place` or it has gone stale;
    /// never waits for one.
    pub fn poll(&mut self, place: &str) -> Option<Result<String, String>> {
        let place = place.trim();
        let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let current = s.last.as_ref().filter(|(p, _, _)| p == place);
        let stale = current.is_none_or(|(_, answer, at)| {
            at.elapsed() >= if answer.is_ok() { REFRESH } else { RETRY }
        });
        let shown = current.map(|(_, answer, _)| answer.clone());
        if stale && !s.running && !place.is_empty() {
            s.running = true;
            drop(s);
            let fetcher = stood_in(place).unwrap_or_else(|| Arc::clone(&self.fetcher));
            let shared = Arc::clone(&self.shared);
            let place = place.to_string();
            self.worker = std::thread::Builder::new()
                .name("lumap-weather".into())
                .spawn(move || {
                    let answer = fetch(fetcher.as_ref(), &place);
                    let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    s.last = Some((place, answer, Instant::now()));
                    s.running = false;
                })
                .ok();
            if self.worker.is_none() {
                self.shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .running = false;
            }
        }
        shown
    }

    /// Waits for a fetch under way to finish (for tests and closing).
    pub fn wait(&mut self) {
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

/// What each place's weather is waiting for or why it did not come, for the inspector: nothing of
/// it is said on the wall.
static WAITING: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The words a widget draws for `place` when `answer` is what came of asking: the weather, or
/// none, and then the inspector can say why (see [`waiting_for`]).
pub(super) fn on_the_wall(place: &str, answer: Option<Result<String, String>>) -> String {
    let mut all = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let place = place.trim();
    all.retain(|(of, _)| of != place);
    match answer {
        Some(Ok(text)) => text,
        other => {
            // More places than anyone types: the oldest goes.
            if all.len() >= 32 {
                all.remove(0);
            }
            all.push((place.to_string(), shown_text(place, other)));
            String::new()
        }
    }
}

/// What the weather for `place` is waiting for, or why it did not come; `None` once it is there
/// or before anything asked.
#[must_use]
pub fn waiting_for(place: &str) -> Option<String> {
    if place.trim().is_empty() {
        return Some(shown_text(place, None));
    }
    let all = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    all.iter()
        .find(|(of, _)| of == place.trim())
        .map(|(_, said)| said.clone())
}

/// What is said of a place's weather: what was fetched, a plain sentence when fetching
/// failed, or a word that it is on its way.
#[must_use]
pub fn shown_text(place: &str, answer: Option<Result<String, String>>) -> String {
    if place.trim().is_empty() {
        return "Type the place the weather is for".into();
    }
    match answer {
        Some(Ok(text)) => text,
        Some(Err(why)) => format!("No weather: {why}"),
        None => format!("Fetching the weather for {}...", place.trim()),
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

    /// Answers from a fixed table and counts what it was asked.
    #[derive(Default)]
    struct Fake {
        asked: Mutex<Vec<String>>,
        calls: AtomicUsize,
        fail: bool,
    }

    impl Fetcher for Fake {
        fn get(&self, url: &str) -> Result<String, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.to_string());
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
        assert!(parse_place(r#"{"results":[]}"#, " Nowhere ")
            .unwrap_err()
            .contains("Nowhere"));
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
        assert_eq!(feed.poll("Lagos"), None, "nothing yet, and no waiting");
        feed.wait();
        let shown = feed.poll("Lagos").unwrap().unwrap();
        assert!(shown.starts_with("28 C"), "{shown}");
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2, "place, then forecast");
        // Fresh: asked again, nothing is fetched.
        feed.wait();
        assert!(feed.poll("Lagos").is_some());
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        // Another place is fetched for; until it comes the old place's answer is not shown.
        assert_eq!(feed.poll("Accra"), None);
        feed.wait();
        assert_eq!(fake.calls.load(Ordering::SeqCst), 4);
        // No place, no request.
        assert_eq!(feed.poll("  "), None);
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
        cfg.allow_internet = true;
        crate::FrameSource::configure(&mut src, &lumap_core::project::SourceKind::Widget(cfg));
        let waiting = crate::FrameSource::frame(&mut src, 1.0).unwrap();
        assert!(
            waiting_for("Lagos").is_some_and(|s| s.contains("Fetching")),
            "said in the inspector, not on the wall"
        );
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
        let _ = feed.poll("Stand-in Town");
        feed.wait();
        assert_eq!(stand_in_for.calls.load(Ordering::SeqCst), 2);
        assert_eq!(own.calls.load(Ordering::SeqCst), 0);
        // Any other place still goes through the feed's own.
        let _ = feed.poll("Lagos");
        feed.wait();
        assert_eq!(own.calls.load(Ordering::SeqCst), 2);
        assert_eq!(stand_in_for.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failure_is_a_plain_sentence_on_the_widget() {
        let fake = Arc::new(Fake {
            fail: true,
            ..Fake::default()
        });
        let mut feed = WeatherFeed::new(fake);
        let _ = feed.poll("Lagos");
        feed.wait();
        let answer = feed.poll("Lagos");
        assert_eq!(
            shown_text("Lagos", answer),
            "No weather: the weather service could not be reached"
        );
        assert_eq!(
            shown_text("Lagos", None),
            "Fetching the weather for Lagos..."
        );
        assert_eq!(shown_text(" ", None), "Type the place the weather is for");
        assert_eq!(shown_text("x", Some(Ok("12 C".into()))), "12 C");
    }
}
