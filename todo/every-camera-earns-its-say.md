---
id: every-camera-earns-its-say
title: One table says what each camera may be used for now, and no camera gets a place on the wall without proof
status: open
priority: 1
area: camera
files: [crates/lumap-session/src/scan/reorient.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/moved.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: []
added: 2026-12-15
---
The half that needs no proof (a camera with its own map from this scan counts, no other does)
repairs wrong dots on the wall today: build it now. The proof by light is
camera-proves-it-sees-the-wall; what each feature then does is
every-feature-asks-the-camera-first, which reads this table.

What is wrong: **The second camera's eyes are thrown away, and a camera that was not the scan's is
believed blindly.** Seen in the code.
- *You meet:* you stand where only the side camera sees your hand: nothing happens, although that
  camera was in the scan and knows the wall. Or you use another wall camera: your hand moves left,
  the dot goes right, and the dot covers the whole projection however little the camera sees.
- *Evidence:* `watch_vision` listens to one device (`live.rs:671-719`); no live code reads
  `scan.views`. `room.rs:548-554`: any camera whose name differs from the scan's is taken for a
  desk camera facing you, so its picture is *mirrored and stretched over the whole projector*.
  `paint with light` does not even ask (`room.rs:510-512`): it uses the main camera's map for
  whatever camera is on. Shadows only compare the picture's size (`vision.rs:397`).
- This is exactly what you said must never happen: a camera assumed to look at the projection.
- *Fix:* `one-room-many-eyes` and this task.

What is wrong: **Choosing *Main* for another camera changes scans and filming, not watching.**
Seen in the code, also `one-camera-desk` (`live.rs:195-220` against `:671-676`).

What is wrong: **Turning or mirroring a second camera after the scan breaks its map without a
word.** Seen in the code. The main camera's map is turned with it (`scan/reorient.rs`); the extra
ones are copied as they are ("did not move", line 44-46) and `camera_slots.rs: set_slot_view`
(239-249) tells nobody. The branch's dimming notices; the *View* menu and the corner handles drawn
in that view do not.

What is wrong: **In a live show nobody watches whether a camera is moved** (`moved.rs:245`). If
somebody picks up the phone in a show, every place on the wall is wrong until the end. *Fix:* this
task.

Suspected:
- A person walking through a scan is kept as a hole, or as a shape. scan-1-capture and
  scan-6-objects cover it.
- A mirror on the wall shows the projection turned round, so a person seen in it would be put on
  the wall in the wrong place.

What a camera may be trusted for.

The cameras audit designs the proof by light (*Sees all of it / Sees part of it / Does not see it
/ Cannot tell / Not checked*) and `looks_at` (wall, people, desk). This is what the tracked world
does with each answer. **Default: no proof, no place on the wall.**

| What is known of the camera | Trusted for | Not for | You see |
|---|---|---|---|
| **Proved, and the scan is its own** | Everything, at the spots it saw | Spots it never saw | "Sees all of it. Knows the wall." |
| **Proved, not scanned** | Somebody is in the beam; left, middle or right, to about 20 cm; its delay | Touch, shadow art, a shaped dark patch. Dims the *whole* picture only | "Sees the wall. Scan to let it follow hands." |
| **Sees part** | The same, inside that part only. Outside it, it has no vote, also not "nobody there" | The rest | The room map shows its part; "Left third: no camera" |
| **Sees another projector** | That projector's wall | This one's, though the pictures overlap in its view | "Sees Left, not Right" |
| **Two projectors in view** | Each one separately, each with its own map | Mixing them | "Sees both" |
| **Cannot tell** (daylight) | The last places it knew, while the still room in its picture matches the scan; presence | Shadows, dimming by shape | "Too bright to check. Using the check from 18:05." |
| **Lost the proof** (moved, turned, zoomed, another size, projector moved) | From the next picture on: presence only, once it stands still | Every place on the wall. Its tracks are carried 0.5 s, then handed over or let go | "The side camera was moved. The phone has taken over." with **Check it** |
| **Being carried** (its whole picture slides) | Nothing, not even presence | All | "You are holding this camera" |
| **Never proved** | Presence in its own picture, zones drawn on its own picture | All wall places. Never "mirror it over the whole wall" | "Not checked" with **Check it** |
| **Does not see it** | As never proved | As never proved | "Does not see it" with **Aim it** / **It is not meant to** |
| **Meant for people** (sofa, door) | Somebody is there, how many, "sat down", "left"; keeps a person's number while they are out of the beam | Wall places | "Watches the room". Never nags |
| **Meant for a desk** | Hands in its own picture, for drawing; always the mirrored, whole-canvas way, because *you said so* | Wall places, presence of the room | "Watches the desk". Never nags |
| **Seeing itself in a mirror** | Nothing until turned | All | "It sees a reflection" |
| **Black, stuck, gone** | Nothing. It also cannot say *empty* | All | The cameras audit's one sentence and one button |

Four rules that follow:
1. **The loss counts at once, the return must be earned.** One bad sign takes the wall places
   away; they come back after the picture matched the scan photo for 2 s, or a new check.
2. **A person cannot cost a camera its proof.** The match uses only parts of the picture where
   nothing differs now, and "moved" needs the still things on *both* sides of the picture to have
   shifted alike.
3. In a live show nobody sees a message on the wall. The pill turns, the phone remote says it, and
   the next best camera takes over.
4. A feature with no camera left says it on its own card: "Paused: no camera sees this part of the
   wall".

The plan: Every camera earns its say.

**What:** One table in code of what each camera may be used for now, as above, asked by
everything.
**Why the user would notice:** No more wrong dots from a camera that looks elsewhere, and a
sentence that says who took over.
**How:** `session/eyes/trust.rs: trust(camera, projector) -> Trust { wall: None | Rough | Exact,
where: mask, presence: bool, why }`. It puts together: the answer from audit-cameras 1
(`sees_wall`), `looks_at`, whether a scan holds *this* camera's map at *this* turn and size, the
hub's health, and a quick look whether it still stands where it stood: 12 patches from the scan
photo that are outside the projection or on strong edges, matched twice a second within 12 px,
also in a show. Seven of the patches that can be seen now must agree. The whole picture sliding
means "carried". Turning or mirroring an extra camera turns its map too (`reorient_scan` for
`AuxScanView`), or takes the proof away.
**Files:** new `trust.rs`; `session/room.rs: map_hand_to_projector`, `pen_position`;
`live_camera.rs`; `app/editor/moved.rs` (shares the matching); `scan/reorient.rs`;
`panels/steps/camera_slots.rs`.
**Needs:** `camera-proves-it-sees-the-wall` for the proof. Until then: "has its own map from this
scan" counts as proof, nothing else does. That half can be built today and repairs this task's
wrong dots.
**Risk and fallback:** Too strict: a camera is out because a chair moved. Patches vote; three lost
ones do not matter.
**Done when:** a test for every row of the table; a camera without a map moves no dot on the wall;
a 5 px nudge in a live show takes its wall places away within 1 s and the other camera's dot goes
on.
**Size:** medium. **Value** 5. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Note (2026-12-15, todos/camera): Built: the half without proof. ScanData::eye (crates/lumap-session/src/scan/eyes.rs) says whether a scan holds a camera's own map, at the turn it has now; pen, hand dot, shadows, torch, game pointer and companion all go through it, and a turned second camera says so on its card. Left: the trust table itself (needs the proof by light), the twice-a-second look whether a camera was moved in a live show (moved.rs), and turning a second camera's map with its picture.

Note (2026-12-15, todos/camera): The proof by light is built: Editor::sees(camera, projector) and sees_wall (crates/lumap-session/src/sighting.rs), what a camera looks at (crates/lumap-core/src/project/camera_looks.rs), and Sightings::compare, which looks twice a second, also in a show, whether the still part of the picture is the same and stops believing a camera that was turned or carried off after 2 s. It works on a 32 by 18 picture, so a nudge of a few pixels passes it by: the patches from the scan photo are still wanted for that. Left besides: the trust table that puts sees, ScanData::eye, looks_at and the hub's health together, and turning a second camera's map with its picture.
