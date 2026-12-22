---
id: sound-the-dead-custom-loop-goes
title: The pointer's *Custom loop* sound and its file field, which never play the file, are gone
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

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. The style *Custom loop*, the field *Custom loop file* and `set_custom_loop` go. A kittest opens *Gyro pointer audio* and finds neither name in the accessibility tree, and the other styles still in the list. A file that has the old style opens with no error and no warning and plays the style lumap starts with; a test reads such a file.

**UI/UX.** The choice and the field are gone; the other styles keep their order and nothing else moves. No guide page names them, so none changes; the line in `docs/ordinary-names.txt` goes. The phone and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- `docs/ordinary-names.txt`; the card spatial-audio-clocks-soundboard-and-gyro.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
