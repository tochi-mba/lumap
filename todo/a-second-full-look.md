---
id: a-second-full-look
title: A second full look for what is hidden or shiny
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/walkaround.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/multicam.rs, crates/lumap-session/src/scan/walkaround_store.rs, crates/lumap-session/src/scan/session.rs, crates/lumap-core/src/project/camera.rs, crates/lumap-vision/src/find/mod.rs, crates/lumap-vision/src/merge.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: [one-more-look-only-when-it-helps, depth-for-every-reading]
added: 2026-12-15
---

Two studies. It needs a real step sideways: a camera moved by under a thirtieth of the wall's
distance gives lens numbers and no depth.

What is wrong: **The joined map improves nothing.** *Proved.* `merge_projector_views` works
through two million projector pixels and its result becomes a few lines of jargon
(`walkaround.rs:266`, drawn at `walkaround_ui.rs:86`). `fuse_walkaround_faces` is called by its
own test only. For extra cameras, `ScanData::coverage()` and `unsure_areas()` are called by tests
only. The one use that reaches anybody is hiding a glare mark (`data.rs:418`). The card promises
that lumap "can see around furniture and judge depth".

The plan: A second full look, for what is hidden or shiny.

**What:** a scan from another place joins the room's scan as another view of it, like a second
camera's.
**Why you would notice:** the far side of the cupboard becomes a surface; the glossy door that was
a hole is read.
**How:** one kind of data, not two. Save it as `<projector>/views/spot-2/` (`multicam.rs` already
writes and loads that shape) with a new role, *Carried camera*. Then *Seen from*, the merge and
the glare marks work with little more code, and `walkaround/` retires with a one-time move. Find
surfaces in each view's own photo, where its edges are sharp. Carry each outline to projector
pixels through its own map, pair outlines that overlap by half, and average their sides weighted
by how sure each is. Where sides differ by more than 2 camera px, keep the surer one and mark it
unsure. Keep a surface that only one view has if its map is clean there. In glare, take the
readings of the view that was not clipped. Offer this only when 3 finds a hidden or shiny area
that one photo cannot fill.
**Files:** `lumap-session/src/scan/{multicam,data,walkaround_store,session}.rs`,
`lumap-core/src/project/camera.rs`, `lumap-vision/src/{find/mod,merge}.rs`.
**Needs:** `walkaround-stops-the-harm` and `agreement-that-means-something`. the full second look
shortens this pass to about 40 photos.
**Risk and fallback:** it costs about two minutes of the user's time, so it is never the first
offer. A second look that disagrees overall changes nothing.
**Done when:** on the synthetic room with a deep box, two looks find both its sides and one does
not; no surface that one look found is lost; a clipped patch is filled from the other look. On the
wall: both sides of the box light up in the reveal.
**Size:** large. **Value** 3. **Sure** 4.

The plan: A second place in the same scan.

What: After the first pass, offer one optional move of the camera ("move it about a metre to the
left, or press Done") and run a shorter pass there.
Why: From one place a box hides its far side, gloss blinds one angle, and depth rests on guessed
lenses. A second view fills those and gives depth a real baseline. `Walkaround` already joins
places, but as a separate job the user must know of. Here it is the last step of the one scan.
How: Offer it only when the first pass shows a need: an unlit shadow next to a lit edge, gloss
over 2 % of the light, or poor depth. Use `suggest_next_pose`. Before the pass, check that the new
view sees the light at least 60 % as completely as the first and that the angle between the views
is 10 to 35 degrees. The pass needs white, black and the readable pairs only: 38 to 42 photos,
under 2 minutes. The projector has not moved, so its pixels join the two views with no alignment
step. Never move the camera without being asked, and never require it.
Files: `crates/lumap-session/src/scan/session.rs`, `walkaround_store.rs`;
`crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs`, `done.rs`;
`crates/lumap-vision/src/walkaround.rs`.
Needs: `stereo-camera-poses-from-scan`, being built by someone else, to turn it into depth.
Risk and fallback: it is a touch, and the goal is none. If the user ignores it for 20 s the scan
ends with one view, complete. If the second view contradicts the first on over 10 % of shared
points, drop it and say so.
Done when: in a studio room with a box, two places read both of its sides and one place does not.
On the wall: the far side of a box on a shelf becomes a surface after one move.
Size: medium. Value: 3. Sure: 3.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md. Stages 1 to 8, their order and who owns what are in
docs/plans/one-scan.md. Marks: [code] read in the source, [real] or [scan] measured on saved scans
of one room with one phone and one projector, [sim] a small simulation, [calc] worked out, [read]
read in the paper, [docs] from the skill, [found], [summary], [memory] and [guess] not checked.
Check a [sim] or a [guess] before building on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-a-second-full-look.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
