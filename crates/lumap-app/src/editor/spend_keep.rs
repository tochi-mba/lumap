//! Writing what the Co-Pilot spent today to the settings file, on a thread of its own.
//!
//! The spend changes while a companion answer comes in, which is the frame after a message to
//! the companion. Saving the whole settings file there (a write and a flush to the disk) made
//! the frame wait on the disk, which on a busy laptop can take seconds. Here the frame hands
//! the newest spend over and goes on; a thread writes it, newest first, a spend that was
//! overtaken while it waited never written at all.
//!
//! The thread changes only the two spend values in the file as it is on the disk, so a
//! setting the frame saved meanwhile is kept, and it writes through a temporary file of its own
//! (never the one `Settings::save` uses) that replaces the settings file in one step.

use crate::settings::{settings_path, write_whole, Settings};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the Co-Pilot has spent on one day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spend {
    /// The epoch day (`unix_secs / 86400`).
    pub day: u64,
    /// US dollars spent on that day.
    pub usd: f64,
}

/// Writes one spend: given the settings as the frame had them, for a file that is not there yet.
pub type SpendWriter = Arc<dyn Fn(Spend, &Settings) -> Result<(), String> + Send + Sync>;

/// How long closing lumap waits for a spend still being written.
const LAST_WRITE: Duration = Duration::from_secs(1);

/// The file the thread writes before it replaces the settings file with it.
const ASIDE: &str = "settings.toml.spend";

/// How often the thread starts again when the settings file changed under it.
const TRIES: usize = 3;

/// The spend waiting for the thread, and whether lumap is closing.
#[derive(Default)]
struct Slot {
    next: Option<(Spend, Box<Settings>)>,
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
            settings_path().map_or(Ok(()), |path| merge_into(&path, spend, fallback))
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
    /// Returns at once: a spend still waiting is replaced, never queued behind.
    pub fn keep(&mut self, spend: Spend, settings: &Settings) {
        self.link.lock().next = Some((spend, Box::new(settings.clone())));
        self.link.bell.notify_one();
        if self.thread.is_none() {
            let (link, write) = (Arc::clone(&self.link), Arc::clone(&self.write));
            match std::thread::Builder::new()
                .name("lumap-spend-keep".into())
                .spawn(move || serve(&link, &write))
            {
                Ok(handle) => self.thread = Some(handle),
                Err(e) => log::warn!("What the Co-Pilot spent today was not saved: {e}"),
            }
        }
    }
}

impl Drop for SpendKeep {
    /// Lets a spend still waiting be written, for a second at most.
    fn drop(&mut self) {
        self.link.lock().closed = true;
        self.link.bell.notify_all();
        if let Some(thread) = self.thread.take() {
            let until = Instant::now() + LAST_WRITE;
            while !thread.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// Writes each spend handed over, the newest, until lumap closes with nothing left to write.
fn serve(link: &Link, write: &SpendWriter) {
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
        let Some((spend, settings)) = next else {
            return;
        };
        if let Err(e) = write(spend, &settings) {
            log::warn!("What the Co-Pilot spent today was not saved: {e}");
        }
    }
}

/// The settings file's text, or `None` when there is none yet.
fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Puts `spend` into the settings file at `path`, keeping everything else in it as it is on the
/// disk (`fallback` when there is no file yet). A file that cannot be read is left alone. When
/// the file changed while this wrote, it starts again from the new file.
pub fn merge_into(path: &Path, spend: Spend, fallback: &Settings) -> Result<(), String> {
    let aside = path.with_file_name(ASIDE);
    for _ in 0..TRIES {
        let before = read(path)?;
        let mut settings = match &before {
            Some(text) => toml::from_str::<Settings>(text).map_err(|e| e.to_string())?,
            None => fallback.clone(),
        };
        settings.assistant.today_day = spend.day;
        settings.assistant.today_cost_usd = spend.usd;
        let text = toml::to_string_pretty(&settings).map_err(|e| e.to_string())?;
        write_whole(&aside, &text)?;
        if read(path)? != before {
            let _ = std::fs::remove_file(&aside);
            continue;
        }
        return std::fs::rename(&aside, path).map_err(|e| {
            let _ = std::fs::remove_file(&aside);
            e.to_string()
        });
    }
    Err("the settings file kept changing while it was being written".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "spend_keep_tests.rs"]
mod tests;
