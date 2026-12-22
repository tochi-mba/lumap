---
id: one-room-many-eyes
title: Your hand is followed wherever any camera sees it
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-vision/src/gestures.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/state/game_input.rs]
depends: []
added: 2026-12-15
---
The owner's words: if one camera can see my hand and one cannot, the one that sees it must still
track it; the same with a person. Three steps, each a change of its own: the world with one
camera; the second camera; the readers, one at a time. Split it when you start.

What is wrong: **One person is several, and several are one.** Seen in the code. The companion
says "somebody came" for a hand or a bright dot and "left" the moment the single camera misses one
picture (`state/companion_runtime.rs:58-104`). Hands are read as "the surest one in this picture",
so two people swap. *Fix:* this task; colours are `a-colour-for-everyone`.

One tracked world.

Every camera that knows the wall gives **sights**; one place turns them into **tracks**;
everything in lumap reads the tracks and never a camera.

```
 camera A --> what changed --> sights --+
 camera B --> what changed --> sights --+--> one clock --> the world: people, hands, torches
 projector's memory of what it showed --+         (who, where, how high, how sure, seen by whom, how old)
                                                          |
        paint, touch, zones, presence, companion, games, dimming, clock that steps aside, room map
```

- **Sight**: camera, *when it was taken*, kind (person, hand, shadow, torch, "something"), box,
  points, how sure, the place on the wall with its error in cm, and the direction it was seen in.
- **Track**: a number for this visit (no face, nothing kept), place on the wall, height over the
  wall and its error when known, speed, how sure, which cameras see it now, who it belongs to (a
  hand belongs to a person), and one of three states: **seen**, **guessed** (for 0.5 s at most),
  **gone**.

**How two sights are known to be the same thing**, first rule that can decide:
1. Two sights from the *same* camera at the same moment are always two things.
2. Both are joined to the same shadow: same person.
3. With two cameras' places known (`room3d()`): the two directions pass within 15 cm of each
   other.
4. On or near the wall: the two wall places lie within each other's error, where the error is a
   *line* towards the shadow, not a circle, because only the height is unknown.
5. Otherwise: one entered as the other did, and they move together for a second. One person in the
   room needs no rule.

When no rule decides, the newcomer waits half a second as "perhaps" and triggers nothing.

**The echo.** The slow phone sees you where you were 1.5 s ago. Compared with where you are *now*,
you would become two people. So each sight is compared with where each track *was* at the moment
the sight was taken. This is the most likely bug in any such system and gets its own test.

**Handing over.** In a drawn test one person walks to and fro between a quick camera (0.12 s late)
and a slow one (0.95 s late) that overlap a little, with 8 % of sights missing:

| Way | Middle error | Worst twentieth | Biggest jump between two drawn pictures |
|---|---|---|---|
| Newest report wins (two streams simply joined) | 20 cm | 106 cm | 97 cm |
| Average of both | 39 cm | 97 cm | 36 cm |
| **One clock**: sorted by when taken, carried on for 0.4 s at most | **7 cm** | 65 cm | 33 cm |
| The same, gliding to the new place instead of jumping | 15 cm | 74 cm | **13 cm** |

The 65 cm is where only the slow camera sees: about a second old, and nothing repairs that. So the
two quick answers are kept apart: **pointing and dimming use the sharp one, drawings use the
gliding one.**

