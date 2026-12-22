---
id: music-earlier-or-later-on-a-take
title: A slider on a finished film moves its music earlier or later
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/sound.rs, crates/lumap-sources/src/recorder/beats.rs, crates/lumap-app/src/editor/panels/steps/record_cut.rs]
depends: []
added: 2026-12-15
---
What is left of camera-delay-measures-itself. The delay of each camera is now kept and used for its own film, and the sync flash measures it, but a film that is out of step anyway cannot be mended. Wanted: Music earlier / Music later on a take, which lays the same clips again (they are kept in the beat map beside the film) under the film's own pictures, without encoding the pictures again, in place of the sound that is in it. Done when a test moves the music of a take by 200 ms and the pictures are the same bytes.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. The clips of a take and the beat map kept beside the film:
`crates/lumap-sources/src/recorder/sound.rs` (`clips`, `plan`, `lay`) and `beats.rs`
(`path_for`, `read`, `write`). The takes' card is "Takes and beat cut" in
`crates/lumap-app/src/editor/panels/steps/record_cut.rs`. `camera-delay-measures-itself`,
which this is left from, is no longer on the list.

UI/UX.
- Where: Perform workspace, the card "Takes and beat cut", on the chosen take. Two buttons,
  "Music earlier" and "Music later", each moving it by a small step (20 ms), with the amount
  between them in words and numbers: "Music 60 ms earlier". An expert can type the number.
  The to-do's title says a slider; buttons with a typed number are easier to hit exactly, so
  either is fine if the amount is always shown.
- "Listen" plays a few seconds of the film with the moved music before anything is written.
  "Save" lays the music again; "Put it back" returns to the sound the film was recorded with.
- It writes into a person's film, so: the pictures are never encoded again, the film is
  written to a new file and swapped in only when whole, and "Put it back" works for as long
  as the take exists.
- Failures with a next step: the beat map beside the film is missing ("lumap cannot move the
  music of this take: its notes are gone. Films recorded from now on can be mended."); a
  song file has moved ("Find the song..."); the disk is full.
- Not while recording, and not during a show: the buttons are disabled and say why.
- Buttons have spoken names; the amount is text.
- Phone remote: nothing new.
- Words to update: `docs/perform/recording.md`, `CHANGELOG.md`.

Done looks like: the test the to-do names (a take's music moved by 200 ms; the picture
packets are the same bytes), run with `ffmpeg`; a test that "Put it back" restores the first
sound; a UI test presses "Music later" on a listed take and sees the amount; a missing beat
map gives its sentence. This writes a person's file, so it gets a reviewer who did not write
it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-music-earlier-or-later-on-a-take.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
