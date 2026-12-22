//! Reads a run's JSON file back and says how the run ended, and why as far as the file shows.
//!
//! Pure: text in, a [`Verdict`] out, as words for a person ([`Verdict::text`]) or as JSON (it
//! serialises). `lumap logs why`, `GET /lab/why` and a saved report all use this one reading,
//! so "check the logs" gives the same answer whoever asks. What the file cannot show is said
//! too ([`Verdict::cannot_tell`]): a verdict that guesses is worse than none.

use crate::watchdog::place;
use lumap_core::flight;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// How far back "the last events" reach, in milliseconds.
const LAST_MS: u64 = 60_000;
/// The most lines of last events kept.
const LAST_LINES: usize = 200;
/// Lines kept from just before the first error.
const BEFORE: usize = 5;
/// Heartbeats the load at the end is averaged over.
const LOAD_BEATS: usize = 10;
/// Other programs using this share of the processors or more starve lumap, in percent.
pub const STARVED_AT: f64 = 70.0;
/// A stuck lumap using this many processors or more is computing, not waiting.
const BUSY_CORES: f64 = 0.8;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// It wrote `run.ended`: closed by a person, or a command that finished.
    Clean,
    /// It wrote `run.ended`, saying something went wrong.
    EndedWithError,
    /// A thread panicked and the run ended there.
    Panic,
    /// lumap started itself again (a stuck live show, a lost graphics card).
    Restarted,
    /// A frame stood still and never came back, and then the run was ended from outside.
    HangThenKilled,
    /// No last words at all: killed, a power cut, or the system shut down.
    Killed,
    /// The run is still going.
    StillRunning,
    /// The file has nothing in it that can be read.
    Unknown,
}

impl Ending {
    /// The ending in a few words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Clean => "ended cleanly",
            Self::EndedWithError => "ended with an error",
            Self::Panic => "crashed (a panic)",
            Self::Restarted => "started itself again",
            Self::HangThenKilled => "hung, then was killed",
            Self::Killed => "was killed or lost power",
            Self::StillRunning => "is still running",
            Self::Unknown => "left nothing readable",
        }
    }
}

/// A panic, as the run wrote it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Panicked {
    /// When.
    pub at: String,
    /// The thread that panicked.
    pub thread: String,
    /// The file and line.
    pub place: String,
    /// The panic's message: the first line of what was written.
    pub message: String,
}

/// A frame that stood still.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hung {
    /// When it was noticed.
    pub at: String,
    /// The part of the frame it was in.
    pub part: String,
    /// How long it is known to have stood still, in seconds.
    pub seconds: f64,
    /// Whether the frame came back.
    pub came_back: bool,
    /// What every other thread said it was doing.
    pub threads: String,
    /// Processors lumap kept busy while it stood still (1.0 is one whole processor), when a
    /// heartbeat was written meanwhile.
    pub cores_busy: Option<f64>,
}

/// The first thing that went wrong.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trouble {
    /// When.
    pub at: String,
    /// Its event name.
    pub event: String,
    /// What it said.
    pub msg: String,
    /// The lines just before it.
    pub before: Vec<String>,
}

/// A part or a source that made frames slow.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Heavy {
    /// Its name.
    pub name: String,
    /// The most it took in one frame, in milliseconds.
    pub worst_ms: f64,
    /// In how many written slow frames it was named.
    pub times: u32,
}

/// The load over the run's last heartbeats.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoadSeen {
    /// How many heartbeats it is averaged over.
    pub heartbeats: usize,
    /// lumap's share of the machine's processors, in percent.
    pub lumap_cpu: f64,
    /// Everything else's share.
    pub others_cpu: f64,
    /// Memory lumap held at the end, in megabytes.
    pub lumap_mb: f64,
    /// Memory the machine had left at the end.
    pub free_mb: f64,
    /// The median frame time at the end, in milliseconds.
    pub frame_ms: f64,
}

