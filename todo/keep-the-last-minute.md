---
id: keep-the-last-minute
title: Press one button after something good happened and keep the last minute
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-sources/src/recorder/takes.rs]
depends: [takes-shelf, recording-tells-the-truth]
added: 2026-12-15
---

The plan: Keep the last minute.

**What:** press one button *after* something good happened.
**Why you would notice:** the moment everybody laughed is saved, without hours of film.
**How:** when a camera is already on and the owner ticked **Keep the last minute**, write parts of
10 s to the temp folder and delete those older than 60 s. `Shift+R`, a controller button, the
phone or OSC `/record/keep` joins them into a take. Later, mark good places by themselves: music
drops, a controller shake, many people moving, a cue that starts. The shelf shows them as dots on
a film.
**Files:** `recorder/`, `record/app.rs`, `shortcuts.rs`, `midimap`, `takes.rs`.
**Needs:** `takes-shelf` and `recording-tells-the-truth`.
**Risk and fallback:** it films people, so it is off until ticked, shows in the REC pill while on,
and wipes its parts when lumap closes.
**Done when:** a test keeps exactly the last 60 s; nothing is left in temp after closing.
**Size:** medium. **Value** 4. **Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-keep-the-last-minute.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
