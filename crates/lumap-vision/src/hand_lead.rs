//! Which of the hands in the picture draws and makes signs.
//!
//! It is the one followed longest, as long as it means something: a hand that lies in a lap at
//! the edge of the picture would otherwise keep everybody else from doing anything. So another
//! hand takes over when it is held up open while the first has done nothing for a while. A hand
//! that draws, makes signs or is held up is never taken over from.

use crate::gestures::{AlmostSign, GestureClassifier, GestureReading, HandPose};
use crate::sign_guard::{HeadZone, RejectReason, SignGuard, SignGuardConfig};

/// A hand that has shown nothing for this long, in seconds, gives way to one that does.
pub const GIVES_WAY: f64 = 2.0;

/// Reads the signs of every followed hand and says which hand leads.
#[derive(Debug, Clone)]
pub struct HandLead {
    /// The number of each hand, and its signs.
    hands: Vec<(u32, GestureClassifier)>,
    lead: GestureClassifier,
    /// Room false-sign guard sitting behind the per-hand classifier.
    guard: SignGuard,
    /// Why the last reading was held back by the room guard, if it was.
    last_reject: RejectReason,
    /// The number of the hand that leads.
    track: Option<u32>,
}

impl Default for HandLead {
    fn default() -> Self {
        Self {
            hands: Vec::new(),
            lead: GestureClassifier::new(),
            guard: SignGuard::new(SignGuardConfig::post_classifier()),
            last_reject: RejectReason::None,
            track: None,
        }
    }
}

impl HandLead {
    /// Nobody leads yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the hands of the picture taken at `t` and puts the one that leads first. Gives its
    /// signs, or, for a moment after it went, what it held.
    pub fn read(&mut self, hands: &mut [HandPose], t: f64) -> Vec<GestureReading> {
        self.read_with_heads(hands, &[], t)
    }

    /// Like [`HandLead::read`], also suppressing signs made inside or just leaving `head_zones`.
    pub fn read_with_heads(
        &mut self,
        hands: &mut [HandPose],
        head_zones: &[HeadZone],
        t: f64,
    ) -> Vec<GestureReading> {
        self.hands
            .retain(|(track, _)| hands.iter().any(|h| h.track == *track));
        let mut told = Vec::with_capacity(hands.len());
        for hand in hands.iter() {
            let known = self
                .hands
                .iter()
                .position(|(track, _)| *track == hand.track);
            let at = known.unwrap_or_else(|| {
                self.hands.push((hand.track, GestureClassifier::new()));
                self.hands.len() - 1
            });
            told.push((hand.track, self.hands[at].1.update(Some(hand), t)));
        }
        let Some(lead) = self.who(hands, t) else {
            self.track = None;
            self.last_reject = RejectReason::None;
            return self.lead.update(None, t);
        };
        self.track = Some(hands[lead].track);
        // The others stay in their order.
        hands[..=lead].rotate_right(1);
        if let Some((_, signs)) = self
            .hands
            .iter()
            .find(|(track, _)| *track == hands[0].track)
        {
            self.lead = signs.clone();
        }
        let readings = told.swap_remove(lead).1;
        if hands[0].carried || !t.is_finite() {
            self.last_reject = RejectReason::None;
            return readings;
        }
        let filtered = self.guard.filter(&hands[0], &readings, t, head_zones);
        self.last_reject = filtered
            .iter()
            .find(|r| r.reason != RejectReason::None)
            .map_or(RejectReason::None, |r| r.reason);
        filtered
            .into_iter()
            .map(|r| GestureReading {
                gesture: r.gesture,
                value: r.value,
            })
            .collect()
    }

    /// Why the room guard held back the most recent reading, if it did.
    #[must_use]
    pub fn last_reject(&self) -> RejectReason {
        self.last_reject
    }

    /// The place in `hands` of the one that leads.
    fn who(&self, hands: &[HandPose], t: f64) -> Option<usize> {
        let since = |hand: &HandPose| {
            let signs = self.hands.iter().find(|(track, _)| *track == hand.track);
            let at = signs.and_then(|(_, signs)| signs.meant_at());
            at.map_or(f64::INFINITY, |at| t - at)
        };
        let now = hands.iter().position(|h| Some(h.track) == self.track);
        let now = now.or_else(|| (!hands.is_empty()).then_some(0))?;
        if since(&hands[now]) < GIVES_WAY {
            return Some(now);
        }
        let other = hands.iter().position(|h| !h.carried && since(h) < 1e-6);
        Some(other.unwrap_or(now))
    }

    /// The shape the leading hand holds without making a sign, and what it lacks.
    #[must_use]
    pub fn almost(&self) -> Option<AlmostSign> {
        self.lead.almost()
    }

    /// Whether the pinch of the leading hand only draws, and is no sign (see
    /// [`GestureClassifier::only_a_pen`]).
    #[must_use]
    pub fn only_a_pen(&self) -> bool {
        self.lead.only_a_pen()
    }
}

#[cfg(test)]
#[path = "hand_lead_tests.rs"]
mod tests;
