//! Proves the `mcp-companion` CLI example works end-to-end against a real `RemoteServer`
//! when its `<key>` placeholder and address are filled in.

use lumap_control::mcp::{bridge_stdio_to_remote_with_profile, McpProfile};
use lumap_control::web::RemoteServer;
use std::io::Cursor;

#[test]
fn mcp_companion_example_lists_tools_with_a_real_remote_key() {
    let (_, example, what) = crate::cli_help::EXAMPLES
        .iter()
        .find(|(path, ..)| *path == "mcp-companion")
        .unwrap();
    assert!(example.contains("--token <key>"), "{example}");
    assert!(what.contains("LUMAP_REMOTE_TOKEN"), "{what}");
    assert!(what.contains("Companion studio > Connect AI"), "{what}");

    let server = RemoteServer::bind(0).unwrap();
    let remote = format!("127.0.0.1:{}", server.addr().port());
    let key = server.mcp_token(McpProfile::Show);

    let req = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{}}\n";
    let mut out = Vec::new();
    bridge_stdio_to_remote_with_profile(
        Cursor::new(req.as_bytes()),
        &mut out,
        &remote,
        Some(&key),
        McpProfile::Show,
    )
    .unwrap();
    let reply: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let tools = reply["result"]["tools"].as_array().unwrap();
    assert!(!tools.is_empty(), "expected MCP tools list, got: {reply}");
}
