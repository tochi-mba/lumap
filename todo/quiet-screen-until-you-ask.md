---
id: quiet-screen-until-you-ask
title: A quiet screen: five things in the top bar, Undo and Master always there, details on demand
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-session/src/state/readiness.rs]
depends: [one-word-for-one-thing]
added: 2026-12-15
---

The plan: A quiet screen until you ask.

What: the beginner's screen shows five things in the top bar and nothing technical at the bottom.
Why: fewer wrong turns, and Undo and Master are always there. How: top bar, in this order of
staying: what is on the wall, Undo, Master, Black, Go live; Co-Pilot goes into the menu under 1400
points. The status bar keeps two things: "Kept" and the line of `wall-says-what-and-why`. OSC,
frame rate, snap and zoom appear once used, or with **Show technical details** (one switch in
place of Starter/Studio). Blending hides with one projector. The scan result has one bright
button, **Put something on the wall**, with the room effects as tiles; layers and figures fold
under "Details". The trail ends in "You are ready. **Go live**", and cues stop being a condition
for one look. Files: `panels/{shell,shell_chrome,status_bar}.rs`, `steps/setup.rs`,
`panels/scan/done.rs`, `state/readiness.rs`. Needs: `wall-says-what-and-why` and
`one-word-for-one-thing`. Risk and fallback: somebody misses a control: `Ctrl+K` finds it and
using it keeps it on screen. Done when: UI tests at 1280 and 1536 points find Undo, Master and
Black in all five workspaces. Size: medium. Value 4. Sure 4.

**Order:** 1, 2 and 4 first: small, and they stop real losses. Then 3 and 11, then 5, then 6 to 10
on top of it. 12 fits anywhere.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): The audit of every control (docs/plans/every-control.md) agrees, with two additions. The room effects as tiles on the scan result must be try-outs that go off with the same press: today one press adds a full-frame surface to the show (scan/done.rs:109-130), see controls-library-and-effects. And Undo, Redo and Black need to be in the Menu and the palette as well, for windows under 1120 points. controls-top-bar has the exact words; one worker should take both.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/every-control.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-quiet-screen-until-you-ask.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
