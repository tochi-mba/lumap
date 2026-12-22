//! How often a wrong PIN may be typed, and by whom, so guessing one is slow and nobody can
//! keep somebody else from typing a right one.
//!
//! Two rules, and each wait is only ever for the phone that typed wrong:
//! - Every [`WRONG_BEFORE_WAIT`]th wrong PIN from one place ([`PinFrom`]) makes that place wait,
//!   30 seconds at first and twice as long each time, up to 8 minutes.
//! - When more than [`MAX_WRONG_A_MINUTE`] wrong PINs came in one minute from everybody
//!   together, each further one makes the place it came from wait. It never makes another
//!   place wait: the overall limit slows guessing down and locks nobody out.
//!
//! A phone that proves a link of the house (Full, Show or Room) is counted apart from the
//! guests at its address, so the PIN the owner types under **This phone** gets in whatever the
//! guests do; the Full link is not slowed by the overall limit either.
//!
//! What it costs: an address is all lumap knows of a phone with no such link, so guests behind
//! one router wait together. In a PIN's 10 minutes one address gets 25 guesses of a hundred
//! million, and 254 addresses about 1600 together, 1 in 60 000. Each link of the house they also
//! hold adds as many places again, and with the Full link, which the overall limit does not slow,
//! those are 25 guesses each: about 8000 in all, 1 in 12 000. Waits alone cannot better that
//! without locking others out: the PIN's eight digits do.
//!
//! Past [`MAX_PLACES`] addresses with a wrong PIN in the last quarter of an hour a new address
//! is told to wait, since letting it guess would let addresses without end guess without end.

use super::RemoteRole;
use std::collections::HashMap;
use std::net::IpAddr;

/// Wrong PINs from one place before it waits.
const WRONG_BEFORE_WAIT: usize = 5;
/// The first wait in seconds; each later one is twice the last, at most 16 times this.
const FIRST_WAIT_SECS: u64 = 30;
/// Wrong PINs a minute from everybody together (but the Full link) before each one costs its
/// place a wait. A party's honest typing slips stay far below it.
const MAX_WRONG_A_MINUTE: usize = 30;
/// A place with no wrong PIN for this long is forgotten. It is longer than the longest wait
/// and than a PIN lives.
const FORGET_SECS: u64 = 15 * 60;
/// Most places remembered for each kind of link, so a flood of addresses fills no memory.
const MAX_PLACES: usize = 1024;
/// How far apart two requests' readings of the clock may be. A clock further back than this was
/// set back, and nobody waits for a time that will not come.
const CLOCK_SLACK_SECS: u64 = 5;

/// Where a PIN was typed: the address, and the link of the house the phone proved, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PinFrom {
    address: IpAddr,
    link: Option<RemoteRole>,
}

impl PinFrom {
    /// A phone at `address` whose link or cookie proves `role`. A guest's or player's link is
    /// in everybody's hands at a party, so it counts as no link.
    #[must_use]
    pub fn new(address: IpAddr, role: Option<RemoteRole>) -> Self {
        Self {
            address,
            link: role.filter(|r| !r.ends_at_party()),
        }
    }

    /// The address the PIN came from.
    #[must_use]
    pub const fn address(&self) -> IpAddr {
        self.address
    }
}

/// Why a PIN let nobody in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinRefusal {
    /// No PIN in use is this one: mistyped, used already or too old.
    Wrong,
    /// The PIN was right, but one more phone cannot be remembered ([`super::PHONES_FULL`]).
    PhonesFull,
    /// Too many wrong PINs from this place: this one was not looked at.
    Wait {
        /// Seconds until the next try is looked at.
        secs: u64,
    },
}

/// The answer to a phone that must wait `secs` before it tries another PIN: the words the page
/// shows, and `retry_after` in seconds for a countdown.
pub(in crate::web) fn too_many_wrong_pins(
    secs: u64,
) -> (u16, &'static str, String, Option<String>) {
    let secs = secs.max(1);
    let when = match secs {
        1 => "1 second".to_string(),
        2..=119 => format!("{secs} seconds"),
        _ => format!("{} minutes", secs.div_ceil(60)),
    };
    let body = serde_json::json!({
        "error": format!("Too many wrong PINs. Try again in {when}."),
        "retry_after": secs,
    });
    (429, "application/json", body.to_string(), None)
}

