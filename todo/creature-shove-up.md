---
id: creature-shove-up
title: New creature: Shove Up, round birds on a shelf with no room for the last one
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/bands.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: A row of round little birds sits on your real shelf, and there is never quite room for the
last one.

The moment: One squeezes in, the push travels down the row bird by bird, and the one at the far
end falls off, flaps, and comes back to squeeze in at the other end.

How it works: Five to nine round bodies, 50 to 80 pixels, each with a dot eye, a beak, two thick
legs and its own width. It is a simple one-line crowd: each keeps a gap, and a shove passes on
with a small delay. Each bird owns a slice of the sound, fat low ones on the left and small high
ones on the right, and opens its beak when its slice is loud, so the row sings the song. Music
from other apps has only a loudness, so then they sing together. A person coming near turns every
head at once; a hand, or the controller's trigger, sends them up, round, and down on the next
ledge. At dusk they tuck in their heads; at dawn one wakes and wakes the others. If Mote or the
one from behind the switch walks along that shelf, they have to shuffle to let it by. With no
ledge they sit along the top of the surface.

Settings: Birds, 3 to 12 (7). Temper, 0 to 1 (0.5). Sings with the music, 0 to 1 (0.7). Shelf, a
ledge (the longest level one).

Built from: level rails in `room_fields/anchors.rs`, the perching and scattering in
`room_fx/fireflies.rs`, `crates/lumap-sources/src/bands.rs` (sixteen bands, which would have to be
passed to room sources), `away_from_people`.

Hard part: comic timing. A shove that moves everyone at once is just sliding. Pass it on at 80 to
120 ms a bird, with the last one teetering for half a second.

Walking away: feet on a real ledge, right from everywhere.

Done when: a test with one bird too many always has exactly one fall and the count never changes;
people laugh without being told what to watch.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-shove-up.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
