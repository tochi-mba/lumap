//! Structured refusal payloads, nearest-name suggestions, and brief state summaries for the lab
//! and MCP error paths.
//!
//! Every classified refusal serializes to JSON with:
//! `{"error", "code", "because", "fix", "retry_after_ms"}`.
//! Old clients can continue reading `"error"` alone while newer assistants can inspect `"code"`,
//! `"because"`, `"fix"` (a ready `POST /lab/act` action, HTTP route descriptor, or `ask_person`
//! instruction), and `"retry_after_ms"`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Structured explanation of a refused lab or MCP request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefusalDetail {
    /// One plain-English sentence saying what failed.
    pub error: String,
    /// Stable `snake_case` refusal code from [`catalog`].
    pub code: String,
    /// One plain-English sentence saying why it was refused.
    pub because: String,
    /// Ready action JSON for `POST /lab/act`, HTTP route descriptor, or `{"ask_person": "..."}`.
    pub fix: Value,
    /// Optional delay in milliseconds before retrying the request.
    pub retry_after_ms: Option<u64>,
}

impl RefusalDetail {
    /// Converts this refusal into its wire JSON object:
    /// `{"error", "code", "because", "fix", "retry_after_ms"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "error": self.error,
            "code": self.code,
            "because": self.because,
            "fix": self.fix,
            "retry_after_ms": self.retry_after_ms,
        })
    }

    /// Returns a copy with `nearest` candidate names attached inside `fix` when non-empty.
    #[must_use]
    pub fn with_nearest(mut self, nearest: Vec<String>) -> Self {
        if !nearest.is_empty() {
            if let Some(obj) = self.fix.as_object_mut() {
                obj.insert("nearest".into(), nearest.into());
            }
        }
        self
    }
}

/// Static definition of a known refusal code and its default recovery hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefusalSpec {
    /// Stable `snake_case` refusal code.
    pub code: &'static str,
    /// Default HTTP status for this refusal.
    pub status: u16,
    /// One plain-English sentence explaining why this refusal occurs.
    pub because: &'static str,
    /// Ready JSON template for `fix`.
    pub fix_json: &'static str,
    /// Optional wait hint in milliseconds before retrying.
    pub retry_after_ms: Option<u64>,
}

