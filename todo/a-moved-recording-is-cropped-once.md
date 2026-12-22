---
id: a-moved-recording-is-cropped-once
title: A recording that moves to another folder is cropped once, not twice
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/writer.rs, crates/lumap-sources/src/recorder/tests.rs]
depends: []
added: 2026-12-22
---
Split from recorder-leftovers-are-its-own (fault 4 of the review of 2026-12-20).

A recording that moves folder (disk full, drive pulled) is cropped twice. Read again 2026-12-22: Writer::broke hands the picture being held, which newest or open has cropped already, to Writer::open, which crops it again (framed(first, self.plan.crop)). The second file's size is then worked out from the twice-cropped picture, so the whole second film has the wrong size.

UI/UX: none. Nothing changes on the wall.

Done looks like: a test through Writer with a crop and FakeEncoders::doom: the film that goes on in the second folder has the size and the picture of the first. It fails without the change.

## Docs & ADRs to update

- CHANGELOG.md, one line under fixes; no page changes.
