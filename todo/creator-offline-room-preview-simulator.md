---
id: creator-offline-room-preview-simulator
title: Preview any creator film or Story Pack on your real dark-room scan photo without turning the projector on
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-session/src/state/stage.rs]
depends: [creator-film-kit-export-for-blender-and-nle]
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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
