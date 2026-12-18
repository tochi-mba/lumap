---
id: yesterdays-show
title: Yesterday's show: older copies with a picture each, put back in two clicks
status: open
priority: 2
area: app
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/project/migrate.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/keep.rs]
depends: []
added: 2026-12-15
---

What is wrong: **There is no yesterday.** `Project::save`
(`lumap-core/src/project/mod.rs:400-422`) renames over the only copy. `save_as` deletes the
autosave. Undo lives in memory and is cleared by Recover (`session.rs:199`). A show in an older
format is rewritten in the new one on the first save, with no copy kept, and an older lumap then
refuses it (`project/migrate.rs`, `TooNew`).

What is wrong: **A new scan writes over the old one, and undo does not bring it back.** The folder
is always `<show>.scan/<projector>` (`scan/workers.rs:27`, `scan/data.rs:626-650`). After a
re-align, undo moves the surfaces back but the scan under them is the new one. The files are
written straight over the old ones, so a power cut in those seconds could leave half of each
(suspected). *Fix:* write to a new folder and switch when it is whole; keep the last one (this
task).

The plan: Yesterday's show.

What: lumap keeps older copies by itself, with a picture of each, and puts one back in two clicks.
Why: "I broke it" stops being the end of the evening. How: new `lumap-session/src/history.rs`.
Before any write that replaces a show (save, `write_kept` once per live session, first save after
a format change) copy the old file to `<show>.history/<date time>.lumap.toml`, skipping identical
ones. Also one copy on going live, named "Played live". Keep the last 20 and one a day for 60
days. A worker draws a 320 by 180 picture with the renderer behind `lumap render`. Scans: a new
scan is written to `<projector>.new`, then swapped; the old folder becomes `<projector>.before`,
and an older copy of the show points at it. Keep one older scan. Screen: **Menu > Earlier
versions...** and one link on the welcome page's show card. It lists "Yesterday 21:40, played
live", with pictures. **Look at it** opens it in Wall Sim with nothing changed; **Put it back**
first saves the present one as a version, then is one undo step. Files: new `history.rs`,
`state/session.rs`, `state/keep.rs`, `scan/workers.rs`, a panel `panels/versions.rs`. Needs:
`scan-moves-in-with-the-show` for scans. Risk and fallback: disk space: shows are small, an older
scan is the only large thing, so keep one. If the folder cannot be written, saving still works and
lumap says once that it keeps no copies. Done when: a test saves three times and restores the
first, and undo returns the third. Visible: a list with pictures. Size: medium. Value 5. Sure 5.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-yesterdays-show.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
