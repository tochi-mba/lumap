//! How far finishing a film has got, for the window that holds lumap open until it is done.
//!
//! Finishing copies the film once to make it an ordinary file and once more to lay the music
//! under it, so how much of the copy is there says how far it is. The sizes are read by a thread
//! of its own: the disk may be the one that has stopped answering, and the frame loop never
//! waits for it.

use super::writer::lock;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often the sizes are read.
const EVERY: Duration = Duration::from_millis(200);

/// The copies being made, each with the film it is made from.
type Copies = Vec<(PathBuf, PathBuf)>;

#[derive(Default)]
struct Told {
    copies: Mutex<Copies>,
    percent: AtomicU8,
}

/// Reads how far the copies are for as long as it is kept.
pub(super) struct Progress(Arc<Told>);

impl Progress {
    /// Starts reading. Without a thread for it, it stays at nothing done.
    pub(super) fn start() -> Self {
        let told = Arc::new(Told::default());
        let theirs = Arc::downgrade(&told);
        let thread = std::thread::Builder::new()
            .name("lumap-record-progress".into())
            .spawn(move || {
                let mut of = Copies::new();
                let mut seen = Vec::new();
                while let Some(told) = theirs.upgrade() {
                    let copies = lock(&told.copies).clone();
                    if copies != of {
                        seen = vec![false; copies.len()];
                        of = copies;
                    }
                    told.percent.store(done(&of, &mut seen), Ordering::Relaxed);
                    drop(told);
                    std::thread::sleep(EVERY);
                }
            });
        if let Err(e) = thread {
            log::warn!("cannot start the thread that reads how far a film is: {e}");
        }
        Self(told)
    }

    /// How much of `copies` is made, in percent, as last read.
    pub(super) fn of(&self, copies: Copies) -> u8 {
        let mut mine = lock(&self.0.copies);
        if *mine != copies {
            *mine = copies;
            self.0.percent.store(0, Ordering::Relaxed);
        }
        self.0.percent.load(Ordering::Relaxed)
    }
}

/// How much of `copies` is made, in percent. A copy takes its film's place, or its film goes,
/// when it is whole: `seen` remembers the ones that were being made.
fn done(copies: &[(PathBuf, PathBuf)], seen: &mut [bool]) -> u8 {
    let size = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
    let mut sum = 0.0;
    for ((film, copy), seen) in copies.iter().zip(seen) {
        sum += match (size(film), size(copy)) {
            (Some(all), Some(made)) => {
                *seen = true;
                (made as f64 / all.max(1) as f64).min(0.99)
            }
            (None, Some(_)) => 1.0,
            (_, None) if *seen => 1.0,
            (_, None) => 0.0,
        };
    }
    (sum / copies.len().max(1) as f64 * 100.0) as u8
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn how_much_of_the_copies_is_there_is_how_far_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let copies = vec![(at("a"), at("a.tmp")), (at("b"), at("b.tmp"))];
        let mut seen = vec![false; 2];
        std::fs::write(at("a"), [0; 100]).unwrap();
        std::fs::write(at("b"), [0; 100]).unwrap();
        assert_eq!(done(&copies, &mut seen), 0);
        std::fs::write(at("a.tmp"), [0; 40]).unwrap();
        assert_eq!(done(&copies, &mut seen), 20);
        // A copy as long as its film is not yet known to be whole.
        std::fs::write(at("a.tmp"), [0; 101]).unwrap();
        assert_eq!(done(&copies, &mut seen), 49);
        // It took its film's place.
        std::fs::rename(at("a.tmp"), at("a")).unwrap();
        assert_eq!(done(&copies, &mut seen), 50);
        // The other film went once its copy was whole.
        std::fs::write(at("b.tmp"), [0; 90]).unwrap();
        std::fs::remove_file(at("b")).unwrap();
        assert_eq!(done(&copies, &mut seen), 100);
        assert_eq!(done(&[], &mut []), 0);
    }
}
