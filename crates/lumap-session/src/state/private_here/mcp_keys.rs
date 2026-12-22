//! The keys that let an outside AI in over MCP, one for each profile. They are kept in this
//! computer's settings, so an AI set up once is let in after a restart too, until its key is
//! revoked. No show holds them, and none is ever logged or said.

use crate::state::Editor;
use lumap_control::mcp::McpProfile;

/// Said when a new key could not be written: the old one would be back after a restart.
pub const KEY_NOT_KEPT: &str =
    "The old key is refused now, but this computer's settings (this-computer.toml) could not be \
     written: after lumap restarts, look whether it has to be revoked again.";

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
    /// old one is refused from now on, and what it sent that has not run is dropped.
    pub fn revoke_mcp_key(&mut self, profile: McpProfile) {
        let Some(remote) = &self.remote else { return };
        remote.revoke_mcp(profile);
        let key = remote.mcp_token(profile);
        let kept = self.here.change(|book| {
            book.mcp_keys.insert(profile.as_str().into(), key);
        });
        self.status = match kept {
            Ok(()) => REVOKED.into(),
            Err(why) => {
                log::warn!("a revoked key is still kept on this computer: {why}");
                KEY_NOT_KEPT.into()
            }
        };
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "mcp_keys_tests.rs"]
mod tests;
