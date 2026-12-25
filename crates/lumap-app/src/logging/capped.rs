//! A run's log file with a size it never grows past, however long the run lasts.
//!
//! A run of lumap may last a week (a room that plays by itself), and the heartbeat alone writes
//! about half a kilobyte a second to the JSON file: some 45 MB a day. So each of a run's two
//! files is kept as a head and a tail:
//!
//! - the head, `lumap-<run>.jsonl` (or `.log`), takes the run's first lines (the version, the
//!   machine, the graphics card, the show, the first hours) and then stops growing at its share
//!   ([`Limits::head`]);
//! - the tail is the newest lines, in numbered parts `lumap-<run>.part-0001.jsonl`, `...0002...`,
//!   each at most [`Limits::part`]. When one is full the part before it is deleted and a new one
//!   is started, so at most two parts are ever on disk: the newest lines always cover at least
//!   one whole part.
//!
//! Nothing is ever rewritten: every file is only appended to, and a roll is one delete and one
//! create, in that order, on the writer thread. A crash at any moment leaves whole files that
//! read on their own: during a roll the folder holds the head and one or two parts, never three,
//! and a part whose first line never reached the disk is read like any other.
//!
//! Every part starts with a [`flight::LOG_PART`] line that says how much of the tail came before
//! it, so a reader knows how much of the middle is gone from the part files alone
//! ([`super::stitch`]). Each roll that drops a part also writes a [`flight::LOG_MIDDLE_DROPPED`]
//! line at the end of the head, where the gap is: what was dropped, how much, and between which
//! times. The head keeps a sixteenth of its share for those lines.

use super::line::Entry;
use super::runs;
use log::Level;
use lumap_core::flight;
use serde_json::Value;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

const MB: u64 = 1024 * 1024;

/// How big a file's head and each of its tail parts may grow, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The head: how the run started.
    pub head: u64,
    /// One part of the tail; two are kept.
    pub part: u64,
}

impl Limits {
    /// The most the file and its parts ever hold together.
    pub const fn most(self) -> u64 {
        self.head + 2 * self.part
    }
}

/// The JSON file: 4 MB of head (about two hours of heartbeats, with every start-up line) and
/// two parts of 10 MB (the newest four and a half to nine hours). 24 MB at most.
pub const JSON: Limits = Limits {
    head: 4 * MB,
    part: 10 * MB,
};
/// The text file, which has no heartbeat: 2 MB of head and two parts of 3 MB. 8 MB at most.
pub const TEXT: Limits = Limits {
    head: 2 * MB,
    part: 3 * MB,
};
/// The most one run's files hold: 32 MB.
pub const RUN_MOST: u64 = JSON.most() + TEXT.most();
/// The most every run's files hold together, the running run included: 256 MB, eight runs
/// that each ran long enough to reach [`RUN_MOST`] (most runs are a few hundred kilobytes).
pub const TOTAL_MOST: u64 = 256 * MB;

/// Where a file's tail parts are kept.
pub trait Shelf: Send {
    /// Makes part `n`, empty. None when it cannot be made (the lines of that part are lost).
    fn open(&mut self, n: u32) -> Option<Box<dyn Write + Send>>;
    /// Deletes part `n`.
    fn remove(&mut self, n: u32);
}

/// Parts as files beside the head: `lumap-<run>.part-0001.<extension>`.
struct Files {
    dir: PathBuf,
    run: String,
    extension: String,
}

impl Shelf for Files {
    fn open(&mut self, n: u32) -> Option<Box<dyn Write + Send>> {
        let path = runs::part_path(&self.dir, &self.run, n, &self.extension);
        std::fs::File::create(path)
            .ok()
            .map(|f| Box::new(BufWriter::new(f)) as Box<dyn Write + Send>)
    }

    fn remove(&mut self, n: u32) {
        let _ = std::fs::remove_file(runs::part_path(&self.dir, &self.run, n, &self.extension));
    }
}

