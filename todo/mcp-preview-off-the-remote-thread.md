---
id: mcp-preview-off-the-remote-thread
title: An MCP lumap_preview must not stall the phone remote's one request thread
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/mcp_preview.rs]
depends: []
added: 2026-12-14
---
RemoteServer serves every HTTP request on one thread (the lumap-remote loop in RemoteServer::bind). An MCP lumap_preview waits there for the editor's answer (McpOutcome::deliver, up to PREVIEW_TIMEOUT = 2 s, normally one frame). While the editor is busy (a long scan step, a frozen frame) every phone, the event stream and the companion API wait behind it. Answer previews on a small worker thread (or park the tiny_http::Request with its PreviewWait and respond when the answer arrives, polled in the accept loop) so other requests keep flowing. Done: a test that holds a preview unanswered and still gets GET /api/state back at once.
