---
id: docs-rewrite-perform-pages
title: Rewrite the Perform pages as tasks: cues, music, the show maker, control, going live and the live console
status: open
priority: 3
area: docs
files: [docs/perform/cues.md, docs/perform/recording.md, crates/lumap-app/src/editor/panels/steps/controllers.rs]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14. One of four rewrite tasks (Rig, Design, Ambient and
Interactive, Perform). `docs-manual-split-by-workspace` has moved the text onto pages; this
makes those pages easy to follow, to `docs/STYLE.md`. Perform is what people read on show
day, often in a hurry, so it matters most that these pages can be scanned.

What is wrong with the text today (line numbers are of `docs/manual.md` before the split):
- Line 344, the paragraph that begins "Go live in the top bar checks the show first", is one
  paragraph of 2,645 characters. It contains the list of checks, the extra warnings, what
  `F10` does, what locks, what the LIVE LOCK bar keeps, what the meter measures, what is on
  the left and right of the console, how to unlock and which keys still work. It is the page
  an operator needs most and the hardest to read in the manual.
- "A list that runs itself" explains follow-ons, Stop all, Pause, Resume, the Show position
  bar and From the top in one paragraph.
- "The show maker" is four long paragraphs of explanation with the two buttons you press
  inside them.
- MIDI learn is already numbered steps: the model to copy.

Pages under Perform (Cues; A list that runs itself; Music; The show maker; Keyboard, OSC and
MIDI; Go live and show mode; Setlists; Record the show; When something fails mid-show):
1. Go live and show mode, in this order:
   - "Before you go live": the checks as a table with three columns: what the line says, what
     it means, the one-click fix it offers. Take every line from the code that builds the
     check, so none is missing.
   - "Go live": three steps.
   - "The live console": the LIVE LOCK screenshot with numbered callouts (GO, Back, Stop all,
     the countdown, the fade bar, Blackout, Master, Music level, the meter, the
     projector monitors, the health row, the last controller message), and a legend.
   - "Keys that work while live": a table (`Space`, `B`, `A`, `M`, `R`, `?`, `F10`, Escape twice; the table is the one keys-that-act-in-a-live-show owns: M mutes all sound and is not saved, R records and says so).
   - "Leave show mode".
   - "What is saved while live, and what is not": the paragraph about projector settings
     written two seconds after a change, as a short table.
2. Cues: store, update, reorder, GO, Back, Stop all, the GO guard, each a short how-to; a
   short explanation of what a cue holds and how a fade treats numbers and switches.
3. A list that runs itself: one how-to ("make the list run by itself") and one table of the
   transport (Stop all, Pause show, Resume show, Show position, From the top) with the OSC
   address for each.
4. Music and the show maker: how-to first (add songs, set the crossfade, press Make the
   show, fix a tempo heard twice too fast), then "How the show maker chooses" as an
   explanation page.
5. Control: one how-to each for the keyboard, OSC ("send your first message", with the
   address to copy), OSC feedback, MIDI learn and the right-click shortcut to it. The address
   lists live in the reference (`docs-reference-from-code`) and are linked, not repeated.
6. When something fails mid-show: the graphics card stops answering, the frame rate drops, a
   projector is bumped, the camera goes away, a controller is unplugged, the computer
   restarts. For each: what lumap does by itself, what you see, what you do. The facts are in
   the manual already, spread across three sections.
7. Record the show and Setlists to the same template.

Done looks like:
- An operator can find "what does this warning in the go-live check mean" in under ten
  seconds: it is a row in a table on a page titled for it.
- No paragraph over about 90 words on any Perform page.
- The check table has a row for every line the code can show (the PR names the function it
  was read from).
- Each page has at least one picture, and the live console picture has callouts.

Note (2026-12-15, doc-links): 2026-12-15, every Perform page read in full. More faults: go-live.md has one giant paragraph and then the same again under 'In short' (keep the second); music.md says 'Music card on Show' and lacks 'Move the looks with music from other apps', which What's new 0.14 links it for; recording.md lacks filming with several cameras, which What's new 0.14 links it for, and its 'Where ffmpeg comes from' is italic where it should be a link; control.md never says what MIDI, a port, TouchOSC or QLab are; show-maker.md never says what a bar or BPM is.

Note (2026-12-15, doc-links): the first paragraph of go-live.md is a wall of text: split the check
into a list, one line a check, before anything else on that page.

Added 2026-12-22 (to-do review).

Checked: `docs-manual-split-by-workspace`, `docs-style-guide-glossary` and the `docs-links-*`
tasks named here are no longer on the list; the pages they made are in `docs/perform/`. A page
is changed in its Markdown, then `cargo xtask docs` rebuilds `site/`, and both are committed.

UI/UX: the reader is the person here, often in a hurry and not a computer person. Every
label in bold is the exact label in the app (grep it in `crates/lumap-app/src/editor/panels/`
before writing it), every step is one action, and every "If it goes wrong" ends in a next
step. No app text changes in this task; a wrong word found in the app becomes its own to-do.

Split when taken (one change per group of pages, so each can be read by a reviewer):
1. Go live and the live console (`go-live.md`, `console.md`): first, it is read in a hurry.
2. Cues and the list that runs itself.
3. Music and the show maker.
4. Control (keyboard, OSC, MIDI), recording, setlists, when something fails.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/cues.md` -- already named in task; update behavior and examples to match final code.
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
  - `docs/STYLE.md` -- already named in task; update behavior and examples to match final code.
  - `docs/manual.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: the live keys table follows keys-that-act-in-a-live-show (D3: M and R decided; M was missing from the list here); 'Panic blackout' is 'Blackout'. Names (D10): 'Co-Pilot' is the helper in the editor, 'companion' the character in the room, 'Room' the physical room, a saved spot is a 'Place'.
