//! What the owner does at the computer, which the editor's frame calls, and what an open
//! event stream tells the store.
//!
//! The owner's buttons change the store and end a removed phone's token and stream at once,
//! like a request does, but hand the file to the store's writer thread instead of writing it
//! on the frame (see `save.rs`): the frame never waits on the disk or on another writer.
//! [`PhoneStore::finish_writes`] waits for that writer when lumap closes.

use super::{alive, KnownPhoneSummary, PhoneStore, Write, LAST_SEEN_TOUCH_SECS};
use std::time::Duration;

impl PhoneStore {
    /// **Allow** at the computer: as [`Self::approve_pending`], the file written on the
    /// store's writer thread.
    pub fn approve_pending_from_computer(
        &self,
        pending_id: &str,
        now: u64,
    ) -> Result<KnownPhoneSummary, &'static str> {
        self.approve(pending_id, now, Write::Soon)
    }

    /// Renaming at the computer: as [`Self::rename_phone`], the file written on the store's
    /// writer thread.
    pub fn rename_phone_from_computer(
        &self,
        phone_id: &str,
        new_name: &str,
    ) -> Result<KnownPhoneSummary, &'static str> {
        self.rename(phone_id, new_name, Write::Soon)
    }

    /// **Remove** at the computer: as [`Self::remove_phone`] (its token fails and its stream
    /// is woken before this returns), the file written on the store's writer thread.
    pub fn remove_phone_from_computer(&self, phone_id: &str) -> Option<String> {
        self.remove(phone_id, Write::Soon)
    }

    /// **Party's over** at the computer: as [`Self::party_over`], the file written on the
    /// store's writer thread.
    pub fn party_over_from_computer(&self, _now: u64) -> Vec<String> {
        self.end_party(Write::Soon)
    }

    /// Waits up to `timeout` for the changes made at the computer to be in the file. Returns
    /// whether they are (lumap closing waits on it, so a phone removed just before is not
    /// back when it starts again).
    #[must_use]
    pub fn finish_writes(&self, timeout: Duration) -> bool {
        self.saver.finish(timeout)
    }

    /// What went wrong when the file was last written, if it failed, said once.
    #[must_use]
    pub fn take_save_trouble(&self) -> Option<String> {
        self.saver.take_trouble()
    }

    /// An open event stream of `phone_id` is still there at `now`: the phone is heard from as
    /// if it had asked for something, so a wall's display holding one long stream is not the
    /// quiet phone that gives its place to one the owner allowed. Its last-seen time moves in
    /// memory at most once a minute (as a request's does) and is never written here: it
    /// reaches the file with the next change written. Returns whether the stream must end: the
    /// phone is no longer remembered ([`Self::is_revoked`]) or its key has run out (a guest's
    /// 12 hours), which ends it even when no request has cleared it from the store yet; such a
    /// phone is never refreshed.
    #[must_use]
    pub fn heard_on_stream(&self, phone_id: &str, now: u64) -> bool {
        let mut s = self.lock();
        if s.revoked_ids.contains(phone_id) {
            return true;
        }
        let Some(phone) = s.phones.iter_mut().find(|p| p.summary.id == phone_id) else {
            return true;
        };
        if !alive(phone, now) {
            return true;
        }
        if now.saturating_sub(phone.summary.last_seen_unix) >= LAST_SEEN_TOUCH_SECS {
            phone.summary.last_seen_unix = now;
        }
        false
    }
}
