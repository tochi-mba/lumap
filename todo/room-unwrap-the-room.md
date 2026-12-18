---
id: room-unwrap-the-room
title: New room effect: Unwrap the room, paper tears along real edges to show your picture
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-vision/src/room_view.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Design on the room)

Pitch: The whole room is wrapped as a present, ribbon round the real door and a bow on the biggest
thing in it; on the count the ribbon slides off, the paper tears along the real edges, and your
picture is underneath, across everything.

The moment: Somebody's birthday, and the room itself is the present.

How it works: It is a way for any room view to arrive. The paper is a sparse pattern of stars or
stripes on black, so the wall is not flooded. Two ribbons cross at the thing that stands out most.
At the signal (a cue, a button, a trigger, or the clock reaching an hour) the ribbon pulls loose
like a snake, then strips tear from the top, each tear wandering until it meets a real edge and
following it. Torn strips curl, fall and fade, and the picture shows where they were. With music
the tears land on beats. No people needed. No scan: not offered.

Settings: What is underneath (any source); when (by hand, at a cue, at an hour); paper (stars,
stripes, hearts) and ribbon colour; how long it takes (5 to 40 s, default 15).

Built from: `SourceKind::RoomView` and `lay_over_room` in `crates/lumap-session/src/room_view.rs`,
`blended_edges` in `crates/lumap-vision/src/room_view.rs`, the section in `roomview.rs`.

Hard part: One picture across different depths only lines up from where the camera stood. Put the
middle of the picture, the face, on the largest flat surface the scan found, and let only its
surroundings run over the rest.

Done when: Before the signal none of the picture is lit, at the end all of it is, and no tear
crosses a long real edge (tests).

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-unwrap-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
