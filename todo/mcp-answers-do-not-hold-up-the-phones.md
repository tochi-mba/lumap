---
id: mcp-answers-do-not-hold-up-the-phones
title: A large answer to a program never holds up the phones
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/routes.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of review-notes-2026-12-21, by reading, not measured. lumap sends its answers to MCP (programs that drive it) on the phone server's one request thread. The largest camera view is about 11 MB in base64; the bridge process now reads all of it (its limit went from 1 MiB to 12 MiB in that change). A view read slowly, over Wi-Fi or by a stalled program, holds that thread for as long as it takes, and every phone's taps wait behind it: a Blackout from a phone included. It was so before; it matters more now that whole views are really read. Done looks like: a slow or stalled reader of a large answer cannot delay any other request by more than a stated bound (say 100 ms): the answer is written off the request thread, or with a write timeout and a size the thread can hand over; a phone's Blackout sent while an 11 MB answer is being read slowly at a few kB a second is answered within the bound (a test with a reader that sleeps between reads); the event stream to the phones is not starved. Blackout from a phone is a live control, so this is the live-keys kind: second reader, then built and tested. No UI.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
