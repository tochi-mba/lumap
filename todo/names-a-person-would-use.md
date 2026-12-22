---
id: names-a-person-would-use
title: Surfaces get the names a person would use
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/scan/adopt.rs]
depends: [object-tree, small-parts-by-rule]
added: 2026-12-15
---
The plan: Names a person would use, and what a thing is.

What: Name each branch from three sources in this order: geometry with real sizes, EoMT-S's 133
words, and its place in the family. "Door", "Upper panel of the door", "Shelf under the window",
"Box on the table, front".
Why: Today every list reads "Tall panel, left 2". Sensible names are part of the goal, and effects
and the assistant can then be told "the door".
How:
1. Run EoMT-S once at 640 px. For each branch, average the 133 probabilities over its inner pixels
   (its own outline, not the network's). Merge words that mean the same here (five walls to
   "Wall", light to "Lamp", counter to "Worktop").
2. Geometry rules give a likelihood, not a verdict: door = flat, upright, reaches the floor line,
   height 2.0 to 2.6 times its width; shelf or worktop front = long, thin, level, with something
   standing on it; lamp = round or cone and translucent (layer 1); frame = quad within 5 cm of the
   wall with a narrow border all round; doorway = quad with readings far behind it. With
   centimetres from the size stage the bands tighten.
3. Name = the word with the highest sum of logs, if it leads the second by enough; else the shape
   word of today. Show a "?" when unsure. Never print a guess as fact.
4. Whole name = word, plus family ("of the door"), plus place only when needed to tell two apart.
   Stable: a rescan keeps the name of the branch that overlaps the old surface. A name the user
   typed is never touched.
5. The word also sets defaults: wall, ceiling and floor are background and not offered first; tv,
   mirror, window and person go to `what-light-does-here`.
6. A person or pet in the photo: that region is left out, the white photo is taken again at the
   end of the scan, and nothing about a person is stored or shown beyond "something was in the
   way".
7. Later: a second, wider word list through SigLIP 2's picture half with a shipped table of words.
Files: new `nets/namer.rs`, `objects/{kind,name}.rs`; `find/mod.rs` (`describe` as the fallback);
`crates/lumap-session/src/scan/adopt.rs`.
Needs: `object-tree`; `model-trial` for the network; sizes from the size stage make it better, not
possible. Gives the assembly stage rules per kind (a door is a rectangle, a lamp is round).
Risk and fallback: COCO photos are ordinary daylight rooms, ours is a dark room lit by a
projector; accuracy there is unknown. Geometry alone must name doors, shelves, boxes and round
things.
Done when: rooms from the bench name door, shelf, box, round and wall right in 95 % with no
network; on the wall the list reads like a person wrote it and no name is confidently wrong.
Size: medium. Value: 4. Sure: 3.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. Today's names come from `describe` in
`crates/lumap-vision/src/find/mod.rs` ("Tall panel, left 2"); surfaces are taken from a scan
in `crates/lumap-session/src/scan/adopt.rs` (and `names.rs` beside it). There is no
`nets/namer.rs` and no `objects/`. The geometry rules need no network, so the first change
does not wait for `model-trial`.

UI/UX.
- Where: everywhere a surface is named: the list in Map, the scan's done page, the cue list,
  the phone remote's surface list, OSC addresses (`/surface/<id>/...`) and what the
  assistant is told.
- A name lumap is sure of reads like a person wrote it: "Door", "Upper panel of the door",
  "Shelf under the window". One it is not sure of keeps today's shape word with a "?"
  ("Tall panel?"); a guess is never printed as a fact.
- A name the person typed is never touched, and a rescan keeps the name of the surface that
  overlaps the old one, so cues, MIDI maps and OSC addresses that use the id keep working.
  Check whether a new name changes the id: it must not for a surface that exists.
- Renaming is where it is today and is an undo step.
- Somebody in the photo: the scan says "Something was in the way. lumap looked again at the
  end." and nothing about a person is kept or shown.
- Names are in the app's language (English); the 133 words are merged to the ones a person
  uses ("Wall", "Lamp", "Worktop").
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md`, `docs/design/surfaces.md`, `docs/plans/one-scan.md`,
  `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. A test rescans the made-up room and finds a typed name and an
old surface's name unchanged; a UI test reads "Door" in Map's list after a scan with the
fake camera.

Split when taken.
1. Names from geometry and family alone (door, shelf, box, round, wall), with "?" when
   unsure, and names that survive a rescan.
2. The network's words, if `model-trial` says it may come in.
3. The defaults a word sets (walls not offered first; tv, mirror and window to
   `what-light-does-here`) and the person-in-the-photo rule.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-names-a-person-would-use.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D9 (which models may ship, under which licences, and whether a helper program outside the no-unsafe rule may ship; all must be free to use and ship).