**Which camera to believe at a spot.** `trust = how well it sees that spot (merged()) x size of
the thing in its picture (a hand under 40 px counts less) x how fresh x well lit, not burnt out x
its proof`. The best one steers. Others join only when they are at least half as good. A similar
rule is used in large systems: another camera's reading is taken only if it sees the target better
and from nearer ([MV3DT](https://arxiv.org/html/2606.13127)).

**When cameras disagree** by more than their errors, for longer than a second:
1. Does one camera's picture of the still room no longer match its scan photo? Then that one
   moved; it loses its proof.
2. Does the shadow agree with one? Believe that one.
3. Three or more: the odd one out waits.
4. Else keep the one that was already steering and say: "Two cameras disagree by 12 cm near the
   door. Check them." Never average two answers that disagree: the middle is wrong for both.

**Not seen is not "not there".** A missing sight only counts against a track at spots that camera
can really see: inside its proven part, lit, not behind somebody. When no camera can judge a spot,
the track is "guessed", then "gone", and nothing says "left".

**Left and right.** A place on the wall never depends on mirroring, because the scan's map already
holds it. Which *hand* it is does (`gestures.rs:62-64` assumes a selfie picture). The map also
gives the answer for free: if going right in the picture means going left on the wall, the camera
is mirrored, so left and right are swapped back. The same sign turned round in *one patch* of the
picture means a mirror on the wall: that patch is left out.

**Three people, six hands.** Six numbers, matched to the nearest guess, and each wrist to the
person whose box holds it. More than two hands on one person is a mistake: the least sure waits.
Hands that touch may swap; nothing may break when they do.

The plan: One room, many eyes.

**What:** All proven cameras feed one list of people, hands and torches, with a place, a height
and how sure. Everything reads that list.
**Why the user would notice:** It follows your hand wherever *any* camera sees it, and does not
let go when you turn.
**How:** as in "One tracked world".
1. New pure module `vision/world/`: `sight.rs`, `track.rs` (steady-speed filter, errors in cm,
   states seen, guessed, gone), `join.rs` (the five rules, nearest first; a dozen tracks need
   nothing cleverer), `mod.rs` with `World::take(Sight)` and `World::at(time) -> Vec<Track>`. No
   clock inside: every call gets the time.
2. `session/eyes.rs` owns one worker per camera in use (the worker split of `one-camera-desk` and
   `one-camera-desk`), turns their reports into sights through **that camera's own** map
   (`scan.corr` or `scan.views[id].corr`) and keeps the `World`. The choice of best camera reads
   `ScanData::merged()`.
3. The readers move one at a time behind `Editor::people()` and `Editor::hands()`: paint, hand
   cursor, companion, games, zones, presence. `map_hand_to_projector`'s guess for strange cameras
   goes; a desk camera is one the user called a desk camera.
4. Addresses for shows: `/people/count`, `/people/<n>/x`, `/y`, `/off_wall_cm`, and events *came*,
   *moved on*, *left*.
**Files:** the new ones; `session/vision.rs`, `session/room.rs`, `app/editor/live.rs`,
`live_camera.rs`, `session/state/companion_runtime.rs`, `state/game_input.rs`.
**Needs:** `every-camera-earns-its-say` (not on the list: done or renamed) and `one-clock-for-all-cameras`; audit-people (not on the list: done or renamed)
`look-before-you-move-the-scene` (hands that point at the right place) and
`one-clock-for-all-cameras` (finding people).
**Risk and fallback:** With one camera the world has one eye and must behave as today, only
steadier: build it with one camera first, then add the second. If joining is unsure, show two
"perhaps" and trigger nothing.
**Done when:** in the drawn room with a 0.1 s and a 1.5 s camera: one person walking for two
minutes keeps one number, never two, no jump over 15 cm in what is drawn; a hand hidden from
camera A for 5 s goes on from camera B; three people crossing keep their numbers in 9 of 10
crossings. Visible: cover one camera with your hand while somebody paints, and the line goes on.
**Size:** large (three steps: one camera; a second; the readers). **Value** 5. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

## Added 2026-12-22 (todo review: as the code stands, UI/UX, safety, split; read from the code, not run)

As the code stands. There is no `crates/lumap-vision/src/world/`. The clock half of it
exists in `crates/lumap-session/src/vision_clock.rs` (`Sight`, `Track`, `WorldClock`), and
`RoomClock` in `vision_room_clock.rs` feeds it: `take(&seen, &scan)` for each camera's
`Vision::seen()`, then `lights(now)` and `hands(now)`. The echo test runs through it. The app
does not call it yet: `watching.rs` gives each job to one camera, so step 2 is a second
worker on the wall and a `RoomClock` for each projector, and step 3 moves the readers. Do not
write a second `Sight` and `Track` in `lumap-vision` without deciding which is kept. `crates/lumap-session/src/eyes/`
is a folder (`mod.rs`, `trust.rs`) and `crates/lumap-session/src/scan/eyes.rs` says which
camera may place things on the wall. `map_hand_to_projector` is called from
`crates/lumap-app/src/editor/live_hands.rs`. `ScanData::merged` is in
`crates/lumap-session/src/scan/data.rs`, `room3d` in `scan/room3d.rs`. No `/people/...`
address exists. `every-camera-earns-its-say`, `one-camera-desk` and
`look-before-you-move-the-scene` are no longer on the list.

UI/UX.
- What a person notices: a hand is followed wherever any camera sees it, the line goes on
  when one camera is covered, and the companion no longer says "somebody came" for a hand
  or "left" when one picture is missed.
- When two cameras disagree for more than a second, one sentence where cameras are listed in
  Rig and on the status line: "Two cameras disagree by 12 cm near the door. Check them."
  with a button that opens the camera check. Never on the projector.
- A newcomer lumap is not sure of triggers nothing for half a second; nothing is shown for
  that.
- Nothing about a person is kept: a track is a number for this visit, with no face and no
  picture. Say so on the page that explains cameras.
- The expert's part: `/people/count`, `/people/<n>/x`, `/y`, `/off_wall_cm` and the events
  came, moved on and left, each in `docs/reference/osc.md` and each with a test.
- During a show the tracks feed whatever the show allows (games, paint); they never put
  editor UI on the projector, and blackout is untouched.
- Words to update: `docs/rig/several-cameras.md`, `docs/rig/camera.md`,
  `docs/interactive/hands.md`, `docs/interactive/companion.md`,
  `docs/interactive/game-mode.md`, `docs/plans/people-and-cameras.md`, `CHANGELOG.md`.

Safety. Dimming the light where a person stands reads these tracks. A track that is
"guessed" or "gone" must never switch dimming off early: when unsure, stay dim.

What may read the count (from the review of `one-clock-for-all-cameras`; read from the code).
Until a slow camera catches up, up to 2 s, `WorldClock` counts two people whom a 2 m/s walk
could join as one, with one place. Two merged are one and never none: a sight always ends in a
track, and the track is as fresh as its newest sight. But a second person can go uncounted, and
the place of the merged one is only where one of them is. Nothing reads it today: the eye-safe
beam (`beam.rs`) judges each camera's own picture, and presence, the night layer and the
companion read `Seen` and the room's motion. So for each reader moved:
- The eye-safe beam, and any other dimming that protects eyes, keeps every camera's own sights,
  or its own raster as today, and never only the merged places.
- An empty list is not an empty room. A `RoomClock` holds lights and hands, not people; it
  drops a carried hand, a camera the scan does not know, and any picture over 6 s late
  (`dropped_too_late`), and a track ends 0.5 s after its last sight. "Nobody is here" (presence,
  the night layer, a dark room) goes on needing what it needs today: a camera that sees, and no
  motion.
- `/people/count` is an "at least" while cameras catch up, and its page says so.

Done looks like: the drawn-room tests named above through the session with two fake cameras;
for each reader moved, its own UI or route test still passes with one camera, which is the
proof that one eye behaves as today.
Also: the app itself calls `RoomClock::take` with the reports of both cameras' workers (it has no
caller outside tests today); a test shows that two people counted as one still keep the beam off
both of them; and the handover numbers in the note below are held by a test at the plan's limits
(worst twentieth 65 cm, sharp jump 33 cm, drawn jump 13 cm), or the plan says why another limit
is right.

Split when taken (the to-do says three steps; the third is several changes).
1. The world with one camera: sights, tracks, the states seen, guessed and gone, behind
   `Editor::people()` and `Editor::hands()`, with nothing else changed.
2. The second camera: the five joining rules, the echo test, which camera to believe, what
   to do when they disagree, and its sentence.
3. The readers, one per change: paint, the hand cursor, the companion, games, zones,
   presence.
4. The `/people/...` addresses.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-room-many-eyes.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a9a3b3e4a40d7892b): From one-clock-for-all-cameras, measured on the walk in vision_clock_tests.rs (0.12 s and 0.95 s cameras, 8 % of sights missing, a turn where only the slow camera sees, looked at 10 times a second): middle error 4 cm (limit 7), but worst twentieth 122 cm (limit 65), biggest sharp jump 80 cm (33) and biggest drawn jump 39 cm (13). So the handover limits of the plan are NOT met yet; the walk is not the plan's own, so repeat it in the drawn room before tuning. Only the middle error is held by a test.
