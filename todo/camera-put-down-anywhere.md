---
id: camera-put-down-anywhere
title: Put the camera down anywhere and it knows where it is
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-app/src/editor/moved.rs]
depends: [tags-while-you-carry-the-camera]
added: 2026-12-15
---

The plan: Put the camera down anywhere.

**What:** after the first scan, a moved camera needs no new scan: a second of the tag picture
tells lumap where it stands now.
**Why you would notice:** you can pick up your phone during the evening and put it back roughly.
**How:** the room's points and the lenses are known, so the new place is six numbers from the
tags. Make the new camera map by sending each known point through the new place, nearest first, so
that hidden ones drop out. Points never seen before stay unknown. Follow, shadows, presence, paint
and the wall check then read a map that is right again. It widens `ScanData::shifted`, which only
slides.
**Files:** `lumap-session/src/scan/{data,store}.rs`, `lumap-app/src/editor/moved.rs`.
**Needs:** `tags-while-you-carry-the-camera` and `lenses-remembered`, and a room with depth; on a
flat wall one flat fit is enough.
**Risk and fallback:** over 2 px of error: ask for a scan as today. During a show do it only on
request, because the tag picture is bright.
**Done when:** on the synthetic room, after moving the camera 1 m, 95 % of the new map is within
1.5 camera px of a fresh scan; a moved *projector* is recognised and refused. On the wall: move
the phone, wait a second, and shadows still fall in the right place.
**Size:** medium. **Value** 4. **Sure** 4.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-camera-put-down-anywhere.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
