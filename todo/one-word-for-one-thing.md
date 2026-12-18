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
show; **Blackout** and **End blackout**; **Room** (a saved spot or mapping); **Songs**; **Setlist**
(several shows); **Assistant**; **Check the picture**; **Put it back**; **Practice wall** (Wall
Sim). Put them in one `words.rs` of constants, and let `cargo xtask check-docs` fail on the old
ones in on-screen strings (add them to `screen_words.rs`). Files: `panels/**`, `state/readiness.rs`, `docs/glossary.md`, `xtask`. Risk and fallback: people know the old words, so `Ctrl+K` still finds by them. Done when:
the check passes and the manual uses the same list. Size: medium. Value 3. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, doc-links): 2026-12-15, keyword audit: the list of words is docs/terms.json (docs-links-2-one-term-list), which makes the glossary and the app's tooltips; a word renamed here is renamed there, and the old one goes into 'also' so the search and Ctrl+K still find it. Words with two meanings found while reading: stage (Stage view, a game's stage), bar (music, a strip on the screen), window (a mask, a projector window, the app), Arcade (a difficulty, the old launcher), deadzone (a stick) and dead zone (the companion), Companion (the AI Companion, Bitfocus Companion). Same thing, several words: room spot, mapping and Room mappings; wall notice and Wall toast; output and projector; gamma match and blend gamma. The glossary is docs/reference/glossary.md now, not docs/glossary.md.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
