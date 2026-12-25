---
id: tags-while-you-carry-the-camera
title: lumap learns the room while you carry the camera into place
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/session.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-vision/src/tags/mod.rs, crates/lumap-vision/src/stereo_pose.rs]
depends: []
added: 2026-12-15
---
The plan: The walk you already make.

**What:** while you carry the camera to its place, the projector shows one still picture made of
tags. lumap reads them in the live picture and keeps a few good views from along the way. You do
nothing extra.
**Why you would notice:** you don't notice the walk; boxes simply come out right, with true
proportions, after one scan.
**How:**
1. *The picture.* A grid of tags, black and white only, each 100 projector px with a quiet edge,
   10 px a dot: 19 x 10 tags on a 1920x1080 picture, up to 760 corners. Each tag's number says
   which projector pixels it covers. There is no timing in it, so a late or stuttering phone does
   no harm.
2. *Reading.* Our own reader in Rust: local threshold, four-sided outlines, straighten, read the
   dots, check the number, then place the corners to a fraction of a pixel by fitting the four
   sides.
3. *Choosing.* Read four live pictures a second on a worker. Keep one when the tags moved less
   than 1 px since the picture before (so it is neither blurred nor bent), at least 12 tags are
   read, and it teaches something: after the best flat fit to a kept view, its corners still
   differ, or the flat fit itself says the camera turned by more than 5 degrees. Keep at most 8,
   spread as widely as possible.
4. *When.* During aiming, after the proof that the camera sees the projector (the patchwork of
   `camera-proves-it-sees-the-wall`). When the camera has stood still for 2 seconds, the scan
   starts.
5. *Use.* The last place gets the full map. Each kept view gives tag corners in projector px. Feed
   both to `stereo_pose`, widened from two views to many: one lens for all pictures of one camera,
   six numbers a view, one set for the projector, strays dropped, at most 500 points a view.

**Files:** new `lumap-vision/src/tags/{mod,draw,read}.rs`, `lumap-session/src/scan/walk_views.rs`;
`lumap-vision/src/{stereo_pose,stereo_fit}.rs`,
`lumap-session/src/scan/{session,session_tick,room3d}.rs`.
**Needs:** the pose solver on the branch.
**Risk and fallback:** a camera that never moves, or a blurred walk, gives no views: the scan goes
on exactly as today, and `one-more-look-only-when-it-helps` decides whether to ask. Tags that lie
across the edge of a box cannot be read; those beside it can. The tag size for a 640x360 camera
must be tried: use 160 px tags when fewer than 12 are read.
**Done when:** on the synthetic room, a walk of 60 pictures with blur, video compression and 0.3
to 3 s of random delay gives the camera's lens within 2 % and the box's distance off the wall
within 5 mm (one length given); with the camera standing still, the scan's result is the same as
today. On the wall: carry the phone in, scan, and the box's sides have their true proportions.
**Size:** large. **Value** 5. **Sure** 4.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

Where it lives (checked 2026-12-22): crates/lumap-session/src/scan/session.rs and
session_tick.rs, crates/lumap-vision/src/stereo_pose.rs and stereo_fit.rs,
crates/lumap-session/src/scan/room3d.rs all exist; `tags/` and `walk_views.rs` are new. The
aiming screen is crates/lumap-app/src/editor/panels/steps/camera_aim.rs and the scan's own panels
are in crates/lumap-app/src/editor/panels/scan/. `camera-proves-it-sees-the-wall` is no longer on
the list, so its patchwork exists.

UI/UX: the idea is that the person does nothing extra, but they will see something new, so:
- On the wall during aiming there is now a still grid of black and white squares. Somebody who
  has never seen it will think lumap broke. One large line stays on the wall with it: "Carry your
  camera to its place. lumap is learning the room." and the same on the aiming screen and on the
  phone when the phone is the camera.
- It is a still picture: no flashing, nothing changes faster than once a second. It is half
  white; keep it under full brightness (the scan's own level) so nobody carrying a phone past the
  lens is dazzled.
- When the camera has stood still for 2 seconds the scan starts by itself. Say it before it
  happens ("Hold still... starting") with a ring that fills, and keep the *Scan* button for the
  person who wants to press it. *Cancel* stops the walk and the scan.
- Failure is silent by design (no views, the scan goes on as today), but tell the truth after:
  the finish sheet says "Sizes are a guess: lumap saw the room from one place only. Carry the
  camera in next time, or move it a step and scan again."
- Never in a live show: aiming and scans own the wall and already come off for a show.
- Words on the wall and on screen need an accessible twin: the aiming screen carries the same
  sentence as text. No meaning by colour.
- Guide: docs/rig/scan.md (one paragraph, "Carry the camera in"), docs/rig/phone-camera.md;
  CHANGELOG under Added.

Done looks like, added: a UI test with a fake camera on a path shows the sentence on the aiming
screen, starts the scan with no click after the camera stands still, and with a camera that never
moves gives exactly today's result and the "one place only" line.

Split when taken (it is marked large). Part 1 is written (2026-12-22, not built or run:
docs/plans/untested/tags-while-you-carry-the-camera.md); parts 2 and 3 are left.

1. WRITTEN. The tag picture and the reader: `lumap_vision::tags` (`TagGrid::new`, `draw`, `read`).
   Nothing calls it yet. What it settled:
   - `read` gives each tag's four corners in projector pixels and in camera pixels, which is what
     `stereo_pose` wants as points (part 3).
   - `draw` takes the level of the light ground, so part 2 decides the brightness; 58 % is lit.
   - A sketch of the reader in Python on a drawn 640x360 camera: with the wall 460 px wide in its
     picture all 190 small tags read; at 280 px 3 small ones and all 72 large (`LARGE_DOT`,
     160 px) ones; at 180 px 6 large ones. So "large when fewer than 12 are read" holds.
   - A tag over the edge of a box is NOT always unreadable, as the plan above says: one bent
     very little still reads, with corners up to about 0.6 px out. Part 3 must drop strays.
2. Choosing and keeping views on a worker (`walk_views.rs`), the words on the wall and screen,
   the automatic start. It lights the wall while a person walks past the lens and starts a scan by
   itself, and the level of that light is the scan's own (`scan/dimming.rs`): light and people, so
   it is built, tested and reviewed, never written first. The patchwork this follows is
   `lumap_vision::sighting` with `lumap-session/src/sighting_aim.rs`; today the scan itself lights
   the whole wall while it waits for the camera to be put right (`Phase::Adjust`).
3. `stereo_pose` widened from two views to many, and the scan using the result. It needs only
   part 1 and can be tried on drawn views before part 2 exists.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (priority inversion): one-more-look-only-when-it-helps is priority 1 and has this one in its depends.

Note (2026-12-22, crew4-tags-while-you-carry-the-camera): Written 2026-12-22, not built or run: see docs/plans/untested/tags-while-you-carry-the-camera.md
