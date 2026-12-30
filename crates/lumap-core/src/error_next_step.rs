//! Structured, actionable refusals for the lab API, MCP tools, and phone remote.
//!
//! Every refusal carries `error`, `code`, `because`, `fix`, and optional `retry_after_ms`,
//! keeping backwards compatibility with older clients that read only `error`. Contains the
//! canonical table of the twenty most common refusals, a Levenshtein nearest-name helper for
//! typos (top 3 matches), a phone-safe sentence formatter (never exposes machine codes), and a
//! markdown table helper so `docs/developers/lab.md` stays in sync with the code.

use serde::{Deserialize, Serialize};

/// Whether a refusal can be fixed automatically by a request or requires a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixOwner {
    /// An assistant or client can send the suggested request directly.
    Request,
    /// Only a person in the room can fix it (never names a fake HTTP route).
    Person,
}

/// Structured refusal payload matching `{"error", "code", "because", "fix", "retry_after_ms"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextStepError {
    /// Plain sentence stating what was refused.
    pub error: String,
    /// Stable `snake_case` machine code (never shown on the phone remote).
    pub code: String,
    /// Plain sentence explaining why it was refused.
    pub because: String,
    /// Exact request to send or human step to ask for.
    pub fix: String,
    /// Optional backoff hint in milliseconds when waiting helps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

impl NextStepError {
    /// Formats a plain sentence for the phone remote (`error` + `because`, never `code`).
    #[must_use]
    pub fn phone_sentence(&self) -> String {
        format!("{} {}", self.error.trim(), self.because.trim())
            .trim()
            .to_string()
    }

    /// Formats a combined line suitable for MCP/lab text output.
    #[must_use]
    pub fn full_message(&self) -> String {
        format!(
            "{} {} Fix: {}",
            self.error.trim(),
            self.because.trim(),
            self.fix.trim()
        )
    }
}

/// One canonical entry in the twenty-refusal catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefusalSpec {
    /// Machine code.
    pub code: &'static str,
    /// Default plain `error` line.
    pub error: &'static str,
    /// Default plain `because` line.
    pub because: &'static str,
    /// Default actionable `fix` line (route or human step).
    pub fix: &'static str,
    /// Whether fixed by a request or by a person.
    pub owner: FixOwner,
    /// Optional suggested retry wait in milliseconds.
    pub retry_after_ms: Option<u64>,
}

