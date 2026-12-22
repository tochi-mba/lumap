---
id: two-brightnesses-for-what-clips
title: White paint and gloss are read at a dimmer light in the same scan
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/trouble.rs]
depends: [one-second-pass]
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
Needs: `one-exposure-for-all-photos` (not on the list: done or renamed) and `scan-shot-list`. Gives outlines and surfaces an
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

Where it lives (checked 2026-12-22): crates/lumap-vision/src/exposure.rs,
crates/lumap-vision/src/graycode.rs and correspondence.rs, crates/lumap-vision/src/trouble.rs
(`Trouble::say` makes the words the finish sheet shows under *What went wrong*),
crates/lumap-vision/src/careful.rs and crates/lumap-session/src/scan/careful.rs (`lay_over`),
crates/lumap-vision/src/closeup/. `one-exposure-for-all-photos` is no longer on the list;
`scan-shot-list` is still open and is not in `depends` above.

UI/UX: nothing new to press. What a person notices: the white door frame and the glossy cupboard
get edges, and lumap stops telling them to change the room light. Three things they can notice,
to get right:
- Time: the dimmer stripes cost up to 36 photos, about 90 s. The scan must say so before it
  starts if it can know, or as it happens: "The white things are too bright. Looking again with
  less light (about a minute and a half)." with *Skip* beside it. The time comes from
  crates/lumap-session/src/scan/how_long.rs, never a made-up number.
- Advice: today's "too bright" advice is shown only when the dim set failed as well, and then it
  names the thing and the next step: "The mirror on the left is too shiny to read. Cover it or
  draw that surface yourself."
- The photo shown on the finish sheet is the joined one, so white things are no longer burnt
  out in it.
The dimmer stripes are the same stripes at less light: no flashing, nothing brighter than the
scan already is. It is part of the scan and cannot run in a live show. Guide: docs/rig/scan.md
(the advice about bright things changes) and docs/rig/scan-details.md; CHANGELOG line.

Done looks like, added: a session test where 5 % of the wall clips shows the extra pass being
asked for, the time said, and the advice gone; one where under 1 % clips shows no extra photos.

Size: one change once the second pass exists.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
