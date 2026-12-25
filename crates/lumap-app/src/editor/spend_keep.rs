//! Writing what the Co-Pilot spent today to the settings file, on a thread of its own.
//!
//! The spend changes while a companion answer comes in, which is the frame after a message to
//! the companion. Saving the whole settings file there (a write and a flush to the disk) made
//! the frame wait on the disk, which on a busy laptop can take seconds. Here the frame hands
//! the newest spend over and goes on; a thread writes it through
//! [`lumap_session::settings::spend::merge_into`], which shares one gate with the frame's own
//! saves, never writes a held settings file and never lowers a spend. A spend overtaken while it
//! waited is never written; one the disk refused is tried again a little later; and at close a
//! spend the thread could not write in time is saved by the frame with the whole settings.

use crate::settings::spend::{merge_into, Kept, NotKept, Spend};
use crate::settings::{settings_path, Settings};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Writes one spend: given the settings as the frame had them, for a file that is not there yet.
pub type SpendWriter = Arc<dyn Fn(Spend, &Settings) -> Result<Kept, NotKept> + Send + Sync>;

/// How long closing lumap waits for a spend still being written.
pub const LAST_WRITE: Duration = Duration::from_secs(1);

/// The first wait before a spend the disk refused is tried again; it doubles up to [`RETRY_MAX`].
const RETRY_FIRST: Duration = Duration::from_millis(250);
const RETRY_MAX: Duration = Duration::from_secs(8);

/// The spend waiting for the thread, and how far writing has got.
#[derive(Default)]
struct Slot {
    /// The newest spend handed over and not yet taken, with its number.
    next: Option<(u64, Spend, Box<Settings>)>,
    /// The number of the newest spend handed over.
    handed: u64,
    /// The number of the newest spend that is kept (written, already there, or in the side
    /// file of a held run).
    kept: u64,
    closed: bool,
}

#[derive(Default)]
struct Link {
    slot: Mutex<Slot>,
    bell: Condvar,
}

impl Link {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Hands what the Co-Pilot spent to the thread that writes it. Never waits for the disk.
pub struct SpendKeep {
    write: SpendWriter,
    link: Arc<Link>,
    thread: Option<JoinHandle<()>>,
}

impl Default for SpendKeep {
    fn default() -> Self {
        Self::with_writer(Arc::new(|spend, fallback: &Settings| {
            settings_path().map_or(Ok(Kept::AlreadyThere), |path| {
                merge_into(&path, spend, fallback)
            })
        }))
    }
}

impl SpendKeep {
    /// A keeper writing each spend with `write` (tests hold it, as a slow disk would).
    #[must_use]
    pub fn with_writer(write: SpendWriter) -> Self {
        Self {
            write,
            link: Arc::new(Link::default()),
            thread: None,
        }
    }

    /// Hands `spend` over to be written, with `settings` for a settings file not there yet.
    /// Returns at once: a spend still waiting is replaced, never queued behind. A thread that
    /// has ended is started again.
    pub fn keep(&mut self, spend: Spend, settings: &Settings) {
        {
            let mut slot = self.link.lock();
            slot.handed += 1;
            slot.next = Some((slot.handed, spend, Box::new(settings.clone())));
        }
        self.link.bell.notify_all();
        if self.thread.as_ref().is_none_or(JoinHandle::is_finished) {
            let (link, write) = (Arc::clone(&self.link), Arc::clone(&self.write));
            match std::thread::Builder::new()
                .name("lumap-spend-keep".into())
                .spawn(move || serve(&link, &write))
            {
                Ok(handle) => self.thread = Some(handle),
                Err(e) => log::warn!("What the Co-Pilot spent today was not saved yet: {e}"),
            }
        }
    }

    /// lumap is closing: lets the newest spend be written, waiting `wait` at most. True when
    /// every spend handed over is kept; false tells the caller to save the whole settings.
    pub fn finish(&mut self, wait: Duration) -> bool {
        self.link.lock().closed = true;
        self.link.bell.notify_all();
        let until = Instant::now() + wait;
        loop {
            let all_kept = {
                let slot = self.link.lock();
                slot.kept >= slot.handed
            };
            let ended = self.thread.as_ref().is_none_or(JoinHandle::is_finished);
            if all_kept || ended || Instant::now() >= until {
                return all_kept;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for SpendKeep {
    /// Tells the thread to end once nothing is left to write; never waits for it.
    fn drop(&mut self) {
        self.link.lock().closed = true;
        self.link.bell.notify_all();
    }
}

/// Writes each spend handed over, the newest, until lumap closes with nothing left to write.
/// One the disk refused goes back in the slot (unless a newer one is there) and is tried again
/// after a pause that doubles; at close it is given up, and the frame saves it.
fn serve(link: &Link, write: &SpendWriter) {
    let mut pause = RETRY_FIRST;
    loop {
        let next = {
            let mut slot = link.lock();
            loop {
                if let Some(next) = slot.next.take() {
                    break Some(next);
                }
                if slot.closed {
                    break None;
                }
                slot = link.bell.wait(slot).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let Some((number, spend, settings)) = next else {
            return;
        };
        match write(spend, &settings) {
            Ok(_) => {
                pause = RETRY_FIRST;
                let mut slot = link.lock();
                slot.kept = slot.kept.max(number);
            }
            Err(NotKept::Unreadable(why)) => {
                log::warn!("What the Co-Pilot spent today was not saved: {why}");
            }
            Err(NotKept::Failed(why)) => {
                log::warn!("What the Co-Pilot spent today was not saved yet: {why}");
                let mut slot = link.lock();
                if slot.closed {
                    return;
                }
                if slot.next.is_none() {
                    slot.next = Some((number, spend, settings));
                }
                // Woken early by a newer spend or by closing; otherwise tried again after it.
                let _ = link
                    .bell
                    .wait_timeout(slot, pause)
                    .unwrap_or_else(PoisonError::into_inner);
                pause = (pause * 2).min(RETRY_MAX);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "spend_keep_tests.rs"]
mod tests;
