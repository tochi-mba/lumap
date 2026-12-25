//! The loader's threads, so a file that never answers costs one widget, not all of them.
//!
//! One lead thread takes the widgets' jobs in turn and hands each to a reader thread, waiting
//! at most [`PATIENCE`] for it. A reader that comes back is used for the next job. One that
//! does not (a regular file on a mapped drive that hangs, where even asking for its size waits
//! on the system) is left to wait on its own: its job is marked as not answering, said once in
//! the log, not asked for again until that reader comes back, and a fresh reader takes the rest
//! of the work. At most [`STUCK_MAX`] readers are ever left waiting; past that the loader turns
//! work away (the widgets ask again on a later frame) rather than start more threads. A
//! reader left waiting ends by itself once its read returns. No frame waits for any of this.

use super::{Job, Shared};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// The longest one job may take before the loader stops waiting for it, five seconds: more
/// than a slow disk takes to list a folder, read 1 MiB or decode a large photo.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);
/// The most readers left waiting on files that do not answer, four: one hung drive with a few
/// widgets' files on it, and never a thread per frame.
pub(super) const STUCK_MAX: usize = 4;

/// Starts the loader; its queue.
pub(super) fn start(shared: Arc<Shared>, patience: Duration) -> std::io::Result<Sender<Job>> {
    let (tx, rx) = channel::<Job>();
    std::thread::Builder::new()
        .name("lumap-widget-files".into())
        .spawn(move || lead(&shared, &rx, patience))?;
    Ok(tx)
}

/// A reader thread: the job it is handed, and word that it is done.
struct Reader {
    jobs: Sender<Job>,
    done: Receiver<()>,
}

impl Reader {
    fn start(shared: &Arc<Shared>) -> Option<Self> {
        let (jobs, todo) = channel::<Job>();
        let (finished, done) = channel::<()>();
        let shared = Arc::clone(shared);
        std::thread::Builder::new()
            .name("lumap-widget-reader".into())
            .spawn(move || {
                for job in todo {
                    shared.run(&job);
                    if finished.send(()).is_err() {
                        // The lead stopped waiting for this one: it ends here.
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { jobs, done })
    }
}

/// The lead thread: every job to a reader, never waiting longer than `patience` for one.
fn lead(shared: &Arc<Shared>, queue: &Receiver<Job>, patience: Duration) {
    let mut reader: Option<Reader> = None;
    for job in queue {
        if shared.lock().stuck.len() >= STUCK_MAX {
            shared.turn_away(&job);
            continue;
        }
        if reader.is_none() {
            reader = Reader::start(shared);
        }
        let Some(r) = reader.as_ref() else {
            shared.turn_away(&job);
            continue;
        };
        if r.jobs.send(job.clone()).is_err() {
            reader = None;
            shared.turn_away(&job);
            continue;
        }
        match r.done.recv_timeout(patience) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) => {
                reader = None;
                shared.give_up(&job);
            }
            Err(RecvTimeoutError::Disconnected) => {
                // The reader died on the job: a fresh one takes the next.
                reader = None;
                shared.turn_away(&job);
            }
        }
    }
}

impl Job {
    /// The folder or file the job reads, as a person would name it.
    fn what(&self) -> String {
        match self {
            Job::List { folder, .. } => folder.clone(),
            Job::Photo(path) => path.display().to_string(),
            Job::Text(path) => path.clone(),
        }
    }
}

impl Shared {
    /// `job` is not done now: it is no longer pending, and a widget asks for it again later.
    fn turn_away(&self, job: &Job) {
        let mut c = self.lock();
        if let Some(i) = c.pending.iter().position(|p| p == job) {
            c.pending.remove(i);
        }
        drop(c);
        self.done.notify_all();
    }

