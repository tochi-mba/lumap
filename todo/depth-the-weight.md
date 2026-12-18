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

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-the-weight.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
