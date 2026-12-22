---
id: segmenter-as-a-vote
title: A network may vote on what belongs together, and never draws an outline
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/hands.rs, crates/lumap-session/src/scan/workers.rs]
depends: [model-trial, object-tree]
added: 2026-12-15
---
The plan: One question per plane: the segmenter as a vote.

What: Run EdgeTAM once on the scan's photo, ask it about every branch of the tree with a box and
points the scan makes by itself, and use the answers only as one more clue in `object-tree`.
Why: Adds what measurement cannot see: that a patterned thing is one thing, that a pale object
with no depth step ends here, that three faces are one box. The user never clicks. Gain: a box
prompt overlaps the truth by 73 to 80 % where a single click gets 46 to 54 % **[read]**.
How:
1. Photo: the best unclipped photo there is (stage one's, or the evenly lit photo of
   `two-brightnesses-for-what-clips`), 1024 wide. Run the encoder once.
2. Per branch over 24 camera px: box = its bounds plus 3 %; 3 positive points, farthest apart
   among the pixels deepest inside; up to 4 negative points, one on each neighbour whose border
   has `p` over 0.8. If the exported file accepts a mask as a hint, pass the branch too.
3. Of the three masks returned keep the one with the best product of the network's own score and
   overlap with the branch. Drop it when under 70 % of the readings inside lie on the branch's
   planes.
4. Places no branch explains (no readings: black, glossy, small): a sparse grid of clicks there
   only, kept when two neighbouring clicks agree. These become branches marked "seen, not
   measured".
5. For the few branches under 130 px across, encode a crop twice the object's size: a mask cell
   goes from 5 camera px to about 1. At most 4 crops.
6. **The vote:** for each piece border, the share of masks that put its two sides apart becomes
   the seventh number in `object-tree`'s formula. Run the joining again. The lines stay photo
   edges; the network only changes which are kept.
Files: new `crates/lumap-vision/src/nets/{mod,segmenter}.rs` behind a feature `segment` (shared
with `hands.rs`' loader); `objects/{prompts,votes}.rs`; worker in
`crates/lumap-session/src/scan/workers.rs`.
Needs: `object-tree`, `first-outline-by-ring`, `model-trial`. Gives `names-a-person-would-use`
cleaner regions to name.
Risk and fallback: wrong masks are harmless as long as the weight is learned on bench rooms *with*
mask errors added, and a border with a clear depth step can never be voted away. No files, or too
slow (over 60 s): the tree without votes.
Done when: with made-up masks in a test (one right, one 5 px off, one nonsense) the tree is better
or unchanged in all three; on the local hand-fitted scan 8 of 8 shapes at overlap 0.9. On the
wall: a patterned box or a full shelf comes out as one thing.
Size: medium after `object-tree` and `model-trial`. Value: 4. Sure: 3 (the network side is untried
in `tract`).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/hands.rs` (the model loader to share), `crates/lumap-session/src/scan/workers.rs`. `nets/` and `objects/` are new unless object-tree has made them by then. `depends:` names model-trial and object-tree; the text also needs first-outline-by-ring (on the list): check it is done first.

## UI/UX

- The person never clicks and sees no new control. What they see: after a scan, a patterned box or a full shelf is offered as one surface, not as pieces.
- It takes time (up to 60 s by the task's own limit). The scan's progress says "Working out which parts belong together..." with the time left; the scan's results are usable before it ends, and found things update once. Stop works.
- The model's files are a download (see model-trial). With no files: nothing is said during the scan; the Details of the scan say "Found without the object model". lumap never downloads by itself during a scan.
- "Seen, not measured" things are shown as unsure in words on the found thing's row, not by colour alone, and are never lit by themselves.
- Nothing runs during a live show. Nothing of the photo leaves the computer: say so where the model is offered ("The photo stays on this computer").
- Guide: `docs/rig/scan-details.md`. CHANGELOG under Added. Licence of the model in `models/NOTICE.txt` and checked by `cargo deny` where it applies.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-segmenter-as-a-vote.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D9 (which models may ship, under which licences, and whether a helper program outside the no-unsafe rule may ship; all must be free to use and ship).