    /// `job` did not come back in time: it is not answering until its reader returns.
    fn give_up(&self, job: &Job) {
        let mut c = self.lock();
        let Some(i) = c.pending.iter().position(|p| p == job) else {
            // It came back just as the wait ended.
            return;
        };
        c.pending.remove(i);
        c.stuck.push(job.clone());
        drop(c);
        log::warn!(
            "A widget's file is not answering: {}. The widget keeps what it showed until it does.",
            job.what()
        );
        self.done.notify_all();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{Disk, Files};
    use super::*;
    use crate::Frame;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex};
    use std::time::{Instant, SystemTime};

    /// Long enough for any loader on CI; a pass never waits this long.
    const LIMIT: Duration = Duration::from_secs(20);

    /// A mapped drive under `hung/` that does not answer until it is let go.
    #[derive(Default)]
    struct Drive {
        answers: Mutex<bool>,
        answered: Condvar,
        /// How many asks are waiting, or have waited, on the hung drive.
        waits: AtomicUsize,
    }

    impl Drive {
        fn hang(&self) {
            self.waits.fetch_add(1, Ordering::SeqCst);
            let answers = self.answers.lock().unwrap();
            drop(self.answered.wait_while(answers, |a| !*a).unwrap());
        }

        fn let_go(&self) {
            *self.answers.lock().unwrap() = true;
            self.answered.notify_all();
        }
    }

    struct HungDisk(Arc<Drive>);

    impl Disk for HungDisk {
        fn list(&self, _folder: &str) -> Vec<PathBuf> {
            Vec::new()
        }

        fn modified(&self, path: &Path) -> Option<SystemTime> {
            if path.starts_with("hung") {
                self.0.hang();
            }
            Some(SystemTime::UNIX_EPOCH)
        }

        fn read_text(&self, path: &Path) -> Option<String> {
            Some(format!("text of {}", path.display()))
        }

        fn load_photo(&self, _path: &Path) -> Option<Frame> {
            None
        }
    }

    #[test]
    fn a_file_that_never_answers_costs_one_widget_not_all() {
        let drive = Arc::new(Drive::default());
        let mut files = Files::new(Box::new(HungDisk(Arc::clone(&drive))), Duration::ZERO);
        files.patience = Duration::from_millis(200);
        let (hung, good) = ("hung/todo.txt", "show/todo.txt");
        let asked = Instant::now();
        assert_eq!(files.text_file(hung), None);
        assert_eq!(files.text_file(good), None);
        assert!(
            asked.elapsed() < Duration::from_secs(1),
            "a frame never waits"
        );
        // The other widget's file is read although the first never answers.
        assert!(files.settle(LIMIT), "the loader moved on");
        assert_eq!(
            files.text_file(good).as_deref(),
            Some("text of show/todo.txt")
        );
        assert_eq!(files.shared.lock().stuck, vec![Job::Text(hung.into())]);
        // Asked on every frame, the hung file is not asked of the disk again.
        for _ in 0..100 {
            assert_eq!(files.text_file(hung), None);
        }
        assert!(files.settle(LIMIT));
        assert_eq!(
            drive.waits.load(Ordering::SeqCst),
            1,
            "one reader waits on it"
        );
        // More files on the hung drive: never more than STUCK_MAX readers left waiting.
        for i in 0..10 {
            files.text_file(&format!("hung/{i}.txt"));
        }
        assert!(files.settle(LIMIT));
        assert_eq!(drive.waits.load(Ordering::SeqCst), STUCK_MAX);
        assert_eq!(files.shared.lock().stuck.len(), STUCK_MAX);
        // The drive answers again: the readers come back and the file is read.
        drive.let_go();
        let c = files.shared.lock();
        let (c, _) = files
            .shared
            .done
            .wait_timeout_while(c, LIMIT, |c| !c.stuck.is_empty())
            .unwrap();
        assert!(c.stuck.is_empty(), "every reader came back");
        drop(c);
        assert_eq!(
            files.text_file(hung).as_deref(),
            Some("text of hung/todo.txt")
        );
    }
}
