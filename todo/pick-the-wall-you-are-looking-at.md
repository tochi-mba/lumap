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

**Needs:** `one-model-of-the-room`, `depth-from-one-scan`, `follower-slots-and-zone-overrides`.

**Done when:** Deterministic unit tests in a 3-wall synthetic room verify: (a) facing each wall selects that wall; (b) surfaces behind or nearly parallel to the viewer are rejected; (c) +/-10 deg head jitter does not flip the winning wall before hysteresis/dwell; (d) fallback without `V` selects sensibly by proximity and legibility.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
