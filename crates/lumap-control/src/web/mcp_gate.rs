//! What stands between an outside AI's call and the editor: the key of each MCP profile, the
//! commands those keys sent that the editor has not run yet, and the person's **Pause** and
//! **Revoke**. Everything is under one lock, so a command either ran before Pause or never runs:
//! what waited is dropped and answered, and nothing of it comes back on Resume.
//!
//! A key is a secret: it is never logged, printed or put in an answer.

use super::auth::{ct_eq, fresh_token, TOKEN_BYTES};
use super::{RemoteCommand, RemoteServer};
use crate::mcp_tools::McpProfile;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// Said to an AI that asks for a change while a person has the lab paused.
pub const MCP_PAUSED: &str = "Paused at the editor: this was not done, and it will not run later. \
                              Reading still works. Ask the person at the computer to press \
                              Resume, then send it again.";
/// Said to an AI whose key was revoked while its call was on the way.
pub const MCP_REVOKED: &str = "This key was revoked at the computer, so this was not done.";

/// The keys' places in the order the profiles widen.
const PROFILES: [McpProfile; 3] = [McpProfile::Companion, McpProfile::Show, McpProfile::Studio];

/// One profile's key, as the person sees it: never the key itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpSeen {
    /// What whoever holds it may do.
    pub profile: McpProfile,
    /// When a call last came with it, since the remote was turned on.
    pub used: Option<Instant>,
}

/// Who calls: which key, and how many had been revoked when it was looked up.
#[derive(Clone, Copy)]
pub(super) struct McpCaller<'a> {
    pub(super) gate: &'a McpGate,
    pub(super) keyed: McpProfile,
    pub(super) stamp: u64,
}

struct Key {
    profile: McpProfile,
    key: String,
    /// The count of revocations this key was made at.
    made_at: u64,
    used: Option<Instant>,
}

struct Held {
    keys: Vec<Key>,
    revocations: u64,
    paused: bool,
    queue: Vec<(McpProfile, RemoteCommand)>,
}

/// See the module's words.
pub(super) struct McpGate(Mutex<Held>);

impl Default for McpGate {
    fn default() -> Self {
        let keys = PROFILES
            .into_iter()
            .zip(6..)
            .map(|(profile, salt)| Key {
                profile,
                key: fresh_token(salt),
                made_at: 0,
                used: None,
            })
            .collect();
        Self(Mutex::new(Held {
            keys,
            revocations: 0,
            paused: false,
            queue: Vec::new(),
        }))
    }
}

/// Answers a dropped command's caller, if one waits for it.
fn drop_saying(command: RemoteCommand, why: &str) {
    if let RemoteCommand::BusCall(request) = command {
        request.reply(Err(why.into()));
    }
}

/// Only asks: a preview tries a command without running it.
fn only_asks(command: &RemoteCommand) -> bool {
    matches!(command, RemoteCommand::Preview(_))
}

