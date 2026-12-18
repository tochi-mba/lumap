---
id: scan-again-and-keep-everything
title: Scan again and every surface, name and look stays
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/shift.rs, crates/lumap-session/src/scan/adopt.rs, crates/lumap-session/src/mappings.rs, crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-15
---

The plan: Scan again and keep everything.

What: After a new scan, recognise each old surface, move it to its new place, and keep its name,
content, cues and hand-made changes.
Why: The faults listed at the end, and the complaint I met most often about other tools. The user
moves the projector, scans, and the show is back.
How:
1. `Surface` gets an optional `made_from`: the face's id and the corners as they were made. Moved
   by under half a pixel since: untouched.
2. **Same camera place?** Match the old `camera.png` to the new one (the method in `shift.rs`,
   then a homography). If it holds, carry old faces into the new picture.
3. **Cost** of old face i being new face j: `1 - overlap` after carrying, plus size and shape
   difference, plus which neighbours it has, plus colour. Camera moved far: leave the overlap out
   and rely on the rest.
4. Best overall pairing (Hungarian method, at most 40 by 40). Accept when the cost is low and the
   second best is at least 1.5 times worse. Otherwise ask, with both pictures: "Is this the same
   door?"
5. **Move**: untouched surfaces take the new geometry. Hand-changed ones take the new frame, and
   the user's change is put back in the face's own space. A surface drawn free-hand is carried by
   the face it lies on.
6. **Missing**: never delete. It keeps its content, goes dark and is marked "not seen this time".
   **New**: offered, not added.
7. Show a short list: 8 moved, 1 not seen, 2 new. *Use* or *Keep the old places*. One undo step.
8. Make it right in `follow.rs`: keep meshes, do not clamp corners, and store a camera quad in
   `camera_quad`.
Files: new `crates/lumap-session/src/scan/rematch.rs`; `scan/adopt.rs`, `follow.rs`, `mappings.rs`
in the same crate; `crates/lumap-core/src/project/mod.rs` (optional field, no new schema number).
Needs: `one-solve-for-the-whole-room`, `one-model-of-the-room`. Stage eight's guard check does the
small nudges without a scan; this is for larger ones.
Risk and fallback: two equal doors swapped. Neighbours settle most of it; a tie is asked, never
guessed. No match at all: today's behaviour, and say so.
Done when: on the bench with the projector turned 5 degrees and the camera moved 30 cm, 95 % of
surfaces get the right partner, none a wrong one without asking, and names and content are the
same. On the wall: move the projector, scan, press *Use*; the show plays on the same objects.
Size: medium. Value: 5. Sure: 3.

The faults:

- **No memory.** [code] `Surface` does not say which scan or object it came from, how sure it is,
  or what the user changed. Names given to found areas live until the next scan.
- **`FaceAnchor.camera_quad` holds the wrong thing.** [code] It is documented as camera space;
  `follow.rs` line 403 stores the projector's quad in it.
- **A rescan is a fresh start.** [code] `adopt.rs` keeps surfaces where they were; only a
  "realign" moves them, point by point, and only if the camera has not moved.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scan-again-and-keep-everything.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
