//! What hands do in the editor beside pointing: whether they are followed at all, wiping the
//! paint and bringing it back, and where the ring round a hand may show.

use super::Editor;
use crate::room;
use lumap_core::game_port_consent::{
    GamePortConsent, GamePortTarget, SendDecision, SendRequest, ShowOrigin,
};
use lumap_core::geom::Vec2;
use lumap_core::project::{PaintInput, SourceKind};
use std::collections::HashMap;

/// The hands' part of the [`Editor`].
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Hands {
    /// True while the person has switched following hands off. Mirrored to `project.camera.hands_off`
    /// via [`Editor::set_hands_enabled`].
    pub off: bool,
    /// True once the one-time notice that hand signs cannot start recordings has been shown.
    pub record_warned: bool,
    /// True when hands were just turned off this frame (for `live_camera_safety`).
    pub just_turned_off: bool,
    /// True when hands were just turned back on this frame (for `live_camera_safety`).
    pub just_turned_on: bool,
    /// Somebody tries their hands in "Try your hands": they are followed and shown, and nothing
    /// in the show hears of them.
    pub trying: bool,
    /// Where the hand that is tried is on each projector, and whether it pinches: what
    /// [`Editor::hand_cursor`] is for a hand that does something.
    pub tried: HashMap<String, (Vec2, bool)>,
    /// How far a closed fist has come towards wiping the paint, `0..=1`, while it is held.
    pub wiping: Option<f64>,
    /// How far the sign the hand holds has come towards counting, `0..=1`, until it does.
    pub signing: Option<f64>,
    /// In-memory ledger of explicit per-show approvals for sending hands to a game port.
    /// Never serialized into a show file.
    pub game_port_consent: GamePortConsent,
    /// Where the open show came from (`None` fails closed as [`ShowOrigin::External`]).
    pub game_show_origin: Option<ShowOrigin>,
    /// Multi-camera fused tracked people and hands snapshot for this visit.
    pub world: crate::vision_people::PeopleSnapshot,
    /// The last wipe, while it can be undone.
    wiped: Option<Wiped>,
}

/// A wipe that can be undone, and where it stands among the steps of the undo history.
#[derive(Debug, Clone)]
struct Wiped {
    ids: Vec<String>,
    undo_len: usize,
    recorded: u64,
}

/// What Undo calls a wipe.
pub const WIPE: &str = "Wipe the paint";
/// Status line shown when hand signs are turned off.
pub const HANDS_OFF_STATUS: &str =
    "Hands off: hand signs are paused. Zones and Blackout still work.";
/// Note appended when a blackout stays on after hands go off or the camera stops.
pub const BLACKOUT_KEPT_NOTE: &str = " The wall is still dark; press B to light it.";

impl Hands {
    /// Creates [`Hands`] initialized with `off` (from the saved show's `camera.hands_off`).
    pub(super) fn with_off(off: bool) -> Self {
        Self {
            off,
            ..Self::default()
        }
    }
}

impl Editor {
    /// Returns the fused tracked people currently visible to any proven camera.
    #[must_use]
    pub fn people(&self) -> &[crate::vision_people::PersonView] {
        &self.hands.world.people
    }

    /// Returns the fused tracked hands currently visible to any proven camera.
    #[must_use]
    pub fn hands(&self) -> &[crate::vision_people::HandView] {
        &self.hands.world.hands
    }

    /// Returns the full multi-camera people/hands snapshot (including disagreement notice).
    #[must_use]
    pub fn people_snapshot(&self) -> &crate::vision_people::PeopleSnapshot {
        &self.hands.world
    }

    /// Updates the fused multi-camera people/hands snapshot read by companion, dimming, and OSC.
    pub fn set_people_snapshot(&mut self, snapshot: crate::vision_people::PeopleSnapshot) {
        self.hands.world = snapshot;
    }

    /// True while beam dimming must stay held by any `Seen`, `Guessed`, or `Gone` person track.
    #[must_use]
    pub fn keep_dimmed_by_people(&self) -> bool {
        self.hands.world.keep_dimmed()
    }

    /// Formats `/people/...` OSC messages from the latest fused snapshot.
    #[must_use]
    pub fn people_osc_messages(&self) -> Vec<(String, lumap_core::params::ParamValue)> {
        crate::vision_people::people_osc_messages(&self.hands.world)
    }

    /// Returns true when hand signs are enabled (zones keep working either way).
    #[must_use]
    pub fn hands_enabled(&self) -> bool {
        !self.project.camera.hands_off && !self.hands.off
    }

    /// Records whether the open show was created on this computer or received from elsewhere.
    pub fn set_game_show_origin(&mut self, origin: ShowOrigin) {
        self.hands.game_show_origin = Some(origin);
    }

    fn game_show_id(&self) -> String {
        self.path
            .as_ref()
            .map_or_else(|| self.project.name.clone(), |p| p.display().to_string())
    }

    /// Evaluates whether the open show may follow hands and send them to its configured game port.
    ///
    /// External (or unknown-origin) shows ask first even for localhost/loopback ports; shows made
    /// here may send to loopback without a per-show prompt, while still asking for LAN/remote hosts.
    #[must_use]
    pub fn game_port_decision(&self) -> SendDecision {
        let show_id = self.game_show_id();
        let game = &self.project.game;
        let req = SendRequest {
            show_id: &show_id,
            show_name: &self.project.name,
            origin: self.hands.game_show_origin.unwrap_or(ShowOrigin::External),
            game_mode_on: game.enabled,
            send_hands_enabled: game.stream_vision,
            host: &game.osc_host,
            port: game.osc_port,
        };
        self.hands.game_port_consent.check_send(&req)
    }

