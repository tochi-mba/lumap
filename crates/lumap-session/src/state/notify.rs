//! The one road every notification takes, wherever it comes from: the computer's own toasts
//! ([`lumap_sources::live_input::notices`]), the webhook `/api/notify` and the phone remote,
//! OSC `/notify`, `Command::DispatchNotification` (MCP, the lab, the palette), the test buttons,
//! and a rule's own `/notify` patch.
//!
//! [`NoticeGate::judge`] is the one place that decides what happens to each:
//!
//! - **The same again** (same title and body, any source) within [`SAME_WITHIN`] seconds is
//!   dropped: a webhook retried, or a phone message mirrored to the computer, shows once.
//! - **A flood**: more than [`FLOOD_MAX`] within [`FLOOD_WINDOW`] seconds, the rest are held
//!   back (counted, not shown, no rules).
//! - **The wall** (the banners and glows) stays quiet while a show has the room, unless the show
//!   itself maps a notifications banner or glow on one of its surfaces; and in a blackout.
//! - **Rules** hear every notification that passes except one a rule sent itself, so a rule
//!   cannot set itself off (the rule engine's own re-entrancy guard is the second lock).
//! - **Safety**: only a notification from a source the owner marked as safety
//!   ([`lumap_core::focus::FocusConfig::safety_sources`]) breaks through Focus and *Keep
//!   personal on phone*. Its words are never read for this, so no wording makes it one.
//! - **Manners** ([`manners`]): each app shows its words, its name or nothing, as a person picked
//!   on this computer, and a login code shows for none. What the wall may not show, the rules
//!   and everything after them do not get either.
//! - **Words**: a computer's own toast's words go to the wall and to the rules only, and only
//!   when picked. The companion's event feed and the Automations card's recent list get the
//!   app's name instead. The status line names the app only, whoever sent it: every status line
//!   goes into the log file, and no word is ever written to disk.
//!
//! A notice someone sent on purpose (a test button, the lab, a direct call) skips the
//! de-duplication and the flood limit, never the rest.

#[path = "focus_duration_ops.rs"]
mod focus_duration_ops;
pub mod manners;

use super::Editor;
use lumap_core::command::Actor;
use lumap_core::companion::manners::{
    is_call_back_phrase, is_go_away_phrase, is_hush_phrase, CompanionManners, HushSource,
    QueuedTurnOutcome, SpeakDecision, SpeakerRole, SpeechContext, TalkPolicy, UnpromptedReason,
    DEFAULT_HUSH_SECS,
};
use lumap_core::focus::{FocusConfig, FocusState, SoftToastIndicator};
use lumap_core::notice_manners::Shows;
use lumap_core::project::SourceKind;
use lumap_core::rules::{Notification, RuleEvent, RuleTrigger};
use lumap_core::words::count;
#[cfg(test)]
use lumap_sources::live_input::notices;
use lumap_sources::live_input::notices::{NoticeFeed, Picture};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Seconds within which the same notification again is dropped.
pub const SAME_WITHIN: f64 = 8.0;
/// The window the flood limit counts over, in seconds.
pub const FLOOD_WINDOW: f64 = 10.0;
/// The most notifications that pass within [`FLOOD_WINDOW`].
pub const FLOOD_MAX: usize = 6;

/// Where a notification came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeOrigin {
    /// The computer's own notification centre.
    System,
    /// The webhook `/api/notify` (also what the phone page posts).
    Web,
    /// OSC `/notify` or MIDI.
    Osc,
    /// A command from the phone remote.
    Phone,
    /// An agent: MCP, the lab, the room assistant.
    Agent,
    /// A person on purpose: a test button, the palette, a shortcut.
    Hand,
    /// A rule's own action.
    Rule,
}

