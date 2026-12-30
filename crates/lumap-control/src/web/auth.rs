//! Per-session cryptographic authentication, 6-digit PIN pairing, and HTTP cookie sessions
//! for the Phone Remote and MCP HTTP endpoints.
//!
//! One token gives everything (the default link, and what the PIN pairs to). Each scoped
//! [`RemoteRole`] has a token of its own, so a link handed to a guest proves only that role:
//! the server reads the role from the token, never from what the page says it is.
//!
//! Each MCP profile ([`McpProfile`]) has a key of its own too, and that key opens the MCP
//! endpoint and nothing else: what an outside AI may do is read from the key it presents.

use super::roles::RemoteRole;
use crate::mcp_tools::McpProfile;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const TOKEN_BYTES: usize = 16;
const PAIR_WINDOW: Duration = Duration::from_secs(30);
const MAX_PAIR_FAILURES: usize = 5;
const SESSION_COOKIE: &str = "lumap_session";
const SEAT_COOKIE: &str = "lumap_seat";
/// Most guests' seat codes kept. One is made for each phone that joins a game without one;
/// a party never brings 4096 phones, only a flood of joins does. At the cap the oldest code
/// goes (its phone, long gone, gets a new one if it comes back), never the owner's.
const MAX_SEAT_CODES: usize = 4096;
/// Most seat codes kept for the owner's own link: one per browser the owner plays from.
const MAX_OWNER_SEAT_CODES: usize = 64;

/// How many times the owner has said **Party's over**. The [`super::phones::PhoneStore`] counts
/// it; the [`RemoteAuth`] that follows the same count makes the tokens of the links handed out
/// at a party ([`RemoteRole::ends_at_party`]) new, so a phone holding an old one is let in no
/// more, and an event stream opened with one ends.
#[derive(Debug, Clone, Default)]
pub struct PartyCount(Arc<AtomicU64>);

impl PartyCount {
    /// One more **Party's over**.
    pub fn bump(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    /// How many there have been.
    #[must_use]
    pub fn get(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Keys persisted on this computer so remote links, notify hooks, and MCP configs survive restarts.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PersistedRemoteKeys {
    /// Full remote token.
    pub full: String,
    /// Show operator token.
    pub show: String,
    /// Room remote token.
    pub room: String,
    /// Guest remote token.
    pub guest: String,
    /// Game pad token.
    pub game: String,
    /// Notify-only token (`POST /api/notify` only).
    pub notify: String,
    /// Companion MCP key.
    pub mcp_companion: String,
    /// Show MCP key.
    pub mcp_show: String,
    /// Studio MCP key.
    pub mcp_studio: String,
}

impl std::fmt::Debug for PersistedRemoteKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PersistedRemoteKeys")
            .field("has_full", &!self.full.is_empty())
            .field("has_notify", &!self.notify.is_empty())
            .finish_non_exhaustive()
    }
}

/// Session credentials held by a running [`super::RemoteServer`].
pub struct RemoteAuth {
    role_tokens: Mutex<RoleTokens>,
    mcp_tokens: Mutex<[(McpProfile, String); 3]>,
    party: PartyCount,
    pairing: Mutex<Pairing>,
    seat_codes: Mutex<SeatCodes>,
}

/// The seat codes handed out, each with when it was last issued or presented: the guests' and
/// the owner's link's apart, so a guests' flood never pushes out the owner's. At a kind's cap
/// the code used longest ago goes, so a seated player, whose phone presents its code many
/// times a second, keeps it however many new phones join.
///
/// Presenting a code is one hash lookup and one stamp under the lock, O(1); only issuing a new
/// code at the cap looks through that kind's codes (O(n), n at most 4096) for the oldest. The
/// map's hash is keyed at random per map, so how long a lookup takes says nothing about how
/// close a guessed code is.
#[derive(Default)]
struct SeatCodes {
    guests: HashMap<String, u64>,
    owners: HashMap<String, u64>,
    clock: u64,
}

impl SeatCodes {
    fn contains(&self, code: &str) -> bool {
        self.guests.contains_key(code) || self.owners.contains_key(code)
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// Keeps `code`, letting go of the least recently used of its kind past that kind's cap.
    fn keep(&mut self, code: String, owner: bool) {
        let now = self.tick();
        let (map, cap) = if owner {
            (&mut self.owners, MAX_OWNER_SEAT_CODES)
        } else {
            (&mut self.guests, MAX_SEAT_CODES)
        };
        map.insert(code, now);
        while map.len() > cap {
            let Some(oldest) = map
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(c, _)| c.clone())
            else {
                break;
            };
            map.remove(&oldest);
        }
    }

