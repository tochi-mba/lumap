---
id: saved-speakers-survive-a-new-output
title: A new sound output does not lose the saved speaker set-up
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/panels/speakers_card.rs, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-22
---
By reading, 2026-12-22: `SpeakerProfiles::resolve` (speakers_card.rs) finds a saved set-up only when the listed outputs are the same as, or fewer than, when it was saved. Connect one more output (a monitor with sound, a headset) and the calibrated speakers are not found, although they are still there. And `parse_audio_output_formats` (lumap-sources live_input/os.rs) calls the first output listed the default one; the Windows listing does not say which is the default, so the layout can come from the wrong output.

Done: a test saves a set-up on one output, adds a second, and the saved set-up is still used; the default output is the one Windows plays to.

## Docs & ADRs to update

- CHANGELOG.md: one line under Fixed. No ADR expected.
