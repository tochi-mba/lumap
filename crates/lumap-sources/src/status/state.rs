//! From readings to states: what each item of the panel is doing, when it started doing it,
//! and what it was doing before (for the short animation of the change).

use crate::live_input::device_status::{Phone, Power, Reading, Wifi};

/// Under this percent a battery is low.
pub const LOW: u8 = 20;
/// Under this percent a battery is critical.
pub const CRITICAL: u8 = 8;
/// On the charger at this percent or more, a battery is full.
pub const FULL: u8 = 98;
/// A signal this strong or more is strong.
pub const STRONG: u8 = 70;
/// A signal this strong or more is fine; under it, weak.
pub const FINE: u8 = 40;
/// A signal has to fall this far below a line before it counts as below it, so a signal that
/// hovers at a line does not flip back and forth with every reading.
pub const HYSTERESIS: u8 = 5;
/// How long a battery shows that it was just taken off the charger, in seconds.
pub const UNPLUGGED_FOR: f64 = 6.0;

/// What an item is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// On the charger, filling.
    Charging,
    /// On the charger and full.
    Full,
    /// On its battery, with plenty left.
    Normal,
    /// Under [`LOW`].
    Low,
    /// Under [`CRITICAL`].
    Critical,
    /// Taken off the charger in the last [`UNPLUGGED_FOR`] seconds.
    Unplugged,
    /// Wi-Fi at [`STRONG`] or more.
    Strong,
    /// Wi-Fi at [`FINE`] or more.
    Fine,
    /// Wi-Fi under [`FINE`].
    Weak,
    /// Wi-Fi not connected.
    Offline,
    /// No phone linked to the computer.
    NotLinked,
    /// Nothing can be read.
    Unknown,
}

impl State {
    /// Every state, for tests and previews.
    pub const ALL: [Self; 12] = [
        Self::Charging,
        Self::Full,
        Self::Normal,
        Self::Low,
        Self::Critical,
        Self::Unplugged,
        Self::Strong,
        Self::Fine,
        Self::Weak,
        Self::Offline,
        Self::NotLinked,
        Self::Unknown,
    ];

    /// The word for it under the icon; empty when the icon says it all.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Charging => "charging",
            Self::Full => "full",
            Self::Normal | Self::Fine => "",
            Self::Low => "low",
            Self::Critical => "critical",
            Self::Unplugged => "unplugged",
            Self::Strong => "strong",
            Self::Weak => "weak",
            Self::Offline => "offline",
            Self::NotLinked => "not linked",
            Self::Unknown => "unknown",
        }
    }

    /// Whether the item is dark and waiting (nothing to show but that).
    #[must_use]
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Offline | Self::NotLinked | Self::Unknown)
    }
}

/// A battery's state from its charge; `unplugged` when it came off the charger just now.
#[must_use]
pub fn battery(power: Option<Power>, unplugged: bool) -> State {
    match power {
        None => State::Unknown,
        Some(p) if p.plugged && p.percent >= FULL => State::Full,
        Some(p) if p.plugged => State::Charging,
        Some(_) if unplugged => State::Unplugged,
        Some(p) if p.percent < CRITICAL => State::Critical,
        Some(p) if p.percent < LOW => State::Low,
        Some(_) => State::Normal,
    }
}

/// The Wi-Fi's state from its reading, `now` its state until this reading.
#[must_use]
pub fn wifi(reading: Option<&Wifi>, now: State) -> State {
    let Some(w) = reading else {
        return State::Unknown;
    };
    if !w.connected {
        return State::Offline;
    }
    // A line already above is only left once the signal is clearly under it.
    let line = |at: u8, held: bool| {
        if held {
            at.saturating_sub(HYSTERESIS)
        } else {
            at
        }
    };
    let Some(signal) = w.signal else {
        // Connected is known, how well is not: neither praised nor blamed.
        return State::Fine;
    };
    if signal >= line(STRONG, now == State::Strong) {
        State::Strong
    } else if signal >= line(FINE, matches!(now, State::Strong | State::Fine)) {
        State::Fine
    } else {
        State::Weak
    }
}