/// Canonical table of the twenty refusals encountered most often by lab, MCP, and phone clients.
pub const COMMON_REFUSALS: [RefusalSpec; 20] = [
    RefusalSpec {
        code: "window_not_open",
        error: "The projector window is not open.",
        because: "Nothing can be shown or measured without an open output window.",
        fix: "Open it: POST /lab/open_window, or press F10 in lumap.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "camera_asleep",
        error: "The camera is asleep.",
        because: "No fresh pictures are arriving from the phone or webcam.",
        fix: "Ask the person to wake the phone.",
        owner: FixOwner::Person,
        retry_after_ms: Some(3000),
    },
    RefusalSpec {
        code: "no_camera",
        error: "No camera is connected.",
        because: "This step needs a live camera view of the room.",
        fix: "Ask the person to connect or pick a camera under Rig.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "camera_consent_needed",
        error: "Camera access has not been allowed.",
        because: "lumap waits for a person to allow camera use before reading pictures.",
        fix: "Ask the person to allow the camera under Rig > Camera.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "scan_waiting_advice",
        error: "The scan is waiting for confirmation.",
        because: "lumap paused to show advice before taking the next photos.",
        fix: "Send POST /lab/scan_control with {\"action\": \"accept\"}.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "scan_running",
        error: "A room scan is already running.",
        because: "Two scans cannot use the projector and camera at the same time.",
        fix: "Wait for GET /lab/state to leave scanning, or send POST /lab/scan_control with {\"action\": \"cancel\"}.",
        owner: FixOwner::Request,
        retry_after_ms: Some(1500),
    },
    RefusalSpec {
        code: "show_running",
        error: "A live show is running right now.",
        because: "Editing or scanning is paused so the audience sees only the show.",
        fix: "Wait until the current run ends, or ask the person to stop live mode.",
        owner: FixOwner::Request,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "blackout_active",
        error: "Blackout is turned on.",
        because: "All projector outputs are held black for safety or a cue break.",
        fix: "Send POST /lab/blackout with {\"on\": false} when ready to light the wall.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_surface",
        error: "That surface name was not found.",
        because: "No surface in the open show matches that name.",
        fix: "Check GET /lab/state?brief=1 and pick one of the listed surface names.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_source",
        error: "That source name was not found.",
        because: "No source in the open show matches that name.",
        fix: "Check GET /lab/state?brief=1 and pick one of the listed source names.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_cue",
        error: "That cue was not found.",
        because: "No cue in the open show matches that id or name.",
        fix: "Read the cue list from GET /lab/state and pick a listed cue.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_output",
        error: "That projector output was not found.",
        because: "No projector in this show matches that id or name.",
        fix: "Read the outputs list from GET /lab/state and pick a listed projector.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "surface_locked",
        error: "That surface is locked.",
        because: "A locked surface cannot be moved, reshaped, or deleted.",
        fix: "Unlock it first, or ask the person to press L with the surface selected.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "no_scan_yet",
        error: "This projector has no room scan yet.",
        because: "This effect or check needs geometry from a scan.",
        fix: "Ask the person to run a room scan under Rig > Scan.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "paused",
        error: "Remote control is paused.",
        because: "The person paused incoming control requests.",
        fix: "Ask the person to resume control in lumap.",
        owner: FixOwner::Person,
        retry_after_ms: Some(3000),
    },
    RefusalSpec {
        code: "unauthorized",
        error: "Access was refused.",
        because: "The request did not carry a valid Bearer token.",
        fix: "Send the header Authorization: Bearer <token> using the current token.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "wrong_profile",
        error: "This client does not have permission for that action.",
        because: "The token's access profile is narrower than this route needs.",
        fix: "Ask the person to pick a wider profile on the connect card.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "hands_disabled",
        error: "Hand following is turned off.",
        because: "The person switched hand signs off for this room.",
        fix: "Ask the person to switch Hands back on in lumap.",
        owner: FixOwner::Person,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "invalid_value",
        error: "That value is out of range or unreadable.",
        because: "The request sent a number, name, or type this setting does not accept.",
        fix: "Send a valid finite value inside the setting's allowed range.",
        owner: FixOwner::Request,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "busy_retry",
        error: "lumap is busy finishing the previous step.",
        because: "The requested action cannot overlap with work already in flight.",
        fix: "Wait briefly and send the same request again.",
        owner: FixOwner::Request,
        retry_after_ms: Some(500),
    },
];

/// Looks up a canonical [`RefusalSpec`] by machine code and builds a [`NextStepError`].
#[must_use]
pub fn error_for_code(code: &str) -> Option<NextStepError> {
    COMMON_REFUSALS
        .iter()
        .find(|spec| spec.code == code)
        .map(NextStepError::from_spec)
}

impl NextStepError {
    /// Builds a [`NextStepError`] directly from a [`RefusalSpec`].
    #[must_use]
    pub fn from_spec(spec: &RefusalSpec) -> Self {
        Self {
            error: spec.error.to_string(),
            code: spec.code.to_string(),
            because: spec.because.to_string(),
            fix: spec.fix.to_string(),
            retry_after_ms: spec.retry_after_ms,
        }
    }

