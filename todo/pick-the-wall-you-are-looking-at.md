---
id: pick-the-wall-you-are-looking-at
title: Score every mapped wall by where the viewer stands and faces, so followers pick the right surface
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-session/src/state/ambient.rs]
depends: [depth-from-one-scan]
added: 2026-12-17
---

Once follower slots can move a screen or companion between walls, manually wiring every zone transition to every wall quickly hits a ceiling. In an L-shaped room, desk corner, or kitchen, lumap already knows where mapped surfaces sit in 3D and where the viewer is standing.

The plan: Pure geometric visibility + legibility scoring per surface, with hysteresis.

**What:** New pure module `crates/lumap-vision/src/gaze_score.rs` that ranks every candidate surface for a follower slot given viewer position `P`, optional forward gaze/torso direction `V`, and each surface's 3D pose and SafeMap quality.

**Why the user would notice:** Walk around a room or turn from the counter to the dining wall and your follower screen glides to the wall you are actually facing, never to an oblique wall behind your shoulder or onto shadowed clutter.

**How:**
1. For viewer position `P` and forward vector `V`, score each mapped surface `S` with center `C`, unit normal `N`, area `A`, and SafeMap legibility score `L`:
   - Viewing-cone check: angle between `V` and `(C - P)` within configurable comfortable FOV (default +/-45 deg horizontal).
   - Surface-facing check: `dot(N, normalize(P - C)) > min_facing` so surfaces angled steeply away are skipped.
   - Apparent size weight: projected solid angle (`A * facing / dist^2`), balanced with `L` (focus and shadow clarity from SafeMap).
2. Add hysteresis margin plus minimum dwell timer (default 600 ms) before switching away from the currently active surface so slight head turns never cause ping-ponging.
3. Fall back cleanly to proximity + active zone membership when viewer gaze direction `V` is unavailable (e.g., coarse webcam zone tracking without shoulder/face orientation).

**Files:** new pure `crates/lumap-vision/src/gaze_score.rs`, wired into `lumap-session/src/vision.rs` and `lumap-session/src/state/ambient.rs`.

**Needs:** `one-model-of-the-room` (done), `depth-from-one-scan`, `follower-slots-and-zone-overrides` (not on the list: done or renamed).

**Done when:** Deterministic unit tests in a 3-wall synthetic room verify: (a) facing each wall selects that wall; (b) surfaces behind or nearly parallel to the viewer are rejected; (c) +/-10 deg head jitter does not flip the winning wall before hysteresis/dwell; (d) fallback without `V` selects sensibly by proximity and legibility.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/gaze_score.rs` is new. The
follower it serves is `crates/lumap-core/src/follower.rs`; the session side is
`crates/lumap-session/src/vision.rs` and `state/ambient.rs`, as the task says. The three
"Needs" (`one-model-of-the-room`, `depth-from-one-scan`, `follower-slots-and-zone-overrides`)
were to-dos; only `depth-from-one-scan` is still on the list (2026-12-22) and it is in
`depends`. The other two are gone from the list: check in the code that what they promised
(one model of the room; follower slots) is really there before claiming.

UI/UX: the person sets nothing to get this: a follower just lands on the wall they face. What
they can see and change, in Ambient, on the follower's card (where its walls are listed today):
- one switch, "Follow where I look", on by default when a camera can tell direction; with a
  camera that cannot, the card says "Following where you stand (this camera cannot tell which
  way you face)".
- one line that says why it is where it is: "On the dining wall: you are facing it." This is
  what stops the feature feeling random.
- for an expert, under the card's details: the cone (default 45 degrees each side), the wait
  before it moves (600 ms) and the margin, each a labelled drag value with a parameter address,
  so OSC, MIDI and undo work.
- Mistakes and failures: no wall passes the test ("No wall in front of you is good enough to
  read on: staying where it is"); the camera stops ("Camera lost: staying on this wall"). It
  never jumps to a wall behind the person and never blinks between two.
- A move is a glide over about half a second, never a cut, and never crosses a person's face.
- Live show and blackout: followers obey blackout and the master as today; nothing of the
  editor goes on a wall.
- "Lock on this wall" (already on the card: "Followers are locked on their walls. Click to
  resume following.") wins over this scoring.

Done looks like: the task's unit tests, plus a session test that feeds a walking viewer through
the fake camera and sees the follower's surface change once, after the dwell, and a UI test in
`ui_tests/ambient_tests.rs` that finds the switch and the reason line by name. Guide:
`docs/ambient/presence.md`; CHANGELOG line.

Split when taken: 1. the pure module and its tests; 2. wiring into the follower with the
reason line and the switch.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