/// The middle of a long run's log that was dropped to keep it small.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Middle {
    /// The time of the last line kept before the gap.
    pub from: String,
    /// The time of the first line kept after it.
    pub to: String,
    /// Bytes dropped, when the file says.
    pub bytes: Option<u64>,
    /// Lines dropped, when the file says.
    pub lines: Option<u64>,
}

impl Middle {
    /// How much is gone, in words.
    fn how_much(&self) -> String {
        match (self.lines, self.bytes) {
            (Some(lines), Some(bytes)) => format!(
                "{}, {}",
                counted(lines, "line", "lines"),
                super::capped::megabytes(bytes)
            ),
            _ => "an unknown number of lines".to_string(),
        }
    }
}

/// What a run's file shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    /// The run.
    pub run: String,
    /// How it ended.
    pub ending: Ending,
    /// The verdict in a sentence or two.
    pub summary: String,
    /// When its first event was written.
    pub started_at: Option<String>,
    /// When its last event was written.
    pub last_event_at: Option<String>,
    /// From the first to the last event, in seconds.
    pub lasted_s: f64,
    /// What the run was: version, kind, system, processors, memory, graphics card, show.
    pub about: Map<String, Value>,
    /// The panic, if there was one.
    pub panic: Option<Panicked>,
    /// The last hang, if there was one.
    pub hang: Option<Hung>,
    /// How many times a frame stood still.
    pub hangs: u32,
    /// The first error, and what came just before it.
    pub first_error: Option<Trouble>,
    /// Errors written.
    pub errors: u32,
    /// Warnings written.
    pub warnings: u32,
    /// Frames over their budget (written and passed over).
    pub slow_frames: u64,
    /// The parts of the frame that made frames slow, the worst first.
    pub slowest_parts: Vec<Heavy>,
    /// The sources that made frames slow, the worst first.
    pub slowest_sources: Vec<Heavy>,
    /// Pictures the projectors missed.
    pub missed_pictures: u64,
    /// The same by projector, as the last heartbeat that had any said it.
    pub missed_by: String,
    /// The load over the last heartbeats.
    pub load_at_end: Option<LoadSeen>,
    /// Other programs had most of the processors at the end.
    pub starved: bool,
    /// Lines the writer dropped.
    pub dropped_lines: u64,
    /// Lines of the file that are not JSON (a line cut off by the end, usually).
    pub unreadable_lines: u32,
    /// The middle of the log that was dropped to keep it small, when one was: the start and
    /// the end are kept.
    pub middle_dropped: Option<Middle>,
    /// The last minute's events (heartbeats left out), oldest first.
    pub last_events: Vec<String>,
    /// What this file cannot show.
    pub cannot_tell: Vec<String>,
}

