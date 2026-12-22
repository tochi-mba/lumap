---
id: shelf-film-skips-stills-and-removed
title: The Shelf: filming every thing makes no film of a still one and passes over one that was taken down
status: open
priority: 2
area: site
files: [crates/lumap-session/examples/shelf_film/film.rs, crates/lumap-session/tests/shelf_film.rs]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** `cargo xtask shelf-film --all` films every folder that has a `thing.toml` (`all`, `crates/lumap-session/examples/shelf_film/film.rs` line 382). `ThingFile` there reads only `version` and `[film]`, so:
- A thing with `still = true` gets a `clip.mp4` and a `film.json` like any other (lines 351-352). `cargo xtask check-shelf` then refuses it: `still says there is no film, and clip.mp4 is there` (`xtask/src/shelf/thing.rs` line 430).
- A thing that was taken down (`removed = "..."`) keeps only its words and has no `version`, so it fails with `its thing.toml has no version` (line 286), and the whole command ends as a failure though every other film was made.

`cargo xtask check-shelf-films` knows both cases already (`wrong` in `xtask/src/shelf_film.rs`).

**Why it matters.** Whoever makes the films again, as every change of the room or the camera asks for, has to delete files by hand and cannot tell a real failure from this one. No thing is on the Shelf yet, so nobody has met it.

**Done looks like.** A still thing gets its `poster.jpg` and nothing else. `--all` leaves out what was taken down and says so in a line. Naming a removed thing by its id is refused in a plain sentence. What the filming writes always passes `check-shelf` as far as the pictures go.

**How it is proved.** In `crates/lumap-session/tests/shelf_film.rs`, `run(&["--all", "--shelf", ...])` on a folder with one moving, one still and one removed thing: it succeeds, the still one has a poster and no `clip.mp4` or `film.json`, the removed folder is as it was.

## Docs & ADRs to update

- `docs/developers/shelf.md`: the rows `still` and `[film]`, if what the command does for them is said there.
- ADR: none expected.