/// The wrong PINs of one place.
#[derive(Debug)]
struct WrongPins {
    count: usize,
    /// How many times this place was made to wait.
    waits: u32,
    /// When the latest wrong PIN came, and how long after it the place waits (0: not at all).
    last: u64,
    wait: u64,
}

impl WrongPins {
    fn remembered(&self, now: u64) -> bool {
        now.saturating_add(CLOCK_SLACK_SECS) >= self.last
            && now.saturating_sub(self.last) < FORGET_SECS
    }

    fn left(&self, now: u64) -> u64 {
        self.last.saturating_add(self.wait).saturating_sub(now)
    }
}

/// Counts wrong PINs. See the top of this file.
#[derive(Debug, Default)]
pub(super) struct PinGuard {
    places: HashMap<PinFrom, WrongPins>,
    minute_began: u64,
    in_minute: usize,
}

impl PinGuard {
    /// Whether a PIN from `from` is looked at now; if not, the seconds until one is.
    pub(super) fn may_try(&mut self, from: PinFrom, now: u64) -> Result<(), u64> {
        self.places.retain(|_, w| w.remembered(now));
        if let Some(w) = self.places.get(&from) {
            return match w.left(now) {
                0 => Ok(()),
                secs => Err(secs),
            };
        }
        let same_kind = self.places.keys().filter(|p| p.link == from.link).count();
        if same_kind >= MAX_PLACES {
            return Err(FIRST_WAIT_SECS);
        }
        Ok(())
    }

    /// Notes a wrong PIN from `from`, which [`Self::may_try`] let through.
    pub(super) fn wrong(&mut self, from: PinFrom, now: u64) {
        let crowded = from.link != Some(RemoteRole::Full) && self.minute_is_full(now);
        let w = self.places.entry(from).or_insert(WrongPins {
            count: 0,
            waits: 0,
            last: now,
            wait: 0,
        });
        w.count += 1;
        w.last = now;
        w.wait = 0;
        if crowded || w.count.is_multiple_of(WRONG_BEFORE_WAIT) {
            w.wait = FIRST_WAIT_SECS << w.waits.min(4);
            w.waits += 1;
        }
    }

    /// Forgets the wrong PINs of `from`, which typed a right one.
    pub(super) fn right(&mut self, from: PinFrom) {
        self.places.remove(&from);
    }

    /// Counts one more wrong PIN in this minute; whether that is more than a minute may have.
    fn minute_is_full(&mut self, now: u64) -> bool {
        if now.abs_diff(self.minute_began) >= 60 {
            (self.minute_began, self.in_minute) = (now, 0);
        }
        self.in_minute = self.in_minute.saturating_add(1);
        self.in_minute > MAX_WRONG_A_MINUTE
    }

