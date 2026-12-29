//! Quiet hours in the room: when they hold, who lifted them, and what they did to the last thing
//! that came. What may light or sound is decided in one place, [`room_allows`]; everything here
//! only says what the room is like now, and asks it.
//!
//! Held light eases: in over a few seconds when the quiet starts, away over a minute when it
//! ends by the clock, so nothing on the wall jumps up at seven in the morning.

use super::Editor;
use lumap_core::companion::{COMPANION_BUBBLE_SURFACE_ID, COMPANION_SURFACE_ID};
use lumap_core::presence::PresenceState;
use lumap_core::project::{Project, SourceKind};
use lumap_core::quiet::{room_allows, QuietHours, RoomKind, RoomMoment, RoomRest, QUIET_FLOOR};
use lumap_core::rules::{FiredRule, RuleEvent, RuleTrigger};
use lumap_render::scene::{MaskCache, SurfaceDraw, DEFAULT_MESH_DENSITY};
use lumap_render::Scene;
use lumap_sources::audio::mixer::PcmClip;
use std::collections::BTreeMap;
use std::time::Instant;

/// Seconds the held light takes to come down once the quiet starts, and to come back once
/// somebody lifts it or a show starts.
const EASE_SECS: f64 = 3.0;
/// Seconds it takes to come back when the hours end by themselves.
const MORNING_SECS: f64 = 60.0;
/// The longest step a stalled frame may take of either.
const MOST_STEP_SECS: f64 = 0.5;
/// How often the wall's light is read while something may need it, in seconds.
const READ_EVERY: f64 = 0.5;
/// The most the light read may move in a second, so a moving scene does not make a held thing
/// flicker.
const FOLLOW_PER_SEC: f64 = 0.15;
/// How long the banners and glows stay at full light after a notice that is let through.
const NOTICE_THROUGH_SECS: f64 = 45.0;
/// How far past the end of the hours a lift still counts, should the clock change that night.
const LIFT_SLACK_SECS: f64 = 2.0 * 3600.0;
/// What the quiet remembers. Nothing of it is in the show.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct QuietRuntime {
    /// Lifted by somebody until this many seconds since 1970, or the end of the hours.
    lifted_until: Option<f64>,
    /// Somebody turned the ambient scene on now, in the quiet.
    on_now: bool,
    /// Whether the scene was asked for at the last frame.
    asked_before: Option<bool>,
    /// Whether the clock was in the hours at the last frame.
    inside: bool,
    /// What fires rules now is a safety alert, or the one thing let through.
    through: bool,
    /// Show-clock seconds until which the scene's banners and glows are at full light.
    notices_through: Option<f64>,
    /// When the toast that is let through started.
    toast_through: Option<Instant>,
    /// How bright each projector's picture is, and when that was read.
    walls: BTreeMap<String, (f64, f32)>,
    /// How far the held light is down, `0.0..=1.0`; `None` until the first frame.
    hold: Option<f64>,
    /// Whether the hours ended by themselves, which brings the light back slowly.
    ended_by_clock: bool,
    /// Show-clock seconds of the last frame.
    last_tick: Option<f64>,
    /// How many things were held since the quiet started, and the last of them.
    held: u32,
    last_held: Option<(String, Option<f64>)>,
}

/// What the quiet is doing now, for the line that says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietState {
    /// Nothing is held, and it is not the hour for it.
    Open,
    /// Nothing is held because this computer does not know the local time.
    NoClock,
    /// Held until the time it says, such as `7:00`.
    Until(String),
    /// Held because the room sleeps, at an hour that is not a quiet one.
    Asleep,
    /// It is the hour for it, and somebody lifted it until the time it says.
    Lifted(String),
    /// It is the hour for it, and a show, a game or the scene turned on now has the room.
    Show(String),
}

impl Editor {
    /// The quiet hours of the room.
    #[must_use]
    pub fn quiet_hours(&self) -> &QuietHours {
        &self.project.night_mode.quiet
    }

    /// Changes the quiet hours, as one undo step.
    pub fn edit_quiet_hours(&mut self, f: impl FnOnce(&mut QuietHours)) -> bool {
        self.edit_night_mode("Change quiet hours", |night| f(&mut night.quiet))
    }

