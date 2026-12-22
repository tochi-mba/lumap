//! Lock-free, bounded crowd vote and cheer aggregator for non-playing phones.
//!
//! Phones that overflow past player seats or tap **"Watch"** join the Crowd role:
//! - One vote per phone per 10-second voting round (deduplicated via atomic `voted_round`).
//! - At most one cheer per second per phone (enforced via atomic `last_cheer_ms` CAS).
//! - No address keeps others out: when every place is taken, a new phone is given one that nobody
//!   uses or one of an address that holds more than its share ([`CrowdAggregator::admit`]).
//! - 10 Hz summary tick (`poll_10hz`) so 50+ voting phones add `< 1 ms` per editor frame.

use super::roles::RemoteRole;
use super::{ParsedWebRequest, FORBIDDEN};
use lumap_core::arcade::crowd::{Choice, CrowdDecision, CrowdPrompt, CrowdVoteTally};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

/// Maximum tracked crowd phones in the bounded lock-free slot table (power of 2).
pub const MAX_CROWD_SLOTS: usize = 256;

/// Summary polling cadence in milliseconds (10 Hz).
pub const SUMMARY_TICK_MS: u64 = 100;

/// Per-phone cheer cooldown in milliseconds (max 1 cheer/sec).
pub const CHEER_COOLDOWN_MS: u64 = 1000;

/// A place is quiet once its phone has let this many rounds end without voting, counting from the
/// one it last voted in, and has not cheered for [`QUIET_CHEER_MS`]. A phone that comes back
/// after losing a quiet place is given another, so a real voter who skips a few rounds loses
/// nothing; one who fills the crowd must keep voting with every place to keep it full.
const QUIET_ROUNDS: u64 = 3;

/// See [`QUIET_ROUNDS`]: as long as those rounds take, 10 seconds each.
const QUIET_CHEER_MS: u64 = 30_000;

/// Result of submitting a vote for the current round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteResult {
    /// Vote counted for the requested choice.
    Accepted,
    /// This phone already voted in this round.
    AlreadyVoted,
    /// Round id is missing, zero, or no longer the active round.
    StaleRound,
    /// Choice index was not `0` or `1`.
    InvalidChoice,
    /// Bounded crowd slot table is full.
    CapacityFull,
}

/// Result of submitting a cheer pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheerResult {
    /// Cheer counted and queued for the next 10 Hz edge-glow update.
    Accepted,
    /// Phone cheered within the last 1000 ms.
    RateLimited {
        /// Milliseconds remaining until this phone may cheer again.
        retry_after_ms: u64,
    },
    /// Bounded crowd slot table is full.
    CapacityFull,
}

/// 10 Hz summary snapshot produced by [`CrowdAggregator::poll_10hz`] or [`CrowdAggregator::snapshot`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrowdSummary {
    /// Active round id (`0` when no voting prompt is open).
    pub round_id: u64,
    /// Active prompt and choices, if a voting round is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<CrowdPrompt>,
    /// Current round tally (`votes` + cheers collected in this tick).
    pub tally: CrowdVoteTally,
    /// Normalised share (`0.0..=1.0`) for Choice 0 (`0.5` on tie or 0 votes).
    pub share_first: f32,
    /// New cheers drained in this 10 Hz tick.
    pub new_cheers: u32,
    /// Cumulative cheers since the game/aggregator started.
    pub total_cheers: u64,
    /// Number of phones currently marked as watching in the crowd.
    pub crowd_size: usize,
}

/// Wire snapshot of crowd voting and cheering exposed to phones via `RemoteGame` or `GET /api/game/crowd`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteCrowdState {
    /// Active voting round id (`0` when idle).
    pub round_id: u64,
    /// Short heading for the active prompt.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prompt: String,
    /// Two active choices, when a voting round is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<[Choice; 2]>,
    /// Live vote totals `[choice_0, choice_1]`.
    pub votes: [u32; 2],
    /// Live normalised share (`0.0..=1.0`) for Choice 0.
    pub share_first: f32,
    /// Seconds left in the current 10-second round.
    pub seconds_left: f32,
    /// Cumulative cheers for this game.
    pub cheers: u64,
    /// Number of watching Crowd phones.
    pub crowd_count: usize,
    /// True when the calling phone is watching in Crowd mode.
    #[serde(default)]
    pub watching: bool,
}