    /// Notes that `code` was just presented; whether it is one of ours.
    fn touch(&mut self, code: &str) -> bool {
        let now = self.tick();
        if let Some(at) = self.guests.get_mut(code) {
            *at = now;
            return true;
        }
        if let Some(at) = self.owners.get_mut(code) {
            *at = now;
            return true;
        }
        false
    }
}

/// All five role tokens, their rotation generations, and the notify-only token.
struct RoleTokens {
    tokens: [(RemoteRole, String); 5],
    gens: [u64; 5],
    notify_token: String,
    after_party: u64,
}

const fn role_index(role: RemoteRole) -> usize {
    match role {
        RemoteRole::Full => 0,
        RemoteRole::Show => 1,
        RemoteRole::Room => 2,
        RemoteRole::Guest => 3,
        RemoteRole::Game => 4,
    }
}

/// Relative privilege rank of a phone remote role (delegates to [`RemoteRole::rank`]).
#[must_use]
pub const fn role_rank(role: RemoteRole) -> u8 {
    role.rank()
}

struct Pairing {
    pin: String,
    total: usize,
    phones: HashMap<std::net::IpAddr, Attempts>,
}

struct Attempts {
    failures: usize,
    last: Instant,
    blocked_until: Option<Instant>,
}

impl Attempts {
    fn blocked(&self, now: Instant) -> bool {
        self.blocked_until.is_some_and(|until| now < until)
    }
}

#[cfg(test)]
impl Default for RemoteAuth {
    fn default() -> Self {
        Self::new()
    }
}

/// A fresh 128-bit cryptographic token as 32 hex characters, failing cleanly if the OS random
/// source is unavailable (never falls back to the clock or a counter).
pub fn try_fresh_secret() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|e| {
        format!("cannot generate a secret key because the OS random source failed: {e}")
    })?;
    Ok(hex_lower(&bytes))
}

/// A fresh random 128-bit secret as 32 hex characters, for tests.
#[cfg(test)]
#[must_use]
pub fn fresh_secret() -> String {
    try_fresh_secret().unwrap_or_else(|e| panic!("{e}"))
}

fn keep_or_fresh(saved: Option<&str>) -> Result<String, String> {
    match saved.map(str::trim).filter(|s| s.len() >= 16) {
        Some(s) => Ok(s.to_string()),
        None => try_fresh_secret(),
    }
}

impl RemoteAuth {
    /// Generates fresh cryptographic tokens for every role, notify-only, MCP, and a 6-digit PIN.
    pub fn try_new() -> Result<Self, String> {
        Self::try_following(PartyCount::default())
    }

    /// Generates a fresh 128-bit cryptographic bearer token, one more for each scoped role,
    /// and a 6-digit PIN (test convenience wrapper around [`Self::try_new`]).
    #[cfg(test)]
    #[must_use]
    pub fn new() -> Self {
        Self::try_new().unwrap_or_else(|e| panic!("{e}"))
    }

    /// [`Self::try_new`], whose guest and game tokens are made new at each **Party's over** that
    /// `party` counts.
    pub fn try_following(party: PartyCount) -> Result<Self, String> {
        Self::try_following_persisted(party, None)
    }