impl NoticeOrigin {
    /// The origin of a command sent by `actor`.
    #[must_use]
    pub fn from_actor(actor: Actor) -> Self {
        match actor {
            Actor::Person | Actor::Palette | Actor::Shortcut => Self::Hand,
            Actor::Lab | Actor::Mcp | Actor::Assistant => Self::Agent,
            Actor::PhoneRemote => Self::Phone,
            Actor::Osc | Actor::Midi => Self::Osc,
            Actor::Companion(asker) => match asker {
                lumap_core::companion::CompanionAsker::Phone
                | lumap_core::companion::CompanionAsker::GuestPhone => Self::Phone,
                lumap_core::companion::CompanionAsker::Owner
                | lumap_core::companion::CompanionAsker::Voice => Self::Hand,
                lumap_core::companion::CompanionAsker::OutsideAi
                | lumap_core::companion::CompanionAsker::CoPilot => Self::Agent,
            },
            Actor::Rule => Self::Rule,
        }
    }

    /// Short name for the companion feed.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "computer",
            Self::Web => "webhook",
            Self::Osc => "osc",
            Self::Phone => "phone",
            Self::Agent => "agent",
            Self::Hand => "hand",
            Self::Rule => "rule",
        }
    }

    /// Sent on purpose: skips the de-duplication and the flood limit.
    fn deliberate(self) -> bool {
        self == Self::Hand
    }

    /// Whether its words may go further than the wall and the rules.
    fn shares_words(self) -> bool {
        self != Self::System
    }
}

/// What the room is doing when a notification comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    /// A show has the room.
    pub show_running: bool,
    /// The show maps a notifications banner or glow itself.
    pub show_allows: bool,
    /// The projectors are blacked out.
    pub blackout: bool,
    /// What the notification may show ([`manners`]).
    pub shows: Shows,
}

/// Where a notification that passed goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    /// Onto the wall's banners and glows.
    pub wall: bool,
    /// Into the rules.
    pub rules: bool,
    /// Its words to the companion feed and the recent list.
    pub share_words: bool,
}

/// What [`NoticeGate::judge`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It goes on, this way.
    Pass(Route),
    /// The same one came a moment ago.
    Same,
    /// Too many at once.
    Flood,
}

/// What the road remembers between notifications.
#[derive(Debug, Default)]
pub struct NoticeGate {
    /// `(when, title and body)` of the ones that passed lately.
    lately: VecDeque<(f64, String)>,
    /// When the ones within the flood window passed.
    passed: VecDeque<f64>,
    /// The same for the apps kept off the wall: theirs never hold another's back.
    passed_unseen: VecDeque<f64>,
    /// How many were dropped as the same again or as a flood.
    pub held_back: u64,
    /// What did not reach the wall as it is.
    missed: manners::Missed,
    /// The choice for an app that was changed last.
    last_choice: Option<manners::LastChoice>,
    /// Friends were here at the last frame.
    friends_were: bool,
    /// The rules running now were set off by an app that is kept off the wall.
    off_the_wall: bool,
    /// Who spoke of a code lately, and when: the code itself may come in the next one.
    code_near: VecDeque<(f64, String)>,
}

impl NoticeGate {
    /// Decides what happens to `n` from `origin` at `now` (seconds on the editor's clock).
    pub fn judge(
        &mut self,
        origin: NoticeOrigin,
        n: &Notification,
        m: Moment,
        now: f64,
    ) -> Verdict {
        let fresh = |t: f64, window: f64| t <= now && now - t < window;
        self.lately.retain(|(t, _)| fresh(*t, SAME_WITHIN));
        self.passed.retain(|t| fresh(*t, FLOOD_WINDOW));
        self.passed_unseen.retain(|t| fresh(*t, FLOOD_WINDOW));
        let unseen = m.shows == Shows::Hidden;
        if !origin.deliberate() {
            let key = key(n);
            if self.lately.iter().any(|(_, k)| *k == key) {
                self.held_back += 1;
                return Verdict::Same;
            }
            let passed = if unseen {
                &mut self.passed_unseen
            } else {
                &mut self.passed
            };
            if passed.len() >= FLOOD_MAX {
                self.held_back += 1;
                return Verdict::Flood;
            }
            passed.push_back(now);
            self.lately.push_back((now, key));
        }
        Verdict::Pass(Route {
            wall: !unseen && !m.blackout && (!m.show_running || m.show_allows),
            rules: origin != NoticeOrigin::Rule,
            share_words: origin.shares_words() && m.shows == Shows::Words,
        })
    }
}