    /// True only when hands may be followed and sent to the configured game port right now.
    #[must_use]
    pub fn hands_may_follow_for_game(&self) -> bool {
        matches!(self.game_port_decision(), SendDecision::Allow)
    }

    /// Approves sending followed hands for the open show to its current `(osc_host, osc_port)`.
    ///
    /// Returns `false` when the host or port is invalid.
    pub fn approve_game_port(&mut self) -> bool {
        let Some(target) =
            GamePortTarget::new(&self.project.game.osc_host, self.project.game.osc_port)
        else {
            return false;
        };
        let show_id = self.game_show_id();
        self.hands.game_port_consent.approve(&show_id, &target);
        true
    }

    /// Revokes any game-port hand-sending approvals granted to the open show.
    pub fn revoke_game_port(&mut self) {
        let show_id = self.game_show_id();
        self.hands.game_port_consent.revoke_show(&show_id);
    }

    /// Switches hand signs on or off, persisting the choice on `project.camera.hands_off` (and
    /// autosaving immediately when live). Also flags `live_camera_safety` so blackout holders
    /// stay safe and held signs are disarmed on return.
    pub fn set_hands_enabled(&mut self, on: bool, _now_s: f64) -> bool {
        let was_on = self.hands_enabled();
        self.hands.off = !on;
        self.project.camera.hands_off = !on;
        if was_on && !on {
            self.hands.just_turned_off = true;
            self.hands.just_turned_on = false;
            let mut msg = HANDS_OFF_STATUS.to_string();
            if self.project.blackout {
                msg.push_str(BLACKOUT_KEPT_NOTE);
            }
            self.status = msg;
        } else if !was_on && on {
            self.hands.just_turned_on = true;
            self.hands.just_turned_off = false;
            self.status = "Hands on.".into();
        }
        self.dirty = true;
        if self.show_mode {
            self.autosave_now();
        }
        was_on != on
    }

    /// Toggles hand signs on or off.
    pub fn toggle_hands(&mut self, now_s: f64) -> bool {
        let next = !self.hands_enabled();
        self.set_hands_enabled(next, now_s)
    }

    /// Wipes the paint sources `ids`, as one step that [`Editor::undo`] takes back. False when
    /// none of them runs.
    pub fn wipe_paint(&mut self, ids: &[String]) -> bool {
        let painted: Vec<String> = ids
            .iter()
            .filter(|id| room::has_paint(id))
            .cloned()
            .collect();
        let mut any = false;
        for id in ids {
            any |= room::clear_paint(id);
        }
        // Nothing was painted: there is nothing to bring back, and what the wipe before took
        // still can be.
        if any && !painted.is_empty() {
            self.history.commit();
            self.hands.wiped = Some(Wiped {
                ids: painted,
                undo_len: self.history.undo_len(),
                recorded: self.history.recorded(),
            });
            self.status = "The paint is wiped. Undo brings it back.".into();
        }
        any
    }

    /// Wipes everything painted by hand: what a fist held long enough does.
    pub fn wipe_hand_paint(&mut self) -> bool {
        let ids: Vec<String> = self
            .project
            .sources
            .iter()
            .filter(|s| painted_by_hand(&s.kind))
            .map(|s| s.id.clone())
            .collect();
        self.wipe_paint(&ids)
    }

    /// Whether the last wipe can still be undone.
    #[must_use]
    pub fn can_bring_paint_back(&self) -> bool {
        self.hands
            .wiped
            .as_ref()
            .is_some_and(|w| w.ids.iter().any(|id| self.project.source(id).is_some()))
    }

    /// Puts back the paint the last wipe took. False when there is none.
    pub fn bring_paint_back(&mut self) -> bool {
        if !self.can_bring_paint_back() {
            return false;
        }
        for id in self.hands.wiped.take().map(|w| w.ids).unwrap_or_default() {
            room::bring_paint_back(&id);
        }
        self.status = "The paint is back.".into();
        true
    }

    /// Whether the next undo is of a wipe: nothing was changed since, or all of it is undone.
    pub(super) fn wipe_is_newest(&self) -> bool {
        let Some(wiped) = self.hands.wiped.as_ref() else {
            return false;
        };
        let (now, then) = (self.history.undo_len(), wiped.undo_len);
        let nothing_since =
            self.history.recorded() == wiped.recorded || self.history.redo_len() > 0;
        self.can_bring_paint_back() && (now < then || (now == then && nothing_since))
    }

    /// Whether [`Editor::undo`] has something to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.wipe_is_newest() || self.history.can_undo()
    }

    /// The name of the step [`Editor::undo`] undoes, if it has one.
    #[must_use]
    pub fn undo_name(&self) -> Option<&str> {
        if self.wipe_is_newest() {
            Some(WIPE)
        } else {
            self.history.undo_label()
        }
    }

    /// The ring that marks a hand on `projector`: where it is, across and down from 0 to 1, and
    /// whether thumb and finger are together. `None` when none is to be drawn: in a live show
    /// always, unless somebody asked for it there. A game draws its own pointer.
    #[must_use]
    pub fn hand_ring(&self, projector: &str) -> Option<(Vec2, bool)> {
        if self.show_mode && !self.project.camera.hand_ring_live {
            return None;
        }
        let rings = if self.hands.trying {
            &self.hands.tried
        } else {
            &self.hand_cursor
        };
        rings.get(projector).copied()
    }
}

fn painted_by_hand(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Paint {
            input: PaintInput::Hand,
            ..
        }
    )
}

#[cfg(test)]
#[path = "hands_tests.rs"]
mod tests;
