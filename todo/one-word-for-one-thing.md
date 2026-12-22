---
id: one-word-for-one-thing
title: One word for one thing on every screen
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-app/src/editor/panels/steps/map_actions.rs, crates/lumap-sources/src/widget/words.rs]
depends: []
added: 2026-12-15
---
The guidance that was not true is gone (smart lights, backticks, "jump to Perform", runs of spaces,
commands that seemed to do nothing from the welcome page), counts are in plain words, and `cargo
xtask check-docs` reads the strings on the screen (`xtask/src/screen_words.rs`, 2026-12-15). Left:

- A bumped projector is said in a message that lasts 4 seconds (`placed_check.rs`), then only in the
  go-live sheet. It should stay until it is seen to, for example in the line above the canvas
  (`state/wall_says.rs`).
- One word for one thing, below. It touches most panels, their tests and every page of the manual,
  so do it as one change with nobody else in those files.

The plan: One word for one thing.

What: a short list of words, put on every screen and held by a test. Why: a word learned once is
right everywhere. How: **On the wall** (a projector window is open); **Live** only for the locked
show; **Blackout** and **End blackout**; **Room** (the physical room, nothing else; a saved spot or mapping is a **Place**); **Songs**; **Setlist**
(several shows); **Co-Pilot** (the helper in the editor) and **companion** (the character in the room), never 'Assistant' for either; **Wall apps** (the third kind in the Library); **Beam dimming** (never 'Eye-safe'); **Blackout** (never 'Panic blackout' or 'Wall off'); **Check the picture**; **Put it back**; **Practice wall** (Wall
Sim). Put them in one `words.rs` of constants, and let `cargo xtask check-docs` fail on the old
ones in on-screen strings (add them to `screen_words.rs`). Files: `panels/**`, `state/readiness.rs`, `docs/glossary.md`, `xtask`. Risk and fallback: people know the old words, so `Ctrl+K` still finds by them. Done when:
the check passes and the manual uses the same list. Size: medium. Value 3. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, doc-links): 2026-12-15, keyword audit: the list of words is docs/terms.json (docs-links-2-one-term-list), which makes the glossary and the app's tooltips; a word renamed here is renamed there, and the old one goes into 'also' so the search and Ctrl+K still find it. Words with two meanings found while reading: stage (Stage view, a game's stage), bar (music, a strip on the screen), window (a mask, a projector window, the app), Arcade (a difficulty, the old launcher), deadzone (a stick) and dead zone (the companion), Companion (the AI Companion, Bitfocus Companion). Same thing, several words: room spot, mapping and Room mappings; wall notice and Wall toast; output and projector; gamma match and blend gamma. The glossary is docs/reference/glossary.md now, not docs/glossary.md.

## Added 2026-12-22 (todo review: as the code stands, UI/UX, done; read from the code, not run)

As the code stands. Some of the list is in the app already: "Practice wall"
(`crates/lumap-app/src/editor/panels/show_mode.rs`, `shell_chrome.rs`) and "End blackout"
(`END_BLACKOUT` in `crates/lumap-app/src/editor/panels/shell.rs`). There is no single
`words.rs` of constants for the whole list (`crates/lumap-sources/src/widget/words.rs` in
the front matter is the widgets' words; `first_light/words.rs` is one card's).
`xtask/src/screen_words.rs` exists and reads the strings on the screen; it has no list of
old words to refuse yet. `crates/lumap-session/src/state/wall_says.rs` is the line above the
canvas. `docs-links-2-one-term-list` is no longer on the list; `docs/terms.json` is.

Before starting, grep each word of the list and each old word it replaces, and write the
table (old word, new word, where) into this to-do, so the reviewer can check the change
against it.

UI/UX. This is all words.
- A person who learned "Live", "Room" or "Songs" on one screen finds the same word for the
  same thing on every other screen, in the guide and on the phone remote
  (`crates/lumap-control/assets/remote.html`).
- Nobody loses their way: Ctrl+K and the guide's search still find a thing by its old word
  (the old word goes into `also` in `docs/terms.json`).
- The bumped-projector message: it stays until it is seen to, on the line above the canvas,
  with its next step as a button ("Put it back"), and goes when it is done. It is never
  shown on the projector, and during a show it is on the live screen where the operator
  looks.
- Words that are also spoken names for a screen reader change with them, so the UI tests
  that click by label change in the same commit.
- Shortcuts, OSC addresses and file formats do not change: only what is read.
- Words to update: every guide page that uses an old word, `docs/reference/glossary.md` (made
  from `docs/terms.json`), then `cargo xtask docs`; one `CHANGELOG.md` line that lists the
  renames.

Done looks like: `cargo xtask check-docs` fails on a planted old word in an on-screen string
and passes on the tree; a UI test finds the bumped-projector line still there after ten
seconds and gone after "Put it back"; a test in `tests/remote/` for any word changed on the
phone. The to-do says to do the renames as one change with nobody else in those files:
claim it, say so, and do the stay-until-seen message as a separate, earlier change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/glossary.md` -- already named in task; update behavior and examples to match final code.
  - `docs/reference/glossary.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-word-for-one-thing.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided and written into the list: 'Wall apps'; 'Co-Pilot' is the helper in the editor and 'companion' the character in the room ('Assistant' goes); 'Room' means the physical room and a saved spot is a 'Place'. Also added from the audit (C3, section 7): 'Beam dimming' and 'Blackout'. rooms-each-room-keeps-its-own uses Room for the physical room, which agrees.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): one window has four names on screen and in the guide. 'Practice wall' (decided; show_mode.rs 134, shell_chrome.rs 282, output_pill.rs 371, command_palette.rs 367, steps/map.rs 120, wall_sim/bar.rs 296); 'Wall Sim' (panels/start.rs 349, the key list in panels/widgets.rs 269, the page docs/get-started/wall-sim.md and its title in docs/nav.json, docs/get-started/top-bar.md 46, docs/perform/go-live.md 32); 'Simulated Wall' (the window's own title and the name of its resize grip, wall_sim.rs 416, 461, 484 and 566; 'Simulated wall' in top-bar.md 30); 'Mini-Window' ('Close Mini-Window', wall_sim/bar.rs 435, and the message in frame_actions.rs 498). A person presses Practice wall and gets a window called Simulated Wall. This is one piece that can land alone. Another to-do disagrees: creator-offline-room-preview-simulator says to use 'Wall Sim' everywhere and rename the one 'Practice Wall' button; this to-do owns the word, so that one follows it.
