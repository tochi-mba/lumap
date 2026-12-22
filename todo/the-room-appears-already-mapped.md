---
id: the-room-appears-already-mapped
title: After one scan the room appears already mapped, and one tap keeps it
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/canvas_dock.rs, crates/lumap-app/src/editor/wall.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-session/src/scan/reveal.rs, docs/rig/scan.md]
depends: [ten-surfaces-worth-having, the-proof-pass]
added: 2026-12-15
---
The screen this whole pipeline is for. Build it early on today's finder after
scan-finder-first-aid, so that each later stage only makes it better.

The plan: The room appears already mapped.

What: When the scan ends, the surfaces are there: filled in on the photo, outlined on the wall,
named and sized. One button accepts. One tap switches one off.
Why: The faults listed at the end, and the owner's goal itself. Today there are two lists, a menu
on every outline, and a main button that joins everything into one box.
How:
1. The finish sheet (`panels/scan/done.rs`) becomes the room photo with the chosen faces lightly
   filled, each with its name. Main button: **Use these 9**. Beside it: *Choose myself* (today's
   view).
2. On the wall the reveal plays with the same outlines, then holds them until the user decides.
3. **Tap = off or on**, on the photo or in the list beside it. Off goes grey and stays visible. A
   tap where nothing is chosen offers the face there.
4. A selected face shows four small buttons: *Rename, Split, Join, Margin*. **Split** shows the
   lines the model already has inside it (the panels, a crease); one click cuts there. No line: a
   straight cut that snaps. **Join** offers only neighbours that share a line; the joined shape is
   drawn before the click.
5. **Three words, each with a reason**:
   - **Sure**: every side measured, and within 1 camera px.
   - **Check this**: one or two sides are doubtful. They are named, and drawn dashed. "Right side:
     too dark to see. I used the left side and the door's shape."
   - **Guess**: the outline is mostly worked out. Off until tapped. No percentages on a surface.
     Once the proof stage has run, its words take over.
6. **One undo step**, "Map the room". A show with no surfaces: make them at once and say so; Undo
   takes them away. A show with surfaces: never touch them, open
   `scan-again-and-keep-everything`'s list.
7. Content: all start with the show's first content, as `add_surface_shaped` does now.
8. The same list works without a screen: a command and a lab step, "map the room", so that the
   assistant, the remote and the tests use the same road.
9. Every face is a row with a spoken name ("Door, on, sure, about 82 by 204 cm"), reachable by
   keyboard. Signal green is for chosen, dashes for doubt, no new colour.
Files: `crates/lumap-app/src/editor/panels/scan/done.rs`, `canvas_dock.rs`, `wall.rs`,
`panels/steps/map.rs`, new `editor/panels/scan/mapped.rs`; new
`crates/lumap-session/src/scan/map_room.rs` (headless, one edit);
`crates/lumap-session/src/scan/reveal.rs`; `crates/lumap-core/src/command`; `docs/manual.md`.
Needs: `one-solve-for-the-whole-room` to `ten-surfaces-worth-having`. Until then it works with
today's finder cleaned up by `scan-finder-first-aid` (not on the list: done or renamed).
Risk and fallback: a poor scan gives a poor first picture. With fewer than three "sure" faces do
not map by itself: show what there is, say what went wrong (the trouble reasons exist) and offer
the straight screen.
Done when: a UI test: synthetic scan, one click, N surfaces with the right names, one Undo, none.
Off, split, join and rename are each tested by their spoken names. On the wall: from "Scan" to
light on ten objects with **two clicks**.
Size: medium. Value: 5. Sure: 4.

The faults:

- **The main button joins everything.** [code] The strip's main button is "Combine into one
  surface": one box round all twelve. "Add as separate surfaces" adds even those the scan has
  marked too shallow to map.
- **No tap for off, split or join.** [code] There is no split or join command at all.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

What is left, in plain words (from the last note, 2026-12-22): one press already maps
everything a scan found, in one undo step, and places can be switched on and off by name or in
the picture (crates/lumap-session/src/scan/map_room.rs,
crates/lumap-app/src/editor/panels/scan/mapped.rs with *Use these N*, *Put something on them*,
*Take them away again*; UI tests in crates/lumap-app/src/editor/ui_tests/map_room_tests.rs).
Still to do: an empty show mapped without a press; the outlines held on the wall until the
person decides; filled faces on the photo; *Choose myself*; *Split*, *Join* and *Margin*; sizes;
the three words Sure, Check this, Guess; and the phone remote. `scan-finder-first-aid` and
`scan-again-and-keep-everything` are no longer on the list. docs/manual.md exists, but the
guide page a person reads for this is docs/rig/scan.md (in docs/nav.json).

UI/UX, added to the design above:
- Words already in the app stay: **Use these 9**, "Left out: ...", "Press a name, or the thing in
  the picture, to leave it out or use it." New words: *Choose myself*, *Rename*, *Split*, *Join*,
  *Margin*, and the three trust words with their reason.
- Mistakes: *Use these* pressed by accident is one Undo ("Map the room"). *Split* and *Join* are
  one undo step each and show the result before the click. Switching everything off leaves the
  main button reading "Use these" greyed with "Pick at least one".
- An empty show mapped by itself must say so where the person looks: "lumap mapped 9 things for
  you. Undo takes them away." A show that already has surfaces is never touched.
- A poor scan (fewer than three sure faces): do not map; say what went wrong in the scan's own
  words and offer *Scan again* and *Choose myself*.
- On the wall the outlines are held until the person decides, at most two minutes, then fade:
  light left on a wall by a person who walked away is a fault. Blackout works over them. Never
  during a live show.
- Phone remote: the same list with on and off and *Use these*, for the owner's role only.
- Keyboard and screen reader as point 9 above; trust is a word and dashes, never colour alone.
- Guide: docs/rig/scan.md and docs/design/picking-surfaces.md; CHANGELOG line per part.

Split when taken (each one change, in this order):
1. Filled faces on the photo, outlines held on the wall, *Choose myself*.
2. An empty show is mapped at once and says so.
3. Sure, Check this, Guess with their reasons (needs sides with an error each; until
   `the-proof-pass` it can only say Check this or Guess).
4. *Split* and *Join* (a new command in lumap-core, the headless edit, then the buttons).
5. *Rename*, *Margin* and sizes ("about 82 by 204 cm", with `sizes-in-centimetres`).
6. The phone remote and the lab step "map the room".

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/manual.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-the-room-appears-already-mapped.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): First step that can be built on today's finder: Add as separate surfaces is one undo step for each surface (add_suggestion ends in edit_named, state/objects.rs), and a finished scan leaves the show with no surfaces at all. The finder's score is about size and flatness, not about whether sides are right: do not show it as trust.

Note (2026-12-22, claude/lumap-todos-1f7576): Done 2026-12-22: one press maps everything a scan found in one undo step (crates/lumap-session/src/scan/map_room.rs), places switched on and off by name or in the picture. Left: an empty show mapped without a press, the outlines held on the wall, filled faces, Choose myself, Split, Join and Margin, sizes, Sure/Check/Guess, and the phone remote.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: its depends (ten-surfaces-worth-having, the-proof-pass) are a long scan chain, while the body says 'build it early on today's finder'. Not an inversion (both are priority 1), so depends was left; split the early version off when taken. make-my-room-a-show now takes its surfaces and their trust from here.
