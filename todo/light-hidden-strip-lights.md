---
id: light-hidden-strip-lights
title: Light: Hidden Strip Lights, a glow from behind your shelf or picture
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fields/distance.rs, crates/lumap-sources/src/pulse.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Small, right from every seat, and something people would leave on every evening: one of the first
to build.

Kind: scenery. Goes on: one surface (it lights the wall around it, not the surface).

Pitch: A soft glow spills out from behind your shelf, picture or wardrobe, as if someone had
fitted LED strips to the back of it.

The moment: People look behind the shelf for the cable.

How it works: The object stays black and the wall around its outline gets light, brightest at the
edge and falling off over a hand's width or two. The strip can be on all sides, only under, or
only above. It is light on a real surface, so it looks right from everywhere in the room. It can
hold one colour, drift along the edge between two, swell with the music, or take the average
colour of what the surface itself is showing, so a film on a box glows out of the box. No scan: it
uses the surface's outline as mapped. No music: it holds still.

Settings: `Where` (all round / under / above / sides, default all round); `Reach` (20 to 300 px,
default 110); `Colour` (warm white / two colours / from what it shows, default warm white); `Gap`
(0 to 20 px of dark next to the object, default 6).

Built from: the surface outline and its warp; `Surface` and `output` in
`crates/lumap-core/src/project/`; distance to an outline as in
`crates/lumap-vision/src/room_fields/distance.rs`; `AudioPulse` in
`crates/lumap-sources/src/pulse.rs`; a full-frame room source, as `apply_full_frame_effect` does
in `crates/lumap-app/src/editor/panels/steps/room.rs`.

Hard part: A thing standing well off the wall has the projector's own shadow along one side, and
no glow can land there. Where the scan knows that shadow (`RoomFields::unreached_mask`), start the
glow at the shadow's far edge and even out the other side to match, so it reads as a thicker
object and not as a gap.

Done when: a render with a box mapped shows zero light inside its outline plus the gap, a glow
that only ever falls with distance, and nothing lit beyond the reach. On the rig, a shelf that
looks wired.

Size: small. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-hidden-strip-lights.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
