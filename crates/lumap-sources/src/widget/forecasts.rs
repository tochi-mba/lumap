//! The forecasts lumap keeps, one for each place a weather widget names.
//!
//! A forecast is asked for every half hour while a widget shows it. When it cannot be had the
//! last one stays, and says how old it is ([`Forecasts::shown`]); after two days it is no longer
//! about today and the wall shows `--`. The reason never goes on the wall: it is for the person
//! at the computer ([`Forecasts::says`], [`Forecasts::trouble`]). A place's name is sent once;
//! after that lumap knows where it is and sends only that.
//!
//! All widgets share one store, so two of the same place ask once between them, and a widget
//! that is put away and comes back finds its forecast here.

use super::age::{when, LocalTime};
use super::weather::{forecast_url, parse_forecast, parse_place, place_url};
use super::weather::{Fetcher, Forecast, Place, Trouble};
use std::sync::{Mutex, MutexGuard, PoisonError};

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;

/// How long a forecast is kept before it is asked for again.
pub const REFRESH: i64 = 30 * MINUTE;
/// How long after each failure in a row it is tried again; the last wait repeats.
const RETRIES: [i64; 5] = [MINUTE, 2 * MINUTE, 5 * MINUTE, 10 * MINUTE, 15 * MINUTE];
/// A name the service does not know is asked about again only once a day.
const UNKNOWN_PLACE: i64 = 24 * HOUR;
/// From this age on a forecast says when it is from, and is drawn fainter.
const OLD: i64 = 90 * MINUTE;
/// From this age on it says nothing about today, and is no longer shown.
const GONE: i64 = 48 * HOUR;
/// A request that has not come back after this long is given up.
const LOST: i64 = 2 * MINUTE;
/// A widget that last asked longer ago than this is no longer on the wall.
const SHOWN_LATELY: i64 = HOUR;
/// Places kept at most; the one unused for longest goes first.
const MOST: usize = 16;

/// What the wall shows of a forecast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The widget's words.
    pub text: String,
    /// They are old: they say from when, and are drawn fainter.
    pub old: bool,
}

/// One place's forecast.
struct Entry {
    /// The place's name as typed.
    asked: String,
    /// Where it is, once the service has said.
    place: Option<Place>,
    /// The last forecast that came, and when.
    good: Option<(Forecast, LocalTime)>,
    /// Why the last try brought none.
    trouble: Option<Trouble>,
    /// Failures in a row.
    failures: usize,
    /// When it was last asked for, and when it is next.
    tried: Option<i64>,
    next: i64,
    /// A request is out since then.
    running: Option<i64>,
    /// When a widget last wanted it.
    wanted: i64,
}

impl Entry {
    fn new(asked: &str, now: i64) -> Self {
        Self {
            asked: asked.to_string(),
            place: None,
            good: None,
            trouble: None,
            failures: 0,
            tried: None,
            next: now,
            running: None,
            wanted: now,
        }
    }

    /// The forecast if it still says something about `now`.
    fn usable(&self, now: LocalTime) -> Option<(&Forecast, LocalTime)> {
        self.good
            .as_ref()
            .filter(|(_, at)| at.apart(now) < GONE)
            .map(|(f, at)| (f, *at))
    }

    fn due(&self, now: i64) -> bool {
        if self.running.is_some_and(|since| (now - since).abs() < LOST) {
            return false;
        }
        // A clock that was set back must not keep the old forecast up for a year.
        now >= self.next || self.tried.is_some_and(|tried| tried > now)
    }
}

/// The forecasts kept.
#[derive(Default)]
pub struct Forecasts(Mutex<Vec<Entry>>);

impl Forecasts {
    /// An empty store.
    #[must_use]
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `place` is to be asked for now; counts as asked when it says yes, and
    /// [`Forecasts::ask`] must follow.
    pub fn claim(&self, place: &str, now: LocalTime) -> bool {
        let place = place.trim();
        if place.is_empty() {
            return false;
        }
        let now = now.unix;
        let mut all = self.lock();
        let i = all
            .iter()
            .position(|e| e.asked == place)
            .unwrap_or_else(|| {
                if all.len() >= MOST {
                    let oldest = (0..all.len()).min_by_key(|&i| all[i].wanted);
                    all.swap_remove(oldest.unwrap_or(0));
                }
                all.push(Entry::new(place, now));
                all.len() - 1
            });
        let entry = &mut all[i];
        entry.wanted = now;
        let due = entry.due(now);
        if due {
            entry.running = Some(now);
            entry.tried = Some(now);
        }
        due
    }

