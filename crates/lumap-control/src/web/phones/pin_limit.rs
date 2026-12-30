//! Per-address and shared rate limiting for single-use role PIN redemption.
//!
//! Each source address is locked for [`PIN_LOCKOUT_SECS`] after [`MAX_PIN_FAILURES`] wrong
//! attempts so one phone on the Wi-Fi cannot lock everyone else out. A slower shared rolling
//! window ([`MAX_SHARED_PIN_FAILURES`] failures in [`SHARED_PIN_WINDOW_SECS`]) still slows
//! distributed guessing across many addresses, and active role PINs rotate after
//! [`ROTATE_PIN_FAILURES`] failures from an address.

use super::{
    ct_eq, insert_known_phone, prune_all, random_u32, resolve_phone_name, session_cookie_header,
    KnownPhoneSummary, PhoneStore, RolePin, Write, PHONES_FULL,
};
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;

/// Wrong attempts from one address before that address waits [`PIN_LOCKOUT_SECS`].
pub(super) const MAX_PIN_FAILURES: usize = 5;
/// Wrong attempts from one address before active role PINs rotate to new 6-digit codes.
pub(super) const ROTATE_PIN_FAILURES: usize = 10;
/// Wrong attempts across all addresses within [`SHARED_PIN_WINDOW_SECS`] before a shared lock.
pub(super) const MAX_SHARED_PIN_FAILURES: usize = 30;
/// Rolling window for the shared failure count, in seconds.
pub(super) const SHARED_PIN_WINDOW_SECS: u64 = 60;
/// Lockout duration in seconds for both per-address and shared limits.
pub(super) const PIN_LOCKOUT_SECS: u64 = 30;
/// Idle addresses older than 15 minutes are pruned unless currently locked out.
const ADDR_IDLE_SECS: u64 = 15 * 60;
/// Cap on tracked addresses so spoofed sources cannot grow memory unboundedly.
const MAX_TRACKED_ADDRS: usize = 1024;
/// Cap on queued owner notices if nothing drains them.
const MAX_PIN_NOTICES: usize = 32;

/// Outcome when role-PIN redemption is rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinRedeemError {
    /// Too many wrong attempts; retry after `retry_after_secs` seconds.
    Locked {
        /// Seconds remaining until PIN attempts are accepted again.
        retry_after_secs: u64,
        /// Plain-English message with the countdown.
        message: String,
    },
    /// Wrong, already used, or expired PIN.
    Invalid,
    /// The store already remembers [`super::MAX_KNOWN_PHONES`] phones.
    PhonesFull,
}

impl PinRedeemError {
    /// Plain-English message suitable for the phone screen.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Locked { message, .. } => message.clone(),
            Self::Invalid => "Invalid or expired PIN.".into(),
            Self::PhonesFull => PHONES_FULL.into(),
        }
    }

    /// Legacy `&'static str` error string used by [`PhoneStore::redeem_pin`].
    #[must_use]
    pub const fn as_static_str(&self) -> &'static str {
        match self {
            Self::Locked { .. } => "Too many PIN attempts. Wait before trying again.",
            Self::Invalid => "Invalid or expired PIN.",
            Self::PhonesFull => PHONES_FULL,
        }
    }
}

/// Owner-facing event queued when a role PIN is guessed wrongly or rotated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinNotice {
    /// Wrong attempts tripped a per-address or shared threshold.
    WrongAttempts {
        /// Failure count that tripped the notice.
        count: usize,
    },
    /// An active role PIN rotated to a fresh 6-digit code.
    PinRotated {
        /// Newly assigned 6-digit PIN.
        new_pin: String,
    },
}

impl PinNotice {
    /// Plain-English notice for the owner's Phone remote card.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::WrongAttempts { count } => format!("Someone typed a wrong PIN {count} times."),
            Self::PinRotated { new_pin } => format!("The PIN is now {new_pin}."),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct AddrAttempts {
    failures: usize,
    last_seen: u64,
    blocked_until: u64,
}

#[derive(Debug, Default)]
pub(super) struct PinLimits {
    per_addr: HashMap<Option<IpAddr>, AddrAttempts>,
    shared_failures: VecDeque<u64>,
    shared_blocked_until: u64,
    notices: VecDeque<PinNotice>,
}

impl PinLimits {
    /// Seconds remaining if `addr` or the shared window is currently locked out at `now`.
    pub(super) fn retry_after(&self, addr: Option<IpAddr>, now: u64) -> Option<u64> {
        let shared = (now < self.shared_blocked_until).then_some(self.shared_blocked_until);
        let per = self
            .per_addr
            .get(&addr)
            .filter(|a| now < a.blocked_until)
            .map(|a| a.blocked_until);
        shared.max(per).map(|until| until.saturating_sub(now))
    }

    /// Clears `addr`'s own failure history after a successful redemption.
    pub(super) fn record_success(&mut self, addr: Option<IpAddr>) {
        self.per_addr.remove(&addr);
    }