/// What makes two notifications the same: their words, or their topic when they have none.
fn key(n: &Notification) -> String {
    if n.title.is_empty() && n.body.is_empty() {
        format!("#{}", n.topic.to_lowercase())
    } else {
        format!("{}\u{1f}{}", n.title.to_lowercase(), n.body.to_lowercase())
    }
}

impl Editor {
    /// What the room is doing, for [`NoticeGate::judge`].
    #[must_use]
    pub fn notice_moment(&self) -> Moment {
        Moment {
            show_running: !self.wall_can_be_borrowed(),
            show_allows: self.show_maps_notices(),
            blackout: self.project.blackout,
            shows: Shows::Words,
        }
    }

    /// True when a visible surface of the show shows a notifications banner or glow.
    fn show_maps_notices(&self) -> bool {
        self.project.surfaces.iter().any(|s| {
            s.visible
                && self.project.source(&s.source).is_some_and(|src| {
                    matches!(
                        src.kind,
                        SourceKind::Notifications { .. } | SourceKind::NoticeGlow { .. }
                    )
                })
        })
    }

    /// True when an enabled rule listens to notifications, so the computer's own are read even
    /// with no banner or glow on the wall.
    #[must_use]
    pub fn wants_system_notices(&self) -> bool {
        self.project
            .rules
            .iter()
            .any(|r| r.enabled && matches!(r.trigger, RuleTrigger::Notification { .. }))
    }

    /// Takes the computer's new notifications from `feed` down the one road; once a frame.
    /// Returns how many passed.
    pub fn pump_system_notices(&mut self, feed: &dyn NoticeFeed, now_s: f64) -> usize {
        if self.wants_system_notices() {
            feed.want();
        }
        let mut passed = 0;
        for n in feed.take() {
            let origin = if n.by_hand {
                NoticeOrigin::Hand
            } else {
                NoticeOrigin::System
            };
            let note = Notification::new(&n.app, &n.title, &n.body);
            if self
                .receive_notice(origin, note, n.picture, now_s)
                .is_some()
            {
                passed += 1;
            }
        }
        passed
    }

    /// The one road: judges `notice` and sends it to the wall, the rules, the companion feed
    /// and the recent list as [`NoticeGate::judge`] decides, with only what its app may show.
    /// Returns how many rules fired, or `None` when it was held back.
    #[allow(clippy::needless_pass_by_value)]
    pub fn receive_notice(
        &mut self,
        origin: NoticeOrigin,
        notice: Notification,
        picture: Option<Picture>,
        now_s: f64,
    ) -> Option<usize> {
        let _ = self.reconcile_focus();
        // What it may show comes from where it came from and what was picked for that, never
        // from its words, which can only take a login code out.
        let manners = self.manners_of(origin, &notice, now_s);
        let moment = Moment {
            shows: manners.shows,
            ..self.notice_moment()
        };
        let unseen = manners.shows == Shows::Hidden;
        let route = match self.notices.judge(origin, &notice, moment, now_s) {
            Verdict::Pass(route) => route,
            _ if unseen => return None,
            held => {
                self.status = match held {
                    Verdict::Same => {
                        format!("Notification from {} came again: shown once.", notice.topic)
                    }
                    _ => format!(
                        "Too many notifications at once: {} held back so far.",
                        self.notices.held_back
                    ),
                };
                return None;
            }
        };
        let new_app = manners.joins && self.meet_notice_app(&notice.topic);
        let shown = manners.dress(&notice);
        let held_before = self.held_in_the_quiet();
        let fired = if route.rules {
            self.notices.off_the_wall = unseen;
            let fired = self.dispatch_rule_event(RuleEvent::Notification(shown.clone()), now_s);
            self.notices.off_the_wall = false;
            fired
        } else {
            0
        };
        if self.keep_personal_on_phone() && !manners.safety {
            self.keep_notice_on_phone(&notice, route, now_s);
            if !unseen {
                self.count_quiet(held_before, &notice.topic);
            }
            return Some(fired);
        }
        if unseen {
            self.status = "A notification was kept off the wall, as you picked for its app.".into();
            return Some(fired);
        }
        let downgrade = self.focus_state().should_downgrade_toast(manners.safety);
        if route.wall && downgrade {
            let named = if route.share_words && !shown.title.is_empty() {
                &shown.title
            } else {
                &shown.topic
            };
            if let Some((toast_text, accent, _, _)) = self.rules.wall_toast.take() {
                self.record_focus_soft_toast(&toast_text, accent);
            } else {
                self.record_focus_soft_toast(named, [140, 148, 142]);
            }
        } else if route.wall {
            manners.put_up(&shown, picture);
        }
        self.tell_about_notice(origin, route, &shown, fired);
        if route.wall && !downgrade {
            let held = self.notice_goes_up(&notice.topic, now_s);
            self.status.push_str(&held);
        } else if !route.wall {
            self.count_missed(moment, &notice.topic);
        }
        self.count_quiet(held_before, &notice.topic);
        if new_app && manners.shows == Shows::Name {
            self.say_new_app(&notice.topic);
        } else if manners.code {
            self.status.push_str(" (a code was left out)");
        }
        Some(fired)
    }

