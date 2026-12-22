---
id: shadow-light-knows-delay-and-blind-spots
title: Shadow effects keep light off places the camera cannot see, and use its measured delay
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadowplay/keep_out.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/room.rs]
depends: [shadow-tricks-keep-out-of-faces]
added: 2026-12-22
---
Split from shadow-tricks-keep-out-of-faces. Two things the guard in shadowplay/keep_out.rs is not told.

1. Blind spots. shadows::from_camera gives 0 (no shadow) for a projector pixel the scan has no camera pixel for, so somebody standing where the camera cannot see counts as nobody. Such pixels must count as unsure and stay dark. The mask needs a second answer (seen or not) beside it.
2. The camera's delay (vision::Shared::delay_and_source). The guard now takes any camera to be late: the rim only comes round somebody who stands still, and the band at the height of heads is dark across the whole picture. While somebody walks, the keep-out distance should also grow as in somebody-is-in-the-light (speed x delay), so that a body, not only a face, gets no colour from a late camera.

Both need a line in render_room_effect in crates/lumap-session/src/room.rs (999 lines: put the arm for the two effects in a new file under room/ in the same change).

Done when: a drawn person half in a blind spot gets no trick light beside the half that is seen, and with a camera 0.6 s late a walking body gets none, both driven through render in room/tests.rs.

## Docs & ADRs to update

- User documentation pages: `docs/design/room-effects.md` (Shadow fill and Shadow monsters).
- UI copy, glossary & validation: the blurb in `crates/lumap-core/src/project/camera.rs`; rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. Try-out: `tryout/still-shadow-with-a-late-phone-camera.md`.