/// POST body for `/api/game/crowd/vote`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CrowdVoteBody {
    /// Active round identifier from the phone's `crowd` state.
    pub round_id: u64,
    /// Chosen option index (`0` or `1`).
    pub choice: usize,
}

/// POST body for `/api/game/crowd/cheer`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CrowdCheerBody {
    /// Optional client pulse hint (ignored by rate limit).
    pub intensity: Option<f32>,
}

/// POST body for `/api/game/crowd/watch`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CrowdWatchBody {
    /// True to switch into Crowd Watch mode; false to return to player join flow.
    pub watch: bool,
    /// The number a phone that leaves the game gives its leaving, one more than its last input:
    /// input numbered before it is late and takes no seat back.
    pub seq: Option<u64>,
}

/// Validated route command emitted by `/api/game/crowd/*` handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrowdRouteAction {
    /// Cast a vote from `phone_id` for `choice` (`0` or `1`) in `round_id`.
    Vote {
        /// Opaque phone seat/cookie identifier.
        phone_id: String,
        /// Target round identifier.
        round_id: u64,
        /// Chosen option (`0` or `1`).
        choice: usize,
    },
    /// Send a cheer from `phone_id`.
    Cheer {
        /// Opaque phone seat/cookie identifier.
        phone_id: String,
    },
    /// Toggle Watch mode for `phone_id`.
    Watch {
        /// Opaque phone seat/cookie identifier.
        phone_id: String,
        /// Whether this phone wants Crowd Watch mode.
        watching: bool,
        /// The game seat code of the phone, when it has one: whoever watches gives their seat
        /// (or their place in the line for one) back at once.
        seat_id: Option<String>,
        /// The leaving's place among the phone's numbered input.
        seq: Option<u64>,
    },
    /// One of the others, with the address it came from: the web route wraps every action so
    /// before it is queued, for [`CrowdAggregator::admit`].
    From {
        /// The phone's address. Phones behind one router share it.
        address: IpAddr,
        /// The action.
        action: Box<CrowdRouteAction>,
    },
}

impl CrowdRouteAction {
    /// The phone that asks.
    #[must_use]
    pub fn phone_id(&self) -> &str {
        match self {
            Self::Vote { phone_id, .. }
            | Self::Cheer { phone_id }
            | Self::Watch { phone_id, .. } => phone_id,
            Self::From { action, .. } => action.phone_id(),
        }
    }
}

struct CrowdPhoneSlot {
    key_hash: AtomicU64,
    /// [`address_tag`] of the phone's address, 0 when nobody said it.
    from: AtomicU64,
    voted_round: AtomicU64,
    /// What it voted in `voted_round`, to take the vote back if its place is given away.
    voted_for: AtomicU32,
    last_cheer_ms: AtomicU64,
    watching: AtomicBool,
}

impl Default for CrowdPhoneSlot {
    fn default() -> Self {
        Self {
            key_hash: AtomicU64::new(0),
            from: AtomicU64::new(0),
            voted_round: AtomicU64::new(0),
            voted_for: AtomicU32::new(0),
            last_cheer_ms: AtomicU64::new(0),
            watching: AtomicBool::new(false),
        }
    }
}

/// How readily a place is given to a new phone when every place is taken, the most readily first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PlaceUse {
    /// It never voted or cheered.
    Never,
    /// It did, but not lately ([`QUIET_ROUNDS`]).
    Quiet,
    /// It votes or cheers now.
    Busy,
}

impl CrowdPhoneSlot {
    fn in_use(&self, round: u64, now_ms: u64) -> PlaceUse {
        let voted = self.voted_round.load(Ordering::Acquire);
        let cheered = self.last_cheer_ms.load(Ordering::Acquire);
        if voted == 0 && cheered == 0 {
            PlaceUse::Never
        } else if voted.saturating_add(QUIET_ROUNDS) <= round
            && cheered.saturating_add(QUIET_CHEER_MS) <= now_ms
        {
            PlaceUse::Quiet
        } else {
            PlaceUse::Busy
        }
    }
}