    /// Changes the quiet hours while a number is dragged: one undo step once `commit`.
    pub fn edit_quiet_hours_live(&mut self, commit: bool, f: impl FnOnce(&mut QuietHours)) -> bool {
        self.edit_night_mode_as(commit, "Change quiet hours", |night| f(&mut night.quiet))
    }

    /// The local hour the quiet goes by: the clock on the wall, never an hour that is only
    /// looked at. A test build has none until it holds a clock, so its tests are the same at
    /// night.
    fn quiet_clock(&self) -> Option<f64> {
        if crate::folders::TEST_SANDBOX && self.fixed_clock_secs.is_none() {
            return None;
        }
        self.known_hour()
    }

    /// Whether the clock is in the quiet hours, lifted or not.
    pub(crate) fn in_quiet_hours(&self) -> bool {
        self.quiet_hours().holds(self.quiet_clock())
    }

    fn quiet_is_lifted(&self) -> bool {
        self.rules
            .quiet
            .lifted_until
            .is_some_and(|until| self.wall_utc_secs() < until)
    }

    /// Whether somebody lifted the quiet, so that somebody can take it back.
    #[must_use]
    pub fn quiet_is_lifted_by_hand(&self) -> bool {
        self.quiet_is_lifted() || self.rules.quiet.on_now
    }

