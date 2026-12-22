//! The keys that let an outside AI in over MCP, one for each profile. They are kept in this
//! computer's settings, so an AI set up once is let in after a restart too, until its key is
//! revoked. No show holds them, and none is ever logged or said.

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

impl Editor {
    /// Gives the remote just started the keys this computer kept, and keeps those that are new.
    pub(in crate::state) fn bring_mcp_keys_back(&mut self) {
        // Read again: another window may have revoked one since.
        self.here.read_again();
        let Some(remote) = &self.remote else { return };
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
