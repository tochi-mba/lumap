---
id: docs-first-show-tutorial
title: Your first show: one worked tutorial from the installer to GO, a picture per step, proven by a UI test
status: open
priority: 2
area: docs
files: [README.md, site/index.html, examples/two-projector-demo.lumap.toml, crates/lumap-app/src/editor/ui_tests/mod.rs, crates/lumap-app/src/editor/panels/start.rs]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: no page takes a newcomer through one concrete show from start to finish.
- "Quickstart" in `site/docs.html` is four bullets, each naming six or more features (the
  Show bullet alone lists cues, Ambient, Music, Room Lamp, Automations, AI Companion, Game
  Mode, Phone Remote, Record and Go live). It is a feature list, not a path.
- The README's "Two-minute start" is the same list.
- Neither has a picture of what the reader should be seeing.
What the others do: Resolume's "Quickstart Tutorial" is one worked example in four parts
("Trigger Clips", "Mixing", "Effects", "Have a Play!"); QLab's "Zero to Audio" ships an
example workspace to follow along with. MadMapper has no quick start, and it is the weakest
thing about its docs: lumap can be better than the market here.

The page: `docs/get-started/first-show.md`, "Your first show", written to the tutorial
template in `docs/STYLE.md`. One path, no choices, every step one action with the exact label
on screen and a screenshot. A projector is optional: without one the show plays in the Wall
Sim preview, and the tutorial says so at the top.

Outline (check every label in the app before writing it):
- What you need, and what you will have in ten minutes: a wall with a look on it, three cues,
  and GO fading between them.
- Part 1, open lumap: the welcome screen, start from the demo (or one projector only).
- Part 2, Rig: one projector per display; press `I` to see each projector's name on its wall.
- Part 3, Design: drag the four corners onto the wall; arrow keys to nudge; `G` for the grid.
- Part 4, Design: open the library and put a look on the surface.
- Part 5, Perform: *Keep this look as a new cue* (the label today; 'store this look as a cue' is a dead label); change something; store again; press `Space`.
- Part 6, go live: `F10` for the check, `F10` again; `B` blacks out; Escape twice leaves; save
  with `Ctrl+S`.
- Where next: scan the room with a camera, add music and Make the show, the phone remote,
  Ambient.
Each part ends with "You should see" and a picture, and "If you do not" with the two likeliest
causes and a link into troubleshooting.

It must stay true:
1. A UI test in `crates/lumap-app/src/editor/ui_tests/` drives the tutorial's clicks in the
   tutorial's order through egui_kittest on a fresh editor and asserts the result of each
   part (a projector exists, the surface's corners moved, the surface shows the look, three
   cues exist, GO made the second one live, show mode is on). A renamed button then fails a
   test whose name points at the tutorial.
2. The pictures are named shots from `docs-screenshots-five-workspaces`, taken at the same
   states the test reaches, so they are redrawn with everything else after a visual change.

Then point people at it, second, after First light: `docs/get-started/first-light.md` is the one first page a
newcomer is sent to (newcomer-reaches-first-light: the welcome link, README and site lead with it), and
its last step links here. The docs front page's second card; the README links to it after First light; `site/index.html` gets a second button beside Download; the welcome screen
(`crates/lumap-app/src/editor/panels/start.rs`) links to it (or leave that to
`app-help-opens-docs` if it lands first).

Done looks like:
- Someone who has never seen lumap gets from the installer to GO using only this page. Ask
  one person to try and write in the PR where they hesitated; fix those places.
- The test passes, and every interface name in the tutorial is a label the test clicks or
  asserts.
- No step holds more than one action; no step is without a picture where the screen changes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/STYLE.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C8: first-light.md is the first page (newcomer-reaches-first-light, p1); this tutorial is linked second, so README and the welcome screen are not rewritten to lead here. Section 4: 'store this look as a cue' is a dead label (now 'Keep this look as a new cue'); check 'one projector per display' and 'Wall Sim' (Practice wall) against the app too. site/docs.html removed from files: it is generated by cargo xtask docs.
