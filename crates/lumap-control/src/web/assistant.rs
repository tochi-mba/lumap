//! Phone remote AI Assistant chat, streamed progress feed, and mobile Approve/Skip routes
//! (`assistant-phone-chat`).

use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
struct AskBody {
    prompt: String,
}

#[derive(Debug, Deserialize)]
struct ApproveBody {
    id: String,
    allow: bool,
}

/// Validates `POST /remote/ask` JSON body and returns the trimmed prompt.
pub(super) fn parse_ask_prompt(body: &str) -> Result<String, String> {
    let b: AskBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let trimmed = b.prompt.trim().to_string();
    if trimmed.is_empty() {
        return Err("prompt must not be empty".into());
    }
    Ok(trimmed)
}

/// Validates `POST /remote/assistant/approve` JSON body and returns `(id, allow)`.
pub(super) fn parse_approve(body: &str) -> Result<(String, bool), String> {
    let b: ApproveBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let id = b.id.trim().to_string();
    if id.is_empty() {
        return Err("id must not be empty".into());
    }
    Ok((id, b.allow))
}

/// Builds the `GET /remote/assistant?since=N` JSON response from the current state snapshot.
pub(super) fn assistant_reply(
    value: Option<&Value>,
    query: Option<&str>,
) -> (u16, &'static str, String) {
    let mut since = 0_u64;
    if let Some(q) = query {
        for pair in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k == "since" {
                since = match v.parse::<u64>() {
                    Ok(n) => n,
                    Err(_) => {
                        return (
                            400,
                            "application/json",
                            r#"{"error":"since must be an unsigned integer"}"#.into(),
                        );
                    }
                };
            } else {
                return (
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", format!("unknown parameter {k}")),
                );
            }
        }
    }

    let Some(val) = value else {
        let empty = json!({
            "running": false,
            "read_only": false,
            "cost_usd": 0.0,
            "max_budget_usd": 1.0,
            "latest_seq": 0,
            "events": [],
            "pending_approval": Value::Null,
            "last_summary": Value::Null,
            "last_error": Value::Null
        });
        return (
            200,
            "application/json",
            serde_json::to_string(&empty).unwrap_or_else(|_| "{}".into()),
        );
    };

    if since == 0 {
        return (
            200,
            "application/json",
            serde_json::to_string(val).unwrap_or_else(|_| "{}".into()),
        );
    }

    let filtered: Vec<Value> = val
        .get("events")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter(|ev| ev.get("seq").and_then(Value::as_u64) > Some(since))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let mut out = val.clone();
    if let Some(obj) = out.as_object_mut() {
        obj.insert("events".into(), Value::Array(filtered));
    }
    (
        200,
        "application/json",
        serde_json::to_string(&out).unwrap_or_else(|_| "{}".into()),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::web::{commands, route, RemoteCommand, RemoteState, PAGE, PAGE_ASK_JS};
    use serde_json::json;

    #[test]
    fn phone_assistant_routes_and_html_ask_tab_work() {
        assert!(PAGE.contains("data-tab=\"ask\""));
        for path in [
            "/remote/ask",
            "/remote/assistant/approve",
            "/remote/assistant/stop",
            "/remote/assistant/undo",
        ] {
            assert!(PAGE_ASK_JS.contains(path), "the Ask tab never calls {path}");
        }
        for id in [
            "ask-stop",
            "ask-undo",
            "ask-busy",
            "ask-readonly",
            "ask-budget",
            "ask-approval-photo",
            "ask-chips",
            "ask-voice",
        ] {
            assert!(PAGE.contains(&format!("id=\"{id}\"")), "missing #{id}");
        }

        let snap = RemoteState {
            assistant: Some(json!({
                "running": true,
                "latest_seq": 2,
                "events": [
                    { "seq": 1, "kind": "step", "title": "Scan", "detail": "Checking" },
                    { "seq": 2, "kind": "step", "title": "Fit", "detail": "2 surfaces" }
                ],
                "pending_approval": { "id": "req-1", "action": "apply", "summary": "Snap door", "uses_photo": false }
            })),
            ..RemoteState::default()
        };

        let (st, _, empty_err) = route("POST", "/remote/ask", r#"{"prompt":"   "}"#, &snap);
        assert_eq!(st, 400);
        assert!(empty_err.contains("empty"));

        let (st, _, ok_ask) = route(
            "POST",
            "/remote/ask",
            r#"{"prompt":"Align the door"}"#,
            &snap,
        );
        assert_eq!(st, 200);
        assert!(ok_ask.contains("true"));
        assert_eq!(
            commands("POST", "/remote/ask", r#"{"prompt":"Align the door"}"#),
            vec![RemoteCommand::AssistantAsk("Align the door".into())]
        );

        let (st, _, ok_app) = route(
            "POST",
            "/remote/assistant/approve",
            r#"{"id":"req-1","allow":true}"#,
            &snap,
        );
        assert_eq!(st, 200);
        assert!(ok_app.contains("true"));
        assert_eq!(
            commands(
                "POST",
                "/remote/assistant/approve",
                r#"{"id":"req-1","allow":false}"#
            ),
            // The answer goes on with who gave it: the full link with no paired phone.
            vec![RemoteCommand::Asked {
                asker: lumap_core::companion::rights::CompanionAsker::OutsideAi,
                who: None,
                command: Box::new(RemoteCommand::AssistantApprove {
                    id: "req-1".into(),
                    allow: false
                }),
            }]
        );

        let (st, _, filtered_body) = route("GET", "/remote/assistant?since=1", "", &snap);
        assert_eq!(st, 200);
        let parsed: serde_json::Value = serde_json::from_str(&filtered_body).unwrap();
        let evs = parsed["events"].as_array().unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0]["seq"], 2);
    }
}
