---
id: nobody-means-nobody
title: Presence asks every camera, and 'I cannot see' never counts as empty
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/presence.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: [what-the-camera-should-see, somebody-not-something, position-check-stops-flashing-the-room]
added: 2026-12-15
---
The plan: Nobody means nobody.

**What:** Presence from all cameras, where "I cannot see" never counts as "empty".
**Why the user would notice:** The room does not go dark on people on the sofa, and does rest when
they have gone.
**How:** each camera says *somebody*, *nobody* or *cannot see* (stuck, black, carried, too dark,
most cells differ). One *somebody* is enough. *Nobody* needs at least one camera that can judge,
and no camera whose last word was *somebody* and which has gone blind since: that state is held,
with the words "Last seen 4 min ago. The phone's picture has stopped." Held for an hour, then the
clock takes over. Somebody last seen in the middle of a view, not at its edge or a door, gets
twice the quiet time. People who stay inside one small rectangle for ever are a television or a
poster: ignored, and shown as *Ignored here* with a way back. The user can draw *Ignore this* too.
Pets: not people; a switch *Pets count too*.
**Files:** `core/presence.rs` (a *cannot see* state), `session/state/ambient_presence.rs`,
`session/eyes.rs`, `panels/steps/ambient/presence.rs`.
**Needs:** `what-the-camera-should-see`, `position-check-stops-flashing-the-room` (pause instead
of reset), `somebody-not-something`.
**Risk and fallback:** Never rests because one camera is wrong: the card names the camera that
says *somebody* and where.
**Done when:** tests: sofa camera *somebody* and wall camera *nobody* stays awake; sofa camera
stuck holds; a drawn television for an hour still rests.
**Size:** small. **Value** 5. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.
