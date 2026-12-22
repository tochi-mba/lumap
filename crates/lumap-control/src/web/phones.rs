//! Persistent per-phone identity, role-scoped invitations, 2-digit confirmation approval,
//! single-use 10-minute role PINs, 180-day persistent cookies, and home-screen PNG icons.

#[path = "phones/http.rs"]
pub mod http;
#[path = "phones/icons.rs"]
pub mod icons;
#[path = "phones/invites.rs"]
mod invites;
#[path = "phones/owner.rs"]
mod owner;
#[path = "phones/save.rs"]
mod save;
pub use http::handle_phones_http;
pub use icons::*;
pub use invites::INVITE_ENDED;

use super::auth::{ct_eq, PartyCount};
use super::roles::RemoteRole;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Persistent cookie lifetime: 180 days in seconds (`15_552_000`).
pub const COOKIE_MAX_AGE_SECS: u64 = 180 * 24 * 60 * 60;
/// Default guest key lifetime: 12 hours in seconds (`43_200`).
pub const GUEST_TTL_SECS: u64 = 12 * 60 * 60;
/// Short-lived invitation lifetime: 10 minutes in seconds (`600`).
pub const INVITE_TTL_SECS: u64 = 10 * 60;
/// Single-use role-scoped PIN lifetime: 10 minutes in seconds (`600`).
pub const PIN_TTL_SECS: u64 = 10 * 60;
/// Default session cookie name shared with `auth.rs`.
pub const SESSION_COOKIE_NAME: &str = "lumap_session";

const MAX_PIN_FAILURES: usize = 5;
const PIN_LOCKOUT_SECS: u64 = 30;
const LAST_SEEN_TOUCH_SECS: u64 = 60;

/// Most phones remembered at once. A household has a handful of phones and a party a few
/// dozen guests; 256 is never reached by people, only by one link redeemed over and over.
pub const MAX_KNOWN_PHONES: usize = 256;
/// Most phones waiting for **Allow** at once. The owner reads each two-digit code off the
/// computer; more than a handful at a time is never a real request.
pub const MAX_PENDING_PHONES: usize = 16;
/// How many removed phones' ids are remembered so their event streams end. A stream asks
/// within a second of its phone going, so only the newest few matter; older ones are let go.
const MAX_REVOKED_IDS: usize = 1024;

/// What a phone is told when a guest's or player's link would make the store remember one
/// phone too many.
pub const PHONES_FULL: &str = "This computer already remembers as many phones as it can. \
Ask the owner to say Party's over or remove a phone, then try again.";
/// Most phones one invitation lets in without **Allow** (a Room, Guest or Game link). A party
/// shares one guest link among a few dozen phones; 64 is never reached by people, only by one
/// link redeemed over and over. A PIN is single-use, so it lets in one.
pub const MAX_PHONES_PER_INVITE: usize = 64;
/// What a phone is told when its invitation has let in [`MAX_PHONES_PER_INVITE`] phones.
pub const INVITE_USED_UP: &str =
    "This invitation has let in as many phones as it can. Ask the owner for a new link.";
/// What a phone is told when too many phones are already waiting for **Allow**.
pub const PENDING_FULL: &str =
    "Too many phones are waiting for Allow on the computer. Try again in a few minutes.";

/// How long an invitation link stays open for new phones to redeem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteLifetime {
    /// Expires automatically after 10 minutes.
    TenMinutes,
    /// Stays open until the owner explicitly closes it or stops the remote.
    UntilClosed,
}

impl InviteLifetime {
    /// Plain-English label for desktop UI controls.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TenMinutes => "10 minutes",
            Self::UntilClosed => "Until I close it",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct KnownPhoneRecord {
    #[serde(flatten)]
    summary: KnownPhoneSummary,
    token_hash: String,
}

/// Public summary of a remembered phone (safe for desktop UI and `/api/phones`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownPhoneSummary {
    /// Stable per-phone identifier.
    pub id: String,
    /// Plain-English display name (`"Phone 2"`).
    pub name: String,
    /// Scoped role held by this phone.
    pub role: RemoteRole,
    /// Unix timestamp (seconds) when first seen.
    pub first_seen_unix: u64,
    /// Unix timestamp (seconds) when last seen.
    pub last_seen_unix: u64,
    /// Optional expiry timestamp (seconds); `Some` for 12-hour Guest keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_unix: Option<u64>,
}

