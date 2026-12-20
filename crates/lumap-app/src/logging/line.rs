//! One event, and the two lines it becomes: text for a person, a JSON object for a reader that
//! is a program. The fields and their order are fixed (see `docs/developers/logs.md`).

use log::Level;
use serde_json::Value;
use std::fmt::Write as _;
use std::time::SystemTime;

/// The fixed fields of a JSON line, in the order they are written. A key-value with one of
/// these names is written as `x_<name>`.
pub const FIELDS: [&str; 9] = [
    "t", "run", "ms", "frame", "level", "part", "thread", "event", "msg",
];

/// Everything one event says.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// When, by the wall clock.
    pub time: SystemTime,
    /// Milliseconds since the run began, by a clock that never jumps.
    pub ms: u64,
    /// The frame the app was in (0 before the first).
    pub frame: u64,
    /// How bad it is.
    pub level: Level,
    /// The module that wrote it.
    pub target: String,
    /// The thread that wrote it.
    pub thread: String,
    /// The event's name, one of `lumap_core::flight::EVENTS`.
    pub event: String,
    /// The sentence for a person.
    pub msg: String,
    /// Whatever else the event carries, in the order it was given.
    pub kv: Vec<(String, Value)>,
}

impl Entry {
    /// The part of lumap the event belongs to: a `part` key-value when the event names one
    /// (a part of the frame), otherwise the module.
    fn part(&self) -> &str {
        self.kv
            .iter()
            .find(|(k, _)| k == "part")
            .and_then(|(_, v)| v.as_str())
            .unwrap_or(&self.target)
    }

    /// The line of the text file: time, level, thread, module, sentence, and for a named event
    /// its name and key-values in braces.
    pub fn text(&self) -> String {
        let mut line = format!(
            "{} {:<5} [{}] {}: {}",
            super::timestamp(self.time),
            self.level,
            self.thread,
            self.target,
            self.msg,
        );
        if self.event != lumap_core::flight::LOG {
            let _ = write!(line, " {{{}", self.event);
            for (k, v) in &self.kv {
                match v {
                    Value::String(s) => {
                        let _ = write!(line, " {k}={s}");
                    }
                    other => {
                        let _ = write!(line, " {k}={other}");
                    }
                }
            }
            line.push('}');
        }
        line
    }

    /// The line of the JSON file: one object, the fixed fields first.
    pub fn json(&self, run: &str) -> String {
        let mut line = String::with_capacity(160 + self.msg.len());
        let _ = write!(
            line,
            "{{\"t\":{},\"run\":{},\"ms\":{},\"frame\":{},\"level\":{},\"part\":{},\"thread\":{},\"event\":{},\"msg\":{}",
            quoted(&super::timestamp(self.time)),
            quoted(run),
            self.ms,
            self.frame,
            quoted(self.level.as_str()),
            quoted(self.part()),
            quoted(&self.thread),
            quoted(&self.event),
            quoted(&self.msg),
        );
        for (k, v) in &self.kv {
            if k == "part" && v.is_string() {
                continue;
            }
            let key = if FIELDS.contains(&k.as_str()) {
                format!("x_{k}")
            } else {
                k.clone()
            };
            let _ = write!(line, ",{}:{v}", quoted(&key));
        }
        line.push('}');
        line
    }
}

/// `s` as a JSON string.
fn quoted(s: &str) -> String {
    Value::String(s.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn entry() -> Entry {
        Entry {
            time: UNIX_EPOCH + Duration::from_millis(1_793_398_970_123),
            ms: 61_250,
            frame: 3600,
            level: Level::Warn,
            target: "lumap::editor::frame".into(),
            thread: "main".into(),
            event: "frame.slow".into(),
            msg: "a frame took 52 ms: \"Aurora\" is heavy".into(),
            kv: vec![
                ("part".into(), Value::String("the show".into())),
                ("ms".into(), serde_json::json!(52.5)),
                ("source1".into(), Value::String("Aurora".into())),
                ("on_air".into(), Value::Bool(true)),
            ],
        }
    }

    #[test]
    fn a_json_line_has_the_fixed_fields_first_and_reads_back() {
        let line = entry().json("20261030-222250-41");
        assert!(
            line.starts_with(
                "{\"t\":\"2026-10-30T22:22:50.123Z\",\"run\":\"20261030-222250-41\",\"ms\":61250,\
                 \"frame\":3600,\"level\":\"WARN\",\"part\":\"the show\",\"thread\":\"main\",\
                 \"event\":\"frame.slow\",\"msg\":"
            ),
            "{line}"
        );
        assert!(!line.contains('\n'));
        let Ok(Value::Object(read)) = serde_json::from_str::<Value>(&line) else {
            panic!("not an object: {line}");
        };
        assert_eq!(read["msg"], "a frame took 52 ms: \"Aurora\" is heavy");
        // A key-value named like a fixed field is kept, under another name.
        assert_eq!(read["ms"], 61_250);
        assert_eq!(read["x_ms"], 52.5);
        assert_eq!(read["source1"], "Aurora");
        assert_eq!(read["on_air"], true);
        assert_eq!(read.len(), FIELDS.len() + 3);
    }

    #[test]
    fn free_text_keeps_the_old_line_and_an_event_adds_its_name_and_values() {
        let mut plain = entry();
        plain.event = "log".into();
        plain.kv.clear();
        plain.msg = "two\nlines".into();
        assert_eq!(
            plain.text(),
            "2026-10-30T22:22:50.123Z WARN  [main] lumap::editor::frame: two\nlines"
        );
        let json = plain.json("r");
        assert!(json.contains("\"part\":\"lumap::editor::frame\""), "{json}");
        assert!(json.contains("two\\nlines"), "{json}");
        assert!(!json.contains('\n'));
        let text = entry().text();
        assert!(
            text.ends_with("{frame.slow part=the show ms=52.5 source1=Aurora on_air=true}"),
            "{text}"
        );
    }
}
