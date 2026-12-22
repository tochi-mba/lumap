//! Whether a film of the show would fit, asked before the show: how many minutes of film the
//! disk has room for, and whether the folder the films are to go to is there.

use super::files::{Plan, FLOOR};
use super::writer::Refused;
use crate::record::{bytes_a_minute, fit};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// How long an answer is good for: files come and go while the check before a show is up.
const AGAIN: Duration = Duration::from_secs(5);
/// Fewer minutes than this are worth a word before a show.
const SHORT: u64 = 30;

/// Where the next film would go.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Room {
    /// About how many minutes of film fit, where the system tells.
    pub minutes: Option<u64>,
    /// The first folder cannot take it.
    pub refused: Option<Refused>,
}

impl Room {
    /// What the check before a show says of it, and whether that is good news.
    pub fn says(&self) -> Option<(bool, String)> {
        if let Some(refused) = &self.refused {
            return Some((false, refused.says()));
        }
        Some(match self.minutes? {
            0 => (
                false,
                "No film fits on this disk. Free some space or choose another folder.".into(),
            ),
            1 => (
                false,
                "Only 1 minute of film fits on this disk. Free some space or choose another \
                 folder."
                    .into(),
            ),
            n if n < SHORT => (
                false,
                format!(
                    "Only {n} minutes of film fit on this disk. Free some space or choose \
                     another folder."
                ),
            ),
            n if n < 120 => (
                true,
                format!("Room for about {n} minutes of film on this disk"),
            ),
            n => (
                true,
                format!("Room for about {} hours of film on this disk", n / 60),
            ),
        })
    }
}

/// A folder can only be made below one that is there.
fn can_be_made(dir: &Path) -> bool {
    dir.ancestors()
        .find(|d| d.exists())
        .is_some_and(Path::is_dir)
}

/// Where a film of a camera picture of `size` would go by `plan`.
fn look(plan: &Plan, size: (u32, u32)) -> Room {
    let usable = plan.folders.iter().find(|dir| can_be_made(dir));
    let refused = plan
        .folders
        .first()
        .filter(|first| usable != Some(*first))
        .map(|first| Refused {
            folder: first.clone(),
            full: false,
            went: None,
        });
    let minutes = usable
        .and_then(|dir| (plan.space)(dir))
        .map(|free| free.saturating_sub(FLOOR) / bytes_a_minute(fit(size)));
    Room { minutes, refused }
}

/// Asks the disk on a thread of its own: one that does not answer must not hold up a frame.
#[derive(Default)]
pub(super) struct Look {
    asked: Option<(Instant, Arc<OnceLock<Room>>)>,
    last: Option<Room>,
}

impl Look {
    /// Asks again when the answer is getting old and the last asking was answered.
    pub(super) fn ask(&mut self, now: Instant, plan: impl FnOnce() -> (Plan, (u32, u32))) {
        if let Some((at, answer)) = &self.asked {
            let fresh = now.saturating_duration_since(*at) < AGAIN;
            let Some(room) = answer.get() else {
                return;
            };
            self.last = Some(room.clone());
            if fresh {
                return;
            }
        }
        let answer = Arc::new(OnceLock::new());
        let theirs = Arc::clone(&answer);
        let (plan, size) = plan();
        let thread = std::thread::Builder::new()
            .name("lumap-record-room".into())
            .spawn(move || {
                let _ = theirs.set(look(&plan, size));
            });
        match thread {
            Ok(_) => self.asked = Some((now, answer)),
            Err(e) => log::warn!("cannot start the thread that asks for the free space: {e}"),
        }
    }

    /// The last answer.
    pub(super) fn room(&self) -> Option<Room> {
        self.last.clone()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::tests::{eventually, plan};
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn the_room_for_film_is_said_in_minutes_and_a_folder_that_cannot_be_made_by_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a file"), b"x").unwrap();
        let bad = dir.path().join("a file").join("films");
        let good = dir.path().join("not yet").join("films");
        let hd = (1280, 720);
        // 60 MB a minute at 1280x720, over what is kept free.
        let free = Arc::new(AtomicU64::new(FLOOR + 6 * 60_000_000 + 1));
        let room = look(&plan(&[&good], &free), hd);
        assert_eq!((room.minutes, &room.refused), (Some(6), &None));
        assert_eq!(
            room.says().unwrap(),
            (
                false,
                "Only 6 minutes of film fit on this disk. Free some space or choose another \
                 folder."
                    .to_string()
            )
        );
        free.store(FLOOR + 50 * 60_000_000, Ordering::Release);
        assert_eq!(
            look(&plan(&[&good], &free), hd).says().unwrap(),
            (
                true,
                "Room for about 50 minutes of film on this disk".to_string()
            )
        );
        // A bigger picture takes more.
        assert_eq!(look(&plan(&[&good], &free), (1920, 1080)).minutes, Some(25));
        free.store(FLOOR - 1, Ordering::Release);
        assert!(!look(&plan(&[&good], &free), hd).says().unwrap().0);
        let (ok, says) = look(&plan(&[&bad, &good], &free), hd).says().unwrap();
        assert!(!ok && says.contains("cannot save films in"), "{says}");
        assert!(says.contains(&bad.display().to_string()), "{says}");
        assert!(!good.exists(), "looking makes no folder");
    }

    #[test]
    fn the_disk_is_asked_off_the_frame_loop_and_again_when_the_answer_is_old() {
        let dir = tempfile::tempdir().unwrap();
        let free = Arc::new(AtomicU64::new(FLOOR + 40 * 60_000_000));
        let mut looking = Look::default();
        let t0 = Instant::now();
        let ask = |looking: &mut Look, now| {
            looking.ask(now, || (plan(&[dir.path()], &free), (1280, 720)));
            looking.room().and_then(|room| room.minutes)
        };
        assert!(eventually(|| ask(&mut looking, t0) == Some(40)));
        free.store(FLOOR + 10 * 60_000_000, Ordering::Release);
        assert_eq!(ask(&mut looking, t0 + Duration::from_secs(1)), Some(40));
        assert!(eventually(|| ask(&mut looking, t0 + AGAIN) == Some(10)));
    }
}