const SPECS: &[RefusalSpec] = &[
    RefusalSpec {
        code: "unauthorized",
        status: 401,
        because: "The request is missing a valid X-Lumap-Lab session token.",
        fix_json: r#"{"method":"GET","path":"/lab/ping","note":"read session.json for the current X-Lumap-Lab token"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "forbidden_origin",
        status: 403,
        because: "Browser requests carrying an Origin header are blocked for security.",
        fix_json: r#"{"ask_person":"send the request from a local script without an Origin header"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "forbidden_host",
        status: 403,
        because: "Only loopback Host headers matching the bound port are accepted.",
        fix_json: r#"{"method":"GET","path":"/lab/ping","host":"127.0.0.1:7414"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "paused_at_editor",
        status: 423,
        because: "The operator paused lab automation from the editor Lab pill.",
        fix_json: r#"{"ask_person":"ask the person at the editor to click Resume on the Lab pill"}"#,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "operator_busy",
        status: 409,
        because: "The person at the editor is interacting with the UI or has a dialog open.",
        fix_json: r#"{"method":"GET","path":"/lab/rig"}"#,
        retry_after_ms: Some(1500),
    },
    RefusalSpec {
        code: "window_not_open",
        status: 409,
        because: "A projector frame can only be captured while its output window is open.",
        fix_json: r#"{"do":"open_window"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "no_camera",
        status: 409,
        because: "No camera is configured or connected for this show.",
        fix_json: r#"{"method":"GET","path":"/lab/camera.json"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "camera_asleep",
        status: 503,
        because: "The camera did not send a live room picture in time (for example, a phone screen went to sleep).",
        fix_json: r#"{"ask_person":"wake the phone or open the camera app"}"#,
        retry_after_ms: Some(3000),
    },
    RefusalSpec {
        code: "camera_frozen",
        status: 503,
        because: "The camera is repeating identical frames instead of sending fresh video.",
        fix_json: r#"{"ask_person":"restart the camera stream or check the camera cable"}"#,
        retry_after_ms: Some(3000),
    },
    RefusalSpec {
        code: "camera_needs_restart",
        status: 503,
        because: "The camera stopped streaming live frames and cannot recover on its own.",
        fix_json: r#"{"ask_person":"turn the camera off and back on (remove and reinsert the battery if needed)"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "camera_busy",
        status: 409,
        because: "The camera is held busy so photos, scans, and recordings are temporarily paused.",
        fix_json: r#"{"do":"camera","busy":false}"#,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "scan_waiting_advice",
        status: 409,
        because: "A room scan is paused waiting for confirmation or adjustment advice.",
        fix_json: r#"{"do":"scan_control","verb":"accept"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "scan_already_running",
        status: 409,
        because: "A room scan or wall check already owns the projectors and camera.",
        fix_json: r#"{"method":"GET","path":"/lab/rig"}"#,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "show_running",
        status: 409,
        because: "Show mode or a running show prevents destructive edits while the wall is live.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1","wait_until":"run is null or live is false"}"#,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "unknown_surface",
        status: 404,
        because: "No surface in the current show matches that id or name.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_projector",
        status: 404,
        because: "No projector output in the current show matches that id.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_cue",
        status: 404,
        because: "No cue in the current show matches that request.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_look",
        status: 404,
        because: "No built-in look matches that name.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "unknown_param",
        status: 400,
        because: "No parameter in the current show matches that address.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "nothing_to_undo",
        status: 409,
        because: "There are no steps available on the undo or redo stack.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "go_guard_held",
        status: 409,
        because: "The GO guard is holding the next cue to prevent accidental double-triggers.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: Some(1000),
    },
    RefusalSpec {
        code: "manual_override",
        status: 409,
        because: "Manual ambient takeover is active, so rules leave the scene alone.",
        fix_json: r#"{"do":"ambient","hold":false}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "no_show_file",
        status: 409,
        because: "The current show has not been saved to a file path yet.",
        fix_json: r#"{"do":"save","path":"show.lumap"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "stopped_at_editor",
        status: 409,
        because: "The person at the editor clicked Stop on the active lab task.",
        fix_json: r#"{"ask_person":"confirm with the person at the editor before running again"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "bad_request",
        status: 400,
        because: "The request syntax, query parameter, id, or JSON body was invalid.",
        fix_json: r#"{"method":"GET","path":"/lab/state?brief=1"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "not_found",
        status: 404,
        because: "No lab endpoint exists at that path.",
        fix_json: r#"{"method":"GET","path":"/lab/ping"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "method_not_allowed",
        status: 405,
        because: "That endpoint requires a different HTTP method.",
        fix_json: r#"{"method":"GET","path":"/lab/ping"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "body_too_large",
        status: 413,
        because: "The request body exceeded the server size limit.",
        fix_json: r#"{"method":"POST","path":"/lab/act","note":"split the request into smaller bodies"}"#,
        retry_after_ms: None,
    },
    RefusalSpec {
        code: "timeout",
        status: 504,
        because: "The app did not respond before the request timeout expired.",
        fix_json: r#"{"method":"GET","path":"/lab/ping"}"#,
        retry_after_ms: Some(1000),
    },
    RefusalSpec {
        code: "lab_shutting_down",
        status: 503,
        because: "The lab server is shutting down and cannot serve new requests.",
        fix_json: r#"{"ask_person":"restart lumap with --lab"}"#,
        retry_after_ms: Some(2000),
    },
    RefusalSpec {
        code: "request_dropped",
        status: 500,
        because: "The app dropped the pending request before sending a reply.",
        fix_json: r#"{"method":"GET","path":"/lab/ping"}"#,
        retry_after_ms: Some(500),
    },
    RefusalSpec {
        code: "mcp_timeout",
        status: 504,
        because: "The editor did not execute the MCP bus command within 3 seconds.",
        fix_json: r#"{"method":"GET","path":"/lab/ping"}"#,
        retry_after_ms: Some(1000),
    },
    RefusalSpec {
        code: "mcp_profile_forbidden",
        status: 403,
        because: "The active MCP capability profile does not expose that tool.",
        fix_json: r#"{"ask_person":"restart the MCP server with the show or studio profile"}"#,
        retry_after_ms: None,
    },
];

/// Returns the full catalog of structured refusal specifications.
pub fn catalog() -> &'static [RefusalSpec] {
    SPECS
}

fn find_spec(code: &str) -> Option<&'static RefusalSpec> {
    SPECS.iter().find(|spec| spec.code == code)
}