    /// Asks for `place`'s forecast and keeps what comes. Takes as long as the requests do: call
    /// it from a thread.
    pub fn ask(&self, fetcher: &dyn Fetcher, place: &str, now: LocalTime) {
        let place = place.trim();
        let known = self
            .lock()
            .iter()
            .find(|e| e.asked == place)
            .and_then(|e| e.place.clone());
        let found = match known {
            Some(p) => Ok(p),
            None => fetcher
                .get(&place_url(place))
                .map_err(Trouble::Down)
                .and_then(|body| parse_place(&body, place)),
        };
        let forecast = found.as_ref().map_err(Clone::clone).and_then(|p| {
            let body = fetcher
                .get(&forecast_url(p.lat, p.lon))
                .map_err(Trouble::Down)?;
            parse_forecast(&body).map_err(Trouble::Down)
        });
        let mut all = self.lock();
        let Some(entry) = all.iter_mut().find(|e| e.asked == place) else {
            return;
        };
        entry.running = None;
        if let Ok(p) = found {
            entry.place = Some(p);
        }
        match forecast {
            Ok(f) => {
                entry.good = Some((f, now));
                entry.trouble = None;
                entry.failures = 0;
                entry.next = now.unix + REFRESH;
            }
            Err(why) => {
                let wait = match &why {
                    Trouble::NoPlace(_) => UNKNOWN_PLACE,
                    Trouble::Down(_) => RETRIES[entry.failures.min(RETRIES.len() - 1)],
                };
                if entry.trouble.as_ref() != Some(&why) {
                    log::info!("no new forecast: {}", why.kind());
                }
                entry.failures = entry.failures.saturating_add(1);
                entry.next = now.unix + wait;
                entry.trouble = Some(why);
            }
        }
    }

    /// Forgets the wait after a failure: `place` is asked for at the next look.
    pub fn try_now(&self, place: &str) {
        if let Some(e) = self.lock().iter_mut().find(|e| e.asked == place.trim()) {
            e.next = i64::MIN;
        }
    }

    /// What a widget for `place` shows at `now`. Never a reason why there is nothing: `--` is
    /// all a guest needs to know.
    #[must_use]
    pub fn shown(&self, place: &str, now: LocalTime) -> Shown {
        let place = place.trim();
        let plain = |text: String| Shown { text, old: false };
        if place.is_empty() {
            return plain("Type the place the weather is for".into());
        }
        let all = self.lock();
        let entry = all.iter().find(|e| e.asked == place);
        let name = entry
            .and_then(|e| e.place.as_ref())
            .map_or(place, |p| p.name.as_str());
        if let Some((forecast, at)) = entry.and_then(|e| e.usable(now)) {
            let age = at.apart(now);
            let gone = usize::try_from(now.unix.div_euclid(HOUR) - at.unix.div_euclid(HOUR));
            let left = forecast.without_hours(gone.unwrap_or(0));
            if age < OLD {
                return plain(left.as_text(name));
            }
            return Shown {
                text: left.as_text(&format!("{name}, as of {}", when(at, now))),
                old: true,
            };
        }
        if entry.is_none_or(|e| e.trouble.is_none() && e.good.is_none()) {
            return plain(format!("Fetching the weather for {place}..."));
        }
        Shown {
            text: format!("-- Weather in {name}"),
            old: true,
        }
    }

    /// Why there is no new forecast for `place`, for the person at the computer, with what the
    /// wall shows meanwhile. `None` when all is well or nothing was asked yet.
    #[must_use]
    pub fn says(&self, place: &str, now: LocalTime) -> Option<String> {
        let all = self.lock();
        let entry = all.iter().find(|e| e.asked == place.trim())?;
        let why = entry.trouble.as_ref()?;
        let wall = entry.usable(now).map_or_else(
            || "The wall shows --.".to_string(),
            |(_, at)| format!("The wall shows the one from {}.", when(at, now)),
        );
        let next = match why {
            Trouble::NoPlace(_) => "Check the spelling, or name a larger town nearby.",
            Trouble::Down(_) => "lumap tries again every few minutes by itself.",
        };
        Some(format!("No new forecast: {why}. {wall} {next}"))
    }

    /// [`Forecasts::says`] when it is worth a look at the computer: a widget shows the place, and
    /// what it shows is old or nothing.
    #[must_use]
    pub fn trouble(&self, place: &str, now: LocalTime) -> Option<String> {
        {
            let all = self.lock();
            let entry = all.iter().find(|e| e.asked == place.trim())?;
            let lately = (now.unix - entry.wanted).abs() < SHOWN_LATELY;
            let fresh = entry.usable(now).is_some_and(|(_, at)| at.apart(now) < OLD);
            if !lately || fresh {
                return None;
            }
        }
        self.says(place, now)
    }

