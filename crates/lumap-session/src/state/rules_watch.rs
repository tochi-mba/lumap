//! The monitors that emit the rule triggers nothing else says: the clock (schedules, day
//! parts that follow the real sun when the room does), sunrise and sunset, the battery and
//! Wi-Fi (from the device status reader the wall's status panel uses), the quiet room and
//! who comes back (camera zones and the presence flow), the room's presence state, the
//! music (the show's soundtrack, else the computer's media session), and the rig moving.
//! The editor feeds each from what it already reads; the edge detection is
//! `lumap_core::rules::watch`, pure and tested there.

use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::command::Command;
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::presence::PresenceState;
use lumap_core::project::OWN_SOURCE;
use lumap_core::room_clock::RoomClock;
use lumap_core::rules::held::{
    read_held, trigger_holds_now, write_held, AmbientHoldSnapshot, HeldTarget, HeldValue,
    RuleStateSnapshot,
};
use lumap_core::rules::watch::{
    missed_schedule_minutes, sun_up, BatteryWatch, MusicWatch, RoomWatch, SunWatch, WifiWatch,
};
use lumap_core::rules::{RuleAction, RuleContext, RuleEnd, RuleEvent, RuleTrigger};
use lumap_sources::live_input::device_status::{Phone, Reading};
use std::collections::HashSet;
use std::time::Instant;

/// A camera that has not reported for this long is not watching the room.
const CAMERA_QUIET: f64 = 10.0;

/// The monitors' state between frames.
#[derive(Debug, Default)]
pub struct Watches {
    pub(super) sun: SunWatch,
    pub(super) clock: RoomClock,
    pub(super) day_part: Option<&'static str>,
    laptop: BatteryWatch,
    phone: BatteryWatch,
    wifi: WifiWatch,
    room: RoomWatch,
    music: MusicWatch,
    presence: Option<PresenceState>,
    pub(super) camera_at: Option<f64>,
    someone_in_a_zone: bool,
    active_zones: HashSet<String>,
    pub(super) last_battery: Option<(u8, bool)>,
    pub(super) last_music: (bool, String),
    prev_clock_mod: Option<i64>,
    last_hour: Option<f64>,
    /// Since when a rule waits for the Wi-Fi and the computer has not said how it is.
    wifi_unknown: Option<f64>,
    /// That has lasted: `Wi-Fi lost` cannot fire.
    pub(super) wifi_blind: bool,
    /// What was wrong with the room's file at the start (`ambient_room.rs`).
    pub(super) room_note: Option<String>,
}

/// The computer may take this long to say how its Wi-Fi is.
const WIFI_SAYS_BY: f64 = 60.0;

impl Editor {
    /// Plain-English notice from opening this show's room file, if any.
    #[must_use]
    pub fn room_note(&self) -> Option<&str> {
        self.rules.watch.room_note.as_deref()
    }

    /// Sets or clears the room-file notice for this show.
    pub fn set_room_note(&mut self, note: Option<String>) {
        self.rules.watch.room_note = note;
    }

    /// Current room snapshot evaluated against `IF` conditions and `run_during_show`.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn rule_context(&self) -> RuleContext {
        let hour = self
            .rules
            .watch
            .last_hour
            .unwrap_or_else(|| self.local_hour());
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

    /// Runs every frame's monitors: the clock and sun, presence, the quiet room, held rule
    /// deadlines/catch-up, 10-second trial restores, and the flashes that have ended.
    pub fn tick_rule_watches(&mut self, now_s: f64) {
        self.sync_held_from_project_once();
        self.tick_rule_tries(Instant::now());
        self.rules.flashes.retain(|f| f.until > now_s);
        self.tick_held_rules(now_s);
        self.tick_rule_clock(now_s);
        self.tick_rule_room(now_s);
    }

