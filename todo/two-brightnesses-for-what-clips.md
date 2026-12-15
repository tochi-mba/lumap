---
id: two-brightnesses-for-what-clips
title: White paint and gloss are read at a dimmer light in the same scan
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/trouble.rs]
depends: [one-exposure-for-all-photos, one-second-pass]
added: 2026-12-15
---
The dimmer stripes are a wish of the one second pass, not a second set of 36 photos. What is left
for this task is the choice of level for each pixel, the joined white photo, and one evenly lit
photo for finding and naming things.

The plan: Two brightnesses for what clips.

What: Where white paint or gloss clips at full light, use a dimmer photo and a dimmer set of
stripes for those pixels, within the same scan.
Why: Clipped places have no measured contrast and flattened edges. Saved scans report clipped
boxes up to 192x96 projector pixels with 61 % of their samples clipped. Today the user is told to
change the light.
How: From the grey steps of `scan-shot-list`, find per pixel the brightest level that stays under
245 on the raw photo. If over 1 % of the lit pixels clip at full white, repeat the stripe pairs
from the coarsest to 8 px at the highest grey step that clears 95 % of them. Decode both sets and
take, per pixel, the brighter unclipped one. If both are valid they must agree within 4 projector
pixels, else the pixel is marked unsure. For the photo: lit(x) = sum of w_i v_i / (g_i l_i) over
sum of w_i, with l_i the measured (not nominal) light of step i and w_i zero near 0 and near 255.
Keep a map of which step was used. Use exposure fusion only for the picture shown to the user.
Files: `exposure.rs` (from 1), `graycode.rs` or `correspondence.rs` (join two decodes),
`session.rs`, `trouble.rs` (advice only when the dim set failed too), `careful.rs` (`lay_over`
already joins two scans).
Needs: `one-exposure-for-all-photos` and `scan-shot-list`. Gives outlines and surfaces an
unclipped photo.
Risk and fallback: a true mirror reflection stays clipped at any level; it keeps today's reason
and goes to the close-ups. The dim set costs up to 36 photos (about 90 s), so with under 1 %
clipped it is skipped, and small clipped boxes stay with `closeup/`, which already dims.
Done when: a studio face that clips at full light (needs a clipping camera model) is read over 95
% of its area, against under 50 % with one level. On the wall: the white things that clip today
have an edge within 2 camera pixels.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
