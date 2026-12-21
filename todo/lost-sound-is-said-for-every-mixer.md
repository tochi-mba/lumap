---
id: lost-sound-is-said-for-every-mixer
title: Lost sound is said on the status line for game sounds, voice and room audio too
status: open
priority: 3
area: audio
files: [crates/lumap-sources/src/audio/sink_watch.rs]
depends: []
added: 2026-12-21
---
Left from silent-ffplay-is-lost-sound (2026-12-21). The music and ambient mixers say on the status line when the sound stopped reaching the speakers; the other mixers (game sounds, the companion's voice, room audio, the speakers card) only log it. Also a sink that will not open at all is still silent. Say both the same way. listen.rs is at 999 lines and mixer.rs at 995.

## Docs & ADRs to update

docs/reference/troubleshooting.md, No sound.
