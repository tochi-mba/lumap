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
Written, not proved: Pause drops what the lab and MCP have under way, the pill shows in a running show, MCP keys last through a restart and can be revoked (docs/plans/untested/lab-pause-really-pauses-and-mcp-keys-stay.md). Prove that first.

What is left: an **End** button beside Pause that ends a program's work for good (Pause and Resume are there, End is not); the pill titled "<name> is working here" for an AI over MCP too, with the assistants listed by their own names (they are listed by key: Companion only, Companion and show, Everything). The key is still in the argv and the `?token=` URL of the copied set-up: that is secrets-leave-the-show-file-and-the-rules-panel's. Decided 2026-12-22: Pause covers lumap's own Co-Pilot, and not phones or a program with a phone link's token.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the pill is described twice: 'Claude is working here' with Pause and End (lab-pause-really-pauses-and-mcp-keys-stay) and 'the Lab pill shows who is at work with Pause' (one-door-for-assistants). One pill; lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U2: this to-do owns pause and revoke; where keys live (the MCP key in argv and in a URL, keys new at each start) is secrets-leave-the-show-file-and-the-rules-panel. Do the key part once, there.

Note (2026-12-22, writer-lab-pause): Written 2026-12-22, not built or run: see docs/plans/untested/lab-pause-really-pauses-and-mcp-keys-stay.md

Note (2026-12-22, second reading and the lead's decisions after it): written, not built: a pause is kept through a restart, Pause stops lumap's own Co-Pilot, the pill is on home and in first light, phones are left alone and the pill says how to stop them. Still open: (1) A countdown that a program's GO or Go live began goes on after Pause. (2) A second lumap window that is open goes on with a revoked key until its remote starts again, and Pause in one window does not pause the other. (3) A scan the Co-Pilot started goes on after Pause; the lab's is cancelled. (4) `lumap assistant` on the command line is a program of its own and is not paused.
