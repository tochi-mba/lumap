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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- A room effect is drawn in `crates/lumap-vision/src/room_fx/` and driven from `crates/lumap-session/src/room.rs` (`render_room_effect`). The scan's photo and found outlines are in `crates/lumap-session/src/scan/data.rs`; `Suggestion` is in `crates/lumap-vision/src/find/mod.rs`.
- A person picks room effects in Design > Library, filter *Room FX* (`crates/lumap-app/src/editor/panels/steps/content_features.rs`); their sliders are in `panels/steps/room/tuning.rs`; UI tests in `ui_tests/room_fx_tests.rs`.
- "this one may walk" on a found outline: not found by grep; the canvas's right-click menu is `crates/lumap-app/src/editor/canvas_menu.rs`.

## On a real bedroom wall

- Start: the room goes dark over 2 s, then a soft pool of light finds the first object. End: every cut-out is back on a real thing, the pools fade over 2 s. Taking the look off mid-walk sends each cut-out home by the shortest way first; blackout cuts at once.
- Music: steps on the beat, a hop on a loud passage. No music: about two steps a second.
- People: it needs none. Somebody in the beam only casts a shadow; no light is aimed at them on purpose, and the pools sit on objects, which are at wall height, not at eye height by design. Keep pools off anything the scan marks as keep-dark clutter.
- Safety: no flash (the light on the real object fades over at least a third of a second), white capped below full, no more than 3 changes of brightness a second.
- Frame time: 8 ms a frame at a third of 1080p with six objects walking, measured with `cargo run -p lumap-session --example room_fx_sheets -- --film 20` and pasted into the change.
- Tile: name *Your things go for a walk*; picture: a lamp-shaped cut-out two steps from a dark lamp-shaped hole. One line under it: "Your own lamp walks off along the wall. Needs a scan."

## UI/UX

- Where: Design > Library, filter *Room FX*. With no scan the tile is still shown; pressing it says "This needs a scan of your room, because it uses the photo of your own things." with the button *Scan this projector* (the words `panels/missing.rs` already uses).
- The scan found nothing fit to walk (all too small or unsure): "lumap found nothing here it can pick up. Right-click an outline in Design and choose This one may walk." Never an empty dark wall with no word.
- Settings in plain words with the numbers for those who want them: *Who goes* (1 to 6), *How far*, *Pace*, *Music*. Each is a slider with an accessible name, an address under `/source/<id>/...`, MIDI learn and one undo step per drag, like the other room effects.
- Right-click on a found outline: *This one may walk* / *This one stays*. A tick shows the state, not colour alone. Reachable from the keyboard through the outline's menu key.
- Live show: nothing but light on the projector; blackout works. It is a look like any other, so a cue can start and end it.
- Guide: `docs/design/room-effects.md` (a short paragraph and the tile's picture). CHANGELOG under Added. A try-out card in `tryout/` for "point at the real object: is it still there?".

## Split when taken

1. The photo's colour in `RoomFields`, and one object that slides off its place and climbs back ("It comes loose"), with the red-square test.
2. Walking along a ledge, going behind what stands off the wall, steps on the beat.
3. Several at once, coming back in each other's places, and the right-click choice.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
