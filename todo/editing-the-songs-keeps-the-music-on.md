---
id: editing-the-songs-keeps-the-music-on
title: Changing the list of songs while a show plays no longer leaves the show silent
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-sources/src/jukebox.rs]
depends: []
added: 2026-12-15
---

What is wrong: in edit mode a show may play while its songs are edited. edit_soundtrack in music.rs stops the jukebox before any change to the list (a song moved, removed, its gain or the crossfade), and a stopped jukebox has no start time, so it never begins again: the cues run on and the room is silent until the next GO. Read from the code on 2026-12-15, not run.

What is wanted: a change that leaves the song now heard where it is (a later song moved or removed, its own gain) keeps it playing. A change that moves it goes on from the same place in the show, as a seek does, and the status bar says so.

Done when: tests with FakeOut show that moving a later song while the first one plays leaves the first one sounding, and that removing the first starts the right song at the right second; with no show playing nothing starts to sound.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-editing-the-songs-keeps-the-music-on.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
