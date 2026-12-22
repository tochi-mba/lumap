---
id: slow-looks-are-said-and-eased
title: Speed: a slow look is stepped down with Lighter, and a 120 Hz projector gets 120
status: open
priority: 1
area: perf
files: [crates/lumap-sources/src/content_thread_slow.rs, crates/lumap-session/src/pace.rs, crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-22
---
Performance audit 2026-12-22, read from the code, nothing timed: every cost is an estimate. Written 2026-12-22, not built or run (docs/plans/untested/slow-looks-are-said-and-eased.md): a look that is slow for about a second is named in the status bar and on the show screen ('Winter window is slow here'), from SourceSet::slow_looks() in lumap-sources content_thread_slow.rs; films, cameras, Spout and shared screens have two workers of their own (content_thread_lanes.rs). SourceSet::late_sources() is gone: it had no caller, and it listed a slow look only on the one tick that started its picture, so a status fed by it would have flickered.

What is left, in this order:

1. The step-down. A 'Lighter' button beside the words, in the status bar and on the show screen: half the size on each side, then at most 30 pictures a second. It changes what the projector shows, so it is not written-first: build it, look at it and have it reviewed. The size of a generator is decided in lumap-sources generator/mod.rs (native_size and the function under it); other looks have sizes of their own (solid_soft.rs, last_light_src.rs, widget/mod.rs), so list which ones can be drawn smaller before promising the button for them. Decide whether it is kept in the show or only until lumap closes; keeping it in the show is a change of the show file. The button must be a control of the editor only.
2. The pace. pace::FRAME (lumap-session pace.rs) is a fixed 16 ms and lumap-app editor/frame.rs ask_for_a_frame() is its only user in the app, so a 120 Hz projector gets about 60 and the ledger counts every other refresh as missed, about 3,600 a minute. The frame should be a little under the refresh of the fastest display an open projector window is on (editor/flight.rs flight_pictures() already keeps it in self.flight.refresh). Not done because another crew holds frame.rs.
3. The numbers. Flight recorder before and after on the rig, with two of the heavy Christmas looks, a film and a camera on the wall at once, put in the change.

The slowest display pacing the wall (all windows present with vsync in turn on the draw thread) is projector-window-of-its-own, not this task. See made-things-stay-safe and library-says-what-a-tile-needs-and-costs for the words. UI/UX: never a silent stutter. Done: Lighter steps a slow look down and a test with a slow look sees it get quick; the pace follows the fastest output's rate; the numbers are in the change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C17): this task owns the one step-down for slow things. library-says-what-a-tile-needs-and-costs and made-things-stay-safe use it and only add their words. Before looks-sharp-and-unstretched doubles the CPU size, decide GPU first (looks-drawn-by-the-graphics-card): the Christmas looks are 44-114 ms a frame on the CPU.

Note (2026-12-22, worktree-agent-ab46db4dcfa94ab76): Written 2026-12-22, not built or run: see docs/plans/untested/slow-looks-are-said-and-eased.md
