//! The keys that let an outside AI in over MCP, one for each profile. They are kept in this
//! computer's settings, so an AI set up once is let in after a restart too, until its key is
//! revoked. No show holds them, and none is ever logged or said. Beside them stands whether a
//! person has the programs paused, so a restart never lets one go on.

use crate::state::Editor;
use lumap_control::mcp::McpProfile;

/// Said when a new key could not be written: the old one would be back after a restart.
pub const KEY_NOT_KEPT: &str =
    "The old key is refused now, but only until lumap closes: this computer's settings \
     (this-computer.toml) could not be written. Press Revoke key again before you close lumap, \
     or the old key opens lumap again after a restart.";

/// Said when a key was revoked.
pub const REVOKED: &str =
    "Revoked the key: whoever has it is refused now. Copy the set-up again for an AI you still \
     want to let in.";

/// Why the programs are paused when lumap starts: they were when it closed.
pub const STARTS_AS_LEFT: &str =
    "They were paused when lumap closed, so they still are. Press Resume to let them go on.";

/// Why the programs are paused when lumap starts: nobody can tell whether they were.
pub const STARTS_UNREAD: &str =
    "lumap could not read this computer's settings (this-computer.toml) when it started, so it \
     cannot tell whether you had them paused. Press Resume to let them go on.";

impl Editor {
    /// Why the programs that work here are paused as lumap starts, or `None` when they are not.
    /// A file that is there and cannot be read may hold an AI's key and a Pause: that counts as
    /// paused.
    pub fn programs_start_paused(&mut self) -> Option<&'static str> {
        if self.here.unread {
            self.here.read_again();
        }
        if self.here.book.programs_paused {
            Some(STARTS_AS_LEFT)
        } else {
            (self.here.unread || self.here.damaged).then_some(STARTS_UNREAD)
        }
    }

    /// Keeps that a person paused the programs that work here, or let them go on, for the next
    /// start. False when it is not on the disk: try again later, without `wait` (then a file
    /// another lumap holds is not waited for).
    pub fn keep_pause(&mut self, paused: bool, wait: bool) -> bool {
        let hurry = self.here.hurry;
        self.here.hurry |= !wait;
        let kept = self.here.change(|book| book.programs_paused = paused);
        self.here.hurry = hurry;
        self.here.book.programs_paused = paused;
        self.here.damaged = false;
        if let Err(why) = &kept {
            log::warn!("whether the programs are paused is not kept yet: {why}");
        }
        kept.is_ok()
    }

    /// Gives the remote just started the keys this computer kept, and keeps those that are new.
    pub(in crate::state) fn bring_mcp_keys_back(&mut self) {
        // Read again: another window may have revoked one since.
        self.here.read_again();
        // Before an old key opens anything.
        let paused = self.programs_start_paused().is_some();
        let Some(remote) = &self.remote else { return };
        if paused {
            remote.set_mcp_paused(true);
        }
        let was = self.here.book.mcp_keys.clone();
        remote.put_mcp_keys(&was);
        let mine = remote.mcp_keys();
        // What is kept could not be read just now: these keys are for this run only, and never
        // written over those.
        if self.here.unread || mine == was {
            return;
        }
        let kept = self.here.change(|book| {
            for (profile, key) in mine {
                // One another window wrote meanwhile stays.
                if book.mcp_keys.get(&profile) == was.get(&profile) {
                    book.mcp_keys.insert(profile, key);
                }
            }
        });
        match kept {
            Ok(()) => remote.put_mcp_keys(&self.here.book.mcp_keys),
            Err(why) => log::warn!("the keys for outside AIs are for this run only: {why}"),
        }
    }

    /// Makes the key of `profile` new, here and in what this computer keeps. Whoever holds the
    /// old one is refused from now on, and what it sent that has not run is dropped. False when
    /// that is not on the disk ([`KEY_NOT_KEPT`]): it holds in this window all the same, also
    /// when the remote is turned off and on, and is written with the next change that can be.
    pub fn revoke_mcp_key(&mut self, profile: McpProfile) -> bool {
        let Some(remote) = &self.remote else {
            return true;
        };
        remote.revoke_mcp(profile);
        let key = remote.mcp_token(profile);
        self.here.answer(move |book| {
            book.mcp_keys.insert(profile.as_str().into(), key.clone());
        });
        let kept = self.answers_kept();
        self.status = if kept { REVOKED } else { KEY_NOT_KEPT }.into();
        kept
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "mcp_keys_tests.rs"]
mod tests;
