---
id: docs-rewrite-rig-pages
title: Rewrite the Rig pages as tasks: projectors, blending, the camera and the scan, with the internals folded away
status: open
priority: 3
area: docs
files: [docs/rig/projectors.md, docs/rig/controllers.md, docs/platforms.json]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14. One of four rewrite tasks (Rig, Design, Ambient and
Interactive, Perform), split so each is one change. `docs-manual-split-by-workspace` has moved
the text onto pages; this makes those pages easy to follow, to `docs/STYLE.md`.

What is wrong with the text today (line numbers are of `docs/manual.md` before the split):
- "The camera" (section 8) is the longest part of the manual and is written as an
  explanation of how the scan works, with the things to do scattered inside it. "A phone as
  the camera" is a single block of about 560 words that mixes what you should do (keep the
  phone unlocked, set its screen to stay on) with how lumap times its photographs.
- "Scanning in daylight" gives the mechanism (a 1.8 s wait, the median of seven frames, three
  grey levels) before it says what to tick.
- "Watching a scan" and "How the scan checks itself" are good writing but nobody learning to
  scan needs them first.
- What the camera card can say ("Starting the camera", "Looking for cameras", sending no
  picture, the padlock, the crossed-out phone) is spread over six paragraphs.
- The blending section (section 4) is the model to copy: four numbered steps and a short
  reason first.
What the others do: Photoshop's "Work with the Layers panel" is one sentence of purpose and
five numbered steps of one action each; Resolume keeps the why in short "Tip!" paragraphs.

For each page under Rig (Projectors and displays; Stage view; Colour; Edge blending; Test
patterns; The camera; Scan the room; Scanning in daylight; A phone as the camera; Check
alignment and re-align; Room spots; Controllers):
1. The how-to template: what you will have at the end, "Before you start", numbered steps of
   one action each with the label as on screen, "You should see" with a named shot, "If it
   goes wrong".
2. Keep every fact, but put mechanism under a fold titled "How it works" (a details element,
   or a separate explanation page linked at the foot). The numbers people quote (how long a
   scan takes, how many patterns, what the tolerances are) stay visible in a small table.
3. A table "What the camera card says, what it means, what to do" for every state the code
   can show; take the strings from the app, not from memory.
4. A table of the scan's result folder (`photo.png`, `camera.png`, `white.png`, `black.png`,
   `cam2proj.png`, `scan.toml`) and what each is for.
5. The right-click menus of Rig (a projector on the stage, a projector's card, the Camera
   card, a finished scan) as one reference table, taken out of the run-on bullet in the old
   section 2.
6. Mark what only shows with *Show technical details* on (the one switch quiet-screen-until-you-ask puts in place of Starter/Studio; until it lands, that is Studio mode and the "Studio only" callout).
7. Platform facts (the display-awake hold works on Windows and macOS; Linux must turn
   blanking off) come from `docs/platforms.json`, not from prose that can drift.

Done looks like:
- Each Rig page fits the template, has at least one picture, and its steps were followed once
  in the app by the person writing them (say so in the PR, with what was found wrong).
- No paragraph over about 90 words outside a "How it works" fold.
- Every interface name on these pages exists in the app (a grep of the label in
  `crates/lumap-app/src/editor/panels/` for each, listed in the PR).
- The banned-word check from `docs-style-guide-glossary` passes.

Note (2026-12-15, doc-links): 2026-12-15, every Rig page read in full. More faults: rig/several-cameras.md contradicts itself (each camera photographs 'only once its own lag has passed', then 'no wait of its own'; 'A saved show keeps its spots', then walkaround photos 'are kept only while lumap is open'), says nothing uses Film only although What's new 0.14, perform/beat-cut.md and the app film with it, and links to a plan that is not on the site. projectors.md, corner-pin.md, bezier-mesh.md and surfaces.md are a few lines with no steps. projectors.md, stage-view.md and surfaces.md say output and source in prose against STYLE. Old place names: 'the Camera step' (camera.md), 'Moving between steps' (controllers.md). phone-camera.md is one paragraph of about 600 words. controllers.md ends in a test list for the makers ('What only a real controller shows'): move it to the developers. calibration-studio.md sends users to read glare_hotspot. 'The reveal' is used in calibration-studio.md and design/canvas.md and never named where it is explained (scan.md, What it found). Nothing tells what to do when the app offers Re-fit, Redesign or Hand to lab after a projector moved.

Added 2026-12-22 (to-do review).

Checked: `docs-manual-split-by-workspace`, `docs-style-guide-glossary` and the `docs-links-*`
tasks named here are no longer on the list; the pages they made are in `docs/rig/`. A page
is changed in its Markdown, then `cargo xtask docs` rebuilds `site/`, and both are committed.

UI/UX: the reader is the person here, often in a hurry and not a computer person. Every
label in bold is the exact label in the app (grep it in `crates/lumap-app/src/editor/panels/`
before writing it), every step is one action, and every "If it goes wrong" ends in a next
step. No app text changes in this task; a wrong word found in the app becomes its own to-do.

Split when taken (one change per group of pages, so each can be read by a reviewer):
1. Projectors, stage view, colour, edge blending, test patterns.
2. The camera, a phone as the camera, several cameras (mend its contradictions).
3. Scan the room, scanning in daylight, alignment, room spots, with the tables of states and
   of the result folder.
4. Controllers (the makers' test list moved to Developers).

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
  - `docs/rig/controllers.md` -- already named in task; update behavior and examples to match final code.
  - `docs/platforms.json` -- already named in task; update behavior and examples to match final code.
  - `docs/STYLE.md` -- already named in task; update behavior and examples to match final code.
  - `docs/manual.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C9: Starter/Studio is replaced by one switch, Show technical details (quiet-screen-until-you-ask); the 'Studio only' line now says so. Names follow D10 ('Co-Pilot', 'companion', 'Wall apps', 'Room' is the physical room) and D1 ('Beam dimming').

## Left after 2026-12-22

The words of all pages in `docs/rig/` are rewritten (not built or run, see the note below). Left:

- A picture on each page (`docs-screenshots-five-workspaces`), and each page's steps followed once in the app.
- `camera.md`, `scan.md`, `scan-details.md`, `controllers.md` and `action-camera.md` are over 1,200 words with the
  folds shut: split them by task, with a page in `docs/nav.json` for each.
- The makers' test list in `controllers.md` moves to `docs/developers/`; `docs/controllers.md` links to its heading.
- "Studio only" becomes "with technical details on" when `quiet-screen-until-you-ask` lands: today the code still
  has Starter and Studio.
- `docs/ambient/room-switch.md` still names the buttons Re-fit, Redesign and Ignore.

Note (2026-12-22, worktree-agent-af8dced7f55c05994): Written 2026-12-22, not built or run: see docs/plans/untested/docs-rewrite-rig-pages.md
