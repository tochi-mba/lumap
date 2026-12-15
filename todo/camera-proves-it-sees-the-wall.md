---
id: camera-proves-it-sees-the-wall
title: A camera must prove that it sees the projector before lumap uses it
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/framing.rs, crates/lumap-session/src/scan/story.rs, crates/lumap-app/src/editor/panels/scan/preflight.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-app/src/editor/panels/scan/adjust.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs, crates/lumap-app/src/editor/lab/placed.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-session/src/scan/extra_cams.rs, crates/lumap-app/src/editor/record/app.rs]
depends: [one-honest-camera-light]
added: 2026-12-15
---
The owner asked for this in so many words: never assume that a camera faces the projection; show
some light and be sure the camera sees it before it is used. This task is the signal, the judge,
the five answers, and the scan that uses them (steps 1 to 4 of the plan). Aiming on the wall is
aim-a-camera-by-the-wall, the rule for every other feature is every-feature-asks-the-camera-first,
and reading the answer from a running show is camera-checked-from-the-show.

What is wrong: **The check before a scan cannot tell the projector from a lamp, a television or
light bounced off a wall.** Seen in the code.
- *You meet:* a camera that faces the sofa is told "the projection runs off the left, right, top
  and bottom", and may scan anyway. In daylight a camera that faces the wall perfectly is told it
  "can't see the projector's light. Point the camera at the wall".
- *Evidence:* `lumap-vision/src/framing.rs:check` takes one white photo minus one black one and
  keeps what got brighter (lines 172-193). There is no test of shape, timing or which projector. A
  stray patch is dropped only when it is under a twentieth of the largest (337-343), so with no
  projection in view the television *is* the largest. Under 15 levels of brightening it says
  "Blind" (180-183), and Blind cannot be overridden (`is_blocking`, 88). While you aim, the live
  picture is compared with the black photo taken *before you moved the camera*
  (`lumap-session/src/scan/story.rs:208-220`).

What is wrong: **Every camera feature except the scan trusts the camera blindly.** Seen in the
code.
- *You meet:* the pill says "camera ready" for a camera that looks at the ceiling.
- *Evidence:* `preflight.rs:294-295` needs only a picture. The full list is in the section below.

What checks this today.

| Check | Where | What it misses |
|---|---|---|
| Framing check in a scan | `framing.rs:check`, `session_tick.rs:260-305` | Lamp, TV, bounced light, which projector; wrong words in daylight |
| Live aiming after a bad framing | `story.rs:aim`, `panels/scan/adjust.rs` | Compares with a photo from before the camera was moved; only inside a scan; only on the laptop |
| Place by light | `panels/scan/place_by_light.rs` | Needs a scan first; second cameras only; a warm lamp passes |
| Projector position check | `lab/placed.rs`, `placed_check.rs` | Needs a scan; flashes by itself; "no light" mixes up a camera turned away and a projector that is off |
| Extra cameras in a scan | `extra_cams.rs:284-299` | Uses the brightness of the whole picture, so bounced light is enough to join |

Used with **no check at all**: people tracking, zones, shadows and light painting
(`live.rs:657-747`), presence (same), recording and its crop (`record/app.rs:40-59`, `290-313`),
finding a controller (`scan/beacon.rs`), room brightness (`live.rs:756-763`), the companion, the
camera content. Touch (`lumap-vision/src/touch.rs`) is not connected to anything yet, so it can be
built with the check in it.

The signal.

Not plain white. The projector shows a **patchwork**: 6 x 4 large squares, half light and half
dark, in an arrangement of its own. Every so often all squares **swap** (light becomes dark), in a
fixed slow rhythm.

- **The rhythm:** 16 steps of 0.4 s: `+++-++-++---+---`, then again. `+` is the picture, `-` is
  its opposite. One round is 6.4 s with 8 swaps, never more than 2 in any second. The limit asked
  for was 3. The accessibility rule for flashing (WCAG 2.3.1) allows 3 *flashes* a second, and a
  flash is two changes: this is a third of that. Each swap fades over 0.1 s. Greys only, never
  saturated red.
- **Why no room does this by itself:** a spot counts only if its brightness follows that rhythm.
  Then the spots must also form the right arrangement of light and dark squares, all with the same
  delay. A lamp follows no rhythm. A television follows its own. A person follows nothing.
- **Why light bounced off the walls does not count:** half the squares are always lit, so the
  total light hardly changes, and a camera facing the sofa sees almost nothing swap. Whatever does
  swap there swaps all one way, and the rule needs both. Plain white fails exactly here: it lights
  the whole room.
- **Why a phone that sets its own exposure copes:** the total light stays level, so the phone has
  little to react to, and the rhythm never holds one state for more than 1.2 s.
