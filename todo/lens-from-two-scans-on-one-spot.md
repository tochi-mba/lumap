---
id: lens-from-two-scans-on-one-spot
title: Two scans from one spot give the camera's focal length
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/stereo_pose.rs, crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---
Two scans with the camera turned a little and hardly moved give no depth, but they can give its focal length and lens bend, which NotKnown::SameSpot throws away. Tried while the free projector went into the two-scan solver and left out, because it was wrong and sure of itself: with two unrelated cameras 1 to 15 cm apart and 3 m from the wall, about a third of the fits gave a focal length 20 to 300 percent off, some with a stated error under 3 percent. Starting from a pure turn made it worse. What should help: one shared focal length when both scans came from the same camera, the lens bend held from elsewhere, and giving nothing unless several starts agree. Test: turned 5 degrees and moved 1 percent of the distance gives the focal length within 2 percent over many noise seeds, and a projector moved between the scans is refused.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** when a person scans twice without really moving the camera, lumap cannot get depth and says so (`NotKnown::SameSpot`, crates/lumap-vision/src/stereo_pose.rs lines 69, 290 and 380). Those two scans could still tell lumap the camera's focal length and lens bend, which later scans need. A first try gave wrong answers that looked sure, so it was left out. This task is to try again with the three guards named above, and to ship nothing unless the test passes.

**Where it lives:** crates/lumap-vision/src/stereo_pose.rs and crates/lumap-session/src/scan/room3d.rs. Where the result would be kept is todo/lenses-remembered.md (`rig.toml`), which is open: this task only produces the number and its error.

**UI/UX:** almost none, on purpose.
- A person sees one more line in the scan's details when it worked: "lumap learned this camera's lens from the two scans." When the guards refuse, nothing is said: the person did nothing wrong.
- The words for scanning from one spot stay as they are ("Drawn flat: depth needs the wall scanned from two places.").
- No number is used anywhere unless several starts agree. A wrong lens would bend every later scan, so silence is the safe failure.

**Done looks like:** the test in the to-do over at least 50 noise seeds (turned 5 degrees, moved 1 % of the distance: focal within 2 % in every seed that gives an answer, and an answer in most), a projector moved between the scans refused, two unrelated cameras refused; the stated error is honest (truth within two errors in 95 % of seeds). If the test cannot be made to pass, write what was tried as a dated note here and set the to-do to `later`. That is a fair end.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-lens-from-two-scans-on-one-spot.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew4-reader): Do not start this: the same measurement is written (not built) under the-phones-focal-length, in crates/lumap-vision/src/calib/focal.rs, reached through stereo_pose::same_camera and shown under the walkaround's room map. See docs/plans/untested/the-phones-focal-length.md. What only this to-do asks for is a test over 50 noise seeds that the stated error is honest; in a simulation it was with nothing moved, and was not when the projector had moved 3 to 10 px. Close both together once the tests pass.