    /// What can be let through in the quiet hours, as `(what is kept, what it is called)`: a
    /// doorbell always, then what this room's rules and outside calls listen for, and what
    /// came lately.
    #[must_use]
    pub fn quiet_exceptions(&self) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = vec![("doorbell".into(), "doorbell".into())];
        let mut add = |id: &str, name: &str| {
            let id = id.trim();
            let known = found.iter().any(|(have, _)| have.eq_ignore_ascii_case(id));
            if !id.is_empty() && id != "*" && !known {
                found.push((id.to_string(), name.trim().to_string()));
            }
        };
        for hook in &self.project.smart_home.inbound_hooks {
            add(&hook.id, hook.display_name());
        }
        for rule in &self.project.rules {
            if let RuleTrigger::Notification { topic } = &rule.trigger {
                add(topic, topic);
            }
        }
        for seen in self.rules.recent.iter().take(8) {
            if !seen.topic.starts_with("hook:") {
                add(&seen.topic, &seen.topic);
            }
        }
        let picked = &self.quiet_hours().let_through;
        add(picked, picked);
        found
    }

    /// Names a person can tick as safety alert sources on this computer: apps that have sent
    /// notifications (`notice_apps`) and names from [`Self::quiet_exceptions`], deduplicated
    /// case-insensitively and sorted. Nothing is ticked by itself.
    #[must_use]
    pub fn known_safety_source_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let mut add = |raw: &str| {
            let name = raw.trim();
            if name.is_empty() || name == "*" {
                return;
            }
            if !names.iter().any(|have| have.eq_ignore_ascii_case(name)) {
                names.push(name.to_string());
            }
        };
        for app in self.notice_apps() {
            add(&app.name);
        }
        for (id, label) in self.quiet_exceptions() {
            if label.trim().is_empty() {
                add(&id);
            } else {
                add(&label);
            }
        }
        names.sort_by_key(|n| n.to_ascii_lowercase());
        names
    }

    /// A show, a game or a scene turned on now has the room, so nothing is held.
    fn a_show_lifts_the_quiet(&self) -> bool {
        self.show_has_the_room()
            || self.game_is_being_played()
            || self.trying().is_some()
            || (self.rules.quiet.on_now && self.ambient.asked_for())
    }

    /// What the room is like now, for [`room_allows`]. `through`: what comes is let through.
    fn room_moment(&self, through: bool) -> RoomMoment {
        let rest = if self.night_status().asleep {
            RoomRest::Asleep
        } else if self.in_quiet_hours() && !self.quiet_is_lifted() {
            RoomRest::QuietHours
        } else {
            RoomRest::Awake
        };
        RoomMoment {
            blackout: self.project.blackout,
            presence: self.presence_state(),
            rest,
            wall: self.wall_light(),
            show: self.a_show_lifts_the_quiet(),
            let_through: through,
        }
    }

    /// Whether the room is held quiet now.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        let m = self.room_moment(false);
        m.rest != RoomRest::Awake && !m.show
    }

    /// How bright the wall is, as last read: that of the brightest projector.
    fn wall_light(&self) -> f32 {
        let walls = self.rules.quiet.walls.values();
        walls.map(|(_, light)| *light).fold(0.0, f32::max)
    }

    /// What keeps lumap from lighting the wall white by itself, as far as the hour and the
    /// people in the room go. Lifting the quiet for a party does not ask for a white wall, so a
    /// lift does not count here.
    pub(crate) fn white_check_held_by(&self) -> Option<&'static str> {
        let mut moment = self.room_moment(false);
        if moment.rest == RoomRest::Awake && self.in_quiet_hours() {
            moment.rest = RoomRest::QuietHours;
        }
        if room_allows(RoomKind::WhiteCheck, &moment) > 0.0 {
            return None;
        }
        Some(match moment {
            m if m.blackout => "the wall is blacked out",
            m if m.rest == RoomRest::Asleep => "the room is asleep",
            m if matches!(m.presence, PresenceState::Resting | PresenceState::Dark) => {
                "the room rests"
            }
            _ => "it is night",
        })
    }

    /// How much of its light `kind` may have now, `0.0..=1.0`, eased where the quiet starts and
    /// ends.
    #[must_use]
    pub fn light_allowed(&self, kind: RoomKind, through: bool) -> f32 {
        let moment = self.room_moment(through);
        let quiet = moment.rest != RoomRest::Awake && !moment.show;
        let held_now = if quiet { 1.0 } else { 0.0 };
        let hold = self.rules.quiet.hold.unwrap_or(held_now) as f32;
        // On its way in or out: what the quiet would allow, as far as it is down.
        let held = room_allows(
            kind,
            &RoomMoment {
                rest: RoomRest::QuietHours,
                show: false,
                ..moment
            },
        );
        1.0 + (held - 1.0) * hold.clamp(0.0, 1.0)
    }

    /// Whether `kind` (a sound or the voice) is kept silent now.
    pub(super) fn is_silent(&self, kind: RoomKind) -> bool {
        !self.project.blackout && room_allows(kind, &self.room_moment(false)) <= 0.0
    }

    /// Why things are held now, to say at the thing: `quiet until 7:00`.
    #[must_use]
    pub fn quiet_reason(&self) -> Option<String> {
        match self.quiet_state() {
            QuietState::Until(time) => Some(format!("quiet until {time}")),
            QuietState::Asleep => Some("the room is asleep".into()),
            _ => None,
        }
    }

    /// What was done to a `kind` that came now, and why: `held to a glow: quiet until 7:00`.
    /// `None` when it came as it is, or a blackout kept it away (which says so itself).
    fn held_words(&self, kind: RoomKind) -> Option<String> {
        let why = self.quiet_reason()?;
        let moment = self.room_moment(false);
        if moment.blackout || room_allows(kind, &moment) >= 1.0 {
            return None;
        }
        let how = match kind {
            RoomKind::Voice | RoomKind::Sound => "kept silent",
            // Drawn in the picture, which a sleeping room keeps black.
            RoomKind::Flash | RoomKind::Notice | RoomKind::Card | RoomKind::Cast
                if moment.rest == RoomRest::Asleep =>
            {
                "kept dark"
            }
            _ => "held to a glow",
        };
        Some(format!("{how}: {why}"))
    }

    /// What the companion's voice does in the quiet, for the pill beside its hush.
    #[must_use]
    pub fn voice_quiet_words(&self) -> Option<String> {
        let speaks = self.project.companion.enabled && self.project.companion.speak_audio;
        let why = self.quiet_reason().filter(|_| speaks)?;
        self.is_silent(RoomKind::Voice)
            .then(|| format!("No voice: {why}"))
    }

    /// What the quiet is doing now.
    #[must_use]
    pub fn quiet_state(&self) -> QuietState {
        let end = self.quiet_hours().end_label();
        let moment = self.room_moment(false);
        if self.in_quiet_hours() {
            return match moment.rest {
                _ if moment.show => QuietState::Show(end),
                RoomRest::Awake => QuietState::Lifted(end),
                RoomRest::QuietHours | RoomRest::Asleep => QuietState::Until(end),
            };
        }
        if moment.rest == RoomRest::Asleep && !moment.show {
            return QuietState::Asleep;
        }
        let no_clock = self.quiet_hours().on && self.clock_trouble().is_some();
        if no_clock {
            QuietState::NoClock
        } else {
            QuietState::Open
        }
    }

    /// What was held since the quiet started, in a line; `None` when nothing was.
    #[must_use]
    pub fn quiet_held_line(&self) -> Option<String> {
        let rt = &self.rules.quiet;
        let (what, hour) = rt.last_held.as_ref()?;
        let at = hour.map_or(String::new(), |h| {
            let minutes = (h * 60.0).floor().max(0.0) as u32;
            format!(" at {}:{:02}", (minutes / 60) % 24, minutes % 60)
        });
        Some(match rt.held {
            1 => format!("Held once: {what}{at}."),
            n => format!("Held {n} times, last {what}{at}."),
        })
    }

    /// How many things of any kind were held since the quiet started.
    pub(super) fn held_in_the_quiet(&self) -> u32 {
        self.rules.quiet.held
    }

    /// Notes that `what` was held, for the quiet line.
    pub(super) fn note_held(&mut self, what: &str) {
        let hour = self.quiet_clock();
        let rt = &mut self.rules.quiet;
        rt.held = rt.held.saturating_add(1);
        rt.last_held = Some((what.to_string(), hour));
        self.remote_dirty = true;
    }

    /// Lifts the quiet until the end of this night's hours (or the next one's, before they
    /// start). A sleeping room wakes. Nothing of the show changes, so there is no undo step:
    /// [`Self::keep_quiet_again`] takes it back.
    pub fn lift_quiet_for_tonight(&mut self) -> bool {
        let now = self.sources.time();
        if self.night_status().asleep {
            self.wake_from_sleep(now);
        }
        let Some(hour) = self.quiet_clock().filter(|_| self.quiet_hours().on) else {
            return false;
        };
        let end = self.quiet_hours().to.decimal_hour();
        let left = (end - hour).rem_euclid(24.0) * 3600.0;
        self.rules.quiet.lifted_until = Some(self.wall_utc_secs() + left + LIFT_SLACK_SECS);
        self.status = format!(
            "The quiet is lifted until {}.",
            self.quiet_hours().end_label()
        );
        self.quiet_changed();
        true
    }

    /// Takes back [`Self::lift_quiet_for_tonight`] and a scene turned on in the quiet.
    pub fn keep_quiet_again(&mut self) -> bool {
        let rt = &mut self.rules.quiet;
        let lifted = rt.lifted_until.take().is_some();
        let on_now = std::mem::take(&mut rt.on_now);
        if !lifted && !on_now {
            return false;
        }
        self.status = "The quiet hours are kept again.".into();
        self.quiet_changed();
        true
    }

    /// `/ambient/quiet`: 0 lifts the quiet for tonight, 1 keeps it again.
    pub(super) fn quiet_osc_control(&mut self, value: &lumap_core::params::ParamValue) -> bool {
        match value.as_bool() {
            Some(true) => {
                let _ = self.keep_quiet_again();
            }
            Some(false) => {
                let _ = self.lift_quiet_for_tonight();
            }
            None => return false,
        }
        true
    }

    fn quiet_changed(&mut self) {
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    /// Somebody turned the ambient scene on by hand. In the quiet that is a room somebody wants
    /// lit, so nothing is held while it stays on. One left on since the evening is not: the
    /// bedroom would never be quiet.
    pub(super) fn scene_asked_for_by_hand(&mut self) {
        let fresh = self.rules.quiet.asked_before == Some(false) && self.ambient.asked_for();
        if fresh && !self.rule_is_acting() && self.is_quiet() {
            self.rules.quiet.on_now = true;
            self.quiet_changed();
        }
    }

    /// Moves the quiet to `now`: ends a lift when its night is over, and eases the held light.
    pub(super) fn tick_quiet(&mut self, now: f64) {
        let inside = self.in_quiet_hours();
        let asked = self.ambient.asked_for();
        let asleep = self.night_status().asleep;
        let over = self
            .rules
            .quiet
            .lifted_until
            .is_some_and(|until| self.wall_utc_secs() >= until);
        let rt = &mut self.rules.quiet;
        let ended = rt.inside && !inside;
        if ended || over {
            rt.lifted_until = None;
        }
        if ended || !asked || asleep {
            rt.on_now = false;
        }
        rt.asked_before = Some(asked);
        rt.inside = inside;

        let quiet = self.is_quiet();
        let rt = &mut self.rules.quiet;
        let target = if quiet { 1.0 } else { 0.0 };
        let from = rt.hold.unwrap_or(target);
        if quiet {
            rt.ended_by_clock = false;
        } else if ended {
            rt.ended_by_clock = true;
        }
        let long = if rt.ended_by_clock {
            MORNING_SECS
        } else {
            EASE_SECS
        };
        let dt = rt.last_tick.map_or(0.0, |t| (now - t).max(0.0));
        let step = dt.min(MOST_STEP_SECS) / long;
        let hold = if from < target {
            (from + step).min(target)
        } else {
            (from - step).max(target)
        };
        rt.last_tick = Some(now);
        rt.hold = Some(hold);
        if from <= 0.0 && hold > 0.0 {
            // A new quiet: its count starts at nothing.
            rt.held = 0;
            rt.last_held = None;
        }
        if hold <= 0.0 {
            rt.walls.clear();
        }
        if (hold - from).abs() > 1e-9 {
            self.quiet_changed();
        }
    }

    /// Notes what is about to fire rules, so its flash, toast and lamp know whether they are let
    /// through: a safety alert (by its source, never by its words) or the one thing picked. A
    /// sleeping room wakes for it, or its light would be under the sleep's black.
    pub(super) fn note_what_comes(&mut self, event: Option<&RuleEvent>) {
        let names: Vec<String> = match event {
            Some(RuleEvent::Notification(n)) => vec![n.topic.clone()],
            Some(RuleEvent::InboundHook { hook_id, .. }) => {
                vec![hook_id.clone(), format!("hook:{hook_id}")]
            }
            _ => Vec::new(),
        };
        let through = names.iter().any(|n| self.is_let_through(n));
        self.rules.quiet.through = through;
        if through && self.night_status().asleep {
            let now = self.sources.time();
            self.wake_from_sleep(now);
        }
    }

    /// Whether what `name` sends is never held: a safety alert source, or the one thing the
    /// person picked.
    #[must_use]
    pub fn is_let_through(&self, name: &str) -> bool {
        self.focus_config().is_safety_source(name) || self.quiet_hours().lets_through(name)
    }

    /// Whether what this rule does is let through: what fired it is, or the rule itself is the
    /// one thing picked.
    pub(super) fn rule_is_let_through(&self, fired: &FiredRule) -> bool {
        let topic = fired.notification.as_ref().map(|n| n.topic.as_str());
        self.rules.quiet.through
            || topic.is_some_and(|t| self.is_let_through(t))
            || self.quiet_hours().lets_through(&fired.rule_name)
    }

    /// Whether what this rule does with `kind` comes as it is. Says in `notes` when it does
    /// not.
    pub(super) fn rule_comes_through(
        &mut self,
        kind: RoomKind,
        fired: &FiredRule,
        notes: &mut Vec<String>,
    ) -> bool {
        if self.rule_is_let_through(fired) {
            return true;
        }
        if let Some(line) = self.held_words(kind) {
            self.note_held(&fired.rule_name);
            if !notes.contains(&line) {
                notes.push(line);
            }
        }
        false
    }

    /// Temporarily sets whether the current rule action is let through quiet hours, returning
    /// the closure's value after restoring the previous flag.
    pub(super) fn with_let_through_rule<R>(
        &mut self,
        through: bool,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let prev = std::mem::replace(&mut self.rules.quiet.through, through);
        let out = f(self);
        self.rules.quiet.through = prev;
        out
    }

    /// Refuses a rule's `/game/rumble` command during quiet hours (unless let through), counting
    /// it in the quiet summary and returning the reason to record on the command bus.
    pub(super) fn quiet_refuses_rule_command(
        &mut self,
        command: &lumap_core::command::Command,
    ) -> Option<String> {
        if self.rules.quiet.through {
            return None;
        }
        let lumap_core::command::Command::SetParam { address, .. } = command else {
            return None;
        };
        if address.trim() != "/game/rumble" || !self.is_silent(RoomKind::Sound) {
            return None;
        }
        let line = self
            .held_words(RoomKind::Sound)
            .unwrap_or_else(|| "kept silent: quiet hours".into());
        self.note_held("/game/rumble");
        Some(line)
    }

    /// `rgb` and its blink as a lamp may show them now: dimmed, and steady, in the quiet.
    pub(super) fn lamp_flash_allowed(
        &self,
        rgb: [u8; 3],
        blink: bool,
        through: bool,
    ) -> ([u8; 3], bool) {
        let light = self.light_allowed(RoomKind::LampFlash, through);
        if light >= 1.0 {
            return (rgb, blink);
        }
        (scaled(rgb, light), false)
    }

    /// A rule's lamp flash as it may be now, said in `notes` when it is held.
    pub(super) fn rule_lamp_flash(
        &mut self,
        (rgb, blink): ([u8; 3], bool),
        fired: &FiredRule,
        notes: &mut Vec<String>,
    ) -> ([u8; 3], bool) {
        let through = self.rule_comes_through(RoomKind::LampFlash, fired, notes);
        self.lamp_flash_allowed(rgb, blink, through)
    }

    /// Notes that the toast that started at `started` is let through, when `fired` is; says so
    /// in `notes` when it is held.
    pub(super) fn rule_toast_shown(
        &mut self,
        started: Instant,
        fired: &FiredRule,
        notes: &mut Vec<String>,
    ) {
        let through = self.rule_comes_through(RoomKind::Toast, fired, notes);
        self.rules.quiet.toast_through = through.then_some(started);
    }

    /// Notes whether the toast from `topic` that started at `started` is let through.
    pub(super) fn topic_toast_shown(&mut self, started: Instant, topic: &str) {
        self.rules.quiet.toast_through = self.is_let_through(topic).then_some(started);
    }

    /// How bright the toast on the wall may be now, `0.0..=1.0`.
    pub(super) fn toast_light(&self) -> f32 {
        let started = self.rules.wall_toast.as_ref().map(|t| t.2);
        let through = started.is_some() && self.rules.quiet.toast_through == started;
        self.light_allowed(RoomKind::Toast, through)
    }

    /// A notice from `topic` goes into the scene's banners and glows: at full light for a while
    /// when it is let through, else as the quiet has it. Returns what to say after its line.
    pub(super) fn notice_goes_up(&mut self, topic: &str, now: f64) -> String {
        if self.is_let_through(topic) {
            self.rules.quiet.notices_through = Some(now + NOTICE_THROUGH_SECS);
            return String::new();
        }
        let shown = self.project.sources.iter().any(|s| draws_notices(&s.kind));
        let Some(line) = self.held_words(RoomKind::Notice).filter(|_| shown) else {
            return String::new();
        };
        self.note_held(topic);
        format!(" ({line})")
    }

    /// What to say after a cast's line while it is held.
    pub(super) fn cast_held_words(&mut self) -> String {
        let Some(line) = self.held_words(RoomKind::Cast) else {
            return String::new();
        };
        self.note_held("a cast");
        format!(", {line}")
    }

    /// Plays `clip` at its place on the wall, as `play_surface_clip_anyway` does, unless
    /// the room is kept silent.
    pub fn play_surface_clip(
        &mut self,
        surface_id: Option<&str>,
        local_uv: Option<[f64; 2]>,
        clip: &PcmClip,
        base_gain: f32,
        depth: f64,
        mute_in_focus: bool,
    ) -> bool {
        !self.is_silent(RoomKind::Sound)
            && self.play_surface_clip_anyway(
                surface_id,
                local_uv,
                clip,
                base_gain,
                depth,
                mute_in_focus,
            )
    }

    /// Says on the status line that a sound somebody asked for was kept silent, when it was.
    pub(super) fn say_sound_held(&mut self) {
        if let Some(line) = self.held_words(RoomKind::Sound) {
            self.note_held("a sound");
            self.status = format!("The sound was {line}.");
        }
    }

    /// The flashes on the wall at show-clock `now`, a rule's and a chime's.
    pub(crate) fn surface_flashes_now(&self, now: f64) -> Vec<WallFlash> {
        let by_rules = self.active_surface_flashes(now).into_iter();
        let by_chimes = self.active_chime_flashes().into_iter();
        by_rules
            .map(|(surface, rgb, strength)| {
                let mut lit = self.rules.flashes.iter();
                let through = lit.any(|f| f.surface == surface && f.through);
                WallFlash {
                    light: self.light_allowed(RoomKind::Flash, through),
                    surface,
                    rgb,
                    strength,
                }
            })
            .chain(by_chimes.map(|(surface, rgb, strength)| WallFlash {
                light: self.light_allowed(RoomKind::Flash, false),
                surface,
                rgb,
                strength: f64::from(strength),
            }))
            .collect()
    }

    /// How far what stands in the scene is held at show-clock `now`; `None` when nothing is.
    pub(crate) fn held_look(&self, now: f64) -> Option<HeldLook> {
        let quiet = &self.rules.quiet;
        if self.project.blackout || (quiet.hold.unwrap_or(0.0) <= 0.0 && !self.is_quiet()) {
            return None;
        }
        let notices = quiet.notices_through.is_some_and(|until| now < until);
        Some(HeldLook {
            card: self.light_allowed(RoomKind::Card, false),
            cast: self.light_allowed(RoomKind::Cast, false),
            notice: self.light_allowed(RoomKind::Notice, notices),
        })
    }

    /// Whether the light of `output`'s picture should be read again at show-clock `now`.
    pub(crate) fn wall_read_is_due(&self, output: &str, now: f64) -> bool {
        let last = self.rules.quiet.walls.get(output);
        last.is_none_or(|(at, _)| (now - at).abs() >= READ_EVERY)
    }

    /// Takes in how bright `output`'s picture is, read at show-clock `now`.
    pub(crate) fn wall_was_read(&mut self, output: &str, now: f64, read: f32) {
        let walls = &mut self.rules.quiet.walls;
        let light = match walls.get(output) {
            Some((at, light)) if (now - at).abs() < 5.0 * READ_EVERY => {
                let most = ((now - at).abs() * FOLLOW_PER_SEC) as f32;
                light + (read - light).clamp(-most, most)
            }
            _ => read,
        };
        walls.insert(output.to_string(), (now, light));
        // A projector that is not drawn any more says nothing about the wall.
        walls.retain(|_, (at, _)| (now - *at).abs() < 10.0);
    }
}

