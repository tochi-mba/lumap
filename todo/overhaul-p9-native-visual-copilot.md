---
id: overhaul-p9-native-visual-copilot
title: Replace missing Python sidecar with native Rust Anthropic Co-Pilot, Canvas Ghost Diff & full MCP
status: open
priority: 3
area: ai
files: [crates/lumap-app/src/editor/assistant.rs, crates/lumap-app/src/editor/assistant_loop.rs, crates/lumap-app/src/editor/assistant_tools.rs, crates/lumap-app/src/editor/panels/assistant.rs, crates/lumap-app/src/cli.rs, crates/lumap-control/src/mcp.rs, scripts/lab/lab.py]
depends: [overhaul-p1-command-bus, overhaul-p9-phone-remote-2]
added: 2026-12-12
---
Make the in-app AI Co-Pilot real, visually grounded, safe to undo, and unified with Lab & MCP.

What & Why:
- `SubprocessSidecar` (`assistant.rs:204-232`) spawns nonexistent `python -m lumap_assistant --stdio` with `Stdio::null()`, hanging `self.running = true` on EOF; `AgentLoop` (`assistant_loop.rs`) has only fake clients and leftover `"weftai"` branding; `cli.rs:608` (`lumap assistant fix-scan/chat`) exits without calling `AgentLoop`; `Approval` cards show zero canvas ghost preview or diff; `"Undo Claude"` uses a raw integer index destroying intervening human edits (`assistant.rs:320`); `design_from_prompt` (`assistant_tools.rs:266`) uses a 5-keyword matcher that wipes `p.cues`; Assistant bypasses `lab_pill`/`guard`/`presenter`; `mcp.rs` lacks non-Companion tools & uses a fragile raw TCP HTTP client; `scripts/lab/lab.py` omits `X-Lumap-Lab-Client` & `URLError` handling.

Changes:
1. Rename UI sidecar to `Lumap Co-Pilot`, purge `"weftai"`, implement an in-process Rust streaming Anthropic client driving `AgentLoop` over `CommandBus` (powering both GUI and `lumap assistant chat/fix-scan` CLI).
2. Route Co-Pilot mutating steps through `CommandBus` `dry_run: true` to draw translucent **Canvas Ghost Overlays + Structured Diffs** on Approval cards, then log in `LabUiState`, obey `guard.rs`, trigger `Presenter` rings, and use Actor-tagged Undo.
3. Expand MCP to auto-generated `Command`/`Query` schemas with `companion | show | studio` capability profiles and clean HTTP client; fix `scripts/lab/lab.py` client header, `post` command, and connection error handling.

Done looks like:
- Mock SSE Anthropic client integration test exercising GUI + CLI `AgentLoop`, Canvas Ghost diff staging/approve/reject, safe Actor-tagged Undo preserving human edits, full MCP tool list, and `test_lab_and_sdk.py` green.