/// Lock-free, bounded crowd vote and cheer aggregator shared between HTTP threads and the editor.
pub struct CrowdAggregator {
    round_id: AtomicU64,
    votes: [AtomicU32; 2],
    pending_cheers: AtomicU32,
    total_cheers: AtomicU64,
    watcher_count: AtomicU32,
    last_tick_ms: AtomicU64,
    prompt: RwLock<Option<CrowdPrompt>>,
    slots: Vec<CrowdPhoneSlot>,
    /// Held while a place changes hands, so two new phones are not given the same one.
    giving: Mutex<()>,
}

impl std::fmt::Debug for CrowdAggregator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrowdAggregator")
            .field("round_id", &self.round_id.load(Ordering::Relaxed))
            .field(
                "votes",
                &[
                    self.votes[0].load(Ordering::Relaxed),
                    self.votes[1].load(Ordering::Relaxed),
                ],
            )
            .field("total_cheers", &self.total_cheers.load(Ordering::Relaxed))
            .field("watcher_count", &self.watcher_count.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl Default for CrowdAggregator {
    fn default() -> Self {
        Self::new()
    }
}

fn fnv1a_nonzero(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
    }
    hash.max(1)
}

/// One less, never below 0.
fn take_one(count: &AtomicU32) {
    let _ = count.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
        Some(n.saturating_sub(1))
    });
}

/// An address as the number a place keeps it by, never 0.
fn address_tag(address: IpAddr) -> u64 {
    fnv1a_nonzero(&address.to_string())
}

impl CrowdAggregator {
    /// Creates an empty, bounded aggregator ready for up to [`MAX_CROWD_SLOTS`] phones.
    #[must_use]
    pub fn new() -> Self {
        let mut slots = Vec::with_capacity(MAX_CROWD_SLOTS);
        slots.resize_with(MAX_CROWD_SLOTS, CrowdPhoneSlot::default);
        Self {
            round_id: AtomicU64::new(0),
            votes: [AtomicU32::new(0), AtomicU32::new(0)],
            pending_cheers: AtomicU32::new(0),
            total_cheers: AtomicU64::new(0),
            watcher_count: AtomicU32::new(0),
            last_tick_ms: AtomicU64::new(0),
            prompt: RwLock::new(None),
            slots,
            giving: Mutex::new(()),
        }
    }

    /// Resets all rounds, counters, and phone slots for a newly started game.
    pub fn reset(&self) {
        self.round_id.store(0, Ordering::Release);
        self.votes[0].store(0, Ordering::Release);
        self.votes[1].store(0, Ordering::Release);
        self.pending_cheers.store(0, Ordering::Release);
        self.total_cheers.store(0, Ordering::Release);
        self.watcher_count.store(0, Ordering::Release);
        self.last_tick_ms.store(0, Ordering::Release);
        if let Ok(mut guard) = self.prompt.write() {
            *guard = None;
        }
        for slot in &self.slots {
            slot.key_hash.store(0, Ordering::Release);
            slot.from.store(0, Ordering::Release);
            slot.voted_round.store(0, Ordering::Release);
            slot.voted_for.store(0, Ordering::Release);
            slot.last_cheer_ms.store(0, Ordering::Release);
            slot.watching.store(false, Ordering::Release);
        }
    }

    /// Opens a fresh 10-second voting round in O(1) without clearing per-phone slots.
    pub fn start_round(&self, round_id: u64, prompt: CrowdPrompt) {
        if let Ok(mut guard) = self.prompt.write() {
            *guard = Some(prompt);
        }
        self.votes[0].store(0, Ordering::Release);
        self.votes[1].store(0, Ordering::Release);
        self.round_id.store(round_id, Ordering::Release);
    }

    /// Updates remaining seconds on the active prompt without resetting votes.
    pub fn set_seconds_left(&self, seconds_left: f32) {
        if let Ok(mut guard) = self.prompt.write() {
            if let Some(prompt) = guard.as_mut() {
                prompt.seconds_left = seconds_left.max(0.0);
            }
        }
    }

    /// Closes voting (e.g. when a game pauses, waits, or ends).
    pub fn clear_round(&self) {
        self.round_id.store(0, Ordering::Release);
        self.votes[0].store(0, Ordering::Release);
        self.votes[1].store(0, Ordering::Release);
        if let Ok(mut guard) = self.prompt.write() {
            *guard = None;
        }
    }