- **Which projector:** each has its own arrangement, and they take turns, the others black (as
  `outputs.rs:326-334` does already). Two that overlap are therefore never mixed up.
- **The delay:** the rhythm fits at only one delay, so the same 6.4 s measure it, up to 3.2 s
  late.
- **How much it sees, and which part:** every spot knows whether it belongs to a light or a dark
  square, so lumap can lay the 6 x 4 grid over the camera's picture. Squares beyond the picture's
  edge are *out of view*; squares inside it that do not answer are *blocked or very dark*. Those
  are two different pieces of advice, which today's check cannot separate.
- **Which way up:** the arrangement looks different turned or mirrored, so the same check sets the
  camera upright by itself, and can say "this is a reflection in a mirror or window".

How to judge it (all plain arithmetic, in `lumap-vision`):
1. Shrink each camera picture to 32 x 18 averages. Keep 6.4 s of them with the time each arrived.
2. Take out slow drift: subtract each spot's own average over about 2 s.
3. For each possible delay (0 to 3.2 s), correlate every spot with the rhythm. Add up the spots at
   0.7 or more (either sign). The best delay wins. This is under a million multiplications.
4. Yes needs at least 4 spots of *each* sign at that one delay, and 80 % of them in the right
   squares of one arrangement, laid on in one of the 8 ways (turned, mirrored). If two ways fit
   equally, say "sees it" and give no direction.
5. Work out the weakest light that *would* have been found, from the noise left over. If that is
   worse than 2 levels of 255, or the picture is burnt out, or too few new pictures came, the
   answer is "cannot tell", never "does not see it".

In the made-up model (block brightness only, steps 1 to 3 and the both-signs rule, no arrangement
test): found 76 of 78 times when the projection was in view, including daylight that left only 1.5
levels of 255, a television with a lamp and somebody walking by, uneven delay, and a 1 s stall
(the two misses). Found 0 of 101 times when it was not, including bounced light and the same
television. At 0.3 levels it found nothing, which is where "cannot tell" must be said. Real
cameras compress and sharpen, so the 0.7 and the 4 must be set from recorded pictures of real
rooms.

The words.

Five answers, the same everywhere (card, scan sheet, go-live, phone, wall):

| Pill | Means | The one thing to do |
|---|---|---|
| **Sees all of it** (signal) | All squares, with room to spare at the edges | Nothing. "1.2 s behind." |
| **Sees part of it** (warning) | Some squares are out of view, or blocked | "Turn the camera left", "Move it back", or "Something is in the light, lower right" |
| **Does not see it** (danger) | Good pictures, no patchwork in them | **Aim it** |
| **Cannot tell** (warning) | Too bright, or too few pictures | "Too much daylight. Close the curtains or try after dark." |
| **Not checked** (grey) | Never, or something changed since | **Check it** |

A camera meant for something else shows **Watches the room** or **Watches the desk** in grey, and
nothing else is ever said about it.

Cameras that are not meant to see the wall.

Each camera answers one question, **What does it look at?**: **The wall**, **People in the room**,
or **A desk**. The start value comes from its role: Main, Second view and Audience view look at
the wall; Drawing at a desk; Film only has no duty to see anything. Where a check says **Does not
see it**, the second button is **It is not meant to**. One click, never asked again. A show whose
only camera faces the sofa for presence is therefore never nagged. Only **Scan** then says "This
camera watches the room. Turn it to the wall to scan."

When the answer stops counting.

| What happened | How lumap notices | Then |
|---|---|---|
| The camera moved a little | `moved.rs` with a scan; without one, the same comparison (`shift::estimate`) with a small picture kept from the check | **Not checked**, "the camera moved" |
| The phone was picked up | The whole picture slides or cannot be matched for 2 s | Same, at once. Back in the same place: the old answer returns by itself |
| It reconnected | A new stream in the hub | First picture still matches the kept one: the answer stays |
| Turned, flipped, cropped, another size | The view changed | The answer is turned with it; another size: not checked |
| Projector moved to another display, or zoomed | Display or size changed; or the position check | Not checked |
| lumap restarted, or 12 hours passed | The time kept with the answer | Kept while the picture matches, shown as "checked yesterday" |

It is *shown* as grey. It becomes a question only when something is about to use the camera.

The plan: Does it see the projector?.

**What:** the patchwork check, the five answers, aiming on the wall, and a rule for every feature,
as designed above.
**Why you would notice:** lumap stops working with a camera that looks at the sofa, and setting up
a camera becomes "watch the wall until it says Got it".
**How:**
1. `lumap-vision/src/sighting.rs`, pure: `Patchwork::for_output(index)` (an arrangement with 12
   light squares where no 3 x 3 patch repeats, even turned or mirrored, so any 3 x 3 patch in view
   says where it is; a quick search found three such arrangements that also differ from each
   other, and found none for 3 x 2 patches; with less than 3 x 3 in view say "sees part of it" and
   no direction), `RHYTHM`, `render(state, level, dots)`, and `Judge { push(thumb, time),
   verdict() }` giving `Sighting { answer, projector, lag, squares: [Seen | OutOfView | Dark; 24],
   turned, mirrored, floor }`.
