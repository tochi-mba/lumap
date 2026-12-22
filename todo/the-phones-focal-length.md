---
id: the-phones-focal-length
title: lumap learns the phone's lens from right angles and from a nudge
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/stereo_pose.rs, crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---
The plan: The phone's focal length, and how it gets better for free.

What: Start from what phones have, then improve it from right angles and from any two scans
between which the phone turned and the projector did not.
Why: It is the only number `depth-from-one-scan` must assume. It hardly moves the projector or the
angles (88.7, 89.3, 87.4 degrees at 850, 880, 911), but a face's width to height goes off by about
`sin^2(turn) x error`: 10 % of focal is 4 % on a wall at 40 degrees, 1 % at 20 [calc]. Gain
[real]: two scans, 7 degrees apart, one answer from nine different starts: 911 +/- 1.3 %; holding
k1 at 0.03 gives 890.
How:
1. Guess: 0.70 of the picture's width, error 15 % (a 16:9 picture). Other shapes: scale by the
   diagonal.
2. Right angle: two level directions 60 to 120 degrees apart: `f^2 = -(v1 . v2)` from the middle,
   in px. Error from the directions; weight 1 degree for "is it really square". Rooms are not
   always: 763 from one pair here. Never one pair alone against the guess by more than 2 errors.
3. Turned phone: pair up the two scans through the projector pixel (601 pairs here). Solve `f`
   (shared), k1, turn (3) and direction (2), from camera to camera only. That pair *is* plain and
   square-pixelled, so nothing about the projector enters. Start the turn from the middle shift of
   the pairs.
4. **Accept only if the projector stood still**: misfit under 1 per pair (0.05 here). Pairs where
   it had moved gave 4 and more.
5. Do not pretend it only turned: ignoring the 2 cm it also moved gave 987 instead of 911.
6. Combine guess, angle and turn by their errors. Keep it with the camera (`lenses-remembered`).
Files: new `crates/lumap-vision/src/calib/focal.rs`; `stereo_pose.rs` (`SameSpot` should carry the
focal it could measure); `scan/room3d.rs`.
Needs: `depth-for-every-reading` (done). Gives: focal to stages four and seven.
Risk and fallback: steady-video crop or zoom changes the focal between apps: key it by camera and
picture size, and compare every time. Nothing but the guess: say shapes are "about".
Done when: two synthetic scans, camera turned 5 degrees and moved 1 % of the distance, give the
focal within 2 %, and a projector moved by 10 px between them is refused. On the wall: scan, nudge
the phone, scan again; the second scan says the focal length is known within 3 %.
Size: small. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/stereo_pose.rs (`SameSpot`),
crates/lumap-session/src/scan/room3d.rs, and the calibration maths beside
crates/lumap-vision/src/calib/directions.rs, where the new `calib/focal.rs` goes.
`depth-for-every-reading` is no longer on the list. `lenses-remembered` is still open: until it
is done, keep the focal length with the scan, not with the camera.
`square-on-wall-focal-error-3pct-at-60deg` is the test that shows what a wrong focal costs.

UI/UX: there is nothing to press. What a person notices: the sizes and shapes lumap gives
(a door "about 82 by 204 cm", a circle that is round on a side wall) get better after they nudge
the phone and scan again. Three places speak, in plain words, never "focal length" on screen:
- While only the guess is known, sizes and true shapes say **about**.
- After a second scan with the phone turned: the finish sheet says "lumap now knows this camera's
  lens. Sizes are right to about 3 %."
- When the second scan is refused because the projector moved between the two: say nothing
  alarming and change nothing; the scan itself is still used. In the scan's details (the expert's
  place, crates/lumap-app/src/editor/panels/scan/done.rs): "The projector moved between the two
  scans, so the lens was not measured."
The expert gets the number in the scan's details: "Lens: 911 px, +/- 1.3 %, from a turned
phone". No colour-only signal; the line is text. Nothing here can touch a live show. Guide:
docs/rig/scan-details.md (how lumap learns the lens, and the tip "nudge the phone and scan
again"); CHANGELOG line.

Done looks like, added to "Done when" above: a session test runs two synthetic scans through the
real scan road and reads the sentence on the finish sheet's data; a test that zoom or a different
picture size is treated as another camera.

Size: one change (it is marked small).

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-the-phones-focal-length.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (priority inversion): depth-from-one-scan is priority 1 and has this one in its depends.

Note (2026-12-22, lane-next): Written and read on a branch of the fourth crew (w4/the-phones-focal-length, in the backup branch claude/lumap-todos-1f7576-crew4), then built by the lane and SENT BACK: its own tests fail. stereo_pose::tests::a_nudged_phone_gives_its_focal_length_within_two_percent gets Err(Disagree), and scan::room3d::tests::a_nudged_camera_says_what_its_lens_is_and_another_size_is_another_camera gets no lens. A builder starts from those two tests; never loosen the two per cent.
