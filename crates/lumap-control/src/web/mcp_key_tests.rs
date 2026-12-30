//! What an outside AI may do over MCP is the key it holds: each profile's key gets exactly its
//! tools, a `?profile=` may ask for less and never more, and no phone-remote token (the owner's
//! included) opens the endpoint. Proved over the real socket.

use super::*;
use crate::mcp::{tool_list, McpProfile};

const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
const PROFILES: [McpProfile; 3] = [McpProfile::Companion, McpProfile::Show, McpProfile::Studio];

fn names(tools: &Value) -> Vec<String> {
    let mut out: Vec<String> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    out.sort();
    out
}

/// The tools `path` lists for `key`, or the refusal's status and text.
fn listed(addr: SocketAddr, path: &str, key: &str) -> Result<Vec<String>, (u16, String)> {
    let (status, _, text) = http(addr, "POST", path, &bearer(key), LIST);
    if status != 200 {
        return Err((status, text));
    }
    let reply: Value = serde_json::from_str(&text).unwrap();
    Ok(names(&reply["result"]["tools"]))
}

#[test]
fn each_mcp_key_gets_exactly_the_tools_of_its_profile() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Keys", 1.0));
    for profile in PROFILES {
        let key = server.mcp_token(profile);
        let want = names(&tool_list(profile));
        assert_eq!(
            listed(addr, "/api/companion/mcp", &key).unwrap(),
            want,
            "{profile:?} without ?profile="
        );
        let named = format!("/api/companion/mcp?profile={}", profile.as_str());
        assert_eq!(listed(addr, &named, &key).unwrap(), want, "{profile:?}");
        // Query-string tokens are restricted to GET / browser entry; MCP requires headers.
        let in_query = format!("/api/companion/mcp?token={key}");
        assert_eq!(
            http(addr, "POST", &in_query, "", LIST).0,
            401,
            "{profile:?} must reject ?token= on MCP"
        );
    }
    assert!(
        names(&tool_list(McpProfile::Companion)).len() < names(&tool_list(McpProfile::Show)).len()
    );
    assert!(
        names(&tool_list(McpProfile::Show)).len() < names(&tool_list(McpProfile::Studio)).len()
    );
}

#[test]
fn a_key_may_ask_for_less_and_is_refused_more() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Keys", 1.0));
    for keyed in PROFILES {
        let key = server.mcp_token(keyed);
        for asked in PROFILES {
            let path = format!("/api/companion/mcp?profile={}", asked.as_str());
            let got = listed(addr, &path, &key);
            if keyed.covers(asked) {
                assert_eq!(
                    got.unwrap(),
                    names(&tool_list(asked)),
                    "{keyed:?} asks {asked:?}"
                );
            } else {
                let (status, why) = got.unwrap_err();
                assert_eq!(status, 403, "{keyed:?} asks {asked:?}: {why}");
                assert!(why.contains("allows only"), "{why}");
            }
        }
    }
    // A companion key cannot run a show command by naming it either.
    let call = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lumap_go_cue","arguments":{}}}"#;
    let companion = bearer(&server.mcp_token(McpProfile::Companion));
    let (status, _, text) = http(addr, "POST", "/api/companion/mcp", &companion, call);
    assert_eq!(status, 200, "{text}");
    assert!(text.contains("isError") || text.contains("error"), "{text}");
    assert!(
        server.drain().is_empty(),
        "the companion key ran a show command"
    );
    assert_eq!(
        listed(
            addr,
            "/api/companion/mcp?profile=root",
            &server.mcp_token(McpProfile::Studio)
        )
        .unwrap_err()
        .0,
        400
    );
}

#[test]
fn no_phone_token_opens_the_mcp_server_and_no_mcp_key_opens_the_remote() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Keys", 1.0));
    // The owner's full token is the phone remote's, not an AI's: refused, whatever it asks.
    for path in ["/api/companion/mcp", "/api/companion/mcp?profile=studio"] {
        let (status, why) = listed(addr, path, &server.token()).unwrap_err();
        assert_eq!(status, 403, "{path}: {why}");
        assert!(why.contains("Connect AI"), "{why}");
    }
    for role in RemoteRole::SCOPED {
        let token = server.role_token(role);
        assert_eq!(
            listed(addr, "/api/companion/mcp", &token).unwrap_err().0,
            403,
            "{role:?}"
        );
    }
    assert_eq!(
        listed(addr, "/api/companion/mcp", "nope").unwrap_err().0,
        401
    );
    // An AI's key reaches the MCP endpoint and nothing else.
    let studio = bearer(&server.mcp_token(McpProfile::Studio));
    assert_eq!(http(addr, "GET", "/api/state", &studio, "").0, 401);
    assert_eq!(http(addr, "POST", "/api/cue/go", &studio, "{}").0, 401);
    assert_eq!(http(addr, "GET", "/api/companion/mcp", &studio, "").0, 403);
    assert!(server.drain().is_empty());
}