/// Pending Full/Show phone waiting for 2-digit **Allow** confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPhoneSummary {
    /// Pending approval request id.
    pub pending_id: String,
    /// Proposed plain name (`"Phone 2"`).
    pub proposed_name: String,
    /// Requested role (`Full` or `Show`).
    pub role: RemoteRole,
    /// Two-digit confirmation code (`"00"`..`"99"`).
    pub code: String,
    /// Unix timestamp (seconds) when requested.
    pub created_unix: u64,
    /// Unix timestamp (seconds) when expired.
    pub expires_unix: u64,
}

/// Active role-scoped invitation generated by the computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedInvite {
    /// Invitation identifier.
    pub id: String,
    /// Random secret code carried in the link.
    pub code: String,
    /// Role granted when redeemed.
    pub role: RemoteRole,
    /// Lifetime policy.
    pub lifetime: InviteLifetime,
    /// Unix timestamp (seconds) when created.
    pub created_unix: u64,
    /// Optional expiry Unix timestamp (seconds).
    pub expires_unix: Option<u64>,
}

/// Single-use 10-minute role-scoped 6-digit pairing PIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolePin {
    /// Pin entry id.
    pub id: String,
    /// 6-digit numeric PIN.
    pub pin: String,
    /// Role granted when redeemed once.
    pub role: RemoteRole,
    /// Unix timestamp (seconds) when issued.
    pub created_unix: u64,
    /// Unix timestamp (seconds) when it expires.
    pub expires_unix: u64,
    /// True once redeemed.
    pub used: bool,
}

/// Outcome of opening an invitation on a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteOutcome {
    /// Room / Guest / Game phones enter immediately with a per-phone token and 180-day cookie.
    Granted {
        /// Created phone summary.
        phone: KnownPhoneSummary,
        /// Per-phone plaintext token.
        token: String,
        /// `Set-Cookie` header value.
        set_cookie: String,
    },
    /// Full / Show phones wait for 2-digit **Allow** before receiving any token.
    PendingApproval {
        /// Pending request summary.
        pending: PendingPhoneSummary,
        /// Secret used solely by this phone to poll `/api/phones/pending`.
        claim_secret: String,
    },
}

/// Outcome of polling `/api/phones/pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingPollOutcome {
    /// Still waiting for **Allow**.
    Waiting {
        /// Pending summary with 2-digit code.
        pending: PendingPhoneSummary,
    },
    /// Owner pressed **Allow**; delivers the phone's token and 180-day cookie once.
    Approved {
        /// Approved phone summary.
        phone: KnownPhoneSummary,
        /// Per-phone plaintext token.
        token: String,
        /// `Set-Cookie` header value.
        set_cookie: String,
    },
    /// Denied, expired, or unknown request.
    DeniedOrExpired,
}

/// When a change reaches `phones.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    /// On the calling thread, before the call returns (a request's thread).
    Now,
    /// On the store's writer thread, the call returning at once (the editor's frame).
    Soon,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct PersistedFile {
    version: u32,
    /// The number after the last one given out, so the id of a phone that was removed is never
    /// another phone's (what a phone was allowed is kept by its id). 0 in older files.
    next_id: u64,
    phones: Vec<KnownPhoneRecord>,
}
#[derive(Debug, Clone)]
struct InviteEntry {
    invite: IssuedInvite,
    closed: bool,
    /// How many phones this invitation has let in without **Allow**.
    let_in: usize,
}
#[derive(Debug, Clone)]
struct PendingEntry {
    summary: PendingPhoneSummary,
    claim_hash: String,
    approved: Option<(KnownPhoneSummary, String)>,
    denied: bool,
}
struct StoreInner {
    phones: Vec<KnownPhoneRecord>,
    invites: Vec<InviteEntry>,
    pending: Vec<PendingEntry>,
    pins: Vec<RolePin>,
    pin_failures: usize,
    pin_blocked_until: u64,
    revoked_ids: HashSet<String>,
    /// [`Self::revoked_ids`] in the order they went, oldest first, to keep them at
    /// [`MAX_REVOKED_IDS`].
    revoked_order: VecDeque<String>,
    next_id: u64,
    /// The number of the last snapshot of the file made ([`save::Snapshot`]).
    save_seq: u64,
    hmac_key: Option<Vec<u8>>,
    path: Option<PathBuf>,
}

