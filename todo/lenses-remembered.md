---
id: lenses-remembered
title: The phone's and the projector's lenses are remembered, and a changed zoom is noticed
status: open
priority: 2
area: scan
files: []
depends: [depth-from-one-scan, the-phones-focal-length]
added: 2026-12-15
---

One file for both. Never the camera's name in it: a hash of its id and the picture size.

The plan: Remember the rig.

What: Keep the phone's focal and bend and the projector's matrix from each good scan, start from
them, and notice when they change.
Why: Rescues the flat wall, where nothing can be measured (RoomAlive does exactly this), makes
each scan better than the last, and notices "somebody changed the zoom or the keystone". Gain
[real]: four scans together fixed the projector's shape that one left open; scans 1 and 2 fixed
the focal.
How:
1. File `rig.toml` in the settings folder: camera (a hash of its id and the picture size, never
   its name): focal, k1, errors; projector (hash and size): the part of its matrix that does not
   depend on where it stands (focal, squash, lean, axis), errors, date.
2. Use them as loose guesses in `depth-from-one-scan` and `the-phones-focal-length`: their own
   error, widened by 2 % of focal and 10 px of axis.
3. **Test before joining**: misfit with the numbers shared against misfits apart. Rise of over
   `chi^2` at 1 % for the shared numbers: not the same setting. Keep the new set as a second
   entry; keep the last three.
4. If the old *pose* still fits too (misfit under 1 per pair), nothing moved: the scans may be
   added reading by reading, which `placed.rs` can use as proof.
5. On change, say what: all focal numbers scaled alike: zoom; squash or lean: keystone or aspect;
   pose only: moved.
Files: new `crates/lumap-session/src/scan/rig.rs`; `crates/lumap-vision/src/calib/pool.rs`;
`placed.rs`.
Needs: `depth-from-one-scan`, `depth-for-every-reading`, `the-phones-focal-length`. Gives:
`know-what-kind-of-room-it-is`'s rungs `depth-for-every-reading` and
`know-what-kind-of-room-it-is`; a reason for "it moved".
Risk and fallback: wrong numbers would spread to later scans: only rung 1 scans may write, and
every entry is tested anew each time. Delete the file and all works as before.
Done when: three synthetic room scans, then a bare wall at 35 degrees: its direction comes out
within 3 degrees, and the same with the zoom changed by 5 % is refused and named. On the wall:
press the keystone button; the next scan says the picture's shape changed.
Size: medium. Value: 4. Sure: 4.

The plan: Walk once, remembered.

**What:** lumap keeps what it learned about the camera's lens and the projector's lens. Later
scans from one place get real depth with no walk at all.
**Why you would notice:** every evening after the first, boxes are right from one look.
**How:** after a solve with small doubt, store the camera's focal length and bend in the settings,
for that camera *and picture size* (under a fingerprint, never the device's name), and the
projector's focal length and lens offset in the show. With one view, solve only where things
stand, starting from these as strong hints with their own doubt. Check every time: the lines of
camera and projector must still cross. If the error is over 1.5 times what it was, the zoom was
turned or the camera app crops differently. Then drop the memory, say "The projector's zoom
changed, so lumap is learning it again", and let 3 decide.
**Files:** `lumap-vision/src/stereo_pose.rs` (a one-view solve),
`lumap-session/src/scan/room3d.rs`, `lumap-app/src/settings.rs`, `lumap-core/src/project/` (an
optional field, no schema change).
**Needs:** `tags-while-you-carry-the-camera` or `one-more-look-only-when-it-helps`, once.
**Risk and fallback:** a phone that refocuses changes its focal length a little; with 2 % of drift
one look still gives about 7 mm (worked out). On a flat wall a changed zoom cannot always be told;
it also does no harm there. Never use a memory that fails the check.
**Done when:** on synthetic rooms with a box, one look with remembered lenses puts it within 5 mm
in nine of ten; a 5 % zoom change is noticed in 45 of 50. On the wall: move the camera another
day, scan, and the room map has depth.
**Size:** medium. **Value** 5. **Sure** 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15. Paths are under crates/ unless they start with docs/ or todo/. Read
from the code of 0.14.0 and 11 saved scans of one room on 2026-12-15. Proved: the code can only do
that. Measured: a script over saved scans. Worked out: a made-up room, best case. Stages 1 to 8,
their order and who owns what are in docs/plans/one-scan.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
