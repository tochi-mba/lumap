---
id: sound-placed-by-hand
title: Drag a sound to anywhere in the room, also behind you
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/room_canvas.rs, crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs, crates/lumap-core/src/project/ambient_sound.rs]
depends: []
added: 2026-12-15
---

What is wrong: a sound must hang on a lit surface. *Piece sound* offers a list, *Near to far* is a slider
in another drawer, its place (`at`) can only be set through the lab, and nothing can be behind you.

What: *From here...* opens the small picture of the room from above (the one of the Speakers card). The
sound is a dot: drag it round the seat, nearer or farther. You hear it move as you drag. Draw a line
instead of a dot and it walks along it, there and back or round and round, with one slider for how long.
A sound can also stand alone, without a picture: *+ Sound only*.

Details: the dot snaps to the piece's own place and to *straight behind*, *left*, *right*. Dots of the
other sounds are shown dimmed. Where no speaker can play that side (two in front only), the area is
hatched and one line says "No speaker there: you will hear it from the front, quieter", so the show can
still be made for a better room. Undo takes one step per drag. Keyboard: arrows turn and move it, and the
two numbers are fields with names.

File format: `PieceSound` gets optional `place` and `path` fields with defaults, no schema bump. An
Ambient sound without a surface needs a home in the project: decide between a piece whose surface is
empty and a list of its own, and write down why.

Done when: UI tests drag a dot behind the seat and read it back from the saved file; an old show loads
unchanged; two sounds can be told apart by name in the accessibility tree.
Size: medium. Value: 4. Sure: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/sound.md` -- spatial ambient sound routing and volume rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-sound-placed-by-hand.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
