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
