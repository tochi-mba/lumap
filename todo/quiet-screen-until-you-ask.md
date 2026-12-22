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
`panels/scan/done.rs`, `state/readiness.rs`. Needs: `wall-says-what-and-why` (not on the list: done or renamed) and
`one-word-for-one-thing`. Risk and fallback: somebody misses a control: `Ctrl+K` finds it and
using it keeps it on screen. Done when: UI tests at 1280 and 1536 points find Undo, Master and
Black in all five workspaces. Size: medium. Value 4. Sure 4.

**Order:** 1, 2 and 4 first: small, and they stop real losses. Then 3 and 11, then 5, then 6 to 10
on top of it. 12 fits anywhere.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): The audit of every control (docs/plans/every-control.md) agrees, with two additions. The room effects as tiles on the scan result must be try-outs that go off with the same press: today one press adds a full-frame surface to the show (scan/done.rs:109-130), see controls-library-and-effects. And Undo, Redo and Black need to be in the Menu and the palette as well, for windows under 1120 points. controls-top-bar has the exact words; one worker should take both.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the top bar is
`crates/lumap-app/src/editor/panels/shell.rs` (the five workspace tabs Rig, Design, Ambient,
Interactive, Perform; the `Starter | Studio` disclosure whose button says "Show more tools" at
456; "Go live" at 279; "Blackout" at 331; the "Master" slider on `/show/master` at 425); the
line about the wall is `wall_line` in `panels/shell_chrome.rs` (123); "Kept" is in
`panels/status_bar.rs` (197); the scan result is `panels/scan/done.rs`. "Put something on the
wall" and "Show technical details" are not in the code yet (grep finds neither): they are new
words. The UI tests to extend are `ui_tests/layout_tests.rs`, `every_control_tests.rs`,
`a11y_tests.rs`.

UI/UX additions to what the plan already says:
- The button on the wall-black switch is called "Blackout" in the app today; the plan says
  "Black". Use one word everywhere (`one-word-for-one-thing` decides which) and keep the F-key
  and the phone's button the same.
- "Show technical details" is one switch in the Menu and in Settings; its state is kept
  between runs. Turning it off never hides a control that is in use right now (a mapped OSC
  port, a snap that is on): say that under the switch.
- Anything hidden is still found by `Ctrl+K`; finding it there shows it and keeps it shown.
- Under 1120 points Undo, Redo and Blackout move into the Menu and the palette (the note of
  2026-12-15); they never just vanish. Master may fold to a number that opens the slider.
- Every one of the five has an accessible name, a tooltip with its shortcut, and is reached by
  Tab in the order they are drawn.
- Live show: the top bar's Blackout and Master stay in the same place in show mode; nothing of
  the top bar is ever on the projector.
- Scan result: "Put something on the wall" opens the room effects as tiles that are try-outs:
  one press shows it, the same press takes it off, and nothing is added to the show until "Keep
  it" (the note of 2026-12-15). Undo takes a kept one out.
- Guide: `docs/get-started/top-bar.md`, `docs/get-started/window.md` (Starter and Studio),
  `docs/rig/scan.md`; screenshots through `render_doc_screenshots`; CHANGELOG line.

Done looks like, by the real way in: the task's UI tests at 1280 and 1536 points (Undo, Master
and Blackout found by name in all five workspaces), one at 1100 points that finds them in the
Menu, one that an ambient-only show reaches "You are ready" without a cue, and one that the
palette brings back a hidden control.

Split when taken (it touches six files and two other to-dos' words):
1. The top bar's five and the Menu fall back. `controls-top-bar` is no longer on the list
   (2026-12-22): read what it left in `shell.rs` first, some of this may be done.
2. The status bar's two things and "Show technical details" in place of Starter/Studio.
3. The scan result's one bright button and try-out tiles (`controls-library-and-effects` is
   no longer on the list either: `done.rs` already says "On your wall now, not in your show."
   and "Lights the whole wall. Press again to take it off.", so check what is left).
4. The trail's end "You are ready. Go live" and cues no longer a condition (`readiness.rs`).

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/every-control.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-quiet-screen-until-you-ask.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the smallest window is 640x400 and is tested at 683x384 in fits-a-small-laptop-at-150-percent; quiet-screen-until-you-ask tests 1280 and 1536 only and should test the small size too.

Note (2026-12-22, worktree-agent-aebd73051f5855884): Seen in pictures on 2026-12-22: the status bar's own words are cut at 911 x 512 ('saved yet' without its start), and snap has two names on one screen ('Snap' over the canvas, 'Snap corners' in the status bar). The bar over the canvas is canvas-toolbar-tidy-at-every-width; the status bar's half stays here.
