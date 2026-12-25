---
id: loudness-moves-looks-no-faster-than-three-a-second
title: A look whose light follows how loud the sound is does not flash with every drum hit
status: open
priority: 1
area: music
files: [crates/lumap-sources/src/pulse.rs, crates/lumap-sources/src/generator/door.rs, crates/lumap-sources/src/generator/helpers.rs]
depends: []
added: 2026-12-22
---
What is wrong (read from the code 2026-12-22, not run). `AudioPulse::env` is the sound's level this very frame, so it jumps as often as the sound does, and 0 below the silence level. Light follows it in: `AudioPulse::pump` and `swell` (`presence` is twice the larger of `env` and `bass`, at most 1, and takes up to 0.3 of the light between beats), used by every look with no beat answer of its own (generator/mod.rs `render_live`, generator/helpers.rs `render_tuned`) and the hidden light strips (lumap-session room_view.rs); and `party` in generator/door.rs, which steps the lamp's colour and gain. While `bass` is 0.5 or more `presence` is held at 1 and `env` does nothing. Below that it shows: with a bass of 0.1 and hits between 0.1 and 0.8 the light goes between 0.94 and 0.7 of itself between beats, as many times a second as there are hits. `crt` in generator/architectural.rs swings its trace with `env`: movement, not light, but look at it.

Why it was not done with pulse-beats-never-faster-than-three-a-second: easing `env` slowly enough to prove three a second (0.85 s) in the pulse would end its meaning, and the widgets' meters, the companion and the lamp glow need it at once. Likely answer: `presence` and `party` follow `bass` alone (eased there), or a second, eased loudness beside `env`; both change what many looks show in sparse music, so look at pictures. Also: a look that multiplies `bass` by more than 1, or adds several parts together, is not covered by the promise on `bass` alone.

Done when: a test like generator/flash_tests.rs drives every `audio_reactive` look with eight hits a second over a low bass and counts no more than three flashes a second.

## Docs & ADRs to update

- docs/design/looks.md, 'No look flashes too fast'; CHANGELOG.md.
