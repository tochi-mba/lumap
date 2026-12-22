---
id: two-untitled-windows-share-one-draft
title: Two untitled windows share one draft file
status: open
priority: 3
area: app
files: [crates/lumap-session/src/autosave.rs]
depends: []
added: 2026-12-21
---
Two lumap windows that both hold a show never saved write the same draft file, so one's unsaved work replaces the other's. Give each editor its own draft (the autosave id is there to name it) and offer every draft found at start.

Where it lives (checked 2026-12-22): crates/lumap-session/src/autosave.rs.
`draft_autosave_path_from` gives every untitled show the one name `draft.lumap.toml.autosave`
beside the settings file; `writer_id()` already makes an id per editor (process, time, count)
and each autosave is marked with "# lumap autosave written by <id>"; `recoverable_draft()` finds
the one draft. It is offered at start by `untitled_show` in crates/lumap-app/src/editor/mod.rs
through `Editor::offer_recovery` (crates/lumap-session/src/state/session.rs). UI tests:
crates/lumap-app/src/editor/ui_tests/autosave_tests.rs. Guide: docs/get-started/files.md.

What a person notices today: two lumap windows, both on a show never saved. Whichever autosaves
last wins, and after a crash only that one comes back. The other evening's work is gone with no
word.

Done looks like: each editor writes `draft-<writer id>.lumap.toml.autosave`; a test makes two
editors with different shows, autosaves both, and finds two files with the right contents; at
start every draft is offered; a draft whose writer is still running (another open window) is not
offered and not deleted; an old `draft.lumap.toml.autosave` from before this change is still
found and offered once. A UI test in autosave_tests.rs starts with two drafts on disk, reads both
rows by name, opens one and finds the other still offered.

UI/UX: at start, where one draft is offered today, the same card lists each: "lumap found 2 shows
that were never saved." Each row says when and how big, so they can be told apart: "Tuesday
21:14 - 9 surfaces, 3 cues", with **Open** and **Delete**. *Delete* asks once ("Delete this
unsaved show? It cannot be brought back.") because it is the only copy. Opening one leaves the
others on offer for next time; no draft is deleted by itself. One draft looks exactly as today. Rows and buttons have accessible names that
include the time ("Open the unsaved show from Tuesday 21:14"), reachable by Tab. Nothing here
touches the projector. Guide: one paragraph in docs/get-started/files.md; CHANGELOG under Fixed.

Size: one change.

## Docs & ADRs to update

docs/reference/troubleshooting.md, the part on recovering unsaved work.
