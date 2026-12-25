---
id: slow-looks-are-said-and-eased
title: Speed: a slow look is said and stepped down, a 120 Hz projector gets 120, and the laptop's panel does not pace the wall
status: open
priority: 1
area: perf
files: []
depends: []
added: 2026-12-22
---
Performance audit 2026-12-22, read from the code, nothing timed: every cost is an estimate. The frame loop is mostly sound (content, room effects, video, logging and the flight recorder are off the draw thread; caches are bounded). A slow look stutters silently: late_sources() (lumap-sources source_set.rs 487) has no caller, the status says 'Smooth', and nothing ever lowers resolution or rate. Content workers are 2-4 in a first-come queue (content_thread.rs 236, 504), so a few 50-100 ms looks starve films and cameras. The pace is a fixed 16 ms (lumap-session pace.rs 32): a 120 Hz projector gets 60 and the ledger then counts about 3,600 'missed' pictures a minute. All windows present with vsync in turn on the draw thread (eframe defaults, lumap-app editor/mod.rs 218), so the slowest display paces the wall (see projector-window-of-its-own). See made-things-stay-safe and library-says-what-a-tile-needs-and-costs for the words. UI/UX: the status pill names the slow thing ('Winter window is slow here') with 'Lighter' beside it; never a silent stutter. Done: late_sources feeds the status and the step-down; films and cameras have their own workers; the pace follows the fastest output's rate; each measured with the flight recorder before and after and the numbers put in the change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C17): this task owns the one step-down for slow things. library-says-what-a-tile-needs-and-costs and made-things-stay-safe use it and only add their words. Before looks-sharp-and-unstretched doubles the CPU size, decide GPU first (looks-drawn-by-the-graphics-card): the Christmas looks are 44-114 ms a frame on the CPU.
