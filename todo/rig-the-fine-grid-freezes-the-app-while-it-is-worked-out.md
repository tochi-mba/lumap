---
id: rig-the-fine-grid-freezes-the-app-while-it-is-worked-out
title: Putting the fine grid up at 4K holds the whole app for up to a second or more
status: open
priority: 2
area: perf
files: [crates/lumap-session/src/scan/fine_grid.rs, crates/lumap-session/src/state/tool_stage.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of rig-a-fine-grid-shows-how-true-the-scan-is, 2026-12-22. Editor::enter_tool_stage calls scan::fine_grid::draw on the UI thread, which also draws every projector window, and waits for it. Frame::from_fn_scoped shares it between at most 4 threads (MOST_WORKERS), not all cores. The same arithmetic copied into a small program and timed on a 4-core cloud machine took 0.35 to 0.4 s for 3840 by 2160, and 1.6 s when the scan's wall has a lens (Wall::lens: seven Newton steps for every pixel); at 1920 by 1080 0.1 s and 0.4 s. Meanwhile the app does not answer and every projector window stands still. It cannot happen in a live show, which refuses the tool. Done looks like: the press answers at once at 4K, with or without a lens. Either work it out on a thread and put it up when it is ready (it must not go up if the person pressed Esc, went live, started a scan or put something else up meanwhile, nor if the scan was replaced), or make it cheap enough for one frame, for example by straightening the lens once per few camera pixels and interpolating. UI/UX: while it is worked out the tile and the status say so in words. A test times nothing; it checks that the picture is the same as today's and that Esc before it is ready leaves the wall alone.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
