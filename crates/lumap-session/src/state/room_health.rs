//! *Room health*: what the room cannot do now that it should, each with what to do about it, for
//! the person at the computer. Nothing of it goes on the wall.

use super::Editor;
use lumap_core::project::{Project, SourceKind, WidgetKind};
use lumap_core::rules::RuleTrigger;
use lumap_sources::live_input::feed::{self, Health, Reader};
use lumap_sources::live_input::localtime;
use lumap_sources::widget::age::LocalTime;
use lumap_sources::widget::weather;
use std::time::{SystemTime, UNIX_EPOCH};

/// The time now, on the room's clock.
fn now() -> LocalTime {
    LocalTime {
        unix: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
        offset: localtime::utc_offset(),
    }
}

/// What is missing when a reader is, and what helps.
const fn missing(reader: Reader) -> &'static str {
    match reader {
        Reader::Notices => {
            "This computer's notifications do not reach the wall: their reader keeps stopping. \
             lumap tries again every few minutes; restarting lumap may help."
        }
        Reader::Music => {
            "The song that plays is not known: its reader keeps stopping. lumap tries again every \
             few minutes; restarting lumap may help."
        }
        Reader::Load => {
            "How busy this computer is is not known, so the System HUD is empty. lumap tries \
             again every few minutes."
        }
        Reader::Displays => {
            "lumap cannot hold the displays on, so the projector may go dark when nobody touches \
             the computer. Set the screen and sleep to Never in this computer's power settings."
        }
    }
}

/// The places whose weather the show may fetch, each once.
fn weather_places(project: &Project) -> Vec<&str> {
    let mut places: Vec<&str> = Vec::new();
    for source in &project.sources {
        if let SourceKind::Widget(w) = &source.kind {
            let place = w.place.trim();
            if w.kind == WidgetKind::WeatherLocal && w.allow_internet && !places.contains(&place) {
                places.push(place);
            }
        }
    }
    places
}

/// The lines, from what each part says of itself.
fn lines(
    room_note: Option<&str>,
    health: impl Fn(Reader) -> Health,
    weather: impl IntoIterator<Item = String>,
    wifi_blind: bool,
) -> Vec<String> {
    let mut out: Vec<String> = room_note.map(str::to_string).into_iter().collect();
    out.extend(
        Reader::ALL
            .into_iter()
            .filter(|r| health(*r) == Health::Missing)
            .map(|r| missing(r).to_string()),
    );
    out.extend(weather);
    if wifi_blind {
        out.push(
            "An automation waits for the Wi-Fi to be lost, but this computer does not say how its \
             Wi-Fi is, so it cannot start. Check that Wi-Fi is switched on; on a cable, remove \
             the automation."
                .into(),
        );
    }
    out
}

impl Editor {
    /// What the room cannot do now that it should, a line each; empty when all is well.
    #[must_use]
    pub fn room_health(&self) -> Vec<String> {
        let now = now();
        let weather = weather_places(&self.project)
            .into_iter()
            .filter_map(|place| {
                let why = weather::trouble(place, now)?;
                Some(format!("Weather for {place}: {why}"))
            });
        let watch = &self.rules.watch;
        let blind =
            watch.wifi_blind && self.rules_listen_for(|t| matches!(t, RuleTrigger::WifiLost));
        lines(watch.room_note.as_deref(), feed::health, weather, blind)
    }

    /// Why the wall has no new forecast for `place`, what it shows meanwhile and what helps.
    /// `None` when all is well.
    #[must_use]
    pub fn weather_says(&self, place: &str) -> Option<String> {
        weather::says(place, now())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Source, WidgetConfig};
    use lumap_core::rules::{Rule, RuleAction};
    use lumap_sources::live_input::device_status::{Phone, Power, Reading, Wifi};

    #[test]
    fn each_trouble_is_a_line_with_what_to_do_and_a_well_room_has_none() {
        assert!(lines(None, |_| Health::Well, None, false).is_empty());
        // One stop is not worth a word: it is back in seconds.
        assert!(lines(None, |_| Health::Returning, None, false).is_empty());
        let all = lines(
            Some("The room's file."),
            |_| Health::Missing,
            Some("Weather for Lagos: no.".to_string()),
            true,
        );
        assert_eq!(all.len(), 2 + Reader::ALL.len() + 1);
        assert!(all.iter().any(|l| l.contains("power settings")));
        for line in &all {
            assert!(line.ends_with('.') && !line.contains('\u{2014}'), "{line}");
        }
    }

    #[test]
    fn only_weather_that_may_be_fetched_is_looked_at_and_each_place_once() {
        let mut p = demo_project();
        for (id, place, internet) in [
            ("a", "Lagos", true),
            ("b", " Lagos ", true),
            ("c", "Accra", false),
        ] {
            let mut w = WidgetConfig::preset(WidgetKind::WeatherLocal);
            w.place = place.into();
            w.allow_internet = internet;
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Widget(w),
            });
        }
        assert_eq!(weather_places(&p), ["Lagos"]);
    }

    fn device(wifi: Option<bool>) -> Reading {
        Reading {
            laptop: Some(Power {
                percent: 90,
                plugged: true,
            }),
            wifi: wifi.map(|connected| Wifi {
                connected,
                signal: None,
                mbps: None,
                ssid: None,
            }),
            phone: Phone::Unknown,
            energy_saver: false,
        }
    }

    #[test]
    fn a_wifi_rule_on_a_computer_that_does_not_say_is_told_after_a_minute() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule {
            id: "wifi".into(),
            name: "Wi-Fi".into(),
            enabled: true,
            trigger: RuleTrigger::WifiLost,
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::Ambient { on: true }],
            cooldown_seconds: 0.0,
        });
        let blind = |e: &Editor| {
            e.room_health()
                .iter()
                .any(|l| l.contains("Wi-Fi to be lost"))
        };
        e.tick_rule_device(&device(None), 10.0);
        assert!(!blind(&e), "it may still be reading");
        e.tick_rule_device(&device(None), 71.0);
        assert!(blind(&e));
        e.tick_rule_device(&device(Some(true)), 73.0);
        assert!(!blind(&e));
        e.tick_rule_device(&device(None), 75.0);
        assert!(!blind(&e), "one reading missed is no blindness");
    }

    #[test]
    fn a_rule_that_sets_the_lamp_leaves_a_line_in_the_command_log() {
        use lumap_core::haptics::LampMode;
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule {
            id: "lamp".into(),
            name: "Lamp".into(),
            enabled: true,
            trigger: RuleTrigger::WifiLost,
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::LampMode {
                mode: LampMode::Off,
            }],
            cooldown_seconds: 0.0,
        });
        e.test_rule("lamp", 1.0);
        assert_eq!(e.project.game.lightbar.lamp_mode, LampMode::Off);
        let by_rule = e.bus.recent_audit().iter().any(|a| {
            a.accepted && a.actor == lumap_core::command::Actor::Rule && a.says.contains("lightbar")
        });
        assert!(by_rule, "{:?}", e.bus.recent_audit());
    }
}
