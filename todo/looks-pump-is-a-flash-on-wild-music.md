---
id: looks-pump-is-a-flash-on-wild-music
title: The dip between beats is too small to be a flash on every look
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/pulse.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/helpers.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 while making the bricks safe. A look with no answer of its own to the music is dimmed by up to 30 percent between beats: AudioPulse::pump (crates/lumap-sources/src/pulse.rs), used by render_live (generator/mod.rs) and the Stars arm of render_tuned (generator/helpers.rs). 30 percent off a bright place is about half its light, well over the tenth that counts as a flash. A throwaway copy of the bricks, given music that is all or nothing on any picture, counted 13 to 20 rises a second at every speed; the limit is 3. Real music is held to about three beats a second by the beat finder, which is not a promise the drawing can lean on. Only looks that flash by themselves are given the soft pulse today (GeneratorSource::drawn_pulse).

The same fault is written as `looks-music-breath-is-never-a-flash` on another branch: keep one of the two.

Wanted: no place in any look rises by a tenth of full light more than three times in any second because of the music. AudioPulse::softened already dips by 4.5 percent, under a tenth of full light: giving it to every look that goes through the pump is the smallest change, and the looks then answer the beat less, which the owner should see on the wall. silence_draws_every_look_as_it_always_has pins the 0.7.

Done looks like: a test over GeneratorKind::ALL that draws each look with the hostile pulse of generator/rises.rs (written with looks-use-timed-and-relief) and finds the music adds no rise.

## Docs & ADRs to update

- docs/design/media.md (the audio_reactive paragraph); CHANGELOG.md.