fn detail_from_spec(
    spec: &RefusalSpec,
    message: &str,
    fix_override: Option<Value>,
) -> RefusalDetail {
    let fix = fix_override.unwrap_or_else(|| {
        serde_json::from_str::<Value>(spec.fix_json)
            .unwrap_or_else(|_| json!({ "method": "GET", "path": "/lab/ping" }))
    });
    RefusalDetail {
        error: message.to_string(),
        code: spec.code.to_string(),
        because: spec.because.to_string(),
        fix,
        retry_after_ms: spec.retry_after_ms,
    }
}

/// Classifies a lab or MCP error message into a [`RefusalDetail`] when it matches a known code.
///
/// Returns `None` for unrecognized free-form error messages so callers can preserve exact legacy
/// `{"error": message}` payloads when no catalog entry applies.
#[allow(clippy::too_many_lines)]
pub fn classify_error(status: u16, message: &str) -> Option<RefusalDetail> {
    let lower = message.to_ascii_lowercase();

    if status == 401 || lower.contains("x-lumap-lab") {
        return find_spec("unauthorized").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("origin header") {
        return find_spec("forbidden_origin").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("host header") {
        return find_spec("forbidden_host").map(|s| detail_from_spec(s, message, None));
    }
    if status == 423 || lower.contains("paused at the editor") {
        return find_spec("paused_at_editor").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("stopped at the editor") {
        return find_spec("stopped_at_editor").map(|s| detail_from_spec(s, message, None));
    }
    if status == 413 || lower.contains("request bodies are limited") {
        return find_spec("body_too_large").map(|s| detail_from_spec(s, message, None));
    }
    if let Some((path, want)) = message
        .split_once(" answers ")
        .and_then(|(path, rest)| rest.split_once(", not ").map(|(want, _)| (path, want)))
    {
        return find_spec("method_not_allowed")
            .map(|s| detail_from_spec(s, message, Some(json!({ "method": want, "path": path }))));
    }
    if lower.starts_with("no lab endpoint ") {
        return find_spec("not_found").map(|s| detail_from_spec(s, message, None));
    }
    if let Some(id) = message
        .strip_prefix("Projector ")
        .and_then(|s| s.strip_suffix("'s window is not open."))
    {
        return find_spec("window_not_open").map(|s| {
            detail_from_spec(
                s,
                message,
                Some(json!({ "do": "open_window", "projector": id })),
            )
        });
    }
    if lower.contains("window is not open") {
        return find_spec("window_not_open").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("needs_restart") || lower.contains("battery out") {
        return find_spec("camera_needs_restart").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("camera is frozen") || lower.contains("identical frames") {
        return find_spec("camera_frozen").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("sent no picture")
        || lower.contains("camera is asleep")
        || lower.contains("no fresh picture")
        || lower.contains("wake the phone")
    {
        return find_spec("camera_asleep").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("camera is busy") {
        return find_spec("camera_busy").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("no camera") {
        return find_spec("no_camera").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("waiting for advice") || lower.contains("waiting for confirmation") {
        return find_spec("scan_waiting_advice").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("scan is already running") || lower.contains("checking the wall") {
        return find_spec("scan_already_running").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("manual override active") {
        return find_spec("manual_override").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("go guard") {
        return find_spec("go_guard_held").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("leave show mode") || lower.contains("show is running") {
        return find_spec("show_running").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("no file yet") {
        return find_spec("no_show_file").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("nothing to undo") || lower.contains("nothing to redo") {
        return find_spec("nothing_to_undo").map(|s| detail_from_spec(s, message, None));
    }
    if message.starts_with("No surface ") || lower.contains("unknown surface") {
        return find_spec("unknown_surface").map(|s| detail_from_spec(s, message, None));
    }
    if message.starts_with("No projector ")
        || message.starts_with("Unknown output ")
        || lower.contains("unknown projector")
    {
        return find_spec("unknown_projector").map(|s| detail_from_spec(s, message, None));
    }
    if message.starts_with("No cue ") || message == "No next cue" {
        return find_spec("unknown_cue").map(|s| detail_from_spec(s, message, None));
    }
    if message.starts_with("Unknown look ") {
        return find_spec("unknown_look").map(|s| detail_from_spec(s, message, None));
    }
    if message.starts_with("Unknown parameter ") {
        return find_spec("unknown_param").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("person at the editor") || lower.contains("dragging") {
        return find_spec("operator_busy").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("shutting down") {
        return find_spec("lab_shutting_down").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("dropped the request") {
        return find_spec("request_dropped").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("within 3 seconds") {
        return find_spec("mcp_timeout").map(|s| detail_from_spec(s, message, None));
    }
    if lower.contains("mcp profile") {
        return find_spec("mcp_profile_forbidden").map(|s| detail_from_spec(s, message, None));
    }
    if status == 504 || lower.contains("did not answer within") {
        return find_spec("timeout").map(|s| detail_from_spec(s, message, None));
    }
    if status == 400
        || lower.starts_with("bad json:")
        || lower.starts_with("bad ")
        || lower.contains("cannot read the request body")
        || lower.contains("paths may not contain")
        || lower.contains("takes no query parameter")
    {
        return find_spec("bad_request").map(|s| detail_from_spec(s, message, None));
    }
    None
}

/// Returns up to `limit` candidate names closest to `needle` (case-insensitive).
///
/// Candidates that share a prefix or substring with `needle` rank ahead of pure edit-distance
/// matches so typos and partial names both produce useful suggestions.
pub fn nearest_names(needle: &str, candidates: &[&str], limit: usize) -> Vec<String> {
    if limit == 0 || candidates.is_empty() {
        return Vec::new();
    }
    let query = needle.trim().to_ascii_lowercase();
    let mut ranked: Vec<(usize, usize, &str)> = candidates
        .iter()
        .filter(|c| !c.is_empty())
        .map(|&cand| {
            let lower = cand.to_ascii_lowercase();
            let dist = levenshtein(&query, &lower);
            let bonus = if query.is_empty() {
                2
            } else if lower.starts_with(&query) || query.starts_with(&lower) {
                0
            } else if lower.contains(&query) || query.contains(&lower) {
                1
            } else {
                2
            };
            (bonus, dist, cand)
        })
        .collect();
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(b.2))
    });
    let mut out = Vec::with_capacity(limit.min(ranked.len()));
    for (_, _, name) in ranked {
        if !out
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(name))
        {
            out.push(name.to_string());
            if out.len() == limit {
                break;
            }
        }
    }
    out
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];
    for (i, ac) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

/// Compacts a full `GET /lab/state` JSON object into a concise one-screen summary for
/// `GET /lab/state?brief=1`.
pub fn brief_state(state: &Value) -> Value {
    let projectors = state["projectors"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|p| {
                    json!({
                        "id": p["id"],
                        "size": p["size"],
                        "window_open": p["window_open"],
                        "scanned": p["scan"].is_object()
                            && p["scan"]["loading"] != true
                            && p["scan"]["error"].is_null(),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let surfaces = state["surfaces"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|s| {
                    json!({
                        "id": s["id"],
                        "projector": s["projector"],
                        "content": s["content"],
                        "visible": s["visible"],
                        "locked": s["locked"],
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let cues = state["cues"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|c| {
                    json!({
                        "id": c["id"],
                        "name": c["name"],
                        "running": c["running"],
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let content_count = state["content"].as_array().map_or(0, Vec::len);
    json!({
        "brief": true,
        "version": state["version"],
        "home": state["home"],
        "step": state["step"],
        "show": state["show"],
        "live": state["live"],
        "blackout": state["blackout"],
        "master": state["master"],
        "status": state["status"],
        "paused": state["paused"],
        "counting_down": state["counting_down"],
        "scan_running": state["scan_running"],
        "scan_outcome": state["scan_outcome"],
        "camera_busy": state["camera_busy"],
        "camera": {
            "state": state["camera"]["status"]["state"],
            "chosen": state["camera"]["chosen"],
        },
        "camera_moved": state["camera_moved"],
        "run": state["run"],
        "fps": state["fps"],
        "busy": state["busy"],
        "projectors": projectors,
        "surfaces": surfaces,
        "content_count": content_count,
        "cues": cues,
        "more": "GET /lab/state for full details",
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_code_has_a_non_empty_fix_and_because() {
        assert!(catalog().len() >= 20);
        for spec in catalog() {
            assert!(!spec.code.is_empty(), "empty code");
            assert!(
                !spec.because.is_empty(),
                "missing because for {}",
                spec.code
            );
            let fix: Value = serde_json::from_str(spec.fix_json)
                .unwrap_or_else(|e| panic!("invalid fix JSON for {}: {e}", spec.code));
            let obj = fix
                .as_object()
                .unwrap_or_else(|| panic!("fix for {} must be an object", spec.code));
            assert!(!obj.is_empty(), "empty fix for {}", spec.code);
        }
    }

    #[test]
    fn classifies_common_refusals_with_ready_fixes() {
        let win = classify_error(409, "Projector left's window is not open.").unwrap();
        assert_eq!(win.code, "window_not_open");
        assert_eq!(win.fix, json!({ "do": "open_window", "projector": "left" }));

        let cam = classify_error(503, "camera 1 has sent no picture").unwrap();
        assert_eq!(cam.code, "camera_asleep");
        assert_eq!(cam.retry_after_ms, Some(3000));
        assert!(cam.fix["ask_person"]
            .as_str()
            .unwrap()
            .contains("wake the phone"));

        let scan = classify_error(409, "Scan is waiting for advice").unwrap();
        assert_eq!(scan.code, "scan_waiting_advice");
        assert_eq!(scan.fix, json!({ "do": "scan_control", "verb": "accept" }));

        let live = classify_error(409, "Leave show mode to change the surfaces.").unwrap();
        assert_eq!(live.code, "show_running");
        assert!(live.retry_after_ms.is_some());

        let method = classify_error(405, "/lab/act answers POST, not GET").unwrap();
        assert_eq!(method.code, "method_not_allowed");
        assert_eq!(method.fix, json!({ "method": "POST", "path": "/lab/act" }));

        let cue = classify_error(404, "No cue c9").unwrap();
        assert_eq!(cue.code, "unknown_cue");

        let paused = classify_error(423, "Paused at the editor").unwrap();
        assert_eq!(paused.code, "paused_at_editor");

        let mcp = classify_error(504, "lumap did not answer within 3 seconds: busy.").unwrap();
        assert_eq!(mcp.code, "mcp_timeout");

        let wire = win.to_json();
        for key in ["error", "code", "because", "fix", "retry_after_ms"] {
            assert!(wire.get(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn nearest_names_ranks_closest_three() {
        let pool = ["left_wall", "right_wall", "ceiling", "bookshelf", "door"];
        let got = nearest_names("left_wal", &pool, 3);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], "left_wall");

        let partial = nearest_names("wall", &pool, 3);
        assert!(partial.contains(&"left_wall".to_string()));
        assert!(partial.contains(&"right_wall".to_string()));
    }

    #[test]
    fn brief_state_compacts_full_state_to_one_screen() {
        let full = json!({
            "version": "0.16.0",
            "home": false,
            "step": { "number": 2, "label": "Map" },
            "show": { "name": "Demo", "path": null, "dirty": false },
            "live": false,
            "blackout": false,
            "master": 1.0,
            "status": "Ready",
            "paused": false,
            "counting_down": null,
            "scan_running": false,
            "scan_outcome": "done",
            "camera_busy": false,
            "camera": { "chosen": "cam1", "status": { "state": "on" } },
            "camera_moved": null,
            "run": null,
            "fps": 60.0,
            "busy": false,
            "projectors": [{ "id": "wall", "size": [1920, 1080], "window_open": true, "scan": { "coverage": 0.9 } }],
            "surfaces": [{ "id": "poster", "projector": "wall", "content": "art", "visible": true, "locked": false, "points": [[0,0]] }],
            "content": [{ "id": "art" }, { "id": "film" }],
            "cues": [{ "id": "c1", "name": "Opening", "running": true, "fade": 2.0 }],
            "automations": { "huge": true },
        });
        let brief = brief_state(&full);
        assert_eq!(brief["brief"], true);
        assert_eq!(brief["content_count"], 2);
        assert_eq!(brief["projectors"][0]["scanned"], true);
        assert!(brief["surfaces"][0].get("points").is_none());
        assert!(brief.get("automations").is_none());
    }

    #[test]
    fn docs_lab_md_lists_every_catalog_code() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("developers")
            .join("lab.md");
        let doc = std::fs::read_to_string(&path).unwrap();
        for spec in catalog() {
            let needle = format!("| `{}` |", spec.code);
            assert!(
                doc.contains(&needle),
                "docs/developers/lab.md is missing refusal table row for {}",
                spec.code
            );
        }
    }
}
