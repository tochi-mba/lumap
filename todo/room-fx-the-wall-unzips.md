---
id: room-fx-the-wall-unzips
title: Room effect: The wall unzips, a zip runs along the longest real edge and light pours out
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-session/src/room/light_fx.rs]
depends: [look-unzipped]
added: 2026-12-22
---
Split from look-unzipped, which is the zip on one surface. A room effect under "Room FX".

Pitch: A zip pull as big as your hand runs up the longest real edge in the room, the teeth part
behind it, and light from the other side pours out.

The moment: It turns the real corner of the door frame without stopping. Then something inside
pulls it shut.

How it works: The path is the best long joined edge. Pairs of teeth sit on it; behind the pull
they part up to 40 px, with a bright rim on each flap. Inside is warm light with dust in it, a
night sky, or a pair of eyes that look out and duck. Holding a trigger pulls it, with a tick in
the hand at every few teeth. Otherwise it opens a little on a bar, or about once a minute. The gap
is narrow and what is inside is flat light, so it holds up from every seat. It does not need
people. No scan: it runs up the edge of the largest mapped surface.

Hard part: Teeth are fine detail. Space them 15 projector px apart and 9 wide, and double both
where `blur_px` says the projector is soft. Fit a smooth curve to the path, or the teeth wobble
with the pixels.

What the look learned: a dark pull, and parted teeth dimmer than the light, keep a place from
brightening more than three times a second as the edge goes over it; a bright pull does not
(crates/lumap-sources/src/generator/library/unzipped.rs, its first lines).

Done when: tests show the path follows a joined edge round a corner, the teeth are joined ahead of
the pull and parted behind it, and no place brightens more than three times a second; what needs
the real wall is a card in `tryout/`.

## Docs & ADRs to update

- User documentation pages: `docs/design/room-effects.md` if it lists the effects.
- UI copy, glossary: `docs/terms.json` for the effect name; `cargo xtask docs`.
- ADR: none expected.
- Release notes: `CHANGELOG.md` and the current what is new page.