fn text_of<'a>(line: &'a Map<String, Value>, key: &str) -> &'a str {
    line.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number_of(line: &Map<String, Value>, key: &str) -> f64 {
    line.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn ms_of(line: &Map<String, Value>) -> u64 {
    line.get("ms").and_then(Value::as_u64).unwrap_or(0)
}

/// One event in a line: its time of day, level, name and the first line of what it said.
fn short(line: &Map<String, Value>) -> String {
    let t = text_of(line, "t");
    let time = t.split('T').nth(1).unwrap_or(t).trim_end_matches('Z');
    let msg: String = text_of(line, "msg")
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();
    format!(
        "{time} {:<5} {} {msg}",
        text_of(line, "level"),
        text_of(line, "event")
    )
}

/// `n` and the word for it, one or many: `1 error`, `2 errors`. `n` is a number as written
/// (from the file, it may be `?`).
fn counted(n: impl std::fmt::Display, one: &str, many: &str) -> String {
    let n = n.to_string();
    if n == "1" {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn heavy_list(seen: BTreeMap<String, (f64, u32)>) -> Vec<Heavy> {
    let mut list: Vec<Heavy> = seen
        .into_iter()
        .map(|(name, (worst_ms, times))| Heavy {
            name,
            worst_ms,
            times,
        })
        .collect();
    list.sort_by(|a, b| {
        b.worst_ms
            .total_cmp(&a.worst_ms)
            .then_with(|| a.name.cmp(&b.name))
    });
    list.truncate(5);
    list
}

fn note(seen: &mut BTreeMap<String, (f64, u32)>, name: &str, ms: f64) {
    if name.is_empty() {
        return;
    }
    let slot = seen.entry(name.to_string()).or_insert((0.0, 0));
    slot.0 = slot.0.max(ms);
    slot.1 += 1;
}

/// The run id of the first readable line of a JSON file, and what kind of run it says it is.
pub fn kind_of(json: &str) -> Option<String> {
    json.lines()
        .take(50)
        .filter_map(|l| serde_json::from_str::<Map<String, Value>>(l).ok())
        .find(|l| text_of(l, "event") == flight::RUN_STARTED)
        .map(|l| text_of(&l, "kind").to_string())
}

/// Reads the JSON lines of run `run`. `alive` says that a process still holds the run's
/// marker: a run without last words is then still running, not dead.
#[allow(clippy::too_many_lines)]
pub fn verdict(run: &str, json: &str, alive: bool) -> Verdict {
    let mut unreadable_lines = 0_u32;
    let lines: Vec<Map<String, Value>> = json
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let read = serde_json::from_str::<Map<String, Value>>(l).ok();
            if read.is_none() {
                unreadable_lines += 1;
            }
            read
        })
        .collect();
    let last_ms = lines.last().map_or(0, ms_of);
    let mut about = Map::new();
    let mut ended: Option<&Map<String, Value>> = None;
    // Where the last `run.restarting` is: lumap started itself again only when nothing but
    // the ending follows it (a start that failed leaves the run going on).
    let mut restarting: Option<usize> = None;
    let mut panic = None;
    let mut hang: Option<(Hung, u64, f64)> = None;
    let mut hangs = 0_u32;
    let mut first_error = None;
    let (mut errors, mut warnings) = (0_u32, 0_u32);
    let mut slow_frames = 0_u64;
    let mut parts = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut missed_pictures = 0_u64;
    let mut missed_by = String::new();
    let mut dropped_lines = 0_u64;
    let mut middle_dropped = None;
    let mut beats: Vec<&Map<String, Value>> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let event = text_of(line, "event");
        match text_of(line, "level") {
            "ERROR" => errors += 1,
            "WARN" => warnings += 1,
            _ => {}
        }
        if text_of(line, "level") == "ERROR" && first_error.is_none() {
            let before: Vec<String> = lines[..i]
                .iter()
                .filter(|l| text_of(l, "event") != flight::HEARTBEAT)
                .map(short)
                .collect();
            first_error = Some(Trouble {
                at: text_of(line, "t").to_string(),
                event: event.to_string(),
                msg: text_of(line, "msg")
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                before: before[before.len().saturating_sub(BEFORE)..].to_vec(),
            });
        }
        match event {
            flight::RUN_STARTED | flight::RUN_MACHINE => {
                for key in [
                    "version",
                    "kind",
                    "os",
                    "arch",
                    "os_version",
                    "cpus",
                    "memory_mb",
                    "debug_build",
                ] {
                    if let Some(v) = line.get(key) {
                        about.insert(key.to_string(), v.clone());
                    }
                }
            }
            flight::RUN_GPU => {
                for key in ["adapter", "backend", "driver", "driver_info"] {
                    if let Some(v) = line.get(key) {
                        about.insert(format!("gpu_{key}"), v.clone());
                    }
                }
            }
            flight::SHOW_OPENED => {
                for key in ["show", "projectors", "surfaces", "sources"] {
                    if let Some(v) = line.get(key) {
                        about.insert(key.to_string(), v.clone());
                    }
                }
            }
            flight::RUN_ENDED => ended = Some(line),
            flight::RUN_RESTARTING => restarting = Some(i),
            flight::RUN_PANIC => {
                panic = Some(Panicked {
                    at: text_of(line, "t").to_string(),
                    thread: text_of(line, "panicked_thread").to_string(),
                    place: text_of(line, "place").to_string(),
                    message: text_of(line, "msg")
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                });
            }
            flight::RUN_HANG => {
                hangs += 1;
                let for_ms = number_of(line, "for_ms");
                hang = Some((
                    Hung {
                        at: text_of(line, "t").to_string(),
                        part: text_of(line, "part").to_string(),
                        seconds: for_ms / 1000.0,
                        came_back: false,
                        threads: text_of(line, "threads").to_string(),
                        cores_busy: None,
                    },
                    ms_of(line),
                    for_ms,
                ));
            }
            flight::RUN_HANG_ENDED => {
                if let Some((hung, _, _)) = hang.as_mut() {
                    hung.came_back = true;
                    hung.seconds = number_of(line, "lasted_ms") / 1000.0;
                }
            }
            flight::FRAME_SLOW => {
                slow_frames += 1 + line.get("passed_over").and_then(Value::as_u64).unwrap_or(0);
                note(
                    &mut parts,
                    text_of(line, "part"),
                    number_of(line, "part_ms"),
                );
                for n in 1..=3 {
                    note(
                        &mut sources,
                        text_of(line, &format!("source{n}")),
                        number_of(line, &format!("source{n}_ms")),
                    );
                }
            }
            flight::HEARTBEAT => {
                missed_pictures += line.get("missed").and_then(Value::as_u64).unwrap_or(0);
                let by = text_of(line, "missed_by");
                if !by.is_empty() {
                    missed_by = by.to_string();
                }
                beats.push(line);
            }
            flight::LOG_DROPPED => {
                dropped_lines += line.get("dropped").and_then(Value::as_u64).unwrap_or(0);
            }
            flight::LOG_MIDDLE_DROPPED => {
                middle_dropped = Some(Middle {
                    from: text_of(line, "from").to_string(),
                    to: text_of(line, "to").to_string(),
                    bytes: line.get("dropped_bytes").and_then(Value::as_u64),
                    lines: line.get("dropped_lines").and_then(Value::as_u64),
                });
            }
            _ => {}
        }
    }
    let restarted = restarting.is_some_and(|at| {
        lines[at + 1..].iter().all(|l| {
            matches!(
                text_of(l, "event"),
                flight::RUN_ENDED | flight::HEARTBEAT | flight::LOG_DROPPED
            )
        })
    });
    let cpus = about.get("cpus").and_then(Value::as_f64).unwrap_or(0.0);
    // A hang that never ended lasted until the file's last line; what lumap did meanwhile is
    // in the heartbeats written after it began.
    let mut open_hang = false;
    let hang = hang.map(|(mut hung, began_ms, for_ms)| {
        if !hung.came_back {
            open_hang = true;
            hung.seconds = (last_ms.saturating_sub(began_ms) as f64 + for_ms) / 1000.0;
        }
        let during: Vec<f64> = beats
            .iter()
            .filter(|b| ms_of(b) >= began_ms && !text_of(b, "stuck_part").is_empty())
            .map(|b| number_of(b, "cpu"))
            .collect();
        if !during.is_empty() && cpus > 0.0 {
            let cpu = during.iter().sum::<f64>() / during.len() as f64;
            hung.cores_busy = Some((cpu * cpus / 100.0 * 100.0).round() / 100.0);
        }
        hung
    });
    // The sampler saw a stuck frame at the very end even when the hang watch said nothing.
    let stuck_at_end = beats
        .last()
        .is_some_and(|b| !text_of(b, "stuck_part").is_empty());
    let ending = if lines.is_empty() {
        Ending::Unknown
    } else if let Some(end) = ended {
        if end.get("ok").and_then(Value::as_bool) == Some(false) {
            Ending::EndedWithError
        } else {
            Ending::Clean
        }
    } else if restarted {
        Ending::Restarted
    } else if panic.is_some() {
        Ending::Panic
    } else if alive {
        Ending::StillRunning
    } else if open_hang || stuck_at_end {
        Ending::HangThenKilled
    } else {
        Ending::Killed
    };
    let tail = &beats[beats.len().saturating_sub(LOAD_BEATS)..];
    let mean = |key: &str| tail.iter().map(|b| number_of(b, key)).sum::<f64>() / tail.len() as f64;
    let load_at_end = tail.last().map(|last| LoadSeen {
        heartbeats: tail.len(),
        lumap_cpu: mean("cpu").round(),
        others_cpu: mean("others_cpu").round(),
        lumap_mb: number_of(last, "mem_mb"),
        free_mb: number_of(last, "free_mb"),
        frame_ms: number_of(last, "frame_ms"),
    });
    let starved = load_at_end
        .as_ref()
        .is_some_and(|l| l.others_cpu >= STARVED_AT);
    let last_events: Vec<String> = lines
        .iter()
        .filter(|l| {
            text_of(l, "event") != flight::HEARTBEAT && last_ms.saturating_sub(ms_of(l)) <= LAST_MS
        })
        .map(short)
        .collect();
    let last_events = last_events[last_events.len().saturating_sub(LAST_LINES)..].to_vec();
    let mut verdict = Verdict {
        run: run.to_string(),
        ending,
        summary: String::new(),
        started_at: lines.first().map(|l| text_of(l, "t").to_string()),
        last_event_at: lines.last().map(|l| text_of(l, "t").to_string()),
        lasted_s: last_ms as f64 / 1000.0,
        about,
        panic,
        hang,
        hangs,
        first_error,
        errors,
        warnings,
        slow_frames,
        slowest_parts: heavy_list(parts),
        slowest_sources: heavy_list(sources),
        missed_pictures,
        missed_by,
        load_at_end,
        starved,
        dropped_lines,
        unreadable_lines,
        middle_dropped,
        last_events,
        cannot_tell: Vec::new(),
    };
    verdict.summary = verdict.sum_up(stuck_at_end);
    verdict.cannot_tell = verdict.gaps(beats.is_empty());
    verdict
}

