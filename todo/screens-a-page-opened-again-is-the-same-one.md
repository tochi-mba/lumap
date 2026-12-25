---
id: screens-a-page-opened-again-is-the-same-one
title: Opening the same web page again reuses its screen instead of adding another
status: open
priority: 3
area: sources
files: [crates/lumap-session/src/state/screens.rs, crates/lumap-session/src/state/window_remote/pages.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `put_screen_on_surfaces` in `state/screens.rs` makes a new source with a fresh id each time. `step_opening` in `window_remote/pages.rs` calls it for every page that opens. `screens-stay-between-shows` is about pages that come back by themselves and does not cover this.

**What a person meets.** After an evening of opening pages the content list holds screen, screen 2, screen 3, most of them dead.

**Done looks like.** A page opened on the surface where its earlier screen was takes that source over, with its crop and settings. A screen that any surface still shows is never taken from it. A test opens a page, closes it, opens it again on the same surface and finds one source; one undo step goes back.

**UI/UX.** No new control. The list keeps the name the person gave it. No web address is kept to recognise a page: lumap keeps none, so match by surface and kind, not by address. The phone's list shows one entry. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/screens.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a21a2d98b72346c7d): Written 2026-12-22, not built or run: see docs/plans/untested/screens-a-page-opened-again-is-the-same-one.md
