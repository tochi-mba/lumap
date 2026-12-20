---
id: silent-ffplay-is-lost-sound
title: Sound comes back, and quitting does not hang, when ffplay stops reading
status: open
priority: 2
area: audio
files: [crates/lumap-sources/src/audio/sink.rs]
depends: []
added: 2026-12-20
---
Plausible, ffplay behaviour unverified: if ffplay stops reading without exiting (sound device gone) sound never returns and quitting or opening another show hangs on join (audio/sink.rs 338-360, mixer.rs 931-938). Kill the child before joining and treat a sink that stopped taking samples as lost.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