    /// The companion feed and the recent list, with a computer toast's words left out, and the
    /// status line with nobody's words. `notice` is what its app may show.
    fn tell_about_notice(
        &mut self,
        origin: NoticeOrigin,
        route: Route,
        notice: &Notification,
        fired: usize,
    ) {
        let (title, body) = if route.share_words && !notice.title.is_empty() {
            (notice.title.clone(), notice.body.clone())
        } else if route.share_words {
            (notice.topic.clone(), notice.body.clone())
        } else {
            (notice.topic.clone(), String::new())
        };
        if self.project.companion.enabled {
            let mut data = serde_json::json!({
                "topic": notice.topic,
                "origin": origin.label(),
                "fired_rules": fired,
                "on_wall": route.wall,
            });
            if route.share_words {
                data["title"] = serde_json::json!(title);
                data["body"] = serde_json::json!(body);
            }
            self.push_companion_event(
                lumap_core::companion::CompanionEventKind::Notification,
                format!("[{}] {title}", notice.topic),
                Some(self.companion.position),
                Some(data),
            );
        }
        self.rules
            .recent
            .push_front(super::rules::NotificationRecord {
                topic: notice.topic.clone(),
                title,
                body,
                fired_rules: fired,
                at: Instant::now(),
            });
        while self.rules.recent.len() > RECENT {
            self.rules.recent.pop_back();
        }
        let wall = if route.wall { "" } else { " (wall kept quiet)" };
        self.status = if fired > 0 {
            format!(
                "Notification [{}] -> fired {rules}{wall}",
                notice.topic,
                rules = count(fired, "rule")
            )
        } else {
            format!("Notification [{}] (no matching rule){wall}", notice.topic)
        };
    }
}

/// Outcome of routing a `WallToast` through the Focus / Do Not Disturb gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallToastOutcome {
    /// Full wall banner shown on projector outputs.
    Banner,
    /// Casual notice downgraded to a low-contrast corner indicator dot during Focus.
    CornerDot,
    /// Suppressed (e.g., global blackout).
    Suppressed,
}

/// What the projector wall displays for notifications at this instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WallToastDisplay {
    /// Nothing shown.
    Hidden,
    /// Full wall notification banner.
    Banner {
        /// Banner headline/body text.
        text: String,
        /// RGB accent colour.
        accent: [u8; 3],
        /// Opacity `0..=255`.
        alpha_byte: u8,
        /// How bright its words and edge are, `0..=255`: less than all of it in quiet hours.
        light_byte: u8,
    },
    /// Calm low-contrast corner indicator dot during Focus.
    CalmDot(SoftToastIndicator),
}

#[derive(Debug, Clone)]
struct SetFocusConfigCmd {
    session_id: u64,
    before: FocusConfig,
    after: FocusConfig,
}

impl lumap_core::undo::Command<lumap_core::project::Project> for SetFocusConfigCmd {
    fn apply(&self, p: &mut lumap_core::project::Project) {
        with_focus_mut(self.session_id, |st| st.config = self.after.clone());
        lumap_core::focus::write_focus_config(p, &self.after);
    }

