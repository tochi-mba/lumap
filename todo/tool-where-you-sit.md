---
id: tool-where-you-sit
title: Set-up tool: Where You Sit, lumap learns your seat for its 3D pieces
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-core/src/illusion.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

A viewpoint can only be saved through the lab today, so every 3D piece needs this or a plain Looks
right from here button.

Kind: tool, and a party trick. Goes on: the whole projector (needs a scan with something standing
off the wall).

Pitch: A broken ring lies in pieces over the wall, the door and the wardrobe; from your sofa, push
the stick until the pieces join, and now lumap knows where you sit.

The moment: The pieces click into one perfect ring floating in the air, and everyone else in the
room still sees rubbish.

How it works: The ring is one circle laid over things at different distances. The part on the main
wall stays put. Each piece on something nearer slides as you push the stick, by how far the scan
says that thing stands off the wall. Only when the stick matches your eyes do all pieces meet.
Thick pieces first, then a thin ring for the fine fit. What is saved is a viewpoint, so the Globe,
the Box hole and the 3D sprite look right from your seat and not from where the phone stood.
Afterwards it can stay up as a trick: "stand anywhere, find the spot". No scan or a flat wall: it
says there is nothing here for it to break over.

Settings: `Shape` (ring / star / arrow, default ring); `Save as` (a name, default Sofa); `Leave it
up as a game` (on/off, default off).

Built from: `ScanData::off_wall`; `SourceKind::RoomView` and
`crates/lumap-session/src/room_view.rs`; `IllusionViewpoint` in
`crates/lumap-core/src/illusion.rs`, which today is filled by a camera taken to the seat.

Hard part: The scan's distances are rough, and 2 to 8 cm of head movement is enough to break a
fine line between a near and a far door (the tables in `any-angle.md`). Use one distance per
object, not per pixel, and 14 px lines; aim for "clearly joined", not perfect.

Done when: on a synthetic room with a box, a made-up eye position is found again to within 10 cm
at 3 m; on the rig, the Globe looks round from the sofa.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-where-you-sit.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
