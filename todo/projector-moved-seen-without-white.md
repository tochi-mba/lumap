---
id: projector-moved-seen-without-white
title: A moved projector is noticed from the scene already on the wall, with no white flash
status: open
priority: 2
area: ambient
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/follow.rs, crates/lumap-session/src/follow.rs, crates/lumap-app/src/editor/follow_run.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-core/src/presence.rs]
depends: []
added: 2026-12-15
---

The plan: A position check nobody sees.

**What:** Notice that the projector moved by looking at the scene already on the wall, not by a
white flash.
**Why the user would notice:** The flashing stops, and lumap still says when the projector was
knocked.
**How:** lumap knows what it projects and, from the scan, where each projector pixel lands in the
camera. Every few minutes, when the picture is bright and still, average 8 camera frames and
compare the projected edges with where they should be (`vision/shadow.rs:expected` already makes
the expected picture; the shift between patches is what `vision/follow.rs` already reports). Three
results in a row beyond a few pixels ask for a proper check. The white check stays for good
moments only: on going live, when the person presses *Check now*, or after three such results, and
always through the gate (2). While the camera is busy, presence pauses.
**Files:** `session/follow.rs`; `app/editor/follow_run.rs`; `vision/follow.rs`;
`session/state/ambient_presence.rs`; `core/presence.rs` (a paused state).
**Needs:** `night-gate-and-quiet-hours`. Work with `todo/camera-expectation-off-frame-loop.md`,
which moves the expected picture off the frame loop.
**Risk and fallback:** A plain glowing scene has no edges to match: then do nothing and say "not
checked since 18:20". Do the small half first (gate, switch, pause) and ship it alone.
**Done when:** Tests on drawn pictures shifted by 0, 5 and 30 px. A test that presence reaches
Dark with checks going on. Visible: no white flash in an hour of ambient.
**Size:** small for the first half, medium for the rest. **Value:** 5. **Sure:** 5 for the first
half, 3 for the silent one (needs the rig).

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

A second study wrote the same watch from the scan's side; take its evidence rule (add up over 30
to 60 seconds, 99 % twice running) and its limits. A found move is repaired by bumped-put-it-back,
never on this evidence alone.

The plan: Quiet watch during a show.

What: While a show plays, compare what the camera sees with what it should see, and repair only in
a dark moment.
Why: Today only the camera's sideways shift is watched. A projector that sags is not noticed until
someone looks.
How: lumap knows the picture on the wall (`room::expectation` draws it at 160x90) and how the wall
shows it (white and black photos, scan map). Expected photo = black + (white - black) x content.
For each watched frame, matched at the measured lag, leave out moving people by a robust weight,
fit brightness, then find the small projector shift, turn and zoom that best explain what is left.
Add up this evidence over 30 to 60 s. Frames with no edges in them say nothing and are skipped. At
1 camera px with 99 % certainty twice running: a quiet note, and a guard check at the next
blackout or pause if allowed. Never a visible pattern during a show, never a correction on this
evidence alone.
Files: new `crates/lumap-vision/src/watch.rs`; `crates/lumap-session/src/room/shadows.rs`;
`crates/lumap-app/src/editor/moved.rs`.
Needs: `bumped-put-it-back`; the open task `camera-expectation-off-frame-loop`.
Risk and fallback: dark or soft content: "cannot tell". Phone lag changes: use slow or still
content only. Read the patents named above first.
Done when: on the bench with moving content, 0.3 to 3 s lag and a person-sized blob crossing, a 2
px slide is reported within 2 minutes in 90 % of rooms, with no false alarm in 100 simulated
hours. On the wall: lean on the projector during an ambient scene; a note appears.
Size: large. Value: 3. Sure: 2.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Note (2026-12-15, room-safe): The small half is done (2026-12-15): the white check is a switch that is off until asked for, has a gate (Editor::check_waits) and pauses presence (PresenceFlow::pause). The rule that tells a person from a move is pure and ready to use: lumap_vision::sides (Side, Sides, answer), each side on its own, believed only when opposite sides agree. What is left is the watch from the scene's own edges.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-projector-moved-seen-without-white.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