impl Verdict {
    /// The verdict in a sentence or two.
    fn sum_up(&self, stuck_at_end: bool) -> String {
        let at = self.last_event_at.as_deref().unwrap_or("an unknown time");
        let mut said = match self.ending {
            Ending::Clean => format!("The run ended cleanly at {at}."),
            Ending::EndedWithError => format!(
                "The run ended by itself at {at}, saying something went wrong: {}",
                self.last_events.last().map_or("", String::as_str)
            ),
            Ending::Panic => match &self.panic {
                Some(p) => format!(
                    "The run crashed at {}: thread '{}' panicked at {}: {}",
                    p.at, p.thread, p.place, p.message
                ),
                None => "The run crashed.".to_string(),
            },
            Ending::Restarted => format!(
                "lumap started itself again at {at} and ended this run: {}",
                self.last_events.last().map_or("", String::as_str)
            ),
            Ending::HangThenKilled => match &self.hang {
                Some(h) if !h.came_back => format!(
                    "The run hung: lumap stood still {} from {} for at least {:.0} s, never \
                     came back, and the run was ended from outside (its last line is at {at}).",
                    place(&h.part),
                    h.at,
                    h.seconds
                ),
                _ => format!(
                    "The run hung: its last heartbeat, at {at}, shows a frame standing still, \
                     and then the run was ended from outside."
                ),
            },
            Ending::Killed => format!(
                "The run stopped without a word after {at}: no panic, no hang, no ending. It \
                 was killed, lost power, or the system shut down."
            ),
            Ending::StillRunning => format!("The run is still going; its last line is at {at}."),
            Ending::Unknown => "The file has no line that can be read.".to_string(),
        };
        if let Some(h) = self.hang.as_ref().filter(|h| !h.came_back) {
            match h.cores_busy {
                Some(cores) if cores >= BUSY_CORES => {
                    let _ = write!(
                        said,
                        " While it stood still lumap kept {cores:.1} processors busy: it was \
                         computing, not waiting."
                    );
                }
                Some(cores) => {
                    let _ = write!(
                        said,
                        " While it stood still lumap used {cores:.1} processors: it was waiting \
                         for something outside its own work (a driver, a device, a lock, the disk)."
                    );
                }
                None => {}
            }
        } else if stuck_at_end && self.ending == Ending::HangThenKilled {
            said.push_str(" The hang watch itself wrote nothing.");
        }
        if let Some(m) = &self.middle_dropped {
            let _ = write!(
                said,
                " The log keeps how the run started, from {}, and how it ended, up to {at}; the \
                 middle is missing: {} written between {} and {} were dropped to keep the file \
                 small.",
                self.started_at.as_deref().unwrap_or("?"),
                m.how_much(),
                m.from,
                m.to
            );
        }
        if self.starved {
            if let Some(load) = &self.load_at_end {
                let _ = write!(
                    said,
                    " Other programs used {:.0} % of the processors at the end (lumap {:.0} %): \
                     lumap was short of processor.",
                    load.others_cpu, load.lumap_cpu
                );
            }
        }
        said
    }