/// A line the file writes about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note<'a> {
    /// The first line of tail part `n`: the tail held this much before it.
    Part {
        /// The part's number, from 1.
        n: u32,
        /// Bytes of the tail before this part.
        before_bytes: u64,
        /// Lines of the tail before this part.
        before_lines: u64,
    },
    /// The lines between `from` (the head's last line) and `to` (the first line kept after it)
    /// are gone.
    Dropped {
        /// The time of the head's last line.
        from: &'a str,
        /// The time of the first line kept after the gap.
        to: &'a str,
        /// Bytes dropped.
        bytes: u64,
        /// Lines dropped.
        lines: u64,
    },
}

/// Makes a [`Note`] into a line of the file.
pub type Say = Box<dyn Fn(&Note<'_>) -> String + Send>;

/// The time a line starts with: the `t` of a JSON line, the first word of a text line.
pub fn time_of(line: &str) -> &str {
    match line.strip_prefix("{\"t\":\"") {
        Some(rest) => rest.split('"').next().unwrap_or_default(),
        None => line.split(' ').next().unwrap_or_default(),
    }
}

/// One part of the tail.
struct Part {
    n: u32,
    out: Option<Box<dyn Write + Send>>,
    bytes: u64,
    lines: u64,
    first: String,
}

/// The tail of a capped file, and what it says about itself.
struct Tail {
    limits: Limits,
    shelf: Box<dyn Shelf>,
    say: Say,
    /// The head is full: lines go to the parts.
    full: bool,
    /// The time of the head's last line.
    head_last: String,
    newest: Option<Part>,
    older: Option<Part>,
    gone_bytes: u64,
    gone_lines: u64,
}

/// A log file that is written a line at a time and, when capped, never grows past its
/// [`Limits`] (see the module's words).
pub struct Capped {
    head: Box<dyn Write + Send>,
    head_bytes: u64,
    tail: Option<Tail>,
}

impl Capped {
    /// A file with no cap: every line goes to `out`.
    #[cfg(test)]
    pub fn plain(out: Box<dyn Write + Send>) -> Self {
        Self {
            head: out,
            head_bytes: 0,
            tail: None,
        }
    }

    /// A file whose head is `head`, freshly made, with its parts on `shelf`.
    pub fn new(
        head: Box<dyn Write + Send>,
        limits: Limits,
        shelf: Box<dyn Shelf>,
        say: Say,
    ) -> Self {
        Self {
            head,
            head_bytes: 0,
            tail: Some(Tail {
                limits,
                shelf,
                say,
                full: false,
                head_last: String::new(),
                newest: None,
                older: None,
                gone_bytes: 0,
                gone_lines: 0,
            }),
        }
    }

    /// A run's file at `path` (the head, already made and opened as `head`), with its parts
    /// beside it and its own lines written as the run's other lines are.
    pub fn run_file(
        head: Box<dyn Write + Send>,
        path: &Path,
        run: &str,
        limits: Limits,
        json: bool,
        begun: Instant,
    ) -> Self {
        let shelf = Files {
            dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            run: run.to_string(),
            extension: path
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let run = run.to_string();
        let say: Say = Box::new(move |note| {
            let entry = entry_of(note, begun);
            if json {
                entry.json(&run)
            } else {
                entry.text()
            }
        });
        Self::new(head, limits, Box::new(shelf), say)
    }

    /// Writes one line.
    pub fn line(&mut self, line: &str) {
        let len = line.len() as u64 + 1;
        let Some(tail) = self.tail.as_mut() else {
            let _ = writeln!(self.head, "{line}");
            return;
        };
        if !tail.full {
            let room = tail.limits.head - tail.limits.head / 16;
            if self.head_bytes == 0 || self.head_bytes + len <= room {
                let _ = writeln!(self.head, "{line}");
                self.head_bytes += len;
                tail.head_last = time_of(line).to_string();
                return;
            }
            tail.full = true;
        }
        let roll = tail
            .newest
            .as_ref()
            .is_none_or(|p| p.lines > 0 && p.bytes + len > tail.limits.part);
        if roll {
            if let Some(note) = tail.roll() {
                // The head keeps its last sixteenth for these lines; past that the parts still
                // say how much is gone.
                let note_len = note.len() as u64 + 1;
                if self.head_bytes + note_len <= tail.limits.head {
                    let _ = writeln!(self.head, "{note}");
                    let _ = self.head.flush();
                    self.head_bytes += note_len;
                }
            }
        }
        if let Some(part) = tail.newest.as_mut() {
            if let Some(out) = part.out.as_mut() {
                let _ = writeln!(out, "{line}");
            }
            part.bytes += len;
            part.lines += 1;
            if part.first.is_empty() {
                part.first = time_of(line).to_string();
            }
        }
    }

    /// Everything written so far reaches the disk.
    pub fn flush(&mut self) {
        let _ = self.head.flush();
        if let Some(out) = self
            .tail
            .as_mut()
            .and_then(|t| t.newest.as_mut())
            .and_then(|p| p.out.as_mut())
        {
            let _ = out.flush();
        }
    }
}

impl Tail {
    /// Starts the next part: the part before the newest is deleted first, then the next one is
    /// made with its first line. Returns the line for the head when something is gone.
    fn roll(&mut self) -> Option<String> {
        if let Some(old) = self.older.take() {
            self.shelf.remove(old.n);
            self.gone_bytes += old.bytes;
            self.gone_lines += old.lines;
        }
        if let Some(mut newest) = self.newest.take() {
            if let Some(out) = newest.out.as_mut() {
                let _ = out.flush();
            }
            newest.out = None;
            self.older = Some(newest);
        }
        let (n, before_bytes, before_lines) = match &self.older {
            Some(o) => (
                o.n + 1,
                self.gone_bytes + o.bytes,
                self.gone_lines + o.lines,
            ),
            None => (1, 0, 0),
        };
        let header = (self.say)(&Note::Part {
            n,
            before_bytes,
            before_lines,
        });
        let mut out = self.shelf.open(n);
        if let Some(out) = out.as_mut() {
            let _ = writeln!(out, "{header}");
            let _ = out.flush();
        }
        self.newest = Some(Part {
            n,
            out,
            bytes: header.len() as u64 + 1,
            lines: 0,
            first: String::new(),
        });
        let older = self.older.as_ref().filter(|_| self.gone_bytes > 0)?;
        Some((self.say)(&Note::Dropped {
            from: &self.head_last,
            to: &older.first,
            bytes: self.gone_bytes,
            lines: self.gone_lines,
        }))
    }
}

/// Megabytes, to a tenth.
pub fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / MB as f64)
}