    /// Active round identifier (`0` when no voting round is open).
    #[must_use]
    pub fn active_round_id(&self) -> u64 {
        self.round_id.load(Ordering::Acquire)
    }

    fn slot_for(&self, phone_id: &str) -> Option<&CrowdPhoneSlot> {
        let trimmed = phone_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        let hash = fnv1a_nonzero(trimmed);
        let mask = self.slots.len() - 1;
        let start = (hash as usize) & mask;
        for step in 0..self.slots.len() {
            let slot = &self.slots[(start + step) & mask];
            let current = slot.key_hash.load(Ordering::Acquire);
            if current == hash {
                return Some(slot);
            }
            if current == 0 {
                match slot
                    .key_hash
                    .compare_exchange(0, hash, Ordering::AcqRel, Ordering::Acquire)
                {
                    Ok(_) => return Some(slot),
                    Err(seen) if seen == hash => return Some(slot),
                    Err(_) => {}
                }
            }
        }
        None
    }

    /// Gives `phone_id`, at `address`, a place if it has none, before its vote, cheer or Watch is
    /// recorded. Returns whether it has one.
    ///
    /// While a place is empty anybody gets it, however many phones share the address (a home
    /// router's whole crowd). Once all [`MAX_CROWD_SLOTS`] are taken, a new phone gets the place
    /// of a phone that never voted or cheered, then of one gone quiet, and then only of an
    /// address that would still hold as many as the newcomer's. Within each, the address with
    /// the most places gives one up first. So one phone naming ids without end ends up giving
    /// its own places away, and a phone that votes keeps its place from its own address.
    pub fn admit(&self, phone_id: &str, address: IpAddr) -> bool {
        let from = address_tag(address);
        if let Some(slot) = self.slot_for(phone_id) {
            slot.from.store(from, Ordering::Release);
            return true;
        }
        let trimmed = phone_id.trim();
        if trimmed.is_empty() {
            return false;
        }
        let _giving = self.giving.lock().unwrap_or_else(PoisonError::into_inner);
        let round = self.round_id.load(Ordering::Acquire);
        let now_ms = self.last_tick_ms.load(Ordering::Acquire);
        let mut held: HashMap<u64, usize> = HashMap::new();
        for slot in &self.slots {
            *held.entry(slot.from.load(Ordering::Acquire)).or_default() += 1;
        }
        let holds = |tag: u64| held.get(&tag).copied().unwrap_or(0);
        let mine = holds(from);
        let given = self
            .slots
            .iter()
            .map(|slot| {
                let used = slot.in_use(round, now_ms);
                (slot, used, holds(slot.from.load(Ordering::Acquire)))
            })
            .filter(|(_, used, theirs)| *used != PlaceUse::Busy || *theirs > mine + 1)
            .min_by_key(|(_, used, theirs)| (*used, Reverse(*theirs)));
        let Some((slot, _, _)) = given else {
            return false;
        };
        self.empty(slot, round);
        slot.from.store(from, Ordering::Release);
        // Every place is taken, so a lookup never stops short of this one: it may hold any phone.
        slot.key_hash
            .store(fnv1a_nonzero(trimmed), Ordering::Release);
        true
    }

    /// Forgets what the phone in `slot` did. A vote counts only while its phone has a place, or
    /// phones taking turns in one place could vote without end in one round.
    fn empty(&self, slot: &CrowdPhoneSlot, round: u64) {
        Self::mark_watching(&self.watcher_count, slot, false);
        let voted = slot.voted_round.swap(0, Ordering::AcqRel);
        let choice = slot.voted_for.swap(0, Ordering::AcqRel) as usize;
        if voted != 0 && voted == round {
            if let Some(votes) = self.votes.get(choice) {
                take_one(votes);
            }
        }
        slot.last_cheer_ms.store(0, Ordering::Release);
    }

