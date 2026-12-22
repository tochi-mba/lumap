---
id: depth-the-weight
title: New 3D piece: The Weight, an iron ball swings from your shelf and comes back to hit the wall
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room/light_fx.rs, crates/lumap-vision/src/paint/light.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [media-photos-on-a-line]
added: 2026-12-15
---

Shares the rope that Photos on a line builds.

Pitch: A heavy iron ball on a chain hangs from your real shelf, swings out of the wall towards
you, and comes back to hit it.

The moment: You lean back. Then you work out that the ball is hardly moving; only its shadow is.
When it lands there is a thud, dust falls off the shelf, and a crack runs out and closes again.

How it works: This is a known result (Kersten, Mamassian and Knill, 1997): the same moving ball
seems to slide along a surface or sail out from it, depending only on what its shadow does. The
ball is a shaded disc on a chain of thick links from a ledge, moving little and growing by a
tenth. The shadow does the work: it slides away from the lamp and goes soft as the ball "comes
out", and meets the ball, small and sharp, at the wall. Both sit in a pool that swings with them.
With music a full swing is two or four beats, so it strikes on the bar. A pull of the controller's
trigger gives it a push, and the controller thumps when it lands. Birds and other creatures on the
shelf hop at each blow. At night it hangs still and ticks round slowly. With no scan it hangs from
the surface's top edge. With no music it swings every three seconds.

Settings: Reach, how far it seems to come out, 0 to 1 (0.6). Chain, 0.1 to 0.6 of the frame's
height (0.35). Swings in time with the music, on or off (on). Hits the wall, on or off (on).

Built from: level rails for the hook, `bpm` and `beat_pulse` in `room/signals.rs`, the lamp,
`take_rumble` in `crates/lumap-session/src/room/light_fx.rs` as the pattern for the thump,
`crates/lumap-vision/src/paint/light.rs`.

Hard part: the shadow needs lit wall to fall on, and a pool that is too big becomes a spotlight.
Make it just larger than the ball and shadow together and let it fade early on the lamp's side.

Walking away: the depth is all in the shadow's path on the wall, with no outline made for one
seat, so it works from everywhere, a little less strongly past 45 degrees.

Done when: with the shadow pinned to the ball the same render looks flat and with it free it comes
out, side by side; the blow falls within 40 ms of the beat on a song lumap has listened to.

Size: small to medium. Wow: 4.

Added 2026-12-22 (to-do review): what the bar asks of a content piece.

Where it lives: 3D pieces are picked in Design, in the Library under the filter
"Creatures & 3D" (`crates/lumap-app/src/editor/panels/steps/content_features.rs`, `Filter::Creatures3d`; the section
header is in `panels/steps/content.rs`). The Snow dome is the pattern to copy for a piece with
its own settings card (`crates/lumap-session/src/room/snow_dome.rs`, `crates/lumap-app/src/editor/panels/steps/snow_dome_ui.rs`). Tile
pictures are drawn by `panels/steps/room_previews.rs` and `content_previews.rs`.

On a real bedroom wall: a dark iron ball the size of a melon hangs on a chain from the real shelf in a small pool of light; its shadow slides and softens so it seems to swing out into the room and come back to strike the wall. Only the pool is lit.

How it starts and ends: the chain lowers the ball from the shelf over 2 s and it starts to swing; switched off, it comes to rest and is pulled up. At night it hangs still. Music sets the swing to two or four beats and the trigger gives it a push (in the text).

The tile: "The Weight", under "Creatures & 3D". Its picture: an iron ball on a chain hanging from a shelf, with its shadow on the wall.

UI/UX: the person finds it as a tile and puts it on the wall with one click, like every other
tile; a hover line says the pitch in one sentence. The settings named above are sliders and
choices on its card, each with an accessible name (`labelled_by`, `from_label`) and a parameter
address in `lumap-core::project` so OSC, MIDI, cues and undo work. With no scan the card says so
in one line with the next step ("Scan the room to let it use your shelf", linking to Rig) and the
piece runs its no-scan form, never an empty wall. Removing the tile is undone with Ctrl+Z. During
a show it draws only inside the projector's picture and never over the blackout. The phone
remote needs nothing new: it is reached wherever tiles already are. The blow's "thud" may brighten the pool for a moment: once per blow, never more than 3 a second, and never to full white. "Hits the wall" off also stops the rumble.

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim.

Safety: no more than 3 flashes a second whatever the music does (cap the beat's answer, as `validate.rs` warns for generators), no full white (cap the brightest part at about a third on pale things, as the task says), and no light aimed where a face would be when a person stands in it: it rests or dims under the beam-dimming rule (`docs/rig/beam-dimming.md`).

Done looks like, added: a UI test in `crates/lumap-app/src/editor/ui_tests/` (beside `room_fx_tests.rs` or
`content_tests.rs`) clicks the tile, sees the piece as the surface's content, changes one setting
by its label and undoes it; the software render of one fixed moment is a golden or a checked
picture; the guide (`docs/design/creatures-and-illusions.md`) gets a section with a picture and
`CHANGELOG.md` a line under Unreleased.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-the-weight.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
