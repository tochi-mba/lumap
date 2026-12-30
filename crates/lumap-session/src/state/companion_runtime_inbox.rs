//! The Private Second Screen inbox: personal notes and companion replies held off the walls
//! and kept on the owner's `Full`/`Room` phones (at most 48, newest first).

use super::super::Editor;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

/// Category of a note routed strictly to `Full`/`Room` phones in Private Second Screen mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhonePrivateKind {
    /// Personal notification held off projected walls.
    Notification,
    /// Full AI Companion reply held off projected walls.
    CompanionReply,
}

/// One personal note in the owner's Private Second Screen phone inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonePrivateNote {
    /// Stable note identifier.
    pub id: String,
    /// Monotonic sequence number.
    pub seq: u64,
    /// Category of private note.
    pub kind: PhonePrivateKind,
    /// Source topic or category label.
    pub topic: String,
    /// Short headline.
    pub title: String,
    /// Full private message body.
    pub body: String,
    /// Capture timestamp in seconds.
    pub at_secs: u64,
}

#[derive(Debug, Default)]
struct SecondScreenInbox {
    keep_personal: bool,
    notes: VecDeque<PhonePrivateNote>,
    next_seq: u64,
    /// How the next routed companion reply is filed (taken by that reply).
    next_reply: Option<ReplyNote>,
    /// The note a streamed answer is being written into, by `seq`.
    open_reply: Option<u64>,
}

/// How the next companion reply routed to the private inbox is filed: a streamed answer is
/// one note, updated in place as it grows, never one note per frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyNote {
    /// A part of an answer still streaming in: written into the answer's one note.
    Streaming,
    /// The finished answer: written into that note one last time, which then closes.
    Final,
}

fn ss_store() -> &'static Mutex<HashMap<u64, SecondScreenInbox>> {
    static STORE: OnceLock<Mutex<HashMap<u64, SecondScreenInbox>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = ss_store().lock() {
        guard.remove(&session_id);
    }
}

fn ss_with_mut<R>(sid: u64, f: impl FnOnce(&mut SecondScreenInbox) -> R) -> R {
    match ss_store().lock() {
        Ok(mut g) => f(g.entry(sid).or_default()),
        Err(_) => f(&mut SecondScreenInbox::default()),
    }
}

impl Editor {
    /// True when `"Keep personal on phone"` is enabled.
    #[must_use]
    pub fn keep_personal_on_phone(&self) -> bool {
        ss_with_mut(self.session_id, |s| s.keep_personal)
    }

    /// Enables or disables Private Second Screen mode (`"Keep personal on phone"`).
    pub fn set_keep_personal_on_phone(&mut self, enabled: bool) -> bool {
        let changed = ss_with_mut(self.session_id, |s| {
            std::mem::replace(&mut s.keep_personal, enabled) != enabled
        });
        if changed {
            self.push_companion_render_state(self.companion.turn_clock);
            self.remote_dirty = true;
            self.invalidate_frame_scenes();
        }
        changed
    }

    /// Appends a personal note or full Companion reply to the private `Full`/`Room` phone inbox.
    pub fn record_private_phone_note(
        &mut self,
        kind: PhonePrivateKind,
        topic: &str,
        title: &str,
        body: &str,
        at_secs: u64,
    ) {
        ss_with_mut(self.session_id, |s| {
            s.next_seq = s.next_seq.saturating_add(1);
            while s.notes.len() >= 48 {
                s.notes.pop_back();
            }
            s.notes.push_front(PhonePrivateNote {
                id: format!("priv-{}", s.next_seq),
                seq: s.next_seq,
                kind,
                topic: topic.into(),
                title: title.into(),
                body: body.into(),
                at_secs,
            });
        });
        self.push_companion_render_state(self.companion.turn_clock);
        self.remote_dirty = true;
    }

    /// Says how the next companion reply routed to the private inbox is filed (see
    /// [`ReplyNote`]); a reply routed without this is a note of its own, as before.
    pub fn file_next_companion_reply(&mut self, how: ReplyNote) {
        ss_with_mut(self.session_id, |s| s.next_reply = Some(how));
    }

    /// Ends the streamed answer's note without writing to it (the answer was stopped), so the
    /// next answer starts a note of its own.
    pub fn close_companion_reply_note(&mut self) {
        ss_with_mut(self.session_id, |s| {
            s.open_reply = None;
            s.next_reply = None;
        });
    }

    /// Routes a full Companion reply to the private phone inbox when Private Second Screen is on.
    /// A streamed answer ([`Self::file_next_companion_reply`]) is written into one note.
    pub fn route_companion_reply_to_phone(&mut self, title: &str, reply: &str, at_secs: u64) {
        let how = ss_with_mut(self.session_id, |s| s.next_reply.take());
        if !self.keep_personal_on_phone() || reply.trim().is_empty() {
            return;
        }
        let updated = ss_with_mut(self.session_id, |s| {
            let open = match how {
                Some(ReplyNote::Streaming) => s.open_reply,
                Some(ReplyNote::Final) => s.open_reply.take(),
                None => None,
            }?;
            let note = s.notes.iter_mut().find(|n| n.seq == open)?;
            reply.clone_into(&mut note.body);
            title.clone_into(&mut note.title);
            note.at_secs = at_secs;
            Some(())
        });
        if updated.is_some() {
            self.push_companion_render_state(self.companion.turn_clock);
            self.remote_dirty = true;
            return;
        }
        self.record_private_phone_note(
            PhonePrivateKind::CompanionReply,
            "companion",
            title,
            reply,
            at_secs,
        );
        if how == Some(ReplyNote::Streaming) {
            ss_with_mut(self.session_id, |s| s.open_reply = Some(s.next_seq));
        }
    }

    /// Snapshot of private phone inbox notes (for `Full` / `Room` roles only).
    #[must_use]
    pub fn private_phone_inbox(&self) -> Vec<PhonePrivateNote> {
        ss_with_mut(self.session_id, |s| s.notes.iter().cloned().collect())
    }

    /// Clears all private inbox notes and any wall badge.
    pub fn clear_private_phone_inbox(&mut self) {
        ss_with_mut(self.session_id, |s| s.notes.clear());
        self.push_companion_render_state(self.companion.turn_clock);
        self.remote_dirty = true;
    }

    /// Calm neutral wall badge (`"1 private note on phone"`), or `None` during Focus or when empty.
    #[must_use]
    pub fn wall_private_badge(&self) -> Option<String> {
        if !self.keep_personal_on_phone() || self.is_focus_active() {
            return None;
        }
        match ss_with_mut(self.session_id, |s| s.notes.len()) {
            0 => None,
            1 => Some("1 private note on phone".into()),
            n => Some(format!("{n} private notes on phone")),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_runtime_inbox_tests.rs"]
mod tests;