    /// Records at most one vote per phone for `round_id` on `choice` (`0` or `1`).
    pub fn cast_vote(&self, phone_id: &str, round_id: u64, choice: usize) -> VoteResult {
        if choice >= 2 {
            return VoteResult::InvalidChoice;
        }
        let active = self.round_id.load(Ordering::Acquire);
        if round_id == 0 || active != round_id {
            return VoteResult::StaleRound;
        }
        let Some(slot) = self.slot_for(phone_id) else {
            return VoteResult::CapacityFull;
        };
        loop {
            let prev = slot.voted_round.load(Ordering::Acquire);
            if prev == round_id {
                return VoteResult::AlreadyVoted;
            }
            if slot
                .voted_round
                .compare_exchange(prev, round_id, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                break;
            }
        }
        slot.voted_for.store(choice as u32, Ordering::Release);
        if self.round_id.load(Ordering::Acquire) != round_id {
            return VoteResult::StaleRound;
        }
        self.votes[choice].fetch_add(1, Ordering::Relaxed);
        VoteResult::Accepted
    }

    /// Records a cheer from `phone_id` if at least 1 second has elapsed since its last cheer.
    pub fn send_cheer(&self, phone_id: &str, now_ms: u64) -> CheerResult {
        let Some(slot) = self.slot_for(phone_id) else {
            return CheerResult::CapacityFull;
        };
        let now_nz = now_ms.max(1);
        loop {
            let prev = slot.last_cheer_ms.load(Ordering::Acquire);
            if prev > 0 {
                let allow_at = prev.saturating_add(CHEER_COOLDOWN_MS);
                if now_nz < allow_at {
                    return CheerResult::RateLimited {
                        retry_after_ms: allow_at - now_nz,
                    };
                }
            }
            if slot
                .last_cheer_ms
                .compare_exchange(prev, now_nz, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                break;
            }
        }
        self.pending_cheers.fetch_add(1, Ordering::Relaxed);
        self.total_cheers.fetch_add(1, Ordering::Relaxed);
        CheerResult::Accepted
    }

    /// Marks `phone_id` as watching in Crowd mode (or leaving Watch mode).
    pub fn set_watching(&self, phone_id: &str, watching: bool) -> bool {
        let Some(slot) = self.slot_for(phone_id) else {
            return false;
        };
        Self::mark_watching(&self.watcher_count, slot, watching);
        true
    }

    /// Notes whether the phone in `slot` watches, and keeps `count` in step.
    fn mark_watching(count: &AtomicU32, slot: &CrowdPhoneSlot, watching: bool) {
        let prev = slot.watching.swap(watching, Ordering::AcqRel);
        if prev != watching {
            if watching {
                count.fetch_add(1, Ordering::Relaxed);
            } else {
                take_one(count);
            }
        }
    }

    /// True when `phone_id` is currently marked as watching in Crowd mode.
    #[must_use]
    pub fn is_watching(&self, phone_id: &str) -> bool {
        let trimmed = phone_id.trim();
        if trimmed.is_empty() {
            return false;
        }
        let hash = fnv1a_nonzero(trimmed);
        let mask = self.slots.len() - 1;
        let start = (hash as usize) & mask;
        for step in 0..self.slots.len() {
            let slot = &self.slots[(start + step) & mask];
            let current = slot.key_hash.load(Ordering::Acquire);
            if current == hash {
                return slot.watching.load(Ordering::Acquire);
            }
            if current == 0 {
                return false;
            }
        }
        false
    }

    /// Polls at 10 Hz (`>= 100 ms`), draining pending cheers and returning the latest summary.
    pub fn poll_10hz(&self, now_ms: u64) -> Option<CrowdSummary> {
        let now_nz = now_ms.max(1);
        loop {
            let last = self.last_tick_ms.load(Ordering::Acquire);
            if last > 0 && now_nz < last.saturating_add(SUMMARY_TICK_MS) {
                return None;
            }
            if self
                .last_tick_ms
                .compare_exchange(last, now_nz, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                break;
            }
        }
        let new_cheers = self.pending_cheers.swap(0, Ordering::AcqRel);
        Some(self.build_summary(new_cheers))
    }

    /// Non-destructive snapshot of the active round, vote totals, and cheer count.
    #[must_use]
    pub fn snapshot(&self) -> CrowdSummary {
        self.build_summary(0)
    }

    /// Resolves the current round's votes using tie and zero-vote fallback rules.
    #[must_use]
    pub fn finish_round(&self) -> (CrowdVoteTally, CrowdDecision) {
        let round_id = self.round_id.load(Ordering::Acquire);
        let votes = [
            self.votes[0].load(Ordering::Acquire),
            self.votes[1].load(Ordering::Acquire),
        ];
        let cheers = self.pending_cheers.swap(0, Ordering::AcqRel);
        let tally = CrowdVoteTally {
            round_id,
            votes,
            cheers,
        };
        (tally, tally.resolve())
    }

