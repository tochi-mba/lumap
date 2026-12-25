---
id: looks-hear-the-kick-and-the-hats-apart
title: Looks hear the kick and the hats apart, not one level and a beat
status: open
priority: 3
area: music
files: [crates/lumap-sources/src/pulse.rs, crates/lumap-session/src/pulse.rs, crates/lumap-sources/src/audio/live_ear.rs]
depends: []
added: 2026-12-22
---
Left over from `hear-anything-the-computer-plays` (audited 2026-12-22), whose plan asked for "the kick moves one thing, the hats another". That is true of the Audio scope and the Now playing bars, which are given sixteen bands. The looks are not: `AudioPulse` (crates/lumap-sources/src/pulse.rs) carries one level, a bar's loudness called `bass`, and the beat. `LiveEar` works out `four_bands` (kick, low, middle, high) and nothing reads it.

1. Carry kick and high in `AudioPulse`, from the outside ear and from lumap's own songs (the mixer's `bands`), and let a few reactive looks use them: the body on the kick, the small sparkle on the hats. `look-flame-organ` wants the bands themselves; share the way they arrive.
2. **Flashing, read from the code:** `follow_with_live` (crates/lumap-session/src/pulse.rs) holds the beat to three a second only over 180 beats a minute. When the ear jumps to a new tempo its place in the beat jumps too, so two beats can come closer than a third of a second. Pass every hit through `BEAT_GAP_LEAST`. The limiter at the output (`made-things-stay-safe`) is the second guard, not the first.

UI/UX: none new; the looks' own *audio reactive* switch. Done: a fake song with kicks and hats moves two things in one look at different times (a picture test), and a tempo change never gives two hits within a third of a second.

## Docs & ADRs to update

- CHANGELOG.md and `docs/perform/music.md` if a person would notice; no ADR expected.
- Implementer note: add any page, screenshot or try-out card you discover while building.
