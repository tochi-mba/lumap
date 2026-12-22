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
Needs: `depth-from-one-scan`, `depth-for-every-reading` (done), `the-phones-focal-length`. Gives:
`know-what-kind-of-room-it-is`'s rungs `depth-for-every-reading` (done) and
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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** every scan works out the phone's lens and the projector's lens from nothing. Keep what a good scan learned, start the next scan from it, and notice when somebody turned the zoom or pressed keystone. Then a bare flat wall, where nothing can be measured, still comes out right, and later a single look gives depth.

**Two plans in one file.** "Remember the rig" (one `rig.toml` in the settings folder) and "Walk once, remembered" (camera in settings, projector in the show) disagree about where the projector's numbers are kept. The first line of the file says "One file for both". Take that: `rig.toml`. If the owner wants the projector's lens to travel with the show file instead, that is a decision to make before starting.

**Where it lives:** `files:` is empty. Found by grep: crates/lumap-vision/src/stereo_pose.rs, crates/lumap-session/src/scan/room3d.rs, crates/lumap-vision/src/placed.rs, crates/lumap-session/src/settings.rs (the text's `lumap-app/src/settings.rs` moved there). `scan/rig.rs` and `calib/pool.rs` do not exist. `depth-for-every-reading` is no longer on the list. It waits for depth-from-one-scan and the-phones-focal-length.

**UI/UX:**
- Nothing to set up. It works by itself after the first good scan.
- When it helps, the scan's result says so in one line: "Used what lumap learned about this camera and projector last time."
- When something changed, a notice in plain words that names what: "The projector's zoom changed, so lumap is learning it again." / "The picture's shape changed (keystone or aspect)." / "The projector or the camera moved." Each with what follows: nothing to do, or **Scan from a second place** when depth is now missing.
- Never the camera's name or a serial in the file or in a message: a fingerprint only (the first line of this file). Check with `cargo xtask check-secrets` in mind: no real hardware address in a test.
- A way to forget: Settings, beside the other things lumap keeps: "Forget what lumap learned about lenses" with a confirm ("lumap will learn them again at the next scan"). Deleting `rig.toml` by hand does the same and breaks nothing.
- The file is in the settings folder, so it is on this computer only and is not part of a show somebody shares.
- Nothing changes in a live show.

**Done looks like, besides the tests above:** a scan-session test with made scans: three rooms, then a bare wall at 35 degrees comes out within 3 degrees; the same with a 5 % zoom change is refused and the notice's words are read by a UI test; **Forget** is pressed in a UI test and the file is gone; a file from an older lumap or a broken one is ignored with one log line, never a crash; docs/rig/scan-details.md and docs/get-started/files.md (it is a new file lumap keeps); an ADR for the file's format; CHANGELOG.md. A reviewer who did not write it (it writes a file about a person's devices).

**Split when taken:**
1. `scan/rig.rs`: read, write, the last three entries, the fingerprint (no solver change).
2. Use them as loose guesses, with the test before joining, and say what changed.
3. The notice, the line in the result, Forget.
4. Later, its own task: the one-view solve of "Walk once, remembered".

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