/// One item's state over time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    /// What it is doing.
    pub state: State,
    /// What it was doing before, once it has changed.
    pub from: Option<State>,
    /// When it started, frame-clock seconds.
    pub since: f64,
    /// Whether its battery was on the charger at the last reading.
    plugged: Option<bool>,
    /// When its battery last came off the charger.
    unplugged_at: Option<f64>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            state: State::Unknown,
            from: None,
            since: f64::NEG_INFINITY,
            plugged: None,
            unplugged_at: None,
        }
    }
}

impl Track {
    /// Moves to `state` at `t`, noting what it was. The first state is not a change.
    fn set(&mut self, state: State, t: f64, first: bool) {
        if state != self.state {
            self.from = (!first).then_some(self.state);
            self.state = state;
            self.since = t;
        }
    }

    /// Follows a battery's reading at `t`.
    fn power(&mut self, power: Option<Power>, t: f64, first: bool) {
        let plugged = power.map(|p| p.plugged);
        if self.plugged == Some(true) && plugged == Some(false) {
            self.unplugged_at = Some(t);
        }
        self.plugged = plugged;
        let just = self
            .unplugged_at
            .is_some_and(|at| t >= at && t - at < UNPLUGGED_FOR);
        self.set(battery(power, just), t, first);
    }
}

/// The three items' states.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tracker {
    /// The laptop's battery.
    pub laptop: Track,
    /// The Wi-Fi.
    pub wifi: Track,
    /// The phone.
    pub phone: Track,
    /// Whether a reading has been followed yet.
    started: bool,
}

