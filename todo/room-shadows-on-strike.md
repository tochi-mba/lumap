---
id: room-shadows-on-strike
title: New room effect: Shadows on strike, your furniture's shadows swing until one gets up and leaves
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-vision/src/depth.rs, crates/lumap-core/src/mask.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Two brainstormers, one idea. Build the swinging lamp and honest shadows first; the one that
misbehaves comes after.

Pitch: A lamp you cannot see drifts across the room and your furniture's shadows swing with it,
until one shadow stays where it is, then gets up and leaves.

The moment: The wardrobe standing there with no shadow. When the lamp comes back round, all the
shadows run home.

How it works: A wide pool of lamplight, and for each pixel a short walk towards the lamp over the
relief to see whether something blocks it, at half size. Each thing that stands out owns its own
shadow. For the first minute it is simply beautiful light. Then one shadow falls two seconds
behind, then one stays put, slides along the wall, meets another. Shading and shadows on real
surfaces are right from every seat. No relief: the found outlines of doors and frames count as a
little raised. No camera. Music may set the lamp's pace. No scan: it asks for one.

Settings: Mischief (0 is plain lamplight, to 1, default 0.5); pace of the lamp (one crossing in 1
to 10 minutes, default 3); colour (candle to moon); brightness.

Built from: `RoomFields::relief`, `unreached_mask`; the shading in
`crates/lumap-vision/src/room_fx/topography.rs`; and `virtual_light_shade` in
`crates/lumap-vision/src/depth.rs`, which nothing calls yet, for rooms scanned with two cameras.

Hard part: The projector's own real shadow of each object never moves and gives a second one. Keep
the lamp on the side that throws the drawn shadow over the real one, and start each drawn shadow
from the unreached patch.

Done when: With mischief at 0 every shadow falls away from the lamp, and the light reaches 0
before the frame's edge (tests). On the wall somebody asks what the lamp is.

Size: medium. Wow: 5.

Also asked for as "Loose Shadows" (creatures 3d), to fold in:

Pitch: The things on your shelf throw shadows in the light of a swinging lamp, and one of the
shadows is not doing what its object does.

The moment: The vase's shadow turns to the mug's shadow and whispers. The vase has not moved.

How it works: A warm pool falls on the wall behind a few real objects. Their shadows are made from
their mapped outlines, stretched away from the lamp and softer further out, and for a while they
behave: the lamp swings a little and all the shadows swing the right way. That first minute is
what earns the rest. Then one scratches its head, two lean together, or one walks off along the
ledge and the object is left without a shadow until it comes back by the same way. They sway with
the music and stand to attention when somebody walks in. Move the lamp by holding the controller
in the light and locating it. With no music or people they misbehave every few minutes. With no
mapped objects there is nothing to do, and the panel says which to map.

Hard part: the projector already casts a true shadow beside each object. Keep the pretend lamp on
the projector's side of the objects, whatever the pin says about height and distance, so the two
shadows join into one, and the true one is never seen behaving while the false one plays.

Walking away: shadows lie on the wall, so it is right from everywhere, the best of all the 3D
pieces for a full room.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-shadows-on-strike.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
