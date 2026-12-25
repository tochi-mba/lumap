---
id: docs-rewrite-design-pages
title: Rewrite the Design pages as tasks: surfaces, warps, masks, the library and looks, with menus as tables
status: open
priority: 3
area: docs
files: [docs/design/surfaces.md, docs/design/room-effects.md, docs/interactive/audience-view.md, crates/lumap-core/src/looks.rs]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14. One of four rewrite tasks (Rig, Design, Ambient and
Interactive, Perform). `docs-manual-split-by-workspace` has moved the text onto pages; this
makes those pages easy to follow, to `docs/STYLE.md`.

What is wrong with the text today (line numbers are of `docs/manual.md` before the split):
- Section 2's bullet "Right-click on the canvas" is one bullet of about 330 words that lists
  every menu item for a surface, a corner, a cut-out point, a pin, empty canvas, a projector
  on the stage, empty stage, a projector's card in Rig, the Camera card and a finished scan.
  Nobody can find one item in it.
- The sources table's "Generator" row (line 105) is a single table cell of 1,394 characters.
  It holds all 33 patterns in seven groups, how audio reaction works, the rule about true
  black, and, at the very end, a safety warning: the strobe above three flashes a second can
  trigger seizures in people with photosensitive epilepsy. A warning like that must not be the
  last clause of a table cell.
- "Masks", "Library right-click" and "Opacity and Level" are single bullets carrying four or
  five separate tasks each.
- The canvas views (Projector, Whole room, extra cameras, audience seats) and the overlays
  (Wall photo, Focus map, Simulate room optics) are explained inside "The camera".

For each page under Design (Surfaces; Corner pin; Bezier mesh; Masks and pins; Align, lock
and order; The canvas; Whole room and mapping with the wall; Focus map and room optics; The
content library; Images, video and sequences; Looks; Room effects; Design on the room; The
camera as content; Spout):
1. The how-to template: what you will have, "Before you start", numbered steps of one action,
   "You should see" with a named shot, "If it goes wrong".
2. Right-click menus as reference tables, one per place: "What you right-click" against "What
   the menu offers", built from the menus in the code, not from the old bullet.
3. Content kinds: one row per kind (test pattern, solid, image, video, sequence, generator,
   Spout, room view, room edges) with one line each and a link to its page. The generator
   groups become a table of their own on the Looks page (or link to `docs-looks-gallery`).
4. The strobe warning becomes a Warning callout on the Looks page and on the generator's own
   entry, and says the same thing the inspector and `lumap validate` say.
5. A short "Which view am I in?" explanation for the canvas: what each view draws, when it is
   offered (Whole room only after a scan), and where handles can be edited.
6. Mouse and key actions for the canvas as a table (drag, Shift-drag, Alt-click, arrows with
   Shift and Alt, scroll, middle-drag, `0`, `G`, `S`, `L`, Ctrl+D), agreeing with `SHORTCUTS`.
7. The TOML for `room_edges` and `room_view` moves to the project file reference with a link
   from the page.

Done looks like:
- Each Design page fits the template, has at least one picture, and its steps were followed
  once in the app by the person writing them.
- No table cell over about 40 words and no bullet over about 60.
- The seizure warning is a callout a reader cannot miss.
- Every menu item named exists in the code under that menu (listed in the PR).

Note (2026-12-15, doc-links): 2026-12-15, every Design page read in full. More faults: looks.md says the same thing three times; clocks.md, status-and-now-playing.md, style-packs.md and room-widgets.md repeat their table in prose under 'More on ...'; room-effects.md 'Four more' and 'Eight more' are hard to follow and use inside names; widgets.md is over the 1200 words STYLE allows; blend modes are never explained (surfaces.md); corner-pin.md never says keystone, the word people search for.

Added 2026-12-22 (to-do review).

Checked: `docs-manual-split-by-workspace`, `docs-style-guide-glossary` and the `docs-links-*`
tasks named here are no longer on the list; the pages they made are in `docs/design/`. A page
is changed in its Markdown, then `cargo xtask docs` rebuilds `site/`, and both are committed.

UI/UX: the reader is the person here, often in a hurry and not a computer person. Every
label in bold is the exact label in the app (grep it in `crates/lumap-app/src/editor/panels/`
before writing it), every step is one action, and every "If it goes wrong" ends in a next
step. No app text changes in this task; a wrong word found in the app becomes its own to-do.

Split when taken (one change per group of pages, so each can be read by a reviewer):
1. Surfaces, corner pin, Bezier mesh, masks and pins, align lock and order.
2. The canvas: the views, the mouse and key table, the right-click menus as tables.
3. The library, media, looks (with the strobe warning as a callout) and room effects.
4. Whole room, focus map, design on the room, the camera as content.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/surfaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/interactive/audience-view.md` -- already named in task; update behavior and examples to match final code.
  - `docs/STYLE.md` -- already named in task; update behavior and examples to match final code.
  - `docs/manual.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D7 decided: the strobe warning says the limit is three flashes a second for everything on the wall and that faster strobe is behind one owner switch that names the risk (made-things-stay-safe). Names (D10): 'Wall apps', 'Co-Pilot' in the editor, 'companion' in the room, 'Room' is the physical room and a saved spot is a 'Place'.

Note (2026-12-22, worktree-agent-a41d70d11ddd64ac1): Written 2026-12-22, not built or run: see docs/plans/untested/docs-rewrite-design-pages.md
