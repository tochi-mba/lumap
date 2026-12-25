---
id: lab-pause-really-pauses-and-mcp-keys-stay
title: Lab and MCP: Pause stops a running batch, MCP can be paused and revoked, and keys are not in a URL
status: open
priority: 1
area: lab
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the Co-Pilot, the lab and MCP), read from the code, not run. 'Pause the lab' is checked only when a request arrives (lab/mod.rs 366); an accepted batch runs on (lab/batch.rs 51), and MCP has no pause at all although the pill says 'Claude can look, but not change anything'. MCP keys are new at every bind (web/mod.rs 717, auth.rs 207) and the copy screen does not say so; the copied set-up puts the key in argv and in a ?token= URL over plain HTTP (mcp_config.rs 179, 189); 'Everything' edits with nobody asked and cannot be revoked. Docs name pause buttons the app lacks. See osc-blackout-first-and-says-no for keeping keys. UI/UX: one pill 'Claude is working here' with Pause (stops within one step, says where it stopped) and End; a list of connected assistants with what each may do and Revoke; the key goes in a header or a file the set-up names. Done: a test pauses in the middle of a batch and sees no further change; a revoked key is refused; the pill is reachable in show mode.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the pill is described twice: 'Claude is working here' with Pause and End (lab-pause-really-pauses-and-mcp-keys-stay) and 'the Lab pill shows who is at work with Pause' (one-door-for-assistants). One pill; lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U2: this to-do owns pause and revoke; where keys live (the MCP key in argv and in a URL, keys new at each start) is secrets-leave-the-show-file-and-the-rules-panel. Do the key part once, there.