    fn build_summary(&self, new_cheers: u32) -> CrowdSummary {
        let round_id = self.round_id.load(Ordering::Acquire);
        let votes = [
            self.votes[0].load(Ordering::Acquire),
            self.votes[1].load(Ordering::Acquire),
        ];
        let tally = CrowdVoteTally {
            round_id,
            votes,
            cheers: new_cheers,
        };
        let prompt = self.prompt.try_read().ok().and_then(|g| g.clone());
        CrowdSummary {
            round_id,
            prompt,
            tally,
            share_first: tally.share_first(),
            new_cheers,
            total_cheers: self.total_cheers.load(Ordering::Acquire),
            crowd_size: self.watcher_count.load(Ordering::Acquire) as usize,
        }
    }
}

/// Converts a [`CrowdSummary`] into a wire-ready [`RemoteCrowdState`].
#[must_use]
pub fn remote_crowd_view(
    summary: &CrowdSummary,
    total_crowd: usize,
    watching: bool,
) -> RemoteCrowdState {
    let (prompt, choices, seconds_left) = match &summary.prompt {
        Some(p) => (p.prompt.clone(), Some(p.choices.clone()), p.seconds_left),
        None => (String::new(), None, 0.0),
    };
    RemoteCrowdState {
        round_id: summary.round_id,
        prompt,
        choices,
        votes: summary.tally.votes,
        share_first: (summary.share_first * 100.0).round() / 100.0,
        seconds_left: (seconds_left * 10.0).round() / 10.0,
        cheers: summary.total_cheers,
        crowd_count: total_crowd.max(summary.crowd_size),
        watching,
    }
}

