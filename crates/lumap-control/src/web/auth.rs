//! Per-session cryptographic authentication, 8-digit PIN pairing, and HTTP cookie sessions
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

/// Session credentials held by a running [`super::RemoteServer`].
pub struct RemoteAuth {
    token: String,
    role_tokens: Mutex<RoleTokens>,
    mcp_tokens: [(McpProfile, String); 3],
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

/// The scoped roles' tokens, as they were made after the `after_party`th **Party's over**.
struct RoleTokens {
    tokens: [(RemoteRole, String); 4],
    after_party: u64,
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

impl Default for RemoteAuth {
    fn default() -> Self {
        Self::new()
    }
}

/// A fresh 128-bit token as 32 hex characters. `salt` keeps tokens apart if the OS has no
/// randomness to give and the clock has to stand in.
fn fresh_token(salt: u128) -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    if getrandom::fill(&mut bytes).is_err() {
        // Fall back only if the OS RNG fails unexpectedly.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos())
            .wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for (i, slot) in bytes.iter_mut().enumerate() {
            *slot = ((nanos >> ((i % 16) * 8)) ^ (i as u128).wrapping_mul(37)) as u8;
        }
    }
    hex_lower(&bytes)
}

/// A fresh pairing PIN, for the session or for one phone: 8 digits, drawn as a token is from the
/// system's randomness. Fewer were too easy for many addresses guessing together.
pub(super) fn fresh_pin(salt: u128) -> String {
    let drawn = u64::from_str_radix(&fresh_token(salt)[..16], 16).unwrap_or_default();
    format!("{:08}", drawn % 100_000_000)
}

/// A PIN as it is shown, in two groups of four: "1234 5678".
#[must_use]
pub fn pin_in_groups(pin: &str) -> String {
    match (pin.get(..4), pin.get(4..)) {
        (Some(first), Some(second)) => format!("{first} {second}"),
        _ => pin.to_string(),
    }
}

/// A typed or pasted PIN without its spaces, so both groups of [`pin_in_groups`] are taken.
pub(super) fn typed_pin(typed: &str) -> String {
    typed.split_whitespace().collect()
}

/// A fresh random 128-bit secret as 32 hex characters, for a new inbound webhook.
#[must_use]
pub fn fresh_secret() -> String {
    fresh_token(0x686f_6f6b)
}

impl RemoteAuth {
    /// Generates a fresh 128-bit cryptographic bearer token, one more for each scoped role,
    /// and an 8-digit PIN.
    #[must_use]
    pub fn new() -> Self {
        Self::following(PartyCount::default())
    }

    /// [`Self::new`], whose guest and game tokens are made new at each **Party's over** that
    /// `party` counts.
    #[must_use]
    pub fn following(party: PartyCount) -> Self {
        let token = fresh_token(0);
        let role_tokens = [
            (RemoteRole::Show, fresh_token(1)),
            (RemoteRole::Room, fresh_token(2)),
            (RemoteRole::Guest, fresh_token(3)),
            (RemoteRole::Game, fresh_token(4)),
        ];
        let pin = fresh_pin(9);
        let after_party = party.get();
        Self {
            token,
            role_tokens: Mutex::new(RoleTokens {
                tokens: role_tokens,
                after_party,
            }),
            mcp_tokens: [
                (McpProfile::Companion, fresh_token(6)),
                (McpProfile::Show, fresh_token(7)),
                (McpProfile::Studio, fresh_token(8)),
            ],
            party,
            pairing: Mutex::new(Pairing {
                pin,
                total: 0,
                phones: HashMap::new(),
            }),
            seat_codes: Mutex::new(SeatCodes::default()),
        }
    }

