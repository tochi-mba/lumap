---
id: sound-weather-all-round
title: Rain, wind, fire and night sounds surround you and never repeat
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/soundscape.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-session/src/state/ambient_recipes.rs]
depends: []
added: 2026-12-15
---

What is wrong: the six built-in soundscapes are one 12 second loop each, at 24 kHz, the same every time
(`soundscape.rs`: SECONDS, RATE, "the same on every machine and every run"). After a minute you know
every crackle. A picture of rain on one door also puts all of the rain in that door.

What: a soundscape is a bed all round you and events with a place.

How:
- The bed (rain hiss, wind, rumble, hum): made live, for each speaker from its own random stream, so it
  wraps round you instead of sitting between two speakers. Slow swells travel: a gust comes in from one
  side and leaves on the other in 4 to 9 s.
- The events, each a point with its own place and distance: a drip that keeps to its one or two spots,
  a crackle inside the fire's own piece, crickets in fixed places that fall silent when somebody walks
  past (the camera's presence, if it is on), birds that answer each other from different sides.
- Rain with a distance: near drops on the window's side, the far hiss all round. Thunder starts where the
  picture flashed, late by its distance (3 s for a kilometre), and rolls away behind you.
- Where it is tied: *Piece sound* stays on the piece. New choice beside it, *Heard*: *From the picture*,
  *All round the room* (default for Rain, Wind and Night), *From here...* (`sound-placed-by-hand`).
- Never the same: times between events are drawn, not looped. A test seed keeps tests repeatable.
- Cost: cap at 3 % of one core for a bed on six speakers; below that the old loops are the fallback.

Two speakers still gain: a wider bed and no loop.

Done when: the beds of any two speakers are unrelated (correlation under 0.1); ten minutes of Rain hold
no repeated 5 seconds; loudness matches the old loops within 1 dB, so nobody's room gets louder after an
update; a listen to all six, and what was heard is written in the change.
Size: medium. Value: 4. Sure: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/sound.md` -- spatial ambient sound routing and volume rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-sound-weather-all-round.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
