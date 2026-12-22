---
id: creator-offline-room-preview-simulator
title: Preview any creator film or Story Pack on your real dark-room scan photo without turning the projector on
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-app/src/editor/wall_sim.rs, crates/lumap-render/src/wall_sim.rs, docs/get-started/wall-sim.md]
depends: []
added: 2026-12-18
---
Creators building a multi-surface film or Blender VJ show in another app often work during the day, on a laptop away from the projector, or want to iterate rapidly without waking up the whole room. lumap already has Practice Wall view and the saved room scan photo, so creators should be able to drop any rendered video/PNG or Story Pack onto Practice Wall and see realistic projected lighting on their actual room immediately.

Add a zero-projector **Preview Film on My Real Room** workflow:

1. Drag-and-drop & 1-click **Preview Film / Folder** on Practice Wall (`show_mode.rs` / `editor/stage.rs`):
   - Extend Practice Wall's room simulation mode with a crisp **Creator Preview** bar:
     * Ambient room dim slider (`Pitch dark` <-> `Twilight` <-> `Daylight`) multiplying/Darkening the scan's base `photo.png`/`camera.png` realistically and compositing projector light via realistic additive/screen projection blending (`#000000` stays dark wall, bright colors illuminate wall texture!).
     * Toggle surface labels/grids (`Show mapping grid`), scrub playhead + audio mute toggle, and drop a single `1920x1080` render OR a multi-file surface folder straight onto Practice Wall without overwriting the user's main project cues (`"Previewing temporary creator film -- Exit preview / Apply to show"`).

2. Lightweight CLI / headless preview command (`lumap preview-film` or extending `lumap render` flags cleanly via `stage.rs` / CLI):
   - Given `--map <file>.lumap-map.toml`, `--film <video_or_dir>`, and `--at <seconds>` (or `--out preview.mp4` short highlight strip), renders an accurate dark-room simulated preview frame or clip onto the scan photo so automated scripts, Blender pipelines, and AI assistants can visually inspect their alignment offline!

3. Tests & invariants:
   - Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only, zero `SCHEMA_VERSION` bump, never expose real camera device names in simulated exports.
   - Add tests verifying additive `#000000` darkness preservation on simulated wall output, non-destructive preview exit restoring project surfaces cleanly, and UI tests in `lumap-app`.

Done: Creators can test-drive any rendered film, folder, or Story Pack against their real dark-room scan photo inside Practice Wall (and via CLI) with realistic ambient dimming and one-click Apply or Discard.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the simulated wall is **Wall Sim** in the app and the
guide (`docs/get-started/wall-sim.md`, `Ctrl+Shift+M`, window title *Simulated Wall*):
`crates/lumap-app/src/editor/wall_sim.rs`, `wall_sim/`, `wall_sim_paint.rs` and
`crates/lumap-render/src/wall_sim.rs`. "Practice Wall" is the name only on one button
(*Preview in Practice Wall* in `panels/steps/storyboard.rs`, and `docs/perform/cues.md`).
Use **Wall Sim** everywhere in this task, and rename that one button with it. The film kit
is `crates/lumap-session/src/stage_kit/film_kit.rs`, `film_kit_import.rs`,
`panels/steps/film_kit.rs` and `docs/developers/film-kit.md` (ADR 0006). File drops are
`crates/lumap-app/src/editor/file_drop.rs`. Mappings are `.lumap-map.toml` from `lumap
export-mapping`. "Story Pack" and `preview-film` were not found by grep in `crates/`: a
Story Pack is not a thing in the code yet, so this task covers a film file and a folder of
per-surface files, and Story Packs wait for whichever task defines them.

The CLI tests are `crates/lumap-app/tests/cli.rs`; UI tests `ui_tests/wall_sim_tests.rs`
and `drop_tests.rs`.

Done looks like, added:
- A UI test drops a film on Wall Sim, sees the preview bar and the picture change, presses
  *Exit preview*, and the show is byte for byte what it was (also after an undo and a
  redo). Another presses *Use in my show* and sees one undo step that takes it back.
- A render test: black in the film leaves the room photo's pixels unchanged; white never
  makes a pixel brighter than the photo's wall could be lit.
- A CLI test runs the command on the demo mapping and a small film and gets a PNG; a wrong
  path, a film with no video, and a mapping without a scan photo each give one plain line
  and a non-zero exit.
- With no scan photo in the show, the preview still works on Wall Sim's drawn room and
  says so.

UI/UX (the words above are for developers; use these in the app):
- Where: Wall Sim (above the canvas, or `Ctrl+Shift+M`). Drop a film or a folder on it, or
  press *Try a film here...*. Also in the film kit's fold as *Preview a film on my room*.
- The bar, in plain words: "Trying a film. Your show is not changed." with *Use in my
  show* and *Exit preview*; a slider *Room light* with three marks (*Dark*, *Dusk*, *Day*);
  a switch *Show the surfaces' outlines*; a play button, a time slider and *Sound off*.
  Every one has a name for screen readers and is reached by Tab; Escape is *Exit preview*.
- Mistakes, each with a next step: the film's shape does not fit ("This film is 4:3 and
  your projector is 16:9. It will be stretched. *Fit it instead*"); a folder whose names
  match no surface ("lumap could not match these files to your surfaces. Name them like
  the surfaces: Door.mp4, Shelf.mp4."); a file ffmpeg cannot read.
- *Use in my show* says what it will do before it does it ("Adds the film to this show and
  puts it on 3 surfaces") and is one undo.
- Never on the projector: a preview is on the laptop only, and it is not offered while a
  show is live (Wall Sim on the lock bar shows the running show, as today).
- Exports never carry a camera's name or the room photo unless asked.
- For an expert: the CLI. Prefer flags on `lumap render` (`--on-room`, `--film`, `--at`)
  over a new command, and document them in `docs/reference/cli.md`.
- Frame time: the preview must hold 8 ms a frame at Wall Sim's size; measured with the
  status line's cost readout while a 1080p film plays.
- Docs: `docs/get-started/wall-sim.md`, `docs/developers/film-kit.md`,
  `docs/reference/cli.md`; CHANGELOG.

Split when taken: 1. realistic light on the room photo in Wall Sim (black stays dark) with
the *Room light* slider; 2. drop a film or folder as a preview, with exit and *Use in my
show*; 3. the CLI.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- note shared stage/role exports or cross-link to Film & Story Kit / Story Packs.
  - `docs/perform/go-live.md` -- creator workflow and Practice Wall preview integration.
  - `docs/get-started/wall-sim.md` -- Practice Wall simulation controls.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
  - New guide `docs/developers/film-kit.md` (+ register in `docs/nav.json` under Developers): Film & Story Kit export, masks, Blender script, and offline preview workflow.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-creator-offline-room-preview-simulator.md -- capture creator kit / Story Pack manifest schema, semantic role fallback solver guarantees, and SCHEMA_VERSION stability.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lane-text): 2026-12-22: the word is Practice wall, not Wall Sim: one-word-for-one-thing owns the names and decided it, and the app says 'Practice wall' on six controls by now. Read 'Wall Sim' in this task as 'Practice wall', and do not rename the button to Wall Sim.
