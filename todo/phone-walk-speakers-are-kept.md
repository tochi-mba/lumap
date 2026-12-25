---
id: phone-walk-speakers-are-kept
title: Speaker places set from the phone's Walk the Room are kept after a restart
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/phones.rs, crates/lumap-app/src/editor/panels/speakers_card.rs]
depends: []
added: 2026-12-22
---
By reading, 2026-12-22: `Editor::apply_walk_speaker_angles` (lumap-session state/phones.rs) sets the active speaker set-up but never writes speakers.toml, which only the Settings card saves. So the places are lost at the next start, and when saved speakers exist, opening Settings puts those back over the phone's. Never written-first: it changes what is saved, and undo must take the saved copy back too.

Done: a test sets a speaker from the phone, reads the saved file and finds it there; undo restores the earlier one.

## Docs & ADRs to update

- CHANGELOG.md: one line under Fixed. No ADR expected.