impl Tracker {
    /// Follows `reading` at frame-clock time `t` (called every frame, so a battery's
    /// unplugged moment ends on time).
    pub fn update(&mut self, reading: &Reading, t: f64) {
        let first = !self.started;
        self.started = true;
        self.laptop.power(reading.laptop, t, first);
        let now = self.wifi.state;
        self.wifi.set(wifi(reading.wifi.as_ref(), now), t, first);
        match reading.phone {
            Phone::Battery(p) => self.phone.power(Some(p), t, first),
            Phone::NotLinked => {
                self.phone.plugged = None;
                self.phone.set(State::NotLinked, t, first);
            }
            Phone::Unknown => {
                self.phone.plugged = None;
                self.phone.set(State::Unknown, t, first);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::unnecessary_wraps)]
mod tests {
    use super::*;

    fn power(percent: u8, plugged: bool) -> Option<Power> {
        Some(Power { percent, plugged })
    }

    fn net(signal: u8) -> Wifi {
        Wifi {
            connected: true,
            signal: Some(signal),
            mbps: None,
            ssid: None,
        }
    }

    #[test]
    fn batteries_follow_the_thresholds() {
        assert_eq!(battery(None, false), State::Unknown);
        assert_eq!(battery(power(50, true), false), State::Charging);
        assert_eq!(battery(power(FULL, true), false), State::Full);
        assert_eq!(battery(power(100, true), true), State::Full);
        assert_eq!(battery(power(FULL - 1, true), false), State::Charging);
        assert_eq!(battery(power(LOW, false), false), State::Normal);
        assert_eq!(battery(power(LOW - 1, false), false), State::Low);
        assert_eq!(battery(power(CRITICAL, false), false), State::Low);
        assert_eq!(battery(power(CRITICAL - 1, false), false), State::Critical);
        assert_eq!(battery(power(0, false), false), State::Critical);
        assert_eq!(battery(power(5, false), true), State::Unplugged);
    }

    #[test]
    fn wifi_follows_the_signal_and_holds_at_a_line() {
        assert_eq!(wifi(None, State::Strong), State::Unknown);
        let off = Wifi {
            connected: false,
            ..net(90)
        };
        assert_eq!(wifi(Some(&off), State::Strong), State::Offline);
        let untold = Wifi {
            signal: None,
            ..net(0)
        };
        assert_eq!(wifi(Some(&untold), State::Offline), State::Fine);
        assert_eq!(wifi(Some(&net(STRONG)), State::Unknown), State::Strong);
        assert_eq!(wifi(Some(&net(STRONG - 1)), State::Unknown), State::Fine);
        assert_eq!(wifi(Some(&net(FINE)), State::Unknown), State::Fine);
        assert_eq!(wifi(Some(&net(FINE - 1)), State::Unknown), State::Weak);
        // Hovering just under a line keeps the state above it; clearly under it does not.
        assert_eq!(wifi(Some(&net(STRONG - 2)), State::Strong), State::Strong);
        assert_eq!(
            wifi(Some(&net(STRONG - HYSTERESIS - 1)), State::Strong),
            State::Fine
        );
        assert_eq!(wifi(Some(&net(FINE - 2)), State::Fine), State::Fine);
        assert_eq!(wifi(Some(&net(FINE - 2)), State::Weak), State::Weak);
    }

    #[test]
    fn changes_are_timed_and_remember_where_they_came_from() {
        let mut r = Reading {
            laptop: power(60, false),
            wifi: Some(net(90)),
            phone: Phone::NotLinked,
            energy_saver: false,
        };
        let mut k = Tracker::default();
        k.update(&r, 1.0);
        assert_eq!(k.laptop.state, State::Normal);
        assert_eq!(k.laptop.from, None, "the first state is not a change");
        assert_eq!(k.wifi.state, State::Strong);
        assert_eq!(k.phone.state, State::NotLinked);

        // Plugged in: charging from that moment.
        r.laptop = power(60, true);
        k.update(&r, 20.0);
        assert_eq!(
            (k.laptop.state, k.laptop.from, k.laptop.since),
            (State::Charging, Some(State::Normal), 20.0)
        );
        // Nothing new: nothing changes.
        k.update(&r, 21.0);
        assert_eq!(k.laptop.since, 20.0);

        // Taken off: unplugged for a few seconds, then what the charge says.
        r.laptop = power(7, false);
        k.update(&r, 40.0);
        assert_eq!(k.laptop.state, State::Unplugged);
        assert_eq!(k.laptop.from, Some(State::Charging));
        k.update(&r, 40.0 + UNPLUGGED_FOR - 0.1);
        assert_eq!(k.laptop.state, State::Unplugged);
        k.update(&r, 40.0 + UNPLUGGED_FOR);
        assert_eq!(k.laptop.state, State::Critical);
        assert_eq!(k.laptop.from, Some(State::Unplugged));

        // The phone links, charges and fills; the Wi-Fi drops.
        r.phone = Phone::Battery(Power {
            percent: 99,
            plugged: true,
        });
        r.wifi = Some(Wifi {
            connected: false,
            ..net(0)
        });
        k.update(&r, 60.0);
        assert_eq!(k.phone.state, State::Full);
        assert_eq!(k.phone.from, Some(State::NotLinked));
        assert_eq!(k.wifi.state, State::Offline);
        r.phone = Phone::Unknown;
        r.wifi = None;
        k.update(&r, 80.0);
        assert_eq!(k.phone.state, State::Unknown);
        assert_eq!(k.wifi.state, State::Unknown);
    }

    #[test]
    fn an_unknown_battery_coming_back_unplugged_is_not_a_pull_from_the_charger() {
        let mut k = Tracker::default();
        let mut r = Reading::unknown();
        k.update(&r, 0.0);
        r.laptop = power(50, false);
        k.update(&r, 1.0);
        assert_eq!(k.laptop.state, State::Normal);
        assert!(State::ALL.iter().all(|s| !s.word().contains('_')));
    }
}
