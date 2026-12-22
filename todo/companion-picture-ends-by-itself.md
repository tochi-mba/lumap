---
id: companion-picture-ends-by-itself
title: The companion's camera picture ends by itself, and a followed link cannot ask for it
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/companion.rs, crates/lumap-control/src/mcp.rs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (decision D12: a program is not a person). companion-view-waits-for-a-person decides WHEN the session may publish the companion's picture, and camera-off-clears-the-companions-view clears it when the camera is turned off. Both live in the app, and act only on a frame of it. This is the server's half, which neither covers: a picture already published had no end, so while the app sleeps GET /api/companion/view.png and the MCP tool companion_view kept giving the last one, however old.

Written: the server ends each picture 30 s after it was published, checked at both doors, with a refusal in plain words. GET /api/companion/view.png and GET /api/companion/events are refused to a request that proves itself by the cookie or the address alone, as a link followed from another site does.

Left:
- Prove it: docs/plans/untested/companion-picture-ends-by-itself.md has the commands. A second agent reads it.
- The exported SDK clients (crates/lumap-core/src/companion/sdk.rs) send no token at all, so every call of theirs is answered 401, before and after this. Give both clients a token argument, sent as Authorization: Bearer from _req and from view_png / viewPng, say so in the exported README, and add a test that runs a client against the real server.
- The 30 s here count from the picture, the session's from the person's words, so a picture drawn in the last second of the session's 30 can be read up to 30 s after them if the app then sleeps. Accepted for now (second reading); have the session hand over its own end time once companion-view-waits-for-a-person is in. view_png_target() also gives the picture already in the slot 30 s more when a new one is asked for, so a drawing that keeps failing keeps the old one while a program polls: the handed-over end time cures that too.
- Until companion-view-waits-for-a-person is in, a program that keeps reading gets new pictures without anyone talking to the companion, and the refusal "nobody has asked the companion anything in the last 30 seconds" (and the guide's words) says more than is true. Land them together.

Done: the tests pass, a reviewer has read it, and an exported client reads the events and the picture with a token.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-abb29ad517409b8c9): Written 2026-12-22, not built or run: see docs/plans/untested/companion-picture-ends-by-itself.md