    fn revert(&self, p: &mut lumap_core::project::Project) {
        with_focus_mut(self.session_id, |st| st.config = self.before.clone());
        lumap_core::focus::write_focus_config(p, &self.before);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn focus_store() -> &'static Mutex<HashMap<u64, FocusState>> {
    static STORE: OnceLock<Mutex<HashMap<u64, FocusState>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = focus_store().lock() {
        guard.remove(&session_id);
    }
}

pub(super) fn with_focus<R>(session_id: u64, f: impl FnOnce(&FocusState) -> R) -> R {
    match focus_store().lock() {
        Ok(guard) => match guard.get(&session_id) {
            Some(st) => f(st),
            None => f(&FocusState::default()),
        },
        Err(_) => f(&FocusState::default()),
    }
}

pub(super) fn with_focus_mut<R>(session_id: u64, f: impl FnOnce(&mut FocusState) -> R) -> R {
    match focus_store().lock() {
        Ok(mut guard) => f(guard.entry(session_id).or_default()),
        Err(_) => f(&mut FocusState::default()),
    }
}

impl Editor {
    /// Snapshot of current Focus / Do Not Disturb runtime state.
    #[must_use]
    pub fn focus_state(&self) -> FocusState {
        with_focus(self.session_id, Clone::clone)
    }

    /// Current Focus / Do Not Disturb settings.
    #[must_use]
    pub fn focus_config(&self) -> FocusConfig {
        let mut config = with_focus(self.session_id, |st| st.config.clone());
        // The list is this computer's, whatever the show or an undone step says.
        config.safety_sources = self.safety_sources().to_vec();
        config
    }

    /// True when Focus / Do Not Disturb is active.
    #[must_use]
    pub fn is_focus_active(&self) -> bool {
        with_focus(self.session_id, FocusState::is_active)
    }

    /// True when Focus is pausing non-pinned follower surface swaps.
    #[must_use]
    pub fn focus_should_freeze_followers(&self) -> bool {
        with_focus(self.session_id, FocusState::should_freeze_followers)
    }

    /// True when Focus is muting automatic companion TTS.
    #[must_use]
    pub fn focus_should_mute_voice(&self) -> bool {
        with_focus(self.session_id, FocusState::should_mute_companion_voice)
    }

    /// True when Focus is muting ambient piece chimes.
    #[must_use]
    pub fn focus_should_mute_chimes(&self) -> bool {
        with_focus(self.session_id, FocusState::should_mute_piece_chimes)
    }

    /// Current low-contrast corner indicator dot, if casual wall toasts were softened in Focus.
    #[must_use]
    pub fn focus_toast_indicator(&self) -> Option<SoftToastIndicator> {
        with_focus(self.session_id, |st| st.soft_toast.clone())
    }

    /// Clears the calm corner indicator dot.
    pub fn clear_focus_toast_indicator(&mut self) {
        with_focus_mut(self.session_id, FocusState::clear_soft_toast);
        self.remote_dirty = true;
    }

    fn record_focus_soft_toast(&mut self, summary: &str, accent: [u8; 3]) {
        with_focus_mut(self.session_id, |st| st.record_soft_toast(summary, accent));
        self.remote_dirty = true;
    }

    /// Enables or disables Focus / Do Not Disturb, freezing or cleanly restoring followers.
    pub fn set_focus_enabled(&mut self, enabled: bool) -> bool {
        let was = self.is_focus_active();
        if was == enabled {
            return false;
        }
        if enabled {
            self.enter_focus_mode();
        } else {
            self.exit_focus_mode();
        }
        true
    }

    /// Toggles Focus / Do Not Disturb and returns the new enabled state.
    pub fn toggle_focus(&mut self) -> bool {
        let next = !self.is_focus_active();
        let _ = self.set_focus_enabled(next);
        next
    }