/// Parses `/api/game/crowd`, `/api/game/crowd/vote`, `/api/game/crowd/cheer`, and
/// `/api/game/crowd/watch` requests cleanly, enforcing game-role permissions.
#[must_use]
pub fn handle_crowd_route(
    role: RemoteRole,
    phone_id: Option<&str>,
    method: &str,
    path: &str,
    body: &str,
    crowd: Option<&RemoteCrowdState>,
) -> Option<(ParsedWebRequest, Option<CrowdRouteAction>)> {
    if !matches!(
        path,
        "/api/game/crowd"
            | "/api/game/crowd/vote"
            | "/api/game/crowd/cheer"
            | "/api/game/crowd/watch"
    ) {
        return None;
    }
    if !role.plays() {
        return Some((json_reply(403, FORBIDDEN), None));
    }
    match (method, path) {
        ("GET", "/api/game/crowd") => {
            let view = crowd.cloned().unwrap_or_default();
            let text = serde_json::to_string(&view).unwrap_or_else(|_| "{}".into());
            Some((json_reply(200, &text), None))
        }
        ("POST", "/api/game/crowd/vote") => Some(parse_vote(phone_id, body)),
        ("POST", "/api/game/crowd/cheer") => Some(parse_cheer(phone_id, body)),
        ("POST", "/api/game/crowd/watch") => Some(parse_watch(phone_id, body)),
        _ => Some((json_reply(405, r#"{"error":"method not allowed"}"#), None)),
    }
}

fn parse_vote(phone_id: Option<&str>, body: &str) -> (ParsedWebRequest, Option<CrowdRouteAction>) {
    let Some(pid) = phone_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return (json_reply(400, r#"{"error":"join the game first"}"#), None);
    };
    match serde_json::from_str::<CrowdVoteBody>(body) {
        Ok(b) if b.choice < 2 && b.round_id > 0 => (
            json_reply(200, r#"{"ok":true}"#),
            Some(CrowdRouteAction::Vote {
                phone_id: pid.to_string(),
                round_id: b.round_id,
                choice: b.choice,
            }),
        ),
        Ok(_) => (
            json_reply(400, r#"{"error":"invalid round_id or choice"}"#),
            None,
        ),
        Err(e) => (
            json_reply(400, &format!("{{\"error\":{:?}}}", e.to_string())),
            None,
        ),
    }
}

fn parse_cheer(phone_id: Option<&str>, body: &str) -> (ParsedWebRequest, Option<CrowdRouteAction>) {
    let Some(pid) = phone_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return (json_reply(400, r#"{"error":"join the game first"}"#), None);
    };
    let text = if body.trim().is_empty() { "{}" } else { body };
    match serde_json::from_str::<CrowdCheerBody>(text) {
        Ok(_) => (
            json_reply(200, r#"{"ok":true}"#),
            Some(CrowdRouteAction::Cheer {
                phone_id: pid.to_string(),
            }),
        ),
        Err(e) => (
            json_reply(400, &format!("{{\"error\":{:?}}}", e.to_string())),
            None,
        ),
    }
}

fn parse_watch(phone_id: Option<&str>, body: &str) -> (ParsedWebRequest, Option<CrowdRouteAction>) {
    let Some(pid) = phone_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return (json_reply(400, r#"{"error":"join the game first"}"#), None);
    };
    match serde_json::from_str::<CrowdWatchBody>(body) {
        Ok(b) => (
            json_reply(200, r#"{"ok":true}"#),
            Some(CrowdRouteAction::Watch {
                phone_id: pid.to_string(),
                watching: b.watch,
                seat_id: None,
                seq: b.seq,
            }),
        ),
        Err(e) => (
            json_reply(400, &format!("{{\"error\":{:?}}}", e.to_string())),
            None,
        ),
    }
}

fn json_reply(status: u16, body: &str) -> ParsedWebRequest {
    ParsedWebRequest {
        status,
        mime: "application/json",
        body: body.to_string(),
        commands: Vec::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn sample_prompt(round_id: u64) -> CrowdPrompt {
        CrowdPrompt {
            round_id,
            prompt: "Next surge".into(),
            choices: [
                Choice::new("heat:0", "Heat 1"),
                Choice::new("heat:1", "Heat 2"),
            ],
            seconds_left: 10.0,
        }
    }

    #[test]
    fn enforces_one_vote_per_phone_per_round_and_one_cheer_per_second() {
        let agg = CrowdAggregator::new();
        agg.start_round(1, sample_prompt(1));

        assert_eq!(agg.cast_vote("phone-a", 1, 0), VoteResult::Accepted);
        assert_eq!(agg.cast_vote("phone-a", 1, 1), VoteResult::AlreadyVoted);
        assert_eq!(agg.cast_vote("phone-a", 99, 1), VoteResult::StaleRound);
        assert_eq!(agg.cast_vote("phone-b", 1, 2), VoteResult::InvalidChoice);

        // Next round lets phone-a vote once again without iterating slots.
        agg.start_round(2, sample_prompt(2));
        assert_eq!(agg.cast_vote("phone-a", 2, 1), VoteResult::Accepted);
        assert_eq!(agg.cast_vote("phone-a", 2, 0), VoteResult::AlreadyVoted);

        // Cheer rate limit: max 1 cheer/sec per phone.
        assert_eq!(agg.send_cheer("phone-a", 1000), CheerResult::Accepted);
        assert!(matches!(
            agg.send_cheer("phone-a", 1500),
            CheerResult::RateLimited {
                retry_after_ms: 500
            }
        ));
        assert_eq!(agg.send_cheer("phone-a", 2000), CheerResult::Accepted);
    }

    #[test]
    fn tie_no_vote_and_watch_toggle_work() {
        let agg = CrowdAggregator::new();
        assert!(agg.set_watching("watcher-1", true));
        assert!(agg.is_watching("watcher-1"));

        // Zero votes -> NoVotes fallback.
        agg.start_round(1, sample_prompt(1));
        let (tally, decision) = agg.finish_round();
        assert_eq!(tally.votes, [0, 0]);
        assert_eq!(decision, CrowdDecision::NoVotes);
        assert_eq!(decision.winner_index(), None);

        // Exact tie -> Tie fallback.
        agg.start_round(2, sample_prompt(2));
        assert_eq!(agg.cast_vote("p1", 2, 0), VoteResult::Accepted);
        assert_eq!(agg.cast_vote("p2", 2, 1), VoteResult::Accepted);
        let (tally, decision) = agg.finish_round();
        assert_eq!(tally.votes, [1, 1]);
        assert_eq!(decision, CrowdDecision::Tie);
        assert_eq!(decision.winner_index(), None);
        assert!((tally.share_first() - 0.5).abs() < 1e-6);

        // Unwatch decrements watcher count.
        assert!(agg.set_watching("watcher-1", false));
        assert!(!agg.is_watching("watcher-1"));
        assert_eq!(agg.snapshot().crowd_size, 0);
    }

    #[test]
    fn fifty_fake_phones_vote_and_cheer_with_sub_millisecond_frame_impact() {
        let agg = CrowdAggregator::new();
        agg.start_round(1, sample_prompt(1));

        let t0 = Instant::now();
        for i in 0u32..50 {
            let pid = format!("fake-phone-{i:02}");
            assert!(agg.set_watching(&pid, true));
            let choice = usize::from(i >= 30);
            assert_eq!(agg.cast_vote(&pid, 1, choice), VoteResult::Accepted);
            assert_eq!(
                agg.send_cheer(&pid, 1000 + u64::from(i)),
                CheerResult::Accepted
            );
        }
        // Duplicate vote + rate-limited cheer attempts from all 50 phones.
        for i in 0..50 {
            let pid = format!("fake-phone-{i:02}");
            assert_eq!(agg.cast_vote(&pid, 1, 0), VoteResult::AlreadyVoted);
            assert!(matches!(
                agg.send_cheer(&pid, 1200),
                CheerResult::RateLimited { .. }
            ));
        }
        let Some(summary) = agg.poll_10hz(1500) else {
            panic!("10 Hz tick fires");
        };
        assert!(agg.poll_10hz(1550).is_none(), "throttled inside 100 ms");
        let elapsed = t0.elapsed();

        assert!(
            elapsed.as_secs_f64() < 0.005,
            "50 phones ingest + tick took {elapsed:?}"
        );
        // Frame-side 10 Hz poll alone must be well under 1 ms.
        let poll_start = Instant::now();
        let _ = agg.poll_10hz(1700);
        let poll_elapsed = poll_start.elapsed();
        assert!(
            poll_elapsed.as_micros() < 1000,
            "10 Hz poll frame impact must be < 1 ms, got {poll_elapsed:?}"
        );

        assert_eq!(summary.tally.votes, [30, 20]);
        assert_eq!(summary.new_cheers, 50);
        assert_eq!(summary.crowd_size, 50);
        let (_, decision) = agg.finish_round();
        assert_eq!(decision, CrowdDecision::First);
        assert_eq!(decision.winner_index(), Some(0));
    }

    #[test]
    fn crowd_routes_enforce_roles_and_validate_payloads() {
        let state = RemoteCrowdState::default();
        let (denied, act) = handle_crowd_route(
            RemoteRole::Show,
            Some("p1"),
            "POST",
            "/api/game/crowd/vote",
            r#"{"round_id":1,"choice":0}"#,
            Some(&state),
        )
        .unwrap();
        assert_eq!(denied.status, 403);
        assert!(act.is_none());

        let (ok_vote, act) = handle_crowd_route(
            RemoteRole::Game,
            Some("p1"),
            "POST",
            "/api/game/crowd/vote",
            r#"{"round_id":3,"choice":1}"#,
            Some(&state),
        )
        .unwrap();
        assert_eq!(ok_vote.status, 200);
        assert_eq!(
            act,
            Some(CrowdRouteAction::Vote {
                phone_id: "p1".into(),
                round_id: 3,
                choice: 1,
            })
        );

        let (ok_cheer, act) = handle_crowd_route(
            RemoteRole::Guest,
            Some("p1"),
            "POST",
            "/api/game/crowd/cheer",
            "",
            Some(&state),
        )
        .unwrap();
        assert_eq!(ok_cheer.status, 200);
        assert_eq!(
            act,
            Some(CrowdRouteAction::Cheer {
                phone_id: "p1".into(),
            })
        );

        let (ok_watch, act) = handle_crowd_route(
            RemoteRole::Full,
            Some("p1"),
            "POST",
            "/api/game/crowd/watch",
            r#"{"watch":true}"#,
            Some(&state),
        )
        .unwrap();
        assert_eq!(ok_watch.status, 200);
        assert_eq!(
            act,
            Some(CrowdRouteAction::Watch {
                phone_id: "p1".into(),
                watching: true,
                seat_id: None,
                seq: None,
            })
        );
    }
}
