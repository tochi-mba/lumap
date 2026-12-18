---
id: room-your-things-go-for-a-walk
title: New room effect: Your things go for a walk, the light picks up your real lamp and leaves
status: open
priority: 1
area: library
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/room/solids.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Only a scan of your own room can do this, so it is the one to show people. Build first a thing
that slides off its own place and climbs back; walking off along the wall is the second step.

Pitch: In the dark a soft spotlight finds your real lamp, then the light picks the lamp up and
walks off with it along the wall, and the place where it stood is black.

The moment: It is their own lamp, in its own colours, with its own sticker on it. Then the picture
frame goes after it. The second thing you notice: they came back in each other's places.

How it works: In a dark room an object is only there while it is lit. The effect lights 1 to 6
found objects with plain white inside their real outline, so they show in their own colours. Then
the light on the real one fades while a cut-out of the same object, taken from the scan's colour
photo, hops free, grows two short legs of light and walks along the nearest ledge or the foot of
the wall. It goes behind anything that stands off the wall. Steps land on the beat when music
plays, otherwise about two a second. It reads the photo, the found outlines, the relief and the
ledges. With no scan it asks for one. It needs no camera and no people.

Settings: Who goes (1 to 6, default 3); how far (hop on the spot to right across the room, 0 to 1,
default 0.6); pace (0.3 to 2, default 1); music (0 to 1, default 0.5).

Built from: `ScanData::photo` and `ScanData::found` (`crates/lumap-session/src/scan/data.rs`),
`find::Suggestion` (`crates/lumap-vision/src/find/mod.rs`), `RoomFields::relief`; the photo's
colour has to be added to `RoomFields`, which keeps only its brightness.

Hard part: A cut-out with a rim of wall round it looks like a sticker. Pull the outline in by 2
px, feather it, skip objects with a low score or under 1 % of the frame, and let the user
right-click a found outline to say "this one may walk". Walk only over pale, flat wall: a photo
projected on a coloured thing multiplies the colours.

Done when: With a test photo holding a red square, the square's own place is black within half a
second of it leaving and the red is found elsewhere, never on both at full light. On the wall,
someone points at the real object to check it is still there.

Size: medium. Wow: 5.

Also asked for as "It comes loose" (project media), to fold in:

Pitch: The picture of your real clock slides off your real clock, drops onto the shelf, and climbs
back.

The moment: Nobody sees it start, because the copy lies exactly on the real thing until it moves.

How it works: The scan has a photo of everything the projector lights. lumap cuts out an object
you click, or the best three it found, and lays its picture on the object itself. Then the picture
tips, falls, bounces on real ledges, looks about and climbs home. The second thing you notice: two
that come loose together sometimes go back to the wrong places, notice, and swap. Music: they hop
on the bar first. No people needed. No scan: it cannot run and says so. Kept: nothing new.

Hard part: A far camera gives a soft copy, and light cannot show a dark object on a pale wall.
Never draw it larger than life, brighten it, and give it a thin outline.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-your-things-go-for-a-walk.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
