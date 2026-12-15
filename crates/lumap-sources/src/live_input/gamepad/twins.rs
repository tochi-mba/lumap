//! One controller that Windows shows twice, told by what is pressed on it.
//!
//! `DS4Windows` turns a Sony pad into an `XInput` pad. With its UDP server on, it also says the
//! pad's address, and [`super::devices`] joins the two. With the server off there is an `XInput`
//! pad with no address and a Sony pad with one, and they are the same controller. Nothing says
//! so except the hands on it: every button that goes down on one goes down on the other at the
//! same moment. [`Twins`] watches each such pair, and joins them once they have agreed on
//! three different things and never disagreed for longer than a moment. Two people's
//! controllers disagree the first time either presses anything.

use super::GamepadState;
use std::time::{Duration, Instant};

/// How many different things both must show at the same time to be the same controller.
const AGREE: usize = 3;
/// How long one may show something the other does not yet (they are read separately).
const LAG: Duration = Duration::from_millis(250);
/// How far a stick must be pushed to count as being used.
const PUSHED: f32 = 0.35;
/// How far apart two readings of the same stick can be (a profile's dead zone and curve).
const SAME_STICK: f32 = 0.3;

/// What hands are doing to a pad, in what both readings have (`XInput` has no PS button and no
/// touchpad).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    buttons: u16,
    sticks: [f32; 4],
}

impl Look {
    fn of(s: &GamepadState) -> Self {
        Self {
            buttons: s.buttons.0,
            sticks: [s.left_x, s.left_y, s.right_x, s.right_y],
        }
    }

    fn at_rest(&self) -> bool {
        self.buttons == 0 && self.sticks.iter().all(|v| v.abs() < PUSHED)
    }

    fn same(&self, other: &Self) -> bool {
        self.buttons == other.buttons
            && self
                .sticks
                .iter()
                .zip(&other.sticks)
                .all(|(a, b)| (a - b).abs() <= SAME_STICK)
    }
}

/// An `XInput` slot and a Sony pad that might be the same controller.
#[derive(Debug, Clone)]
struct Pair {
    slot: u8,
    mac: [u8; 6],
    agreed: Vec<Look>,
    apart_since: Option<Instant>,
    different: bool,
}

/// Every pair being watched.
#[derive(Debug, Clone, Default)]
pub struct Twins {
    pairs: Vec<Pair>,
}

impl Twins {
    /// Takes this moment's `XInput` pads with no known address and Sony pads nobody else
    /// claims. Returns a slot that has just turned out to be a Sony pad, and its address.
    pub fn watch(
        &mut self,
        slots: &[(u8, GamepadState)],
        sony: &[([u8; 6], GamepadState)],
        now: Instant,
    ) -> Option<(u8, [u8; 6])> {
        // A pad that went takes its verdict with it.
        self.pairs.retain(|p| {
            slots.iter().any(|(k, _)| *k == p.slot) && sony.iter().any(|(m, _)| *m == p.mac)
        });
        let mut found = None;
        for (slot, x) in slots {
            for (mac, s) in sony {
                let known = self
                    .pairs
                    .iter()
                    .position(|p| p.slot == *slot && p.mac == *mac);
                let at = known.unwrap_or_else(|| {
                    self.pairs.push(Pair {
                        slot: *slot,
                        mac: *mac,
                        agreed: Vec::new(),
                        apart_since: None,
                        different: false,
                    });
                    self.pairs.len() - 1
                });
                let pair = &mut self.pairs[at];
                let (a, b) = (Look::of(x), Look::of(s));
                if !a.same(&b) {
                    let since = *pair.apart_since.get_or_insert(now);
                    pair.different |= now.saturating_duration_since(since) > LAG;
                    continue;
                }
                pair.apart_since = None;
                if !pair.different && !a.at_rest() && !pair.agreed.iter().any(|l| l.same(&a)) {
                    pair.agreed.push(a);
                    if pair.agreed.len() >= AGREE {
                        found = found.or(Some((*slot, *mac)));
                    }
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::GamepadButtons;
    use super::*;

    const MAC: [u8; 6] = [0xAA, 1, 2, 3, 4, 5];
    const OTHER: [u8; 6] = [0xBB, 1, 2, 3, 4, 5];

    fn pressing(buttons: u16, left_x: f32) -> GamepadState {
        GamepadState {
            connected: true,
            buttons: GamepadButtons(buttons),
            left_x,
            ..GamepadState::default()
        }
    }

    const PLAYED: [(u16, f32); 4] = [
        (GamepadButtons::SOUTH, 0.0),
        (0, 0.9),
        (GamepadButtons::EAST, 0.0),
        (GamepadButtons::DPAD_UP, 0.0),
    ];

    #[test]
    fn a_pad_shown_twice_is_known_by_what_is_pressed_on_it() {
        let mut twins = Twins::default();
        let start = Instant::now();
        let mut found = None;
        for (i, (buttons, x)) in PLAYED.into_iter().enumerate() {
            let at = start + Duration::from_millis(500) * u32::try_from(i).unwrap_or(0);
            let (rest, held) = (pressing(0, 0.0), pressing(buttons, x));
            // The Sony pad is read a moment sooner; its stick reads a little further.
            let ahead = pressing(buttons, x * 1.1);
            for (on_slot, on_sony, after) in
                [(rest, ahead, 0), (held, ahead, 60), (rest, rest, 400)]
            {
                let seen = twins.watch(
                    &[(0, on_slot)],
                    &[(MAC, on_sony), (OTHER, rest)],
                    at + Duration::from_millis(after),
                );
                found = found.or(seen);
            }
        }
        assert_eq!(found, Some((0, MAC)));
    }

    #[test]
    fn two_people_pressing_the_same_button_stay_two_controllers() {
        let mut twins = Twins::default();
        let start = Instant::now();
        // The first press on one alone settles it, however much they agree afterwards.
        for ms in [0, 200, 400] {
            let at = start + Duration::from_millis(ms);
            let one = pressing(GamepadButtons::SOUTH, 0.0);
            let seen = twins.watch(&[(1, one)], &[(MAC, pressing(0, 0.0))], at);
            assert_eq!(seen, None);
        }
        for (i, (buttons, x)) in PLAYED.into_iter().cycle().take(40).enumerate() {
            let at = start + Duration::from_secs(1 + u64::try_from(i).unwrap_or(0));
            let both = pressing(buttons, x);
            assert_eq!(twins.watch(&[(1, both)], &[(MAC, both)], at), None);
        }
        // Switched off and on again, it is looked at afresh.
        assert_eq!(twins.watch(&[], &[(MAC, pressing(0, 0.0))], start), None);
        assert!(twins.pairs.is_empty());
    }

    #[test]
    fn pads_lying_still_say_nothing() {
        let mut twins = Twins::default();
        let start = Instant::now();
        for s in 0..100 {
            let still = pressing(0, 0.02);
            let at = start + Duration::from_secs(s);
            assert_eq!(twins.watch(&[(0, still)], &[(MAC, still)], at), None);
        }
        assert!(twins.pairs[0].agreed.is_empty());
    }
}
