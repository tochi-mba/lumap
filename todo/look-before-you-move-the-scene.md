---
id: look-before-you-move-the-scene
title: Somebody sitting down, or a cat on the shelf, no longer moves or hides the scene
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/follow_run.rs, crates/lumap-session/src/follow.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-vision/src/placed.rs, crates/lumap-vision/src/follow.rs, crates/lumap-app/src/editor/lab/placed.rs]
depends: []
added: 2026-12-15
---
Do this first, and in the same change as position-check-stops-flashing-the-room (the same check,
the same files).

What is wrong: **A person, a child or a cat in the beam makes lumap move your whole ambient scene,
or switch it off.** Seen in the code; the numbers from the drawn room.
- *You meet:* you sit down near the wall. Within 3 minutes everything jumps 19 px sideways with
  "slid 19 px: lumap moved 4 surface(s) back onto the room". Or everything vanishes and a card
  says the projector moved. You get up; 3 minutes later it jumps back.
- *Evidence:* a person hides part of the lit patch, so its *middle* shifts. `placed.rs:108` takes
  that shift as the projector's. `follow_run.rs:107-114` acts on it even when the verdict is "not
  moved" (only "cannot tell" stops it). From 2 px `evaluate_slide` (`session/follow.rs:279-297`)
  moves every piece; over 20 px it sets `visible = false` on every piece (326-333) until somebody
  answers. Nothing asks whether a person is there.
- *Drawn room, projector not moved at all:*

  | In the beam | Phone beside the projector | Camera 2 m to the side |
  |---|---|---|
  | Adult at the edge | **all pieces hidden** (51 px) | **all hidden** (24 px) |
  | Adult, left third | **all hidden** (22 px) | moved 5 px |
  | Child, left third | moved 7 px | moved 12 px |
  | Cat on a shelf | moved 19 px | moved 19 px |
  | Somebody sitting | moved 10 px | moved 13 px |
  | Adult in the middle | moved 4 to 6 px | nothing |
  | An arm reaching in | nothing | nothing |

With the adult in the middle tried in a dark and in a white shirt, 12 of 16 cases acted on
somebody who was only there.
- The same sum answers "has moved since its scan" when a show is opened or goes live
  (`app/editor/placed_check.rs`).
- The to-do `projector-moved-seen-without-white` replaces the flash but has no word about people.
  Three wrong answers in a row will not save it: somebody on a chair is there for an hour.
- *Fix:* this task.

The plan: Look before you move the scene.

**What:** The check for "the projector moved" asks each side of the light on its own, and never
acts while something is in the way.
**Why the user would notice:** The scene stops jumping or vanishing when somebody sits down, or
when the cat is on the shelf.
**How:**
1. In `vision/placed.rs` add `sides(then, now, corr)`: for every third row take where the light
   begins and ends, for every third column top and bottom, then and now, in projector pixels. For
   each side take the *commonest* shift (most lines within 3 px of each other) and the share of
   lines that say so.
2. A side answers when at least 40 % of its lines agree. A move is real only if left and right
   agree within 6 px *and* top and bottom do. Otherwise the answer is `InTheWay`, a new value
   beside moved, not moved and cannot tell.
3. `take_follow_check` acts only on a real move. Today it also acts on "not moved" with a shift:
   stop that.
4. On `InTheWay`: say nothing, try again in 10 minutes or when nobody is in the beam. After three
   in a row over 30 minutes: "Something new stands in the light. **Scan again** / **It stays
   there**".
5. Before any white picture: if a track is in the beam, wait.
6. `projector-moved-seen-without-white` must use the same two rules on the edges it compares:
   leave out cells where something differs, and ask for agreement on opposite sides.
**Files:** `vision/placed.rs`, `vision/follow.rs`, `app/editor/follow_run.rs`,
`app/editor/placed_check.rs`, `app/editor/lab/placed.rs`.
**Needs:** nothing. Do it first, by itself.
**Risk and fallback:** It says "in the way" more often than needed. That is the right mistake: the
scene stays. Where the light runs off the camera's picture, that side has no vote.
**Done when:** the drawn cases become tests. In my script, 36 cases (two cameras; nobody, four
people or a cat; the projector really moved by 0, 6 and 20 px): 26 right, 10 "something is in the
way", **none wrong**. Visible: sit in the beam for ten minutes and nothing moves.
**Size:** small. **Value** 5. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.