    /// Accounts for one failed role-PIN attempt from `addr` at `now`, rotating active PINs
    /// when `addr` hits a multiple of [`ROTATE_PIN_FAILURES`].
    pub(super) fn record_failure(&mut self, addr: Option<IpAddr>, now: u64, pins: &mut [RolePin]) {
        self.prune(now);
        self.evict_if_full(addr, now);
        let entry = self.per_addr.entry(addr).or_insert(AddrAttempts {
            failures: 0,
            last_seen: now,
            blocked_until: 0,
        });
        entry.last_seen = now;
        entry.failures += 1;
        let addr_failures = entry.failures;
        if addr_failures.is_multiple_of(MAX_PIN_FAILURES) {
            entry.blocked_until = now.saturating_add(PIN_LOCKOUT_SECS);
            push_notice(
                &mut self.notices,
                PinNotice::WrongAttempts {
                    count: addr_failures,
                },
            );
        }
        if addr_failures.is_multiple_of(ROTATE_PIN_FAILURES) {
            rotate_active_pins(pins, now, &mut self.notices);
        }
        self.shared_failures.push_back(now);
        if self.shared_failures.len() >= MAX_SHARED_PIN_FAILURES {
            self.shared_blocked_until = now.saturating_add(PIN_LOCKOUT_SECS);
            self.shared_failures.clear();
            push_notice(
                &mut self.notices,
                PinNotice::WrongAttempts {
                    count: MAX_SHARED_PIN_FAILURES,
                },
            );
        }
    }

    /// Drains queued owner notices in order.
    pub(super) fn take_notices(&mut self) -> Vec<PinNotice> {
        self.notices.drain(..).collect()
    }

    #[cfg(test)]
    pub(super) fn tracked_addrs_len(&self) -> usize {
        self.per_addr.len()
    }

    fn prune(&mut self, now: u64) {
        while self
            .shared_failures
            .front()
            .is_some_and(|&t| now.saturating_sub(t) >= SHARED_PIN_WINDOW_SECS)
        {
            self.shared_failures.pop_front();
        }
        self.per_addr.retain(|_, a| {
            now.saturating_sub(a.last_seen) < ADDR_IDLE_SECS || now < a.blocked_until
        });
    }

    fn evict_if_full(&mut self, addr: Option<IpAddr>, now: u64) {
        if self.per_addr.len() < MAX_TRACKED_ADDRS || self.per_addr.contains_key(&addr) {
            return;
        }
        if let Some(evict) = self
            .per_addr
            .iter()
            .min_by_key(|(_, a)| (now < a.blocked_until, a.last_seen))
            .map(|(k, _)| *k)
        {
            self.per_addr.remove(&evict);
        }
    }
}

fn push_notice(notices: &mut VecDeque<PinNotice>, notice: PinNotice) {
    if notices.len() >= MAX_PIN_NOTICES {
        notices.pop_front();
    }
    notices.push_back(notice);
}

fn rotate_active_pins(pins: &mut [RolePin], now: u64, notices: &mut VecDeque<PinNotice>) {
    for p in pins.iter_mut() {
        if p.used || now >= p.expires_unix {
            continue;
        }
        let old = p.pin.parse::<u32>().unwrap_or(0);
        let Ok(rand) = random_u32(now) else {
            log::error!("OS random source unavailable; expiring active role PIN");
            p.used = true;
            continue;
        };
        let offset = 1 + (rand % 999_999);
        let next = format!("{:06}", old.wrapping_add(offset) % 1_000_000);
        p.pin.clone_from(&next);
        push_notice(notices, PinNotice::PinRotated { new_pin: next });
    }
}

fn locked_message(retry_after_secs: u64) -> String {
    let unit = if retry_after_secs == 1 {
        "second"
    } else {
        "seconds"
    };
    format!("Too many wrong PINs. Try again in {retry_after_secs} {unit}.")
}

impl PhoneStore {
    /// Redeems a single-use 10-minute role-scoped PIN with per-address rate limiting and a
    /// slower shared rolling window across all addresses.
    pub fn redeem_pin_from(
        &self,
        addr: Option<IpAddr>,
        candidate: &str,
        proposed_name: Option<&str>,
        now: u64,
        secure_cookie: bool,
    ) -> Result<(KnownPhoneSummary, String, String), PinRedeemError> {
        let trimmed = candidate.trim();
        let mut s = self.lock();
        if let Some(secs) = s.pin_limits.retry_after(addr, now) {
            return Err(PinRedeemError::Locked {
                retry_after_secs: secs,
                message: locked_message(secs),
            });
        }
        prune_all(&mut s, now);
        let mut hit = None;
        for (i, p) in s.pins.iter().enumerate() {
            if ct_eq(trimmed.as_bytes(), p.pin.as_bytes()) && !p.used && now < p.expires_unix {
                hit = Some(i);
            }
        }
        let Some(idx) = hit else {
            let inner = &mut *s;
            inner.pin_failures += 1;
            inner.pin_limits.record_failure(addr, now, &mut inner.pins);
            return Err(PinRedeemError::Invalid);
        };
        let (role, name) = (
            s.pins[idx].role,
            resolve_phone_name(&s.phones, proposed_name),
        );
        // A right PIN is used up whether or not there is room, and a refusal for want of room
        // counts toward the lockout like a wrong PIN: a guesser learns nothing it can use.
        s.pins[idx].used = true;
        let Ok((phone, token)) = insert_known_phone(&mut s, name, role, now, false) else {
            let inner = &mut *s;
            inner.pin_failures += 1;
            inner.pin_limits.record_failure(addr, now, &mut inner.pins);
            return Err(PinRedeemError::PhonesFull);
        };
        s.pin_limits.record_success(addr);
        if addr.is_none() {
            s.pin_failures = 0;
        }
        self.save_after(s, Write::Now);
        let cookie = session_cookie_header(&token, secure_cookie);
        Ok((phone, token, cookie))
    }

    /// Drains queued owner notices about wrong role-PIN attempts and rotated PINs.
    #[must_use]
    pub fn take_pin_notices(&self) -> Vec<PinNotice> {
        self.lock().pin_limits.take_notices()
    }
}