    fn tick_held_rules(&mut self, now_s: f64) {
        let utc_s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs_f64());
        let expired = self.rules.held.expired_rules(now_s, utc_s);
        for rid in expired {
            self.end_rule_hold(&rid, now_s);
        }
        let show_running = !self.wall_can_be_borrowed();
        if self.rules.prev_show_running == Some(false) && show_running {
            self.end_rules_for_event(
                &RuleEvent::CueGo {
                    id: String::new(),
                    name: String::new(),
                },
                now_s,
            );
        }
        self.rules.prev_show_running = Some(show_running);
        let was_blackout = self.rules.prev_blackout;
        self.rules.prev_blackout = Some(self.project.blackout);
        if was_blackout == Some(true) && !self.project.blackout {
            self.evaluate_catch_up_rules(now_s);
        }
    }

    /// What follows the hour of the day: a new part of it and the sun, compared with the last
    /// time this was asked.
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn tick_rule_day(&mut self, hour: f64, now_s: f64) {
        self.rules.watch.last_hour = Some(hour);
        let now_mod = (hour.rem_euclid(24.0) * 60.0).round() as i64 % 1440;
        let prev_mod = self.rules.watch.prev_clock_mod.replace(now_mod);
        if let Some(prev) = prev_mod {
            self.note_skipped_schedules(prev, now_mod, now_s);
        }
        let parts = self.project.ambient.effective_day_parts(self.today_sun());
        let part = parts
            .iter()
            .find(|p| p.hours.holds(hour))
            .map_or("night", |p| p.name);
        let fresh_day = self.rules.watch.day_part.is_none();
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
        if fresh_day || prev_mod.is_some_and(|p| p != now_mod) {
            self.evaluate_catch_up_rules(now_s);
        }
    }

    fn note_skipped_schedules(&mut self, prev_mod: i64, now_mod: i64, now_s: f64) {
        let jump = (now_mod - prev_mod).rem_euclid(1440);
        if jump <= 10 {
            return;
        }
        let rules = self.project.rules.clone();
        for rule in &rules {
            if !rule.enabled || self.rules.engine.last_fired(&rule.id) == Some(now_s) {
                continue;
            }
            if let Some(late) =
                missed_schedule_minutes(&rule.trigger, prev_mod, prev_mod + jump, 10)
            {
                self.rules.engine.note_skipped_late(&rule.id, now_s, late);
            }
        }
    }

    /// Notes the camera's zone readings this moment: the camera is watching, and whether
    /// anyone stands in a zone. Called with every camera report.
    pub fn note_room_levels(&mut self, levels: &[CamEvent], now_s: f64) {
        self.rules.watch.camera_at = Some(now_s);
        self.rules.watch.someone_in_a_zone = levels
            .iter()
            .any(|e| matches!(e.key, CamKey::Zone { .. }) && e.value >= 0.5);
        let now_zones: HashSet<String> = levels
            .iter()
            .filter_map(|e| match &e.key {
                CamKey::Zone { zone } if e.value >= 0.5 => Some(zone.to_ascii_lowercase()),
                _ => None,
            })
            .collect();
        let prev_zones = std::mem::replace(&mut self.rules.watch.active_zones, now_zones);
        let left: Vec<String> = prev_zones
            .difference(&self.rules.watch.active_zones)
            .cloned()
            .collect();
        if !left.is_empty() {
            let ending: Vec<String> = self
                .rules
                .held
                .holds
                .iter()
                .filter(|h| {
                    h.end_policy == RuleEnd::While
                        && matches!(&h.trigger, RuleTrigger::CameraZone { zone } if {
                            let z = zone.trim().to_ascii_lowercase();
                            if z.is_empty() || z == "*" {
                                self.rules.watch.active_zones.is_empty()
                            } else {
                                left.contains(&z)
                            }
                        })
                })
                .map(|h| h.rule_id.clone())
                .collect();
            for rid in ending {
                self.end_rule_hold(&rid, now_s);
            }
            for rule in &self.project.rules {
                if matches!(&rule.trigger, RuleTrigger::CameraZone { zone } if {
                    let z = zone.trim().to_ascii_lowercase();
                    z.is_empty() || z == "*" || left.contains(&z)
                }) {
                    self.rules.active_spells.remove(&rule.id);
                }
            }
        }
    }

    /// Presence changes, the quiet room (`Room empty`) and who comes back (`Someone comes
    /// in`). The room counts as watched while the camera reports and it has a way to see
    /// people (a zone, or presence detection on); a room nobody watches is never empty.
    fn tick_rule_room(&mut self, now_s: f64) {
        if self.presence.paused {
            // A camera that was reporting when it was taken away still counts as reporting.
            let w = &mut self.rules.watch;
            w.camera_at = w
                .camera_at
                .map(|t| if now_s - t < CAMERA_QUIET { now_s } else { t });
            w.room.pause(now_s);
            return;
        }
        let presence_on = self.project.ambient.presence.enabled;
        let state = self.ambient.presence_output().state;
        let fresh_presence = self.rules.watch.presence.is_none();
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
            .is_some_and(|t| (now_s - t).abs() < CAMERA_QUIET)
            || (presence_on && self.presence.seeing);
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
        if fresh_presence {
            self.evaluate_catch_up_rules(now_s);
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
        let watch = &mut self.rules.watch;
        if wifi.is_some() {
            watch.wifi_unknown = None;
        }
        watch.wifi_blind =
            wifi.is_none() && now_s - *watch.wifi_unknown.get_or_insert(now_s) >= WIFI_SAYS_BY;
        let first_battery = self.rules.watch.last_battery.is_none();
        self.rules.watch.last_battery = laptop.or(phone);
        let events = [
            self.rules.watch.laptop.tick(laptop),
            self.rules.watch.phone.tick(phone),
            self.rules.watch.wifi.tick(wifi),
        ];
        for ev in events.into_iter().flatten() {
            self.dispatch_rule_event(ev, now_s);
        }
        if first_battery {
            self.evaluate_catch_up_rules(now_s);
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
        self.rules.watch.last_music = (playing, song.trim().to_string());
        if let Some(ev) = self.rules.watch.music.tick(playing, &song) {
            self.dispatch_rule_event(ev, now_s);
        }
    }

    /// The camera found the rig has moved since its scan (`Projector moved`).
    pub fn note_rig_moved(&mut self, now_s: f64) -> usize {
        log::info!("rules: the rig moved since its scan");
        self.dispatch_rule_event(RuleEvent::ProjectorMoved, now_s)
    }

    pub(super) fn sync_held_from_project_once(&mut self) {
        if self.rules.held_hydrated {
            return;
        }
        self.rules.held_hydrated = true;
        let saved = read_held(&self.project);
        if !saved.is_empty() && self.rules.held.is_empty() {
            self.rules.held = saved;
        }
    }

    pub(super) fn persist_held(&mut self) {
        self.rules.held_hydrated = true;
        write_held(&mut self.project, &self.rules.held);
    }

    pub(super) fn targets_for_action(&self, action: &RuleAction) -> Vec<HeldTarget> {
        match action {
            RuleAction::Blackout { .. } => vec![HeldTarget::Blackout],
            RuleAction::Ambient { .. } => vec![HeldTarget::AmbientOn],
            RuleAction::LampMode { .. } => vec![HeldTarget::LampMode],
            RuleAction::StylePack { .. } => vec![HeldTarget::StylePack],
            RuleAction::AmbientPreset { .. } => vec![HeldTarget::AmbientSnapshot],
            RuleAction::AmbientPieceVisible { piece, .. } => vec![HeldTarget::PieceVisible {
                piece: piece.trim().to_string(),
            }],
            RuleAction::ShowSurface { surface, .. } => {
                let id = surface.trim();
                let mut out = Vec::new();
                if self.project.surface(id).is_some() {
                    out.push(HeldTarget::SurfaceVisible {
                        surface: id.to_string(),
                    });
                }
                if self.project.ambient.piece(id).is_some() {
                    out.push(HeldTarget::PieceVisible {
                        piece: id.to_string(),
                    });
                } else {
                    for p in &self.project.ambient.pieces {
                        if p.surface == id {
                            out.push(HeldTarget::PieceVisible {
                                piece: p.id.clone(),
                            });
                        }
                    }
                }
                out
            }
            RuleAction::Param { address, .. } => {
                vec![Self::normalize_param_target(address)]
            }
            _ => Vec::new(),
        }
    }

    fn normalize_param_target(address: &str) -> HeldTarget {
        let trimmed = address.trim();
        if trimmed == "/show/blackout" {
            return HeldTarget::Blackout;
        }
        if trimmed == "/ambient/style_pack" {
            return HeldTarget::StylePack;
        }
        if let Some(rest) = trimmed.strip_prefix("/surface/") {
            if let Some(surf) = rest.strip_suffix("/visible") {
                return HeldTarget::SurfaceVisible {
                    surface: surf.to_string(),
                };
            }
        }
        if let Some(rest) = trimmed.strip_prefix("/ambient/piece/") {
            if let Some(piece) = rest.strip_suffix("/visible") {
                return HeldTarget::PieceVisible {
                    piece: piece.to_string(),
                };
            }
        }
        HeldTarget::Param {
            address: trimmed.to_string(),
        }
    }

    pub(super) fn capture_held_value(&self, target: &HeldTarget) -> Option<HeldValue> {
        match target {
            HeldTarget::Blackout => Some(HeldValue::Bool {
                value: self.project.blackout,
            }),
            HeldTarget::AmbientOn => Some(HeldValue::Bool {
                value: self.ambient.asked_for(),
            }),
            HeldTarget::LampMode => Some(HeldValue::LampMode {
                mode: self.project.game.lightbar.lamp_mode,
            }),
            HeldTarget::StylePack => Some(HeldValue::StylePack {
                pack: self.project.ambient.style_pack,
            }),
            HeldTarget::SurfaceVisible { surface } => self
                .project
                .surface(surface)
                .map(|s| HeldValue::Bool { value: s.visible }),
            HeldTarget::PieceVisible { piece } => self
                .project
                .ambient
                .piece(piece)
                .map(|p| HeldValue::Bool { value: p.visible }),
            HeldTarget::Param { address } => ParamAddress::parse(address)
                .ok()
                .and_then(|a| self.project.get_param(&a))
                .map(|value| HeldValue::Param { value }),
            HeldTarget::AmbientSnapshot => Some(HeldValue::AmbientSnapshot {
                snapshot: Box::new(AmbientHoldSnapshot::capture(&self.project)),
            }),
        }
    }

    /// Ends rule `rule_id`'s active hold and restores its prior values where nobody changed them since.
    /// What it puts back is one named undo step when that changes the saved show, as the rule's
    /// own change was (see `rule_steps.rs`).
    pub fn end_rule_hold(&mut self, rule_id: &str, now_s: f64) -> bool {
        self.sync_held_from_project_once();
        let restore = self.rules.held.end_rule(rule_id);
        if restore.is_empty() {
            self.persist_held();
            return false;
        }
        let name = self
            .project
            .rules
            .iter()
            .find(|r| r.id == rule_id)
            .map_or_else(|| rule_id.to_string(), |r| r.name.clone());
        self.as_automation(
            rule_id,
            || super::rule_steps::automation_end_step_name(&name),
            |e| e.put_back_held(restore, now_s),
        );
        true
    }

    fn put_back_held(&mut self, restore: Vec<(HeldTarget, HeldValue, HeldValue)>, now_s: f64) {
        let was = std::mem::replace(&mut self.rules.dispatching, true);
        let mut notes = Vec::new();
        for (target, before, expected) in restore {
            if self.capture_held_value(&target).as_ref() != Some(&expected) {
                continue;
            }
            match (target, before) {
                (HeldTarget::Blackout, HeldValue::Bool { value }) => {
                    self.rule_param(
                        "/show/blackout".into(),
                        ParamValue::Bool(value),
                        now_s,
                        &mut notes,
                    );
                    self.rules.held.rule_blackout = false;
                }
                (HeldTarget::AmbientOn, HeldValue::Bool { value }) => {
                    self.rule_command(Command::ShowAmbient { on: value }, now_s, &mut notes);
                }
                (HeldTarget::LampMode, HeldValue::LampMode { mode }) => {
                    let mode = ParamValue::Text(mode.slug().to_string());
                    self.rule_param("/lightbar/mode".into(), mode, now_s, &mut notes);
                }
                (HeldTarget::StylePack, HeldValue::StylePack { pack }) => {
                    let val = pack.map_or_else(String::new, |p| p.name().to_string());
                    self.rule_param(
                        "/ambient/style_pack".into(),
                        ParamValue::Text(val),
                        now_s,
                        &mut notes,
                    );
                }
                (HeldTarget::SurfaceVisible { surface }, HeldValue::Bool { value }) => {
                    self.rule_param(
                        format!("/surface/{surface}/visible"),
                        ParamValue::Bool(value),
                        now_s,
                        &mut notes,
                    );
                }
                (HeldTarget::PieceVisible { piece }, HeldValue::Bool { value }) => {
                    self.rule_param(
                        format!("/ambient/piece/{piece}/visible"),
                        ParamValue::Bool(value),
                        now_s,
                        &mut notes,
                    );
                }
                (HeldTarget::Param { address }, HeldValue::Param { value }) => {
                    self.rule_param(address, value, now_s, &mut notes);
                }
                (HeldTarget::AmbientSnapshot, HeldValue::AmbientSnapshot { snapshot }) => {
                    self.project.ambient = snapshot.ambient;
                    self.project
                        .sources
                        .retain(|s| !s.id.starts_with(OWN_SOURCE));
                    self.project.sources.extend(snapshot.owned_sources);
                    self.project.game.lightbar.ambient_lamp = snapshot.ambient_lamp;
                    self.project.game.lightbar.ambient_rgb = snapshot.ambient_rgb;
                    self.project.game.lightbar.lamp_mode = snapshot.lamp_mode;
                    self.invalidate_frame_scenes();
                    self.reload_sources();
                    self.keep_room_ambient();
                }
                _ => {}
            }
        }
        self.rules.dispatching = was;
        self.persist_held();
    }

    pub(super) fn end_rules_for_event(&mut self, event: &RuleEvent, now_s: f64) {
        let ending = self.rules.held.rules_ending_on_event(event);
        for rid in ending {
            self.end_rule_hold(&rid, now_s);
        }
        if matches!(event, RuleEvent::RoomActive) {
            let empty_ids: Vec<String> = self
                .project
                .rules
                .iter()
                .filter(|r| matches!(r.trigger, RuleTrigger::RoomEmpty { .. }))
                .map(|r| r.id.clone())
                .collect();
            for id in empty_ids {
                self.rules.active_spells.remove(&id);
            }
        }
    }

    /// Releases any rule-held ownership on targets mutated by a non-rule actor.
    pub(super) fn invalidate_rule_holds_for_command(&mut self, cmd: &Command) {
        self.sync_held_from_project_once();
        match cmd {
            Command::ToggleBlackout => {
                self.rules.held.invalidate_target(&HeldTarget::Blackout);
            }
            Command::ShowAmbient { .. }
            | Command::ToggleAmbient
            | Command::SetAmbientEnabled { .. } => {
                self.rules.held.invalidate_target(&HeldTarget::AmbientOn);
            }
            Command::ApplyAtmosphere { .. } => {
                self.rules
                    .held
                    .invalidate_target(&HeldTarget::AmbientSnapshot);
            }
            Command::SetParam { address, .. } => {
                let target = Self::normalize_param_target(address);
                self.rules.held.invalidate_target(&target);
            }
            _ => {}
        }
        self.persist_held();
    }

    #[must_use]
    pub(super) fn rule_state_snapshot(&self) -> RuleStateSnapshot {
        let quiet_minutes = if self.project.ambient.presence.enabled {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let q = (self.ambient.presence_quiet_for(self.sources.time()) / 60.0)
                .floor()
                .clamp(0.0, f64::from(u32::MAX - 1)) as u32;
            q.max(self.room_quiet_minutes())
        } else {
            self.room_quiet_minutes()
        };
        RuleStateSnapshot {
            ctx: self.rule_context(),
            day_part: self.rules.watch.day_part.map(str::to_string),
            quiet_minutes,
            battery: self.rules.watch.last_battery,
            music: self.rules.watch.last_music.clone(),
            presence_state: self.rules.watch.presence.map(|p| p.name().to_string()),
            active_zones: self.rules.watch.active_zones.iter().cloned().collect(),
        }
    }

    /// Evaluates catch-up-enabled rules once when starting or waking inside an active window/state.
    pub fn evaluate_catch_up_rules(&mut self, now_s: f64) -> usize {
        if self.rules.dispatching || self.project.rules.is_empty() {
            return 0;
        }
        self.sync_held_from_project_once();
        let snap = self.rule_state_snapshot();
        let rules = self.project.rules.clone();
        let now = Instant::now();
        let mut fired_count = 0;

        for rule in &rules {
            let trig_ok = trigger_holds_now(&rule.trigger, &snap);
            let cond_ok = rule.conditions.iter().all(|c| c.holds(&snap.ctx));
            if !trig_ok || !cond_ok {
                self.rules.active_spells.remove(&rule.id);
                if self.rules.held.is_holding(&rule.id) && rule.end_policy() == RuleEnd::While {
                    let should_end = matches!(
                        rule.trigger,
                        RuleTrigger::SunEvent { .. }
                            | RuleTrigger::DayPart { .. }
                            | RuleTrigger::CameraZone { .. }
                            | RuleTrigger::BatteryLow { .. }
                            | RuleTrigger::AmbientChanged { .. }
                            | RuleTrigger::Presence { .. }
                    ) || !cond_ok;
                    if should_end {
                        self.end_rule_hold(&rule.id, now_s);
                    }
                }
                continue;
            }
            if !rule.should_catch_up()
                || self.rules.active_spells.contains(&rule.id)
                || self.rules.held.is_holding(&rule.id)
                || (snap.ctx.show_running && !rule.run_during_show)
            {
                continue;
            }
            let fired = self.rules.engine.trigger_one(rule, None, now_s);
            self.rules.active_spells.insert(rule.id.clone());
            self.rules.last_fired_ui.insert(fired.rule_id.clone(), now);
            self.rules.dispatching = true;
            self.execute_rule_actions(&fired, now_s, now);
            self.rules.dispatching = false;
            fired_count += 1;
        }
        fired_count
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod end_and_catch_up_tests {
    use super::*;
    use lumap_core::command::{Actor, CommandEnvelope};
    use lumap_core::project::demo_project;
    use lumap_core::room_clock::Zone;
    use lumap_core::rules::{Outcome, Rule, RuleCondition};

    const FRIDAY: i64 = 20_805 * 86_400;

    #[test]
    fn empty_for_an_hour_then_movement_clears_only_the_rules_own_blackout() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule::preset("nobody_home_blackout").unwrap());
        e.add_rule(Rule::preset("welcome_back").unwrap());
        assert_eq!(
            e.project.rules[0].end_summary(),
            "Ends when someone comes in"
        );

        // Room goes empty for 60 minutes -> rule sets blackout.
        e.dispatch_rule_event(
            RuleEvent::RoomEmpty {
                minutes: 60,
                from: 59,
            },
            10.0,
        );
        assert!(e.project.blackout);
        assert!(e.rules.held.is_holding("nobody_home_blackout"));

        // Movement -> clears rule's blackout and shows welcome ambient.
        e.dispatch_rule_event(RuleEvent::RoomActive, 20.0);
        assert!(!e.project.blackout);
        assert!(!e.rules.held.is_holding("nobody_home_blackout"));

        // Manual blackout set by a person is NEVER cleared by RoomActive or welcome_back.
        e.dispatch(
            CommandEnvelope::new(Actor::Palette, Command::ToggleBlackout),
            30.0,
        )
        .unwrap();
        assert!(e.project.blackout);
        e.dispatch_rule_event(RuleEvent::RoomActive, 100.0);
        assert!(e.project.blackout, "manual blackout must stay on");
    }

    #[test]
    fn duration_hold_and_overlapping_rules_restore_cleanly() {
        let mut e = Editor::new(demo_project(), None);
        let mut r1 = Rule {
            id: "r1".into(),
            name: "Dim 1".into(),
            enabled: true,
            trigger: RuleTrigger::WifiLost,
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::Param {
                address: "/show/master".into(),
                value: ParamValue::Number(0.5),
            }],
            cooldown_seconds: 0.0,
        };
        r1.set_end_policy(RuleEnd::While);
        let mut r2 = Rule {
            id: "r2".into(),
            name: "Dim 2".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::Param {
                address: "/show/master".into(),
                value: ParamValue::Number(0.2),
            }],
            cooldown_seconds: 0.0,
        };
        r2.set_end_policy(RuleEnd::ForMinutes { minutes: 1 });
        e.add_rule(r1);
        e.add_rule(r2);

        e.dispatch_rule_event(RuleEvent::WifiLost, 0.0);
        assert!((e.project.master - 0.5).abs() < 1e-6);
        e.dispatch_notification(lumap_core::rules::Notification::new("x", "y", ""), 10.0);
        assert!((e.project.master - 0.2).abs() < 1e-6, "last to start wins");

        // After 1 min (at 70.0 s), r2 expires and returns r1's 0.5.
        e.tick_rule_watches(70.0);
        assert!((e.project.master - 0.5).abs() < 1e-6);
        assert!(!e.rules.held.is_holding("r2"));
        assert!(e.rules.held.is_holding("r1"));

        // Manual change by user prevents r1 from overwriting when r1 ends.
        e.dispatch(
            CommandEnvelope::new(
                Actor::Osc,
                Command::SetParam {
                    address: "/show/master".into(),
                    value: ParamValue::Number(0.8),
                },
            ),
            75.0,
        )
        .unwrap();
        e.end_rule_hold("r1", 80.0);
        assert!((e.project.master - 0.8).abs() < 1e-6);
    }

    #[test]
    fn start_at_22_puts_up_sunset_scene_and_sleep_over_21_runs_once_and_marks_older_skipped() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule::preset("sunset_evening").unwrap());
        e.add_rule(Rule::preset("friday_night_mix").unwrap());
        e.add_rule(Rule {
            id: "eight".into(),
            name: "Eight".into(),
            enabled: true,
            trigger: RuleTrigger::Schedule {
                weekday: None,
                hour: 20,
                minute: 0,
            },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::WallToast {
                text: "8".into(),
                duration_ms: 500,
            }],
            cooldown_seconds: 0.0,
        });
        // Add a dummy cue "mix" so friday_night_mix doesn't fail lookup.
        e.store_cue("mix", 0.0);

        let zone = Some(Zone::fixed(0));
        // Start at 22:00 UTC on Friday -> sunset_evening catches up once!
        e.tick_rule_clock_at((FRIDAY + 22 * 3600) as f64, zone, 0.0);
        assert!(
            e.ambient.asked_for(),
            "sunset_evening put up ambient at 22:00"
        );
        assert!(e.rules.engine.last_fired("sunset_evening").is_some());
        let first_fired = e.rules.engine.last_fired("sunset_evening");
        e.tick_rule_clock_at((FRIDAY + 22 * 3600 + 60) as f64, zone, 1.0);
        assert_eq!(
            e.rules.engine.last_fired("sunset_evening"),
            first_fired,
            "once"
        );

        // Fresh editor sleeping over 21:00 (from 19:00 to 21:05) -> runs Friday 9 pm once, skips 8 pm.
        let mut e2 = Editor::new(demo_project(), None);
        e2.add_rule(Rule::preset("friday_night_mix").unwrap());
        let mut eight = e.project.rules[2].clone();
        eight.id = "eight".into();
        e2.add_rule(eight);
        e2.tick_rule_clock_at((FRIDAY + 19 * 3600) as f64, zone, 0.0);
        e2.tick_rule_clock_at((FRIDAY + 21 * 3600 + 300) as f64, zone, 1.0);
        assert!(e2.rules.engine.last_fired("friday_night_mix").is_some());
        assert!(e2.rules.engine.last_fired("eight").is_none());
        assert!(matches!(
            e2.rules.engine.trace("eight").map(|t| &t.outcome),
            Some(Outcome::SkippedLate(65))
        ));
    }

    #[test]
    fn leaving_camera_zone_restores_while_rule() {
        let mut e = Editor::new(demo_project(), None);
        let mut bed = Rule {
            id: "bed".into(),
            name: "Bed zone".into(),
            enabled: true,
            trigger: RuleTrigger::CameraZone { zone: "bed".into() },
            conditions: vec![RuleCondition::Until {
                end: RuleEnd::While,
            }],
            run_during_show: true,
            actions: vec![RuleAction::Blackout { on: true }],
            cooldown_seconds: 0.0,
        };
        bed.set_end_policy(RuleEnd::While);
        e.add_rule(bed);
        let ev = |v: f64| CamEvent {
            key: CamKey::Zone { zone: "bed".into() },
            value: v,
        };
        e.note_room_levels(&[ev(1.0)], 1.0);
        e.dispatch_camera_rules(&[ev(1.0)], 1.0);
        assert!(e.project.blackout);
        e.note_room_levels(&[ev(0.0)], 2.0);
        assert!(!e.project.blackout);
    }
}