/// A surface lit for a moment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WallFlash {
    surface: String,
    rgb: [u8; 3],
    strength: f64,
    light: f32,
}

impl WallFlash {
    /// Lights its surface in `scene`: added to the picture as ever, or a wash while it is held.
    pub(crate) fn light_up(&self, scene: &mut Scene, project: &Project, cache: &mut MaskCache) {
        let (surface, rgb, k) = (self.surface.as_str(), self.rgb, self.strength);
        if self.light < 1.0 {
            let light = f64::from(self.light);
            scene.add_held_flash(project, surface, rgb, k, light, DEFAULT_MESH_DENSITY, cache);
        } else {
            scene.add_flash(project, surface, rgb, k, DEFAULT_MESH_DENSITY, cache);
        }
    }
}

/// How bright what came by itself and stands in the scene may be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HeldLook {
    card: f32,
    cast: f32,
    notice: f32,
}

impl HeldLook {
    /// How bright `scene` is without what is held.
    pub(crate) fn read(scene: &Scene, project: &Project) -> f32 {
        scene.mean_light(|d| kind_of(d, project).is_some())
    }

    /// Dims what is held in `scene`.
    pub(crate) fn lay_on(self, scene: &mut Scene, project: &Project) {
        let held = [
            (RoomKind::Card, self.card),
            (RoomKind::Cast, self.cast),
            (RoomKind::Notice, self.notice),
        ];
        for (kind, light) in held.into_iter().filter(|(_, light)| *light < 1.0) {
            scene.dim_draws(f64::from(light), |d| kind_of(d, project) == Some(kind));
        }
    }
}

/// What a draw of the scene is to the quiet, when it is something that came by itself.
fn kind_of(draw: &SurfaceDraw, project: &Project) -> Option<RoomKind> {
    let id = draw.id.as_str();
    if id == COMPANION_SURFACE_ID || id == COMPANION_BUBBLE_SURFACE_ID {
        return Some(RoomKind::Card);
    }
    if id.starts_with("ambient-piece-cast-") {
        return Some(RoomKind::Cast);
    }
    let notice = project
        .source(&draw.source_id)
        .is_some_and(|s| draws_notices(&s.kind));
    notice.then_some(RoomKind::Notice)
}

pub(super) const fn draws_notices(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Notifications { .. } | SourceKind::NoticeGlow { .. }
    )
}

/// `rgb` at `light` of its brightness, never quite out.
fn scaled(rgb: [u8; 3], light: f32) -> [u8; 3] {
    let light = light.clamp(QUIET_FLOOR, 1.0);
    rgb.map(|c| (f32::from(c) * light).round() as u8)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "quiet_tests.rs"]
mod tests;
