---
id: room-designs-itself
title: Design my room: three ambient scenes made for this wall, each thing where it fits
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_atmosphere.rs, crates/lumap-session/src/lab/lint.rs, crates/lumap-vision/src/depth.rs, crates/lumap-session/src/scan/text_bands.rs, crates/lumap-vision/src/room_features/mod.rs, crates/lumap-session/src/room_view.rs, crates/lumap-app/src/editor/panels/steps/ambient/studio.rs]
depends: [every-surface-knows-its-part]
added: 2026-12-15
---
What is wrong: **Atmospheres are dealt out in list order. Seen in code.**
- The look goes on the first surface in the list and the widgets on the rest in turn
  (`state/ambient_atmosphere.rs:63-105`). Size, shape, whether it is hidden, and how sharp it is
  compared with the others are not looked at; sharpness only chooses the place *inside* a surface.
  A clock can land on a bowl and the fireplace on a light switch. The scan's clutter marks ("keep
  dark") are used only afterwards, for warnings (`session/lab/lint.rs:63`).

The plan: A room that designs itself.

**What:** *Design my room* looks at the scan and offers three scenes that fit this wall.
**Why the user would notice:** The clock is on the sharp flat part, the fire on the big wall, the
lamp base glows, and nothing lights the shelf of cables.
**How:** Give each surface a short card of what is known: size, shape, flat or broken
(`vision/depth.rs`), sharp bands (`scan/text_bands.rs`), colour and how much light it returns,
ledges, clutter (`vision/room_features.rs`), and whether it is hidden. From that, a part to play:
the seven of every-surface-knows-its-part, which owns the list: *stage* (largest, plain), *star*, *chorus*,
*line* (a ledge, for a pet), *spark* (small or round), *reading place* (sharp, wide, high enough), *keep dark*. Score every widget and look against every part and take the best
total, at most one thing to read per two metres or so of wall and at least one place left empty.
Three answers with different aims: *Calm*, *Useful*, *Playful*, each with a day and a night
version. Draw each over the room picture that exists (`session/room_view.rs`) on a worker. Run the
same legibility check *before* offering one. Use the same parts for the nine atmospheres, which
fixes this task.
**Files:** new `core/ambient/design.rs` (pure: cards in, pieces out);
`session/state/ambient_atmosphere.rs`; `session/scan/`; `panels/steps/ambient/studio.rs`.
**Needs:** A scan. Without one, size and shape alone.
**Risk and fallback:** A poor guess: it is one undo step and *Show me three more* changes the
seed.
**Done when:** Tests: a room with a wall, a bowl and a narrow shelf gives the clock to the wall's
sharp band, never the bowl; nothing on clutter; hidden surfaces unused. Visible: three pictures of
your own room.
**Size:** large. **Value:** 5. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): today's dealing-out is `lay_atmosphere` and
`lay_atmosphere_when` in `crates/lumap-session/src/state/ambient_atmosphere.rs` (46, 59), with
`surface_sharpness` at 253; the Ambient studio is
`crates/lumap-app/src/editor/panels/steps/ambient/studio.rs` (it has "Atmosphere", "Add a
clock"); the room picture is `crates/lumap-session/src/room_view.rs`; clutter and ledges are
`crates/lumap-vision/src/room_features/`. "Design my room" and "Show me three more" are not
in the code yet (grep finds neither). `crates/lumap-core/src/ambient/design.rs` is new.

UI/UX:
- Where: Ambient, at the top of the studio, one bright button: "Design my room". Also on the
  scan's result, as one of the things to do next.
- What happens: a short wait with "Looking at your room..." (it works on a thread; the window
  stays alive), then three pictures of the person's own room side by side, named "Calm",
  "Useful" and "Playful", each with one line under it saying what is where ("A clock on the
  wall above the desk, a fire on the big wall"). A small sun and moon under each switch its
  picture between day and night.
- One click on a picture puts that scene on the wall. It is one undo step, and a line says so:
  "On your wall. Undo takes it back." Under the three: "Show me three more".
- Without a scan it still works from size and shape, and says what a scan would add: "Scan
  the room and lumap will keep things off your shelves and cables."
- Failures with a next step: no surfaces yet ("Map a wall first"); nothing passes the reading
  check for a clock ("No place on this wall is sharp enough for a clock. These scenes have
  none."), never a clock that cannot be read.
- It never replaces what is on the wall without the click; if the person already has a scene,
  the click asks once: "Replace what is on the wall now? Undo brings it back."
- Not offered during a live show (the button is greyed with "A show is running").
- The three pictures are buttons with accessible names ("Calm: a clock above the desk, ...")
  and are reached by Tab; the choice does not rest on colour.
- For an expert: each placed piece can be moved afterwards as any other; the part lumap gave
  each surface (stage, star, chorus, line, spark, reading place, keep dark) shows on the surface's inspector
  and can be changed there.
- Guide: `docs/ambient/atmospheres.md`, `docs/ambient/pieces.md`; CHANGELOG line.

Done looks like, by the real way in: the task's tests on the pure design (clock on the wall's
sharp band, never the bowl; nothing on clutter; hidden surfaces unused), a session test that
the nine atmospheres now use the same parts (the fireplace no longer lands on the light
switch), and a UI test in `ui_tests/ambient_tests.rs` that presses "Design my room", finds
three named pictures, clicks one, and takes it back with one Undo.

Split when taken (the task says "large"):
1. The card per surface and its part (pure, in `core/ambient/design.rs`), and the nine
   atmospheres dealt out by part instead of list order. This alone fixes the fault at the top.
2. Scoring widgets and looks against parts, three aims, day and night versions.
3. The three pictures drawn over the room picture on a worker, the button and the words.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/ambient/atmospheres.md` -- saving and recalling room atmospheres.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-designs-itself.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C14: the parts are the seven of every-surface-knows-its-part (stage, star, chorus, line, spark, reading place, keep dark), not a second list (canvas, reading, accent, ledge). Mood words (Calm / Useful / Playful here, Calm / Lively / Wild in a-show-with-a-story) are still two lists: say whether they are one question or two.