#[test]
fn revoking_an_mcp_assistant_refuses_its_old_key_immediately() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Keys", 1.0));
    let old_key = server.mcp_token(McpProfile::Show);

    // Calling the endpoint records the connected assistant with what it may do.
    let (status, _, _) = http(
        addr,
        "POST",
        "/api/companion/mcp",
        &format!("{}X-Lumap-Lab-Client: Claude\r\n", bearer(&old_key)),
        LIST,
    );
    assert_eq!(status, 200);
    let assistants = server.mcp_assistants();
    assert_eq!(assistants.len(), 1);
    assert_eq!(assistants[0].client, "Claude");
    assert_eq!(assistants[0].profile, McpProfile::Show);
    assert!(assistants[0].may_do.contains("live-safe"));

    // Revoking the assistant rotates its key and removes it from the active roster.
    let id = assistants[0].id.clone();
    let new_key = server.revoke_mcp_assistant(&id).unwrap().unwrap();
    assert_ne!(new_key, old_key);
    assert!(server.mcp_assistants().is_empty());
    assert!(server.revoke_mcp_assistant(&id).unwrap().is_none());

    // The very next request with the revoked key is refused with 401.
    let (status, _) = listed(addr, "/api/companion/mcp", &old_key).unwrap_err();
    assert_eq!(status, 401, "revoked key was still accepted");

    // The fresh key works when copied again.
    assert!(listed(addr, "/api/companion/mcp", &new_key).is_ok());

    // Other profiles' keys are unaffected.
    let companion_key = server.mcp_token(McpProfile::Companion);
    assert!(listed(addr, "/api/companion/mcp", &companion_key).is_ok());
}

#[test]
fn revoking_an_assistant_that_downgraded_profile_rotates_its_keyed_profile() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Downgraded", 1.0));
    let studio_key = server.mcp_token(McpProfile::Studio);
    let companion_key = server.mcp_token(McpProfile::Companion);

    // Caller presents its Studio key but requests the narrower `?profile=companion`.
    let (status, _, _) = http(
        addr,
        "POST",
        "/api/companion/mcp?profile=companion",
        &format!("{}X-Lumap-Lab-Client: Cursor\r\n", bearer(&studio_key)),
        LIST,
    );
    assert_eq!(status, 200);
    let assistants = server.mcp_assistants();
    assert_eq!(assistants.len(), 1);
    assert_eq!(assistants[0].client, "Cursor");
    assert_eq!(assistants[0].profile, McpProfile::Studio);

    // Revoking this assistant must rotate the Studio key, leaving the Companion key working.
    let id = assistants[0].id.clone();
    let new_studio = server.revoke_mcp_assistant(&id).unwrap().unwrap();
    assert_ne!(new_studio, studio_key);
    assert_eq!(
        listed(addr, "/api/companion/mcp", &studio_key)
            .unwrap_err()
            .0,
        401
    );
    assert!(listed(addr, "/api/companion/mcp", &companion_key).is_ok());
}

#[test]
fn pausing_mcp_stops_mutating_calls_and_allows_reads() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Pause", 1.0));
    let key = server.mcp_token(McpProfile::Studio);
    let auth = bearer(&key);

    assert!(!server.mcp_paused());
    server.set_mcp_paused(true);
    assert!(server.mcp_paused());

    // Read-only methods and read tools still succeed while paused.
    assert_eq!(http(addr, "POST", "/api/companion/mcp", &auth, LIST).0, 200);
    let read_state = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"companion_state","arguments":{}}}"#;
    assert_eq!(
        http(addr, "POST", "/api/companion/mcp", &auth, read_state).0,
        200
    );
    let read_query = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"lumap_query_state","arguments":{}}}"#;
    assert_eq!(
        http(addr, "POST", "/api/companion/mcp", &auth, read_query).0,
        200
    );

    // Mutating companion and studio calls are refused with 423 and queue nothing.
    let mutate_say = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"companion_say","arguments":{"text":"hello"}}}"#;
    let (status, _, text) = http(addr, "POST", "/api/companion/mcp", &auth, mutate_say);
    assert_eq!(status, 423, "{text}");
    assert!(text.contains("Paused at the editor"), "{text}");

    let mutate_cue = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"lumap_toggle_blackout","arguments":{}}}"#;
    let (status, _, text) = http(addr, "POST", "/api/companion/mcp", &auth, mutate_cue);
    assert_eq!(status, 423, "{text}");
    assert!(text.contains("Paused at the editor"), "{text}");
    assert!(
        server.drain().is_empty(),
        "paused MCP queued a mutating command"
    );

    // Resuming lets mutating calls proceed again.
    server.set_mcp_paused(false);
    let (status, _, text) = http(addr, "POST", "/api/companion/mcp", &auth, mutate_say);
    assert_eq!(status, 200, "{text}");
    assert!(!server.drain().is_empty());
}