    /// Builds an unknown-name error embedding up to three closest matching names.
    #[must_use]
    pub fn unknown_name(code: &str, kind: &str, wanted: &str, candidates: &[&str]) -> Self {
        let near = nearest_names(wanted, candidates, 3);
        let fix = if near.is_empty() {
            format!("Check GET /lab/state?brief=1 and pick a listed {kind}.")
        } else {
            format!(
                "Try one of these nearest {kind} names: {}.",
                near.join(", ")
            )
        };
        Self {
            error: format!("Unknown {kind} '{wanted}'."),
            code: code.to_string(),
            because: format!("No {kind} in the open show matches '{wanted}'."),
            fix,
            retry_after_ms: None,
        }
    }
}

/// Returns up to `limit` candidate names closest to `query` using case-insensitive edit distance.
#[must_use]
pub fn nearest_names(query: &str, candidates: &[&str], limit: usize) -> Vec<String> {
    let q = query.trim().to_ascii_lowercase();
    let mut scored: Vec<(usize, String)> = candidates
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| (edit_distance(&q, &s.to_ascii_lowercase()), s.to_string()))
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(limit).map(|(_, s)| s).collect()
}

/// Renders the twenty-refusal catalog as a markdown table matching `docs/developers/lab.md`.
#[must_use]
pub fn refusal_table_markdown() -> String {
    use std::fmt::Write as _;

    let mut out = String::from("| Code | Error | Because | Fix |\n| --- | --- | --- | --- |\n");
    for s in COMMON_REFUSALS {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} |",
            s.code, s.error, s.because, s.fix
        );
    }
    out
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut cur = vec![0usize; b_chars.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b_chars.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_refusals_have_unique_codes_fixes_and_no_em_dashes() {
        assert_eq!(COMMON_REFUSALS.len(), 20);
        let mut seen = std::collections::BTreeSet::new();
        for s in COMMON_REFUSALS {
            assert!(seen.insert(s.code), "duplicate code {}", s.code);
            assert!(!s.error.is_empty());
            assert!(!s.because.is_empty());
            assert!(!s.fix.is_empty());
            assert!(!s.error.contains('\u{2014}'));
            assert!(!s.because.contains('\u{2014}'));
            assert!(!s.fix.contains('\u{2014}'));
            if s.owner == FixOwner::Person {
                assert!(
                    !s.fix.contains("/lab/"),
                    "human fix {} should not name a route",
                    s.code
                );
            }
        }
    }

    #[test]
    fn json_round_trip_keeps_old_error_field_and_new_fields() {
        let err =
            error_for_code("window_not_open").unwrap_or_else(|| panic!("expected window_not_open"));
        let json = serde_json::to_string(&err).unwrap_or_else(|e| panic!("encode: {e}"));
        let val: serde_json::Value =
            serde_json::from_str(&json).unwrap_or_else(|e| panic!("parse: {e}"));
        assert_eq!(
            val.get("error").and_then(|v| v.as_str()),
            Some("The projector window is not open.")
        );
        assert_eq!(
            val.get("code").and_then(|v| v.as_str()),
            Some("window_not_open")
        );
        assert!(val.get("because").is_some());
        assert!(val.get("fix").is_some());
        assert!(val.get("retry_after_ms").is_none());
    }

    #[test]
    fn phone_sentence_hides_machine_code() {
        let err =
            error_for_code("camera_asleep").unwrap_or_else(|| panic!("expected camera_asleep"));
        let sentence = err.phone_sentence();
        assert!(sentence.contains("camera is asleep"));
        assert!(!sentence.contains("camera_asleep"));
    }

    #[test]
    fn unknown_name_suggests_up_to_three_nearest_names() {
        let err = NextStepError::unknown_name(
            "unknown_surface",
            "surface",
            "Dor",
            &["Left wall", "Door", "Door frame", "Floor", "Shelf"],
        );
        assert!(err.fix.contains("Door"));
        assert!(err.fix.contains("Floor"));
        assert!(!err.fix.contains("Left wall"));
    }

    #[test]
    fn markdown_table_lists_every_refusal_code() {
        let table = refusal_table_markdown();
        for s in COMMON_REFUSALS {
            assert!(
                table.contains(s.code),
                "missing {} from markdown table",
                s.code
            );
        }
    }
}
