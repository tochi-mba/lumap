//! Reads a run's file back whole: its head, then one line for the middle that was dropped (when
//! one was), then its newest parts in order ([`super::capped`] writes them).
//!
//! What is gone is worked out from the part files alone, never from the head's own
//! `log.middle_dropped` lines: a crash between deleting a part and writing that line leaves the
//! head behind the truth, and the oldest part on disk always says how much of the tail came
//! before it. The head's lines about the gap and the parts' first lines are left out of what is
//! read back, and the one line about the gap is made afresh.

use super::capped::time_of;
use super::runs::Run;
use lumap_core::flight;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// True for a line that is the event `event`. The event is a fixed field, written unescaped,
/// so the words cannot be hidden inside another field's text.
fn is_event(line: &str, event: &str) -> bool {
    line.contains(&format!("\"event\":\"{event}\""))
}

fn object(line: &str) -> Option<Map<String, Value>> {
    serde_json::from_str(line).ok()
}

/// The `t` of a JSON line: read off its start as lumap writes it, else from the whole object.
fn time(line: &str) -> String {
    if line.starts_with("{\"t\":\"") {
        return time_of(line).to_string();
    }
    object(line)
        .and_then(|o| o.get("t")?.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// A file's text, however it is spelled.
fn read(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The texts of the parts that can be read, with their numbers.
fn read_parts(parts: &[(u32, PathBuf)]) -> Vec<(u32, String)> {
    parts
        .iter()
        .filter_map(|(n, p)| read(p).map(|text| (*n, text)))
        .collect()
}

/// The run's JSON lines, head and parts together (see the module's words). None when it has no
/// JSON file.
pub fn json_of(run: &Run) -> Option<Result<String, String>> {
    let path = run.json.as_deref()?;
    Some(
        read(path)
            .map(|head| json(&run.id, &head, &read_parts(&run.json_parts)))
            .ok_or_else(|| format!("cannot read {}", path.display())),
    )
}

/// The run's text lines, head and parts one after the other (the head's own lines say where
/// the middle was dropped). None when it has no text file.
pub fn text_of(run: &Run) -> Option<String> {
    let mut all = read(run.text.as_deref()?)?;
    for (_, part) in read_parts(&run.text_parts) {
        if !all.is_empty() && !all.ends_with('\n') {
            all.push('\n');
        }
        all.push_str(&part);
    }
    Some(all)
}

/// The head `head` of run `run` and its `parts` (number and text, oldest first) as one file.
pub fn json(run: &str, head: &str, parts: &[(u32, String)]) -> String {
    let mut out =
        String::with_capacity(head.len() + parts.iter().map(|p| p.1.len()).sum::<usize>());
    let mut last = None;
    for line in head.lines() {
        if is_event(line, flight::LOG_MIDDLE_DROPPED) {
            continue;
        }
        if !line.trim().is_empty() {
            last = Some(line);
        }
        out.push_str(line);
        out.push('\n');
    }
    if let Some(gap) = gap(run, last, parts) {
        out.push_str(&gap);
        out.push('\n');
    }
    for (_, part) in parts {
        for line in part.lines().filter(|l| !is_event(l, flight::LOG_PART)) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The line about the middle that is gone, when the oldest part on disk says one is: its first
/// line counts what came before it, or (when that line never reached the disk) its number is
/// not the first.
fn gap(run: &str, head_last: Option<&str>, parts: &[(u32, String)]) -> Option<String> {
    let (n, oldest) = parts.first()?;
    let header = oldest
        .lines()
        .next()
        .filter(|l| is_event(l, flight::LOG_PART))
        .and_then(object);
    let count = |key: &str| header.as_ref().and_then(|h| h.get(key)?.as_u64());
    let (bytes, lines) = (count("before_bytes"), count("before_lines"));
    let gone = match bytes {
        Some(b) => b > 0,
        None => *n > 1,
    };
    if !gone {
        return None;
    }
    let from = head_last.map(time).unwrap_or_default();
    let to = parts
        .iter()
        .flat_map(|(_, text)| text.lines())
        .find(|l| !l.trim().is_empty() && !is_event(l, flight::LOG_PART) && object(l).is_some())
        .map(time)
        .unwrap_or_default();
    let last = head_last.and_then(object);
    let field = |key: &str| {
        last.as_ref()
            .and_then(|l| l.get(key).cloned())
            .unwrap_or_else(|| Value::from(0))
    };
    let how_much = match (lines, bytes) {
        (Some(lines), Some(bytes)) => {
            format!("{lines} lines ({})", super::capped::megabytes(bytes))
        }
        _ => "an unknown number of lines".to_string(),
    };
    Some(
        json!({
            "t": from,
            "run": run,
            "ms": field("ms"),
            "frame": field("frame"),
            "level": "INFO",
            "part": "lumap::logging",
            "thread": "lumap-log",
            "event": flight::LOG_MIDDLE_DROPPED,
            "msg": format!(
                "the middle of this run's log was dropped to keep it small: {how_much} written \
                 between {from} and {to} are gone"
            ),
            "from": from,
            "to": to,
            "dropped_bytes": bytes,
            "dropped_lines": lines,
        })
        .to_string(),
    )
}