/// Whether `key` looks like one of ours. A short or empty one read from a damaged file would
/// be easy to guess.
fn well_made(key: &str) -> bool {
    key.len() == TOKEN_BYTES * 2 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

impl McpGate {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The key of `profile` now.
    pub(super) fn key(&self, profile: McpProfile) -> String {
        self.held()
            .keys
            .iter()
            .find(|k| k.profile == profile)
            .map_or_else(String::new, |k| k.key.clone())
    }

    /// The profile `candidate` is the key of. Every key is compared, in constant time each.
    pub(super) fn profile_of(&self, candidate: &[u8]) -> Option<McpProfile> {
        let mut found = None;
        for k in &self.held().keys {
            if ct_eq(candidate, k.key.as_bytes()) {
                found = Some(k.profile);
            }
        }
        found
    }

    /// How many keys were revoked so far. Read it before a key is looked up.
    pub(super) fn stamp(&self) -> u64 {
        self.held().revocations
    }

    /// Takes what a call asks of the editor, or says why none of it may happen.
    pub(super) fn take(
        &self,
        keyed: McpProfile,
        stamp: u64,
        commands: Vec<RemoteCommand>,
    ) -> Result<(), &'static str> {
        let mut held = self.held();
        let Some(key) = held.keys.iter_mut().find(|k| k.profile == keyed) else {
            return Err(MCP_REVOKED);
        };
        if key.made_at > stamp {
            return Err(MCP_REVOKED);
        }
        key.used = Some(Instant::now());
        if held.paused && !commands.iter().all(only_asks) {
            return Err(MCP_PAUSED);
        }
        held.queue.extend(commands.into_iter().map(|c| (keyed, c)));
        Ok(())
    }

    /// What the editor runs next.
    pub(super) fn drain(&self) -> Vec<RemoteCommand> {
        let queue = std::mem::take(&mut self.held().queue);
        queue.into_iter().map(|(_, c)| c).collect()
    }

    /// True while a person has the programs paused.
    pub(super) fn paused(&self) -> bool {
        self.held().paused
    }

    /// Pauses or resumes every key. Pausing drops what the editor has not run yet.
    fn set_paused(&self, paused: bool) {
        let mut held = self.held();
        held.paused = paused;
        if paused {
            let (asks, dropped): (Vec<_>, Vec<_>) = std::mem::take(&mut held.queue)
                .into_iter()
                .partition(|(_, c)| only_asks(c));
            held.queue = asks;
            for (_, command) in dropped {
                drop_saying(command, MCP_PAUSED);
            }
        }
    }

    /// Makes the key of `profile` new: the old one opens nothing from here on, and what it sent
    /// that has not run is dropped.
    fn revoke(&self, profile: McpProfile) {
        let mut held = self.held();
        held.revocations += 1;
        let made_at = held.revocations;
        if let Some(k) = held.keys.iter_mut().find(|k| k.profile == profile) {
            k.key = fresh_token((u128::from(made_at) << 8) | 6);
            k.made_at = made_at;
            k.used = None;
        }
        let (dropped, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut held.queue)
            .into_iter()
            .partition(|(keyed, _)| *keyed == profile);
        held.queue = kept;
        for (_, command) in dropped {
            drop_saying(command, MCP_REVOKED);
        }
    }

    /// Puts back the keys this computer kept, by the profiles' names. One that is not a key, or
    /// that two profiles share, stays the new one.
    fn put_keys(&self, kept: &BTreeMap<String, String>) {
        let mut held = self.held();
        for profile in PROFILES {
            let Some(key) = kept.get(profile.as_str()).filter(|k| well_made(k)) else {
                continue;
            };
            let shared = kept.values().filter(|other| *other == key).count() > 1;
            if let Some(k) = held.keys.iter_mut().find(|k| k.profile == profile) {
                if !shared {
                    k.key.clone_from(key);
                }
            }
        }
    }
}

impl RemoteServer {
    /// Pauses or resumes what outside AIs may change over MCP. While paused they may read;
    /// what they sent that has not run is dropped, and does not run on resume.
    pub fn set_mcp_paused(&self, paused: bool) {
        self.auth.mcp.set_paused(paused);
    }

    /// Makes the key of `profile` new. Whoever holds the old one is refused from now on.
    pub fn revoke_mcp(&self, profile: McpProfile) {
        self.auth.mcp.revoke(profile);
    }

    /// Each profile's key and when it was last used, without the key.
    #[must_use]
    pub fn mcp_seen(&self) -> Vec<McpSeen> {
        let held = self.auth.mcp.held();
        held.keys
            .iter()
            .map(|k| McpSeen {
                profile: k.profile,
                used: k.used,
            })
            .collect()
    }

    /// The keys, by the profiles' names, for this computer's own settings and nowhere else.
    #[must_use]
    pub fn mcp_keys(&self) -> BTreeMap<String, String> {
        let held = self.auth.mcp.held();
        held.keys
            .iter()
            .map(|k| (k.profile.as_str().to_string(), k.key.clone()))
            .collect()
    }

    /// Puts back the keys this computer kept from the last time ([`Self::mcp_keys`]).
    pub fn put_mcp_keys(&self, kept: &BTreeMap<String, String>) {
        self.auth.mcp.put_keys(kept);
    }
}