    /// Updates Focus / Do Not Disturb settings cleanly, syncing freeze and voice state.
    pub fn edit_focus(&mut self, label: &str, f: impl FnOnce(&mut FocusConfig)) -> bool {
        let mut before = self.focus_config();
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            return false;
        }
        // The safety alert sources are this computer's, not the show's: kept at once, no step.
        let listed = std::mem::take(&mut after.safety_sources);
        if listed != std::mem::take(&mut before.safety_sources) && !self.set_safety_sources(&listed)
        {
            return false;
        }
        if after == before {
            return true;
        }
        if after.enabled == before.enabled {
            with_focus_mut(self.session_id, |st| st.config = after.clone());
            if after.enabled && after.freeze_followers != before.freeze_followers {
                if after.freeze_followers {
                    self.freeze_non_pinned_followers();
                } else {
                    self.unfreeze_focus_followers();
                }
            }
            if after.should_mute_companion_voice() {
                self.companion.voice.stop();
            }
        } else {
            with_focus_mut(self.session_id, |st| st.config = after.clone());
            if after.enabled {
                self.apply_focus_enter_side_effects(&after);
            } else {
                self.apply_focus_exit_side_effects();
            }
        }
        lumap_core::focus::write_focus_config(&mut self.project, &after);
        self.history.push_applied(
            Some(label.to_string()),
            Box::new(SetFocusConfigCmd {
                session_id: self.session_id,
                before,
                after,
            }),
        );
        self.history.commit();
        self.keep_room_ambient();
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    fn enter_focus_mode(&mut self) {
        let cfg = self.focus_config();
        self.apply_focus_enter_side_effects(&cfg);
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    fn apply_focus_enter_side_effects(&mut self, cfg: &FocusConfig) {
        let now = self.sources.time();
        let mut surfaces = BTreeMap::new();
        for status in self.follower_statuses() {
            if !status.pinned {
                surfaces.insert(status.id, status.current_surface);
            }
        }
        let speak_audio = Some(self.project.companion.speak_audio);
        let ambient_sound = Some(self.project.ambient.sound);
        with_focus_mut(self.session_id, |st| {
            st.config = cfg.clone();
            st.enter_focus(now, surfaces, speak_audio, ambient_sound);
        });
        if cfg.freeze_followers {
            self.freeze_non_pinned_followers();
        }
        if cfg.mute_companion_voice {
            self.companion.voice.stop();
            if let Some(sp) = self.companion.speech.as_mut() {
                sp.speaking = false;
            }
        }
        self.status = "Focus / Do Not Disturb active".into();
    }

    fn exit_focus_mode(&mut self) {
        self.apply_focus_exit_side_effects();
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    fn apply_focus_exit_side_effects(&mut self) {
        self.unfreeze_focus_followers();
        self.status = "Focus / Do Not Disturb off".into();
    }

    fn freeze_non_pinned_followers(&mut self) {
        let to_freeze: Vec<(String, String)> = with_focus(self.session_id, |st| {
            st.restore
                .as_ref()
                .map(|r| {
                    r.follower_surfaces
                        .iter()
                        .filter_map(|(id, surf)| surf.as_ref().map(|s| (id.clone(), s.clone())))
                        .collect()
                })
                .unwrap_or_default()
        });
        for (slot_id, surface_id) in to_freeze {
            let _ = self.pin_follower_slot(&slot_id, Some(&surface_id));
        }
    }

    fn unfreeze_focus_followers(&mut self) {
        let snapshot = with_focus_mut(self.session_id, FocusState::exit_focus);
        let Some(restored) = snapshot else {
            return;
        };
        for slot_id in restored.follower_surfaces.keys() {
            let _ = self.unpin_follower_slot(slot_id);
        }
        let now = self.sources.time();
        let _ = self.tick_followers(now);
    }

    /// Routes a `WallToast` banner through Focus: one from a source the owner marked as safety
    /// stays visible, while casual notices downgrade to a calm corner indicator dot when Focus is active.
    pub fn dispatch_wall_toast(
        &mut self,
        topic: &str,
        text: &str,
        accent: [u8; 3],
        duration_ms: u32,
        now: Instant,
    ) -> WallToastOutcome {
        if self.project.blackout {
            return WallToastOutcome::Suppressed;
        }
        let _ = self.reconcile_focus();
        let is_safety = self.focus_config().is_safety_source(topic);
        if self.focus_state().should_downgrade_toast(is_safety) {
            self.record_focus_soft_toast(text, accent);
            return WallToastOutcome::CornerDot;
        }
        let ms = u64::from(duration_ms.clamp(500, 15_000));
        self.rules.wall_toast = Some((
            text.to_string(),
            accent,
            now,
            now + Duration::from_millis(ms),
        ));
        self.topic_toast_shown(now, topic);
        WallToastOutcome::Banner
    }

    /// Current wall display state: full banner, calm corner indicator dot, or hidden.
    #[must_use]
    pub fn active_wall_toast_or_dot(&self, now: Instant) -> WallToastDisplay {
        if let Some((text, accent, alpha)) = self.active_wall_toast(now) {
            return WallToastDisplay::Banner {
                text: text.to_string(),
                accent,
                alpha_byte: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                light_byte: (self.toast_light().clamp(0.0, 1.0) * 255.0).round() as u8,
            };
        }
        if let Some(dot) = self.focus_toast_indicator() {
            return WallToastDisplay::CalmDot(dot);
        }
        WallToastDisplay::Hidden
    }

    /// Current companion manners state snapshot (hush timer, policy, hidden, turn queue).
    #[must_use]
    pub fn companion_manners(&self) -> CompanionManners {
        self.ensure_manners_loaded();
        let hidden = self.project.companion.hidden_until_called;
        with_manners(self.session_id, |m| {
            let mut snap = m.clone();
            snap.hidden_until_called |= hidden;
            snap
        })
    }

    /// Sets the companion talk policy (`OnlyWhenAsked`, `NowAndThen`, `NeverSpeaks`).
    pub fn set_companion_talk_policy(&mut self, policy: TalkPolicy) {
        let (now_secs, local_secs) = (self.companion.turn_clock, self.local_secs_since_midnight());
        manners::with_manners_saved(self.session_id, now_secs, local_secs, |m, saved| {
            m.talk_policy = policy;
            saved.set_talk_policy(policy);
        });
        if policy == TalkPolicy::NeverSpeaks {
            self.companion.voice.stop();
        }
        self.remote_dirty = true;
    }

    /// Returns `"Quiet until HH:MM"` while the companion is hushed, or `None`.
    #[must_use]
    pub fn companion_quiet_status(&self) -> Option<String> {
        self.ensure_manners_loaded();
        let now_secs = self.companion.turn_clock;
        with_manners(self.session_id, |m| m.quiet_until_label(now_secs))
    }

    /// Checks [`CompanionManners::can_speak_first`] against Focus, night, show songs, and games.
    #[must_use]
    pub fn companion_can_speak_first(
        &self,
        reason: UnpromptedReason,
        now_secs: f64,
    ) -> SpeakDecision {
        self.ensure_manners_loaded();
        let hidden = self.project.companion.hidden_until_called;
        let ctx = self.companion_speech_context(now_secs);
        with_manners_mut(self.session_id, |m| {
            let prev = m.hidden_until_called;
            m.hidden_until_called |= hidden;
            let decision = m.can_speak_first(reason, ctx);
            m.hidden_until_called = prev;
            decision
        })
    }

    /// Records the owner's wish for a room topic so contrary guest requests become questions.
    pub fn record_owner_companion_wish(&mut self, topic: &str, wish: &str) {
        with_manners_mut(self.session_id, |m| m.record_owner_wish(topic, wish));
    }

    /// Enqueues a multi-person companion turn in arrival order and returns its sequence number.
    pub fn enqueue_companion_turn(
        &mut self,
        speaker_id: &str,
        caller_name: Option<&str>,
        role: SpeakerRole,
        text: &str,
        wish_topic: Option<&str>,
        contrary_to_owner: bool,
        arrived_at_secs: f64,
    ) -> u64 {
        with_manners_mut(self.session_id, |m| {
            m.enqueue_turn(
                speaker_id,
                caller_name.map(str::to_string),
                role,
                text,
                wish_topic.map(str::to_string),
                contrary_to_owner,
                arrived_at_secs,
            )
        })
    }

    /// Pops the next multi-person turn in arrival order.
    pub fn next_companion_turn(&mut self) -> Option<QueuedTurnOutcome> {
        with_manners_mut(self.session_id, CompanionManners::pop_next_turn)
    }

    /// Hushes the companion immediately for `duration_secs` (stops voice mid-sentence and nods).
    pub fn hush_companion(&mut self, duration_secs: f64, source: HushSource) -> bool {
        let now_secs = self.companion.turn_clock;
        let local_secs = self.local_secs_since_midnight();
        self.hush_companion_at(duration_secs, now_secs, local_secs, source)
    }

    /// Hushes the companion at `now_secs` with optional local wall-clock seconds for `"Quiet until HH:MM"`.
    pub fn hush_companion_at(
        &mut self,
        duration_secs: f64,
        now_secs: f64,
        local_secs_since_midnight: Option<u32>,
        source: HushSource,
    ) -> bool {
        self.hush_companion_at_unix(
            duration_secs,
            now_secs,
            local_secs_since_midnight,
            source,
            manners::now_unix_secs(),
        )
    }

    /// Handles typed/spoken hush (`"shh"`, `"quiet"`, `"not now"`), `"go away"`, or call-back phrases.
    pub fn handle_companion_phrase(
        &mut self,
        text: &str,
        source: HushSource,
        now_secs: f64,
    ) -> bool {
        if is_hush_phrase(text) {
            let local_secs = self.local_secs_since_midnight();
            return self.hush_companion_at(DEFAULT_HUSH_SECS, now_secs, local_secs, source);
        }
        if is_go_away_phrase(text) {
            self.companion_go_away();
            return true;
        }
        if is_call_back_phrase(text) {
            self.call_companion_back();
            return true;
        }
        false
    }

    /// Hides the companion via *Go away* until explicitly called back.
    pub fn companion_go_away(&mut self) {
        if !self.project.companion.hidden_until_called {
            self.project.companion.hidden_until_called = true;
            self.dirty = true;
        }
        let (now_secs, local_secs) = (self.companion.turn_clock, self.local_secs_since_midnight());
        manners::with_manners_saved(self.session_id, now_secs, local_secs, |m, saved| {
            m.go_away();
            saved.go_away();
        });
        self.companion.card = None;
        self.silence_companion_now(self.companion.turn_clock);
    }
    /// Explicitly calls a hushed or hidden companion back.
    pub fn call_companion_back(&mut self) {
        if self.project.companion.hidden_until_called {
            self.project.companion.hidden_until_called = false;
            self.dirty = true;
        }
        let (now_secs, local_secs) = (self.companion.turn_clock, self.local_secs_since_midnight());
        manners::with_manners_saved(self.session_id, now_secs, local_secs, |m, saved| {
            m.call_back();
            saved.call_back();
            m.talk_policy = saved.talk_policy;
        });
        self.push_companion_render_state(self.companion.turn_clock);
        self.remote_dirty = true;
    }

    /// Attempts an unprompted speak-first utterance; returns `true` only when policy, Focus,
    /// night, show songs, games, and the hourly quota all permit it.
    pub fn companion_speak_first(
        &mut self,
        reason: UnpromptedReason,
        text: &str,
        now_secs: f64,
    ) -> bool {
        self.ensure_manners_loaded();
        let hidden = self.project.companion.hidden_until_called;
        let ctx = self.companion_speech_context(now_secs);
        let decision = with_manners_mut(self.session_id, |m| {
            let prev = m.hidden_until_called;
            m.hidden_until_called |= hidden;
            let decision = m.try_speak_first(reason, ctx);
            m.hidden_until_called = prev;
            decision
        });
        if decision != SpeakDecision::Speak {
            return false;
        }
        let _ = self.apply_companion_command(lumap_core::companion::CompanionCommand::Say {
            text: text.to_string(),
            mood: None,
            duration: None,
            speak: None,
        });
        true
    }

    pub(super) fn companion_speech_context(&self, now_secs: f64) -> SpeechContext {
        let talk_policy = with_manners(self.session_id, |m| m.talk_policy);
        let game_running = self.builtin_game_active()
            || (self.project.game.enabled
                && self.game_standing().phase == super::game::GamePhase::Live);
        SpeechContext {
            now_secs,
            talk_policy,
            night_active: self.night_status().active,
            focus_muted: self.focus_should_mute_voice(),
            show_song_running: self.jukebox.playing() || self.show_running(),
            game_running,
            blackout: self.project.blackout,
        }
    }

    pub(super) fn local_secs_since_midnight(&self) -> Option<u32> {
        self.scene_hour()
            .map(|h| ((h.rem_euclid(24.0) * 3600.0).round() as u32) % 86_400)
    }
}

pub(super) use manners::{with_manners, with_manners_mut};

/// How many the Automations card's recent list keeps.
const RECENT: usize = 12;

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
