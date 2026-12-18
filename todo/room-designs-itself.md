---
id: room-designs-itself
title: Design my room: three ambient scenes made for this wall, each thing where it fits
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_atmosphere.rs, crates/lumap-session/src/lab/lint.rs, crates/lumap-vision/src/depth.rs, crates/lumap-session/src/scan/text_bands.rs, crates/lumap-vision/src/room_features/mod.rs, crates/lumap-session/src/room_view.rs, crates/lumap-app/src/editor/panels/steps/ambient/studio.rs]
depends: [every-surface-knows-its-part]
added: 2026-12-15
---

What is wrong: **Atmospheres are dealt out in list order. Seen in code.**
- The look goes on the first surface in the list and the widgets on the rest in turn
  (`state/ambient_atmosphere.rs:63-105`). Size, shape, whether it is hidden, and how sharp it is
  compared with the others are not looked at; sharpness only chooses the place *inside* a surface.
  A clock can land on a bowl and the fireplace on a light switch. The scan's clutter marks ("keep
  dark") are used only afterwards, for warnings (`session/lab/lint.rs:63`).

The plan: A room that designs itself.

**What:** *Design my room* looks at the scan and offers three scenes that fit this wall.
**Why the user would notice:** The clock is on the sharp flat part, the fire on the big wall, the
lamp base glows, and nothing lights the shelf of cables.
**How:** Give each surface a short card of what is known: size, shape, flat or broken
(`vision/depth.rs`), sharp bands (`scan/text_bands.rs`), colour and how much light it returns,
ledges, clutter (`vision/room_features.rs`), and whether it is hidden. From that, a part to play:
*canvas* (largest, plain), *reading* (sharp, wide, high enough), *accent* (small or round),
*ledge* (for a pet), *keep dark*. Score every widget and look against every part and take the best
total, at most one thing to read per two metres or so of wall and at least one place left empty.
Three answers with different aims: *Calm*, *Useful*, *Playful*, each with a day and a night
version. Draw each over the room picture that exists (`session/room_view.rs`) on a worker. Run the
same legibility check *before* offering one. Use the same parts for the nine atmospheres, which
fixes this task.
**Files:** new `core/ambient/design.rs` (pure: cards in, pieces out);
`session/state/ambient_atmosphere.rs`; `session/scan/`; `panels/steps/ambient/studio.rs`.
**Needs:** A scan. Without one, size and shape alone.
**Risk and fallback:** A poor guess: it is one undo step and *Show me three more* changes the
seed.
**Done when:** Tests: a room with a wall, a bowl and a narrow shelf gives the clock to the wall's
sharp band, never the bowl; nothing on clutter; hidden surfaces unused. Visible: three pictures of
your own room.
**Size:** large. **Value:** 5. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/ambient/atmospheres.md` -- saving and recalling room atmospheres.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-designs-itself.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