    /// What this file cannot show.
    fn gaps(&self, no_heartbeat: bool) -> Vec<String> {
        let mut gaps = Vec::new();
        match self.ending {
            Ending::Killed | Ending::HangThenKilled => gaps.push(
                "Who or what ended the run: a kill, a power cut and a system shutdown look the \
                 same from inside. The system's own event log may say (on Windows: Event Viewer, \
                 Windows Logs, Application, sources 'Application Hang' and 'Application Error')."
                    .to_string(),
            ),
            Ending::Panic => {
                gaps.push("Nothing after the panic: a release build ends at once.".to_string());
            }
            _ => {}
        }
        if self.hang.is_some() {
            gaps.push(
                "What the stuck frame was waiting for inside its part: lumap cannot read another \
                 thread's stack. The part and what the other threads said are all there is."
                    .to_string(),
            );
        }
        if no_heartbeat {
            gaps.push(
                "The machine's load and the frame times: this run wrote no heartbeat (a \
                 command, not the app, or a run that died in its first second)."
                    .to_string(),
            );
        }
        if self.dropped_lines > 0 {
            gaps.push(format!(
                "What {} said: the writer could not keep up.",
                counted(self.dropped_lines, "dropped line", "dropped lines")
            ));
        }
        if let Some(m) = &self.middle_dropped {
            gaps.push(format!(
                "What happened between {} and {}: the middle of this long run's log ({}) was \
                 dropped to keep it small. The errors, warnings and slow frames counted here are \
                 those of the start and the end only.",
                m.from,
                m.to,
                m.how_much()
            ));
        }
        if self.unreadable_lines > 0 {
            gaps.push(format!(
                "What {} said (a line cut off when the run died, usually).",
                counted(self.unreadable_lines, "unreadable line", "unreadable lines")
            ));
        }
        gaps
    }

