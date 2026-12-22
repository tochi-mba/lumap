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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

`crates/lumap-sources/src/soundscape.rs` (the six loops), `crates/lumap-sources/src/ambient_sound.rs`, `crates/lumap-session/src/state/ambient_recipes.rs`; *Piece sound* in `crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs`; the mixer `crates/lumap-sources/src/audio/mixer.rs`. "Heard" as a choice is not found by grep: new.

## UI/UX

- Where: Ambient, the piece's inspector, beside *Piece sound*: a choice *Heard* with *From the picture*, *All round the room* and *From here...*. An accessible name ("Heard"); by keyboard. Its default depends on the sound (all round for Rain, Wind and Night), and an old show keeps sounding from where it did until a person changes it.
- No setting for "never the same" or for the bed: it just is. A person notices that the rain no longer repeats and seems to be all round.
- Loudness stays what it was (within 1 dB): nobody's room gets louder after an update. Say that in the CHANGELOG.
- Crickets falling silent when somebody walks past needs the camera's presence; with none they simply sing. No message.
- Thunder: the flash on the wall that goes with it is soft, eased, never white, and thunder is never more often than the flash rule allows (3 a second is far above what weather does; state the shortest gap).
- When the computer is busy the old loops play, and nothing is said; an expert sees which is playing in the Speakers card's details.
- Quiet hours and night hold it as today. Live show: ambient sound rests as today.
- Guide: `docs/ambient/sound.md`. CHANGELOG under Changed.

## Split when taken

(1) The live bed per speaker for Rain and Wind, with the loudness and no-repeat tests and the cost cap. (2) Events with a place (drips, crackle, birds, crickets). (3) Thunder with its distance, and the *Heard* choice. The other four soundscapes follow the first two.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/sound.md` -- spatial ambient sound routing and volume rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-sound-weather-all-round.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
