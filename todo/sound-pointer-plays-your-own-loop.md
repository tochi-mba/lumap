---
id: sound-pointer-plays-your-own-loop
title: The pointer's sound plays the file chosen as *Custom loop*, or the choice goes
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/snapshots.rs, crates/lumap-sources/src/audio/spatial_sfx.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** *Custom loop file* in `steps/ambient/snapshots.rs` keeps a path. `set_custom_loop` in `audio/spatial_sfx.rs` would load it and nothing calls it, so the style *Custom loop* plays a plain tone.

**What a person meets.** They type the path of a sound, pick *Custom loop*, and hear a hum that is not theirs.

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Wired: choosing a file loads it off the main thread and plays it, louder and higher with speed. A test chooses a short file through the panel and finds its samples in the fake sound output; a file that is gone or no sound gives a sentence and the plain tone.

**UI/UX.** A *Choose a sound...* button that opens the file sheet, with the file's name beside it, in place of a bare path field; both named for a screen reader. Trouble: "lumap cannot play that file. The plain tone plays instead." The phone does not change. Nothing on the wall. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** D3: M mutes it.

## Docs & ADRs to update

- `docs/ambient/sound.md`, the card spatial-audio-clocks-soundboard-and-gyro.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