    /// The verdict as words for a person.
    #[allow(clippy::too_many_lines)]
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Run {}: {}", self.run, self.ending.words());
        let _ = writeln!(out, "{}", self.summary);
        let _ = writeln!(out);
        let about = |key: &str| {
            self.about.get(key).map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
        };
        let _ = write!(
            out,
            "What ran: lumap {} ({}) on {}, {}",
            about("version").unwrap_or_else(|| "?".into()),
            about("kind").unwrap_or_else(|| "?".into()),
            about("os_version")
                .filter(|v| !v.is_empty())
                .or_else(|| about("os"))
                .unwrap_or_else(|| "?".into()),
            counted(
                about("cpus").unwrap_or_else(|| "?".into()),
                "processor",
                "processors"
            ),
        );
        if let Some(memory) = about("memory_mb") {
            let _ = write!(out, ", {memory} MB of memory");
        }
        let _ = writeln!(out);
        if let Some(gpu) = about("gpu_adapter") {
            let _ = writeln!(
                out,
                "Graphics: {gpu} ({})",
                about("gpu_backend").unwrap_or_default()
            );
        }
        if let Some(show) = about("show") {
            let _ = writeln!(
                out,
                "Show: {show} ({}, {})",
                counted(
                    about("projectors").unwrap_or_default(),
                    "projector",
                    "projectors"
                ),
                counted(about("sources").unwrap_or_default(), "source", "sources")
            );
        }
        let _ = writeln!(
            out,
            "From {} to {} ({:.0} s); {}, {}",
            self.started_at.as_deref().unwrap_or("?"),
            self.last_event_at.as_deref().unwrap_or("?"),
            self.lasted_s,
            counted(self.errors, "error", "errors"),
            counted(self.warnings, "warning", "warnings")
        );
        if let Some(m) = &self.middle_dropped {
            let _ = writeln!(
                out,
                "Missing middle: from {} to {} ({}), dropped to keep the log small",
                m.from,
                m.to,
                m.how_much()
            );
        }
        if let Some(h) = &self.hang {
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "Hang ({} in this run): at {} {}, {:.1} s, {}",
                self.hangs,
                h.at,
                place(&h.part),
                h.seconds,
                if h.came_back {
                    "then it came back"
                } else {
                    "it never came back"
                }
            );
            if !h.threads.is_empty() {
                let _ = writeln!(out, "  The other threads: {}", h.threads);
            }
        }
        if let Some(e) = &self.first_error {
            let _ = writeln!(out);
            let _ = writeln!(out, "First error: {} {} {}", e.at, e.event, e.msg);
            for line in &e.before {
                let _ = writeln!(out, "  before it: {line}");
            }
        }
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "Speed: {}, {}{}",
            counted(self.slow_frames, "slow frame", "slow frames"),
            counted(self.missed_pictures, "missed picture", "missed pictures"),
            if self.missed_by.is_empty() {
                String::new()
            } else {
                format!(" ({})", self.missed_by)
            }
        );
        let named = |list: &[Heavy]| {
            list.iter()
                .map(|h| {
                    format!(
                        "{} {:.0} ms ({})",
                        h.name,
                        h.worst_ms,
                        counted(h.times, "time", "times")
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.slowest_parts.is_empty() {
            let _ = writeln!(out, "  Slowest parts: {}", named(&self.slowest_parts));
        }
        if !self.slowest_sources.is_empty() {
            let _ = writeln!(out, "  Slowest sources: {}", named(&self.slowest_sources));
        }
        if let Some(load) = &self.load_at_end {
            let _ = writeln!(
                out,
                "Load at the end (last {}): lumap {:.0} % of the processors, everything \
                 else {:.0} %{}; lumap held {:.0} MB, {:.0} MB free; a frame took {:.1} ms",
                counted(load.heartbeats, "heartbeat", "heartbeats"),
                load.lumap_cpu,
                load.others_cpu,
                if self.starved {
                    " (lumap was short of processor)"
                } else {
                    ""
                },
                load.lumap_mb,
                load.free_mb,
                load.frame_ms
            );
        }
        if !self.last_events.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "The last minute ({}):",
                counted(self.last_events.len(), "event", "events")
            );
            for line in &self.last_events {
                let _ = writeln!(out, "  {line}");
            }
        }
        if !self.cannot_tell.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(out, "What this file cannot tell:");
            for gap in &self.cannot_tell {
                let _ = writeln!(out, "  - {gap}");
            }
        }
        out
    }
}