/// Thread-safe persistent store for known phones, invitations, pending approvals, and revocations.
pub struct PhoneStore {
    inner: Mutex<StoreInner>,
    revoked_cv: Condvar,
    party: PartyCount,
    saver: save::Saver,
}
impl Default for PhoneStore {
    fn default() -> Self {
        Self::new_in_memory()
    }
}

impl PhoneStore {
    /// Creates an in-memory phone store (useful for unit tests).
    #[must_use]
    pub fn new_in_memory() -> Self {
        Self::from_parts(PersistedFile::default(), None, None)
    }
    /// Loads `phones.json` from `dir` (alongside `settings.toml`).
    #[must_use]
    pub fn load_from_dir(dir: &Path) -> Self {
        Self::load_from_dir_with_key(dir, None)
    }
    /// Loads `phones.json` from `dir` using an optional HMAC key for token digests.
    #[must_use]
    pub fn load_from_dir_with_key(dir: &Path, hmac_key: Option<Vec<u8>>) -> Self {
        let path = phones_path_in(dir);
        let text = std::fs::read_to_string(&path).ok();
        let file = text.and_then(|r| serde_json::from_str::<PersistedFile>(&r).ok());
        Self::from_parts(file.unwrap_or_default(), Some(path), hmac_key)
    }
    fn from_parts(file: PersistedFile, path: Option<PathBuf>, key: Option<Vec<u8>>) -> Self {
        let PersistedFile {
            phones, next_id, ..
        } = file;
        let max_id = phones
            .iter()
            .filter_map(|p| p.summary.id.strip_prefix("phone-")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let inner = StoreInner {
            phones,
            invites: Vec::new(),
            pending: Vec::new(),
            pins: Vec::new(),
            pin_failures: 0,
            pin_blocked_until: 0,
            revoked_ids: HashSet::new(),
            revoked_order: VecDeque::new(),
            next_id: next_id.max(max_id.saturating_add(1)),
            save_seq: 0,
            hmac_key: key,
            path,
        };
        Self {
            inner: Mutex::new(inner),
            revoked_cv: Condvar::new(),
            party: PartyCount::default(),
            saver: save::Saver::default(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, StoreInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Lets go of the store's lock, then writes the file as it was when `s` was taken: the
    /// write never holds a reader of the store. [`Write::Now`] writes on this thread before
    /// returning; [`Write::Soon`] hands it to the store's writer thread.
    fn save_after(&self, mut s: MutexGuard<'_, StoreInner>, when: Write) {
        let snap = snapshot(&mut s);
        drop(s);
        match when {
            Write::Now => {
                self.saver.save(snap);
            }
            Write::Soon => self.saver.save_soon(snap),
        }
    }
    /// True when `role` requires the computer's 2-digit **Allow** confirmation gate.
    #[must_use]
    pub const fn requires_approval(role: RemoteRole) -> bool {
        matches!(role, RemoteRole::Full | RemoteRole::Show)
    }
    /// Creates a role-scoped invitation (`10 minutes` or `Until I close it`).
    pub fn create_invite(&self, role: RemoteRole, life: InviteLifetime, now: u64) -> IssuedInvite {
        let mut s = self.lock();
        let seq = next_seq(&mut s);
        let exp =
            (life == InviteLifetime::TenMinutes).then_some(now.saturating_add(INVITE_TTL_SECS));
        let inv = IssuedInvite {
            id: format!("inv-{seq}"),
            code: fresh_secret(u128::from(seq)),
            role,
            lifetime: life,
            created_unix: now,
            expires_unix: exp,
        };
        s.invites.push(InviteEntry {
            invite: inv.clone(),
            closed: false,
            let_in: 0,
        });
        inv
    }
    /// Closes an active invitation so no additional phones can redeem it.
    pub fn close_invite(&self, invite_id: &str) -> bool {
        let mut s = self.lock();
        let mut closed = false;
        for e in &mut s.invites {
            if e.invite.id == invite_id && !e.closed {
                (e.closed, closed) = (true, true);
            }
        }
        closed
    }
    /// Lists currently open, unexpired invitations.
    #[must_use]
    pub fn active_invites(&self, now: u64) -> Vec<IssuedInvite> {
        self.lock()
            .invites
            .iter()
            .filter(|e| invite_open(e, now))
            .map(|e| e.invite.clone())
            .collect()
    }
    /// Redeems an invitation (`Room`/`Guest`/`Game` enter at once; `Full`/`Show` wait for **Allow**).
    pub fn redeem_invite(
        &self,
        invite_code: &str,
        proposed_name: Option<&str>,
        now: u64,
        secure_cookie: bool,
    ) -> Result<InviteOutcome, &'static str> {
        let code = invite_code.trim();
        if code.is_empty() {
            return Err("Missing invitation code.");
        }
        let mut s = self.lock();
        prune_all(&mut s, now);
        let at = s
            .invites
            .iter()
            .position(|e| invite_open(e, now) && ct_eq(code.as_bytes(), e.invite.code.as_bytes()))
            .ok_or(INVITE_ENDED)?;
        let role = s.invites[at].invite.role;
        let name = resolve_phone_name(&s.phones, proposed_name);
        if Self::requires_approval(role) {
            if s.pending.len() >= MAX_PENDING_PHONES {
                return Err(PENDING_FULL);
            }
            let seq = next_seq(&mut s);
            let claim_secret = fresh_secret(u128::from(seq) ^ 0xA55A);
            let claim_hash = hash_token(&claim_secret, s.hmac_key.as_deref());
            let pending = PendingPhoneSummary {
                pending_id: format!("pend-{seq}"),
                proposed_name: name,
                role,
                code: format!("{:02}", random_u32(seq) % 100),
                created_unix: now,
                expires_unix: now.saturating_add(INVITE_TTL_SECS),
            };
            s.pending.push(PendingEntry {
                summary: pending.clone(),
                claim_hash,
                approved: None,
                denied: false,
            });
            return Ok(InviteOutcome::PendingApproval {
                pending,
                claim_secret,
            });
        }
        if s.invites[at].let_in >= MAX_PHONES_PER_INVITE {
            return Err(INVITE_USED_UP);
        }
        let (phone, token) = insert_known_phone(&mut s, name, role, now, false)?;
        s.invites[at].let_in += 1;
        self.save_after(s, Write::Now);
        let set_cookie = session_cookie_header(&token, secure_cookie);
        Ok(InviteOutcome::Granted {
            phone,
            token,
            set_cookie,
        })
    }
    /// Owner presses **Allow** on the computer for a pending 2-digit Full/Show phone request;
    /// the file is written when this returns.
    pub fn approve_pending(
        &self,
        pending_id: &str,
        now: u64,
    ) -> Result<KnownPhoneSummary, &'static str> {
        self.approve(pending_id, now, Write::Now)
    }
    fn approve(
        &self,
        pending_id: &str,
        now: u64,
        when: Write,
    ) -> Result<KnownPhoneSummary, &'static str> {
        let mut s = self.lock();
        prune_all(&mut s, now);
        let i = s
            .pending
            .iter()
            .position(|p| p.summary.pending_id == pending_id)
            .ok_or("Pending phone request expired or was not found.")?;
        if s.pending[i].denied {
            return Err("Pending phone request was denied.");
        }
        if let Some((ref existing, _)) = s.pending[i].approved {
            return Ok(existing.clone());
        }
        let (name, role) = (
            s.pending[i].summary.proposed_name.clone(),
            s.pending[i].summary.role,
        );
        let (phone, token) = insert_known_phone(&mut s, name, role, now, true)?;
        s.pending[i].approved = Some((phone.clone(), token));
        self.save_after(s, when);
        self.revoked_cv.notify_all();
        Ok(phone)
    }
    /// Owner denies a pending Full/Show phone request.
    pub fn deny_pending(&self, pending_id: &str) -> bool {
        let mut s = self.lock();
        let Some(e) = s
            .pending
            .iter_mut()
            .find(|p| p.summary.pending_id == pending_id)
        else {
            return false;
        };
        (e.denied, e.approved) = (true, None);
        true
    }
    /// Phone polls whether its pending 2-digit request has been allowed by the computer.
    pub fn poll_pending(
        &self,
        pending_id: &str,
        claim_secret: &str,
        now: u64,
        secure_cookie: bool,
    ) -> PendingPollOutcome {
        let mut s = self.lock();
        prune_all(&mut s, now);
        let hash = hash_token(claim_secret.trim(), s.hmac_key.as_deref());
        let pos = s.pending.iter().position(|p| {
            p.summary.pending_id == pending_id && ct_eq(hash.as_bytes(), p.claim_hash.as_bytes())
        });
        let Some(pos) = pos else {
            return PendingPollOutcome::DeniedOrExpired;
        };
        if s.pending[pos].denied || now >= s.pending[pos].summary.expires_unix {
            s.pending.remove(pos);
            return PendingPollOutcome::DeniedOrExpired;
        }
        if let Some((phone, token)) = s.pending[pos].approved.clone() {
            s.pending.remove(pos);
            let set_cookie = session_cookie_header(&token, secure_cookie);
            return PendingPollOutcome::Approved {
                phone,
                token,
                set_cookie,
            };
        }
        PendingPollOutcome::Waiting {
            pending: s.pending[pos].summary.clone(),
        }
    }
    /// Issues a single-use 10-minute 6-digit PIN scoped to `role`.
    pub fn issue_role_pin(&self, role: RemoteRole, now: u64) -> RolePin {
        let mut s = self.lock();
        let seq = next_seq(&mut s);
        let rec = RolePin {
            id: format!("pin-{seq}"),
            pin: format!("{:06}", random_u32(seq.wrapping_mul(31)) % 1_000_000),
            role,
            created_unix: now,
            expires_unix: now.saturating_add(PIN_TTL_SECS),
            used: false,
        };
        s.pins.push(rec.clone());
        rec
    }
    /// Redeems a single-use 10-minute role-scoped PIN and issues a per-phone token.
    pub fn redeem_pin(
        &self,
        candidate: &str,
        proposed_name: Option<&str>,
        now: u64,
        secure_cookie: bool,
    ) -> Result<(KnownPhoneSummary, String, String), &'static str> {
        let trimmed = candidate.trim();
        let mut s = self.lock();
        if now < s.pin_blocked_until {
            return Err("Too many PIN attempts. Wait before trying again.");
        }
        prune_all(&mut s, now);
        let mut hit = None;
        for (i, p) in s.pins.iter().enumerate() {
            if ct_eq(trimmed.as_bytes(), p.pin.as_bytes()) && !p.used && now < p.expires_unix {
                hit = Some(i);
            }
        }
        let Some(idx) = hit else {
            count_pin_failure(&mut s, now);
            return Err("Invalid or expired PIN.");
        };
        let (role, name) = (
            s.pins[idx].role,
            resolve_phone_name(&s.phones, proposed_name),
        );
        // A right PIN is used up whether or not there is room, and a refusal for want of room
        // counts toward the lockout like a wrong PIN: a guesser learns nothing it can use.
        s.pins[idx].used = true;
        let Ok((phone, token)) = insert_known_phone(&mut s, name, role, now, false) else {
            count_pin_failure(&mut s, now);
            return Err(PHONES_FULL);
        };
        (s.pin_failures, s.pin_blocked_until) = (0, 0);
        self.save_after(s, Write::Now);
        let cookie = session_cookie_header(&token, secure_cookie);
        Ok((phone, token, cookie))
    }
    /// Verifies a phone's bearer/cookie token at `now`, touching `last_seen_unix` when stale.
    #[must_use]
    pub fn verify_token(&self, candidate: &str, now: u64) -> Option<KnownPhoneSummary> {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut s = self.lock();
        let mut dirty = prune_phones(&mut s, now);
        let digest = hash_token(trimmed, s.hmac_key.as_deref());
        let mut hit = None;
        for (i, r) in s.phones.iter().enumerate() {
            if ct_eq(digest.as_bytes(), r.token_hash.as_bytes()) {
                hit = Some(i);
            }
        }
        let out = hit.map(|idx| {
            let sum = &mut s.phones[idx].summary;
            if now.saturating_sub(sum.last_seen_unix) >= LAST_SEEN_TOUCH_SECS {
                sum.last_seen_unix = now;
                dirty = true;
            }
            sum.clone()
        });
        if dirty {
            self.save_after(s, Write::Now);
        }
        out
    }
    /// Renames a remembered phone (from the phone itself); the file is written when this
    /// returns.
    pub fn rename_phone(
        &self,
        phone_id: &str,
        new_name: &str,
    ) -> Result<KnownPhoneSummary, &'static str> {
        self.rename(phone_id, new_name, Write::Now)
    }
    fn rename(
        &self,
        phone_id: &str,
        new_name: &str,
        when: Write,
    ) -> Result<KnownPhoneSummary, &'static str> {
        let clean = sanitize_phone_name(new_name).ok_or("Enter a phone name.")?;
        let mut s = self.lock();
        let rec = s
            .phones
            .iter_mut()
            .find(|p| p.summary.id == phone_id)
            .ok_or("Phone not found.")?;
        rec.summary.name = clean;
        let out = rec.summary.clone();
        self.save_after(s, when);
        Ok(out)
    }
    fn revoke_where(
        &self,
        pred: impl Fn(&KnownPhoneRecord) -> bool,
        close_guest: bool,
        when: Write,
    ) -> Vec<String> {
        let mut s = self.lock();
        let mut revoked = Vec::new();
        s.phones.retain(|p| {
            if pred(p) {
                revoked.push(p.summary.id.clone());
                false
            } else {
                true
            }
        });
        if close_guest {
            for i in &mut s.invites {
                if i.invite.role.ends_at_party() {
                    i.closed = true;
                }
            }
            for p in &mut s.pins {
                if p.role.ends_at_party() {
                    p.used = true;
                }
            }
        }
        if !revoked.is_empty() {
            for id in &revoked {
                remember_revoked(&mut s, id);
            }
            // The phone is gone from memory already: its token fails and its stream is woken
            // before the file is written.
            self.revoked_cv.notify_all();
            self.save_after(s, when);
        }
        revoked
    }
    /// Removes a single remembered phone and wakes revocation listeners so its stream drops;
    /// the file is written when this returns.
    pub fn remove_phone(&self, phone_id: &str) -> Option<String> {
        self.remove(phone_id, Write::Now)
    }
    fn remove(&self, phone_id: &str, when: Write) -> Option<String> {
        self.revoke_where(|p| p.summary.id == phone_id, false, when)
            .into_iter()
            .next()
    }
    /// **Party's over**: revokes every remembered Guest and Game phone, closes open Guest and
    /// Game invites and PINs, and counts one more party, which makes the Guest and Game links'
    /// tokens new (the QR codes' links), so a phone that came in by one is let in no more and
    /// its event stream ends. The file is written when this returns.
    pub fn party_over(&self, _now: u64) -> Vec<String> {
        self.end_party(Write::Now)
    }
    fn end_party(&self, when: Write) -> Vec<String> {
        let revoked = self.revoke_where(|p| p.summary.role.ends_at_party(), true, when);
        self.party.bump();
        self.revoked_cv.notify_all();
        revoked
    }
    /// The count of **Party's over** that a [`super::RemoteAuth`] follows
    /// ([`super::RemoteAuth::following`]).
    #[must_use]
    pub fn party_count(&self) -> PartyCount {
        self.party.clone()
    }
    /// How many times **Party's over** has been said to this store.
    #[must_use]
    pub fn parties(&self) -> u64 {
        self.party.get()
    }
    /// True if `phone_id` has been removed, swept by **Party's over**, or is otherwise no
    /// longer remembered (its key ran out, or it went so long ago its id was let go).
    #[must_use]
    pub fn is_revoked(&self, phone_id: &str) -> bool {
        let s = self.lock();
        s.revoked_ids.contains(phone_id) || !s.phones.iter().any(|p| p.summary.id == phone_id)
    }
    /// Blocks up to `timeout` waiting for `phone_id` to be revoked; returns `true` when revoked.
    #[must_use]
    pub fn wait_for_revocation(&self, phone_id: &str, timeout: Duration) -> bool {
        let mut s = self.lock();
        if s.revoked_ids.contains(phone_id) || timeout.is_zero() {
            return s.revoked_ids.contains(phone_id);
        }
        let end = Instant::now() + timeout;
        while !s.revoked_ids.contains(phone_id) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            s = match self.revoked_cv.wait_timeout(s, left) {
                Ok((g, _)) => g,
                Err(p) => p.into_inner().0,
            };
        }
        s.revoked_ids.contains(phone_id)
    }
    /// Lists all active (non-expired) remembered phones.
    #[must_use]
    pub fn list_phones(&self, now: u64) -> Vec<KnownPhoneSummary> {
        let mut s = self.lock();
        let out = s
            .phones
            .iter()
            .filter(|p| alive(p, now))
            .map(|p| p.summary.clone())
            .collect();
        if prune_phones(&mut s, now) {
            self.save_after(s, Write::Now);
        }
        out
    }
    /// The remembered phones and the phones waiting for **Allow**, as [`Self::list_phones`] and
    /// [`Self::list_pending`] give them, under one lock and with nothing written: what the
    /// editor's frame shows, so it never waits on the file or takes the lock twice.
    #[must_use]
    pub fn view(&self, now: u64) -> (Vec<KnownPhoneSummary>, Vec<PendingPhoneSummary>) {
        let s = self.lock();
        let phones = s
            .phones
            .iter()
            .filter(|p| alive(p, now))
            .map(|p| p.summary.clone())
            .collect();
        let pending = s
            .pending
            .iter()
            .filter(|p| !p.denied && p.approved.is_none() && now < p.summary.expires_unix)
            .map(|p| p.summary.clone())
            .collect();
        (phones, pending)
    }
    /// Lists all pending 2-digit Full/Show approval requests waiting for **Allow**.
    #[must_use]
    pub fn list_pending(&self, now: u64) -> Vec<PendingPhoneSummary> {
        let mut s = self.lock();
        prune_all(&mut s, now);
        s.pending
            .iter()
            .filter(|p| !p.denied && p.approved.is_none())
            .map(|p| p.summary.clone())
            .collect()
    }
}

