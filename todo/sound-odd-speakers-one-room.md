---
id: sound-odd-speakers-one-room
title: "The TV, a Bluetooth speaker and the laptop together make surround"
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/audio/sink.rs, crates/lumap-sources/src/audio/player.rs]
depends: [sound-comes-from-where-it-is, sound-knock-where-are-your-speakers, sound-delay-that-measures-itself]
added: 2026-12-15
---
Why: hardly anybody has a 5.1 set. Nearly everybody has a television or sound bar in front and a small
speaker that can stand behind the sofa. Nothing common puts those together.

What: every output you tick on the Speakers card plays its own part of the room at the same time.

How:
- One sink per output. The mixer renders the room's layout once and deals each sink its channels.
  `SDL_AUDIO_DEVICE_NAME` already sends one ffplay to a named output (`player.rs`, `start_ffplay`); the
  mixer's own sink does not use it yet.
- Late speakers. Bluetooth is 30 to 250 ms late. Use the delay `sound-delay-that-measures-itself` keeps
  per output and hold the fast ones back to the slowest, up to 300 ms, for ambient sound only. Games and
  the companion do not wait: they use the fast outputs.
- Clocks drift: two outputs run apart by some ms a minute. `PcmSink::played` says where each is. Stretch
  each stream by at most 0.1 % to stay within 10 ms; a bigger gap is closed inside a quiet moment.
- The trick that makes cheap speakers sound good: rain, wind and fire need no sync at all. Each speaker
  gets its own independent rain (`sound-weather-all-round`), so lateness cannot be heard.
- A point sound between two outputs whose delay is not known uses only the nearer one: a doubled click
  is worse than a jump.
- Songs play on the front output only, unless every delay was measured.

Edge cases: an output vanishes while it plays (its share moves to the neighbours in half a second, no
click); Windows makes a new speaker the default (nothing moves: lumap names its outputs); the same
speaker listed twice (the knock shows it: *Same one as before*); a Bluetooth headset turning into its
telephone quality when a microphone opens (say so on the card).

Done when: tests with fake sinks that run 0.05 % fast and slow and 180 ms late stay within 10 ms over a
simulated hour; losing one moves its sounds; nothing starts a second player for the default output.
By ear, once, with the owner's speakers.
Size: large. Value: 5. Sure: 3.
