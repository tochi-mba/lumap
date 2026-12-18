---
id: music-earlier-or-later-on-a-take
title: A slider on a finished film moves its music earlier or later
status: open
priority: 3
area: recording
files: [crates/lumap-sources/src/recorder/sound.rs, crates/lumap-sources/src/recorder/beats.rs, crates/lumap-app/src/editor/panels/steps/record_cut.rs]
depends: []
added: 2026-12-15
---

What is left of camera-delay-measures-itself. The delay of each camera is now kept and used for its own film, and the sync flash measures it, but a film that is out of step anyway cannot be mended. Wanted: Music earlier / Music later on a take, which lays the same clips again (they are kept in the beat map beside the film) under the film's own pictures, without encoding the pictures again, in place of the sound that is in it. Done when a test moves the music of a take by 200 ms and the pictures are the same bytes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-music-earlier-or-later-on-a-take.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