    #[cfg(test)]
    pub(super) fn wrong_from(&self, from: PinFrom) -> usize {
        self.places.get(&from).map_or(0, |w| w.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 10_000;

    fn guest(n: u32) -> PinFrom {
        PinFrom::new(IpAddr::V4((0x0A00_0000 + n).into()), None)
    }

    /// Types wrong PINs from `from` at `now` until it is told to wait: how many were looked
    /// at, and the wait.
    fn until_told_to_wait(guard: &mut PinGuard, from: PinFrom, now: u64) -> (usize, u64) {
        for tries in 0..100 {
            if let Err(secs) = guard.may_try(from, now) {
                return (tries, secs);
            }
            guard.wrong(from, now);
        }
        panic!("never told to wait")
    }

    #[test]
    fn each_place_waits_for_its_own_wrong_pins_and_longer_each_time() {
        let mut guard = PinGuard::default();
        let (noisy, other) = (guest(1), guest(2));
        let mut now = NOW;
        for wait in [30, 60, 120, 240, 480, 480] {
            assert_eq!(until_told_to_wait(&mut guard, noisy, now), (5, wait));
            assert_eq!(guard.may_try(other, now), Ok(()));
            assert_eq!(guard.may_try(noisy, now + wait - 1), Err(1));
            now += wait;
        }
        // A right PIN, or a quarter of an hour without a wrong one, starts it again.
        guard.right(noisy);
        assert_eq!(until_told_to_wait(&mut guard, noisy, now), (5, 30));
        now += FORGET_SECS;
        assert_eq!(until_told_to_wait(&mut guard, noisy, now), (5, 30));
    }

    #[test]
    fn many_places_together_are_slowed_and_nobody_else_waits() {
        let mut guard = PinGuard::default();
        for n in 0..40 {
            assert_eq!(guard.may_try(guest(n), NOW), Ok(()));
            guard.wrong(guest(n), NOW);
        }
        assert_eq!(guard.may_try(guest(0), NOW), Ok(()), "one slip, early");
        assert_eq!(guard.may_try(guest(39), NOW), Err(30), "one, in the rush");
        assert_eq!(guard.may_try(guest(40), NOW), Ok(()), "a new phone");
        // The owner's slip in the rush costs nothing.
        let owner = PinFrom::new(guest(39).address(), Some(RemoteRole::Full));
        guard.wrong(owner, NOW);
        assert_eq!(guard.may_try(owner, NOW), Ok(()));
        // The next minute is a new one.
        guard.wrong(guest(41), NOW + 60);
        assert_eq!(guard.may_try(guest(41), NOW + 60), Ok(()));
    }

    #[test]
    fn a_link_of_the_house_is_counted_apart_and_a_guests_link_is_not() {
        let mut guard = PinGuard::default();
        let address = guest(1).address();
        assert_eq!(until_told_to_wait(&mut guard, guest(1), NOW), (5, 30));
        for role in [RemoteRole::Full, RemoteRole::Show, RemoteRole::Room] {
            let from = PinFrom::new(address, Some(role));
            assert_eq!(until_told_to_wait(&mut guard, from, NOW), (5, 30));
        }
        for role in [RemoteRole::Guest, RemoteRole::Game] {
            assert_eq!(PinFrom::new(address, Some(role)), guest(1));
        }
    }

    #[test]
    fn a_flood_of_addresses_fills_no_memory_and_leaves_the_owner_a_way_in() {
        let mut guard = PinGuard::default();
        for n in 0..2 * MAX_PLACES as u32 {
            if guard.may_try(guest(n), NOW).is_ok() {
                guard.wrong(guest(n), NOW);
            }
        }
        assert_eq!(guard.places.len(), MAX_PLACES);
        let owner = PinFrom::new(guest(1).address(), Some(RemoteRole::Full));
        assert_eq!(guard.may_try(owner, NOW), Ok(()));
        assert_eq!(guard.may_try(guest(9_999), NOW), Err(FIRST_WAIT_SECS));
        assert_eq!(guard.may_try(guest(9_999), NOW + FORGET_SECS), Ok(()));
        assert!(guard.places.is_empty());
    }

    #[test]
    fn a_clock_set_back_keeps_nobody_waiting() {
        let mut guard = PinGuard::default();
        assert_eq!(until_told_to_wait(&mut guard, guest(1), NOW), (5, 30));
        assert_eq!(guard.may_try(guest(1), NOW - 1), Err(31), "no way round it");
        assert_eq!(guard.may_try(guest(1), NOW - 3_600), Ok(()));
    }

    #[test]
    fn the_wait_is_said_in_plain_words() {
        for (secs, when) in [
            (0, "1 second"),
            (30, "30 seconds"),
            (120, "2 minutes"),
            (241, "5 minutes"),
        ] {
            let (status, _, body, cookie) = too_many_wrong_pins(secs);
            assert_eq!((status, cookie), (429, None));
            assert!(body.contains(&format!("Try again in {when}.")), "{body}");
        }
    }
}
