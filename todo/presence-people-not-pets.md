---
id: presence-people-not-pets
title: Presence leaves out pets and people on a television by itself
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/presence.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: [somebody-not-something]
added: 2026-12-22
---

Split from `nobody-means-nobody` on 2026-12-22: the part that truly needs the person finder.

**What:** Once lumap knows a person from a thing that moves, a pet or a curtain does neither wake
the room nor keep it awake, with a switch *Pets count too*, off at first. People who stay inside
one small rectangle for ever are a television or a poster: ignored by itself, shown as *Ignored
here* with the way back that `presence-ignore-a-place` makes.
**Why not now:** by movement alone somebody reading on a sofa also stays inside one small
rectangle for an hour, so an automatic rule would darken the room on them.
**Done when:** tests through the editor: a drawn cat leaves a dark room dark and wakes it with
*Pets count too* on; a drawn television with actors for an hour still rests; a person who sits
still for an hour keeps the room awake.
**Size:** small once `somebody-not-something` is done.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-presence-people-not-pets.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
