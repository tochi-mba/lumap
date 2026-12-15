//! The monitors that emit the rule triggers nothing else says: the clock (schedules, day
//! parts that follow the real sun when the room does), sunrise and sunset, the battery and
//! Wi-Fi (from the device status reader the wall's status panel uses), the quiet room and
//! who comes back (camera zones and the presence flow), the room's presence state, the
//! music (the show's soundtrack, else the computer's media session), and the rig moving.
//! The editor feeds each from what it already reads; the edge detection is
//! `lumap_core::rules::watch`, pure and tested there.

use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::presence::PresenceState;
use lumap_core::rules::watch::{
    sun_up, BatteryWatch, ClockWatch, MusicWatch, RoomWatch, SunWatch, WifiWatch,
};
use lumap_core::rules::{RuleContext, RuleEvent, RuleTrigger};
use lumap_sources::live_input::device_status::{Phone, Reading};

/// A camera that has not reported for this long is not watching the room.
const CAMERA_QUIET: f64 = 10.0;

/// The monitors' state between frames.
#[derive(Debug, Default)]
pub struct Watches {
    sun: SunWatch,
    clock: ClockWatch,
    day_part: Option<&'static str>,
    laptop: BatteryWatch,
    phone: BatteryWatch,
    wifi: WifiWatch,
    room: RoomWatch,
    music: MusicWatch,
    presence: Option<PresenceState>,
    camera_at: Option<f64>,
    someone_in_a_zone: bool,
}