    /// The 32-character hex bearer/QR token for this session. It gives everything.
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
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
            for (i, (role, token)) in held.tokens.iter_mut().enumerate() {
                if role.ends_at_party() {
                    *token = fresh_token((u128::from(parties) << 8) | i as u128);
                }
            }
            held.after_party = parties;
        }
        held
    }

    /// The token a link for `role` carries now. The full role's is [`Self::token`]; the guest
    /// and game links' change at each **Party's over**.
    #[must_use]
    pub fn token_for(&self, role: RemoteRole) -> String {
        self.role_tokens()
            .tokens
            .iter()
            .find(|(r, _)| *r == role)
            .map_or_else(|| self.token.clone(), |(_, t)| t.clone())
    }

    /// The role `candidate` proves, if it is one of this session's tokens. Every token is
    /// compared, in constant time each, so the answer's timing says nothing about which.
    #[must_use]
    pub fn role_of_token(&self, candidate: &str) -> Option<RemoteRole> {
        let candidate = candidate.trim().as_bytes();
        let mut found = ct_eq(candidate, self.token.as_bytes()).then_some(RemoteRole::Full);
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
    pub fn mcp_token(&self, profile: McpProfile) -> &str {
        self.mcp_tokens
            .iter()
            .find(|(p, _)| *p == profile)
            .map_or("", |(_, t)| t.as_str())
    }

    /// The MCP profile `candidate` is the key of, if any. Every key is compared, in constant
    /// time each. A phone-remote token, the full one included, is the key of no profile.
    #[must_use]
    pub fn mcp_profile_of_token(&self, candidate: &str) -> Option<McpProfile> {
        let candidate = candidate.trim().as_bytes();
        let mut found = None;
        for (profile, token) in &self.mcp_tokens {
            if ct_eq(candidate, token.as_bytes()) {
                found = Some(*profile);
            }
        }
        found
    }

    /// The 8-digit numeric pairing PIN displayed in the desktop UI.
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
        format!(
            "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax",
            self.token_for(role)
        )
    }

    /// True if `candidate` matches the full session token using constant-time comparison.
    #[must_use]
    pub fn verify_token(&self, candidate: &str) -> bool {
        ct_eq(candidate.trim().as_bytes(), self.token.as_bytes())
    }

    /// Check and account for a PIN atomically across all request workers. The error is how long
    /// this phone waits before its next try is looked at.
    pub(super) fn pair_pin(
        &self,
        phone: std::net::IpAddr,
        candidate: &str,
        now: Instant,
    ) -> Result<bool, Duration> {
        let mut state = self.pairing.lock().map_err(|_| PAIR_WINDOW)?;
        state.phones.retain(|_, a| {
            now.saturating_duration_since(a.last) < Duration::from_mins(15) || a.blocked(now)
        });
        let waits = state.phones.get(&phone).and_then(|a| a.blocked_until);
        if let Some(until) = waits.filter(|until| now < *until) {
            return Err(until.saturating_duration_since(now));
        }
        if ct_eq(typed_pin(candidate).as_bytes(), state.pin.as_bytes()) {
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
            let mut next = fresh_pin(10);
            while next == state.pin {
                next = fresh_pin(11);
            }
            state.pin = next;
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
        let mut salt = 5_u128;
        let code = if let Ok(mut guard) = self.seat_codes.lock() {
            let mut candidate = fresh_token(salt);
            while guard.contains(&candidate) {
                salt = salt.wrapping_add(1);
                candidate = fresh_token(salt);
            }
            guard.keep(candidate.clone(), owner);
            candidate
        } else {
            fresh_token(salt)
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
        (code, Some(header))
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
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

pub(super) fn handle_pair(
    phone: std::net::IpAddr,
    auth: &RemoteAuth,
    allowed: bool,
    body: &str,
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
            Err(left) => {
                let secs = u64::try_from(left.as_millis().div_ceil(1000)).unwrap_or(u64::MAX);
                return super::phones::too_many_wrong_pins(secs);
            }
        },
        None => parsed.token.as_deref().and_then(|t| auth.role_of_token(t)),
    };
    if let Some(role) = role {
        (
            200,
            "application/json",
            format!("{{\"ok\":true,\"role\":\"{}\"}}", role.slug()),
            Some(auth.session_cookie_for(role)),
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
        assert!(auth.set_session_cookie_header().contains(auth.token()));
        assert_eq!(auth.role_of_token("nope"), None);
        assert_eq!(auth.role_of_token(""), None);
        // Only the full token is "the" token: a guest's never passes for it.
        assert!(!auth.verify_token(&auth.token_for(RemoteRole::Guest)));
        assert_ne!(fresh_token(1), fresh_token(1));
    }

    #[test]
    fn each_mcp_profile_has_a_key_that_is_no_phone_token() {
        let party = PartyCount::default();
        let auth = RemoteAuth::following(party.clone());
        let profiles = [McpProfile::Companion, McpProfile::Show, McpProfile::Studio];
        let mut seen: std::collections::BTreeSet<String> =
            RemoteRole::ALL.iter().map(|&r| auth.token_for(r)).collect();
        for profile in profiles {
            let key = auth.mcp_token(profile).to_string();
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
        let studio = auth.mcp_token(McpProfile::Studio).to_string();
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
        // `batch7_routes::resolve_caller`, tested in `web/phones_owner_tests.rs`.
        let auth = RemoteAuth::new();
        let guest = auth.token_for(RemoteRole::Guest);
        let full = auth.token().to_string();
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
