---
id: companion-mcp-server
title: Built-in Model Context Protocol server for AI Companion control
status: open
priority: 2
area: companion
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/state/companion.rs]
depends: []
added: 2026-12-10
---
Expose a lightweight MCP (stdio and streamable HTTP) endpoint wrapping companion placement, speech bubbles, simulated room view, zones analytics, and event polling so MCP-compatible AI assistants can plug into lumap with zero boilerplate. Done when an MCP client can inspect zones/view and drive the companion end to end.