impl Editor {
    /// Current room snapshot evaluated against `IF` conditions and `run_during_show`.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn rule_context(&self) -> RuleContext {
        let hour = self.local_hour();
        RuleContext {
            hour: (hour.rem_euclid(24.0).floor() as u8) % 24,
            ambient_on: self.ambient.showing(),
            show_running: !self.wall_can_be_borrowed(),
            sun_up: self.sun_up_at(hour),
        }
    }

    /// Whether the sun is up at local `hour`: today's real sunrise and sunset when the room
    /// follows the sun, otherwise the fixed day parts (up from the start of morning to the
    /// start of dusk).
    #[must_use]
    pub fn sun_up_at(&self, hour: f64) -> bool {
        if let Some(sun) = self.today_sun() {
            return sun_up(hour, sun.sunrise, sun.sunset);
        }
        let from = |name| lumap_core::project::day_part(name).map(|p| p.hours.from);
        match (from("morning"), from("dusk")) {
            (Some(rise), Some(set)) => sun_up(hour, rise, set),
            _ => (7.0..18.0).contains(&hour.rem_euclid(24.0)),
        }
    }

    /// Runs every frame's monitors: the clock and sun, presence, the quiet room, and the
    /// flashes that have ended.
    pub fn tick_rule_watches(&mut self, now_s: f64) {
        self.rules.flashes.retain(|f| f.until > now_s);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let offset = lumap_sources::live_input::localtime::utc_offset();
        let local_day = secs.saturating_add(i64::from(offset)).div_euclid(86_400);
        self.tick_rule_time_at(local_day, self.local_hour(), now_s);
        self.tick_rule_room(now_s);
    }

    /// The clock monitors at local day `local_day` (days since 1970-01-01) and local `hour`:
    /// a new minute (`Schedule`), a new part of the day (`Time of day`, following the real
    /// sun when the room does), and sunrise or sunset (`Sun event`).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn tick_rule_time_at(&mut self, local_day: i64, hour: f64, now_s: f64) {
        let hour = if hour.is_finite() {
            hour.rem_euclid(24.0)
        } else {
            0.0
        };
        let minute = ((hour * 60.0).floor() as u32).min(1439);
        if let Some(ev) = self.rules.watch.clock.tick(local_day, minute) {
            self.dispatch_rule_event(ev, now_s);
        }
        let parts = self.project.ambient.effective_day_parts(self.today_sun());
        let part = parts
            .iter()
            .find(|p| p.hours.holds(hour))
            .map_or("night", |p| p.name);
        if let Some(prev) = self.rules.watch.day_part.replace(part) {
            if prev != part {
                let ev = RuleEvent::DayPart {
                    part: part.to_string(),
                };
                self.dispatch_rule_event(ev, now_s);
            }
        }
        let up = self.sun_up_at(hour);
        if let Some(ev) = self.rules.watch.sun.tick(up) {
            self.dispatch_rule_event(ev, now_s);
        }
    }

    /// Notes the camera's zone readings this moment: the camera is watching, and whether
    /// anyone stands in a zone. Called with every camera report.
    pub fn note_room_levels(&mut self, levels: &[CamEvent], now_s: f64) {
        self.rules.watch.camera_at = Some(now_s);
        self.rules.watch.someone_in_a_zone = levels
            .iter()
            .any(|e| matches!(e.key, CamKey::Zone { .. }) && e.value >= 0.5);
    }

    /// Presence changes, the quiet room (`Room empty`) and who comes back (`Someone comes
    /// in`). The room counts as watched while the camera reports and it has a way to see
    /// people (a zone, or presence detection on); a room nobody watches is never empty.
    fn tick_rule_room(&mut self, now_s: f64) {
        let presence_on = self.project.ambient.presence.enabled;
        let state = self.ambient.presence_output().state;
        if let Some(prev) = self.rules.watch.presence.replace(state) {
            if prev != state {
                let ev = RuleEvent::Presence {
                    state: state.name().to_string(),
                };
                self.dispatch_rule_event(ev, now_s);
            }
        }
        let reporting = self
            .rules
            .watch
            .camera_at
            .is_some_and(|t| (now_s - t).abs() < CAMERA_QUIET);
        let can_see = presence_on || !self.project.camera.zones.is_empty();
        let moving = self.rules.watch.someone_in_a_zone
            || (presence_on && matches!(state, PresenceState::Active | PresenceState::Greeting));
        if let Some(ev) = self
            .rules
            .watch
            .room
            .tick(now_s, reporting && can_see, moving)
        {
            // With presence on, presence counts the empty minutes itself and tells the rules
            // (`room_empty_minutes`); sending them from here too would fire a rule twice.
            if !(presence_on && matches!(ev, RuleEvent::RoomEmpty { .. })) {
                self.dispatch_rule_event(ev, now_s);
            }
        }
    }

    /// Minutes the watched room has been quiet so far.
    #[must_use]
    pub fn room_quiet_minutes(&self) -> u32 {
        self.rules.watch.room.quiet_minutes()
    }

    /// True when an enabled rule waits for a trigger `want` accepts.
    #[must_use]
    pub fn rules_listen_for(&self, want: impl Fn(&RuleTrigger) -> bool) -> bool {
        self.project
            .rules
            .iter()
            .any(|r| r.enabled && want(&r.trigger))
    }

    /// True when a rule waits for the battery or the Wi-Fi (so the device reader runs).
    #[must_use]
    pub fn rules_need_device(&self) -> bool {
        self.rules_listen_for(|t| {
            matches!(t, RuleTrigger::BatteryLow { .. } | RuleTrigger::WifiLost)
        })
    }

    /// True when a rule waits for the music (so the media session is read).
    #[must_use]
    pub fn rules_need_music(&self) -> bool {
        self.rules_listen_for(|t| matches!(t, RuleTrigger::MusicChanged { .. }))
    }

    /// True when a rule waits for somebody in a camera zone, or for the room to empty or fill,
    /// which the zones tell too (so the camera runs).
    #[must_use]
    pub fn rules_need_zones(&self) -> bool {
        self.rules_listen_for(|t| {
            matches!(
                t,
                RuleTrigger::CameraZone { .. }
                    | RuleTrigger::RoomEmpty { .. }
                    | RuleTrigger::RoomActive
            )
        })
    }

    /// True when a rule waits for a hand gesture (so the camera runs and looks for hands).
    #[must_use]
    pub fn rules_need_hands(&self) -> bool {
        self.rules_listen_for(|t| matches!(t, RuleTrigger::HandGesture { .. }))
    }

    /// Takes a device status reading: the laptop's and the phone's battery (`Battery low`)
    /// and the Wi-Fi (`Wi-Fi lost`).
    pub fn tick_rule_device(&mut self, reading: &Reading, now_s: f64) {
        let laptop = reading.laptop.map(|p| (p.percent, p.plugged));
        let phone = match reading.phone {
            Phone::Battery(p) => Some((p.percent, p.plugged)),
            Phone::Unknown | Phone::NotLinked => None,
        };
        let wifi = reading.wifi.as_ref().map(|w| w.connected);
        let events = [
            self.rules.watch.laptop.tick(laptop),
            self.rules.watch.phone.tick(phone),
            self.rules.watch.wifi.tick(wifi),
        ];
        for ev in events.into_iter().flatten() {
            self.dispatch_rule_event(ev, now_s);
        }
    }

    /// Takes what music plays (`Music changes`): the show's soundtrack while it plays,
    /// otherwise the computer's media session as `(playing, "title - artist")`.
    pub fn tick_rule_music(&mut self, system: Option<(bool, String)>, now_s: f64) {
        let (playing, song) = if self.jukebox.playing() {
            let song = self
                .transport(now_s)
                .and_then(|t| t.song)
                .unwrap_or_default();
            (true, song)
        } else {
            system.unwrap_or_default()
        };
        if let Some(ev) = self.rules.watch.music.tick(playing, &song) {
            self.dispatch_rule_event(ev, now_s);
        }
    }

    /// The camera found the rig has moved since its scan (`Projector moved`).
    pub fn note_rig_moved(&mut self, now_s: f64) -> usize {
        log::info!("rules: the rig moved since its scan");
        self.dispatch_rule_event(RuleEvent::ProjectorMoved, now_s)
    }
}
