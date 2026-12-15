---
id: patterns-that-say-their-number
title: Every frame says which pattern it shows
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/scan/extra_cams.rs]
depends: [one-exposure-for-all-photos]
added: 2026-12-15
---
The plan: Patterns that say their number.

What: Tint the light of each pattern in a repeating cycle of three, so that the average colour of
the lit area says which pattern a frame shows.
Why: 17 to 58 % of the photos were taken on the clock because fine stripes look alike from afar,
and extra cameras are always on the clock. A late frame there is a silent error. It also ends
waiting longer than needed.
How: The bright stripes go white, white with 25 % less blue, white with 25 % less red, and round
again, with inverses in the same cycle. Per frame, average B/G and R/G over the lit pixels,
divided by the same ratios in the white photo, and take the nearest of the three states. Accept
the frame when it shows the new state in two distinct frames running. The state before it means
"still the old one", the third means a pattern was missed. Decode on green alone, so the tint does
not enter the stripes. Averaging over thousands of pixels survives compression, which mostly blurs
colour finely, not broadly. The three states are re-learnt from the first three patterns, so a
moving white balance does not matter much.
Files: `graycode.rs` (a tint beside each `PatternFrame`), `session_tick.rs` (`gray_frame`), new
`crates/lumap-session/src/scan/tag.rs`, `sync.rs`, `extra_cams.rs`.
Needs: nothing. Works with `one-exposure-for-all-photos`.
Risk and fallback: strong colours on the wall or little light weaken it. If the three states are
not at least 4 times their own scatter apart after three patterns, go back to `Detail` and the
clock for this camera, and log it. Patterns must be held, not blended, or an unmixing patent comes
near.
Done when: with a fake camera whose lag jumps between 0.3 and 3 s and which drops frames, no photo
is of the wrong pattern in 50 runs, and none is on the clock. On the wall: the log line says "0 on
the clock" over the Wi-Fi phone.
Size: medium. Value: 4. Sure: 3 (the colour margin is my estimate; it has not been tried on a real
stream).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
