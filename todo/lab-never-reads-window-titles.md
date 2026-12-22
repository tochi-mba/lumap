---
id: lab-never-reads-window-titles
title: The lab's list of buttons hides window titles while the window picker is open
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/plugin.rs, crates/lumap-app/src/editor/lab/drawn.rs, crates/lumap-app/src/editor/panels/steps/screens_picker.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `without_titles` in `lab/drawn.rs` replaces the titles of windows offered to be shown again. The picker's own rows are not covered: `screens_picker.rs` puts `w.title` in accessible names, and `/lab/ui/tree` gives them out. Pictures of the editor are already held back.

**What a person meets.** Nothing on screen. But a script or an assistant that reads the lab gets the titles of every open window: mail subjects, documents, chats.

**Done looks like.** `without_titles` covers the picker's catalogue too, also a title that is part of a longer label. A lab test opens the picker with a fake window called "Private letter", asks `/lab/ui/tree`, and finds "(the title of a window)" and never the title; clicking a row by its place still works.

**UI/UX.** No change on screen: the person still reads real titles, and so does a screen reader. Only what leaves through the lab is masked. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/developers/lab.md`, `docs/design/screens.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
