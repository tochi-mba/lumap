# 0006: Film & Story Kit - a separate manifest for films, beside the game kit

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `creator-film-kit-export-for-blender-and-nle`

## Context

Game developers already get `stage.json` and engine starter packs from *Export Complete Game Kit*.
People who animate in Blender or edit in After Effects, DaVinci Resolve or Premiere need the same
room, but in the shape their tools read: mattes at the projector's size, a flat texture size per
surface, a picture of the room behind the timeline, a camera and quads in Blender, and the music's
beats and cues as timeline markers. They also need a way back: their finished renders must land on
the right surfaces without picking a file per surface by hand.

Constraints: no `SCHEMA_VERSION` bump, nothing that identifies the computer or its cameras in a
folder that will be passed around, no Python or Blender needed to build or test lumap, and files
under 1000 lines.

## Decision

1. **Its own manifest, built from the game kit's.** `film-kit.json` (`FilmKitManifest`, version
   `FILM_KIT_VERSION = 1`) lives in `crates/lumap-session/src/stage_kit/film_kit.rs`. It is built from
   the same `StageKit` the game kit uses (`Editor::stage_kit_for_engines`), so surface roles
   (`project.game.surface_role`, with its name-based fallback and the owner's choices in
   `[game.surface_roles]`), stage coordinates, masks, room features and the `SafeMap` are the game
   kit's, not a second solver. It adds what films need: corners in pixels and 0..1 on the projector
   and on the stage, the Bezier grid, a rectified `aspect_ratio` and `recommended_tex_size` (long
   side clamped to 512..2048, even numbers), and a `soundtrack` block (tracks by file name only,
   BPM, beats from the beat map, one section and marker per cue, `[mm:ss]` lyric lines of Kinetic
   lyrics widgets).
2. **Pure rasterisers.** `film_kit_render.rs` draws the masks, `uv-guide.png` and
   `room-backdrop.png` on the CPU with no GPU and no camera, so tests check them pixel by pixel.
3. **A fixed Blender script.** `open_in_blender.py` is a constant that reads `film-kit.json` at run
   time, so the script never embeds show data and works with Blender 4.x and 5.x without add-ons.
4. **Redaction at write time.** `write_film_kit_with` collects every camera name it can find (the
   project's camera devices and slots, camera sources, each scan's `stats.camera`) and replaces them
   with `[redacted-camera]` in the JSON, the script and the README. Song paths are cut to the file
   name.
5. **Import as one edit.** `film_kit_import.rs` plans first (`plan_creator_film_import`: a folder
   matched by surface id, a single master file, or a `markers.json`) and then applies the plan in one
   `edit_named("Import creator film")`, so a whole import undoes in one step. A master file reuses one
   source and sets each surface's `source_quad` to its stage corners. Markers become ordinary cues.
6. **No schema change.** The kit is an export format of its own; the show file gains nothing new.
   Imports use existing fields (`sources`, `surface.source`, `blend_mode`, `source_quad`, `cues`).

## Alternatives Considered

- **Extend `stage.json`.** Rejected: its readers are game engines with their own versioning, and
  film-only fields (pixel corners, texture sizes, beats) would bloat every game export.
- **Generate a Blender script per show.** Rejected: string-building Python from show data is
  harder to test and can carry names and paths into code; one constant script reading JSON is
  simpler and safe.
- **Render the backdrop on the GPU.** Rejected: CPU rendering keeps export headless and testable on
  CI without an adapter.
- **Ask which file goes on which surface.** Rejected for the common case: naming renders after
  surface ids is what the README asks for, and unmatched files and surfaces are listed afterwards.

## Consequences

- A change to surface roles, stage coordinates or room features reaches the film kit and the game
  kit together.
- `film-kit.json` has its own version; a field removed or renamed bumps `FILM_KIT_VERSION`.
- Any new place that stores a camera name must be added to `collect_camera_names`, or it can leak
  into an exported kit.
- The Blender script is only checked for Python syntax in tests (when `python` is on the path); it
  has not been run in Blender by CI.
