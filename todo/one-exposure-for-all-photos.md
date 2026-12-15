---
id: one-exposure-for-all-photos
title: Every photo of a scan is brought to one exposure before it is read
status: open
priority: 1
area: scan
files: [crates/lumap-sources/src/live_input/camera/mod.rs, .claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/trouble.rs, crates/lumap-session/src/scan/checks.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/framing.rs, crates/lumap-vision/src/focus.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-15
---
First of the capture tasks: reading the greys, the direct light and the clean photo all start from
it.

Weak points, and where each was found.

| Weak point | Evidence |
|---|---|
| **The camera changes its exposure between photos and nothing corrects white against black.** | Measured. The anchor should never change, yet the gain ran from 0.47 to 1.03 in scan A and 0.48 to 1.00 in scan B: a factor of two. White minus black, the number that framing, the decode gate, trouble and focus all start from, read 41 levels (median) in scan A where the corrected value is 96, and 47 against 66 in scan B. |
| **The coarsest level-stripe pair is the worst case, and the decoder skips it.** On 1080 rows that pattern lights only 56 rows (5 %) and its inverse 95 %. `Decoder::finish` balances a pair only when 40 to 60 % is lit. | Code, and measured: gains 1.03 and 0.47 (A), 0.96 and 0.48 (B) within that one pair. Of the pixels that pass today's gate, 9 % (A) and 7 % (B) have this pair the wrong way round before the threshold. They end up unread or thrown out. |
| **Where a pair is balanced, the whole-picture mean is a poor measure.** | Measured, scan A: second pair 0.85 by the mean, 0.63 by the anchor. |
| **The finest stripes cannot be seen.** | Measured on directly lit pixels. Stripes 2 px wide keep 1 to 3 % of white minus black (best tenth of the pixels: 3 to 7 %). Stripes 4 px wide keep 1 to 9 % (best tenth: 4 to 32 %). The decoder asks for 30 %. So 4 of the 46 photos never help, and 4 more help only in a few places. |
| **Every camera is asked for 1280x720.** `PREFERRED_SIZE` in `live_input/camera/mod.rs`; I found nothing that sets another size. | Code, and all 17 saved scans I looked at are 1280x720. One camera pixel is about 3 projector pixels on this rig (`fitting.md`). |
| **Many photos are taken blind.** | Scan logs: 12 of 50, 25 of 50, 29 of 50 and 8 of 48 photos were on the clock (17 to 58 %). Two careful scans had none. One of those logs shows 1.2 s of lag with 3.4 s extra on the slow ones. |
| **Clipped places get advice, not another photo.** | Code (`trouble.rs`). Close-ups do use dimmer light, but box by box, after the scan. Measured: 3.2 % of the white photo clipped in scan A, and 1.6 % of the *black* photo in scan B, where the camera had opened up. |
| **White is photographed first**, while the exposure is still moving after black. | Code and the gains above. |
| **The room in colour without the projector is never kept.** `black.png` is grey. | Code. |
| **Nothing notices a nudged camera or changed daylight until the scan is over.** | Code: `late_pair` in `checks.rs` looks at contrast only. |
| **Frames carry no arrival time.** `Slot` holds the newest frame and a count. | Code. |

Two things that turned out **better** than expected, which should steer the other stages:

- **Noise is not the limit.** Flat areas of the white photo carry 0.42 (A) and 0.49 (B) levels of
  noise. Averaging all 44 stripe photos only brings that to 0.27 and 0.29, and edge-to-noise
  improves by 12 % and 10 %. What limits the picture is exposure, clipping and resolution. (The
  low noise is partly the codec wiping fine texture, which no averaging brings back.)
- **The patterns check themselves.** Light adds up, so pattern plus inverse must equal white plus
  black at every pixel. After the anchor correction this held with a pixel-to-pixel spread of 1.5
  to 6 % in both scans. The median was within 5 % for five of six pairs in scan A. In scan B it
  was 7 to 24 % too high for all six, which points at the white photo's own gain: bounced light
  reaches the anchor there.

The plan: One exposure for all photos.

What: Work out how much the camera changed its exposure in each photo and undo it before anything
is compared. Two independent measures: the unlit anchor, and the rule that pattern plus inverse
equals white plus black.
Why: Removes the largest measured error of the stage. Framing, the decode gate, trouble, focus and
the careful-scan judge all start from white minus black, which is off by a factor of 1.4 (B) to
2.3 (A). Measured: the share of the picture passing the gate rises from 27 to 48 % (A) and 35 to
57 % (B). Most of the added part does not read the stripes, so it is probably bounced light and
not a gain. Counting only pixels that also read the seven coarse pairs I tested, the gain is about
24 % more readable area in A and 11 % in B. The user sees fewer holes, and no "too bright to scan"
when it was the phone's doing.
How:
1. Anchor: for pixels with black between 20 and 240 and white under 250, take the ratio
   white/black and find the strongest low peak of its histogram. Pixels within 0.04 of it are the
   anchor. Photo k's gain g_k is the median over the anchor of photo_k / black.
2. Refine by the sum rule. At every lit, unclipped pixel x: P_k(x)/g_k + Q_k(x)/h_k = S(x), the
   same S for every pair (Q the inverse). Alternate: S = median over pairs, then g_k and h_k by
   robust least squares over some thousands of pixels, starting from the anchor. White and black
   join as one more pair. This is what corrects scan B, where the anchor alone leaves 7 to 24 %.
3. With no anchor (the projection fills the view) the sum rule works alone, with black's gain
   fixed at 1.
4. Divide each photo by its gain in 16 bits or f32, never 8. Use these values in
   `Decoder::finish`, `framing::check`, `careful::judge`, `trouble`, `focus` and `glare`. Test for
   clipping on the **raw** photo.
5. Do **not** assume a 2.2 curve. I tried exponents from 1.0 to 2.6: the spread of the sum rule
   was smallest at 1.0 in both scans and grew steadily after it. Phones bend the curve their own
   way. Measure it from the brightness steps of `scan-shot-list`, or leave it alone.
Files: new `crates/lumap-vision/src/exposure.rs`; `graycode.rs`, `framing.rs`, `careful.rs`,
`trouble.rs`, `focus.rs`; `crates/lumap-session/src/scan/workers.rs`; optional gains in
`scan.toml` (`data.rs`); an exposure model in `studio.rs`.
Needs: nothing. Gives every later stage a true white minus black.
Risk and fallback: **`min_bit_ratio` (0.3) must change in the same commit.** Today's contrast is
too small, which by accident lets fine stripes through: at 41 levels they need 12, at 96 they
would need 29, and good fine readings would be lost. Replace the ratio by a noise floor plus a
lower share, tuned on saved photos. If the anchor is under 1 % of the view and the sum rule leaves
more than 10 % spread, use today's gains and write that in the log. Phones that brighten parts of
a picture separately show up as a sum-rule error that varies across the view.
Done when: in `studio.rs`, with a random gain of 0.5 to 2 per photo, valid_fraction is within 1
point of the fixed-exposure run and no more than 0.1 % of pixels are off by over 8 projector
pixels. On the wall: the same room scanned twice gives white minus black within 5 %.
Size: medium. Value: 5. Sure: 5.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
