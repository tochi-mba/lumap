---
id: drawn-room-with-people
title: A drawn test room with late cameras and walking people proves the tracking without hardware
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/wall_sim.rs, crates/lumap-sources/src/live_input/camera/fake.rs]
depends: []
added: 2026-12-15
---
One room for everybody: scan-bench needs the same planes, projector and camera. Whoever comes
second adds to the first one's room in crates/lumap-vision and does not start another.

The plan: A drawn room with people in it.

**What:** The test room that all of this is proved in, with no hardware.
**Why the user would notice:** They do not; they stop being the tester.
**How and pass marks:** "Test plan" below. It grows from my script and from scan-1's studio, and
*Simulated Wall* can use it: today its **Sim: Shadow** paints a soft blob; with this a small
person can be dragged through the beam with a height and a distance, and you see what each camera
would see.
**Files:** new `crates/lumap-vision/src/testroom/` behind a feature; tests in `session` and `app`;
`app/editor/wall_sim.rs`.
**Needs:** nothing. **Risk and fallback:** It flatters us: no compression, no strange lenses. Add
blocky noise and uneven arrival from the first day, and keep the list of what only a real room
proves.
**Size:** medium. **Value** 4. **Sure** 5.

**Build order:** 1 now, alone. Then the half of 3 that needs no proof, 9, 7. Then 14, 6, 5. Then 2
with one camera, 10, 2 with two, 4, 8, 13. Then 11 and 12.

Test plan without hardware.

**The room** (`testroom`): planes and boxes with their own brightness and pattern (wall, door,
shelf, a mirror); a projector showing any picture over time; lamps and a sun that change; people
of ellipsoids (head, body, legs, arms with a fingertip) on paths with speeds; cats; a television.
For any moment it gives the truth: each joint in 3D, the projector pixels that hit a body, the
ones that hit a face, and where shadows fall.
**Cameras:** place, lens, size, pictures a second, delay and unevenness, the phone's exposure that
hunts, curve, noise, 8 x 8 blocks, mirrored or turned, and orders: *freeze at 20 s*, *go black*,
*nudge 5 px*, *be picked up*, *unplug*. A delay of *d* is drawing the room as it was *d* ago, so
`FakeCamera::stepped` and `FakeRig` (`sources/live_input/camera/fake.rs`) can feed the real
workers. The world and the judges take times as numbers, so most tests run with no waiting.

| Run | Must hold |
|---|---|
| One person, two cameras (0.1 s at 30, 1.5 s at 12 a second), 10 minutes | Always one person; middle error under 10 cm where the quick one sees |
| Same, quick camera blinded for 5 s | Same number before and after; drawn place never jumps over 15 cm |
| Three people, six hands, crossing | 9 of 10 crossings keep numbers; no hand on two people |
| The same hand seen only by A, by both, only by B | A line painted without a gap over 0.5 s |
| Each camera state of the trust table | No wall place from a camera without proof; no "empty" from one that cannot see |
| Camera nudged 5 px, also in a show | Out within 1 s; back after a check |
| Mirrored camera; mirror on the wall | Right hand stays right; nobody appears twice |
| Follow check with every person of `look-before-you-move-the-scene`, real moves 0, 6, 20 px | Never a wrong move |
| Person still in the beam, 3 minutes | No light over 10 % on the face after the first second |
| Person walking, delays 0.1, 0.6, 1.6 s | The way chosen is the one in the table; share of face time in full light is written to a file and may not grow |
| Shirts 5, 50, 80 % over a film; sunset of 3 hours; a lamp; headlights; haze | Right names; no false shadow after 2 s |
| Touch and hover at 0, 2, 4, 15 cm, cameras 0.35, 1 and 2 m to the side | Limits of `shadow-is-a-second-eye`; refusal beside the projector |
| Television, curtain, cat, empty room with a moving look, 1 hour | Presence reaches *Dark* |
| Two cameras, six hands, given costs | Within the allowance; no model run on an empty room |

Run the slow ones once a night, a ten-second version of each on every push.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Note (2026-12-15, room-parts): testroom.rs in lumap-vision draws a room with depth, shadows, paint and clutter from boxes. It has no people: add them there.