/// The event a [`Note`] is written as.
fn entry_of(note: &Note<'_>, begun: Instant) -> Entry {
    let (event, msg, kv): (&str, String, Vec<(String, Value)>) = match note {
        Note::Part {
            n,
            before_bytes,
            before_lines,
        } => (
            flight::LOG_PART,
            format!(
                "part {n} of the newest lines of this run's log; {before_lines} lines ({}) \
                 came before it after the head",
                megabytes(*before_bytes)
            ),
            vec![
                ("number".into(), Value::from(*n)),
                ("before_bytes".into(), Value::from(*before_bytes)),
                ("before_lines".into(), Value::from(*before_lines)),
            ],
        ),
        Note::Dropped {
            from,
            to,
            bytes,
            lines,
        } => (
            flight::LOG_MIDDLE_DROPPED,
            format!(
                "the middle of this run's log was dropped to keep it small: {lines} lines ({}) \
                 written between {from} and {to} are gone; the newest lines follow in the part \
                 files",
                megabytes(*bytes)
            ),
            vec![
                ("from".into(), Value::from(*from)),
                ("to".into(), Value::from(*to)),
                ("dropped_bytes".into(), Value::from(*bytes)),
                ("dropped_lines".into(), Value::from(*lines)),
            ],
        ),
    };
    Entry {
        time: SystemTime::now(),
        ms: begun.elapsed().as_millis() as u64,
        frame: super::FRAME.load(std::sync::atomic::Ordering::Relaxed),
        level: Level::Info,
        target: "lumap::logging".into(),
        thread: "lumap-log".into(),
        event: event.into(),
        msg,
        kv,
    }
}