/// Path to `phones.json` inside `config_dir` (alongside `settings.toml`).
#[must_use]
pub fn phones_path_in(config_dir: &Path) -> PathBuf {
    config_dir.join("phones.json")
}
/// Builds a `Set-Cookie` header value with `Max-Age` persistence (`180` days by default).
/// `SameSite=Lax` for the reason given at [`super::RemoteAuth::session_cookie_for`].
#[must_use]
pub fn persistent_cookie_header(name: &str, token: &str, max_age: u64, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{name}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{sec}")
}
/// Builds the 180-day `lumap_session` cookie header for `token`.
#[must_use]
pub fn session_cookie_header(token: &str, secure: bool) -> String {
    persistent_cookie_header(SESSION_COOKIE_NAME, token, COOKIE_MAX_AGE_SECS, secure)
}
/// Builds a cookie-clearing `Set-Cookie` header (`Max-Age=0`) for revoked/removed phones.
#[must_use]
pub fn clear_session_cookie_header(secure: bool) -> String {
    persistent_cookie_header(SESSION_COOKIE_NAME, "", 0, secure)
}
/// Computes lowercase hex SHA-256 or HMAC-SHA256 digest of `token`.
#[must_use]
pub fn hash_token(token: &str, hmac_key: Option<&[u8]>) -> String {
    let d = hmac_key.map_or_else(
        || sha256(token.trim().as_bytes()),
        |k| hmac_sha256(k, token.trim().as_bytes()),
    );
    hex_lower(&d)
}
/// Normalizes a user-supplied phone nickname, returning `None` when empty.
#[must_use]
pub fn sanitize_phone_name(raw: &str) -> Option<String> {
    let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = joined.chars().take(48).collect();
    (!clean.trim().is_empty()).then(|| clean.trim().to_string())
}
fn invite_open(e: &InviteEntry, now: u64) -> bool {
    !e.closed && e.invite.expires_unix.is_none_or(|x| now < x)
}
fn next_seq(s: &mut StoreInner) -> u64 {
    let n = s.next_id;
    s.next_id += 1;
    n
}
fn count_pin_failure(s: &mut StoreInner, now: u64) {
    s.pin_failures += 1;
    if s.pin_failures.is_multiple_of(MAX_PIN_FAILURES) {
        s.pin_blocked_until = now.saturating_add(PIN_LOCKOUT_SECS);
    }
}
/// How readily a remembered phone gives its place to one the owner allowed: guests and
/// players first, then Room, then Show, and a Full phone only when every place is Full.
fn give_way_rank(role: RemoteRole) -> u8 {
    match role {
        RemoteRole::Room => 1,
        RemoteRole::Show => 2,
        RemoteRole::Full => 3,
        _ => 0,
    }
}
/// Makes room for one more phone. Under [`MAX_KNOWN_PHONES`] there is room. At it, a phone that
/// came in by a link or PIN with no **Allow** is refused, whatever its role; one the owner
/// allowed at the computer always gets in, in the place of the quietest phone of the lowest
/// [`give_way_rank`] (never itself: it is not in the list yet).
fn make_room(s: &mut StoreInner, owner_allowed: bool) -> Result<(), &'static str> {
    if s.phones.len() < MAX_KNOWN_PHONES {
        return Ok(());
    }
    if !owner_allowed {
        return Err(PHONES_FULL);
    }
    let quietest = s
        .phones
        .iter()
        .enumerate()
        .min_by_key(|(_, p)| (give_way_rank(p.summary.role), p.summary.last_seen_unix))
        .map(|(i, _)| i)
        .ok_or(PHONES_FULL)?;
    let gone = s.phones.remove(quietest);
    remember_revoked(s, &gone.summary.id);
    Ok(())
}
fn remember_revoked(s: &mut StoreInner, id: &str) {
    if s.revoked_ids.insert(id.to_string()) {
        s.revoked_order.push_back(id.to_string());
    }
    while s.revoked_order.len() > MAX_REVOKED_IDS {
        if let Some(old) = s.revoked_order.pop_front() {
            s.revoked_ids.remove(&old);
        }
    }
}
fn insert_known_phone(
    s: &mut StoreInner,
    name: String,
    role: RemoteRole,
    now: u64,
    owner_allowed: bool,
) -> Result<(KnownPhoneSummary, String), &'static str> {
    make_room(s, owner_allowed)?;
    let seq = next_seq(s);
    let token = fresh_secret(u128::from(seq) ^ 0x5EED);
    let exp = (role == RemoteRole::Guest).then_some(now.saturating_add(GUEST_TTL_SECS));
    let summary = KnownPhoneSummary {
        id: format!("phone-{seq}"),
        name,
        role,
        first_seen_unix: now,
        last_seen_unix: now,
        expires_unix: exp,
    };
    let token_hash = hash_token(&token, s.hmac_key.as_deref());
    s.phones.push(KnownPhoneRecord {
        summary: summary.clone(),
        token_hash,
    });
    Ok((summary, token))
}
fn alive(p: &KnownPhoneRecord, now: u64) -> bool {
    p.summary.expires_unix.is_none_or(|exp| now < exp)
}
fn prune_phones(s: &mut StoreInner, now: u64) -> bool {
    let before = s.phones.len();
    s.phones.retain(|p| alive(p, now));
    s.phones.len() != before
}
fn prune_all(s: &mut StoreInner, now: u64) {
    let _ = prune_phones(s, now);
    s.invites.retain(|e| invite_open(e, now));
    s.pending
        .retain(|p| !p.denied && now < p.summary.expires_unix);
    s.pins.retain(|p| !p.used && now < p.expires_unix);
}
/// The file as the store is now, numbered after every snapshot made before it, or `None` for
/// a store kept in memory only.
fn snapshot(s: &mut StoreInner) -> Option<save::Snapshot> {
    let path = s.path.clone()?;
    let json = serde_json::to_string_pretty(&PersistedFile {
        version: 1,
        next_id: s.next_id,
        phones: s.phones.clone(),
    })
    .ok()?;
    s.save_seq += 1;
    Some(save::Snapshot {
        seq: s.save_seq,
        path,
        json,
    })
}
fn resolve_phone_name(existing: &[KnownPhoneRecord], proposed: Option<&str>) -> String {
    if let Some(clean) = proposed.and_then(sanitize_phone_name) {
        return clean;
    }
    (1usize..=existing.len().saturating_add(1))
        .map(|n| format!("Phone {n}"))
        .find(|c| {
            !existing
                .iter()
                .any(|p| p.summary.name.eq_ignore_ascii_case(c))
        })
        .unwrap_or_else(|| "Phone 1".into())
}
fn random_u32(salt: u64) -> u32 {
    let mut b = [0u8; 4];
    if getrandom::fill(&mut b).is_err() {
        b = (salt as u32).wrapping_mul(0x9E37_79B9).to_le_bytes();
    }
    u32::from_le_bytes(b)
}
fn fresh_secret(salt: u128) -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos())
            .wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for (i, slot) in b.iter_mut().enumerate() {
            *slot = ((ns >> ((i % 16) * 8)) ^ (i as u128 * 37)) as u8;
        }
    }
    hex_lower(&b)
}
fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 15)] as char);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "phones/owner_tests.rs"]
mod owner_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "phones/tests.rs"]
mod tests;