2. `lumap-session/src/sighting.rs`: the run (one projector at a time through
   `Editor::scan_pattern`, gentle then bright, all cameras at once), the kept answers by camera
   key with a small picture and the time, and the "stops counting" table. One question for
   everybody: `Editor::sees_wall(key) -> Sees`.
3. `CameraSlot.looks_at` and `CameraSetup.looks_at` (`Wall`, `People`, `Desk`), optional with a
   default from the role, so no schema bump. Answers are kept beside the scans, not in the show:
   they belong to the room.
4. Scan: `session_tick.rs` runs it first and starts with the delay already known. `framing::check`
   stays for the finer advice (small, dim, washed out). `story.rs:aim` goes.
5. `placed_check.rs` uses it and waits for a click. The patchwork passes through the gate of
   `night-gate-and-quiet-hours` like every other light.
6. Second step, separately: reading it from the show, together with
   `projector-moved-seen-without-white` and after `camera-expectation-off-frame-loop`.
**Files:** the two new ones; `scan/session_tick.rs`, `scan/story.rs`, `scan/extra_cams.rs`,
`scan/beacon.rs`, `placed_check.rs`, `live.rs`, `live_camera.rs`, `record/app.rs`,
`panels/scan/adjust.rs`, `place_by_light.rs`, `panels/steps/camera.rs`,
`core/project/camera_slot.rs`, `docs/`.
**Needs:** `one-honest-camera-light`'s "is there a live picture". The camera row is being built by
another worker: agree on the pill's place.
**Risk and fallback:** a false "does not see it" would be maddening, so doubt always reads
**Cannot tell**, and **Scan anyway** stays in every state but a dead camera. The limits are set
from real pictures. If the arrangement cannot be laid on, say "sees it" without a direction.
**Done when:** tests with made-up pictures cover all the awkward cases above, with 0 false yes in
10 000 runs of lamp, television, person and bounced light; a test shows never more than 2 changes
in any second; on the rig, turning the phone to the sofa says **Does not see it** within 10 s and
turning it back says **Sees all of it**, with nobody touching the laptop.
**Size:** large (three parts: check and answers; aiming on the wall; feature rules). **Value** 5.
**Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

What a scan's first seconds need from the same proof, so that it is shown once and not twice:

What the start of a scan needs from the camera's proof.

The proof that a camera sees the projector is `camera-proves-it-sees-the-wall`: the "patchwork",
large squares, half lit, that swap with their opposite in a slow rhythm for 6.4 s. It is not
repeated here. The scan's start needs these answers from it, for each camera:

| Needed | Used for |
|---|---|
| Which projector it saw | Scan that one, refuse the others with a reason |
| How much of the projector's picture is in view, and which squares are outside it or blocked | Framing, before any stripe is shown |
| A mask of the spots that did **not** swap | The anchor of `one-exposure-for-all-photos` |
| Camera pixels per projector pixel, from the grid laid over the picture | The finest stripe worth showing (3), the size check (4) |
| Delay: the usual value, the slowest, and the number of changes it rests on | How long the first patterns wait, before the scan has measured its own |
| Exposure: did the anchor hold still over the last round, and can it be locked | Whether to wait before the first photo (2), the first gains (1) |
| When it was proved, at what picture size, and whether the camera was opened again since | Opening a camera again can shift its view by up to 100 px (`fitting.md`), so an old proof must not be trusted |

One thing to settle with that design: it finds a delay of up to 3.2 s. The saved logs hold one
scan with a usual lag of 1.2 s whose slow photos came 3.4 s later still, and `fitting.md` notes
over 4 s at one spot. For those the scan must go on measuring by itself.

What the same seconds of light give the scan for free, if the run keeps **full-size colour
frames** and not only its small averages:

- **White and black at one exposure.** The brighter and the darker of each pixel's two states (see
  2). Both are averages of many frames, and both are in colour, so the room-light photo comes with
  them.
- **What clips.** The share over 245 in the lit state decides whether the dim set (5) is needed.
- **Focus.** How many camera pixels a square's edge takes to go from dark to light. Blur is then
  found before the scan and not after it.
- **The camera's curve, in part.** Only when both the gentle and the bright round are run: two
  levels.
- **The spread of the delay.** Eight changes a round, not one.

If the proof is missing, old, or says "cannot tell", the scan starts as it does today: black
lead-in, white, black, framing check.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
