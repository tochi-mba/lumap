---
id: realign-keeps-the-light
title: The scan results tell a shadow lit by bounced glow from a dark one
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-20
---
The results' unreached layer shades a glowing shadow and a dark one alike. A softer tint where glow.png marks it would tell the person that a pale wall is lighting the shadow, and what to cover. (The other half of this task is done: a put-back's carried scan keeps the scan's direct light and glow, follow/realign.rs carried_light, with the test a_put_back_keeps_the_scans_direct_light_and_glow.) Check while here that every other place that builds a ScanData from an older one (shift, reorient, adopt, merge, multicam) keeps or honestly drops the light.

## Checked against the bar (2026-12-22)

What is wanted, in plain words: the scan's result can shade the places the projector's light
does not reach ("Not seen by the camera", "Overlay shadowed camera pixels blocked from
projector light" in `crates/lumap-app/src/editor/panels/scan/done.rs`; the layer is built from
`unreached_heat` at about 391). Some of those shadows are not dark at all: a pale wall nearby
bounces light into them, and the scan knows where (its `glow.png`). Today both look the same,
so the person cannot tell which shadow will look grey on the night and what to cover.

UI/UX:
- Where: the same layer of the result, no new switch. A dark shadow keeps today's shade; a
  shadow lit by bounce gets a second, lighter pattern (hatched, not only a paler colour, so it
  reads without colour).
- Words, on hover and in the layer's legend: "Shadow" and "Shadow lit by light bouncing off a
  pale wall: it will look grey, not black. Covering or dimming that wall helps."
- When the scan has no glow reading (an older scan), the layer is as today and the legend has
  one row.
- The legend rows have accessible names; nothing else to press. Never shown in a live show.
- Guide: `docs/rig/scan-details.md`; CHANGELOG line.

The second half ("check while here"): every place that builds a `ScanData` from an older one
(grep found `scan/reorient.rs`, `scan/adopt.rs`, `scan/multicam.rs`,
`crates/lumap-vision/src/shift.rs` and `merge.rs`, and the model to copy, `carried_light` in
`crates/lumap-session/src/follow/realign.rs` 579) either carries the light or drops it and says
so in a comment, each with a test like `a_put_back_keeps_the_scans_direct_light_and_glow`.

Done looks like: a UI test (`ui_tests/scan_first_tests.rs` or `grey_depth_tests.rs` as the
model) that opens the result of a fake scan with glow and finds both legend rows by name; one
test per rebuild path.

Size: one change; if the rebuild paths turn up real losses, give them their own to-do.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md.
