---
id: recorder-leftovers-are-its-own
title: The recorder tidies only files it made, and a long film is not called a dead disk
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/files.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Leftover cleanup matches any *.recording.mp4 in a folder the person chose and takes a card pull's part file for a leftover (recorder/files.rs 216-259, card_film.rs 140). A long film is reported its disk stopped answering and gets no music (recorder/mod.rs 527-543: set killed only when something was killed). A film loses its show's music when the setlist swaps shows (app record/app.rs 90-97). A recording that moves folder is cropped twice (recorder/writer.rs 502-509). Session tests delete every *.wav in the machine's temp folder (voice.rs 700-708, 950-962): use a folder of their own. Also: SetParam /record/start from MCP or the Assistant starts a recording though the rights table says never for the companion.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
