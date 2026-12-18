---
id: bumped-put-it-back
title: Bumped the projector? Two photos, and the map is back
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/shift.rs, crates/lumap-vision/src/realign.rs, crates/lumap-session/src/follow.rs]
depends: []
added: 2026-12-15
---

Also the engine under tool-slide-the-room-home, and the answer look-before-you-move-the-scene
gives when a projector really moved. Its button belongs on the show screen and on the remote.

The plan: Guard points: find what moved and repair it in seconds.

What: At the end of a scan, remember about 24 good spots. Later two photos tell whether the
projector, the camera or one object moved, and put it right without a scan.
Why: The drift check takes 18 photos and only reports; following knows sideways moves only and
flattens curves; up to 12 projector px can pass unnoticed.
How:
1. Choose spots: 3 to 6 on each large face and some on each small one, spread out, well read,
   matte.
2. Check: dots and their inverse. Find each within 80 px of its place; a dot's two photos must
   disagree there, or it is dropped. The sum of the two photos is the room for the camera test.
3. **Camera**: ECC homography of the room photo against the scan's. Carry the scan's map by it.
4. **Projector**: with the camera's move removed, fit one homography in projector pixels. A
   projector turned or zoomed about its lens moves every pixel by the **same** homography whatever
   the depth (`K2 R K1^-1`), so one fit repairs all surfaces. A push sideways adds a few px that
   depend on depth: 1 cm of push with a focal length of 2000 px is 2 px between things at 2 and
   2.5 m. One proof round cleans that up.
5. **Object**: only its own dots disagree while the rest fit. Re-fit that surface with a close-up.
6. Under 1 camera px: leave it. Fits well: repair and prove. Half the dots missing or a poor fit:
   say "scan again" and why. Precision: one line sample scattered by 0.11 camera px [real]; 24
   dots for 8 unknowns should do about as well, some 0.3 projector px [guess].
Files: new `crates/lumap-vision/src/guard.rs`; `shift.rs` (ECC), `placed.rs`, `realign.rs`;
`crates/lumap-session/src/follow.rs` (homography, keep meshes);
`crates/lumap-app/src/editor/{moved.rs,lab/placed.rs}`.
Needs: `the-proof-pass` for the last round. Runs when a show opens, at Go live and on request.
Risk and fallback: anything unclear changes nothing. One undo step.
Done when: on the bench a projector turned 1 degree, zoomed 2 % and pushed 1 cm is repaired to 95
% of sides within 1.5 camera px with at most 12 photos; "what moved" is right 95 % of the time; no
false alarm in 200 unmoved rooms with changed daylight. On the wall: nudge the projector, press
check.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Note (2026-12-15, every-control): From the audit of every control: today's banner (follow_wizard.rs:95-135) makes 'Redesign', the rarer answer, the bright button and 'Re-fit', the right one, small. Use one set of words for both: 'The projector was bumped. Put the picture back?' with 'Put it back' bright. See controls-scan-and-moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-bumped-put-it-back.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
