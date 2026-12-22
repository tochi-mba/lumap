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
        // The key may also travel in the query, as the Cursor set-up carries it.
        let in_query = format!("/api/companion/mcp?token={key}");
        assert_eq!(
            http(addr, "POST", &in_query, "", LIST).0,
            200,
            "{profile:?}"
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
        let (status, why) = listed(addr, path, server.token()).unwrap_err();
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

const SAY: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"companion_say","arguments":{"text":"hello"}}}"#;
const GO: &str = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"lumap_go_cue","arguments":{}}}"#;

/// What a tool call with `key` is answered: the status, whether the tool refused, and its words.
fn called(addr: SocketAddr, key: &str, call: &str) -> (u16, bool, String) {
    let (status, _, text) = http(addr, "POST", "/api/companion/mcp", &bearer(key), call);
    let reply: Value = serde_json::from_str(&text).unwrap_or_default();
    let refused = reply["result"]["isError"] == true;
    let said = reply["result"]["content"][0]["text"].as_str();
    (status, refused, said.unwrap_or(&text).to_string())
}

/// Without the gate the call below lands in the editor's queue, paused or not.
#[test]
fn while_paused_an_ai_may_read_and_changes_nothing_then_or_later() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Pause", 1.0));
    let key = server.mcp_token(McpProfile::Studio);
    server.set_mcp_paused(true);
    for call in [SAY, GO] {
        let (status, refused, said) = called(addr, &key, call);
        assert_eq!((status, refused), (200, true), "{said}");
        assert!(said.contains("Paused at the editor"), "{said}");
        assert!(!said.contains(&key));
    }
    assert!(server.drain().is_empty());
    assert!(
        listed(addr, "/api/companion/mcp", &key).is_ok(),
        "it may read"
    );
    assert!(
        !server.recent_view_request(60),
        "no new picture is asked for: it could open the camera"
    );
    server.set_mcp_paused(false);
    assert!(server.drain().is_empty(), "nothing of it came back");
    assert!(!called(addr, &key, SAY).1);
    assert_eq!(server.drain().len(), 1, "after Resume it works again");
}

/// Without the drop, Resume would run both: they were accepted before Pause was pressed.
#[test]
fn what_an_ai_sent_before_pause_is_dropped_and_answered() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Pause", 1.0));
    let (companion, studio) = (
        server.mcp_token(McpProfile::Companion),
        server.mcp_token(McpProfile::Studio),
    );
    assert!(!called(addr, &companion, SAY).1);
    // This one waits for the editor, which never runs it.
    let waits = std::thread::spawn(move || called(addr, &studio, GO));
    let used = |p: McpProfile| {
        let seen = server.mcp_seen();
        seen.iter().any(|m| m.profile == p && m.used.is_some())
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while !used(McpProfile::Studio) {
        assert!(Instant::now() < deadline, "the call never came");
        std::thread::sleep(Duration::from_millis(2));
    }
    server.set_mcp_paused(true);
    server.set_mcp_paused(false);
    assert!(server.drain().is_empty());
    let (_, refused, said) = waits.join().unwrap();
    assert!(refused && said.contains("Paused at the editor"), "{said}");
}

#[test]
fn a_revoked_key_is_refused_with_what_it_sent_and_the_others_go_on() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Revoke", 1.0));
    let old = server.mcp_token(McpProfile::Studio);
    let other = server.mcp_token(McpProfile::Companion);
    assert!(!called(addr, &old, SAY).1);
    server.revoke_mcp(McpProfile::Studio);
    assert!(server.drain().is_empty(), "what it sent is dropped");
    let (status, _, said) = called(addr, &old, SAY);
    assert_eq!(status, 401, "{said}");
    assert!(server.drain().is_empty());
    let new = server.mcp_token(McpProfile::Studio);
    assert_ne!(new, old);
    assert!(!called(addr, &new, SAY).1);
    assert!(!called(addr, &other, SAY).1);
    assert_eq!(server.drain().len(), 2);
}
