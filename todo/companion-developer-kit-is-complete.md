---
id: companion-developer-kit-is-complete
title: Companion for developers: own tools, events, any model, and a test bench that needs no wall
status: open
priority: 2
area: companion
files: []
depends: []
added: 2026-12-22
---
Owner 2026-12-22: 'can the companion make something as well? ... do we have the system in place for devs to allow their companion? ... I want anyone to be able to set up a companion, from simple users to the god-like developers'. What exists (checked in the code): the companion's API and MCP server with three profiles 'Companion only / Companion and show / Everything' (lumap-app editor/panels/steps/companion_connect.rs), a generated kit with OpenAPI, Python and Node clients (lumap-core companion/sdk.rs build_companion_sdk), rights per asker (companion/rights.rs), avatar rigs from a sprite sheet or layers (companion/rig.rs), docs/developers/companion.md and companion-clients.md. So a developer can already plug in any AI; what is missing is below. Missing for the developer: (a) keys are new at every start (lumap-control web/mod.rs 717) and the copied set-up puts the key in a URL: both are done in secrets-leave-the-show-file-and-the-rules-panel (where keys live) and lab-pause-really-pauses-and-mcp-keys-stay (pause and revoke), not here; (b) no event stream the AI can listen to - someone came in, a hand was raised, the song changed, it is bedtime, a guest asked something - so every client polls; add one stream with the same rights as the tools; (c) no way to give the companion a tool of the developer's own (a webhook or a local command the owner approved by name) so it can, say, read the family calendar; (d) the brain is fixed: let it be any endpoint that speaks the common chat format, a local model included, set in a file or the UI, with the system prompt in a text file lumap watches; (e) no test bench: `lumap companion --bench` runs the companion against a drawn room with no projector, prints each turn, what it asked to do and what was refused and why, and can replay a recorded evening; (f) the kit from sdk.rs is generated but check it is shipped, versioned (lumap.companion.v1) and tried by a test that runs the Python and Node clients against a real server. UI/UX: step 6 of companion-set-up-for-anyone has 'Copy set-up for my AI', a live list of what the AI has asked for in the last minute with allowed or refused beside each, and Pause. Docs: docs/developers/companion.md gets a 'your own companion in ten minutes' page for each of Python, Node and an MCP client. Split when taken: stream; own tools; any model; bench.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U2: item (a), keys, is not this to-do's: secrets-leave-the-show-file-and-the-rules-panel owns where keys live, lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.

Note (2026-12-25, security-live-safety): Item (f)'s real-server Python and Node SDK test (401 without token, 200 with token/LUMAP_TOKEN including view_png/viewPng) is implemented in `crates/lumap-session/src/state/companion_runtime_kit.rs` (`companion-sdk-clients-send-the-token`).
