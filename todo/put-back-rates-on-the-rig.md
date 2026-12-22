---
id: put-back-rates-on-the-rig
title: Measure how often Put it back is right on the real rig
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/realign/rates_tests.rs]
depends: []
added: 2026-12-20
---
The 95 % what-moved rate and the zero false alarms come from drawn rooms. Log the verdicts from real knocks and daylight changes on the rig (tryout/bump-the-projector-and-put-it-back.md), compare, and write the figures into docs/rig/alignment.md.

## Checked against the bar (2026-12-22)

What is wanted, in plain words: lumap's promise that "Put the picture back" names what moved 19
times of 20, with no false alarm, was only ever measured on drawn rooms
(`crates/lumap-vision/src/realign/rates_tests.rs`). Measure it in the real room and write down
what was found, whatever it is.

How: follow `tryout/bump-the-projector-and-put-it-back.md`. At least 20 real knocks of the
projector (small and large), 10 of the camera, 10 daylight changes (curtains, a lamp) and 5
moved pieces of furniture. For each, note what was done and what lumap said (the verdict is in
the log and in the answer of `/lab/projector_check`). Count right, wrong and "scan again".

No UI: nothing in the app changes. If the real rate is below the stated one, change the figure
in `docs/adr/0009-bumped-put-it-back.md` and `docs/rig/alignment.md` to the true one and add a
to-do for the cause; do not leave the drawn-room figure standing as the promise.

Done looks like: a table of the counts in `docs/rig/alignment.md`, the try-out card ticked
with the date, and any wrong repair written up as its own to-do with the log lines.

Size: one evening on the rig. It needs a person in the room; an agent alone cannot finish it.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
