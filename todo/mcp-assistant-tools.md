---
id: mcp-assistant-tools
title: MCP: expose Co-Pilot-style dry-run previews (diff and ghost) to MCP clients
status: open
priority: 3
area: ai
files: [crates/lumap-control/src/mcp_tools.rs, crates/lumap-session/src/assistant_bus.rs]
depends: []
added: 2026-12-14
---
Generated MCP command tools (show/studio profiles) queue RemoteCommand::Bus and run straight away. Add a preview flag (or a lumap_preview tool) that answers with the dry-run verdict, the structured diff and ghost outlines from assistant_bus::simulate/diff_projects, computed on the editor thread (needs a reply channel through RemoteCommand). Done: an MCP test that previews set_param and gets the diff without changing the show.