    /// [`Self::try_following`], reusing any valid saved keys from `persisted` so links and MCP
    /// configurations stay working across restarts.
    pub fn try_following_persisted(
        party: PartyCount,
        persisted: Option<&PersistedRemoteKeys>,
    ) -> Result<Self, String> {
        let p = persisted;
        let role_tokens = [
            (RemoteRole::Full, keep_or_fresh(p.map(|k| k.full.as_str()))?),
            (RemoteRole::Show, keep_or_fresh(p.map(|k| k.show.as_str()))?),
            (RemoteRole::Room, keep_or_fresh(p.map(|k| k.room.as_str()))?),
            (
                RemoteRole::Guest,
                keep_or_fresh(p.map(|k| k.guest.as_str()))?,
            ),
            (RemoteRole::Game, keep_or_fresh(p.map(|k| k.game.as_str()))?),
        ];
        let notify_token = keep_or_fresh(p.map(|k| k.notify.as_str()))?;
        let mcp_tokens = [
            (
                McpProfile::Companion,
                keep_or_fresh(p.map(|k| k.mcp_companion.as_str()))?,
            ),
            (
                McpProfile::Show,
                keep_or_fresh(p.map(|k| k.mcp_show.as_str()))?,
            ),
            (
                McpProfile::Studio,
                keep_or_fresh(p.map(|k| k.mcp_studio.as_str()))?,
            ),
        ];
        let mut pin_bytes = [0u8; 4];
        getrandom::fill(&mut pin_bytes).map_err(|e| {
            format!("cannot generate a pairing PIN because the OS random source failed: {e}")
        })?;
        let pin = format!("{:06}", u32::from_le_bytes(pin_bytes) % 1_000_000);
        let after_party = party.get();
        Ok(Self {
            role_tokens: Mutex::new(RoleTokens {
                tokens: role_tokens,
                gens: [0; 5],
                notify_token,
                after_party,
            }),
            mcp_tokens: Mutex::new(mcp_tokens),
            party,
            pairing: Mutex::new(Pairing {
                pin,
                total: 0,
                phones: HashMap::new(),
            }),
            seat_codes: Mutex::new(SeatCodes::default()),
        })
    }

    /// Test convenience wrapper around [`Self::try_following`].
    #[cfg(test)]
    #[must_use]
    pub fn following(party: PartyCount) -> Self {
        Self::try_following(party).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The 32-character hex bearer/QR token for full control right now.
    #[must_use]
    pub fn token(&self) -> String {
        self.token_for(RemoteRole::Full)
    }

    /// The notify-only token accepted exclusively by `POST /api/notify`.
    #[must_use]
    pub fn notify_token(&self) -> String {
        self.role_tokens().notify_token.clone()
    }

    /// True if `headers` presents the notify-only token via `Authorization: Bearer` or `X-Notify-Token`.
    #[must_use]
    pub fn matches_notify_header(&self, headers: &[(String, String)]) -> bool {
        let expected = self.role_tokens().notify_token.clone();
        let expected_bytes = expected.as_bytes();
        let mut matched = false;
        for (name, val) in headers {
            if name.eq_ignore_ascii_case("X-Notify-Token") {
                matched |= ct_eq(val.trim().as_bytes(), expected_bytes);
            } else if name.eq_ignore_ascii_case("Authorization") {
                let t = val.trim();
                if t.len() > 7 && t[..7].eq_ignore_ascii_case("bearer ") {
                    matched |= ct_eq(t[7..].trim().as_bytes(), expected_bytes);
                }
            }
        }
        matched
    }

    /// Snapshot of all current keys for persisting in `this-computer.toml`.
    #[must_use]
    pub fn persisted_keys(&self) -> PersistedRemoteKeys {
        let held = self.role_tokens();
        PersistedRemoteKeys {
            full: held.tokens[role_index(RemoteRole::Full)].1.clone(),
            show: held.tokens[role_index(RemoteRole::Show)].1.clone(),
            room: held.tokens[role_index(RemoteRole::Room)].1.clone(),
            guest: held.tokens[role_index(RemoteRole::Guest)].1.clone(),
            game: held.tokens[role_index(RemoteRole::Game)].1.clone(),
            notify: held.notify_token.clone(),
            mcp_companion: self.mcp_token(McpProfile::Companion),
            mcp_show: self.mcp_token(McpProfile::Show),
            mcp_studio: self.mcp_token(McpProfile::Studio),
        }
    }

    /// Current rotation generation for `role` (bumped when that role's link is ended).
    #[must_use]
    pub fn role_generation(&self, role: RemoteRole) -> u64 {
        self.role_tokens().gens[role_index(role)]
    }

    /// Rotates `role`'s link token immediately, invalidating all old links and streams for `role`.
    pub fn try_rotate_role(&self, role: RemoteRole) -> Result<String, String> {
        let fresh = try_fresh_secret()?;
        let mut held = self.role_tokens();
        let idx = role_index(role);
        held.tokens[idx].1.clone_from(&fresh);
        held.gens[idx] = held.gens[idx].wrapping_add(1);
        Ok(fresh)
    }

    /// The scoped tokens, the party ones made new first if there has been a **Party's over**
    /// since they were made.
    fn role_tokens(&self) -> MutexGuard<'_, RoleTokens> {
        let mut held = self
            .role_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let parties = self.party.get();
        if held.after_party != parties {
            let mut bump = [false; 5];
            let mut all_ok = true;
            for (i, (role, token)) in held.tokens.iter_mut().enumerate() {
                if role.ends_at_party() {
                    match try_fresh_secret() {
                        Ok(fresh) => {
                            *token = fresh;
                            bump[i] = true;
                        }
                        Err(e) => {
                            log::warn!("could not rotate {} link after party: {e}", role.label());
                            all_ok = false;
                        }
                    }
                }
            }
            for (i, did_bump) in bump.into_iter().enumerate() {
                if did_bump {
                    held.gens[i] = held.gens[i].wrapping_add(1);
                }
            }
            if all_ok {
                held.after_party = parties;
            }
        }
        held
    }

