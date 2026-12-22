---
id: recorder-leftovers-are-its-own
title: The recorder tidies only files it made, and tests leave the temp folder alone
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/files.rs, crates/lumap-sources/src/recorder/mark.rs, crates/lumap-sources/src/recorder/card_film.rs, crates/lumap-sources/src/voice_tests.rs]
depends: []
added: 2026-12-20
---
From the review of 2026-12-20, cut down 2026-12-22 to its faults 1 and 5. The other four are
to-dos of their own: a-long-film-is-not-a-dead-disk, a-setlist-swap-keeps-the-films-music,
a-moved-recording-is-cropped-once and an-ai-cannot-start-a-recording.

1. Leftover cleanup: lumap finishes and then deletes any `*.recording.mp4`, and deletes any
   `*.sound.tmp`, in the folder the person chose, also one they put there, and takes a card
   pull's part file for a leftover. It must touch only files it made in this or an earlier run,
   and never a file that is still being written. Deleting someone's film is the worst case here.
5. Tests use a folder of their own, never every `*.wav` in the temp folder.

UI/UX: no new controls. A recording's result names a film that looks like an unfinished take
but has no mark of lumap's, and says how to keep it. Nothing changes on the wall.

Done looks like: a start through the recorder's real writer in a folder of leftovers and other
people's films leaves every file lumap did not make as it was, and a player made for tests
leaves a planted `.wav` in the temp folder alone. This deletes a person's files if it is wrong:
someone who did not write it reads it before it lands.

## Docs & ADRs to update

- CHANGELOG.md, one line under fixes; docs/perform/recording.md, "Whatever happens, the file
  plays".

Note (2026-12-22, worktree-agent-a50bab8037750564f): Written 2026-12-22, not built or run: see docs/plans/untested/recorder-leftovers-are-its-own.md