    /// Places kept.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.lock().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    const PLACE: &str = r#"{"results":[{"name":"Lagos","latitude":6.455,"longitude":3.394}]}"#;
    const FORECAST: &str = r#"{"current":{"temperature_2m":28.4,"weather_code":61},
        "hourly":{"temperature_2m":[28,29,30,31,32,33,34,35,36,37,38,39]}}"#;
    /// Monday 7 June 2027, 00:00 in UTC.
    const MONDAY: i64 = 1_812_326_400;
    const DAY: i64 = 24 * HOUR;

    #[derive(Default)]
    struct Net {
        down: AtomicBool,
        names: AtomicUsize,
        forecasts: AtomicUsize,
    }

    impl Fetcher for Net {
        fn get(&self, url: &str) -> Result<String, String> {
            let place = url.contains("geocoding");
            let count = if place { &self.names } else { &self.forecasts };
            count.fetch_add(1, Ordering::Relaxed);
            if self.down.load(Ordering::Relaxed) {
                return Err("the weather service could not be reached".into());
            }
            Ok(if place { PLACE } else { FORECAST }.to_string())
        }
    }

    fn utc(unix: i64) -> LocalTime {
        LocalTime { unix, offset: 0 }
    }

    /// One look of a widget, with the request answered on the spot.
    fn look(store: &Forecasts, net: &Net, place: &str, now: LocalTime) -> Shown {
        if store.claim(place, now) {
            store.ask(net, place, now);
        }
        store.shown(place, now)
    }

    #[test]
    fn a_week_with_the_internet_gone_for_three_days_is_true_every_minute() {
        let (store, net) = (Forecasts::new(), Net::default());
        let (lost, back) = (MONDAY + 2 * DAY + 10 * HOUR, MONDAY + 5 * DAY + 10 * HOUR);
        // The internet is back, and the next try finds it.
        let found = back + 15 * MINUTE;
        let sent = Cell::new(0);
        for minute in 0..7 * 24 * 60 {
            let now = utc(MONDAY + minute * MINUTE);
            net.down
                .store((lost..back).contains(&now.unix), Ordering::Relaxed);
            let shown = look(&store, &net, "lagos", now);
            let text = &shown.text;
            assert!(!text.contains("reached"), "no reason on the wall: {text}");
            let without = now.unix - lost;
            if !(lost..found).contains(&now.unix) {
                assert!(text.starts_with("28 C") && !shown.old, "{minute}: {text}");
            } else if without > OLD && without < GONE - HOUR {
                assert!(shown.old && text.contains("as of"), "{minute}: {text}");
                let trouble = store.trouble("lagos", now);
                assert!(trouble.is_some_and(|t| t.contains("could not be reached")));
            } else if without > GONE && now.unix < back {
                assert_eq!(text, "-- Weather in Lagos");
            }
            if without == DAY {
                assert!(text.contains("as of yesterday 09:30"), "{text}");
                assert!(!text.contains('\n'), "hours that have passed are gone");
                sent.set(net.forecasts.load(Ordering::Relaxed));
            }
        }
        assert!(sent.get() > 0);
        // Four days of half hours, and three days of a try every quarter of an hour.
        let asked = net.forecasts.load(Ordering::Relaxed);
        assert!((450..500).contains(&asked), "{asked}");
        assert_eq!(
            net.names.load(Ordering::Relaxed),
            1,
            "the name is sent once"
        );
        assert_eq!(store.trouble("lagos", utc(MONDAY + 7 * DAY)), None);
    }

    #[test]
    fn good_fail_fail_keeps_last_forecast_marks_age_and_expires_after_limit() {
        let (store, net) = (Forecasts::new(), Net::default());
        let start = MONDAY + 9 * HOUR;
        let first = look(&store, &net, "Lagos", utc(start));
        assert!(first.text.starts_with("28 C"), "{}", first.text);
        assert!(!first.old);
        assert_eq!(store.says("Lagos", utc(start)), None);
        assert_eq!(net.forecasts.load(Ordering::Relaxed), 1);

        net.down.store(true, Ordering::Relaxed);
        let fail1_at = start + REFRESH;
        let fail1 = look(&store, &net, "Lagos", utc(fail1_at));
        assert!(fail1.text.starts_with("28 C"), "{}", fail1.text);
        assert!(!fail1.text.contains("reached"), "{}", fail1.text);
        let says1 = store.says("Lagos", utc(fail1_at)).unwrap_or_default();
        assert!(
            says1.contains("The wall shows the one from 09:00."),
            "{says1}"
        );
        assert!(says1.contains("could not be reached"), "{says1}");
        assert_eq!(net.forecasts.load(Ordering::Relaxed), 2);

        let fail2_at = fail1_at + MINUTE;
        let fail2 = look(&store, &net, "Lagos", utc(fail2_at));
        assert!(fail2.text.starts_with("28 C"), "{}", fail2.text);
        let says2 = store.says("Lagos", utc(fail2_at)).unwrap_or_default();
        assert!(
            says2.contains("The wall shows the one from 09:00."),
            "{says2}"
        );
        assert_eq!(net.forecasts.load(Ordering::Relaxed), 3);

        let stale = store.shown("Lagos", utc(start + OLD + MINUTE));
        assert!(stale.old);
        assert!(stale.text.starts_with("28 C"), "{}", stale.text);
        assert!(stale.text.contains("as of 09:00"), "{}", stale.text);

        let expired = store.shown("Lagos", utc(start + GONE + MINUTE));
        assert!(expired.old);
        assert_eq!(expired.text, "-- Weather in Lagos");
        assert!(!expired.text.chars().any(|c| c.is_ascii_digit()));
        let says_expired = store
            .says("Lagos", utc(start + GONE + MINUTE))
            .unwrap_or_default();
        assert!(
            says_expired.contains("The wall shows --."),
            "{says_expired}"
        );
    }

    #[test]
    fn hours_that_have_passed_leave_the_bars() {
        let (store, net) = (Forecasts::new(), Net::default());
        let start = utc(MONDAY + 9 * HOUR + 50 * MINUTE);
        let first = look(&store, &net, "Lagos", start);
        assert!(first
            .text
            .ends_with("\n28 29 30 31 32 33 34 35 36 37 38 39"));
        // Twenty minutes later it is past ten, with the same forecast.
        let later = look(&store, &net, "Lagos", utc(start.unix + 20 * MINUTE));
        assert!(later.text.ends_with("\n29 30 31 32 33 34 35 36 37 38 39"));
        assert_eq!(net.forecasts.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_clock_set_back_or_far_ahead_brings_a_new_forecast() {
        let (store, net) = (Forecasts::new(), Net::default());
        for (i, now) in [MONDAY, MONDAY - 300 * DAY, MONDAY + 300 * DAY]
            .into_iter()
            .enumerate()
        {
            let shown = look(&store, &net, "Lagos", utc(now));
            assert!(!shown.old, "{shown:?}");
            assert_eq!(net.forecasts.load(Ordering::Relaxed), i + 1);
        }
    }

    #[test]
    fn a_place_nobody_knows_is_asked_about_once_a_day_and_said_at_the_computer() {
        struct Nowhere(AtomicUsize);
        impl Fetcher for Nowhere {
            fn get(&self, _url: &str) -> Result<String, String> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(r#"{"results":[]}"#.into())
            }
        }
        let (store, net) = (Forecasts::new(), Nowhere(AtomicUsize::new(0)));
        for minute in 0..7 * 24 * 60 {
            let now = utc(MONDAY + minute * MINUTE);
            if store.claim("Lagso", now) {
                store.ask(&net, "Lagso", now);
            }
        }
        assert_eq!(net.0.load(Ordering::Relaxed), 7);
        let end = utc(MONDAY + 7 * DAY - MINUTE);
        assert_eq!(store.shown("Lagso", end).text, "-- Weather in Lagso");
        let says = store.trouble("Lagso", end).unwrap_or_default();
        assert!(says.contains("no place called Lagso") && says.contains("spelling"));
        // Asked to, it tries at once.
        store.try_now("Lagso");
        assert!(store.claim("Lagso", end));
    }

    #[test]
    fn the_store_stays_small_and_a_lost_request_is_asked_again() {
        let (store, net) = (Forecasts::new(), Net::default());
        for i in 0..100 {
            let _ = look(&store, &net, &format!("Town {i}"), utc(MONDAY + i));
        }
        assert_eq!(store.len(), MOST);
        // The latest is still there, the first is not.
        assert!(!store.claim("Town 99", utc(MONDAY + 100)));
        assert!(store.claim("Town 0", utc(MONDAY + 100)));
        // Its answer never comes: not asked again at once, but in the end.
        assert!(!store.claim("Town 0", utc(MONDAY + 101)));
        assert!(store.claim("Town 0", utc(MONDAY + 100 + LOST)));
        assert!(!store.claim("  ", utc(MONDAY)), "no place, no request");
    }
}