    /// The token a link for `role` carries now.
    #[must_use]
    pub fn token_for(&self, role: RemoteRole) -> String {
        self.role_tokens().tokens[role_index(role)].1.clone()
    }

    /// The role `candidate` proves, if it is one of this session's tokens. Every token is
    /// compared, in constant time each, so the answer's timing says nothing about which.
    #[must_use]
    pub fn role_of_token(&self, candidate: &str) -> Option<RemoteRole> {
        let candidate = candidate.trim().as_bytes();
        let mut found = None;
        for (role, token) in &self.role_tokens().tokens {
            if ct_eq(candidate, token.as_bytes()) {
                found = Some(*role);
            }
        }
        found
    }

    /// The key an outside AI is given for `profile`. It opens the MCP endpoint with that
    /// profile's tools at most, and no other route.
    #[must_use]
    pub fn mcp_token(&self, profile: McpProfile) -> String {
        self.mcp_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(p, _)| *p == profile)
            .map_or_else(String::new, |(_, t)| t.clone())
    }

    /// Rotates `profile`'s MCP key immediately so any assistant using the previous key is
    /// refused on its next request. Returns the fresh key for future set-ups.
    pub fn try_rotate_mcp(&self, profile: McpProfile) -> Result<String, String> {
        let fresh = try_fresh_secret()?;
        let mut held = self
            .mcp_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, token)) = held.iter_mut().find(|(p, _)| *p == profile) {
            token.clone_from(&fresh);
        }
        Ok(fresh)
    }

    /// The MCP profile `candidate` is the key of, if any. Every key is compared, in constant
    /// time each. A phone-remote token, the full one included, is the key of no profile.
    #[must_use]
    pub fn mcp_profile_of_token(&self, candidate: &str) -> Option<McpProfile> {
        let candidate = candidate.trim().as_bytes();
        let held = self
            .mcp_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut found = None;
        for (profile, token) in held.iter() {
            if ct_eq(candidate, token.as_bytes()) {
                found = Some(*profile);
            }
        }
        found
    }

    /// The 6-digit numeric pairing PIN displayed in the desktop UI.
    #[must_use]
    pub fn pin(&self) -> String {
        self.pairing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pin
            .clone()
    }

    /// `Set-Cookie` header value pinning an `HttpOnly; SameSite=Lax` session cookie.
    #[must_use]
    pub fn set_session_cookie_header(&self) -> String {
        self.session_cookie_for(RemoteRole::Full)
    }

    /// `Set-Cookie` header value for a session that holds `role` and no more.
    ///
    /// `Lax`, not `Strict`: when a phone follows a lumap link from another site, `Strict` hides
    /// the cookie it already has, so a guest link there would replace the owner's. `Lax` shows
    /// it on a followed link only, which is a GET and changes nothing; another site's POST,
    /// frame or script still goes without it, and `post_allowed` refuses its origin.
    #[must_use]
    pub fn session_cookie_for(&self, role: RemoteRole) -> String {
        self.session_cookie_for_tls(role, false)
    }

    /// `Set-Cookie` header value for a session holding `role`, adding `; Secure` over TLS.
    #[must_use]
    pub fn session_cookie_for_tls(&self, role: RemoteRole, secure: bool) -> String {
        let sec = if secure { "; Secure" } else { "" };
        format!(
            "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax{sec}",
            self.token_for(role)
        )
    }

    /// True if `candidate` matches the full session token using constant-time comparison.
    #[must_use]
    pub fn verify_token(&self, candidate: &str) -> bool {
        let full = self.token();
        ct_eq(candidate.trim().as_bytes(), full.as_bytes())
    }

    /// Check and account for a PIN atomically across all request workers.
    pub(super) fn pair_pin(
        &self,
        phone: std::net::IpAddr,
        candidate: &str,
        now: Instant,
    ) -> Result<bool, ()> {
        let mut state = self.pairing.lock().map_err(|_| ())?;
        state.phones.retain(|_, a| {
            now.saturating_duration_since(a.last) < Duration::from_mins(15) || a.blocked(now)
        });
        if state.phones.get(&phone).is_some_and(|a| a.blocked(now)) {
            return Err(());
        }
        if ct_eq(candidate.trim().as_bytes(), state.pin.as_bytes()) {
            state.phones.remove(&phone);
            return Ok(true);
        }
        if state.phones.len() >= 1024 && !state.phones.contains_key(&phone) {
            if let Some(evict) = state
                .phones
                .iter()
                .min_by_key(|(_, a)| (a.blocked(now), a.last))
                .map(|(ip, _)| *ip)
            {
                state.phones.remove(&evict);
            }
        }
        let attempts = state.phones.entry(phone).or_insert(Attempts {
            failures: 0,
            last: now,
            blocked_until: None,
        });
        attempts.last = now;
        attempts.failures += 1;
        if attempts.failures.is_multiple_of(MAX_PAIR_FAILURES) {
            let strikes = attempts.failures / MAX_PAIR_FAILURES;
            attempts.blocked_until = Some(now + PAIR_WINDOW * (1 << (strikes - 1).min(4)));
        }
        state.total += 1;
        if state.total >= 10 {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).map_err(|_| ())?;
            let offset = 1 + u32::from_le_bytes(bytes) % 999_999;
            let old = state.pin.parse::<u32>().map_err(|_| ())?;
            state.pin = format!("{:06}", (old + offset) % 1_000_000);
            state.total = 0;
        }
        Ok(false)
    }

    /// The role a URL's `?token=` proves (used on `GET /` to set that role's cookie).
    #[must_use]
    pub fn query_role(&self, url: &str) -> Option<RemoteRole> {
        query_token(url).and_then(|t| self.role_of_token(t))
    }

    /// True when the URL includes the full `?token=`.
    #[must_use]
    pub fn matches_query_token(&self, url: &str) -> bool {
        query_token(url).is_some_and(|t| self.verify_token(t))
    }

    /// `Set-Cookie` header value pinning a per-phone `HttpOnly; SameSite=Strict` seat cookie.
    #[must_use]
    pub fn seat_cookie_header(code: &str) -> String {
        format!("{SEAT_COOKIE}={code}; Path=/; HttpOnly; SameSite=Strict")
    }

    /// Issues a fresh random per-phone seat code kept in memory until lumap exits, returning
    /// `(seat_code, set_cookie_header)`.
    #[must_use]
    pub fn issue_seat_code(&self) -> (String, String) {
        self.issue_seat_code_for(false)
    }

    /// [`Self::issue_seat_code`], kept with the owner's link's codes when `owner`: those are
    /// never let go to make room for a guest's.
    #[must_use]
    pub fn issue_seat_code_for(&self, owner: bool) -> (String, String) {
        let code = if let Ok(mut guard) = self.seat_codes.lock() {
            let mut candidate = match try_fresh_secret() {
                Ok(c) => c,
                Err(e) => {
                    log::error!("{e}");
                    return (String::new(), String::new());
                }
            };
            while guard.contains(&candidate) {
                match try_fresh_secret() {
                    Ok(c) => candidate = c,
                    Err(e) => {
                        log::error!("{e}");
                        return (String::new(), String::new());
                    }
                }
            }
            guard.keep(candidate.clone(), owner);
            candidate
        } else {
            match try_fresh_secret() {
                Ok(c) => c,
                Err(e) => {
                    log::error!("{e}");
                    return (String::new(), String::new());
                }
            }
        };
        let header = Self::seat_cookie_header(&code);
        (code, header)
    }

    /// True when `candidate` is an active in-memory seat code issued by this session.
    #[must_use]
    pub fn is_valid_seat_code(&self, candidate: &str) -> bool {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Ok(mut guard) = self.seat_codes.lock() else {
            return false;
        };
        guard.touch(trimmed)
    }

    /// Extracts and validates the per-phone `lumap_seat` `HttpOnly` cookie from `headers`.
    #[must_use]
    pub fn seat_code_from_headers(&self, headers: &[(String, String)]) -> Option<String> {
        for (k, v) in headers {
            if !k.eq_ignore_ascii_case("Cookie") {
                continue;
            }
            for part in v.split(';') {
                let Some((name, value)) = part.trim().split_once('=') else {
                    continue;
                };
                if name.trim() == SEAT_COOKIE {
                    let trimmed = value.trim();
                    if self.is_valid_seat_code(trimmed) {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
        None
    }

    /// Returns the request's existing valid seat code (`None` cookie header) or issues a new
    /// random seat code with its `Set-Cookie` header for `POST /api/game/join`.
    #[must_use]
    pub fn get_or_issue_seat_code(&self, headers: &[(String, String)]) -> (String, Option<String>) {
        self.get_or_issue_seat_code_for(headers, false)
    }

    /// [`Self::get_or_issue_seat_code`] for a request sent with the owner's link when `owner`.
    #[must_use]
    pub fn get_or_issue_seat_code_for(
        &self,
        headers: &[(String, String)],
        owner: bool,
    ) -> (String, Option<String>) {
        if let Some(existing) = self.seat_code_from_headers(headers) {
            return (existing, None);
        }
        let (code, header) = self.issue_seat_code_for(owner);
        (code, (!header.is_empty()).then_some(header))
    }
}

/// Extracts `?token=<value>` from a request URL path+query string.
#[must_use]
pub fn query_token(url: &str) -> Option<&str> {
    query_value(url, "token")
}

/// Extracts `?<key>=<value>` from a request URL path+query string (the first, non-empty one).
#[must_use]
pub fn query_value<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let (_, q) = url.split_once('?')?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

/// Constant-time equality check on byte slices.
#[must_use]
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    lumap_core::crypto::constant_time_eq(a, b)
}

use lumap_core::crypto::hex_lower;

#[cfg(test)]
pub(super) fn handle_pair(
    phone: std::net::IpAddr,
    auth: &RemoteAuth,
    allowed: bool,
    body: &str,
) -> (u16, &'static str, String, Option<String>) {
    handle_pair_tls(phone, auth, allowed, body, false)
}

pub(super) fn handle_pair_tls(
    phone: std::net::IpAddr,
    auth: &RemoteAuth,
    allowed: bool,
    body: &str,
    secure_cookie: bool,
) -> (u16, &'static str, String, Option<String>) {
    if !allowed {
        return (403, "text/plain", "forbidden".into(), None);
    }
    let now = Instant::now();
    let Ok(parsed) = serde_json::from_str::<super::PairBody>(body) else {
        return (
            400,
            "application/json",
            "{\"error\":\"expected JSON body\"}".into(),
            None,
        );
    };
    // Only a PIN is short enough to guess. A phone that holds a link is not kept out because
    // somebody else is trying PINs.
    let role = match parsed.pin.as_deref() {
        Some(pin) => match auth.pair_pin(phone, pin, now) {
            Ok(true) => Some(RemoteRole::Full),
            Ok(false) => None,
            Err(()) => {
                return (
                    429,
                    "application/json",
                    r#"{"error":"Too many pairing attempts. Wait before trying again."}"#.into(),
                    None,
                )
            }
        },
        None => parsed.token.as_deref().and_then(|t| auth.role_of_token(t)),
    };
    if let Some(role) = role {
        (
            200,
            "application/json",
            format!("{{\"ok\":true,\"role\":\"{}\"}}", role.slug()),
            Some(auth.session_cookie_for_tls(role, secure_cookie)),
        )
    } else {
        (
            401,
            "application/json",
            "{\"error\":\"invalid pin\"}".into(),
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), value.to_string())]
    }

    #[test]
    fn every_role_has_its_own_token() {
        let auth = RemoteAuth::new();
        let mut seen = std::collections::BTreeSet::new();
        for role in RemoteRole::ALL {
            let token = auth.token_for(role);
            assert_eq!(token.len(), 32);
            assert!(seen.insert(token.clone()), "{role:?} shares a token");
            assert_eq!(auth.role_of_token(&token), Some(role));
            assert_eq!(auth.role_of_token(&format!(" {token} ")), Some(role));
            assert!(auth.session_cookie_for(role).contains(&token));
        }
        assert_eq!(auth.token_for(RemoteRole::Full), auth.token());
        assert!(auth.set_session_cookie_header().contains(&auth.token()));
        assert_eq!(auth.role_of_token("nope"), None);
        assert_eq!(auth.role_of_token(""), None);
        // Only the full token is "the" token: a guest's never passes for it.
        assert!(!auth.verify_token(&auth.token_for(RemoteRole::Guest)));
        assert_ne!(fresh_secret(), fresh_secret());
    }

    #[test]
    fn each_mcp_profile_has_a_key_that_is_no_phone_token() {
        let party = PartyCount::default();
        let auth = RemoteAuth::following(party.clone());
        let profiles = [McpProfile::Companion, McpProfile::Show, McpProfile::Studio];
        let mut seen: std::collections::BTreeSet<String> =
            RemoteRole::ALL.iter().map(|&r| auth.token_for(r)).collect();
        for profile in profiles {
            let key = auth.mcp_token(profile);
            assert_eq!(key.len(), 32);
            assert!(seen.insert(key.clone()), "{profile:?} shares a token");
            assert_eq!(auth.mcp_profile_of_token(&key), Some(profile));
            assert_eq!(
                auth.mcp_profile_of_token(&format!(" {key} ")),
                Some(profile)
            );
            assert_eq!(auth.role_of_token(&key), None, "{profile:?} opens a role");
        }
        for role in RemoteRole::ALL {
            assert_eq!(auth.mcp_profile_of_token(&auth.token_for(role)), None);
        }
        assert_eq!(auth.mcp_profile_of_token(""), None);
        // Party's over is for guests: an AI's key stays.
        let studio = auth.mcp_token(McpProfile::Studio);
        party.bump();
        assert_eq!(auth.mcp_profile_of_token(&studio), Some(McpProfile::Studio));
    }

    #[test]
    fn partys_over_makes_the_guest_and_game_tokens_new_and_keeps_the_rest() {
        let party = PartyCount::default();
        let auth = RemoteAuth::following(party.clone());
        let before: Vec<(RemoteRole, String)> = RemoteRole::ALL
            .iter()
            .map(|&role| (role, auth.token_for(role)))
            .collect();
        party.bump();
        for (role, old) in &before {
            let now = auth.token_for(*role);
            assert_eq!(auth.role_of_token(&now), Some(*role));
            if role.ends_at_party() {
                assert_ne!(&now, old, "{role:?} keeps its token");
                assert_eq!(
                    auth.role_of_token(old),
                    None,
                    "{role:?}'s old token still works"
                );
            } else {
                assert_eq!(&now, old, "{role:?} lost its token");
            }
        }
        assert_ne!(
            auth.token_for(RemoteRole::Guest),
            auth.token_for(RemoteRole::Game)
        );
    }

    #[test]
    fn a_link_proves_the_role_of_the_token_it_carries() {
        // The headers a request carries are read by the live resolver,
        // `caller::resolve_caller`, tested in `web/phones_owner_tests.rs`.
        let auth = RemoteAuth::new();
        let guest = auth.token_for(RemoteRole::Guest);
        let full = auth.token().clone();
        assert_eq!(auth.query_role("/api/state"), None);
        assert_eq!(
            auth.query_role(&format!("/?role=show&token={guest}")),
            Some(RemoteRole::Guest),
            "the token decides, not the role the link names"
        );
        assert_eq!(
            auth.query_role(&format!("/?token={full}")),
            Some(RemoteRole::Full)
        );
        assert!(auth.matches_query_token(&format!("/?token={full}")));
        assert!(!auth.matches_query_token(&format!("/?token={guest}")));
    }

    #[test]
    fn query_values_are_read_by_name() {
        assert_eq!(query_value("/?role=guest&token=abc", "role"), Some("guest"));
        assert_eq!(query_value("/?role=guest&token=abc", "token"), Some("abc"));
        assert_eq!(query_token("/?token="), None);
        assert_eq!(query_value("/api/v1/events", "ask_since"), None);
        assert_eq!(query_value("/x?flag&ask_since=7", "ask_since"), Some("7"));
    }

    #[test]
    fn each_joining_phone_gets_its_own_httponly_seat_cookie_even_on_shared_qr_link() {
        let auth = RemoteAuth::new();
        let game_token = auth.token_for(RemoteRole::Game);
        let qr_headers = header("Cookie", &format!("lumap_session={game_token}"));

        // Phone 1 and Phone 2 share the exact same Game QR link, yet receive distinct cookies.
        let (seat_a, cookie_a) = auth.get_or_issue_seat_code(&qr_headers);
        let (seat_b, cookie_b) = auth.get_or_issue_seat_code(&qr_headers);
        assert_ne!(seat_a, seat_b);
        let set_a = cookie_a.unwrap_or_default();
        let set_b = cookie_b.unwrap_or_default();
        assert!(set_a.contains("lumap_seat=") && set_a.contains("HttpOnly"));
        assert!(set_b.contains("lumap_seat=") && set_b.contains("HttpOnly"));

        // Third phone opening a copied link gets a third independent seat cookie.
        let (seat_c, cookie_c) = auth.get_or_issue_seat_code(&qr_headers);
        assert_ne!(seat_c, seat_a);
        assert_ne!(seat_c, seat_b);
        assert!(cookie_c.is_some());

        // Returning with a valid seat cookie preserves the same seat without re-issuing.
        let returning = header(
            "Cookie",
            &format!("lumap_session={game_token}; lumap_seat={seat_a}"),
        );
        let (reused, reissued) = auth.get_or_issue_seat_code(&returning);
        assert_eq!(reused, seat_a);
        assert_eq!(reissued, None);

        // A forged seat cookie is rejected and replaced.
        let forged = header(
            "Cookie",
            &format!("lumap_session={game_token}; lumap_seat=forged123"),
        );
        assert_eq!(auth.seat_code_from_headers(&forged), None);
        let (fresh, fresh_hdr) = auth.get_or_issue_seat_code(&forged);
        assert_ne!(fresh, "forged123");
        assert!(fresh_hdr.is_some());
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn a_seated_players_code_survives_a_flood_of_joins_because_it_keeps_being_presented() {
        let auth = RemoteAuth::new();
        let none: Vec<(String, String)> = Vec::new();
        let (seated, _) = auth.get_or_issue_seat_code_for(&none, false);
        let (left_early, _) = auth.get_or_issue_seat_code_for(&none, false);
        let playing = header("Cookie", &format!("lumap_seat={seated}"));
        // One guest link joins 4096 times with no cookie while the player keeps playing.
        for i in 0..(MAX_SEAT_CODES + 500) {
            let (code, set) = auth.get_or_issue_seat_code_for(&none, false);
            assert!(set.is_some() && code != seated);
            if i % 50 == 0 {
                assert_eq!(
                    auth.get_or_issue_seat_code_for(&playing, false),
                    (seated.clone(), None),
                    "the player's cookie is still read back after {i} joins"
                );
            }
        }
        assert!(auth.is_valid_seat_code(&seated));
        assert!(!auth.is_valid_seat_code(&left_early), "an unused code went");
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn a_flood_of_joins_keeps_the_seat_codes_at_the_cap_and_never_drops_the_owners() {
        let auth = RemoteAuth::new();
        let none: Vec<(String, String)> = Vec::new();
        let (owner, _) = auth.get_or_issue_seat_code_for(&none, true);
        let (first_guest, _) = auth.get_or_issue_seat_code_for(&none, false);
        for _ in 0..(MAX_SEAT_CODES + 10) {
            let _ = auth.get_or_issue_seat_code_for(&none, false);
        }
        let held = auth.seat_codes.lock().unwrap();
        assert_eq!(held.guests.len(), MAX_SEAT_CODES);
        assert_eq!(held.owners.len(), 1);
        drop(held);
        assert!(
            auth.is_valid_seat_code(&owner),
            "the owner keeps their seat code"
        );
        assert!(
            !auth.is_valid_seat_code(&first_guest),
            "the oldest guest's code went"
        );
        // The owner's returning cookie is read back as it was.
        let back = header("Cookie", &format!("lumap_seat={owner}"));
        assert_eq!(auth.get_or_issue_seat_code_for(&back, true), (owner, None));
        // The owner's own codes are kept to a cap of their own.
        for _ in 0..(MAX_OWNER_SEAT_CODES + 3) {
            let _ = auth.issue_seat_code_for(true);
        }
        assert_eq!(
            auth.seat_codes.lock().unwrap().owners.len(),
            MAX_OWNER_SEAT_CODES
        );
    }
}
