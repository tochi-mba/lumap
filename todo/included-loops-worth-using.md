---
id: included-loops-worth-using
title: The included loops are sharp, long and have pictures
status: open
priority: 3
area: sources
files: [crates/lumap-app/src/editor/panels/steps/bundled_library.rs]
depends: []
added: 2026-12-21
---
The eight loops are 960x540, 2.5 seconds, pale and have no picture on their buttons; pressing one makes a new full surface instead of using the selection. Drop Vinyl and Equalizer, render the rest again at 1920x1080 and 12 seconds with colours below clipping. The numbers and maths are in library-audit-media-2026-12-21.md in the session notes (audit of 2026-12-21: 2 out of 5).

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** lumap ships eight short films ("loops") a person can put on a surface. The audit gave them 2 out of 5:
1. They are 960x540 and soft on a wall: render again at 1920x1080.
2. They are 2.5 s long, so the repeat is seen: 12 s, with a seam that does not jump.
3. They are pale: stronger colour, but no channel clipped.
4. Their buttons have no picture.
5. Pressing one makes a new surface over the whole projector instead of going on the surface that is chosen.
6. Drop "Vinyl Hypnosis" and "Equalizer Towers".

**Where it lives:** crates/lumap-app/src/editor/panels/steps/bundled_library.rs (`CURATED`: file name, title, blurb; the two to drop are at lines 48 and 53), the films in assets/library/, shipped beside lumap.exe by installer/lumap.iss. The Library's Project Media filter draws them (panels/steps/content_drop.rs `render_media_section`).

**Cannot be acted on fully as written:** the numbers and the maths for the new renders are in library-audit-media-2026-12-21.md "in the session notes", not in this repository; and how the loops were made (the Blender files) was not found by grep in the repository. Put both where a new session can find them.

**Needs the owner's word:** a show somebody already made may use Vinyl or Equalizer. Keep the two files shipped and only take them off the shelf, or a show loses its film after an update.

**On the wall:** each loop reads from across a room, has black around its subject so no lit rectangle shows, loops without a visible jump, and has no flash faster than three a second and no full-white frame. Music: these are films and do not follow the music; say so in the blurb only if asked.

**UI/UX:**
- Where: Design workspace, Library tab, Project Media filter, the group of included loops.
- Each tile shows a still from its own loop (the middle frame), its name, and on hover its one-line blurb in plain words (today's blurbs say "Fresnel trefoil torus": write what it looks like, "A glowing knot with rings of colour turning round it").
- A press puts the loop on the chosen surface, as a look does. With no surface chosen it does what looks do in that case. One undo takes it away.
- A loop whose file is missing (a broken install) shows its tile greyed with "This film is missing. Install lumap again to get it back."
- Tiles have spoken names; the hover text is also the screen reader's description.

**Frame time:** 1080p films are decoded by ffmpeg off the frame. Measure the frame time with three of the new loops on three surfaces on the laptop against the old ones; 8 ms holds or the size comes down to 1280x720. The installer grows: give the old and new size of assets/library/ in the pull request.

**Done looks like:** a test reads each shipped film with ffprobe and finds 1920x1080 and 12 s; a test finds the first and last frame within a small difference (no jump); a UI test presses a loop's tile with a surface chosen and finds it on that surface and no new surface; the flash test for films or a looked-at strip of frames for each; docs/design/library.md; CHANGELOG.md.

**Split when taken:** 1. The press uses the chosen surface, and tiles get pictures and plain blurbs. 2. The new renders.

## Docs & ADRs to update

docs/design/library.md.
